//! «Файл › Уменьшить размер файла…»: крупные картинки уменьшаются до размера на
//! слайде (вдвое — для Retina), обрезка остаётся прежней, уменьшение — шаг отмены.
use std::sync::Arc;

use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, new_presentation};

/// Пёстрая PNG-картинка `w×h`: плохо сжимается, как фотография.
fn photo_png(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 7 + y * 13) as u8, (x * y) as u8, (x ^ y) as u8]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn frame(w: f64, h: f64) -> Frame {
    Frame::new(10.0, 10.0, w, h)
}

/// Документ с картинками на первом слайде: (байты, рамка, своя настройка объекта).
fn doc_with(images: Vec<(Vec<u8>, Frame, fn(&mut SlideObject))>) -> (Document, Vec<MediaId>) {
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let mut ids = Vec::new();
    for (bytes, f, tune) in images {
        let size = image::load_from_memory(&bytes).map(|i| (i.width(), i.height())).ok();
        let id = media.insert(bytes, "image/png", size);
        let mut o = SlideObject::image(f, id.clone());
        tune(&mut o);
        Arc::make_mut(&mut p.slides[0]).objects.push(o);
        ids.push(id);
    }
    (Document { presentation: p, media }, ids)
}

fn keep(_: &mut SlideObject) {}

fn image_of(p: &Presentation, i: usize) -> ImageObject {
    let objects: Vec<&SlideObject> = p.slides[0].objects.iter().filter(|o| matches!(o.content, ObjectContent::Image(_))).collect();
    let ObjectContent::Image(img) = &objects[i].content else { unreachable!() };
    img.clone()
}

#[test]
fn large_image_shrinks_to_twice_its_size_on_the_slide_keeping_crop() {
    // 800×600 картинка в рамке 100×75 с обрезкой половины ширины: видно 200×75 точек
    // всей картинки → нужно 400×150 пикселей, по большей стороне 400/800 = половина.
    let (doc, ids) = doc_with(vec![(photo_png(800, 600), frame(100.0, 75.0), |o| {
        if let ObjectContent::Image(img) = &mut o.content {
            img.crop = Some(Crop { left: 0.25, top: 0.0, right: 0.25, bottom: 0.0 });
        }
    })]);
    let replacements = file_size::smaller_images(&doc);
    assert_eq!(replacements.len(), 1);
    let (old, new) = &replacements[0];
    assert_eq!(old, &ids[0]);
    assert_eq!(new.info.pixel_size, Some((400, 300)), "пропорции те же, сторона — вдвое больше видимой");
    assert!(new.info.byte_len < doc.media.get(old).unwrap().info.byte_len);

    let smaller = file_size::with_smaller_images(&doc, &replacements);
    let img = image_of(&smaller.presentation, 0);
    assert_eq!(img.media, new.info.id);
    assert_eq!(img.crop, image_of(&doc.presentation, 0).crop, "обрезка задана долями и не меняется");
    assert!(file_size::file_bytes(&smaller) < file_size::file_bytes(&doc));
}

#[test]
fn small_original_size_and_shared_images_follow_their_largest_use() {
    let big = photo_png(600, 600);
    let (doc, _) = doc_with(vec![
        // Уже почти по размеру: 600 пикселей на рамку 280 точек (нужно 560) — не трогаем.
        (photo_png(600, 600), frame(280.0, 280.0), keep),
        // Одна и та же картинка дважды: большая рамка решает.
        (big.clone(), frame(50.0, 50.0), keep),
        (big, frame(400.0, 400.0), keep),
    ]);
    assert!(file_size::smaller_images(&doc).is_empty(), "{:?}", file_size::smaller_images(&doc).iter().map(|r| r.1.info.pixel_size).collect::<Vec<_>>());

    // «Исходный размер» зависит от числа пикселей — такую заливку не трогаем.
    let (mut doc, _) = doc_with(vec![]);
    let bytes = photo_png(800, 800);
    let id = doc.media.insert(bytes, "image/png", Some((800, 800)));
    let fill = Fill::Image { media: id, fit: ImageFit::Original, scale: None, tint: None };
    let shape = SlideObject::new(frame(50.0, 50.0), ObjectContent::Shape(ShapeObject { geometry: ShapeGeometry::Rectangle, fill, stroke: None, text: None, connection: None }));
    Arc::make_mut(&mut doc.presentation.slides[0]).objects.push(shape);
    assert!(file_size::smaller_images(&doc).is_empty());
}

#[test]
fn reducing_is_one_undo_step_and_the_copy_leaves_the_document_alone() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let (document, ids) = doc_with(vec![(photo_png(800, 600), frame(100.0, 75.0), keep)]);
    let doc = ws.add_document(document, Origin::User);

    let estimate = ws.file_size_estimate(&doc).unwrap();
    assert_eq!(estimate.images, 1);
    assert!(estimate.reduced < estimate.current, "{estimate:?}");

    let copy = dir.path().join("Меньше.mykey");
    assert_eq!(ws.write_reduced_copy(&doc, &copy).unwrap(), 1);
    assert_eq!(ws.read(&doc, |s| image_of(s.presentation(), 0).media).unwrap(), ids[0], "документ не тронут");
    let reopened = ws.open_file(&copy, Origin::User).unwrap();
    assert_ne!(ws.read(&reopened, |s| image_of(s.presentation(), 0).media).unwrap(), ids[0]);
    assert!(std::fs::metadata(&copy).unwrap().len() < estimate.current);
    assert!(ws.write_reduced_copy(&reopened, &copy).is_err(), "копия поверх самой себя");
    assert!(ws.write_reduced_copy(&doc, &copy).is_err(), "копия поверх другой открытой презентации");
    #[cfg(unix)]
    {
        let link = dir.path().join("Ссылка.mykey");
        std::os::unix::fs::symlink(&copy, &link).unwrap();
        assert!(ws.write_reduced_copy(&doc, &link).is_err(), "тот же файл другим путём");
    }
    #[cfg(target_os = "macos")]
    assert!(ws.write_reduced_copy(&doc, &dir.path().join("меньше.mykey")).is_err(), "на macOS регистр букв в имени не важен");

    assert_eq!(ws.reduce_file_size(&doc, Origin::User).unwrap(), 1);
    assert_ne!(ws.read(&doc, |s| image_of(s.presentation(), 0).media).unwrap(), ids[0]);
    assert_eq!(ws.reduce_file_size(&doc, Origin::User).unwrap(), 0, "второй раз уменьшать нечего");
    ws.undo(&doc, Origin::User).unwrap();
    assert_eq!(ws.read(&doc, |s| image_of(s.presentation(), 0).media).unwrap(), ids[0], "отмена возвращает исходную картинку");
}

#[test]
fn replacement_is_dropped_when_the_picture_grew_while_it_was_shrinking() {
    let (document, _) = doc_with(vec![(photo_png(800, 600), frame(100.0, 75.0), keep)]);
    let replacements = file_size::smaller_images(&document);
    assert_eq!(replacements.len(), 1);
    let before = &document.presentation;
    assert_eq!(file_size::still_needed(before, before, &replacements).len(), 1, "документ не менялся");
    let mut grown = before.clone();
    let slide = std::sync::Arc::make_mut(&mut grown.slides[0]);
    let o = slide.objects.iter_mut().find(|o| matches!(o.content, ObjectContent::Image(_))).unwrap();
    o.frame = frame(400.0, 300.0);
    assert!(file_size::still_needed(before, &grown, &replacements).is_empty(), "картинку растянули — прежняя замена мала");
}

/// Синтетический 16-бит PCM WAV заданной длительности (`sample_rate` Гц, 1 канал) с синусоидой.
fn tone_wav(duration_ms: u64, sample_rate: u32) -> Vec<u8> {
    let frames = ((duration_ms as u128 * sample_rate as u128) / 1000) as usize;
    let data_len = (frames * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..frames {
        let s = ((i as f64 * 440.0 * std::f64::consts::TAU / sample_rate as f64).sin() * 12_000.0) as i16;
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[test]
fn trimmed_audio_reduces_file_size_resets_trim_and_undoes_cleanly() {
    let ws = Workspace::new();
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let wav = tone_wav(4000, 24_000);
    let orig_len = wav.len() as u64;
    let audio_id = media.insert_with_duration(wav, "audio/wav", None, Some(4000));

    let mut a = AudioObject::new(audio_id.clone());
    a.duration_ms = Some(4000);
    a.trim_start_ms = 1000;
    a.trim_end_ms = Some(2500);
    let obj = SlideObject::new(frame(40.0, 40.0), ObjectContent::Audio(a));
    Arc::make_mut(&mut p.slides[0]).objects.push(obj);

    let doc = ws.add_document(Document { presentation: p, media }, Origin::User);

    // С выключенной обрезкой аудио не трогается.
    let disabled = ReduceFileSizeOptions {
        shrink_images: false,
        trim_media: false,
        movie_format: MovieReduceFormat::Original,
        movie_quality: MovieReduceQuality::P1080,
    };
    let est_off = ws.file_size_estimate_with(&doc, disabled).unwrap();
    assert_eq!(est_off.audio, 0);
    assert_eq!(est_off.reduced, est_off.current);

    // С включённой обрезкой оценка и реальное уменьшение сжимают/обрезают аудио.
    let trim_only = ReduceFileSizeOptions {
        shrink_images: false,
        trim_media: true,
        movie_format: MovieReduceFormat::Original,
        movie_quality: MovieReduceQuality::P1080,
    };
    let est = ws.file_size_estimate_with(&doc, trim_only).unwrap();
    assert_eq!(est.audio, 1);
    assert!(est.reduced < est.current, "{est:?}");

    let counts = ws.reduce_file_size_with(&doc, trim_only, Origin::User).unwrap();
    assert_eq!(counts.audio, 1);
    assert_eq!(counts.images, 0);

    let (after_audio, after_len) = ws
        .read(&doc, |s| {
            let ObjectContent::Audio(a) = &s.presentation().slides[0].objects.last().unwrap().content else {
                panic!("expected audio");
            };
            let len = s.document().media.get(&a.media).unwrap().info.byte_len;
            (a.clone(), len)
        })
        .unwrap();
    assert_ne!(after_audio.media, audio_id);
    assert!(after_len < orig_len / 2, "expected smaller audio: {after_len} vs {orig_len}");
    assert_eq!(after_audio.trim_start_ms, 0);
    assert_eq!(after_audio.trim_end_ms, None);
    let dur = after_audio.duration_ms.unwrap();
    assert!((1200..=1800).contains(&dur), "expected ~1500 ms after trim, got {dur}");

    // Отмена одним шагом возвращает исходный файл и границы обрезки.
    ws.undo(&doc, Origin::User).unwrap();
    let restored = ws
        .read(&doc, |s| {
            let ObjectContent::Audio(a) = &s.presentation().slides[0].objects.last().unwrap().content else {
                panic!("expected audio");
            };
            a.clone()
        })
        .unwrap();
    assert_eq!(restored.media, audio_id);
    assert_eq!(restored.trim_start_ms, 1000);
    assert_eq!(restored.trim_end_ms, Some(2500));
}

#[test]
fn shared_trimmed_audio_splits_cleanly_when_combined_clips_are_smaller() {
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let wav = tone_wav(6000, 24_000);
    let orig_id = media.insert_with_duration(wav, "audio/wav", None, Some(6000));

    // Два разных фрагмента по 1 с из 6-секундного файла (суммарно 2 с < 6 с).
    for (start, end) in [(0, 1000), (4000, 5000)] {
        let mut a = AudioObject::new(orig_id.clone());
        a.duration_ms = Some(6000);
        a.trim_start_ms = start;
        a.trim_end_ms = Some(end);
        Arc::make_mut(&mut p.slides[0])
            .objects
            .push(SlideObject::new(frame(40.0, 40.0), ObjectContent::Audio(a)));
    }
    let doc = Document { presentation: p, media };
    let opts = ReduceFileSizeOptions {
        shrink_images: false,
        trim_media: true,
        movie_format: MovieReduceFormat::Original,
        movie_quality: MovieReduceQuality::P1080,
    };
    let plan = file_size::build_reduce_plan(&doc, opts);
    assert_eq!(plan.media.audio, 1);
    assert_eq!(plan.media.object_patches.len(), 2);
    let reduced = file_size::with_reduce_plan(&doc, &plan);
    assert!(file_size::file_bytes(&reduced) < file_size::file_bytes(&doc));
}

#[cfg(target_os = "macos")]
fn synth_test_mov(width: u32, height: u32, frames: usize, fps: i32) -> Vec<u8> {
    use std::ptr;
    use std::sync::mpsc;
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_av_foundation::{
        AVAssetWriter, AVAssetWriterInput, AVAssetWriterInputPixelBufferAdaptor,
        AVFileTypeQuickTimeMovie, AVMediaTypeVideo, AVVideoCodecKey, AVVideoCodecTypeAppleProRes422,
        AVVideoHeightKey, AVVideoWidthKey,
    };
    use objc2_core_media::CMTime;
    use objc2_core_video::{
        kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_32BGRA,
        CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow, CVPixelBufferLockBaseAddress,
        CVPixelBufferLockFlags, CVPixelBufferPool, CVPixelBufferUnlockBaseAddress,
    };
    use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("src.mov");
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    let ft = unsafe { AVFileTypeQuickTimeMovie }.unwrap();
    let writer = unsafe { AVAssetWriter::assetWriterWithURL_fileType_error(&url, ft) }.unwrap();

    let (codec_k, w_k, h_k, codec_v) = unsafe {
        (AVVideoCodecKey.unwrap(), AVVideoWidthKey.unwrap(), AVVideoHeightKey.unwrap(), AVVideoCodecTypeAppleProRes422.unwrap())
    };
    let w_num = NSNumber::new_u32(width);
    let h_num = NSNumber::new_u32(height);
    let keys: [&NSString; 3] = [codec_k, w_k, h_k];
    let vals: [&AnyObject; 3] = [
        unsafe { &*(codec_v as *const NSString as *const AnyObject) },
        unsafe { &*(&*w_num as *const NSNumber as *const AnyObject) },
        unsafe { &*(&*h_num as *const NSNumber as *const AnyObject) },
    ];
    let settings: Retained<NSDictionary<NSString, AnyObject>> =
        NSDictionary::from_slices(&keys, &vals);
    let mt = unsafe { AVMediaTypeVideo }.unwrap();
    let input = unsafe { AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(mt, Some(&settings)) };
    let fmt_key = unsafe { &*(kCVPixelBufferPixelFormatTypeKey as *const _ as *const NSString) };
    let fmt_val = NSNumber::new_u32(kCVPixelFormatType_32BGRA);
    let pb_keys: [&NSString; 1] = [fmt_key];
    let pb_vals: [&AnyObject; 1] = [unsafe { &*(&*fmt_val as *const NSNumber as *const AnyObject) }];
    let pb_attrs: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::from_slices(&pb_keys, &pb_vals);
    let adaptor = unsafe {
        AVAssetWriterInputPixelBufferAdaptor::assetWriterInputPixelBufferAdaptorWithAssetWriterInput_sourcePixelBufferAttributes(
            &input,
            Some(&pb_attrs),
        )
    };
    unsafe {
        writer.addInput(&input);
        assert!(writer.startWriting());
        writer.startSessionAtSourceTime(CMTime::new(0, fps));
    }
    let pool = unsafe { adaptor.pixelBufferPool() }.unwrap();
    for f in 0..frames {
        while !unsafe { input.isReadyForMoreMediaData() } {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let mut pb_ptr = ptr::null_mut();
        let rc = unsafe { CVPixelBufferPool::create_pixel_buffer(None, &pool, ptr::NonNull::from(&mut pb_ptr)) };
        assert_eq!(rc, 0);
        let pb = unsafe { objc2_core_foundation::CFRetained::from_raw(ptr::NonNull::new_unchecked(pb_ptr)) };
        unsafe {
            CVPixelBufferLockBaseAddress(&pb, CVPixelBufferLockFlags(0));
            let base = CVPixelBufferGetBaseAddress(&pb) as *mut u8;
            let stride = CVPixelBufferGetBytesPerRow(&pb);
            for y in 0..height as usize {
                let row = std::slice::from_raw_parts_mut(base.add(y * stride), width as usize * 4);
                for x in 0..width as usize {
                    row[x * 4] = ((x + f * 17) & 0xff) as u8;
                    row[x * 4 + 1] = ((y + f * 9) & 0xff) as u8;
                    row[x * 4 + 2] = ((x ^ y ^ (f * 31)) & 0xff) as u8;
                    row[x * 4 + 3] = 255;
                }
            }
            CVPixelBufferUnlockBaseAddress(&pb, CVPixelBufferLockFlags(0));
            assert!(adaptor.appendPixelBuffer_withPresentationTime(&pb, CMTime::new(f as i64, fps)));
        }
    }
    let (tx, rx) = mpsc::channel();
    let block = RcBlock::new(move || {
        let _ = tx.send(());
    });
    unsafe {
        input.markAsFinished();
        writer.finishWritingWithCompletionHandler(&block);
    }
    rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
    std::fs::read(&path).unwrap()
}

#[cfg(target_os = "macos")]
#[test]
fn macos_avfoundation_reduces_trimmed_high_res_movie_to_720p_h264_and_hevc() {
    // 1920×1080 ProRes 422, 2 секунды (30 кадров при 15 к/с) → обрезаем до 0,5..1,5 с и сжимаем в 720p H.264.
    let mov = synth_test_mov(1920, 1080, 30, 15);
    let orig_len = mov.len() as u64;
    assert!(orig_len > 100_000, "ProRes test clip unexpectedly tiny: {orig_len}");

    let ws = Workspace::new();
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let vid_id = media.insert_with_duration(mov, "video/quicktime", Some((1920, 1080)), Some(2000));
    let mut v = VideoObject::new(vid_id.clone());
    v.duration_ms = Some(2000);
    v.trim_start_ms = 500;
    v.trim_end_ms = Some(1500);
    v.poster_time_ms = 800;
    Arc::make_mut(&mut p.slides[0])
        .objects
        .push(SlideObject::new(frame(40.0, 40.0), ObjectContent::Video(v)));

    let doc = ws.add_document(Document { presentation: p, media }, Origin::User);
    let opts = ReduceFileSizeOptions {
        shrink_images: false,
        trim_media: true,
        movie_format: MovieReduceFormat::H264,
        movie_quality: MovieReduceQuality::P720,
    };
    let est = ws.file_size_estimate_with(&doc, opts).unwrap();
    assert_eq!(est.movies, 1);
    assert!(est.reduced < est.current);

    let counts = ws.reduce_file_size_with(&doc, opts, Origin::User).unwrap();
    assert_eq!(counts.movies, 1);

    let (after_v, after_info) = ws
        .read(&doc, |s| {
            let ObjectContent::Video(v) = &s.presentation().slides[0].objects.last().unwrap().content else {
                panic!("expected video");
            };
            let info = s.document().media.get(&v.media).unwrap().info.clone();
            (v.clone(), info)
        })
        .unwrap();
    assert_ne!(after_v.media, vid_id);
    assert!(after_info.byte_len < orig_len / 5, "expected huge reduction from ProRes: {} vs {orig_len}", after_info.byte_len);
    assert_eq!(after_v.trim_start_ms, 0);
    assert_eq!(after_v.trim_end_ms, None);
    assert_eq!(after_v.poster_time_ms, 300, "постер смещён относительно нового начала клипа");
    if let Some((w, h)) = after_info.pixel_size {
        assert!(w <= 1280 && h <= 720, "expected <=720p, got {w}×{h}");
    }

    // Undo возвращает исходный ProRes и исходные границы обрезки; затем проверяем HEVC 1080p!
    ws.undo(&doc, Origin::User).unwrap();
    let hevc_opts = ReduceFileSizeOptions {
        shrink_images: false,
        trim_media: false,
        movie_format: MovieReduceFormat::Hevc,
        movie_quality: MovieReduceQuality::P1080,
    };
    let counts_hevc = ws.reduce_file_size_with(&doc, hevc_opts, Origin::User).unwrap();
    assert_eq!(counts_hevc.movies, 1);
    let (hevc_v, hevc_info) = ws
        .read(&doc, |s| {
            let ObjectContent::Video(v) = &s.presentation().slides[0].objects.last().unwrap().content else {
                panic!("expected video");
            };
            let info = s.document().media.get(&v.media).unwrap().info.clone();
            (v.clone(), info)
        })
        .unwrap();
    assert!(hevc_info.byte_len < orig_len / 5, "HEVC reduction failed: {} vs {orig_len}", hevc_info.byte_len);
    // При trim_media=false исходные границы обрезки должны остаться нетронутыми!
    assert_eq!(hevc_v.trim_start_ms, 500);
    assert_eq!(hevc_v.trim_end_ms, Some(1500));

    // Проверяем HEVC + 720p: должен быть настоящий кодек HEVC (hvc1/hev1) и размер <= 1280×720, а не H.264!
    ws.undo(&doc, Origin::User).unwrap();
    let hevc720_opts = ReduceFileSizeOptions {
        shrink_images: false,
        trim_media: false,
        movie_format: MovieReduceFormat::Hevc,
        movie_quality: MovieReduceQuality::P720,
    };
    let counts_hevc720 = ws.reduce_file_size_with(&doc, hevc720_opts, Origin::User).unwrap();
    assert_eq!(counts_hevc720.movies, 1);
    assert_eq!(counts_hevc720.failed_movies, 0);
    let (hevc720_info, hevc720_bytes) = ws
        .read(&doc, |s| {
            let ObjectContent::Video(v) = &s.presentation().slides[0].objects.last().unwrap().content else {
                panic!("expected video");
            };
            let entry = s.document().media.get(&v.media).unwrap();
            (entry.info.clone(), entry.bytes.to_vec())
        })
        .unwrap();
    let codec = probe_video_codec(&hevc720_bytes);
    assert!(
        matches!(codec.as_ref(), Some(b"hvc1" | b"hev1")),
        "HEVC 720p должен выводить настоящий HEVC, а не H.264; получено {:?}",
        codec.map(|c| String::from_utf8_lossy(&c).into_owned())
    );
    let (w720, h720) = hevc720_info.pixel_size.expect("pixel_size for HEVC 720p");
    assert!(w720 <= 1280 && h720 <= 720, "HEVC 720p должен быть <= 1280×720, получено {w720}×{h720}");
}

#[cfg(target_os = "macos")]
#[test]
fn macos_corrupt_video_fails_cleanly_without_mutating_document() {
    let ws = Workspace::new();
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    // Битый QuickTime-файл (заголовок ftyp есть, но поток повреждён).
    let mut corrupt = b"\x00\x00\x00\x14ftypqt  \x00\x00\x00\x00qt  ".to_vec();
    corrupt.extend(vec![0xAB; 4096]);
    let vid_id = media.insert_with_duration(corrupt, "video/quicktime", Some((1920, 1080)), Some(3000));
    let mut v = VideoObject::new(vid_id.clone());
    v.duration_ms = Some(3000);
    Arc::make_mut(&mut p.slides[0])
        .objects
        .push(SlideObject::new(frame(40.0, 40.0), ObjectContent::Video(v)));

    let doc = ws.add_document(Document { presentation: p, media }, Origin::User);
    let before = ws.read(&doc, |s| s.document().clone()).unwrap();

    let opts = ReduceFileSizeOptions {
        shrink_images: false,
        trim_media: true,
        movie_format: MovieReduceFormat::H264,
        movie_quality: MovieReduceQuality::P720,
    };
    let counts = ws.reduce_file_size_with(&doc, opts, Origin::User).unwrap();
    assert_eq!(counts.movies, 0);
    assert_eq!(counts.failed_movies, 1, "сбой экспорта должен быть явно посчитан, а не проглочен");

    let after = ws.read(&doc, |s| s.document().clone()).unwrap();
    assert_eq!(after.presentation, before.presentation, "документ не должен меняться при сбое экспорта");
    assert_eq!(after.media.iter().count(), before.media.iter().count(), "библиотека медиа не должна засоряться");
}

/// Минимальный валидный ISO BMFF / QuickTime с указанным FourCC видеокодека в `stsd`.
fn minimal_iso_with_codec(brand: &[u8; 4], codec: &[u8; 4], extra_bytes: usize) -> Vec<u8> {
    fn mk_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut b = Vec::with_capacity(8 + body.len());
        b.extend_from_slice(&((8 + body.len()) as u32).to_be_bytes());
        b.extend_from_slice(kind);
        b.extend_from_slice(body);
        b
    }
    let mut hdlr_body = vec![0u8; 12];
    hdlr_body[8..12].copy_from_slice(b"vide");
    let mut stsd_body = vec![0u8; 16];
    stsd_body[4..8].copy_from_slice(&1u32.to_be_bytes()); // entry_count = 1
    stsd_body[8..12].copy_from_slice(&8u32.to_be_bytes()); // entry size
    stsd_body[12..16].copy_from_slice(codec);
    let stbl = mk_box(b"stbl", &mk_box(b"stsd", &stsd_body));
    let minf = mk_box(b"minf", &stbl);
    let mut mdia_body = mk_box(b"hdlr", &hdlr_body);
    mdia_body.extend_from_slice(&minf);
    let trak = mk_box(b"trak", &mk_box(b"mdia", &mdia_body));
    let moov = mk_box(b"moov", &trak);
    let mut ftyp_body = Vec::from(*brand);
    ftyp_body.extend_from_slice(&[0u8; 4]);
    let mut out = mk_box(b"ftyp", &ftyp_body);
    out.extend_from_slice(&moov);
    out.extend(vec![0u8; extra_bytes]);
    out
}

#[test]
fn video_needs_reencode_checks_real_codec_and_bitrate_not_just_quicktime_mime() {
    // Компактный H.264 внутри .mov (>256 КБ, 10 с, 1080p) при выборе H.264 1080p не должен перекодироваться.
    let h264_mov = minimal_iso_with_codec(b"qt  ", b"avc1", 400_000);
    assert_eq!(probe_video_codec(&h264_mov), Some(*b"avc1"));
    let h264_entry = MediaEntry::new(
        MediaInfo {
            id: MediaId::for_bytes(&h264_mov),
            mime: "video/quicktime".into(),
            pixel_size: Some((1920, 1080)),
            duration_ms: Some(10_000),
            byte_len: h264_mov.len() as u64, point_size: None,
        },
        h264_mov.into(),
    );
    let opts_h264_1080 = ReduceFileSizeOptions {
        shrink_images: false,
        trim_media: false,
        movie_format: MovieReduceFormat::H264,
        movie_quality: MovieReduceQuality::P1080,
    };
    assert!(!file_size::video_needs_reencode(&h264_entry, opts_h264_1080));

    // Тот же H.264 при выборе HEVC или 720p — должен перекодироваться.
    assert!(file_size::video_needs_reencode(
        &h264_entry,
        ReduceFileSizeOptions { movie_format: MovieReduceFormat::Hevc, ..opts_h264_1080 }
    ));
    assert!(file_size::video_needs_reencode(
        &h264_entry,
        ReduceFileSizeOptions { movie_quality: MovieReduceQuality::P720, ..opts_h264_1080 }
    ));

    // ProRes в .mov — должен перекодироваться в H.264 даже если длина небольшая.
    let prores_mov = minimal_iso_with_codec(b"qt  ", b"apcn", 200_000);
    assert_eq!(probe_video_codec(&prores_mov), Some(*b"apcn"));
    let prores_entry = MediaEntry::new(
        MediaInfo {
            id: MediaId::for_bytes(&prores_mov),
            mime: "video/quicktime".into(),
            pixel_size: Some((1280, 720)),
            duration_ms: Some(10_000),
            byte_len: prores_mov.len() as u64, point_size: None,
        },
        prores_mov.into(),
    );
    assert!(file_size::video_needs_reencode(&prores_entry, opts_h264_1080));
}

#[test]
fn export_timeout_scales_with_clip_duration() {
    assert_eq!(file_size::export_timeout_for_duration_sec(0.0).as_secs(), 120);
    assert_eq!(file_size::export_timeout_for_duration_sec(30.0).as_secs(), 120);
    assert_eq!(file_size::export_timeout_for_duration_sec(300.0).as_secs(), 600);
    assert_eq!(file_size::export_timeout_for_duration_sec(5000.0).as_secs(), 3600);
}

#[test]
fn apply_reduce_plan_does_not_pollute_library_when_presentation_unchanged() {
    let p = new_presentation(default_theme());
    let mut session = Session::new(Document { presentation: p, media: MediaLibrary::default() });
    let before_count = session.document().media.iter().count();
    let fake_bytes: Vec<u8> = vec![1, 2, 3, 4];
    let fake_id = MediaId::for_bytes(&fake_bytes);
    let fake_entry = MediaEntry::new(
        MediaInfo {
            id: fake_id.clone(),
            mime: "image/jpeg".into(),
            pixel_size: Some((10, 10)),
            duration_ms: None,
            byte_len: fake_bytes.len() as u64, point_size: None,
        },
        fake_bytes.into(),
    );
    let plan = file_size::ReducePlan {
        images: vec![(MediaId("nonexistent-id".into()), fake_entry)],
        media: Default::default(),
    };
    assert!(session.apply_reduce_plan(&plan).is_none());
    assert_eq!(session.document().media.iter().count(), before_count, "библиотека медиа не должна меняться при пустом эффекте");
    assert!(session.document().media.get(&fake_id).is_none(), "неиспользованная запись не должна попадать в медиатеку");
}

#[test]
fn still_valid_plan_rechecks_size_savings_after_concurrent_edit() {
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let wav = tone_wav(6000, 24_000);
    let orig_id = media.insert_with_duration(wav, "audio/wav", None, Some(6000));

    // Два обрезанных объекта по 2 с из одного 6-секундного файла (2 + 2 = 4 с < 6 с).
    let mut ids = Vec::new();
    for (start, end) in [(0, 2000), (3000, 5000)] {
        let mut a = AudioObject::new(orig_id.clone());
        a.duration_ms = Some(6000);
        a.trim_start_ms = start;
        a.trim_end_ms = Some(end);
        let obj = SlideObject::new(frame(40.0, 40.0), ObjectContent::Audio(a));
        ids.push(obj.id.clone());
        Arc::make_mut(&mut p.slides[0]).objects.push(obj);
    }
    let before = Document { presentation: p.clone(), media: media.clone() };
    let opts = ReduceFileSizeOptions {
        shrink_images: false,
        trim_media: true,
        movie_format: MovieReduceFormat::Original,
        movie_quality: MovieReduceQuality::P1080,
    };
    let plan = file_size::build_reduce_plan(&before, opts);
    assert_eq!(plan.media.object_patches.len(), 2);

    // Пока шло сжатие, второй объект изменил границы обрезки — исходник останется в файле!
    let mut now = before.clone();
    if let ObjectContent::Audio(a) = &mut Arc::make_mut(&mut now.presentation.slides[0])
        .objects
        .iter_mut()
        .find(|o| o.id == ids[1])
        .unwrap()
        .content
    {
        a.trim_end_ms = Some(5500);
    }
    // Если оставить патч первого объекта, файл станет 6 с (исходник) + 2 с (обрезок) = 8 с > 6 с!
    // Повторная проверка «стало меньше» должна отбросить его целиком.
    let fresh = file_size::still_valid_plan(&before.presentation, &now, &plan);
    assert!(fresh.media.object_patches.is_empty(), "нельзя применять частичный патч, который раздувает файл");
    assert_eq!(fresh.media.audio, 0);
}

/// Поддельный цветовой профиль: кодировщик его не проверяет, нужен только сегмент APP2 «ICC_PROFILE» в выходе.
const FAKE_ICC: &[u8] = b"fake display p3 profile for the test";

fn has_icc(jpeg: &[u8]) -> bool {
    jpeg.windows(12).any(|w| w == b"ICC_PROFILE\0")
}

/// Снимок с телефона: пиксели в файле лежат боком (600×800), EXIF Orientation = 6 ставит его прямо (800×600).
fn sideways_photo_jpeg() -> Vec<u8> {
    let stored = image::RgbImage::from_fn(600, 800, |x, y| image::Rgb([(x * 7 + y * 13) as u8, (x * y) as u8, if x < 60 && y < 60 { 255 } else { (x ^ y) as u8 }]));
    let mut jpeg = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95);
    image::ImageEncoder::set_icc_profile(&mut encoder, FAKE_ICC.to_vec()).unwrap();
    encoder.encode_image(&stored).unwrap();
    let mut app1 = vec![0xFF, 0xE1, 0x00, 34];
    app1.extend(b"Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0");
    jpeg.splice(2..2, app1);
    jpeg
}

#[test]
fn sideways_phone_photo_shrinks_upright() {
    let bytes = sideways_photo_jpeg();
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let id = media.insert(bytes, "image/jpeg", Some((800, 600)));
    Arc::make_mut(&mut p.slides[0]).objects.push(SlideObject::image(frame(100.0, 75.0), id.clone()));
    let doc = Document { presentation: p, media };

    let replacements = file_size::smaller_images(&doc);
    assert_eq!(replacements.len(), 1);
    let new = &replacements[0].1;
    assert_eq!(new.info.pixel_size, Some((200, 150)), "прямой размер, вдвое больше рамки");
    let small = image::load_from_memory(&new.bytes).unwrap();
    assert_eq!((small.width(), small.height()), (200, 150), "пиксели тоже прямые: файл без EXIF");
    assert!(has_icc(&new.bytes), "цветовой профиль снимка сохранён");
}
