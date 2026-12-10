//! Системный macOS AVFoundation кодировщик фильмов (`AVAssetWriter` + `CVPixelBufferPool` +
//! `CMSampleBuffer` аудио) и декодер аудио (`AVAssetReader`) — без `ffmpeg`.
//!
//! Гарантии надёжности:
//! - RAII-страж `WriterGuard` вызывает `cancelWriting()` на любом раннем выходе и `TempFileGuard`
//!   удаляет временный файл, не повреждая прежний файл по пути `path`;
//! - видео и аудио чередуются по времени презентации, чтобы интерливер `AVAssetWriter` не
//!   подвисал на длинных (≥60 с) фильмах со звуком;
//! - кадры рендерятся по требованию через ограниченный LRU-кэш `SceneFrameCache`, а для
//!   подряд идущих кадров удержания (`Hold`) переиспользуется один `CVPixelBuffer` из пула адаптера;
//! - проверка `cancel` на каждом видеокадре и аудиочанке и плавные уведомления о прогрессе.
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::{c_char, c_void, CStr};
use std::path::{Path, PathBuf};
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use block2::RcBlock;
use mk_model::{Document, MediaId, ObjectId};
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2_av_foundation::{
    AVAsset, AVAssetReader, AVAssetReaderTrackOutput, AVAssetWriter, AVAssetWriterInput,
    AVAssetWriterInputPixelBufferAdaptor, AVAssetWriterStatus, AVFileTypeAppleM4V,
    AVFileTypeMPEG4, AVFileTypeQuickTimeMovie, AVMediaTypeAudio, AVMediaTypeVideo, AVURLAsset,
    AVVideoCodecKey, AVVideoCodecTypeAppleProRes422, AVVideoCodecTypeAppleProRes4444,
    AVVideoCodecTypeH264, AVVideoCodecTypeHEVC, AVVideoCodecTypeHEVCWithAlpha,
    AVVideoColorPrimariesKey, AVVideoColorPrimaries_ITU_R_2020, AVVideoColorPrimaries_ITU_R_709_2,
    AVVideoColorPropertiesKey, AVVideoCompressionPropertiesKey, AVVideoHeightKey,
    AVVideoProfileLevelKey, AVVideoTransferFunctionKey, AVVideoTransferFunction_ITU_R_2100_HLG,
    AVVideoTransferFunction_ITU_R_709_2, AVVideoTransferFunction_SMPTE_ST_2084_PQ, AVVideoWidthKey,
    AVVideoYCbCrMatrixKey, AVVideoYCbCrMatrix_ITU_R_2020, AVVideoYCbCrMatrix_ITU_R_709_2,
};
use objc2_core_audio_types::{
    AudioStreamBasicDescription, kAudioFormatFlagIsFloat, kAudioFormatFlagIsPacked,
    kAudioFormatFlagIsSignedInteger, kAudioFormatLinearPCM, kAudioFormatMPEG4AAC,
};
use objc2_core_foundation::{CFBoolean, CFRetained, CFString};
use objc2_core_media::{
    CMAudioFormatDescription, CMAudioFormatDescriptionCreate,
    CMAudioSampleBufferCreateReadyWithPacketDescriptions, CMBlockBuffer, CMFormatDescription,
    CMSampleBuffer, CMTime, CMTimeRange, kCMBlockBufferAssureMemoryNowFlag,
    kCMFormatDescriptionExtension_ContainsAlphaChannel,
};
use objc2_core_video::{
    kCVImageBufferColorPrimariesKey, kCVImageBufferColorPrimaries_ITU_R_709_2,
    kCVImageBufferTransferFunctionKey, kCVImageBufferTransferFunction_sRGB,
    kCVImageBufferYCbCrMatrixKey, kCVImageBufferYCbCrMatrix_ITU_R_2020,
    kCVImageBufferYCbCrMatrix_ITU_R_601_4, kCVImageBufferYCbCrMatrix_ITU_R_709_2,
    kCVPixelBufferHeightKey, kCVPixelBufferPixelFormatTypeKey, kCVPixelBufferWidthKey,
    kCVPixelFormatType_32BGRA, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, CVAttachmentMode,
    CVBuffer, CVPixelBuffer, CVPixelBufferCreate, CVPixelBufferGetBaseAddress,
    CVPixelBufferGetBaseAddressOfPlane, CVPixelBufferGetBytesPerRow,
    CVPixelBufferGetBytesPerRowOfPlane, CVPixelBufferGetHeight, CVPixelBufferGetHeightOfPlane,
    CVPixelBufferGetPlaneCount, CVPixelBufferGetWidth, CVPixelBufferGetWidthOfPlane,
    CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferPool,
    CVPixelBufferUnlockBaseAddress,
};
use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

use super::audio::{MovieAudioMixer, MOVIE_AUDIO_CHANNELS, MOVIE_AUDIO_RATE};
use super::media_plan::MovieMediaPlan;
use super::timeline::{blend_frames, MovieTimeline, SceneKey, SegmentKind};
use super::video::{
    compute_decode_target_size, reverse_window_budget_bytes, reverse_window_span_ms,
    slide_to_canvas_transform, DecodedVideoFrame, Nv12Frame, VideoFrameSource, YCbCrMatrix,
};
use super::show_frames::ShowFrameSource;
use super::{MovieCodec, MovieColorSpace, MovieExportStats, SceneFrameCache};
use crate::InteropError;

/// Ищет глобальный символ `CFStringRef` в загруженных системных фреймворках через `dlsym(RTLD_DEFAULT, …)`.
/// Не создаёт жёсткой привязки к символу на этапе загрузки бинарника:
/// если символа нет в текущей версии macOS, возвращает `None`.
fn lookup_cf_string_symbol(symbol: &'static CStr) -> Option<&'static NSString> {
    // На macOS `RTLD_DEFAULT` определён в `<dlfcn.h>` как `(void *)-2`.
    const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;
    extern "C" {
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }
    unsafe {
        let sym = dlsym(RTLD_DEFAULT, symbol.as_ptr());
        if sym.is_null() {
            return None;
        }
        let cf_ref = *(sym as *const *const CFString);
        if cf_ref.is_null() {
            return None;
        }
        Some(&*(cf_ref as *const NSString))
    }
}

/// Ожидание готовности входа `AVAssetWriterInput` (защита от вечного цикла при ошибке).
const READY_WAIT_TIMEOUT: Duration = Duration::from_secs(30);
/// Ожидание завершения финализации `AVAssetWriter`.
const FINISH_TIMEOUT: Duration = Duration::from_secs(120);
/// Порция аудиосэмплов в одном `CMSampleBuffer` (4096 стерео-фреймов ≈ 85 мс).
const AUDIO_CHUNK_FRAMES: usize = 4096;

/// RAII-страж временного файла: удаляет его при выходе по ошибке или панике.
struct TempFileGuard {
    path: PathBuf,
    keep: bool,
}

impl TempFileGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, keep: false }
    }

    fn keep(&mut self) {
        self.keep = true;
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if !self.keep {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// RAII-страж `AVAssetWriter`: гарантирует `cancelWriting()`, если запись не дошла до `Completed`.
struct WriterGuard<'a> {
    writer: &'a AVAssetWriter,
    started: bool,
    completed: bool,
}

impl<'a> WriterGuard<'a> {
    fn new(writer: &'a AVAssetWriter) -> Self {
        Self { writer, started: false, completed: false }
    }

    fn mark_started(&mut self) {
        self.started = true;
    }

    fn mark_completed(&mut self) {
        self.completed = true;
    }
}

impl Drop for WriterGuard<'_> {
    fn drop(&mut self) {
        if self.started && !self.completed {
            unsafe {
                self.writer.cancelWriting();
            }
        }
    }
}

/// RAII-страж блокировки базового адреса `CVPixelBuffer`.
struct PixelBufferLockGuard<'a> {
    pb: &'a CVPixelBuffer,
}

impl Drop for PixelBufferLockGuard<'_> {
    fn drop(&mut self) {
        unsafe {
            CVPixelBufferUnlockBaseAddress(self.pb, CVPixelBufferLockFlags(0));
        }
    }
}

/// Записать готовый таймлайн и смикшированный звук в файл `path` через `AVAssetWriter`.
/// Запись идёт во временный файл в той же папке с последующим атомарным переименованием.
#[allow(clippy::too_many_arguments)]
pub(super) fn write_movie_file(
    path: &Path,
    ext: &str,
    width: u32,
    height: u32,
    codec: MovieCodec,
    color_space: MovieColorSpace,
    transparent_background: bool,
    timeline: &MovieTimeline,
    media_plan: &MovieMediaPlan,
    scene_cache: &mut SceneFrameCache<'_>,
    video_source: &mut AvVideoFrameSource,
    audio_mixer: Option<&MovieAudioMixer>,
    warnings: Vec<String>,
    cancel: &AtomicBool,
    on_progress: Option<&mut dyn FnMut(f32)>,
    show: Option<&mut (dyn ShowFrameSource + '_)>,
) -> Result<MovieExportStats, InteropError> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !parent.exists() {
        std::fs::create_dir_all(parent)
            .map_err(|e| InteropError::Write(format!("не удалось создать папку {}: {e}", parent.display())))?;
    }

    // AVAssetWriter требует уникального несуществующего пути с нужным расширением.
    // На macOS у SystemTime микросекундный шаг, поэтому без монотонного счётчика
    // параллельные экспорты в одной папке внутри одного процесса могут совпасть по имени.
    static MOVIE_TMP_SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = MOVIE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(
        ".mykeynote-movie-{}-{}-{}.{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
        seq,
        ext
    );
    let tmp_path = parent.join(tmp_name);
    let _ = std::fs::remove_file(&tmp_path);
    let mut tmp_guard = TempFileGuard::new(tmp_path.clone());

    let stats = autoreleasepool(|_| {
        write_movie_inner(
            &tmp_path,
            ext,
            width,
            height,
            codec,
            color_space,
            transparent_background,
            timeline,
            media_plan,
            scene_cache,
            video_source,
            audio_mixer,
            warnings,
            cancel,
            on_progress,
            show,
        )
    })?;

    std::fs::rename(&tmp_path, path)
        .map_err(|e| InteropError::Write(format!("не удалось сохранить {}: {e}", path.display())))?;
    tmp_guard.keep();
    Ok(stats)
}

#[allow(clippy::too_many_arguments)]
fn write_movie_inner(
    out_path: &Path,
    ext: &str,
    width: u32,
    height: u32,
    codec: MovieCodec,
    color_space: MovieColorSpace,
    transparent_background: bool,
    timeline: &MovieTimeline,
    media_plan: &MovieMediaPlan,
    scene_cache: &mut SceneFrameCache<'_>,
    video_source: &mut AvVideoFrameSource,
    audio_mixer: Option<&MovieAudioMixer>,
    mut warnings: Vec<String>,
    cancel: &AtomicBool,
    mut on_progress: Option<&mut dyn FnMut(f32)>,
    mut show: Option<&mut (dyn ShowFrameSource + '_)>,
) -> Result<MovieExportStats, InteropError> {
    if cancel.load(Ordering::Relaxed) {
        return Err(InteropError::Write("экспорт фильма отменён".into()));
    }

    let path_str = out_path
        .to_str()
        .ok_or_else(|| InteropError::Write("некорректный путь UTF-8".into()))?;
    let ns_path = NSString::from_str(path_str);
    let url = NSURL::fileURLWithPath(&ns_path);

    // ProRes и прозрачный HEVC требуют контейнер QuickTime (.mov); иначе по расширению (.m4v / .mp4 / .mov).
    let file_type = unsafe {
        if codec.requires_mov(transparent_background) || ext == "mov" {
            AVFileTypeQuickTimeMovie
        } else if ext == "mp4" {
            AVFileTypeMPEG4
        } else {
            AVFileTypeAppleM4V
        }
        .ok_or_else(|| InteropError::Write("AVFoundation: отсутствует тип файла".into()))?
    };

    let writer = unsafe {
        AVAssetWriter::assetWriterWithURL_fileType_error(&url, file_type)
            .map_err(|e| InteropError::Write(format!("AVAssetWriter: {e}")))?
    };
    let mut writer_guard = WriterGuard::new(&writer);

    // Настройки видеокодека, цветового пространства (SDR / HLG / PQ) и профиля 10-бит HEVC Main10 для HDR.
    let codec_val = unsafe {
        match codec {
            MovieCodec::H264 => AVVideoCodecTypeH264,
            MovieCodec::Hevc if transparent_background => AVVideoCodecTypeHEVCWithAlpha,
            MovieCodec::Hevc => AVVideoCodecTypeHEVC,
            MovieCodec::ProRes422 => AVVideoCodecTypeAppleProRes422,
            MovieCodec::ProRes4444 => AVVideoCodecTypeAppleProRes4444,
        }
        .ok_or_else(|| InteropError::Write("AVFoundation: видеокодек недоступен".into()))?
    };

    let video_settings = build_video_settings(width, height, codec, codec_val, color_space, transparent_background)?;

    let media_video = unsafe {
        AVMediaTypeVideo.ok_or_else(|| InteropError::Write("нет AVMediaTypeVideo".into()))?
    };
    let video_input = unsafe {
        AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(media_video, Some(&video_settings))
    };
    unsafe {
        video_input.setExpectsMediaDataInRealTime(false);
    }

    // Ключи CoreVideo для аппаратного пула пиксельных буферов (`adaptor.pixelBufferPool()`).
    let adaptor_attrs: Retained<NSDictionary<NSString, AnyObject>> = unsafe {
        let k_fmt: &NSString = &*(kCVPixelBufferPixelFormatTypeKey as *const _ as *const NSString);
        let k_w: &NSString = &*(kCVPixelBufferWidthKey as *const _ as *const NSString);
        let k_h: &NSString = &*(kCVPixelBufferHeightKey as *const _ as *const NSString);
        let v_fmt = NSNumber::new_u32(kCVPixelFormatType_32BGRA);
        let v_w = NSNumber::new_u32(width);
        let v_h = NSNumber::new_u32(height);
        let keys: [&NSString; 3] = [k_fmt, k_w, k_h];
        let vals: [&AnyObject; 3] = [
            &*(Retained::as_ptr(&v_fmt) as *const AnyObject),
            &*(Retained::as_ptr(&v_w) as *const AnyObject),
            &*(Retained::as_ptr(&v_h) as *const AnyObject),
        ];
        NSDictionary::from_slices(&keys, &vals)
    };
    let adaptor = unsafe {
        AVAssetWriterInputPixelBufferAdaptor::assetWriterInputPixelBufferAdaptorWithAssetWriterInput_sourcePixelBufferAttributes(
            &video_input,
            Some(&adaptor_attrs),
        )
    };
    unsafe {
        writer.addInput(&video_input);
    }

    // Необязательный аудиовход (AAC 48 кГц 192 кбит/с).
    let total_audio_frames = audio_mixer.map_or(0, |m| m.total_frames());
    let has_audio = total_audio_frames > 0;
    let audio_input = if has_audio {
        let media_audio = unsafe {
            AVMediaTypeAudio.ok_or_else(|| InteropError::Write("нет AVMediaTypeAudio".into()))?
        };
        let audio_settings: Retained<NSDictionary<NSString, AnyObject>> = unsafe {
            let k_fmt = NSString::from_str("AVFormatIDKey");
            let k_rate = NSString::from_str("AVSampleRateKey");
            let k_ch = NSString::from_str("AVNumberOfChannelsKey");
            let k_br = NSString::from_str("AVEncoderBitRateKey");
            let v_fmt = NSNumber::new_u32(kAudioFormatMPEG4AAC);
            let v_rate = NSNumber::new_f64(MOVIE_AUDIO_RATE as f64);
            let v_ch = NSNumber::new_u32(MOVIE_AUDIO_CHANNELS as u32);
            let v_br = NSNumber::new_u32(192_000);
            let keys: [&NSString; 4] = [&k_fmt, &k_rate, &k_ch, &k_br];
            let vals: [&AnyObject; 4] = [
                &*(Retained::as_ptr(&v_fmt) as *const AnyObject),
                &*(Retained::as_ptr(&v_rate) as *const AnyObject),
                &*(Retained::as_ptr(&v_ch) as *const AnyObject),
                &*(Retained::as_ptr(&v_br) as *const AnyObject),
            ];
            NSDictionary::from_slices(&keys, &vals)
        };
        let input = unsafe {
            AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(media_audio, Some(&audio_settings))
        };
        unsafe {
            input.setExpectsMediaDataInRealTime(false);
            writer.addInput(&input);
        }
        Some(input)
    } else {
        None
    };

    unsafe {
        if !writer.startWriting() {
            let msg = writer
                .error()
                .map(|e| e.to_string())
                .unwrap_or_else(|| "не удалось начать запись".into());
            return Err(InteropError::Write(format!("AVAssetWriter startWriting: {msg}")));
        }
        writer_guard.mark_started();
        writer.startSessionAtSourceTime(CMTime::new(0, 1));
    }

    let pool = unsafe { adaptor.pixelBufferPool() };
    let audio_fmt_desc = if has_audio {
        Some(create_audio_format_description()?)
    } else {
        None
    };

    // Чередуем запись видео и аудио по времени презентации, чтобы интерливер AVAssetWriter
    // не зависал на длинных (≥60 с) фильмах со звуком.
    let (time_scale, frame_ticks) = timeline.frame_rate.cm_fraction();
    let total_video_frames = timeline.total_frames();
    let pixel_bytes = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| InteropError::Write("переполнение размера кадра".into()))?;
    let mut blend_rgba: Vec<u8> = Vec::new();
    let mut live_from_rgba: Vec<u8> = Vec::new();
    let mut live_to_rgba: Vec<u8> = Vec::new();
    let mut held_pb: Option<(SceneKey, CFRetained<CVPixelBuffer>)> = None;
    let mut shutter = super::ShutterAverage::new();
    let mut pcm_i16: Vec<i16> = Vec::with_capacity(AUDIO_CHUNK_FRAMES * MOVIE_AUDIO_CHANNELS);

    let mut video_idx: u64 = 0;
    let mut audio_offset: usize = 0;
    let mut video_finished = total_video_frames == 0;
    let mut audio_finished = !has_audio;
    let mut last_progress = -1.0f32;
    let mut wait_start: Option<Instant> = None;
    let mut last_seg_start: Option<u64> = None;

    if let Some(cb) = on_progress.as_deref_mut() {
        cb(0.0);
        last_progress = 0.0;
    }

    while !video_finished || !audio_finished {
        if cancel.load(Ordering::Relaxed) {
            return Err(InteropError::Write("экспорт фильма отменён".into()));
        }

        let video_ready = !video_finished && unsafe { video_input.isReadyForMoreMediaData() };
        let audio_ready = !audio_finished
            && audio_input
                .as_ref()
                .is_some_and(|a| unsafe { a.isReadyForMoreMediaData() });

        let next_video_ms = if video_finished {
            f64::INFINITY
        } else {
            timeline.frame_time_ms(video_idx)
        };
        let next_audio_ms = if audio_finished {
            f64::INFINITY
        } else {
            (audio_offset as f64) * 1000.0 / (MOVIE_AUDIO_RATE as f64)
        };

        // Когда готовы оба входа — кормим отстающий по времени (плотное чередование).
        // Когда готов только один вход — всегда кормим именно его, т.к. AVAssetWriter сам
        // выставляет backpressure (isReadyForMoreMediaData=false) на опередившем входе.
        let (write_video, write_audio) = match (video_ready, audio_ready) {
            (true, true) => {
                if next_video_ms <= next_audio_ms {
                    (true, false)
                } else {
                    (false, true)
                }
            }
            (true, false) => (true, false),
            (false, true) => (false, true),
            (false, false) => (false, false),
        };

        if write_video {
            wait_start = None;
            let time_ms = next_video_ms;
            let seg = timeline
                .segment_at(time_ms)
                .ok_or_else(|| InteropError::Write("пустой таймлайн фильма".into()))?;
            if last_seg_start != Some(seg.start_ms) {
                last_seg_start = Some(seg.start_ms);
                video_source.evict_inactive(time_ms, media_plan);
                if let Some(src) = show.as_deref_mut() {
                    prepare_shown_segment(timeline, seg, scene_cache, src, &mut blend_rgba)?;
                }
            }

            let pb_ref: CFRetained<CVPixelBuffer> = match &seg.kind {
                SegmentKind::ShowSlide { .. } => {
                    held_pb = None;
                    let src = show
                        .as_deref_mut()
                        .ok_or_else(|| InteropError::Write("нет показа для кадров сборок".into()))?;
                    // Размывание движения — то же, что в показе: его рисует сам показ.
                    src.frame(time_ms - seg.start_ms as f64, &mut blend_rgba)?;
                    make_bgra_pixel_buffer_from_rgba(pool.as_deref(), width as usize, height as usize, &blend_rgba)?
                }
                SegmentKind::Hold(key) => {
                    if media_plan.has_videos_on_slide(key.slide_index) {
                        held_pb = None;
                        scene_cache.render_frame_with_videos(
                            *key,
                            time_ms,
                            media_plan,
                            video_source,
                            &mut live_from_rgba,
                        )?;
                        make_bgra_pixel_buffer_from_rgba(
                            pool.as_deref(),
                            width as usize,
                            height as usize,
                            &live_from_rgba,
                        )?
                    } else {
                        // Переиспользуем один CVPixelBuffer для всех подряд идущих кадров статичной сцены.
                        let reuse = held_pb.as_ref().is_some_and(|(k, _)| *k == *key);
                        if !reuse {
                            let rgba = scene_cache.get_rgba(*key)?;
                            let pb = make_bgra_pixel_buffer_from_rgba(
                                pool.as_deref(),
                                width as usize,
                                height as usize,
                                &rgba,
                            )?;
                            held_pb = Some((*key, pb));
                        }
                        held_pb.as_ref().unwrap().1.clone()
                    }
                }
                kind @ (SegmentKind::LineDrawBuild { .. } | SegmentKind::GalleryBuild { .. } | SegmentKind::Transition { .. }) => {
                    held_pb = None;
                    if blend_rgba.len() != pixel_bytes {
                        blend_rgba.resize(pixel_bytes, 0);
                    }
                    let mut moving = MovingFrame {
                        scene_cache: &mut *scene_cache,
                        media_plan,
                        video_source: &mut *video_source,
                        live_from_rgba: &mut live_from_rgba,
                        live_to_rgba: &mut live_to_rgba,
                        width,
                        height,
                    };
                    if timeline.motion_blur {
                        // «Размывание движения»: кадр — среднее моментов «выдержки», как у фильма Keynote.
                        for t in super::motion_blur_moments(time_ms, seg.start_ms as f64, seg.end_ms as f64) {
                            moving.render(kind, seg.start_ms, seg.end_ms, t, &mut blend_rgba)?;
                            shutter.add(&blend_rgba);
                        }
                        shutter.finish(&mut blend_rgba);
                    } else {
                        moving.render(kind, seg.start_ms, seg.end_ms, time_ms, &mut blend_rgba)?;
                    }
                    make_bgra_pixel_buffer_from_rgba(
                        pool.as_deref(),
                        width as usize,
                        height as usize,
                        &blend_rgba,
                    )?
                }
            };

            let pts = unsafe { CMTime::new(video_idx as i64 * frame_ticks, time_scale) };
            let ok = unsafe { adaptor.appendPixelBuffer_withPresentationTime(&pb_ref, pts) };
            if !ok {
                let msg = unsafe {
                    writer
                        .error()
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "сбой записи видеокадра".into())
                };
                return Err(InteropError::Write(format!("AVAssetWriter видеокадр #{video_idx}: {msg}")));
            }
            video_idx += 1;
            if video_idx >= total_video_frames {
                unsafe {
                    video_input.markAsFinished();
                }
                video_finished = true;
            }
            if let Some(cb) = on_progress.as_deref_mut() {
                let p = compute_progress(video_idx, total_video_frames, audio_offset, total_audio_frames);
                if p - last_progress >= 0.02 || p >= 0.99 {
                    cb(p);
                    last_progress = p;
                }
            }
        } else if write_audio {
            wait_start = None;
            let mixer = audio_mixer.ok_or_else(|| InteropError::Write("нет аудиомикшера".into()))?;
            let a_input = audio_input.as_ref().ok_or_else(|| InteropError::Write("нет аудиовхода".into()))?;
            let fmt_desc = audio_fmt_desc.as_ref().ok_or_else(|| InteropError::Write("нет формата аудио".into()))?;
            let chunk_frames = (total_audio_frames - audio_offset).min(AUDIO_CHUNK_FRAMES);
            mixer.fill_chunk_i16(audio_offset, chunk_frames, &mut pcm_i16);
            append_audio_chunk(&writer, a_input, fmt_desc, &pcm_i16, audio_offset, chunk_frames)?;
            audio_offset += chunk_frames;
            if audio_offset >= total_audio_frames {
                unsafe {
                    a_input.markAsFinished();
                }
                audio_finished = true;
            }
            if let Some(cb) = on_progress.as_deref_mut() {
                let p = compute_progress(video_idx, total_video_frames, audio_offset, total_audio_frames);
                if p - last_progress >= 0.02 || p >= 0.99 {
                    cb(p);
                    last_progress = p;
                }
            }
        } else {
            let status = unsafe { writer.status() };
            if status == AVAssetWriterStatus::Failed || status == AVAssetWriterStatus::Cancelled {
                let msg = unsafe {
                    writer
                        .error()
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "запись прервана".into())
                };
                return Err(InteropError::Write(format!("AVAssetWriter failed: {msg}")));
            }
            let started = wait_start.get_or_insert_with(Instant::now);
            if started.elapsed() >= READY_WAIT_TIMEOUT {
                return Err(InteropError::Write("тайм-аут ожидания AVAssetWriterInput".into()));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    // Финализируем контейнер и ждём завершения записи.
    finish_writer(&writer)?;
    writer_guard.mark_completed();

    if let Some(cb) = on_progress.as_deref_mut() {
        cb(1.0);
    }

    warnings.extend(video_source.take_warnings());

    Ok(MovieExportStats {
        width,
        height,
        duration_ms: timeline.duration_ms,
        frame_count: total_video_frames,
        has_audio,
        slide_count: timeline.slide_count,
        warnings,
    })
}

/// Кадр отрезка с движением (переход, «Прорисовка линии», смена изображения галереи) в момент `time_ms`.
struct MovingFrame<'a, 'c> {
    scene_cache: &'a mut SceneFrameCache<'c>,
    media_plan: &'a MovieMediaPlan,
    video_source: &'a mut AvVideoFrameSource,
    live_from_rgba: &'a mut Vec<u8>,
    live_to_rgba: &'a mut Vec<u8>,
    width: u32,
    height: u32,
}

impl MovingFrame<'_, '_> {
    fn render(&mut self, kind: &SegmentKind, start_ms: u64, end_ms: u64, time_ms: f64, out: &mut Vec<u8>) -> Result<(), InteropError> {
        let (scene_cache, media_plan) = (&mut *self.scene_cache, self.media_plan);
        let video_source = &mut *self.video_source;
        match kind {
            SegmentKind::LineDrawBuild { base_key, items } => {
                let elapsed_ms = (time_ms - start_ms as f64).max(0.0);
                scene_cache.render_line_draw_frame(*base_key, items, elapsed_ms, out)
            }
            SegmentKind::GalleryBuild { base_key, items } => {
                let elapsed_ms = (time_ms - start_ms as f64).max(0.0);
                scene_cache.render_gallery_build_frame(*base_key, items, elapsed_ms, out)
            }
            SegmentKind::Transition { from, to, effect } => {
                let span = (end_ms.saturating_sub(start_ms)).max(1) as f64;
                let progress = ((time_ms - start_ms as f64) / span).clamp(0.0, 1.0) as f32;
                if let super::timeline::TransitionBlend::MagicMove { fade_unmatched, matching } = *effect {
                    return scene_cache.render_magic_move_frame_with_videos(
                        *from,
                        *to,
                        fade_unmatched,
                        matching,
                        progress,
                        time_ms,
                        media_plan,
                        video_source,
                        out,
                    );
                }
                let from_arc;
                let from_slice: &[u8] = if media_plan.has_videos_on_slide(from.slide_index) {
                    scene_cache.render_frame_with_videos(*from, time_ms, media_plan, video_source, self.live_from_rgba)?;
                    self.live_from_rgba
                } else {
                    from_arc = scene_cache.get_rgba(*from)?;
                    &from_arc
                };
                let to_arc;
                let to_slice: &[u8] = if media_plan.has_videos_on_slide(to.slide_index) {
                    scene_cache.render_frame_with_videos(*to, time_ms, media_plan, video_source, self.live_to_rgba)?;
                    self.live_to_rgba
                } else {
                    to_arc = scene_cache.get_rgba(*to)?;
                    &to_arc
                };
                blend_frames(from_slice, to_slice, self.width, self.height, *effect, progress, out);
                Ok(())
            }
            SegmentKind::Hold(_) | SegmentKind::ShowSlide { .. } => Ok(()),
        }
    }
}

/// Начало отрезка: слайд со сборками начинается в показе; переход рядом с таким слайдом
/// берёт его уходящую и входящую картинки у показа, а не у отрисовки стадий.
fn prepare_shown_segment(
    timeline: &MovieTimeline,
    seg: &super::timeline::TimelineSegment,
    scene_cache: &mut SceneFrameCache<'_>,
    show: &mut dyn ShowFrameSource,
    scratch: &mut Vec<u8>,
) -> Result<(), InteropError> {
    match &seg.kind {
        SegmentKind::ShowSlide { slide_index, steps_done, starts, .. } => {
            let id = scene_cache.slide_id(*slide_index)?;
            show.begin_slide(&id, *steps_done, starts)
        }
        SegmentKind::Transition { from, to, .. } => {
            let idx = timeline.segments.partition_point(|s| s.start_ms < seg.start_ms);
            if let Some(prev) = idx.checked_sub(1).and_then(|i| timeline.segments.get(i)) {
                if let SegmentKind::ShowSlide { slide_index, last_key, .. } = &prev.kind {
                    if *slide_index == from.slide_index && *last_key == *from {
                        // Показ ещё на уходящем слайде: его итог — в конце отрезка.
                        show.frame((prev.end_ms - prev.start_ms) as f64, scratch)?;
                        scene_cache.set_shown(*from, scratch.clone());
                    }
                }
            }
            if let Some(SegmentKind::ShowSlide { slide_index, steps_done, .. }) = timeline.segments.get(idx + 1).map(|s| &s.kind) {
                if *slide_index == to.slide_index {
                    let id = scene_cache.slide_id(*slide_index)?;
                    show.begin_slide(&id, *steps_done, &[])?;
                    show.frame(0.0, scratch)?;
                    scene_cache.set_shown(*to, scratch.clone());
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn compute_progress(video_idx: u64, total_video: u64, audio_off: usize, total_audio: usize) -> f32 {
    let vp = if total_video == 0 {
        1.0
    } else {
        (video_idx as f32 / total_video as f32).clamp(0.0, 1.0)
    };
    let combined = if total_audio == 0 {
        vp
    } else {
        let ap = (audio_off as f32 / total_audio as f32).clamp(0.0, 1.0);
        vp * 0.85 + ap * 0.15
    };
    // Оставляем 0.98..1.0 на финализацию контейнера.
    (combined * 0.98).clamp(0.0, 0.98)
}

fn build_video_settings(
    width: u32,
    height: u32,
    codec: MovieCodec,
    codec_val: &NSString,
    color_space: MovieColorSpace,
    transparent_background: bool,
) -> Result<Retained<NSDictionary<NSString, AnyObject>>, InteropError> {
    unsafe {
        let k_codec = AVVideoCodecKey.ok_or_else(|| InteropError::Write("нет AVVideoCodecKey".into()))?;
        let k_width = AVVideoWidthKey.ok_or_else(|| InteropError::Write("нет AVVideoWidthKey".into()))?;
        let k_height = AVVideoHeightKey.ok_or_else(|| InteropError::Write("нет AVVideoHeightKey".into()))?;
        let k_color = AVVideoColorPropertiesKey.ok_or_else(|| InteropError::Write("нет AVVideoColorPropertiesKey".into()))?;
        let k_prim = AVVideoColorPrimariesKey.ok_or_else(|| InteropError::Write("нет AVVideoColorPrimariesKey".into()))?;
        let k_tf = AVVideoTransferFunctionKey.ok_or_else(|| InteropError::Write("нет AVVideoTransferFunctionKey".into()))?;
        let k_mat = AVVideoYCbCrMatrixKey.ok_or_else(|| InteropError::Write("нет AVVideoYCbCrMatrixKey".into()))?;

        let (v_prim, v_tf, v_mat) = match color_space {
            MovieColorSpace::Sdr => (
                AVVideoColorPrimaries_ITU_R_709_2.ok_or_else(|| InteropError::Write("нет primaries 709".into()))?,
                AVVideoTransferFunction_ITU_R_709_2.ok_or_else(|| InteropError::Write("нет transfer 709".into()))?,
                AVVideoYCbCrMatrix_ITU_R_709_2.ok_or_else(|| InteropError::Write("нет matrix 709".into()))?,
            ),
            MovieColorSpace::HdrHlg => (
                AVVideoColorPrimaries_ITU_R_2020.ok_or_else(|| InteropError::Write("нет primaries 2020".into()))?,
                AVVideoTransferFunction_ITU_R_2100_HLG.ok_or_else(|| InteropError::Write("нет transfer HLG".into()))?,
                AVVideoYCbCrMatrix_ITU_R_2020.ok_or_else(|| InteropError::Write("нет matrix 2020".into()))?,
            ),
            MovieColorSpace::HdrPq => (
                AVVideoColorPrimaries_ITU_R_2020.ok_or_else(|| InteropError::Write("нет primaries 2020".into()))?,
                AVVideoTransferFunction_SMPTE_ST_2084_PQ.ok_or_else(|| InteropError::Write("нет transfer PQ".into()))?,
                AVVideoYCbCrMatrix_ITU_R_2020.ok_or_else(|| InteropError::Write("нет matrix 2020".into()))?,
            ),
        };

        let color_keys: [&NSString; 3] = [k_prim, k_tf, k_mat];
        let color_vals: [&AnyObject; 3] = [
            &*(v_prim as *const NSString as *const AnyObject),
            &*(v_tf as *const NSString as *const AnyObject),
            &*(v_mat as *const NSString as *const AnyObject),
        ];
        let color_dict: Retained<NSDictionary<NSString, AnyObject>> =
            NSDictionary::from_slices(&color_keys, &color_vals);

        let v_w = NSNumber::new_u32(width);
        let v_h = NSNumber::new_u32(height);

        // Для HEVC HDR (без альфы) явно включаем 10-битный профиль Main10.
        // Для HLG VideoToolbox сам генерирует Dolby Vision 8.4 (`dvvC` profile 8, compatId 4 + RPU);
        // для PQ дополнительно достаём через `dlsym(RTLD_DEFAULT, …)` константы
        // `kVTCompressionPropertyKey_HDRMetadataInsertionMode` и `kVTHDRMetadataInsertionMode_Auto`,
        // чтобы писались боксы HDR10 `mdcv` и `clli` (если символов нет — ключ не передаём).
        let need_hevc_main10 = codec == MovieCodec::Hevc
            && color_space != MovieColorSpace::Sdr
            && !transparent_background;
        if need_hevc_main10 {
            let k_comp = AVVideoCompressionPropertiesKey
                .ok_or_else(|| InteropError::Write("нет AVVideoCompressionPropertiesKey".into()))?;
            let k_prof = AVVideoProfileLevelKey
                .ok_or_else(|| InteropError::Write("нет AVVideoProfileLevelKey".into()))?;
            let v_prof = NSString::from_str("HEVC_Main10_AutoLevel");
            let hdr_pq_meta = if color_space == MovieColorSpace::HdrPq {
                lookup_cf_string_symbol(c"kVTCompressionPropertyKey_HDRMetadataInsertionMode")
                    .zip(lookup_cf_string_symbol(c"kVTHDRMetadataInsertionMode_Auto"))
            } else {
                None
            };
            let comp_dict: Retained<NSDictionary<NSString, AnyObject>> =
                if let Some((k_hdr_meta, v_hdr_meta)) = hdr_pq_meta {
                    let comp_keys: [&NSString; 2] = [k_prof, k_hdr_meta];
                    let comp_vals: [&AnyObject; 2] = [
                        &*(Retained::as_ptr(&v_prof) as *const AnyObject),
                        &*(v_hdr_meta as *const NSString as *const AnyObject),
                    ];
                    NSDictionary::from_slices(&comp_keys, &comp_vals)
                } else {
                    let comp_keys: [&NSString; 1] = [k_prof];
                    let comp_vals: [&AnyObject; 1] =
                        [&*(Retained::as_ptr(&v_prof) as *const AnyObject)];
                    NSDictionary::from_slices(&comp_keys, &comp_vals)
                };

            let keys: [&NSString; 5] = [k_codec, k_width, k_height, k_color, k_comp];
            let vals: [&AnyObject; 5] = [
                &*(codec_val as *const NSString as *const AnyObject),
                &*(Retained::as_ptr(&v_w) as *const AnyObject),
                &*(Retained::as_ptr(&v_h) as *const AnyObject),
                &*(Retained::as_ptr(&color_dict) as *const AnyObject),
                &*(Retained::as_ptr(&comp_dict) as *const AnyObject),
            ];
            return Ok(NSDictionary::from_slices(&keys, &vals));
        }

        let keys: [&NSString; 4] = [k_codec, k_width, k_height, k_color];
        let vals: [&AnyObject; 4] = [
            &*(codec_val as *const NSString as *const AnyObject),
            &*(Retained::as_ptr(&v_w) as *const AnyObject),
            &*(Retained::as_ptr(&v_h) as *const AnyObject),
            &*(Retained::as_ptr(&color_dict) as *const AnyObject),
        ];
        Ok(NSDictionary::from_slices(&keys, &vals))
    }
}

/// Создать `CVPixelBuffer` (предпочтительно из `adaptor.pixelBufferPool()`) и на лету
/// переложить RGBA → BGRA прямо в заблокированный буфер с проверкой всех границ.
fn make_bgra_pixel_buffer_from_rgba(
    pool: Option<&CVPixelBufferPool>,
    width: usize,
    height: usize,
    rgba: &[u8],
) -> Result<CFRetained<CVPixelBuffer>, InteropError> {
    let row_bytes = width
        .checked_mul(4)
        .ok_or_else(|| InteropError::Write("переполнение ширины строки кадра".into()))?;
    let required = height
        .checked_mul(row_bytes)
        .ok_or_else(|| InteropError::Write("переполнение размера буфера кадра".into()))?;
    if rgba.len() < required {
        return Err(InteropError::Write(format!(
            "буфер кадра короче ожидаемого: {} < {required}",
            rgba.len()
        )));
    }

    let mut pb_ptr: *mut CVPixelBuffer = ptr::null_mut();
    let status = if let Some(p) = pool {
        unsafe { CVPixelBufferPool::create_pixel_buffer(None, p, NonNull::from(&mut pb_ptr)) }
    } else {
        unsafe {
            CVPixelBufferCreate(
                None,
                width,
                height,
                kCVPixelFormatType_32BGRA,
                None,
                NonNull::from(&mut pb_ptr),
            )
        }
    };
    if status != 0 || pb_ptr.is_null() {
        return Err(InteropError::Write(format!("CVPixelBufferCreate: код {status}")));
    }
    let pb = unsafe { CFRetained::from_raw(NonNull::new_unchecked(pb_ptr)) };

    let lock_rc = unsafe { CVPixelBufferLockBaseAddress(&pb, CVPixelBufferLockFlags(0)) };
    if lock_rc != 0 {
        return Err(InteropError::Write(format!("CVPixelBufferLockBaseAddress: код {lock_rc}")));
    }
    let _lock_guard = PixelBufferLockGuard { pb: &pb };

    let base = CVPixelBufferGetBaseAddress(&pb) as *mut u8;
    let stride = CVPixelBufferGetBytesPerRow(&pb);
    if base.is_null() || stride < row_bytes {
        return Err(InteropError::Write(format!(
            "некорректный буфер CVPixelBuffer: base_null={}, stride={stride}, row_bytes={row_bytes}",
            base.is_null()
        )));
    }

    for y in 0..height {
        let src_row = &rgba[y * row_bytes..(y + 1) * row_bytes];
        let dst_row = unsafe { std::slice::from_raw_parts_mut(base.add(y * stride), row_bytes) };
        for (src, dst) in src_row.chunks_exact(4).zip(dst_row.chunks_exact_mut(4)) {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = src[3];
        }
    }

    drop(_lock_guard);
    // Явно помечаем исходный буфер как sRGB/Rec.709, чтобы VideoToolbox мог корректно
    // выполнять аппаратное преобразование в HDR Rec.2020 (HLG / PQ) 10 бит.
    unsafe {
        let buf: &CVBuffer = &pb;
        buf.set_attachment(
            kCVImageBufferColorPrimariesKey,
            kCVImageBufferColorPrimaries_ITU_R_709_2,
            CVAttachmentMode::ShouldPropagate,
        );
        buf.set_attachment(
            kCVImageBufferTransferFunctionKey,
            kCVImageBufferTransferFunction_sRGB,
            CVAttachmentMode::ShouldPropagate,
        );
        buf.set_attachment(
            kCVImageBufferYCbCrMatrixKey,
            kCVImageBufferYCbCrMatrix_ITU_R_709_2,
            CVAttachmentMode::ShouldPropagate,
        );
    }
    Ok(pb)
}

fn create_audio_format_description() -> Result<CFRetained<CMAudioFormatDescription>, InteropError> {
    let asbd = AudioStreamBasicDescription {
        mSampleRate: MOVIE_AUDIO_RATE as f64,
        mFormatID: kAudioFormatLinearPCM,
        mFormatFlags: kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked,
        mBytesPerPacket: (MOVIE_AUDIO_CHANNELS * 2) as u32,
        mFramesPerPacket: 1,
        mBytesPerFrame: (MOVIE_AUDIO_CHANNELS * 2) as u32,
        mChannelsPerFrame: MOVIE_AUDIO_CHANNELS as u32,
        mBitsPerChannel: 16,
        mReserved: 0,
    };
    let mut fmt_ptr: *const CMAudioFormatDescription = ptr::null();
    let fmt_rc = unsafe {
        CMAudioFormatDescriptionCreate(
            None,
            NonNull::from(&asbd),
            0,
            ptr::null(),
            0,
            ptr::null(),
            None,
            NonNull::from(&mut fmt_ptr),
        )
    };
    if fmt_rc != 0 || fmt_ptr.is_null() {
        return Err(InteropError::Write(format!("CMAudioFormatDescriptionCreate: код {fmt_rc}")));
    }
    Ok(unsafe { CFRetained::from_raw(NonNull::new_unchecked(fmt_ptr as *mut CMAudioFormatDescription)) })
}

fn append_audio_chunk(
    writer: &AVAssetWriter,
    audio_input: &AVAssetWriterInput,
    fmt_desc: &CMAudioFormatDescription,
    pcm_i16: &[i16],
    offset_frames: usize,
    chunk_frames: usize,
) -> Result<(), InteropError> {
    if chunk_frames == 0 || pcm_i16.is_empty() {
        return Ok(());
    }
    let byte_len = std::mem::size_of_val(pcm_i16);
    let mut block_ptr: *mut CMBlockBuffer = ptr::null_mut();
    let b_rc = unsafe {
        CMBlockBuffer::create_with_memory_block(
            None,
            ptr::null_mut(),
            byte_len,
            None,
            ptr::null(),
            0,
            byte_len,
            kCMBlockBufferAssureMemoryNowFlag,
            NonNull::from(&mut block_ptr),
        )
    };
    if b_rc != 0 || block_ptr.is_null() {
        return Err(InteropError::Write(format!("CMBlockBuffer::create_with_memory_block: код {b_rc}")));
    }
    let block = unsafe { CFRetained::from_raw(NonNull::new_unchecked(block_ptr)) };
    let r_rc = unsafe {
        CMBlockBuffer::replace_data_bytes(
            NonNull::new_unchecked(pcm_i16.as_ptr() as *mut c_void),
            &block,
            0,
            byte_len,
        )
    };
    if r_rc != 0 {
        return Err(InteropError::Write(format!("CMBlockBuffer::replace_data_bytes: код {r_rc}")));
    }

    let pts = unsafe { CMTime::new(offset_frames as i64, MOVIE_AUDIO_RATE as i32) };
    let mut sbuf_ptr: *mut CMSampleBuffer = ptr::null_mut();
    let s_rc = unsafe {
        CMAudioSampleBufferCreateReadyWithPacketDescriptions(
            None,
            &block,
            fmt_desc,
            chunk_frames as isize,
            pts,
            ptr::null(),
            NonNull::from(&mut sbuf_ptr),
        )
    };
    if s_rc != 0 || sbuf_ptr.is_null() {
        return Err(InteropError::Write(format!(
            "CMAudioSampleBufferCreateReadyWithPacketDescriptions: код {s_rc}"
        )));
    }
    let sbuf = unsafe { CFRetained::from_raw(NonNull::new_unchecked(sbuf_ptr)) };
    let ok = unsafe { audio_input.appendSampleBuffer(&sbuf) };
    if !ok {
        let msg = unsafe {
            writer
                .error()
                .map(|e| e.to_string())
                .unwrap_or_else(|| "сбой записи аудио".into())
        };
        return Err(InteropError::Write(format!("AVAssetWriter аудио: {msg}")));
    }
    Ok(())
}

fn finish_writer(writer: &AVAssetWriter) -> Result<(), InteropError> {
    let pair = Arc::new((Mutex::new(false), Condvar::new()));
    let pair_cb = Arc::clone(&pair);
    let block = RcBlock::new(move || {
        let mut done = pair_cb.0.lock().unwrap_or_else(|e| e.into_inner());
        *done = true;
        pair_cb.1.notify_all();
    });
    unsafe {
        writer.finishWritingWithCompletionHandler(&block);
    }
    let guard = pair.0.lock().unwrap_or_else(|e| e.into_inner());
    let (guard, _) = pair
        .1
        .wait_timeout_while(guard, FINISH_TIMEOUT, |done| !*done)
        .unwrap_or_else(|e| e.into_inner());
    if !*guard {
        return Err(InteropError::Write("тайм-аут завершения записи фильма".into()));
    }
    let status = unsafe { writer.status() };
    if status != AVAssetWriterStatus::Completed {
        let msg = unsafe {
            writer
                .error()
                .map(|e| e.to_string())
                .unwrap_or_else(|| format!("статус {status:?}"))
        };
        return Err(InteropError::Write(format!("AVAssetWriter finish: {msg}")));
    }
    Ok(())
}

/// Декодировать диапазон произвольного аудиофайла macOS (MP3, M4A, AAC, AIFF, WAV, CAF)
/// начиная с `start_ms` в стерео 48 кГц `i16` PCM с ограничением числа фреймов (`max_frames`).
pub(super) fn decode_audio_to_stereo_48k_range_macos(
    bytes: &[u8],
    mime: &str,
    start_ms: u64,
    max_frames: usize,
) -> Result<Option<Vec<i16>>, InteropError> {
    use std::io::Write;
    let ext = match mime {
        "audio/mpeg" | "audio/mp3" => "mp3",
        "audio/mp4" | "audio/x-m4a" | "audio/m4a" | "audio/aac" => "m4a",
        "audio/wav" | "audio/x-wav" | "audio/wave" => "wav",
        "audio/aiff" | "audio/x-aiff" => "aiff",
        "audio/x-caf" => "caf",
        "video/quicktime" => "mov",
        "video/x-m4v" => "m4v",
        "video/mp4" | "video/mpeg" | "video/3gpp" => "mp4",
        _ => "mp4",
    };
    let mut tmp = tempfile::Builder::new()
        .suffix(&format!(".{ext}"))
        .tempfile()
        .map_err(|e| InteropError::Write(format!("временный аудиофайл: {e}")))?;
    tmp.write_all(bytes)
        .map_err(|e| InteropError::Write(format!("запись временного аудио: {e}")))?;
    tmp.flush()
        .map_err(|e| InteropError::Write(format!("сброс временного аудио: {e}")))?;
    let path = tmp.path().to_path_buf();

    let res = autoreleasepool(|_| decode_audio_file_avreader(&path, start_ms, max_frames));
    drop(tmp);
    Ok(res)
}

fn decode_audio_file_avreader(path: &Path, start_ms: u64, max_frames: usize) -> Option<Vec<i16>> {
    let path_str = path.to_str()?;
    let ns_path = NSString::from_str(path_str);
    let url = NSURL::fileURLWithPath(&ns_path);
    let url_asset = unsafe { AVURLAsset::URLAssetWithURL_options(&url, None) };
    let asset: &AVAsset = &url_asset;
    let media_audio = unsafe { AVMediaTypeAudio? };
    #[allow(deprecated)]
    let tracks = unsafe { asset.tracksWithMediaType(media_audio) };
    if tracks.is_empty() {
        return None;
    }
    let track = tracks.objectAtIndex(0);

    let reader = unsafe { AVAssetReader::assetReaderWithAsset_error(asset).ok()? };
    if start_ms > 0 {
        let start = unsafe { CMTime::new(start_ms as i64, 1000) };
        let dur_ms = ((max_frames as f64) * 1000.0 / (MOVIE_AUDIO_RATE as f64)).ceil() as i64 + 500;
        let dur = unsafe { CMTime::new(dur_ms.max(100), 1000) };
        unsafe {
            reader.setTimeRange(CMTimeRange { start, duration: dur });
        }
    }
    let output_settings: Retained<NSDictionary<NSString, AnyObject>> = unsafe {
        let k_fmt = NSString::from_str("AVFormatIDKey");
        let k_rate = NSString::from_str("AVSampleRateKey");
        let k_ch = NSString::from_str("AVNumberOfChannelsKey");
        let k_depth = NSString::from_str("AVLinearPCMBitDepthKey");
        let k_float = NSString::from_str("AVLinearPCMIsFloatKey");
        let k_be = NSString::from_str("AVLinearPCMIsBigEndianKey");
        let k_ni = NSString::from_str("AVLinearPCMIsNonInterleaved");
        let v_fmt = NSNumber::new_u32(kAudioFormatLinearPCM);
        let v_rate = NSNumber::new_f64(MOVIE_AUDIO_RATE as f64);
        let v_ch = NSNumber::new_u32(MOVIE_AUDIO_CHANNELS as u32);
        let v_depth = NSNumber::new_u32(16);
        let v_float = NSNumber::new_bool(false);
        let v_be = NSNumber::new_bool(false);
        let v_ni = NSNumber::new_bool(false);
        let keys: [&NSString; 7] = [&k_fmt, &k_rate, &k_ch, &k_depth, &k_float, &k_be, &k_ni];
        let vals: [&AnyObject; 7] = [
            &*(Retained::as_ptr(&v_fmt) as *const AnyObject),
            &*(Retained::as_ptr(&v_rate) as *const AnyObject),
            &*(Retained::as_ptr(&v_ch) as *const AnyObject),
            &*(Retained::as_ptr(&v_depth) as *const AnyObject),
            &*(Retained::as_ptr(&v_float) as *const AnyObject),
            &*(Retained::as_ptr(&v_be) as *const AnyObject),
            &*(Retained::as_ptr(&v_ni) as *const AnyObject),
        ];
        NSDictionary::from_slices(&keys, &vals)
    };

    let output = unsafe {
        AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(&track, Some(&output_settings))
    };
    unsafe {
        reader.addOutput(&output);
        if !reader.startReading() {
            return None;
        }
    }

    let max_samples = max_frames.saturating_mul(MOVIE_AUDIO_CHANNELS);
    let mut samples: Vec<i16> = Vec::new();
    let mut raw = Vec::new();
    let _ = kAudioFormatFlagIsFloat;
    while samples.len() < max_samples {
        let Some(sbuf) = (unsafe { output.copyNextSampleBuffer() }) else {
            break;
        };
        let Some(block) = (unsafe { sbuf.data_buffer() }) else {
            continue;
        };
        let len = unsafe { block.data_length() };
        if len == 0 {
            continue;
        }
        raw.resize(len, 0);
        let rc = unsafe {
            block.copy_data_bytes(
                0,
                len,
                NonNull::new_unchecked(raw.as_mut_ptr() as *mut c_void),
            )
        };
        if rc == 0 {
            let room = max_samples - samples.len();
            for chunk in raw.chunks_exact(2).take(room) {
                samples.push(i16::from_le_bytes([chunk[0], chunk[1]]));
            }
        }
    }
    unsafe {
        reader.cancelReading();
    }
    Some(samples)
}

/// Длина одного окна обратного чтения (мс) при `LoopBackAndForth`.
const REVERSE_WINDOW_MS: f64 = 1000.0;

struct ForwardVideoStream {
    reader: Retained<AVAssetReader>,
    output: Retained<AVAssetReaderTrackOutput>,
    curr: Option<(f64, DecodedVideoFrame)>,
    next: Option<(f64, DecodedVideoFrame)>,
    eof: bool,
}

impl Drop for ForwardVideoStream {
    fn drop(&mut self) {
        unsafe {
            self.reader.cancelReading();
        }
    }
}

/// Общий временный файл и метаданные одного `MediaId` (создаётся ровно один раз на файл,
/// даже если к нему обращаются несколько видеообъектов на одном слайде).
struct MediaFileMeta {
    _tmp: tempfile::NamedTempFile,
    path: PathBuf,
    duration_ms: u64,
    rotation_deg: i32,
    natural_width: u32,
    natural_height: u32,
    nominal_fps: f64,
    has_alpha: bool,
}

impl MediaFileMeta {
    fn compact_frame_bytes_for(&self, decode_target: Option<(u32, u32)>) -> usize {
        let (w, h) = decode_target.unwrap_or((self.natural_width.max(1), self.natural_height.max(1)));
        let px = (w as usize).saturating_mul(h as usize);
        if self.has_alpha {
            px.saturating_mul(4).max(1)
        } else {
            // NV12 (`420v`): 1 байт Y + 0,5 байта UV = 1,5 байта на пиксель.
            px.saturating_add(px / 2).max(1)
        }
    }
}

/// Компактный кадр в буфере обратного воспроизведения (`LoopBackAndForth`).
enum CompactReverseFrame {
    Nv12(Nv12Frame),
    Rgba(DecodedVideoFrame),
}

impl CompactReverseFrame {
    fn byte_len(&self) -> usize {
        match self {
            Self::Nv12(f) => f.byte_len(),
            Self::Rgba(f) => f.rgba.len(),
        }
    }
}

/// Независимый потоковый декодер для конкретного видеообъекта `(ObjectId, MediaId)`.
struct VideoStreamDecoder {
    first_slide_index: usize,
    decode_target_size: Option<(u32, u32)>,
    compact_frame_bytes_estimate: usize,
    forward: Option<ForwardVideoStream>,
    reverse_window: VecDeque<(f64, CompactReverseFrame)>,
    decoded_reverse_cache: Option<(f64, DecodedVideoFrame)>,
    decode_failed: bool,
    forward_open_count: usize,
    reverse_load_count: usize,
    last_reverse_window_frames: usize,
}

/// Источник живых видеокадров на macOS через системный `AVAssetReader`.
/// Хранит один временный файл на `MediaId` и отдельные потоковые декодеры по `(ObjectId, MediaId)`,
/// чтобы два объекта с общим видеофайлом на одном слайде шли в разных точках времени без переоткрытий.
pub(super) struct AvVideoFrameSource {
    media_files: HashMap<MediaId, MediaFileMeta>,
    streams: HashMap<(ObjectId, MediaId), VideoStreamDecoder>,
    warnings: Vec<String>,
    warned_media: HashSet<MediaId>,
}

impl AvVideoFrameSource {
    pub fn new(
        doc: &Document,
        media_plan: &MovieMediaPlan,
        dst_width: u32,
        dst_height: u32,
    ) -> Result<Self, InteropError> {
        use std::io::Write;
        let mut media_files: HashMap<MediaId, MediaFileMeta> = HashMap::new();
        let mut warnings = Vec::new();
        let mut warned_media = HashSet::new();

        for clip in &media_plan.video_clips {
            if media_files.contains_key(&clip.media) {
                continue;
            }
            let Some(entry) = doc.media.get(&clip.media) else {
                continue;
            };
            let ext = match entry.info.mime.as_str() {
                "video/quicktime" => "mov",
                "video/x-m4v" => "m4v",
                "video/mp4" | "video/mpeg" | "video/3gpp" => "mp4",
                _ => "mp4",
            };
            let mut tmp = tempfile::Builder::new()
                .suffix(&format!(".{ext}"))
                .tempfile()
                .map_err(|e| InteropError::Write(format!("временный видеофайл: {e}")))?;
            tmp.write_all(&entry.bytes)
                .map_err(|e| InteropError::Write(format!("запись временного видео: {e}")))?;
            tmp.flush()
                .map_err(|e| InteropError::Write(format!("сброс временного видео: {e}")))?;
            let path = tmp.path().to_path_buf();

            let (duration_ms, rotation_deg, natural_width, natural_height, nominal_fps, has_alpha) =
                match autoreleasepool(|_| probe_video_meta(&path)) {
                    Some(meta) => meta,
                    None => {
                        if warned_media.insert(clip.media.clone()) {
                            warnings.push(format!(
                                "Не удалось прочитать видеодорожку на слайде {}",
                                clip.slide_index + 1
                            ));
                        }
                        (clip.duration_ms.unwrap_or(0), 0, 1920, 1080, 30.0, false)
                    }
                };
            media_files.insert(
                clip.media.clone(),
                MediaFileMeta {
                    _tmp: tmp,
                    path,
                    duration_ms,
                    rotation_deg,
                    natural_width,
                    natural_height,
                    nominal_fps,
                    has_alpha,
                },
            );
        }

        // Вычисляем максимальный размер отрисовки каждого видеообъекта в пикселях кадра фильма,
        // чтобы аппаратно уменьшать 4K-источник при экспорте в 1080p или в мелком окне PiP.
        let canvas_scale = slide_to_canvas_transform(
            doc.presentation.slide_size.width,
            doc.presentation.slide_size.height,
            dst_width,
            dst_height,
        )
        .a;
        let mut max_rendered: HashMap<(ObjectId, MediaId), (usize, f32, f32)> = HashMap::new();
        for clip in &media_plan.video_clips {
            let rw = (clip.frame.width as f32 * canvas_scale).abs();
            let rh = (clip.frame.height as f32 * canvas_scale).abs();
            max_rendered
                .entry((clip.object_id.clone(), clip.media.clone()))
                .and_modify(|e| {
                    e.1 = e.1.max(rw);
                    e.2 = e.2.max(rh);
                })
                .or_insert((clip.slide_index, rw, rh));
        }

        let mut streams = HashMap::with_capacity(max_rendered.len());
        for ((obj_id, media_id), (first_slide_index, rw, rh)) in max_rendered {
            let Some(meta) = media_files.get(&media_id) else {
                continue;
            };
            let decode_target_size = compute_decode_target_size(
                meta.natural_width,
                meta.natural_height,
                meta.rotation_deg,
                rw,
                rh,
            );
            let compact_est = meta.compact_frame_bytes_for(decode_target_size);
            streams.insert(
                (obj_id, media_id),
                VideoStreamDecoder::new(first_slide_index, decode_target_size, compact_est),
            );
        }

        Ok(Self {
            media_files,
            streams,
            warnings,
            warned_media,
        })
    }

    /// Освободить аппаратные декодеры `AVAssetReader` и буферы обратного хода у видеообъектов,
    /// которые не активны в текущем и соседнем участке таймлайна.
    pub fn evict_inactive(&mut self, movie_time_ms: f64, media_plan: &MovieMediaPlan) {
        let mut active: HashSet<(&ObjectId, &MediaId)> = HashSet::new();
        for clip in &media_plan.video_clips {
            if (clip.visible_end_ms as f64) >= movie_time_ms - 50.0
                && (clip.visible_start_ms as f64) <= movie_time_ms + 2_000.0
            {
                active.insert((&clip.object_id, &clip.media));
            }
        }
        for ((obj_id, media_id), dec) in &mut self.streams {
            if !active.contains(&(obj_id, media_id)) {
                dec.release_resources();
            }
        }
    }

    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }

    /// Статистика работы потока `(открытий прямого ридера, загрузок обратного окна, кадров в последнем окне)`.
    #[cfg(test)]
    pub(crate) fn stream_stats(&self, object_id: &ObjectId, media: &MediaId) -> Option<(usize, usize, usize)> {
        let s = self.streams.get(&(object_id.clone(), media.clone()))?;
        Some((s.forward_open_count, s.reverse_load_count, s.last_reverse_window_frames))
    }

    fn fetch_stream_frame(
        &mut self,
        stream_key: &ObjectId,
        media: &MediaId,
        source_ms: f64,
    ) -> Option<&DecodedVideoFrame> {
        let meta = self.media_files.get(media)?;
        let key = (stream_key.clone(), media.clone());
        if !self.streams.contains_key(&key) {
            let compact_est = meta.compact_frame_bytes_for(None);
            self.streams.insert(key.clone(), VideoStreamDecoder::new(0, None, compact_est));
        }
        let dec = self.streams.get_mut(&key)?;
        let slide_idx = dec.first_slide_index;
        let ready = dec.prepare_frame_at(meta, source_ms);
        if !ready {
            if dec.decode_failed && self.warned_media.insert(media.clone()) {
                self.warnings.push(format!(
                    "Не удалось декодировать встроенное видео на слайде {}",
                    slide_idx + 1
                ));
            }
            return None;
        }
        let duration_ms = meta.duration_ms;
        self.streams.get(&key)?.cached_frame_at(duration_ms, source_ms)
    }
}

impl VideoFrameSource for AvVideoFrameSource {
    fn duration_ms(&self, media: &MediaId) -> Option<u64> {
        let d = self.media_files.get(media)?.duration_ms;
        (d > 0).then_some(d)
    }

    fn frame_at(&mut self, media: &MediaId, source_ms: f64) -> Option<&DecodedVideoFrame> {
        let fallback_key = ObjectId(String::new());
        self.fetch_stream_frame(&fallback_key, media, source_ms)
    }

    fn frame_at_stream(
        &mut self,
        stream_key: &ObjectId,
        media: &MediaId,
        source_ms: f64,
    ) -> Option<&DecodedVideoFrame> {
        self.fetch_stream_frame(stream_key, media, source_ms)
    }
}

impl VideoStreamDecoder {
    fn new(
        first_slide_index: usize,
        decode_target_size: Option<(u32, u32)>,
        compact_frame_bytes_estimate: usize,
    ) -> Self {
        Self {
            first_slide_index,
            decode_target_size,
            compact_frame_bytes_estimate: compact_frame_bytes_estimate.max(1),
            forward: None,
            reverse_window: VecDeque::new(),
            decoded_reverse_cache: None,
            decode_failed: false,
            forward_open_count: 0,
            reverse_load_count: 0,
            last_reverse_window_frames: 0,
        }
    }

    fn release_resources(&mut self) {
        self.forward = None;
        if !self.reverse_window.is_empty() {
            self.reverse_window.clear();
            self.reverse_window.shrink_to_fit();
        }
        self.decoded_reverse_cache = None;
    }

    fn reverse_window_span_ms(&self, meta: &MediaFileMeta) -> f64 {
        reverse_window_span_ms(
            self.compact_frame_bytes_estimate,
            meta.nominal_fps,
            REVERSE_WINDOW_MS,
        )
    }

    fn frame_tol_ms(meta: &MediaFileMeta) -> f64 {
        (1200.0 / meta.nominal_fps.max(1.0)).clamp(40.0, 150.0)
    }

    fn decode_reverse_target(&mut self, meta: &MediaFileMeta, clamped_ms: f64) -> bool {
        let Some(idx) = pick_nearest_compact_index(&self.reverse_window, clamped_ms) else {
            return false;
        };
        let (frame_pts, ref frame) = self.reverse_window[idx];
        if let CompactReverseFrame::Nv12(nv12) = frame {
            let need_decode = self
                .decoded_reverse_cache
                .as_ref()
                .is_none_or(|(cached_t, _)| !cached_t.is_finite() || (*cached_t - frame_pts).abs() > 1e-3);
            if need_decode {
                let entry = self.decoded_reverse_cache.get_or_insert_with(|| {
                    (
                        f64::NAN,
                        DecodedVideoFrame {
                            width: 0,
                            height: 0,
                            rgba: Vec::new(),
                        },
                    )
                });
                nv12.decode_to_rgba(meta.rotation_deg, &mut entry.1);
                entry.0 = frame_pts;
            }
        }
        true
    }

    fn prepare_frame_at(&mut self, meta: &MediaFileMeta, target_ms: f64) -> bool {
        let clamped_ms = target_ms.clamp(0.0, meta.duration_ms as f64);
        let tol = Self::frame_tol_ms(meta);

        // 1. Если открыто окно обратного хода и `clamped_ms` внутри него — отдаём из окна.
        if !self.reverse_window.is_empty() {
            let first_t = self.reverse_window.front().map(|(t, _)| *t).unwrap_or(0.0);
            let last_t = self.reverse_window.back().map(|(t, _)| *t).unwrap_or(0.0);
            if clamped_ms >= first_t - 1.0 && clamped_ms <= last_t + tol {
                return self.decode_reverse_target(meta, clamped_ms);
            }
            // Если продолжаем двигаться назад за левую границу окна — подгружаем предыдущее окно
            // с правой границей ровно на `clamped_ms`.
            if clamped_ms < first_t - 1.0 && (first_t - clamped_ms) <= 300.0 {
                let span = self.reverse_window_span_ms(meta);
                let win_start = (clamped_ms - span).max(0.0);
                let win_end = (clamped_ms + 1.0).min(meta.duration_ms as f64);
                self.load_reverse_window(meta, win_start, win_end);
                return !self.reverse_window.is_empty() && self.decode_reverse_target(meta, clamped_ms);
            }
            self.reverse_window.clear();
            self.reverse_window.shrink_to_fit();
            self.decoded_reverse_cache = None;
        }

        // 2. Потоковый прямой ход вперёд.
        let need_reopen = match &self.forward {
            None => true,
            Some(stream) => {
                if let Some((curr_t, _)) = &stream.curr {
                    clamped_ms + 2.0 < *curr_t
                } else {
                    false
                }
            }
        };

        if need_reopen {
            // Если это плавный шаг назад (LoopBackAndForth), а не прыжок Loop в начало — читаем обратное окно.
            let is_reverse_step = self
                .forward
                .as_ref()
                .and_then(|s| s.curr.as_ref())
                .is_some_and(|(curr_t, _)| *curr_t - clamped_ms > 2.0 && *curr_t - clamped_ms <= 250.0);
            if is_reverse_step {
                self.forward = None;
                let span = self.reverse_window_span_ms(meta);
                let win_start = (clamped_ms - span).max(0.0);
                let win_end = (clamped_ms + 1.0).min(meta.duration_ms as f64);
                self.load_reverse_window(meta, win_start, win_end);
                return !self.reverse_window.is_empty() && self.decode_reverse_target(meta, clamped_ms);
            }
            self.forward_open_count = self.forward_open_count.saturating_add(1);
            self.forward = autoreleasepool(|_| {
                open_forward_video_stream(&meta.path, clamped_ms, meta.rotation_deg, self.decode_target_size)
            });
            if let Some(stream) = &self.forward {
                self.decode_failed = false;
                if let Some((_, sample)) = &stream.curr {
                    let px = (sample.width as usize).saturating_mul(sample.height as usize);
                    self.compact_frame_bytes_estimate = if meta.has_alpha {
                        sample.rgba.len().max(1)
                    } else {
                        px.saturating_add(px / 2).max(1)
                    };
                }
            } else {
                self.decode_failed = true;
                return false;
            }
        }

        let Some(stream) = self.forward.as_mut() else {
            return false;
        };
        autoreleasepool(|_| advance_forward_stream(stream, clamped_ms, meta.rotation_deg));
        stream.curr.is_some()
    }

    fn cached_frame_at(&self, duration_ms: u64, target_ms: f64) -> Option<&DecodedVideoFrame> {
        let clamped_ms = target_ms.clamp(0.0, duration_ms as f64);
        if !self.reverse_window.is_empty() {
            let idx = pick_nearest_compact_index(&self.reverse_window, clamped_ms)?;
            return match &self.reverse_window[idx].1 {
                CompactReverseFrame::Rgba(f) => Some(f),
                CompactReverseFrame::Nv12(_) => self.decoded_reverse_cache.as_ref().map(|(_, f)| f),
            };
        }
        self.forward.as_ref()?.curr.as_ref().map(|(_, f)| f)
    }

    fn load_reverse_window(&mut self, meta: &MediaFileMeta, start_ms: f64, end_ms: f64) {
        self.reverse_window.clear();
        if let Some((t, _)) = &mut self.decoded_reverse_cache {
            *t = f64::NAN;
        }
        self.reverse_load_count = self.reverse_load_count.saturating_add(1);
        let budget = reverse_window_budget_bytes(self.compact_frame_bytes_estimate);
        let frames = autoreleasepool(|_| {
            read_video_window(
                &meta.path,
                start_ms,
                end_ms,
                meta.rotation_deg,
                meta.has_alpha,
                self.decode_target_size,
                budget,
                meta.nominal_fps,
            )
        });
        if frames.is_empty() {
            if meta.duration_ms > 0 {
                self.decode_failed = true;
            }
            self.last_reverse_window_frames = 0;
        } else {
            self.decode_failed = false;
            self.last_reverse_window_frames = frames.len();
            if let Some((_, sample)) = frames.back() {
                self.compact_frame_bytes_estimate = sample.byte_len().max(1);
            }
        }
        self.reverse_window = frames;
    }
}

fn pick_nearest_compact_index(
    frames: &VecDeque<(f64, CompactReverseFrame)>,
    target_ms: f64,
) -> Option<usize> {
    if frames.is_empty() {
        return None;
    }
    Some(
        frames
            .iter()
            .rposition(|(t, _)| *t <= target_ms + 1.0)
            .unwrap_or(0),
    )
}

fn cmtime_to_ms(t: CMTime) -> Option<f64> {
    if t.timescale <= 0 {
        return None;
    }
    let ms = (t.value as f64) * 1000.0 / (t.timescale as f64);
    ms.is_finite().then_some(ms)
}

fn track_has_alpha(track: &objc2_av_foundation::AVAssetTrack) -> bool {
    #[allow(deprecated)]
    let descs = unsafe { track.formatDescriptions() };
    let count = descs.count();
    for i in 0..count {
        let obj = descs.objectAtIndex(i);
        let desc: &CMFormatDescription =
            unsafe { &*(Retained::as_ptr(&obj) as *const CMFormatDescription) };
        let sub = unsafe { desc.media_sub_type() };
        if matches!(
            &sub.to_be_bytes(),
            b"ap4h" | b"ap4x" | b"ap4c" | b"rle " | b"BGRA" | b"RGBA" | b"argb"
        ) {
            return true;
        }
        if let Some(ext) = unsafe { desc.extension(kCMFormatDescriptionExtension_ContainsAlphaChannel) } {
            if ext.downcast_ref::<CFBoolean>().is_some_and(|b| b.value()) {
                return true;
            }
        }
    }
    false
}

fn probe_video_meta(path: &Path) -> Option<(u64, i32, u32, u32, f64, bool)> {
    let path_str = path.to_str()?;
    let ns_path = NSString::from_str(path_str);
    let url = NSURL::fileURLWithPath(&ns_path);
    let url_asset = unsafe { AVURLAsset::URLAssetWithURL_options(&url, None) };
    let asset: &AVAsset = &url_asset;
    #[allow(deprecated)]
    let dur = unsafe { asset.duration() };
    let dur_ms = cmtime_to_ms(dur).unwrap_or(0.0).max(0.0).round() as u64;

    let media_video = unsafe { AVMediaTypeVideo? };
    #[allow(deprecated)]
    let tracks = unsafe { asset.tracksWithMediaType(media_video) };
    if tracks.is_empty() {
        return None;
    }
    let track = tracks.objectAtIndex(0);
    #[allow(deprecated)]
    let tf = unsafe { track.preferredTransform() };
    let rot = rotation_degrees_from_affine(tf.a, tf.b);
    #[allow(deprecated)]
    let natural = unsafe { track.naturalSize() };
    let nat_w = (natural.width.abs().round() as u32).max(1);
    let nat_h = (natural.height.abs().round() as u32).max(1);
    #[allow(deprecated)]
    let raw_fps = unsafe { track.nominalFrameRate() } as f64;
    let fps = if raw_fps.is_finite() && raw_fps >= 1.0 {
        raw_fps.clamp(1.0, 120.0)
    } else {
        30.0
    };
    let has_alpha = track_has_alpha(&track);
    Some((dur_ms, rot, nat_w, nat_h, fps, has_alpha))
}

fn rotation_degrees_from_affine(a: f64, b: f64) -> i32 {
    let deg = b.atan2(a).to_degrees().round() as i32;
    let norm = ((deg % 360) + 360) % 360;
    match norm {
        45..=134 => 90,
        135..=224 => 180,
        225..=314 => 270,
        _ => 0,
    }
}

fn make_reader_settings(
    pixel_format: u32,
    target_size: Option<(u32, u32)>,
) -> Retained<NSDictionary<NSString, AnyObject>> {
    unsafe {
        let k_fmt: &NSString = &*(kCVPixelBufferPixelFormatTypeKey as *const _ as *const NSString);
        let v_fmt = NSNumber::new_u32(pixel_format);
        if let Some((w, h)) = target_size {
            let k_w: &NSString = &*(kCVPixelBufferWidthKey as *const _ as *const NSString);
            let k_h: &NSString = &*(kCVPixelBufferHeightKey as *const _ as *const NSString);
            let v_w = NSNumber::new_u32(w);
            let v_h = NSNumber::new_u32(h);
            let keys: [&NSString; 3] = [k_fmt, k_w, k_h];
            let vals: [&AnyObject; 3] = [
                &*(Retained::as_ptr(&v_fmt) as *const AnyObject),
                &*(Retained::as_ptr(&v_w) as *const AnyObject),
                &*(Retained::as_ptr(&v_h) as *const AnyObject),
            ];
            NSDictionary::from_slices(&keys, &vals)
        } else {
            let keys: [&NSString; 1] = [k_fmt];
            let vals: [&AnyObject; 1] = [&*(Retained::as_ptr(&v_fmt) as *const AnyObject)];
            NSDictionary::from_slices(&keys, &vals)
        }
    }
}

fn open_forward_video_stream(
    path: &Path,
    start_ms: f64,
    rotation_deg: i32,
    target_size: Option<(u32, u32)>,
) -> Option<ForwardVideoStream> {
    let path_str = path.to_str()?;
    let ns_path = NSString::from_str(path_str);
    let url = NSURL::fileURLWithPath(&ns_path);
    let url_asset = unsafe { AVURLAsset::URLAssetWithURL_options(&url, None) };
    let asset: &AVAsset = &url_asset;
    let media_video = unsafe { AVMediaTypeVideo? };
    #[allow(deprecated)]
    let tracks = unsafe { asset.tracksWithMediaType(media_video) };
    if tracks.is_empty() {
        return None;
    }
    let track = tracks.objectAtIndex(0);
    let reader = unsafe { AVAssetReader::assetReaderWithAsset_error(asset).ok()? };
    if start_ms > 1.0 {
        let start = unsafe { CMTime::new(start_ms.round() as i64, 1000) };
        let dur = unsafe { CMTime::new(i64::MAX / 4, 1000) };
        let range = CMTimeRange { start, duration: dur };
        unsafe {
            reader.setTimeRange(range);
        }
    }
    let settings = make_reader_settings(kCVPixelFormatType_32BGRA, target_size);
    let output = unsafe {
        AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(&track, Some(&settings))
    };
    unsafe {
        output.setAlwaysCopiesSampleData(false);
        reader.addOutput(&output);
        if !reader.startReading() {
            return None;
        }
    }
    let mut stream = ForwardVideoStream {
        reader,
        output,
        curr: None,
        next: None,
        eof: false,
    };
    stream.curr = read_next_video_frame(&stream.output, rotation_deg);
    if stream.curr.is_none() {
        stream.eof = true;
    } else {
        stream.next = read_next_video_frame(&stream.output, rotation_deg);
        if stream.next.is_none() {
            stream.eof = true;
        }
    }
    Some(stream)
}

fn advance_forward_stream(stream: &mut ForwardVideoStream, target_ms: f64, rotation_deg: i32) {
    while let Some((next_t, _)) = &stream.next {
        if *next_t > target_ms + 1.0 {
            break;
        }
        stream.curr = stream.next.take();
        if !stream.eof {
            stream.next = read_next_video_frame(&stream.output, rotation_deg);
            if stream.next.is_none() {
                stream.eof = true;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn read_video_window(
    path: &Path,
    start_ms: f64,
    end_ms: f64,
    rotation_deg: i32,
    has_alpha: bool,
    target_size: Option<(u32, u32)>,
    max_bytes: usize,
    nominal_fps: f64,
) -> VecDeque<(f64, CompactReverseFrame)> {
    let mut out = VecDeque::new();
    let Some(path_str) = path.to_str() else {
        return out;
    };
    let ns_path = NSString::from_str(path_str);
    let url = NSURL::fileURLWithPath(&ns_path);
    let url_asset = unsafe { AVURLAsset::URLAssetWithURL_options(&url, None) };
    let asset: &AVAsset = &url_asset;
    let Some(media_video) = (unsafe { AVMediaTypeVideo }) else {
        return out;
    };
    #[allow(deprecated)]
    let tracks = unsafe { asset.tracksWithMediaType(media_video) };
    if tracks.is_empty() {
        return out;
    }
    let track = tracks.objectAtIndex(0);
    let Ok(reader) = (unsafe { AVAssetReader::assetReaderWithAsset_error(asset) }) else {
        return out;
    };
    let start = unsafe { CMTime::new(start_ms.max(0.0).round() as i64, 1000) };
    let dur = unsafe { CMTime::new((end_ms - start_ms + 150.0).max(150.0).round() as i64, 1000) };
    unsafe {
        reader.setTimeRange(CMTimeRange { start, duration: dur });
    }
    let use_nv12 = !has_alpha;
    let pix_fmt = if use_nv12 {
        kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
    } else {
        kCVPixelFormatType_32BGRA
    };
    let settings = make_reader_settings(pix_fmt, target_size);
    let output = unsafe {
        AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(&track, Some(&settings))
    };
    unsafe {
        output.setAlwaysCopiesSampleData(false);
        reader.addOutput(&output);
        if !reader.startReading() {
            return out;
        }
    }

    let frame_step_ms = 1000.0 / nominal_fps.max(1.0);
    let mut used_bytes = 0usize;
    let mut pending_preroll: Option<(f64, Retained<CMSampleBuffer>)> = None;

    let push_sample = |pts_ms: f64,
                       sbuf: &CMSampleBuffer,
                       out: &mut VecDeque<(f64, CompactReverseFrame)>,
                       used_bytes: &mut usize| {
        let Some(pb) = (unsafe { sbuf.image_buffer() }) else {
            return;
        };
        let frame = if use_nv12 {
            pixel_buffer_to_nv12(&pb).map(CompactReverseFrame::Nv12)
        } else {
            pixel_buffer_bgra_to_rgba(&pb, rotation_deg).map(CompactReverseFrame::Rgba)
        };
        if let Some(frame) = frame {
            *used_bytes = used_bytes.saturating_add(frame.byte_len());
            out.push_back((pts_ms, frame));
            while *used_bytes > max_bytes && out.len() > 1 {
                if let Some((_, dropped)) = out.pop_front() {
                    *used_bytes = used_bytes.saturating_sub(dropped.byte_len());
                }
            }
        }
    };

    while let Some(sbuf) = unsafe { output.copyNextSampleBuffer() } {
        let pts = unsafe { sbuf.presentation_time_stamp() };
        let pts_ms = cmtime_to_ms(pts).unwrap_or(0.0).max(0.0);
        if pts_ms > end_ms && (!out.is_empty() || pending_preroll.is_some()) {
            break;
        }
        // Пропускаем лишние pre-roll кадры до `start_ms` без блокировки и копирования CVPixelBuffer,
        // оставляя только самый близкий к `start_ms` на случай редкого VFR-кадра.
        if pts_ms + frame_step_ms < start_ms {
            pending_preroll = Some((pts_ms, sbuf));
            continue;
        }
        if out.is_empty() && pts_ms > start_ms + 1.0 {
            if let Some((pre_pts, pre_sbuf)) = pending_preroll.take() {
                push_sample(pre_pts, &pre_sbuf, &mut out, &mut used_bytes);
            }
        } else {
            pending_preroll = None;
        }
        push_sample(pts_ms, &sbuf, &mut out, &mut used_bytes);
    }

    if out.is_empty() {
        if let Some((pre_pts, pre_sbuf)) = pending_preroll.take() {
            push_sample(pre_pts, &pre_sbuf, &mut out, &mut used_bytes);
        }
    }

    unsafe {
        reader.cancelReading();
    }
    out
}

fn read_next_video_frame(
    output: &AVAssetReaderTrackOutput,
    rotation_deg: i32,
) -> Option<(f64, DecodedVideoFrame)> {
    let sbuf = unsafe { output.copyNextSampleBuffer()? };
    let pts = unsafe { sbuf.presentation_time_stamp() };
    let pts_ms = cmtime_to_ms(pts).unwrap_or(0.0).max(0.0);
    let pb = unsafe { sbuf.image_buffer()? };
    let frame = pixel_buffer_bgra_to_rgba(&pb, rotation_deg)?;
    Some((pts_ms, frame))
}

fn detect_ycbcr_matrix(pb: &CVPixelBuffer, width: usize, height: usize) -> YCbCrMatrix {
    let buf: &CVBuffer = pb;
    let att = unsafe { buf.attachment(kCVImageBufferYCbCrMatrixKey, ptr::null_mut()) };
    if let Some(val) = att {
        if let Some(s) = val.downcast_ref::<CFString>() {
            if s == unsafe { kCVImageBufferYCbCrMatrix_ITU_R_601_4 } {
                return YCbCrMatrix::Bt601;
            }
            if s == unsafe { kCVImageBufferYCbCrMatrix_ITU_R_2020 } {
                return YCbCrMatrix::Bt2020;
            }
            if s == unsafe { kCVImageBufferYCbCrMatrix_ITU_R_709_2 } {
                return YCbCrMatrix::Bt709;
            }
        }
    }
    if width >= 1280 || height >= 720 {
        YCbCrMatrix::Bt709
    } else {
        YCbCrMatrix::Bt601
    }
}

fn pixel_buffer_to_nv12(pb: &CVPixelBuffer) -> Option<Nv12Frame> {
    if CVPixelBufferGetPlaneCount(pb) < 2 {
        return None;
    }
    let lock_rc = unsafe { CVPixelBufferLockBaseAddress(pb, CVPixelBufferLockFlags::ReadOnly) };
    if lock_rc != 0 {
        return None;
    }
    struct ReadLockGuard<'a>(&'a CVPixelBuffer);
    impl Drop for ReadLockGuard<'_> {
        fn drop(&mut self) {
            unsafe {
                CVPixelBufferUnlockBaseAddress(self.0, CVPixelBufferLockFlags::ReadOnly);
            }
        }
    }
    let _guard = ReadLockGuard(pb);

    let w = CVPixelBufferGetWidthOfPlane(pb, 0);
    let h = CVPixelBufferGetHeightOfPlane(pb, 0);
    let y_stride = CVPixelBufferGetBytesPerRowOfPlane(pb, 0);
    let y_base = CVPixelBufferGetBaseAddressOfPlane(pb, 0) as *const u8;

    let uv_w = CVPixelBufferGetWidthOfPlane(pb, 1);
    let uv_h = CVPixelBufferGetHeightOfPlane(pb, 1);
    let uv_stride = CVPixelBufferGetBytesPerRowOfPlane(pb, 1);
    let uv_base = CVPixelBufferGetBaseAddressOfPlane(pb, 1) as *const u8;

    let uv_row_bytes = uv_w.saturating_mul(2);
    if w == 0
        || h == 0
        || uv_w == 0
        || uv_h == 0
        || y_base.is_null()
        || uv_base.is_null()
        || y_stride < w
        || uv_stride < uv_row_bytes
    {
        return None;
    }

    let matrix = detect_ycbcr_matrix(pb, w, h);

    let mut y_plane = vec![0u8; w * h];
    if y_stride == w {
        let src = unsafe { std::slice::from_raw_parts(y_base, w * h) };
        y_plane.copy_from_slice(src);
    } else {
        for row in 0..h {
            let src = unsafe { std::slice::from_raw_parts(y_base.add(row * y_stride), w) };
            y_plane[row * w..(row + 1) * w].copy_from_slice(src);
        }
    }

    let mut uv_plane = vec![0u8; uv_row_bytes * uv_h];
    if uv_stride == uv_row_bytes {
        let src = unsafe { std::slice::from_raw_parts(uv_base, uv_row_bytes * uv_h) };
        uv_plane.copy_from_slice(src);
    } else {
        for row in 0..uv_h {
            let src = unsafe { std::slice::from_raw_parts(uv_base.add(row * uv_stride), uv_row_bytes) };
            uv_plane[row * uv_row_bytes..(row + 1) * uv_row_bytes].copy_from_slice(src);
        }
    }

    Some(Nv12Frame {
        width: w as u32,
        height: h as u32,
        y_plane,
        uv_plane,
        matrix,
    })
}

fn pixel_buffer_bgra_to_rgba(pb: &CVPixelBuffer, rotation_deg: i32) -> Option<DecodedVideoFrame> {
    let lock_rc = unsafe { CVPixelBufferLockBaseAddress(pb, CVPixelBufferLockFlags::ReadOnly) };
    if lock_rc != 0 {
        return None;
    }
    struct ReadLockGuard<'a>(&'a CVPixelBuffer);
    impl Drop for ReadLockGuard<'_> {
        fn drop(&mut self) {
            unsafe {
                CVPixelBufferUnlockBaseAddress(self.0, CVPixelBufferLockFlags::ReadOnly);
            }
        }
    }
    let _guard = ReadLockGuard(pb);

    let w = CVPixelBufferGetWidth(pb);
    let h = CVPixelBufferGetHeight(pb);
    let stride = CVPixelBufferGetBytesPerRow(pb);
    let base = CVPixelBufferGetBaseAddress(pb) as *const u8;
    if w == 0 || h == 0 || base.is_null() || stride < w * 4 {
        return None;
    }

    let (out_w, out_h) = match rotation_deg {
        90 | 270 => (h, w),
        _ => (w, h),
    };
    let mut rgba = vec![0u8; out_w * out_h * 4];

    for y in 0..h {
        let src_row = unsafe { std::slice::from_raw_parts(base.add(y * stride), w * 4) };
        for x in 0..w {
            let s = x * 4;
            let (dx, dy) = match rotation_deg {
                90 => (h - 1 - y, x),
                180 => (w - 1 - x, h - 1 - y),
                270 => (y, w - 1 - x),
                _ => (x, y),
            };
            let d = (dy * out_w + dx) * 4;
            rgba[d] = src_row[s + 2];
            rgba[d + 1] = src_row[s + 1];
            rgba[d + 2] = src_row[s];
            rgba[d + 3] = src_row[s + 3];
        }
    }

    Some(DecodedVideoFrame {
        width: out_w as u32,
        height: out_h as u32,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movie::{
        export_movie_to_path, timeline::plan_movie_timeline, MovieCodec, MovieFrameRate,
        MovieOptions, MoviePlayback, MovieResolution,
    };
    use mk_model::{
        Color, Document, Fill, Frame, LayoutId, MediaLibrary, MediaRepeat, Slide, SlideId,
        SlideObject, VideoObject,
    };
    use mk_render::FontLibrary;
    use mk_themes::{default_theme, new_presentation};
    use std::sync::Arc;

    /// Сгенерировать настоящий H.264 MP4 заданного размера из 2 цветных слайдов (красный → зелёный)
    /// через наш собственный AVAssetWriter, без внешних зависимостей.
    fn make_two_color_mp4(width: u32, height: u32, half_dur_s: f64) -> Vec<u8> {
        let mut p = new_presentation(default_theme());
        let make_slide = |id: &str, c: Color| {
            let mut s = Slide::new(LayoutId("blank".into()));
            s.id = SlideId(id.into());
            s.background = Some(Fill::solid(c));
            Arc::new(s)
        };
        p.slides = vec![
            make_slide("c1", Color::rgb(220, 30, 30)),
            make_slide("c2", Color::rgb(30, 200, 50)),
        ];
        let doc = Document {
            presentation: p,
            media: MediaLibrary::default(),
        };
        let fonts = FontLibrary::bundled_only();
        let tmp = tempfile::Builder::new().suffix(".mp4").tempfile().unwrap();
        let opts = MovieOptions {
            playback: MoviePlayback::SelfPlaying {
                slide_delay_s: half_dur_s,
                build_delay_s: 0.0,
            },
            resolution: MovieResolution::Custom { width, height },
            frame_rate: MovieFrameRate::Fps30,
            codec: MovieCodec::H264,
            ..Default::default()
        };
        export_movie_to_path(&doc, &fonts, &opts, tmp.path()).unwrap();
        std::fs::read(tmp.path()).unwrap()
    }

    #[test]
    fn duplicate_video_objects_sharing_media_do_not_reopen_decoder() {
        let mp4 = make_two_color_mp4(320, 180, 1.0);
        let mut media = MediaLibrary::default();
        let vid_id = media.insert(mp4, "video/mp4", None);

        let mut p = new_presentation(default_theme());
        let mut s = Slide::new(LayoutId("blank".into()));
        s.id = SlideId("dup".into());
        s.background = Some(Fill::solid(Color::WHITE));

        let mut va = VideoObject::new(vid_id.clone());
        va.duration_ms = Some(2_000);
        va.trim_start_ms = 0;
        va.volume = 0.0;
        let obj_a = SlideObject::video(Frame::new(40.0, 40.0, 400.0, 225.0), va);
        let id_a = obj_a.id.clone();

        let mut vb = VideoObject::new(vid_id.clone());
        vb.duration_ms = Some(2_000);
        vb.trim_start_ms = 1_000;
        vb.volume = 0.0;
        let obj_b = SlideObject::video(Frame::new(500.0, 40.0, 400.0, 225.0), vb);
        let id_b = obj_b.id.clone();

        s.objects = vec![obj_a, obj_b];
        p.slides = vec![Arc::new(s)];

        let doc = Document { presentation: p, media };
        let opts = MovieOptions {
            playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.0, build_delay_s: 0.0 },
            ..Default::default()
        };
        let tl = plan_movie_timeline(&doc, &opts).unwrap();
        let plan = MovieMediaPlan::build(&doc, &tl);
        let mut src = AvVideoFrameSource::new(&doc, &plan, 1280, 720).unwrap();

        // 25 кадров подряд: два объекта делят один MediaId, но читают разные окна времени (0..800 и 1000..1800 мс).
        for step in 0..25 {
            let t_a = step as f64 * 33.333;
            let t_b = 1_000.0 + t_a;
            let fa = src.frame_at_stream(&id_a, &vid_id, t_a).expect("кадр A");
            let mid_a = ((fa.height as usize / 2) * fa.width as usize + fa.width as usize / 2) * 4;
            assert!(
                fa.rgba[mid_a] > 160 && fa.rgba[mid_a + 1] < 90,
                "объект A на {t_a} мс должен быть красным, получено {:?}",
                &fa.rgba[mid_a..mid_a + 4]
            );

            let fb = src.frame_at_stream(&id_b, &vid_id, t_b).expect("кадр B");
            let mid_b = ((fb.height as usize / 2) * fb.width as usize + fb.width as usize / 2) * 4;
            assert!(
                fb.rgba[mid_b + 1] > 150 && fb.rgba[mid_b] < 90,
                "объект B на {t_b} мс должен быть зелёным, получено {:?}",
                &fb.rgba[mid_b..mid_b + 4]
            );
        }

        let (opens_a, _, _) = src.stream_stats(&id_a, &vid_id).unwrap();
        let (opens_b, _, _) = src.stream_stats(&id_b, &vid_id).unwrap();
        assert_eq!(opens_a, 1, "поток A не должен переоткрывать AVAssetReader на каждом кадре");
        assert_eq!(opens_b, 1, "поток B не должен переоткрывать AVAssetReader на каждом кадре");
    }

    #[test]
    fn uhd_4k_ping_pong_reverse_window_holds_many_nv12_frames_accurately() {
        // Настоящий 4K-клип (3840×2160, 1.0 с, 30 fps: 0..0.5 с красный, 0.5..1.0 с зелёный).
        let mp4 = make_two_color_mp4(3840, 2160, 0.5);
        let mut media = MediaLibrary::default();
        let vid_id = media.insert(mp4, "video/mp4", None);

        let mut p = new_presentation(default_theme());
        let mut s = Slide::new(LayoutId("blank".into()));
        s.id = SlideId("uhd4k".into());
        s.background = Some(Fill::solid(Color::BLACK));
        let mut v = VideoObject::new(vid_id.clone());
        v.duration_ms = Some(1_000);
        v.repeat = MediaRepeat::LoopBackAndForth;
        v.volume = 0.0;
        let obj = SlideObject::video(Frame::new(0.0, 0.0, 1920.0, 1080.0), v);
        let obj_id = obj.id.clone();
        s.objects = vec![obj];
        p.slides = vec![Arc::new(s)];

        let doc = Document { presentation: p, media };
        let opts = MovieOptions {
            playback: MoviePlayback::SelfPlaying { slide_delay_s: 1.0, build_delay_s: 0.0 },
            ..Default::default()
        };
        let tl = plan_movie_timeline(&doc, &opts).unwrap();
        let plan = MovieMediaPlan::build(&doc, &tl);
        // Полный 4K-экспорт (3840×2160): видео в натуральном размере 1:1.
        let mut src = AvVideoFrameSource::new(&doc, &plan, 3840, 2160).unwrap();

        let sample_center = |f: &DecodedVideoFrame| -> [u8; 4] {
            let i = ((f.height as usize / 2) * f.width as usize + f.width as usize / 2) * 4;
            [f.rgba[i], f.rgba[i + 1], f.rgba[i + 2], f.rgba[i + 3]]
        };

        // Прямой проход 0..966 мс (сохраняем эталонные цвета BGRA на 200 мс и 733 мс).
        let mut fwd_red = [0u8; 4];
        let mut fwd_green = [0u8; 4];
        for i in 0..30 {
            let t = i as f64 * (1000.0 / 30.0);
            let f = src.frame_at_stream(&obj_id, &vid_id, t).expect("прямой кадр 4K");
            assert_eq!((f.width, f.height), (3840, 2160));
            if i == 6 {
                fwd_red = sample_center(f);
            } else if i == 22 {
                fwd_green = sample_center(f);
            }
        }

        // Обратный проход 933..0 мс (LoopBackAndForth): должно хватать 2–3 окон по ~14–15 кадров NV12!
        let mut rev_red = [0u8; 4];
        let mut rev_green = [0u8; 4];
        let mut max_win_frames = 0usize;
        let t_rev = Instant::now();
        for i in (0..29).rev() {
            let t = i as f64 * (1000.0 / 30.0);
            let f = src.frame_at_stream(&obj_id, &vid_id, t).expect("обратный кадр 4K");
            assert_eq!((f.width, f.height), (3840, 2160));
            if i == 6 {
                rev_red = sample_center(f);
            } else if i == 22 {
                rev_green = sample_center(f);
            }
            if let Some((_, _, win_n)) = src.stream_stats(&obj_id, &vid_id) {
                max_win_frames = max_win_frames.max(win_n);
            }
        }
        let rev_dt = t_rev.elapsed();

        let (fwd_opens, rev_loads, _) = src.stream_stats(&obj_id, &vid_id).unwrap();
        eprintln!(
            "4K reverse (29 frames, 3840x2160 NV12): max_win_frames={max_win_frames}, rev_loads={rev_loads}, elapsed={:.3}s ({:.1} ms/f), fwd_red={fwd_red:?} rev_red={rev_red:?}, fwd_green={fwd_green:?} rev_green={rev_green:?}",
            rev_dt.as_secs_f64(),
            rev_dt.as_secs_f64() * 1000.0 / 29.0,
        );
        assert_eq!(fwd_opens, 1);
        assert!(
            max_win_frames >= 10,
            "обратное окно на 4K должно держать ≥10 кадров NV12 вместо 1–2, получено {max_win_frames}"
        );
        assert!(
            rev_loads <= 4,
            "для 1 с обратного хода 4K должно быть ≤4 загрузок окна, получено {rev_loads}"
        );
        // Сверяем точность распаковки NV12 против прямого BGRA-кадра.
        for c in 0..3 {
            assert!(
                (fwd_red[c] as i32 - rev_red[c] as i32).abs() <= 8,
                "цвет красного 4K NV12≠BGRA: fwd={fwd_red:?} rev={rev_red:?}"
            );
            assert!(
                (fwd_green[c] as i32 - rev_green[c] as i32).abs() <= 8,
                "цвет зелёного 4K NV12≠BGRA: fwd={fwd_green:?} rev={rev_green:?}"
            );
        }
    }
}
