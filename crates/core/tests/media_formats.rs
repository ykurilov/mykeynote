//! Тесты форматов фильмов, аудио и картинок при вставке и «Оптимизировать для iPhone и iPad».
use std::sync::Arc;
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, new_presentation};

fn make_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(&((8 + body.len()) as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out
}

/// Построить минимальный валидный ISO BMFF / QuickTime видеофайл с заданным кодеком,
/// размером кадра, опциональным `colr`/`nclx` (transfer) и `depth` в `VisualSampleEntry`.
fn build_synthetic_video(
    brand: Option<&[u8; 4]>,
    codec: &[u8; 4],
    width: u32,
    height: u32,
    depth: u16,
    colr_transfer: Option<u16>,
    add_dvvc: bool,
) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(b) = brand {
        let mut ftyp = Vec::new();
        ftyp.extend_from_slice(b);
        ftyp.extend_from_slice(&0u32.to_be_bytes());
        ftyp.extend_from_slice(b);
        out.extend_from_slice(&make_box(b"ftyp", &ftyp));
    }

    // VisualSampleEntry: 78 fixed bytes (excluding 8-byte box header) + optional child boxes.
    let mut vse_body = vec![0u8; 78];
    // width / height at body offset 24..28 (entry offset 32..36)
    vse_body[24..26].copy_from_slice(&(width as u16).to_be_bytes());
    vse_body[26..28].copy_from_slice(&(height as u16).to_be_bytes());
    // depth at body offset 74..76 (entry offset 82..84)
    vse_body[74..76].copy_from_slice(&depth.to_be_bytes());
    vse_body[76..78].copy_from_slice(&(-1i16).to_be_bytes());
    if let Some(tf) = colr_transfer {
        let mut colr = Vec::new();
        colr.extend_from_slice(b"nclx");
        colr.extend_from_slice(&9u16.to_be_bytes()); // BT.2020 primaries
        colr.extend_from_slice(&tf.to_be_bytes()); // 16=PQ, 18=HLG, 1=BT.709
        colr.extend_from_slice(&9u16.to_be_bytes()); // BT.2020 matrix
        colr.push(0);
        vse_body.extend_from_slice(&make_box(b"colr", &colr));
    }
    if add_dvvc {
        vse_body.extend_from_slice(&make_box(b"dvvC", &[1, 0, 0x10, 0x20, 0, 0, 0, 0]));
    }
    let entry = make_box(codec, &vse_body);

    let mut stsd_body = Vec::new();
    stsd_body.extend_from_slice(&0u32.to_be_bytes()); // version + flags
    stsd_body.extend_from_slice(&1u32.to_be_bytes()); // entry_count = 1
    stsd_body.extend_from_slice(&entry);
    let stsd = make_box(b"stsd", &stsd_body);
    let stbl = make_box(b"stbl", &stsd);
    let minf = make_box(b"minf", &stbl);

    let mut hdlr_body = vec![0u8; 24];
    hdlr_body[8..12].copy_from_slice(b"vide");
    let hdlr = make_box(b"hdlr", &hdlr_body);

    let mut mdia_body = Vec::new();
    mdia_body.extend_from_slice(&hdlr);
    mdia_body.extend_from_slice(&minf);
    let mdia = make_box(b"mdia", &mdia_body);

    // tkhd v0: matrix at offset 40..76 (identity), width at 76..80, height at 80..84
    let mut tkhd_body = vec![0u8; 84];
    tkhd_body[40..44].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    tkhd_body[56..60].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    tkhd_body[72..76].copy_from_slice(&0x4000_0000u32.to_be_bytes());
    tkhd_body[76..80].copy_from_slice(&(width << 16).to_be_bytes());
    tkhd_body[80..84].copy_from_slice(&(height << 16).to_be_bytes());
    let tkhd = make_box(b"tkhd", &tkhd_body);

    let mut trak_body = Vec::new();
    trak_body.extend_from_slice(&tkhd);
    trak_body.extend_from_slice(&mdia);
    let trak = make_box(b"trak", &trak_body);

    let mut mvhd_body = vec![0u8; 20];
    mvhd_body[12..16].copy_from_slice(&1000u32.to_be_bytes());
    mvhd_body[16..20].copy_from_slice(&2000u32.to_be_bytes());
    let mvhd = make_box(b"mvhd", &mvhd_body);

    let mut moov_body = Vec::new();
    moov_body.extend_from_slice(&mvhd);
    moov_body.extend_from_slice(&trak);
    out.extend_from_slice(&make_box(b"moov", &moov_body));
    out.extend_from_slice(&make_box(b"mdat", &[0u8; 32]));
    out
}

#[test]
fn probe_video_format_detects_codecs_hdr_alpha_and_classic_mov() {
    let h264 = build_synthetic_video(Some(b"mp42"), b"avc1", 1920, 1080, 24, Some(1), false);
    let p_h264 = probe_video_format(&h264).unwrap();
    assert_eq!(p_h264.mime, "video/mp4");
    assert_eq!(p_h264.video_codec, Some(*b"avc1"));
    assert_eq!(p_h264.pixel_size, Some((1920, 1080)));
    assert!(!p_h264.is_hdr);
    assert!(!p_h264.has_alpha);

    let pq = build_synthetic_video(Some(b"M4V "), b"hvc1", 3840, 2160, 24, Some(16), false);
    let p_pq = probe_video_format(&pq).unwrap();
    assert_eq!(p_pq.mime, "video/x-m4v");
    assert_eq!(p_pq.video_codec, Some(*b"hvc1"));
    assert!(p_pq.is_hdr, "PQ (transfer=16) должен определяться как HDR");
    assert!(!p_pq.has_alpha);

    let dv = build_synthetic_video(Some(b"M4V "), b"hvc1", 1920, 1080, 24, Some(18), true);
    let p_dv = probe_video_format(&dv).unwrap();
    assert!(p_dv.is_hdr, "HLG/Dolby Vision должен определяться как HDR");

    let prores_alpha = build_synthetic_video(Some(b"qt  "), b"ap4h", 1280, 720, 32, None, false);
    let p_pr = probe_video_format(&prores_alpha).unwrap();
    assert_eq!(p_pr.mime, "video/quicktime");
    assert_eq!(p_pr.video_codec, Some(*b"ap4h"));
    assert!(p_pr.has_alpha, "ProRes 4444 / depth=32 должен определять альфа-канал");

    // Классический QuickTime .mov без бокса ftyp (начинается с moov).
    let classic_mov = build_synthetic_video(None, b"avc1", 640, 360, 24, None, false);
    let p_classic = probe_video_format(&classic_mov).unwrap();
    assert_eq!(p_classic.mime, "video/quicktime");
    assert_eq!(p_classic.pixel_size, Some((640, 360)));
    assert_eq!(p_classic.video_codec, Some(*b"avc1"));

    // AVIF не должен приниматься за видео.
    let mut avif = Vec::new();
    avif.extend_from_slice(&make_box(b"ftyp", b"avif\0\0\0\0avifmif1"));
    assert!(probe_video_format(&avif).is_none());
}

#[test]
fn probe_audio_recognizes_caf_flac_and_aiff() {
    let mut caf = b"caff".to_vec();
    caf.extend_from_slice(&[0u8; 32]);
    assert_eq!(probe_audio(&caf).unwrap().mime, "audio/x-caf");

    let mut flac = b"fLaC".to_vec();
    flac.extend_from_slice(&[0u8; 32]);
    assert_eq!(probe_audio(&flac).unwrap().mime, "audio/flac");

    let mut aiff = b"FORM\0\0\0\x20AIFF".to_vec();
    aiff.extend_from_slice(&[0u8; 20]);
    assert_eq!(probe_audio(&aiff).unwrap().mime, "audio/aiff");
}

#[test]
fn compatibility_decision_matches_keynote_rules() {
    let h264_1080 = VideoFormatProbe {
        mime: "video/mp4",
        pixel_size: Some((1920, 1080)),
        duration_ms: Some(3000),
        video_codec: Some(*b"avc1"),
        is_hdr: false,
        has_alpha: false,
    };
    let h264_4k = VideoFormatProbe { pixel_size: Some((3840, 2160)), ..h264_1080.clone() };
    let hevc_1080 = VideoFormatProbe { video_codec: Some(*b"hvc1"), ..h264_1080.clone() };
    let prores = VideoFormatProbe {
        mime: "video/quicktime",
        video_codec: Some(*b"ap4h"),
        has_alpha: true,
        ..h264_1080.clone()
    };
    let hdr_hevc = VideoFormatProbe { video_codec: Some(*b"hvc1"), is_hdr: true, ..h264_1080.clone() };
    let legacy = VideoFormatProbe { video_codec: Some(*b"mp4v"), ..h264_1080.clone() };

    let off = MediaInsertOptions::default();
    assert_eq!(video_needs_compatibility_conversion(&h264_1080, off), None);
    assert_eq!(video_needs_compatibility_conversion(&hevc_1080, off), None);
    assert_eq!(video_needs_compatibility_conversion(&prores, off), None);
    assert_eq!(
        video_needs_compatibility_conversion(&legacy, off),
        Some(VideoConversionReason::IncompatibleCodec)
    );

    let older = MediaInsertOptions { optimize_for_older_devices: true, optimize_for_ios: false };
    assert_eq!(video_needs_compatibility_conversion(&h264_1080, older), None);
    assert_eq!(
        video_needs_compatibility_conversion(&hevc_1080, older),
        Some(VideoConversionReason::OlderDevices)
    );
    assert_eq!(
        video_needs_compatibility_conversion(&prores, older),
        Some(VideoConversionReason::OlderDevices)
    );
    assert_eq!(
        video_needs_compatibility_conversion(&hdr_hevc, older),
        Some(VideoConversionReason::OlderDevices)
    );

    let ios = MediaInsertOptions { optimize_for_older_devices: false, optimize_for_ios: true };
    assert_eq!(video_needs_compatibility_conversion(&h264_1080, ios), None);
    assert_eq!(video_needs_compatibility_conversion(&hevc_1080, ios), None);
    assert_eq!(
        video_needs_compatibility_conversion(&h264_4k, ios),
        Some(VideoConversionReason::IosDevices)
    );
    assert_eq!(
        video_needs_compatibility_conversion(&prores, ios),
        Some(VideoConversionReason::IosDevices)
    );
    assert_eq!(
        video_needs_compatibility_conversion(&hdr_hevc, ios),
        Some(VideoConversionReason::IosDevices)
    );
}

#[test]
fn webp_converts_to_jpeg_or_png_only_when_optimization_enabled() {
    let opaque_img = image::RgbaImage::from_pixel(32, 24, image::Rgba([20, 120, 220, 255]));
    let mut opaque_webp = std::io::Cursor::new(Vec::new());
    opaque_img.write_to(&mut opaque_webp, image::ImageFormat::WebP).unwrap();
    let opaque_bytes = opaque_webp.into_inner();

    // По умолчанию WebP хранится как есть.
    let kept = prepare_picture_with(opaque_bytes.clone(), MediaInsertOptions::default()).unwrap();
    assert_eq!(kept.mime, "image/webp");

    // С оптимизацией для старых устройств непрозрачный WebP становится JPEG.
    let opts = MediaInsertOptions { optimize_for_older_devices: true, optimize_for_ios: false };
    let converted = prepare_picture_with(opaque_bytes, opts).unwrap();
    assert_eq!(converted.mime, "image/jpeg");
    assert_eq!(converted.pixel_size, Some((32, 24)));

    // Прозрачный WebP при оптимизации становится PNG, сохраняя альфа-канал.
    let mut alpha_img = image::RgbaImage::from_pixel(32, 24, image::Rgba([20, 120, 220, 255]));
    alpha_img.put_pixel(4, 4, image::Rgba([20, 120, 220, 0]));
    let mut alpha_webp = std::io::Cursor::new(Vec::new());
    alpha_img.write_to(&mut alpha_webp, image::ImageFormat::WebP).unwrap();
    let conv_alpha = prepare_picture_with(alpha_webp.into_inner(), opts).unwrap();
    assert_eq!(conv_alpha.mime, "image/png");
    let decoded = image::load_from_memory(&conv_alpha.bytes).unwrap().to_rgba8();
    assert_eq!(decoded.get_pixel(4, 4).0[3], 0, "прозрачность WebP должна сохраниться в PNG");
}

#[cfg(target_os = "macos")]
fn synth_real_video(prores: bool, width: u32, height: u32) -> Vec<u8> {
    use std::ptr;
    use std::sync::mpsc;
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_av_foundation::{
        AVAssetWriter, AVAssetWriterInput, AVAssetWriterInputPixelBufferAdaptor,
        AVFileTypeMPEG4, AVFileTypeQuickTimeMovie, AVMediaTypeVideo, AVVideoCodecKey,
        AVVideoCodecTypeAppleProRes422, AVVideoCodecTypeH264, AVVideoHeightKey, AVVideoWidthKey,
    };
    use objc2_core_media::CMTime;
    use objc2_core_video::{
        kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_32BGRA,
        CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow, CVPixelBufferLockBaseAddress,
        CVPixelBufferLockFlags, CVPixelBufferPool, CVPixelBufferUnlockBaseAddress,
    };
    use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(if prores { "src.mov" } else { "src.mp4" });
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    let ft = unsafe {
        if prores { AVFileTypeQuickTimeMovie } else { AVFileTypeMPEG4 }
    }
    .unwrap();
    let writer = unsafe { AVAssetWriter::assetWriterWithURL_fileType_error(&url, ft) }.unwrap();
    let (codec_k, w_k, h_k, codec_v) = unsafe {
        (
            AVVideoCodecKey.unwrap(),
            AVVideoWidthKey.unwrap(),
            AVVideoHeightKey.unwrap(),
            if prores { AVVideoCodecTypeAppleProRes422.unwrap() } else { AVVideoCodecTypeH264.unwrap() },
        )
    };
    let w_num = NSNumber::new_u32(width);
    let h_num = NSNumber::new_u32(height);
    let keys: [&NSString; 3] = [codec_k, w_k, h_k];
    let vals: [&AnyObject; 3] = [
        unsafe { &*(codec_v as *const NSString as *const AnyObject) },
        unsafe { &*(&*w_num as *const NSNumber as *const AnyObject) },
        unsafe { &*(&*h_num as *const NSNumber as *const AnyObject) },
    ];
    let settings: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::from_slices(&keys, &vals);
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
        writer.startSessionAtSourceTime(CMTime::new(0, 15));
    }
    let pool = unsafe { adaptor.pixelBufferPool() }.unwrap();
    for f in 0..10 {
        while !unsafe { input.isReadyForMoreMediaData() } {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let mut pb_ptr = ptr::null_mut();
        assert_eq!(unsafe { CVPixelBufferPool::create_pixel_buffer(None, &pool, ptr::NonNull::from(&mut pb_ptr)) }, 0);
        let pb = unsafe { objc2_core_foundation::CFRetained::from_raw(ptr::NonNull::new_unchecked(pb_ptr)) };
        unsafe {
            CVPixelBufferLockBaseAddress(&pb, CVPixelBufferLockFlags(0));
            let base = CVPixelBufferGetBaseAddress(&pb) as *mut u8;
            let stride = CVPixelBufferGetBytesPerRow(&pb);
            for y in 0..height as usize {
                let row = std::slice::from_raw_parts_mut(base.add(y * stride), width as usize * 4);
                for px in row.chunks_exact_mut(4) {
                    px[0] = 200;
                    px[1] = 100;
                    px[2] = (f * 20) as u8;
                    px[3] = 255;
                }
            }
            CVPixelBufferUnlockBaseAddress(&pb, CVPixelBufferLockFlags(0));
            assert!(adaptor.appendPixelBuffer_withPresentationTime(&pb, CMTime::new(f as i64, 15)));
        }
    }
    unsafe { input.markAsFinished() };
    let (tx, rx) = mpsc::channel();
    let block = RcBlock::new(move || {
        let _ = tx.send(());
    });
    unsafe { writer.finishWritingWithCompletionHandler(&block) };
    rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
    std::fs::read(&path).unwrap()
}

#[cfg(target_os = "macos")]
#[test]
fn macos_prores_converts_to_h264_on_insert_and_optimize_movies_command() {
    let prores = synth_real_video(true, 320, 180);
    let p_src = probe_video_format(&prores).unwrap();
    assert!(p_src.video_codec.is_some_and(is_prores_codec), "исходник должен быть ProRes: {:?}", p_src.video_codec);

    // 1. Вставка с включённой оптимизацией для старых устройств перекодирует ProRes → H.264 MP4.
    let dir = tempfile::tempdir().unwrap();
    let src_path = dir.path().join("clip.mov");
    std::fs::write(&src_path, &prores).unwrap();
    let prepared = prepare_video_path_with(
        &src_path,
        MediaInsertOptions { optimize_for_older_devices: true, optimize_for_ios: false },
    )
    .unwrap();
    assert_eq!(prepared.mime, "video/mp4");
    assert_eq!(probe_video_codec(&prepared.bytes), Some(*b"avc1"));
    let pr_note = prepared.conversion_note.as_ref().expect("заметка о перекодировании ProRes");
    assert!(!pr_note.alert, "обычное перекодирование ProRes без альфы и HDR идёт без окна: {pr_note:?}");

    // 2. Команда Workspace::optimize_movies («Формат › Фильм › Оптимизировать для iPhone и iPad»):
    // перекодирует ProRes-фильм, не трогает уже оптимальный H.264 320×180, и откатывается по Undo.
    let h264 = synth_real_video(false, 320, 180);
    let ws = Workspace::new();
    let mut pres = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let pr_id = media.insert_with_duration(prores.clone(), "video/quicktime", Some((320, 180)), Some(667));
    let ok_id = media.insert_with_duration(h264, "video/mp4", Some((320, 180)), Some(667));
    let obj_pr = SlideObject::video(Frame::new(50.0, 50.0, 320.0, 180.0), VideoObject::new(pr_id.clone()));
    let obj_ok = SlideObject::video(Frame::new(400.0, 50.0, 320.0, 180.0), VideoObject::new(ok_id.clone()));
    let pr_obj_id = obj_pr.id.clone();
    let ok_obj_id = obj_ok.id.clone();
    {
        let s0 = Arc::make_mut(&mut pres.slides[0]);
        s0.objects.push(obj_pr);
        s0.objects.push(obj_ok);
    }
    let doc_id = ws.add_document(Document { presentation: pres, media }, Origin::User);

    let res = ws.optimize_movies(&doc_id, &[pr_obj_id.clone(), ok_obj_id.clone()], Origin::User).unwrap();
    assert_eq!(res.optimized, 1);
    assert_eq!(res.already_optimal, 1);
    assert_eq!(res.failed, 0);

    let snap = ws.snapshot(&doc_id).unwrap();
    let new_pr_media = match &snap.presentation.slides[0].objects.iter().find(|o| o.id == pr_obj_id).unwrap().content {
        ObjectContent::Video(v) => v.media.clone(),
        _ => panic!("expected video"),
    };
    assert_ne!(new_pr_media, pr_id);
    let new_bytes = &snap.media.get(&new_pr_media).unwrap().bytes;
    assert_eq!(probe_video_codec(new_bytes), Some(*b"avc1"));

    // Undo возвращает исходный ProRes.
    ws.undo(&doc_id, Origin::User).unwrap();
    let after_undo = ws.snapshot(&doc_id).unwrap();
    let restored = match &after_undo.presentation.slides[0].objects.iter().find(|o| o.id == pr_obj_id).unwrap().content {
        ObjectContent::Video(v) => v.media.clone(),
        _ => panic!("expected video"),
    };
    assert_eq!(restored, pr_id);
}

#[cfg(target_os = "macos")]
#[test]
fn macos_bmp_converts_via_sips() {
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("a.png");
    let bmp = dir.path().join("a.bmp");
    image::RgbaImage::from_pixel(24, 16, image::Rgba([30, 180, 70, 255])).save(&png).unwrap();
    let st = std::process::Command::new("/usr/bin/sips")
        .args(["-s", "format", "bmp"])
        .arg(&png)
        .arg("--out")
        .arg(&bmp)
        .output()
        .unwrap();
    assert!(st.status.success());
    let bmp_bytes = std::fs::read(&bmp).unwrap();
    let prepared = prepare_picture(bmp_bytes).unwrap();
    assert!(prepared.mime == "image/jpeg" || prepared.mime == "image/png");
    assert_eq!(prepared.pixel_size, Some((24, 16)));
    let bmp_note = prepared.conversion_note.as_ref().expect("conversion_note для BMP должен присутствовать");
    assert!(bmp_note.text.contains("BMP"), "{bmp_note:?}");
    assert!(!bmp_note.alert, "обычная конверсия BMP не должна открывать окно: {bmp_note:?}");
}

#[test]
fn animated_webp_is_preserved_with_note_and_optimization_failures_report_note() {
    // 1. Анимированный WebP (VP8X с флагом анимации 0x02 + чанк ANIM) не плющится при оптимизации,
    // сохраняет image/webp и возвращает предупреждение (alert=true).
    let mut anim_webp = Vec::new();
    let vp8x_body = [0x02u8, 0, 0, 0, 15, 0, 0, 15, 0, 0]; // anim bit = 0x02, 16x16
    let anim_body = [0u8; 6];
    let payload_len = 4 + (8 + vp8x_body.len()) + (8 + anim_body.len());
    anim_webp.extend_from_slice(b"RIFF");
    anim_webp.extend_from_slice(&(payload_len as u32).to_le_bytes());
    anim_webp.extend_from_slice(b"WEBP");
    anim_webp.extend_from_slice(b"VP8X");
    anim_webp.extend_from_slice(&(vp8x_body.len() as u32).to_le_bytes());
    anim_webp.extend_from_slice(&vp8x_body);
    anim_webp.extend_from_slice(b"ANIM");
    anim_webp.extend_from_slice(&(anim_body.len() as u32).to_le_bytes());
    anim_webp.extend_from_slice(&anim_body);

    let opts = MediaInsertOptions { optimize_for_older_devices: true, optimize_for_ios: false };
    let anim_prep = prepare_picture_with(anim_webp.clone(), opts).unwrap();
    assert_eq!(anim_prep.mime, "image/webp");
    assert_eq!(anim_prep.bytes, anim_webp);
    let anim_note = anim_prep.conversion_note.as_ref().expect("ожидалась заметка для анимированного WebP");
    assert!(anim_note.text.contains("Анимированный WebP"), "{anim_note:?}");
    assert!(anim_note.alert, "анимированный WebP должен выставлять alert=true: {anim_note:?}");

    // 2. Неудачная оптимизация видео (синтетический HEVC без реальных кадров) с включённой настройкой:
    // вставляется исходник, conversion_note выставляет alert=true.
    let synth_hevc = build_synthetic_video(Some(b"mp42"), b"hvc1", 1280, 720, 24, None, false);
    let vid_prep = prepare_video_with(synth_hevc, opts).unwrap();
    let vid_note = vid_prep.conversion_note.as_ref().expect("при сбое оптимизации фильма должна вернуться заметка");
    assert!(vid_note.text.contains("не удалась"), "{vid_note:?}");
    assert!(vid_note.alert, "сбой оптимизации фильма должен выставлять alert=true: {vid_note:?}");

    // 3. Неудачная оптимизация аудио (синтетический AIFF) с включённой настройкой:
    // вставляется исходник + conversion_note с alert=true.
    let mut synth_aiff = b"FORM\0\0\0\x20AIFF".to_vec();
    synth_aiff.extend_from_slice(&[0u8; 20]);
    let aud_prep = prepare_audio_with(synth_aiff.clone(), opts).unwrap();
    assert_eq!(aud_prep.mime, "audio/aiff");
    let aud_note = aud_prep.conversion_note.as_ref().expect("при сбое оптимизации звука должна вернуться заметка");
    assert!(aud_note.text.contains("не удалась"), "{aud_note:?}");
    assert!(aud_note.alert, "сбой оптимизации звука должен выставлять alert=true: {aud_note:?}");

    // 4. Workspace::add_media_with и Workspace::add_soundtrack_audio_with возвращают ConversionNote с нужным флагом alert.
    let ws = Workspace::new();
    let doc_id = ws.add_document(
        Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() },
        Origin::User,
    );
    let opaque_img = image::RgbaImage::from_pixel(16, 16, image::Rgba([20, 80, 200, 255]));
    let mut webp_buf = std::io::Cursor::new(Vec::new());
    opaque_img.write_to(&mut webp_buf, image::ImageFormat::WebP).unwrap();
    let (pic_info, pic_note) = ws.add_media_with(&doc_id, webp_buf.into_inner(), opts).unwrap();
    assert_eq!(pic_info.mime, "image/jpeg");
    let pic_note = pic_note.expect("заметка конверсии WebP");
    assert!(pic_note.text.contains("WebP"), "{pic_note:?}");
    assert!(!pic_note.alert, "обычная конверсия WebP не должна выставлять alert: {pic_note:?}");

    let (_st_info, st_note) = ws.add_soundtrack_audio_with(&doc_id, synth_aiff, opts).unwrap();
    let st_note = st_note.expect("заметка сбоя оптимизации саундтрека");
    assert!(st_note.text.contains("не удалась"), "{st_note:?}");
    assert!(st_note.alert, "сбой оптимизации саундтрека должен выставлять alert: {st_note:?}");
}

#[cfg(target_os = "macos")]
#[test]
fn macos_optimize_movies_recurses_into_nested_groups_and_undoes() {
    let prores = synth_real_video(true, 320, 180);
    let ws = Workspace::new();
    let mut pres = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let pr_id = media.insert_with_duration(prores, "video/quicktime", Some((320, 180)), Some(667));
    let inner_video = SlideObject::video(Frame::new(20.0, 20.0, 320.0, 180.0), VideoObject::new(pr_id.clone()));
    let inner_vid_id = inner_video.id.clone();
    let inner_group = SlideObject::new(
        Frame::new(20.0, 20.0, 320.0, 180.0),
        ObjectContent::Group(GroupObject { objects: vec![inner_video] }),
    );
    let outer_group = SlideObject::new(
        Frame::new(20.0, 20.0, 320.0, 180.0),
        ObjectContent::Group(GroupObject { objects: vec![inner_group] }),
    );
    let outer_grp_id = outer_group.id.clone();
    {
        let s0 = Arc::make_mut(&mut pres.slides[0]);
        s0.objects.push(outer_group);
    }
    let doc_id = ws.add_document(Document { presentation: pres, media }, Origin::User);

    // 1) Вызов по ID внешней группы находит и оптимизирует вложенный фильм.
    let res = ws.optimize_movies(&doc_id, &[outer_grp_id], Origin::User).unwrap();
    assert_eq!(res.optimized, 1);
    assert_eq!(res.failed, 0);

    fn find_video_media(objects: &[SlideObject], id: &ObjectId) -> Option<MediaId> {
        for o in objects {
            if o.id == *id {
                if let ObjectContent::Video(v) = &o.content {
                    return Some(v.media.clone());
                }
            }
            if let ObjectContent::Group(g) = &o.content {
                if let Some(m) = find_video_media(&g.objects, id) {
                    return Some(m);
                }
            }
        }
        None
    }

    let snap = ws.snapshot(&doc_id).unwrap();
    let optimized_media = find_video_media(&snap.presentation.slides[0].objects, &inner_vid_id).expect("видео во вложенной группе");
    assert_ne!(optimized_media, pr_id);
    assert_eq!(probe_video_codec(&snap.media.get(&optimized_media).unwrap().bytes), Some(*b"avc1"));

    // 2) Undo возвращает исходный ProRes внутри вложенной группы.
    ws.undo(&doc_id, Origin::User).unwrap();
    let after_undo = ws.snapshot(&doc_id).unwrap();
    assert_eq!(find_video_media(&after_undo.presentation.slides[0].objects, &inner_vid_id), Some(pr_id.clone()));

    // 3) Вызов с пустым списком (все фильмы презентации) тоже находит фильм во вложенной группе.
    let res_all = ws.optimize_movies(&doc_id, &[], Origin::User).unwrap();
    assert_eq!(res_all.optimized, 1);
    let snap2 = ws.snapshot(&doc_id).unwrap();
    assert_ne!(find_video_media(&snap2.presentation.slides[0].objects, &inner_vid_id), Some(pr_id));
}

#[test]
fn soundtrack_accepts_mp3_m4a_aac_wav_aiff_via_probe_audio_and_alert_classifier_matches_keynote() {
    // 1. Все пять форматов саундтрека распознаются probe_audio и проходят add_soundtrack_audio_with.
    let mut mp3 = b"ID3\x03\x00\x00\x00\x00\x00\x00".to_vec();
    mp3.extend_from_slice(&[0xFF, 0xFB, 0x90, 0x00, 0, 0, 0, 0]);
    assert_eq!(probe_audio(&mp3).unwrap().mime, "audio/mpeg");

    let mut m4a = Vec::new();
    m4a.extend_from_slice(&make_box(b"ftyp", b"M4A \0\0\0\0M4A isom"));
    m4a.extend_from_slice(&make_box(b"mdat", &[0u8; 16]));
    assert_eq!(probe_audio(&m4a).unwrap().mime, "audio/mp4");

    let aac = vec![0xFF, 0xF1, 0x50, 0x80, 0x01, 0x1F, 0xFC, 0x00, 0x00, 0x00, 0x00, 0x00];
    assert_eq!(probe_audio(&aac).unwrap().mime, "audio/aac");

    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&44u32.to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&8000u32.to_le_bytes());
    wav.extend_from_slice(&16000u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&8u32.to_le_bytes());
    wav.extend_from_slice(&[0u8; 8]);
    assert_eq!(probe_audio(&wav).unwrap().mime, "audio/wav");

    let mut aiff = b"FORM\0\0\0\x20AIFF".to_vec();
    aiff.extend_from_slice(&[0u8; 20]);
    assert_eq!(probe_audio(&aiff).unwrap().mime, "audio/aiff");

    let ws = Workspace::new();
    let doc_id = ws.add_document(
        Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() },
        Origin::User,
    );
    let default_opts = MediaInsertOptions::default();
    for (bytes, expected_mime) in [
        (mp3, "audio/mpeg"),
        (m4a, "audio/mp4"),
        (aac, "audio/aac"),
        (wav, "audio/wav"),
        (aiff, "audio/aiff"),
    ] {
        let (info, note) = ws.add_soundtrack_audio_with(&doc_id, bytes, default_opts).unwrap();
        assert_eq!(info.mime, expected_mime);
        assert_eq!(note, None);
    }

    // 2. Обычная конверсия TIFF не выставляет alert=true.
    let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([10, 20, 30, 255]));
    let mut tiff_buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut tiff_buf, image::ImageFormat::Tiff).unwrap();
    let tiff_prep = prepare_picture(tiff_buf.into_inner()).unwrap();
    let tiff_note = tiff_prep.conversion_note.expect("заметка конверсии TIFF");
    assert!(tiff_note.text.contains("TIFF"), "{tiff_note:?}");
    assert!(!tiff_note.alert, "обычная конверсия TIFF не должна выставлять alert");
}

#[test]
fn transcode_control_cancels_before_start_for_video_audio_and_optimize() {
    use std::sync::atomic::AtomicBool;

    let cancel = AtomicBool::new(true);
    let opts = MediaInsertOptions { optimize_for_older_devices: true, optimize_for_ios: false };

    // 1. Видео HEVC при включённой оптимизации и выставленной отмене → CoreError::Cancelled (не откат к исходнику).
    let dir = tempfile::tempdir().unwrap();
    let hevc_path = dir.path().join("clip.mov");
    let synth_hevc = build_synthetic_video(Some(b"qt  "), b"hvc1", 1920, 1080, 24, None, false);
    std::fs::write(&hevc_path, &synth_hevc).unwrap();
    let err = mk_core::prepare_video_path_with_control(&hevc_path, opts, Some(&cancel), None)
        .expect_err("отменённое перекодирование видео должно возвращать Cancelled");
    assert_eq!(err.code(), "cancelled");

    // 2. Звук AIFF при включённой оптимизации и выставленной отмене → CoreError::Cancelled.
    let aiff_path = dir.path().join("clip.aiff");
    let mut synth_aiff = b"FORM\0\0\0\x20AIFF".to_vec();
    synth_aiff.extend_from_slice(&[0u8; 20]);
    std::fs::write(&aiff_path, &synth_aiff).unwrap();
    let err_a = mk_core::prepare_audio_path_with_control(&aiff_path, opts, Some(&cancel), None)
        .expect_err("отменённое перекодирование звука должно возвращать Cancelled");
    assert_eq!(err_a.code(), "cancelled");

    // 3. Workspace::optimize_movies_with_control при отмене не трогает документ и возвращает Cancelled.
    let ws = Workspace::new();
    let mut pres = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let mid = media.insert_with_duration(synth_hevc, "video/quicktime", Some((1920, 1080)), Some(1000));
    let obj = SlideObject::video(Frame::new(0.0, 0.0, 320.0, 180.0), VideoObject::new(mid.clone()));
    let oid = obj.id.clone();
    Arc::make_mut(&mut pres.slides[0]).objects.push(obj);
    let doc_id = ws.add_document(Document { presentation: pres, media }, Origin::User);

    let err_opt = ws
        .optimize_movies_with_control(&doc_id, &[oid.clone()], Origin::User, Some(&cancel), None)
        .expect_err("отменённая оптимизация должна возвращать Cancelled");
    assert_eq!(err_opt.code(), "cancelled");
    let snap = ws.snapshot(&doc_id).unwrap();
    let vid_obj = snap.presentation.slides[0].objects.iter().find(|o| o.id == oid).expect("видеообъект");
    if let ObjectContent::Video(v) = &vid_obj.content {
        assert_eq!(v.media, mid, "отменённая оптимизация не должна менять медиа объекта");
    } else {
        panic!("ожидался видеообъект");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn macos_transcode_reports_progress_and_honors_cancel() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;

    let prores = synth_real_video(true, 640, 360);
    let h264 = synth_real_video(false, 320, 180);
    let dir = tempfile::tempdir().unwrap();
    let pr_path = dir.path().join("prores.mov");
    let ok_path = dir.path().join("ok.mp4");
    std::fs::write(&pr_path, &prores).unwrap();
    std::fs::write(&ok_path, &h264).unwrap();

    // 1. При вставке ProRes с оптимизацией приходят монотонные события прогресса [0..1].
    let cancel = AtomicBool::new(false);
    let log = Mutex::new(Vec::<f32>::new());
    let opts = MediaInsertOptions { optimize_for_older_devices: true, optimize_for_ios: false };
    let on_p = |p: f32| {
        log.lock().unwrap().push(p);
    };
    let prepared = mk_core::prepare_video_path_with_control(&pr_path, opts, Some(&cancel), Some(&on_p)).unwrap();
    assert_eq!(probe_video_codec(&prepared.bytes), Some(*b"avc1"));
    let pts = log.lock().unwrap().clone();
    assert!(pts.len() >= 2, "должно прийти минимум старт и финиш прогресса: {pts:?}");
    assert!(*pts.first().unwrap() <= 0.01, "прогресс начинается с 0: {pts:?}");
    assert!(*pts.last().unwrap() >= 0.99, "прогресс заканчивается на 1: {pts:?}");
    for w in pts.windows(2) {
        assert!(w[1] + 1e-4 >= w[0], "прогресс должен быть неубывающим: {pts:?}");
    }

    // 2. Уже совместимый H.264 без перекодирования НЕ шлёт прогресс (окно прогресса не мигает).
    let ok_log = Mutex::new(Vec::<f32>::new());
    let on_ok = |p: f32| {
        ok_log.lock().unwrap().push(p);
    };
    let _ = mk_core::prepare_video_path_with_control(&ok_path, MediaInsertOptions::default(), Some(&cancel), Some(&on_ok)).unwrap();
    assert!(ok_log.lock().unwrap().is_empty(), "совместимый H.264 не должен запускать прогресс перекодирования");

    // 3. Optimize movies на 2 разных ProRes-клипах: прогресс идёт по обоим и отмена на полпути не трогает документ.
    let prores2 = synth_real_video(true, 320, 180);
    let ws = Workspace::new();
    let mut pres = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let m1 = media.insert_with_duration(prores, "video/quicktime", Some((640, 360)), Some(667));
    let m2 = media.insert_with_duration(prores2, "video/quicktime", Some((320, 180)), Some(667));
    let o1 = SlideObject::video(Frame::new(0.0, 0.0, 320.0, 180.0), VideoObject::new(m1.clone()));
    let o2 = SlideObject::video(Frame::new(340.0, 0.0, 320.0, 180.0), VideoObject::new(m2.clone()));
    let (id1, id2) = (o1.id.clone(), o2.id.clone());
    {
        let s0 = Arc::make_mut(&mut pres.slides[0]);
        s0.objects.push(o1);
        s0.objects.push(o2);
    }
    let doc_id = ws.add_document(Document { presentation: pres, media }, Origin::User);

    let cancel_mid = AtomicBool::new(false);
    let on_mid = |_p: f32| {
        cancel_mid.store(true, Ordering::Relaxed);
    };
    let err = ws
        .optimize_movies_with_control(&doc_id, &[id1.clone(), id2.clone()], Origin::User, Some(&cancel_mid), Some(&on_mid))
        .expect_err("отмена на первом прогрессе должна прерывать оптимизацию");
    assert_eq!(err.code(), "cancelled");
    let snap = ws.snapshot(&doc_id).unwrap();
    let v1_obj = snap.presentation.slides[0].objects.iter().find(|o| o.id == id1).expect("первый видеообъект");
    let v2_obj = snap.presentation.slides[0].objects.iter().find(|o| o.id == id2).expect("второй видеообъект");
    if let (ObjectContent::Video(v1), ObjectContent::Video(v2)) = (&v1_obj.content, &v2_obj.content) {
        assert_eq!(v1.media, m1);
        assert_eq!(v2.media, m2);
    } else {
        panic!("ожидались два видеообъекта");
    }

    // Без отмены оба фильма оптимизируются, прогресс проходит [0..1].
    let opt_log = Mutex::new(Vec::<f32>::new());
    let on_opt = |p: f32| {
        opt_log.lock().unwrap().push(p);
    };
    let res = ws
        .optimize_movies_with_control(&doc_id, &[id1, id2], Origin::User, Some(&cancel), Some(&on_opt))
        .unwrap();
    assert_eq!(res.optimized, 2);
    let opts_pts = opt_log.lock().unwrap().clone();
    assert!(opts_pts.len() >= 2 && *opts_pts.last().unwrap() >= 0.99, "прогресс оптимизации 2 фильмов: {opts_pts:?}");
}

#[test]
fn unreferenced_media_from_cancelled_batch_is_omitted_on_save() {
    let dir = tempfile::tempdir().unwrap();
    let clip_path = dir.path().join("first.mp4");
    let synth_h264 = build_synthetic_video(Some(b"mp42"), b"avc1", 640, 360, 24, None, false);
    std::fs::write(&clip_path, &synth_h264).unwrap();

    let ws = Workspace::new();
    let doc_id = ws.add_document(
        Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() },
        Origin::User,
    );

    // Имитация пачки: первый файл добавлен в библиотеку, но на втором нажали «Отменить» — объект на слайд не вставлен.
    let (added_media, _, _) = ws
        .add_video_from_path_with_control(&doc_id, &clip_path, MediaInsertOptions::default(), None, None)
        .unwrap();
    let before = ws.snapshot(&doc_id).unwrap();
    assert!(before.media.get(&added_media.id).is_some(), "медиафайл временно есть в памяти документа");

    let saved_path = dir.path().join("deck.mykey");
    ws.save(&doc_id, Some(saved_path.clone()), Origin::User).unwrap();

    // Открываем сохранённый файл в новом Workspace (в том же Workspace open_file возвращает уже открытый doc_id).
    let ws2 = Workspace::new();
    let reopened_id = ws2.open_file(&saved_path, Origin::User).unwrap();
    let reopened = ws2.snapshot(&reopened_id).unwrap();
    assert!(
        reopened.media.get(&added_media.id).is_none(),
        "неиспользуемый медиафайл из отменённой пачки не должен попадать в сохранённый .mykey"
    );
}
