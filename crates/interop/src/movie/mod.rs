//! Экспорт презентации в фильм (.m4v / .mov / .mp4) через системный macOS AVFoundation
//! (без ffmpeg): «Автовоспроизведение» (диапазон слайдов, задержки слайдов и сборок, переходы)
//! или «Запись слайд-шоу» (тайминги и голос записи), саундтрек презентации, разрешения
//! 720p / 1080p / 4K / Пользовательское, частоты кадров 12..60 кадр/с, кодеки H.264 / HEVC /
//! Apple ProRes 422 / Apple ProRes 4444, цветовое пространство SDR / HDR (HLG / PQ),
//! прозрачный фон для ProRes 4444 / HEVC, отмена и прогресс.
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use mk_model::{Document, ObjectId, Size, SlideId, TextUnit};
use mk_render::{
    apply_gallery_transition_to_scene, apply_line_draw_to_scene, rasterize_rgba, slide_scene,
    stage_scene, BuildStage, FontLibrary, GalleryTransitionOverlay, LineDrawOverlay, Scene,
    SceneOptions,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::InteropError;

pub mod audio;
mod k108;
mod magic_move;
pub mod media_plan;
pub mod show_frames;
pub mod timeline;
pub mod transitions;
pub mod video;

#[cfg(target_os = "macos")]
mod avfoundation;

/// Максимальная сторона кадра фильма (8K с запасом, чтобы не уронить память).
pub const MAX_MOVIE_SIDE: u32 = 7680;
/// Минимальная сторона кадра фильма.
pub const MIN_MOVIE_SIDE: u32 = 16;
/// Предельная длина одного экспортируемого фильма (2 часа, защита от зависания на гигантских задержках).
pub const MAX_MOVIE_DURATION_MS: u64 = 2 * 60 * 60 * 1000;
/// Максимальный размер одного RGBA-кадра (7680×4320×4 ≈ 132 МБ).
pub const MAX_SINGLE_FRAME_BYTES: usize = 7680 * 4320 * 4;
/// Потолок памяти для кэша отрендеренных сцен RGBA (256 МБ; минимум 2 сцены для переходов).
pub const MAX_SCENE_CACHE_BYTES: usize = 256 * 1024 * 1024;

/// Режим воспроизведения экспортируемого фильма (как в Keynote 14.5: «Воспроизведение»).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum MoviePlayback {
    /// «Автовоспроизведение»: паузы перед следующим слайдом и следующей сборкой.
    SelfPlaying {
        /// «Переходить к следующему слайду после» (секунды, по умолчанию 5).
        #[serde(default = "default_slide_delay_s")]
        slide_delay_s: f64,
        /// «Переходить к следующей анимации после» (секунды, по умолчанию 2).
        #[serde(default = "default_build_delay_s")]
        build_delay_s: f64,
    },
    /// «Запись слайд-шоу»: воспроизводит записанные тайминги и голос.
    Recording,
}

fn default_slide_delay_s() -> f64 {
    5.0
}

fn default_build_delay_s() -> f64 {
    2.0
}

impl Default for MoviePlayback {
    fn default() -> Self {
        Self::SelfPlaying { slide_delay_s: 5.0, build_delay_s: 2.0 }
    }
}

/// Диапазон слайдов (1-based, включительно, как в Keynote: «Все» или «С … по …»).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SlideRange {
    #[default]
    All,
    Range { from: u32, to: u32 },
}

/// Разрешение фильма (как в Keynote 14.5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum MovieResolution {
    P720,
    #[default]
    P1080,
    #[serde(rename = "4k")]
    Uhd4K,
    Custom { width: u32, height: u32 },
}

/// Частота кадров фильма (как в Keynote 14.5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum MovieFrameRate {
    #[serde(rename = "12")]
    Fps12,
    #[serde(rename = "15")]
    Fps15,
    #[serde(rename = "23.98")]
    Fps23_98,
    #[serde(rename = "24")]
    Fps24,
    #[serde(rename = "25")]
    Fps25,
    #[serde(rename = "29.97")]
    Fps29_97,
    #[default]
    #[serde(rename = "30")]
    Fps30,
    #[serde(rename = "50")]
    Fps50,
    #[serde(rename = "59.94")]
    Fps59_94,
    #[serde(rename = "60")]
    Fps60,
}

impl MovieFrameRate {
    /// Точное рациональное представление `(timescale, frame_duration_ticks)` для `CMTime`.
    pub fn cm_fraction(self) -> (i32, i64) {
        match self {
            Self::Fps12 => (12, 1),
            Self::Fps15 => (15, 1),
            Self::Fps23_98 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps29_97 => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps59_94 => (60_000, 1_001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn as_f64(self) -> f64 {
        let (ts, ticks) = self.cm_fraction();
        ts as f64 / ticks as f64
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "12" => Some(Self::Fps12),
            "15" => Some(Self::Fps15),
            "23.98" | "23.976" => Some(Self::Fps23_98),
            "24" => Some(Self::Fps24),
            "25" => Some(Self::Fps25),
            "29.97" => Some(Self::Fps29_97),
            "30" => Some(Self::Fps30),
            "50" => Some(Self::Fps50),
            "59.94" => Some(Self::Fps59_94),
            "60" => Some(Self::Fps60),
            _ => None,
        }
    }

    /// Распознать числовое значение частоты кадров (для агента, который может передать `30` или `29.97` числом).
    pub fn from_number(n: f64) -> Option<Self> {
        if !n.is_finite() {
            return None;
        }
        const KNOWN: &[(f64, MovieFrameRate)] = &[
            (12.0, MovieFrameRate::Fps12),
            (15.0, MovieFrameRate::Fps15),
            (23.98, MovieFrameRate::Fps23_98),
            (23.976, MovieFrameRate::Fps23_98),
            (24.0, MovieFrameRate::Fps24),
            (25.0, MovieFrameRate::Fps25),
            (29.97, MovieFrameRate::Fps29_97),
            (30.0, MovieFrameRate::Fps30),
            (50.0, MovieFrameRate::Fps50),
            (59.94, MovieFrameRate::Fps59_94),
            (60.0, MovieFrameRate::Fps60),
        ];
        KNOWN.iter().find(|(v, _)| (v - n).abs() < 0.015).map(|(_, fps)| *fps)
    }
}

/// Тип сжатия (кодек) фильма, как в Keynote 14.5.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum MovieCodec {
    #[default]
    H264,
    Hevc,
    ProRes422,
    ProRes4444,
}

impl MovieCodec {
    /// Поддерживает ли кодек экспорт с прозрачным фоном (альфа-каналом).
    pub fn supports_alpha(self) -> bool {
        matches!(self, Self::Hevc | Self::ProRes4444)
    }

    /// Поддерживает ли кодек 10-битный HDR (Rec. 2020 PQ).
    pub fn supports_hdr(self) -> bool {
        matches!(self, Self::Hevc | Self::ProRes422 | Self::ProRes4444)
    }

    /// Поддерживает ли кодек Dolby Vision 8.4 (только 10-битный HEVC Main10 с RPU/`dvvC`).
    pub fn supports_dolby_vision(self) -> bool {
        self == Self::Hevc
    }

    /// Требует ли данная комбинация контейнер QuickTime (`.mov`).
    pub fn requires_mov(self, transparent_background: bool) -> bool {
        matches!(self, Self::ProRes422 | Self::ProRes4444)
            || (self == Self::Hevc && transparent_background)
    }

    /// Расширение файла по умолчанию, как в Keynote 14.5:
    /// H.264 / HEVC → `.m4v`, ProRes и HEVC с прозрачным фоном → `.mov`.
    pub fn default_extension(self, transparent_background: bool) -> &'static str {
        if self.requires_mov(transparent_background) {
            "mov"
        } else {
            "m4v"
        }
    }
}

/// Цветовое пространство фильма (Keynote 14.5: SDR, Dolby Vision 8.4 (HDR) / HLG, PQ (HDR)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum MovieColorSpace {
    #[default]
    Sdr,
    /// Dolby Vision 8.4 / HLG (Rec. 2020, ITU-R BT.2100 HLG, 10 бит).
    HdrHlg,
    /// PQ (HDR) / HDR10 (Rec. 2020, SMPTE ST 2084 PQ, 10 бит).
    HdrPq,
}

/// Параметры экспорта фильма.
#[derive(Clone, Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MovieOptions {
    pub playback: MoviePlayback,
    pub slides: SlideRange,
    pub resolution: MovieResolution,
    pub frame_rate: MovieFrameRate,
    pub codec: MovieCodec,
    pub color_space: MovieColorSpace,
    pub transparent_background: bool,
    /// Стадии анимаций слайдов (если переданы с фронтенда `pdfStages`; иначе считаются из `slide.builds`).
    pub build_stages: HashMap<SlideId, Vec<BuildStage>>,
    /// «Настройки › Слайд‑шоу › Применить к анимациям размывание движения»: у Keynote фильм размыт так же,
    /// как показ. Не из окна экспорта — ставит программа (или агент) по своим настройкам.
    #[serde(skip)]
    #[ts(skip)]
    pub motion_blur: bool,
}

/// Сколько моментов складывается в один кадр с размыванием движения: в фильме Keynote 14.5 край
/// переход «Выталкивание» — ≈ 12 ступеней по 2 px (в показе их 7–8, там своя `STREAK_SAMPLES`).
pub const MOTION_BLUR_SAMPLES: usize = 12;
/// «Выдержка» кадра с размыванием: 0,7 от 1/60 с, с центром в моменте кадра — замер фильма Keynote 14.5
/// (квадрат 750 pt/с и переход «Выталкивание» 1 с: край ≈ 0,5 сдвига за 1/60 с, как у нас при 0,7).
pub const MOTION_BLUR_SHUTTER_MS: f64 = 0.7 * 1000.0 / 60.0;

/// Моменты внутри отрезка `[start_ms, end_ms]`, которые складываются в кадр `time_ms` с размыванием движения.
pub fn motion_blur_moments(time_ms: f64, start_ms: f64, end_ms: f64) -> [f64; MOTION_BLUR_SAMPLES] {
    let mut out = [time_ms; MOTION_BLUR_SAMPLES];
    for (i, t) in out.iter_mut().enumerate() {
        let f = i as f64 / (MOTION_BLUR_SAMPLES - 1) as f64 - 0.5;
        *t = (time_ms + f * MOTION_BLUR_SHUTTER_MS).clamp(start_ms, end_ms.max(start_ms));
    }
    out
}

/// Среднее нескольких RGBA-кадров одного размера: кадр с «выдержкой».
pub struct ShutterAverage {
    sum: Vec<u16>,
    count: u16,
}

impl ShutterAverage {
    pub fn new() -> Self {
        Self { sum: Vec::new(), count: 0 }
    }

    pub fn add(&mut self, rgba: &[u8]) {
        if self.count == 0 {
            self.sum.clear();
            self.sum.resize(rgba.len(), 0);
        }
        for (s, &v) in self.sum.iter_mut().zip(rgba) {
            *s += v as u16;
        }
        self.count += 1;
    }

    /// Записать среднее в `out` и начать заново.
    pub fn finish(&mut self, out: &mut [u8]) {
        let n = self.count.max(1);
        for (o, &s) in out.iter_mut().zip(&self.sum) {
            *o = ((s + n / 2) / n) as u8;
        }
        self.count = 0;
    }
}

impl Default for ShutterAverage {
    fn default() -> Self {
        Self::new()
    }
}

/// Итог экспорта фильма (для агента и тестов).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MovieExportStats {
    pub width: u32,
    pub height: u32,
    #[ts(type = "number")]
    pub duration_ms: u64,
    #[ts(type = "number")]
    pub frame_count: u64,
    pub has_audio: bool,
    pub slide_count: u32,
    #[serde(default)]
    pub warnings: Vec<String>,
}

/// Рассчитать итоговый размер кадра `(width, height)` с учётом пропорций слайда и чётности сторон.
pub fn resolve_movie_dimensions(slide_size: Size, resolution: MovieResolution) -> Result<(u32, u32), InteropError> {
    let aspect = if slide_size.width > 0.0 && slide_size.height > 0.0 {
        slide_size.width / slide_size.height
    } else {
        16.0 / 9.0
    };
    let (raw_w, raw_h) = match resolution {
        MovieResolution::P720 => (((720.0 * aspect).round() as u32), 720),
        MovieResolution::P1080 => (((1080.0 * aspect).round() as u32), 1080),
        MovieResolution::Uhd4K => (((2160.0 * aspect).round() as u32), 2160),
        MovieResolution::Custom { width, height } => (width, height),
    };
    if raw_w < MIN_MOVIE_SIDE || raw_h < MIN_MOVIE_SIDE || raw_w > MAX_MOVIE_SIDE || raw_h > MAX_MOVIE_SIDE {
        return Err(InteropError::Write(format!(
            "размер фильма должен быть от {MIN_MOVIE_SIDE} до {MAX_MOVIE_SIDE} пикс., получено {raw_w}×{raw_h}"
        )));
    }
    // Кодеки H.264 / HEVC / ProRes требуют чётные ширину и высоту кадра.
    let even = |v: u32| (v & !1).clamp(MIN_MOVIE_SIDE, MAX_MOVIE_SIDE);
    let (w, h) = (even(raw_w), even(raw_h));
    let frame_bytes = (w as usize)
        .checked_mul(h as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| InteropError::Write("переполнение размера кадра фильма".into()))?;
    if frame_bytes > MAX_SINGLE_FRAME_BYTES {
        return Err(InteropError::Write(format!(
            "кадр {w}×{h} слишком велик для экспорта (предел {} МБ на кадр)",
            MAX_SINGLE_FRAME_BYTES / (1024 * 1024)
        )));
    }
    Ok((w, h))
}

/// Проверить совместимость кодека, цветового пространства HDR и прозрачного фона.
pub fn validate_movie_options(options: &MovieOptions) -> Result<(MovieColorSpace, bool), InteropError> {
    let transparent = options.transparent_background && options.codec.supports_alpha();
    if options.color_space != MovieColorSpace::Sdr {
        if !options.codec.supports_hdr() {
            return Err(InteropError::Write(
                "цветовое пространство HDR не поддерживается для формата H.264 — выберите HEVC или Apple ProRes".into(),
            ));
        }
        if options.color_space == MovieColorSpace::HdrHlg && !options.codec.supports_dolby_vision() {
            return Err(InteropError::Write(
                "Dolby Vision 8.4 (HDR) поддерживается только для формата HEVC".into(),
            ));
        }
        if options.transparent_background {
            return Err(InteropError::Write(
                "экспорт с прозрачным фоном несовместим с HDR — выберите цветовое пространство SDR или снимите флажок «Экспортировать с прозрачным фоном»".into(),
            ));
        }
    }
    Ok((options.color_space, transparent))
}

/// Проверить расширение выходного файла фильма (единая проверка для UI, Tauri и агента).
pub fn validate_movie_output_path(
    path: &Path,
    codec: MovieCodec,
    transparent_background: bool,
) -> Result<String, InteropError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if !matches!(ext.as_str(), "m4v" | "mov" | "mp4") {
        return Err(InteropError::Write(format!(
            "для фильма нужно расширение .m4v, .mov или .mp4, получено {}",
            path.display()
        )));
    }
    if codec.requires_mov(transparent_background) && ext != "mov" {
        return Err(InteropError::Write(format!(
            "для Apple ProRes и видео с прозрачным фоном требуется расширение .mov, получено .{ext}"
        )));
    }
    Ok(ext)
}

/// Один слой сцены с живым видео в кэше: полный растр фона, компактный обрезанный
/// прямоугольник наложения, векторная под-сцена «на лету» (при нехватке бюджета кэша) или живое видео.
enum RasterSceneLayer {
    StaticFull(Arc<Vec<u8>>),
    StaticRect(Arc<video::CroppedRgba>),
    StaticOnDemand { scene: Box<Scene>, opaque: bool },
    Video(video::VideoPlacement),
}

struct CachedVideoLayers {
    layers: Vec<RasterSceneLayer>,
    bytes: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct MagicMoveCacheKey {
    from: timeline::SceneKey,
    to: timeline::SceneKey,
    fade_unmatched: bool,
    matching: TextUnit,
}

/// Кэш растрированных сцен RGBA по требованию с жёстким лимитом памяти (LRU):
/// не держит в памяти всю 4K-презентацию из 100 слайдов сразу и гарантирует, что
/// суммарный объём растров в кэше не превышает `max_cache_bytes` (256 МБ по умолчанию).
pub struct SceneFrameCache<'a> {
    doc: &'a Document,
    fonts: &'a FontLibrary,
    timeline: &'a timeline::MovieTimeline,
    width: u32,
    height: u32,
    transparent_background: bool,
    max_entries: usize,
    max_cache_bytes: usize,
    base_scenes: HashMap<usize, Scene>,
    lru: VecDeque<(timeline::SceneKey, Arc<Vec<u8>>)>,
    lru_bytes: usize,
    video_layers_lru: VecDeque<(timeline::SceneKey, Arc<CachedVideoLayers>)>,
    video_layers_bytes: usize,
    active_magic_move: Option<(MagicMoveCacheKey, magic_move::MagicMovePlan)>,
    /// Картинки сцен, снятые с показа (слайды со сборками): переход берёт их, а не отрисовку.
    shown: VecDeque<(timeline::SceneKey, Arc<Vec<u8>>)>,
}

impl<'a> SceneFrameCache<'a> {
    pub fn new(
        doc: &'a Document,
        fonts: &'a FontLibrary,
        timeline: &'a timeline::MovieTimeline,
        width: u32,
        height: u32,
        transparent_background: bool,
    ) -> Result<Self, InteropError> {
        let frame_bytes = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| InteropError::Write("переполнение размера буфера кадра".into()))?;
        if frame_bytes == 0 || frame_bytes > MAX_SINGLE_FRAME_BYTES {
            return Err(InteropError::Write(format!("недопустимый размер кадра {width}×{height}")));
        }
        // Не меньше 2 сцен (для плавного перехода from → to), не больше 6 сцен и не выше MAX_SCENE_CACHE_BYTES.
        let max_entries = (MAX_SCENE_CACHE_BYTES / frame_bytes).clamp(2, 6);
        Ok(Self {
            doc,
            fonts,
            timeline,
            width,
            height,
            transparent_background,
            max_entries,
            max_cache_bytes: MAX_SCENE_CACHE_BYTES,
            base_scenes: HashMap::new(),
            lru: VecDeque::with_capacity(max_entries),
            lru_bytes: 0,
            video_layers_lru: VecDeque::with_capacity(2),
            video_layers_bytes: 0,
            active_magic_move: None,
            shown: VecDeque::new(),
        })
    }

    /// Переопределить потолок памяти кэша (для тестов жёсткого лимита памяти).
    pub fn with_cache_budget_bytes(mut self, max_cache_bytes: usize) -> Self {
        let frame_bytes = (self.width as usize)
            .saturating_mul(self.height as usize)
            .saturating_mul(4)
            .max(1);
        self.max_cache_bytes = max_cache_bytes;
        self.max_entries = (max_cache_bytes / frame_bytes).clamp(1, 6);
        self
    }

    /// Текущий суммарный объём растровых буферов в кэше (байт).
    pub fn cached_bytes(&self) -> usize {
        self.lru_bytes.saturating_add(self.video_layers_bytes)
    }

    /// Объём кэша слоёв видеосцен (байт).
    pub fn video_layers_cached_bytes(&self) -> usize {
        self.video_layers_bytes
    }

    fn scene_for_key(&mut self, key: timeline::SceneKey) -> Result<Scene, InteropError> {
        let p = &self.doc.presentation;
        let slide = p.slides.get(key.slide_index).ok_or_else(|| {
            InteropError::Write(format!("слайд с индексом {} не найден", key.slide_index))
        })?;
        // Ограничиваем и число кэшированных векторных сцен, чтобы не копить сотни сцен.
        if !self.base_scenes.contains_key(&key.slide_index) && self.base_scenes.len() >= 8 {
            self.base_scenes.clear();
        }
        let scene_opts = SceneOptions {
            transparent_background: self.transparent_background,
            ..Default::default()
        };
        let base = self
            .base_scenes
            .entry(key.slide_index)
            .or_insert_with(|| slide_scene(p, slide, self.fonts, &scene_opts));
        Ok(match key.stage_index.and_then(|si| self.timeline.stages_for(key.slide_index, si)) {
            Some(stage) => stage_scene(base, stage),
            None => base.clone(),
        })
    }

    /// Id слайда по индексу.
    pub fn slide_id(&self, slide_index: usize) -> Result<mk_model::SlideId, InteropError> {
        self.doc
            .presentation
            .slides
            .get(slide_index)
            .map(|s| s.id.clone())
            .ok_or_else(|| InteropError::Write(format!("слайд с индексом {slide_index} не найден")))
    }

    /// Сцена `key` — кадр показа. Переходу нужны две (уходящая и входящая): держим четыре последние.
    pub fn set_shown(&mut self, key: timeline::SceneKey, rgba: Vec<u8>) {
        self.shown.retain(|(k, _)| *k != key);
        if self.shown.len() >= 4 {
            self.shown.pop_front();
        }
        self.shown.push_back((key, Arc::new(rgba)));
    }

    pub fn get_rgba(&mut self, key: timeline::SceneKey) -> Result<Arc<Vec<u8>>, InteropError> {
        if let Some((_, buf)) = self.shown.iter().find(|(k, _)| *k == key) {
            return Ok(Arc::clone(buf));
        }
        if let Some(pos) = self.lru.iter().position(|(k, _)| *k == key) {
            let entry = self.lru.remove(pos).unwrap();
            let buf = Arc::clone(&entry.1);
            self.lru.push_back(entry);
            return Ok(buf);
        }

        let scene = self.scene_for_key(key)?;
        let rgba = rasterize_rgba(
            &scene,
            &self.doc.media,
            self.fonts,
            self.width,
            self.height,
            !self.transparent_background,
        )
        .map_err(|e| InteropError::Write(e.to_string()))?;

        let frame_bytes = rgba.len();
        let arc = Arc::new(rgba);
        if frame_bytes <= self.max_cache_bytes {
            while self.lru.len() >= self.max_entries {
                if let Some((_, evicted)) = self.lru.pop_front() {
                    self.lru_bytes = self.lru_bytes.saturating_sub(evicted.len());
                }
            }
            while self.cached_bytes().saturating_add(frame_bytes) > self.max_cache_bytes {
                if let Some((_, evicted)) = self.lru.pop_front() {
                    self.lru_bytes = self.lru_bytes.saturating_sub(evicted.len());
                } else if let Some((_, evicted)) = self.video_layers_lru.pop_front() {
                    self.video_layers_bytes = self.video_layers_bytes.saturating_sub(evicted.bytes);
                } else {
                    break;
                }
            }
            self.lru_bytes = self.lru_bytes.saturating_add(frame_bytes);
            self.lru.push_back((key, Arc::clone(&arc)));
        }
        Ok(arc)
    }

    fn get_video_layers(
        &mut self,
        key: timeline::SceneKey,
        media_plan: &media_plan::MovieMediaPlan,
    ) -> Result<Arc<CachedVideoLayers>, InteropError> {
        if let Some(pos) = self.video_layers_lru.iter().position(|(k, _)| *k == key) {
            let entry = self.video_layers_lru.remove(pos).unwrap();
            let layers = Arc::clone(&entry.1);
            self.video_layers_lru.push_back(entry);
            return Ok(layers);
        }

        let scene = self.scene_for_key(key)?;
        let mut video_info = HashMap::new();
        for clip in &media_plan.video_clips {
            if clip.slide_index == key.slide_index {
                video_info.insert(
                    clip.object_id.clone(),
                    (clip.media.clone(), clip.frame.width as f32, clip.frame.height as f32),
                );
            }
        }
        let split = video::split_scene_for_videos(&scene, &video_info, self.width, self.height);
        let frame_bytes = (self.width as usize)
            .saturating_mul(self.height as usize)
            .saturating_mul(4);
        let mut raster_layers = Vec::with_capacity(split.layers.len());
        let mut total_bytes = 0usize;
        for (layer_idx, layer) in split.layers.into_iter().enumerate() {
            match layer {
                video::SplitSceneLayer::Static(sub_scene) => {
                    let opaque = layer_idx == 0 && !self.transparent_background;
                    if opaque {
                        if total_bytes.saturating_add(frame_bytes) <= self.max_cache_bytes {
                            let rgba = rasterize_rgba(
                                &sub_scene,
                                &self.doc.media,
                                self.fonts,
                                self.width,
                                self.height,
                                true,
                            )
                            .map_err(|e| InteropError::Write(e.to_string()))?;
                            total_bytes = total_bytes.saturating_add(rgba.len());
                            raster_layers.push(RasterSceneLayer::StaticFull(Arc::new(rgba)));
                        } else {
                            raster_layers.push(RasterSceneLayer::StaticOnDemand {
                                scene: Box::new(sub_scene),
                                opaque: true,
                            });
                        }
                    } else if total_bytes >= self.max_cache_bytes {
                        // Потолок кэша уже достигнут — не держим лишние растры, растрируем слой на лету.
                        raster_layers.push(RasterSceneLayer::StaticOnDemand {
                            scene: Box::new(sub_scene),
                            opaque: false,
                        });
                    } else {
                        let rgba = rasterize_rgba(
                            &sub_scene,
                            &self.doc.media,
                            self.fonts,
                            self.width,
                            self.height,
                            false,
                        )
                        .map_err(|e| InteropError::Write(e.to_string()))?;
                        if let Some(cropped) = video::crop_transparent_rgba(&rgba, self.width, self.height) {
                            if total_bytes.saturating_add(cropped.rgba.len()) <= self.max_cache_bytes {
                                total_bytes = total_bytes.saturating_add(cropped.rgba.len());
                                raster_layers.push(RasterSceneLayer::StaticRect(Arc::new(cropped)));
                            } else {
                                raster_layers.push(RasterSceneLayer::StaticOnDemand {
                                    scene: Box::new(sub_scene),
                                    opaque: false,
                                });
                            }
                        }
                    }
                }
                video::SplitSceneLayer::Video(vp) => {
                    raster_layers.push(RasterSceneLayer::Video(vp));
                }
            }
        }
        let cached = Arc::new(CachedVideoLayers { layers: raster_layers, bytes: total_bytes });
        let max_video_scenes = (self.max_entries / 2).clamp(1, 3);
        while self.video_layers_lru.len() >= max_video_scenes {
            if let Some((_, evicted)) = self.video_layers_lru.pop_front() {
                self.video_layers_bytes = self.video_layers_bytes.saturating_sub(evicted.bytes);
            }
        }
        while self.cached_bytes().saturating_add(total_bytes) > self.max_cache_bytes {
            if let Some((_, evicted)) = self.video_layers_lru.pop_front() {
                self.video_layers_bytes = self.video_layers_bytes.saturating_sub(evicted.bytes);
            } else if let Some((_, evicted)) = self.lru.pop_front() {
                self.lru_bytes = self.lru_bytes.saturating_sub(evicted.len());
            } else {
                break;
            }
        }
        self.video_layers_bytes = self.video_layers_bytes.saturating_add(total_bytes);
        self.video_layers_lru.push_back((key, Arc::clone(&cached)));
        Ok(cached)
    }

    /// Отрендерить кадр сцены `key` в момент `movie_time_ms` с наложением живых кадров встроенных
    /// видеороликов в точном Z-порядке (сохраняя тени, обводки, подписи и объекты поверх видео).
    pub fn render_frame_with_videos(
        &mut self,
        key: timeline::SceneKey,
        movie_time_ms: f64,
        media_plan: &media_plan::MovieMediaPlan,
        video_source: &mut dyn video::VideoFrameSource,
        out: &mut Vec<u8>,
    ) -> Result<(), InteropError> {
        let pixel_bytes = (self.width as usize) * (self.height as usize) * 4;
        if out.len() != pixel_bytes {
            out.resize(pixel_bytes, 0);
        }
        if !media_plan.has_videos_on_slide(key.slide_index) {
            let buf = self.get_rgba(key)?;
            out.copy_from_slice(&buf);
            return Ok(());
        }

        let cached = self.get_video_layers(key, media_plan)?;
        let mut initialized = false;
        for layer in &cached.layers {
            match layer {
                RasterSceneLayer::StaticFull(buf) => {
                    if !initialized {
                        out.copy_from_slice(buf);
                        initialized = true;
                    } else {
                        video::alpha_over_rgba(out, buf);
                    }
                }
                RasterSceneLayer::StaticRect(rect) => {
                    if !initialized {
                        fill_initial_backdrop(out, self.transparent_background);
                        initialized = true;
                    }
                    video::alpha_over_rgba_rect(out, self.width, self.height, rect);
                }
                RasterSceneLayer::StaticOnDemand { scene, opaque } => {
                    let rgba = rasterize_rgba(
                        scene,
                        &self.doc.media,
                        self.fonts,
                        self.width,
                        self.height,
                        *opaque,
                    )
                    .map_err(|e| InteropError::Write(e.to_string()))?;
                    if !initialized {
                        out.copy_from_slice(&rgba);
                        initialized = true;
                    } else {
                        video::alpha_over_rgba(out, &rgba);
                    }
                }
                RasterSceneLayer::Video(placement) => {
                    if !initialized {
                        fill_initial_backdrop(out, self.transparent_background);
                        initialized = true;
                    }
                    let clip = media_plan.video_clips.iter().find(|c| {
                        c.slide_index == key.slide_index
                            && c.object_id == placement.object_id
                            && movie_time_ms >= c.visible_start_ms as f64
                            && movie_time_ms <= c.visible_end_ms as f64
                    });
                    if let Some(clip) = clip {
                        let file_dur = video_source
                            .duration_ms(&clip.media)
                            .or(clip.duration_ms)
                            .unwrap_or(0);
                        if let Some(sample) = clip.sample_time_at(movie_time_ms, file_dur) {
                            if let Some(frame) =
                                video_source.frame_at_stream(&clip.object_id, &clip.media, sample.source_ms)
                            {
                                video::composite_video_frame(out, self.width, self.height, frame, placement);
                            }
                        }
                    }
                }
            }
        }
        if !initialized {
            let buf = self.get_rgba(key)?;
            out.copy_from_slice(&buf);
        }
        Ok(())
    }

    /// Отрендерить один кадр перехода «Волшебный сдвиг» между сценами `from` и `to`
    /// в доле времени `progress ∈ [0..1]`: общие объекты и слова/символы едут векторно,
    /// план перехода переиспользуется для всех кадров одного отрезка.
    pub fn render_magic_move_frame(
        &mut self,
        from: timeline::SceneKey,
        to: timeline::SceneKey,
        fade_unmatched: bool,
        matching: TextUnit,
        progress: f32,
        out: &mut Vec<u8>,
    ) -> Result<(), InteropError> {
        let pixel_bytes = (self.width as usize) * (self.height as usize) * 4;
        if out.len() != pixel_bytes {
            out.resize(pixel_bytes, 0);
        }
        let t = progress.clamp(0.0, 1.0);
        if t <= 1e-4 {
            let buf = self.get_rgba(from)?;
            out.copy_from_slice(&buf);
            return Ok(());
        }
        if t >= 0.9999 {
            let buf = self.get_rgba(to)?;
            out.copy_from_slice(&buf);
            return Ok(());
        }

        let composed = self.ensure_magic_move_plan(from, to, fade_unmatched, matching)?.compose_scene(t);
        let rgba = rasterize_rgba(
            &composed,
            &self.doc.media,
            self.fonts,
            self.width,
            self.height,
            !self.transparent_background,
        )
        .map_err(|e| InteropError::Write(e.to_string()))?;
        out.copy_from_slice(&rgba);
        Ok(())
    }

    fn ensure_magic_move_plan(
        &mut self,
        from: timeline::SceneKey,
        to: timeline::SceneKey,
        fade_unmatched: bool,
        matching: TextUnit,
    ) -> Result<&magic_move::MagicMovePlan, InteropError> {
        let cache_key = MagicMoveCacheKey { from, to, fade_unmatched, matching };
        let needs_build = self
            .active_magic_move
            .as_ref()
            .is_none_or(|(k, _)| *k != cache_key);
        if needs_build {
            let from_scene = self.scene_for_key(from)?;
            let to_scene = self.scene_for_key(to)?;
            let p = &self.doc.presentation;
            let from_slide = p.slides.get(from.slide_index).ok_or_else(|| {
                InteropError::Write(format!("слайд с индексом {} не найден", from.slide_index))
            })?;
            let to_slide = p.slides.get(to.slide_index).ok_or_else(|| {
                InteropError::Write(format!("слайд с индексом {} не найден", to.slide_index))
            })?;
            let plan = magic_move::MagicMovePlan::prepare(
                from_slide,
                to_slide,
                &from_scene,
                &to_scene,
                fade_unmatched,
                matching,
            );
            self.active_magic_move = Some((cache_key, plan));
        }
        Ok(&self.active_magic_move.as_ref().unwrap().1)
    }

    /// Отрендерить один покадровый кадр «Прорисовки линии» (`SegmentKind::LineDrawBuild`)
    /// поверх базовой сцены `base_key` с текущим временем внутри шага `elapsed_ms`.
    pub fn render_line_draw_frame(
        &mut self,
        base_key: timeline::SceneKey,
        items: &[timeline::LineDrawStepItem],
        elapsed_ms: f64,
        out: &mut Vec<u8>,
    ) -> Result<(), InteropError> {
        let p = &self.doc.presentation;
        let slide = p.slides.get(base_key.slide_index).ok_or_else(|| {
            InteropError::Write(format!("слайд с индексом {} не найден", base_key.slide_index))
        })?;
        if !self.base_scenes.contains_key(&base_key.slide_index) && self.base_scenes.len() >= 8 {
            self.base_scenes.clear();
        }
        let scene_opts = SceneOptions {
            transparent_background: self.transparent_background,
            ..Default::default()
        };
        let base = self
            .base_scenes
            .entry(base_key.slide_index)
            .or_insert_with(|| slide_scene(p, slide, self.fonts, &scene_opts))
            .clone();
        let stage = base_key
            .stage_index
            .and_then(|si| self.timeline.stages_for(base_key.slide_index, si))
            .cloned()
            .unwrap_or_default();
        let overlays: Vec<LineDrawOverlay> = items
            .iter()
            .map(|it| {
                let dur = f64::from(it.duration_ms.max(1));
                let progress = (elapsed_ms / dur).clamp(0.0, 1.0) as f32;
                LineDrawOverlay {
                    object: it.object.clone(),
                    phase: it.phase,
                    direction: it.direction,
                    include_endpoints: it.include_endpoints,
                    acceleration: it.acceleration,
                    progress,
                }
            })
            .collect();
        let frame_scene = apply_line_draw_to_scene(&base, &stage, &overlays);
        let rgba = rasterize_rgba(
            &frame_scene,
            &self.doc.media,
            self.fonts,
            self.width,
            self.height,
            !self.transparent_background,
        )
        .map_err(|e| InteropError::Write(e.to_string()))?;
        out.resize(rgba.len(), 0);
        out.copy_from_slice(&rgba);
        Ok(())
    }

    /// Отрендерить один покадровый кадр смены изображения галереи (`SegmentKind::GalleryBuild`)
    /// в момент `elapsed_ms` от начала шага.
    pub fn render_gallery_build_frame(
        &mut self,
        base_key: timeline::SceneKey,
        items: &[timeline::GalleryStepItem],
        elapsed_ms: f64,
        out: &mut Vec<u8>,
    ) -> Result<(), InteropError> {
        let p = &self.doc.presentation;
        let slide = p.slides.get(base_key.slide_index).ok_or_else(|| {
            InteropError::Write(format!("слайд с индексом {} не найден", base_key.slide_index))
        })?;
        if !self.base_scenes.contains_key(&base_key.slide_index) && self.base_scenes.len() >= 8 {
            self.base_scenes.clear();
        }
        let scene_opts = SceneOptions {
            transparent_background: self.transparent_background,
            ..Default::default()
        };
        let base = self
            .base_scenes
            .entry(base_key.slide_index)
            .or_insert_with(|| slide_scene(p, slide, self.fonts, &scene_opts))
            .clone();
        let stage = base_key
            .stage_index
            .and_then(|si| self.timeline.stages_for(base_key.slide_index, si))
            .cloned()
            .unwrap_or_default();
        let overlays: Vec<GalleryTransitionOverlay> = items
            .iter()
            .map(|it| {
                let dur = f64::from(it.transition.duration_ms().max(1));
                let progress = (elapsed_ms / dur).clamp(0.0, 1.0) as f32;
                GalleryTransitionOverlay {
                    object: it.object.clone(),
                    from_index: it.from_index,
                    to_index: it.to_index,
                    frame_x: it.frame_x,
                    width: it.width,
                    slide_width: p.slide_size.width as f32,
                    transition: it.transition.clone(),
                    progress,
                }
            })
            .collect();
        let frame_scene = apply_gallery_transition_to_scene(&base, &stage, &overlays);
        let rgba = rasterize_rgba(
            &frame_scene,
            &self.doc.media,
            self.fonts,
            self.width,
            self.height,
            !self.transparent_background,
        )
        .map_err(|e| InteropError::Write(e.to_string()))?;
        out.resize(rgba.len(), 0);
        out.copy_from_slice(&rgba);
        Ok(())
    }

    /// Отрендерить кадр перехода «Волшебный сдвиг» с наложением живых кадров встроенных
    /// видеороликов (и их живых отражений) в точном Z-порядке.
    #[allow(clippy::too_many_arguments)]
    pub fn render_magic_move_frame_with_videos(
        &mut self,
        from: timeline::SceneKey,
        to: timeline::SceneKey,
        fade_unmatched: bool,
        matching: TextUnit,
        progress: f32,
        movie_time_ms: f64,
        media_plan: &media_plan::MovieMediaPlan,
        video_source: &mut dyn video::VideoFrameSource,
        out: &mut Vec<u8>,
    ) -> Result<(), InteropError> {
        let has_from = media_plan.has_videos_on_slide(from.slide_index);
        let has_to = media_plan.has_videos_on_slide(to.slide_index);
        if !has_from && !has_to {
            return self.render_magic_move_frame(from, to, fade_unmatched, matching, progress, out);
        }

        let pixel_bytes = (self.width as usize) * (self.height as usize) * 4;
        if out.len() != pixel_bytes {
            out.resize(pixel_bytes, 0);
        }
        let t = progress.clamp(0.0, 1.0);
        if t <= 1e-4 {
            return self.render_frame_with_videos(from, movie_time_ms, media_plan, video_source, out);
        }
        if t >= 0.9999 {
            return self.render_frame_with_videos(to, movie_time_ms, media_plan, video_source, out);
        }

        let composed = self
            .ensure_magic_move_plan(from, to, fade_unmatched, matching)?
            .compose_scene(t);

        let mut video_info = HashMap::new();
        for clip in &media_plan.video_clips {
            if clip.slide_index == from.slide_index || clip.slide_index == to.slide_index {
                video_info.entry(clip.object_id.clone()).or_insert_with(|| {
                    (clip.media.clone(), clip.frame.width as f32, clip.frame.height as f32)
                });
            }
        }
        let split = video::split_scene_for_videos(&composed, &video_info, self.width, self.height);

        let mut initialized = false;
        for (layer_idx, layer) in split.layers.into_iter().enumerate() {
            match layer {
                video::SplitSceneLayer::Static(sub_scene) => {
                    let opaque = layer_idx == 0 && !self.transparent_background;
                    let rgba = rasterize_rgba(
                        &sub_scene,
                        &self.doc.media,
                        self.fonts,
                        self.width,
                        self.height,
                        opaque,
                    )
                    .map_err(|e| InteropError::Write(e.to_string()))?;
                    if !initialized {
                        out.copy_from_slice(&rgba);
                        initialized = true;
                    } else {
                        video::alpha_over_rgba(out, &rgba);
                    }
                }
                video::SplitSceneLayer::Video(placement) => {
                    if !initialized {
                        fill_initial_backdrop(out, self.transparent_background);
                        initialized = true;
                    }
                    // Сначала ищем активный клип на слайде `from` (уходящее или переходящее видео),
                    // иначе — на слайде `to` (входящее). При `play_across_slides` на `to` во время
                    // самого перехода продолжаем сэмплировать активный клип с тем же `media` на `from`,
                    // чтобы не перескакивать вперёд на смещение конца перехода (`to.initial_offset_ms`).
                    let active_on = |slide_idx: usize, obj_id: &ObjectId| {
                        media_plan.video_clips.iter().find(|c| {
                            c.slide_index == slide_idx
                                && c.object_id == *obj_id
                                && movie_time_ms >= c.visible_start_ms as f64
                                && movie_time_ms <= c.visible_end_ms as f64
                        })
                    };
                    let clip = active_on(from.slide_index, &placement.object_id).or_else(|| {
                        let to_clip = active_on(to.slide_index, &placement.object_id)?;
                        if to_clip.play_across_slides {
                            media_plan
                                .video_clips
                                .iter()
                                .find(|c| {
                                    c.slide_index == from.slide_index
                                        && c.media == to_clip.media
                                        && movie_time_ms >= c.visible_start_ms as f64
                                        && movie_time_ms <= c.visible_end_ms as f64
                                })
                                .or(Some(to_clip))
                        } else {
                            Some(to_clip)
                        }
                    });
                    if let Some(clip) = clip {
                        let file_dur = video_source
                            .duration_ms(&clip.media)
                            .or(clip.duration_ms)
                            .unwrap_or(0);
                        if let Some(sample) = clip.sample_time_at(movie_time_ms, file_dur) {
                            if let Some(frame) =
                                video_source.frame_at_stream(&clip.object_id, &clip.media, sample.source_ms)
                            {
                                video::composite_video_frame(out, self.width, self.height, frame, &placement);
                            }
                        }
                    }
                }
            }
        }
        if !initialized {
            let rgba = rasterize_rgba(
                &composed,
                &self.doc.media,
                self.fonts,
                self.width,
                self.height,
                !self.transparent_background,
            )
            .map_err(|e| InteropError::Write(e.to_string()))?;
            out.copy_from_slice(&rgba);
        }
        Ok(())
    }
}

/// Заполнить начальную подложку кадра, когда самым первым слоем сцены идёт видео (без
/// предшествующего статичного слоя с фоном): непрозрачный чёрный `[0, 0, 0, 255]` — как в
/// `rasterize_rgba(..., opaque_background = true)` — либо прозрачный `[0, 0, 0, 0]`.
/// Все последующие статичные слои поверх видео всегда растрируются с `opaque = false`,
/// чтобы не затирать уже наложенный живой видеокадр.
fn fill_initial_backdrop(out: &mut [u8], transparent_background: bool) {
    if transparent_background {
        out.fill(0);
    } else {
        for px in out.chunks_exact_mut(4) {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            px[3] = 255;
        }
    }
}

/// Подготовить и отрендерить уникальные сцены таймлайна в буферы RGBA (для небольших тестов;
/// с защитой по памяти). Реальный экспорт использует потоковый [`SceneFrameCache`].
pub fn render_movie_scenes(
    doc: &Document,
    fonts: &FontLibrary,
    timeline: &timeline::MovieTimeline,
    width: u32,
    height: u32,
    transparent_background: bool,
) -> Result<HashMap<timeline::SceneKey, Vec<u8>>, InteropError> {
    let mut keys = Vec::new();
    for seg in &timeline.segments {
        match &seg.kind {
            timeline::SegmentKind::Hold(k) => keys.push(*k),
            timeline::SegmentKind::LineDrawBuild { base_key, .. }
            | timeline::SegmentKind::GalleryBuild { base_key, .. } => keys.push(*base_key),
            timeline::SegmentKind::Transition { from, to, .. } => {
                keys.push(*from);
                keys.push(*to);
            }
            timeline::SegmentKind::ShowSlide { .. } => {}
        }
    }
    keys.sort_unstable();
    keys.dedup();
    let frame_bytes = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| InteropError::Write("переполнение размера кадра".into()))?;
    if keys.len().saturating_mul(frame_bytes) > MAX_SCENE_CACHE_BYTES {
        return Err(InteropError::Write(format!(
            "слишком много сцен ({}) для буфера целиком в памяти (предел {} МБ)",
            keys.len(),
            MAX_SCENE_CACHE_BYTES / (1024 * 1024)
        )));
    }
    let mut cache = SceneFrameCache::new(doc, fonts, timeline, width, height, transparent_background)?;
    let mut rendered = HashMap::with_capacity(keys.len());
    for key in keys {
        let buf = cache.get_rgba(key)?;
        rendered.insert(key, (*buf).clone());
    }
    Ok(rendered)
}

/// Экспортировать презентацию в видеофайл по пути `path` (атомарно через временный файл).
pub fn export_movie_to_path(
    doc: &Document,
    fonts: &FontLibrary,
    options: &MovieOptions,
    path: &Path,
) -> Result<MovieExportStats, InteropError> {
    let cancel = AtomicBool::new(false);
    export_movie_with_control(doc, fonts, options, path, &cancel, None)
}

/// Экспортировать презентацию в видеофайл с поддержкой отмены (`cancel`) и отчёта о прогрессе (`0.0..=1.0`).
pub fn export_movie_with_control(
    doc: &Document,
    fonts: &FontLibrary,
    options: &MovieOptions,
    path: &Path,
    cancel: &AtomicBool,
    on_progress: Option<&mut dyn FnMut(f32)>,
) -> Result<MovieExportStats, InteropError> {
    export_movie_with_show(doc, fonts, options, path, cancel, on_progress, None)
}

/// Экспорт фильма; сборки и действия слайдов снимаются с показа `show`. Без показа слайд
/// с такими анимациями — ошибка: фильм без анимаций молча не выходит.
pub fn export_movie_with_show(
    doc: &Document,
    fonts: &FontLibrary,
    options: &MovieOptions,
    path: &Path,
    cancel: &AtomicBool,
    on_progress: Option<&mut dyn FnMut(f32)>,
    mut show: Option<&mut (dyn show_frames::ShowFrameSource + '_)>,
) -> Result<MovieExportStats, InteropError> {
    if cancel.load(Ordering::Relaxed) {
        return Err(InteropError::Write("экспорт фильма отменён".into()));
    }
    let (color_space, transparent) = validate_movie_options(options)?;
    let ext = validate_movie_output_path(path, options.codec, transparent)?;
    let (width, height) = resolve_movie_dimensions(doc.presentation.slide_size, options.resolution)?;
    let timeline = timeline::plan_movie_timeline_with_show(doc, options, show.as_deref_mut())?;
    if show.is_none() {
        let mut shown: Vec<usize> = timeline.segments.iter().filter_map(|s| match &s.kind {
            timeline::SegmentKind::Hold(k) => Some(k.slide_index),
            _ => None,
        }).collect();
        shown.dedup();
        show_frames::require_show(doc, &shown)?;
    }
    if timeline.duration_ms == 0 || timeline.segments.is_empty() {
        return Err(InteropError::Write("в выбранном диапазоне нет показываемых слайдов".into()));
    }
    if timeline.duration_ms > MAX_MOVIE_DURATION_MS {
        return Err(InteropError::Write("фильм длиннее 2 часов — уменьшите задержки или диапазон слайдов".into()));
    }

    let mut scene_cache = SceneFrameCache::new(doc, fonts, &timeline, width, height, transparent)?;
    let media_plan = media_plan::MovieMediaPlan::build(doc, &timeline);
    let (audio_mixer, audio_warnings) =
        audio::MovieAudioMixer::build_with_plan_and_warnings(doc, options, timeline.duration_ms, &media_plan)?;

    #[cfg(target_os = "macos")]
    {
        let mut video_source = avfoundation::AvVideoFrameSource::new(doc, &media_plan, width, height)?;
        avfoundation::write_movie_file(
            path,
            &ext,
            width,
            height,
            options.codec,
            color_space,
            transparent,
            &timeline,
            &media_plan,
            &mut scene_cache,
            &mut video_source,
            audio_mixer.as_ref(),
            audio_warnings,
            cancel,
            on_progress,
            show,
        )
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (ext, color_space, &mut scene_cache, audio_mixer, audio_warnings, on_progress, show);
        Err(InteropError::Write(
            "экспорт в фильм поддерживается только на macOS (системный AVFoundation)".into(),
        ))
    }
}

#[cfg(test)]
mod motion_blur_tests {
    use super::*;

    #[test]
    fn моменты_кадра_вокруг_него_на_0_7_от_1_60_с_и_внутри_отрезка() {
        let m = motion_blur_moments(1000.0, 0.0, 5000.0);
        assert!((m[0] - (1000.0 - MOTION_BLUR_SHUTTER_MS / 2.0)).abs() < 1e-9);
        assert!((m[MOTION_BLUR_SAMPLES - 1] - (1000.0 + MOTION_BLUR_SHUTTER_MS / 2.0)).abs() < 1e-9);
        assert!((MOTION_BLUR_SHUTTER_MS - 11.667).abs() < 0.01);
        let edge = motion_blur_moments(2.0, 0.0, 5000.0);
        assert_eq!(edge[0], 0.0);
        assert!(edge.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn кадр_с_выдержкой_среднее_моментов() {
        let mut avg = ShutterAverage::new();
        for v in [0u8, 255, 255, 255] {
            avg.add(&[v, 10, 0, 255]);
        }
        let mut out = [0u8; 4];
        avg.finish(&mut out);
        assert_eq!(out, [191, 10, 0, 255]);
        avg.add(&[7, 7, 7, 7]);
        avg.finish(&mut out);
        assert_eq!(out, [7, 7, 7, 7]);
    }

    #[test]
    fn по_умолчанию_фильм_без_размывания_и_окно_экспорта_его_не_задаёт() {
        assert!(!MovieOptions::default().motion_blur);
        let o: MovieOptions = serde_json::from_value(serde_json::json!({ "motionBlur": true })).unwrap();
        assert!(!o.motion_blur);
    }
}

#[cfg(test)]
mod gallery_movie_tests {
    use super::*;
    use mk_model::{
        Color, Fill, Frame, GalleryDirection, GalleryImage, GalleryObject, GalleryTransition,
        Slide, SlideObject,
    };

    fn solid_png(rgb: [u8; 3]) -> Vec<u8> {
        let mut buf = Vec::new();
        image::RgbImage::from_pixel(32, 32, image::Rgb(rgb))
            .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .unwrap();
        buf
    }

    fn doc_with_gallery(transition: GalleryTransition) -> Document {
        use std::sync::Arc;
        use mk_model::{LayoutId, MediaLibrary};
        let mut p = mk_themes::new_presentation(mk_themes::default_theme());
        p.slide_size = mk_model::Size::new(800.0, 400.0);
        let mut media = MediaLibrary::default();
        let red = media.insert(solid_png([230, 30, 30]), "image/png", Some((32, 32)));
        let blue = media.insert(solid_png([30, 60, 230]), "image/png", Some((32, 32)));
        let mut g = GalleryObject::new();
        g.transition = transition;
        g.images = vec![GalleryImage::new(red), GalleryImage::new(blue)];
        let obj = SlideObject::gallery(Frame::new(200.0, 100.0, 400.0, 200.0), g);
        let mut slide = Slide::new(LayoutId::from("blank"));
        slide.background = Some(Fill::Solid { color: Color::rgb(255, 255, 255) });
        slide.objects.push(obj);
        p.slides = vec![Arc::new(slide)];
        Document { presentation: p, media }
    }

    #[test]
    fn gallery_timeline_segments_match_transition_kind() {
        let opts = MovieOptions::default();

        // None (замер kn-none.mov: 5,03 с, 151 кадр, статично) — стадий смены кадра нет.
        let tl_none = timeline::plan_movie_timeline(&doc_with_gallery(GalleryTransition::None), &opts).unwrap();
        assert!(!tl_none.segments.iter().any(|s| matches!(s.kind, timeline::SegmentKind::GalleryBuild { .. })));
        assert!(tl_none.stages_for(0, 0).is_none());
        assert_eq!(tl_none.segments.len(), 1);
        assert_eq!(tl_none.duration_ms, 5000);

        // Appear (замер kn-appear.mov: 7,07 с = 2,00 с build_delay + 5,00 с slide_delay,
        // мгновенное переключение красный → синий ровно на 2,00 с).
        let tl_app = timeline::plan_movie_timeline(&doc_with_gallery(GalleryTransition::Appear), &opts).unwrap();
        assert!(tl_app.stages_for(0, 0).is_some());
        assert!(tl_app.stages_for(0, 1).is_some());
        assert!(tl_app.stages_for(0, 2).is_none());
        assert!(!tl_app.segments.iter().any(|s| matches!(s.kind, timeline::SegmentKind::GalleryBuild { .. })));
        assert_eq!(tl_app.segments.len(), 2);
        assert_eq!((tl_app.segments[0].start_ms, tl_app.segments[0].end_ms), (0, 2000));
        assert_eq!((tl_app.segments[1].start_ms, tl_app.segments[1].end_ms), (2000, 7000));
        assert_eq!(tl_app.duration_ms, 7000);

        // MoveIn / Dissolve / FadeAndMove — между стадиями вставляется отрезок GalleryBuild нужной длины.
        for tr in [
            GalleryTransition::Dissolve { duration_ms: 500 },
            GalleryTransition::MoveIn { duration_ms: 600, direction: GalleryDirection::Right },
            GalleryTransition::FadeAndMove { duration_ms: 800, direction: GalleryDirection::Left, travel_distance: 50.0 },
        ] {
            let expected_ms = u64::from(tr.duration_ms());
            let tl = timeline::plan_movie_timeline(&doc_with_gallery(tr.clone()), &opts).unwrap();
            let builds: Vec<_> = tl
                .segments
                .iter()
                .filter_map(|s| match &s.kind {
                    timeline::SegmentKind::GalleryBuild { items, .. } => Some((s.end_ms - s.start_ms, items)),
                    _ => None,
                })
                .collect();
            assert_eq!(builds.len(), 1, "должен быть один сегмент GalleryBuild для {tr:?}");
            assert_eq!(builds[0].0, expected_ms);
            assert_eq!(builds[0].1.len(), 1);
            assert_eq!((builds[0].1[0].from_index, builds[0].1[0].to_index), (0, 1));
            assert_eq!(tl.duration_ms, 7000 + expected_ms);
        }
    }

    #[test]
    fn render_gallery_build_frame_produces_distinct_frames_across_slide() {
        let tr = GalleryTransition::MoveIn { duration_ms: 500, direction: GalleryDirection::Left };
        let doc = doc_with_gallery(tr);
        let opts = MovieOptions::default();
        let tl = timeline::plan_movie_timeline(&doc, &opts).unwrap();
        let fonts = FontLibrary::bundled_only();
        let mut cache = SceneFrameCache::new(&doc, &fonts, &tl, 400, 200, false).unwrap();

        let (base_key, items) = tl
            .segments
            .iter()
            .find_map(|s| match &s.kind {
                timeline::SegmentKind::GalleryBuild { base_key, items } => Some((*base_key, items.clone())),
                _ => None,
            })
            .expect("GalleryBuild сегмент");

        let mut f_mid = Vec::new();
        cache.render_gallery_build_frame(base_key, &items, 250.0, &mut f_mid).unwrap();
        let px = |x: u32, y: u32| -> [u8; 3] {
            let i = ((y * 400 + x) * 4) as usize;
            [f_mid[i], f_mid[i + 1], f_mid[i + 2]]
        };
        // В масштабе 0.5 (400×200): на 50 % красный уходит влево (x ∈ [0, 150]),
        // синий въезжает справа (x ∈ [250, 400]), между ними (x = 200) — белый фон слайда.
        assert!(px(50, 100)[0] > 180, "уходящий красный у левого края слайда: {:?}", px(50, 100));
        assert_eq!(px(200, 100), [255, 255, 255], "зазор по центру — белый фон слайда");
        assert!(px(350, 100)[2] > 180, "входящий синий у правого края слайда: {:?}", px(350, 100));
    }

    #[test]
    fn appear_gallery_switches_frame_at_build_delay_matching_keynote() {
        // Замер живого kn-appear.mov в Keynote 14.5 (build_delay=2.0 с, slide_delay=5.0 с):
        // до 2,00 с держится первый кадр (красный), на 2,00 с мгновенно сменяется на второй (синий),
        // общая длина 7,00 с (210–212 кадров при 30 fps).
        let opts = MovieOptions {
            playback: MoviePlayback::SelfPlaying { slide_delay_s: 5.0, build_delay_s: 2.0 },
            ..MovieOptions::default()
        };
        let doc = doc_with_gallery(GalleryTransition::default());
        let tl = timeline::plan_movie_timeline(&doc, &opts).unwrap();
        assert_eq!(tl.duration_ms, 7000);
        let fonts = FontLibrary::bundled_only();
        let mut cache = SceneFrameCache::new(&doc, &fonts, &tl, 400, 200, false).unwrap();

        let seg_before = tl.segment_at(1000.0).unwrap();
        let seg_after = tl.segment_at(2000.0).unwrap();
        let (timeline::SegmentKind::Hold(k0), timeline::SegmentKind::Hold(k1)) =
            (&seg_before.kind, &seg_after.kind)
        else {
            panic!("для Появления оба сегмента должны быть Hold без плавного GalleryBuild");
        };
        let f0 = cache.get_rgba(*k0).unwrap();
        let f1 = cache.get_rgba(*k1).unwrap();
        let mid = ((100 * 400 + 200) * 4) as usize;
        assert!(f0[mid] > 180 && f0[mid + 2] < 80, "на 1,00 с должен быть красный кадр: {:?}", &f0[mid..mid + 3]);
        assert!(f1[mid + 2] > 180 && f1[mid] < 80, "на 2,00 с должен быть синий кадр: {:?}", &f1[mid..mid + 3]);
    }

    #[test]
    fn gallery_action_build_reorders_movie_stages_in_place() {
        use std::sync::Arc;
        use mk_model::{Build, BuildDelivery, BuildEffect, BuildId, BuildPhase, BuildTrigger, ShapeGeometry};
        let mut doc = doc_with_gallery(GalleryTransition::Dissolve { duration_ms: 500 });
        let gal_id = doc.presentation.slides[0].objects[0].id.clone();
        let shape = SlideObject::shape(Frame::new(20.0, 20.0, 100.0, 100.0), ShapeGeometry::Rectangle, Fill::None);
        let shape_id = shape.id.clone();
        let s = Arc::make_mut(&mut doc.presentation.slides[0]);
        s.objects.push(shape);
        let b_shape = Build {
            id: BuildId::from("b-shape"),
            object: shape_id.clone(),
            phase: BuildPhase::In,
            effect: BuildEffect::Dissolve,
            trigger: BuildTrigger::OnClick,
            duration_ms: 500,
            delivery: BuildDelivery::AllAtOnce,
            range: None,
            text_animation: None,
        };
        let b_gal = Build {
            id: BuildId::from("b-gal"),
            object: gal_id.clone(),
            phase: BuildPhase::Action,
            effect: BuildEffect::Dissolve,
            trigger: BuildTrigger::OnClick,
            duration_ms: 500,
            delivery: BuildDelivery::AllAtOnce,
            range: None,
            text_animation: None,
        };

        // 1) Галерея ПЕРВОЙ (Порядок = 1), фигура второй: на стадии 1 кадр уже переключён, фигура ещё скрыта.
        s.builds = vec![b_gal.clone(), b_shape.clone()];
        let stages_first = timeline::build_stages_for_slide(&doc.presentation.slides[0]);
        assert_eq!(stages_first.len(), 3);
        assert!(stages_first[1].hidden.contains(&shape_id.0), "фигура ещё скрыта после первого шага галереи");
        assert!(stages_first[1].hidden.contains(&format!("{}$i0", gal_id.as_str())), "первый кадр галереи уже сменился");
        assert!(!stages_first[1].hidden.contains(&format!("{}$i1", gal_id.as_str())));

        // 2) Фигура первой, галерея ВТОРОЙ (Порядок = 2): на стадии 1 фигура уже видна, галерея ещё на 1-м кадре.
        Arc::make_mut(&mut doc.presentation.slides[0]).builds = vec![b_shape, b_gal];
        let stages_second = timeline::build_stages_for_slide(&doc.presentation.slides[0]);
        assert_eq!(stages_second.len(), 3);
        assert!(!stages_second[1].hidden.contains(&shape_id.0), "фигура уже появилась на первом шаге");
        assert!(stages_second[1].hidden.contains(&format!("{}$i1", gal_id.as_str())), "галерея ещё ждёт второго шага");
    }

    #[test]
    fn gallery_individual_frame_builds_interleave_with_shape_and_auto_triggers() {
        use std::sync::Arc;
        use mk_model::{Build, BuildDelivery, BuildEffect, BuildId, BuildPhase, BuildTrigger, GalleryImage, ObjectContent, ShapeGeometry};
        let mut doc = doc_with_gallery(GalleryTransition::Dissolve { duration_ms: 500 });
        let img3 = solid_png([40, 180, 70]);
        let m3 = doc.media.insert(img3, "image/png", Some((32, 32)));
        let shape = SlideObject::shape(Frame::new(20.0, 20.0, 100.0, 100.0), ShapeGeometry::Rectangle, Fill::None);
        let shape_id = shape.id.clone();
        let gal_id = doc.presentation.slides[0].objects[0].id.clone();
        let s = Arc::make_mut(&mut doc.presentation.slides[0]);
        if let ObjectContent::Gallery(g) = &mut s.objects[0].content {
            g.images.push(GalleryImage::new(m3));
        }
        s.objects.push(shape);
        let mk_gal = |id: &str, trigger: BuildTrigger| Build {
            id: BuildId::from(id),
            object: gal_id.clone(),
            phase: BuildPhase::Action,
            effect: BuildEffect::Dissolve,
            trigger,
            duration_ms: 500,
            delivery: BuildDelivery::AllAtOnce,
            range: None,
            text_animation: None,
        };
        let b_shape = Build {
            id: BuildId::from("b-sh"),
            object: shape_id.clone(),
            phase: BuildPhase::In,
            effect: BuildEffect::Dissolve,
            trigger: BuildTrigger::OnClick,
            duration_ms: 500,
            delivery: BuildDelivery::AllAtOnce,
            range: None,
            text_animation: None,
        };

        // Порядок: [кадр 0->1, фигура, кадр 1->2] — 4 стадии (0..=3).
        s.builds = vec![mk_gal("g-1", BuildTrigger::OnClick), b_shape.clone(), mk_gal("g-2", BuildTrigger::OnClick)];
        let stages = timeline::build_stages_for_slide(&doc.presentation.slides[0]);
        assert_eq!(stages.len(), 4);
        assert!(!stages[1].hidden.contains(&format!("{}$i1", gal_id.as_str())));
        assert!(stages[1].hidden.contains(&shape_id.0));
        assert!(stages[1].hidden.contains(&format!("{}$i2", gal_id.as_str())));
        assert!(!stages[2].hidden.contains(&shape_id.0));
        assert!(!stages[2].hidden.contains(&format!("{}$i1", gal_id.as_str())));
        assert!(stages[2].hidden.contains(&format!("{}$i2", gal_id.as_str())));
        assert!(!stages[3].hidden.contains(&format!("{}$i2", gal_id.as_str())));
        assert!(stages[3].hidden.contains(&format!("{}$i1", gal_id.as_str())));
        assert!(!stages[3].hidden.contains(&shape_id.0));

        // Кадр 1->2 «После предыдущей» объединяется в один клик-шаг с фигурой (3 стадии).
        Arc::make_mut(&mut doc.presentation.slides[0]).builds = vec![
            mk_gal("g-1", BuildTrigger::OnClick),
            b_shape,
            mk_gal("g-2", BuildTrigger::AfterPrevious { delay_ms: 200 }),
        ];
        let chained = timeline::build_stages_for_slide(&doc.presentation.slides[0]);
        assert_eq!(chained.len(), 3);
        assert!(!chained[2].hidden.contains(&shape_id.0));
        assert!(!chained[2].hidden.contains(&format!("{}$i2", gal_id.as_str())));
    }
}
