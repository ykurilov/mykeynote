//! «Файл › Уменьшить размер файла…», как у Keynote: крупные картинки
//! уменьшаются до размера, в котором их видно на слайдах (с запасом вдвое для
//! экранов Retina). Обрезка и «Мгновенная альфа» заданы долями картинки, поэтому
//! после уменьшения всё стоит на прежних местах. Картинки, чей вид зависит от
//! числа пикселей («Исходный размер», «Мозаика», свои маркеры, заливки ячеек),
//! не трогаются, как и GIF, WebP и SVG.
use std::collections::HashMap;
use std::io::Cursor;

use mk_model::*;

pub use crate::file_size_media::{
    apply_media_plan, apply_media_plan_to_presentation, estimate_media_reduction,
    export_timeout_for_duration_sec, insert_media_plan_entries, reduce_media,
    still_valid_media_plan, trim_wav_bytes, video_needs_reencode, MediaEstimate, MediaReducePlan,
    MovieReduceFormat, MovieReduceQuality, ReduceFileSizeOptions,
};

/// Пикселей картинки на точку слайда после уменьшения: запас для Retina.
const PIXELS_PER_POINT: f64 = 2.0;
/// Уменьшать, только если сторона становится меньше хотя бы на пятую часть.
const WORTH_SCALE: f64 = 0.8;
/// Качество JPEG после уменьшения.
const JPEG_QUALITY: u8 = 90;

/// Сколько весит файл сейчас и сколько будет весить после уменьшения.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct FileSizeEstimate {
    /// Байт в файле сейчас.
    #[ts(type = "number")]
    pub current: u64,
    /// Байт после уменьшения; равен `current`, если уменьшать нечего.
    #[ts(type = "number")]
    pub reduced: u64,
    /// Сколько картинок станет меньше.
    pub images: u32,
    /// Сколько фильмов станет меньше (обрезка и/или перекодирование).
    pub movies: u32,
    /// Сколько аудиофайлов станет меньше (обрезка и/или сжатие).
    pub audio: u32,
}

/// Сколько элементов каждого вида уменьшено (и сколько не удалось перекодировать) — для агента, UI и тестов.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct ReduceFileSizeCounts {
    pub images: u32,
    pub movies: u32,
    pub audio: u32,
    pub failed_movies: u32,
    pub failed_audio: u32,
}

impl ReduceFileSizeCounts {
    pub fn total(self) -> u32 {
        self.images + self.movies + self.audio
    }

    pub fn has_failures(self) -> bool {
        self.failed_movies > 0 || self.failed_audio > 0
    }
}

/// Замена картинки: прежний id → уменьшенный файл.
pub type MediaReplacement = (MediaId, MediaEntry);

/// Полный план уменьшения файла: картинки + фильмы и аудио.
#[derive(Clone, Debug, Default)]
pub struct ReducePlan {
    pub images: Vec<MediaReplacement>,
    pub media: MediaReducePlan,
}

impl ReducePlan {
    pub fn is_empty(&self) -> bool {
        self.images.is_empty() && self.media.is_empty()
    }

    pub fn counts(&self) -> ReduceFileSizeCounts {
        ReduceFileSizeCounts {
            images: self.images.len() as u32,
            movies: self.media.movies,
            audio: self.media.audio,
            failed_movies: self.media.failed_movies,
            failed_audio: self.media.failed_audio,
        }
    }
}

/// Уменьшенные копии крупных картинок документа.
pub fn smaller_images(doc: &Document) -> Vec<MediaReplacement> {
    let mut out = Vec::new();
    for (id, need) in needed_sizes(&doc.presentation) {
        let Need::Points(width, height) = need else { continue };
        let Some(entry) = doc.media.get(&id) else { continue };
        if let Some(smaller) = shrink(entry, width * PIXELS_PER_POINT, height * PIXELS_PER_POINT) {
            out.push((id, smaller));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Документ с уменьшенными картинками (для «Уменьшить копию…» и оценки).
pub fn with_smaller_images(doc: &Document, replacements: &[MediaReplacement]) -> Document {
    let mut media = doc.media.clone();
    for (_, entry) in replacements {
        media.insert(entry.bytes.to_vec(), &entry.info.mime, entry.info.pixel_size);
    }
    Document { presentation: replace_media(&doc.presentation, replacements), media }
}

/// Замены, ещё верные для `now`: документ мог измениться, пока картинки уменьшались
/// без блокировки, — остаются только те, чьи картинки видны так же, как в `before`.
pub fn still_needed(before: &Presentation, now: &Presentation, replacements: &[MediaReplacement]) -> Vec<MediaReplacement> {
    let (was, is) = (needed_sizes(before), needed_sizes(now));
    replacements.iter().filter(|(id, _)| was.get(id).is_some_and(|n| is.get(id) == Some(n))).cloned().collect()
}

/// Презентация, в которой ссылки на прежние картинки ведут на уменьшенные.
pub fn replace_media(p: &Presentation, replacements: &[MediaReplacement]) -> Presentation {
    if replacements.is_empty() {
        return p.clone();
    }
    let map: HashMap<&str, &str> = replacements.iter().map(|(old, new)| (old.0.as_str(), new.info.id.0.as_str())).collect();
    let mut value = serde_json::to_value(p).expect("презентация всегда пишется в JSON");
    replace_strings(&mut value, &map);
    serde_json::from_value(value).expect("замена id картинок не ломает презентацию")
}

fn replace_strings(value: &mut serde_json::Value, map: &HashMap<&str, &str>) {
    match value {
        serde_json::Value::String(s) => {
            if let Some(new) = map.get(s.as_str()) {
                *s = (*new).to_string();
            }
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(|v| replace_strings(v, map)),
        serde_json::Value::Object(fields) => fields.values_mut().for_each(|v| replace_strings(v, map)),
        _ => {}
    }
}

/// Размер файла документа в байтах — так, как его запишет «Сохранить».
pub fn file_bytes(doc: &Document) -> u64 {
    let mut out = Cursor::new(Vec::new());
    mk_format::write_document(doc, &mut out).map(|_| out.into_inner().len() as u64).unwrap_or(0)
}

/// Оценка для окна «Уменьшение размера файла» по настройкам по умолчанию.
pub fn estimate(doc: &Document) -> (FileSizeEstimate, Vec<MediaReplacement>) {
    estimate_with(doc, ReduceFileSizeOptions::default())
}

/// Оценка для окна «Уменьшение размера файла» с заданными настройками картинок, фильмов и аудио.
pub fn estimate_with(doc: &Document, options: ReduceFileSizeOptions) -> (FileSizeEstimate, Vec<MediaReplacement>) {
    let current = file_bytes(doc);
    let replacements = if options.shrink_images { smaller_images(doc) } else { Vec::new() };
    let after_images = if replacements.is_empty() {
        current
    } else {
        file_bytes(&with_smaller_images(doc, &replacements)).min(current)
    };
    let media_est = estimate_media_reduction(doc, options);
    let reduced = after_images.saturating_sub(media_est.saved_bytes).min(current);
    (
        FileSizeEstimate {
            current,
            reduced,
            images: replacements.len() as u32,
            movies: media_est.movies,
            audio: media_est.audio,
        },
        replacements,
    )
}

/// Собрать полный план уменьшения (картинки + фильмы + аудио) без блокировки документа.
pub fn build_reduce_plan(doc: &Document, options: ReduceFileSizeOptions) -> ReducePlan {
    let images = if options.shrink_images { smaller_images(doc) } else { Vec::new() };
    let media = reduce_media(doc, options);
    ReducePlan { images, media }
}

/// Отфильтровать план на случай, если документ изменился во время сжатия в фоне,
/// и пересчитать условие «файл действительно стал меньше».
pub fn still_valid_plan(before: &Presentation, now: &Document, plan: &ReducePlan) -> ReducePlan {
    ReducePlan {
        images: still_needed(before, &now.presentation, &plan.images),
        media: still_valid_media_plan(now, &plan.media),
    }
}

/// Документ с применённым планом уменьшения (для «Уменьшить копию…»).
pub fn with_reduce_plan(doc: &Document, plan: &ReducePlan) -> Document {
    let mut next = with_smaller_images(doc, &plan.images);
    apply_media_plan(&mut next.presentation, &mut next.media, &plan.media);
    next
}

/// Какой величины картинку видно на слайдах.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Need {
    /// Вся картинка (до обрезки) занимает столько точек слайда.
    Points(f64, f64),
    /// Не уменьшать.
    Keep,
}

impl Need {
    fn merge(self, other: Need) -> Need {
        match (self, other) {
            (Need::Points(w1, h1), Need::Points(w2, h2)) => Need::Points(w1.max(w2), h1.max(h2)),
            _ => Need::Keep,
        }
    }
}

fn needed_sizes(p: &Presentation) -> HashMap<MediaId, Need> {
    let mut needs: HashMap<MediaId, Need> = HashMap::new();
    let mut add = |id: &MediaId, need: Need| {
        let merged = needs.get(id).map_or(need, |n| n.merge(need));
        needs.insert(id.clone(), merged);
    };
    let slide = (p.slide_size.width, p.slide_size.height);
    let backgrounds = std::iter::once(&p.theme.background).chain(p.theme.layouts.iter().filter_map(|l| l.background.as_ref())).chain(p.slides.iter().filter_map(|s| s.background.as_ref()));
    for fill in backgrounds {
        fill_need(fill, slide, &mut add);
    }
    let objects = p.theme.layouts.iter().flat_map(|l| l.objects.iter()).chain(p.slides.iter().flat_map(|s| s.objects.iter()));
    for o in objects {
        object_need(o, &mut add);
    }
    // Остальные ссылки (маркеры, ячейки, звук) — как есть.
    let doc = Document { presentation: p.clone(), media: MediaLibrary::default() };
    for id in doc.referenced_media() {
        if !needs.contains_key(&id) {
            needs.insert(id, Need::Keep);
        }
    }
    needs
}

fn fill_need(fill: &Fill, (width, height): (f64, f64), add: &mut impl FnMut(&MediaId, Need)) {
    if let Fill::Image { media, fit, .. } = fill {
        let need = match fit {
            ImageFit::Cover | ImageFit::Contain | ImageFit::Stretch => Need::Points(width, height),
            ImageFit::Original | ImageFit::Tile => Need::Keep,
        };
        add(media, need);
    }
}

fn object_need(o: &SlideObject, add: &mut impl FnMut(&MediaId, Need)) {
    let size = (o.frame.width.abs(), o.frame.height.abs());
    match &o.content {
        ObjectContent::Image(image) => {
            let crop = image.crop.unwrap_or(Crop { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 });
            let shown_w = (1.0 - crop.left - crop.right).max(0.01);
            let shown_h = (1.0 - crop.top - crop.bottom).max(0.01);
            add(&image.media, Need::Points(size.0 / shown_w, size.1 / shown_h));
        }
        ObjectContent::Shape(s) => {
            fill_need(&s.fill, size, add);
            for id in s.text.iter().flat_map(|t| t.bullet_media()) {
                add(id, Need::Keep);
            }
        }
        ObjectContent::Text(t) => {
            fill_need(&t.fill, size, add);
            for id in t.text.bullet_media() {
                add(id, Need::Keep);
            }
        }
        ObjectContent::Group(g) => g.objects.iter().for_each(|child| object_need(child, add)),
        _ => {
            for id in o.media_refs() {
                add(id, Need::Keep);
            }
        }
    }
}

/// Уменьшенная копия картинки, если она заметно больше нужного и файл станет легче.
fn shrink(entry: &MediaEntry, max_width: f64, max_height: f64) -> Option<MediaEntry> {
    let format = match entry.info.mime.as_str() {
        "image/png" => image::ImageFormat::Png,
        "image/jpeg" => image::ImageFormat::Jpeg,
        _ => return None,
    };
    // Размер и пиксели — прямо по EXIF, как в окне: уменьшенный снимок с телефона не ложится боком.
    let (width, height) = mk_model::picture_pixel_size(&entry.bytes, &entry.info.mime)?;
    if width == 0 || height == 0 || max_width <= 0.0 || max_height <= 0.0 {
        return None;
    }
    let scale = (max_width / width as f64).max(max_height / height as f64);
    if scale >= WORTH_SCALE {
        return None;
    }
    let (new_w, new_h) = (((width as f64 * scale).round() as u32).max(1), ((height as f64 * scale).round() as u32).max(1));
    // Цветовой профиль (Display P3 у iPhone) сохраняется: без него яркие цвета блекнут.
    let mk_model::UprightPicture { image: img, icc_profile } = mk_model::decode_upright_with_profile(&entry.bytes)?;
    let small = img.resize_exact(new_w, new_h, image::imageops::FilterType::Lanczos3);
    let bytes = match format {
        image::ImageFormat::Jpeg => mk_model::encode_jpeg(&small, JPEG_QUALITY, icc_profile)?,
        _ => mk_model::encode_png(&small, icc_profile)?,
    };
    if bytes.len() as u64 >= entry.info.byte_len {
        return None;
    }
    // У картинок из PDF в `pixel_size` пункты, а не пиксели: их оставляем.
    let pixel_size = if entry.info.pixel_size == Some((width, height)) { Some((new_w, new_h)) } else { entry.info.pixel_size };
    let id = MediaId::for_bytes(&bytes);
    Some(MediaEntry::new(MediaInfo { id, mime: entry.info.mime.clone(), pixel_size, duration_ms: entry.info.duration_ms, byte_len: bytes.len() as u64, point_size: None, }, bytes.into()))
}
