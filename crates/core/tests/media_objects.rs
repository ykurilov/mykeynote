use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, new_presentation};

fn fake_mp4(width: u32, height: u32, duration_ms: u32) -> Vec<u8> {
    fn box_of(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + body.len());
        out.extend_from_slice(&((8 + body.len()) as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out
    }
    let mut ftyp = b"isom\0\0\0\0isom".to_vec();
    let mut mvhd = vec![0u8; 100];
    mvhd[12..16].copy_from_slice(&1000u32.to_be_bytes());
    mvhd[16..20].copy_from_slice(&duration_ms.to_be_bytes());
    let mut tkhd = vec![0u8; 84];
    tkhd[76..80].copy_from_slice(&(width << 16).to_be_bytes());
    tkhd[80..84].copy_from_slice(&(height << 16).to_be_bytes());
    let mut hdlr = vec![0u8; 25];
    hdlr[8..12].copy_from_slice(b"vide");
    let mdia = box_of(b"mdia", &box_of(b"hdlr", &hdlr));
    let mut trak_body = box_of(b"tkhd", &tkhd);
    trak_body.extend_from_slice(&mdia);
    let mut moov_body = box_of(b"mvhd", &mvhd);
    moov_body.extend_from_slice(&box_of(b"trak", &trak_body));
    let mut out = box_of(b"ftyp", &ftyp);
    ftyp.clear();
    out.extend_from_slice(&box_of(b"moov", &moov_body));
    out
}

fn fake_wav(duration_ms: u32) -> Vec<u8> {
    let byte_rate = 16000u32;
    let data_len = (byte_rate as u64 * duration_ms as u64 / 1000) as u32;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&8000u32.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.resize(out.len() + data_len as usize, 0);
    out
}

#[test]
fn add_video_and_slide_audio_with_validation_and_undo() {
    let mut session = Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() });
    let slide = session.presentation().slides[0].id.clone();

    // Неподдерживаемый видеоформат — понятное сообщение об ошибке.
    let err = session.add_video(b"RIFF\x00\x00\x00\x00AVI LIST".to_vec()).unwrap_err();
    assert!(err.to_string().contains("MP4"), "{err}");

    let err_a = session.add_slide_audio(b"OggS\x00\x02".to_vec()).unwrap_err();
    assert!(err_a.to_string().contains("MP3"), "{err_a}");

    // Валидное видео
    let (vinfo, _poster) = session.add_video(fake_mp4(1280, 720, 4000)).unwrap();
    assert_eq!(vinfo.mime, "video/mp4");
    assert_eq!(vinfo.pixel_size, Some((1280, 720)));
    assert_eq!(vinfo.duration_ms, Some(4000));

    let mut vid = VideoObject::new(vinfo.id.clone());
    vid.duration_ms = vinfo.duration_ms;
    vid.description = "Демо ролик".into();
    let mut vobj = SlideObject::video(Frame::new(320.0, 180.0, 1280.0, 720.0), vid);
    vobj.title = Some(ObjectTitle::new("Заголовок ролика"));

    // Валидное аудио
    let ainfo = session.add_slide_audio(fake_wav(3000)).unwrap();
    assert_eq!(ainfo.mime, "audio/wav");
    assert_eq!(ainfo.duration_ms, Some(3000));
    let mut aud = AudioObject::new(ainfo.id.clone());
    aud.duration_ms = ainfo.duration_ms;
    aud.description = "Голос диктора".into();
    let aobj = SlideObject::audio(Frame::new(915.0, 495.0, 90.0, 90.0), aud);

    let base = session.presentation().slides[0].objects.len();
    session.execute(Command::InsertObjects { slide: slide.clone(), objects: vec![vobj.clone(), aobj.clone()], index: None }, &ExecOptions::new(Origin::User)).unwrap();
    assert_eq!(session.presentation().slides[0].objects.len(), base + 2);

    // Поиск находит заголовок видео.
    let hits = find_text(session.presentation(), &SearchQuery { text: "ролика".into(), ..Default::default() });
    assert_eq!(hits.len(), 1);

    // Ссылка на отсутствующий медиафайл отклоняется.
    let bad = SlideObject::video(Frame::new(0.0, 0.0, 100.0, 100.0), VideoObject::new(MediaId("missing".into())));
    assert!(session.execute(Command::InsertObjects { slide: slide.clone(), objects: vec![bad], index: None }, &ExecOptions::new(Origin::User)).is_err());

    // Отмена убирает объекты.
    session.undo();
    assert_eq!(session.presentation().slides[0].objects.len(), base);
}

/// На macOS системный `AVAssetImageGenerator` должен без ffmpeg в коде продукта
/// снимать настоящий постер-кадр (JPEG) и длительность из реального MP4 (и в t=0, и в t=500мс).
#[cfg(target_os = "macos")]
#[test]
fn macos_av_asset_image_generator_extracts_real_poster() {
    let ffmpeg = ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg", "ffmpeg"]
        .into_iter()
        .find(|p| std::process::Command::new(p).arg("-version").output().map(|o| o.status.success()).unwrap_or(false));
    let Some(ffmpeg) = ffmpeg else {
        eprintln!("skipping real MP4 test: ffmpeg not installed in test env");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let mp4 = dir.path().join("probe.mp4");
    let st = std::process::Command::new(ffmpeg)
        .args([
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=c=0x1e66f5:s=320x180:d=1.2",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
        ])
        .arg(&mp4)
        .output()
        .unwrap();
    assert!(st.status.success(), "ffmpeg failed: {}", String::from_utf8_lossy(&st.stderr));

    let mut session = Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() });
    let (vinfo, poster) = session.add_video_from_path(&mp4).unwrap();
    assert_eq!(vinfo.mime, "video/mp4");
    assert_eq!(vinfo.pixel_size, Some((320, 180)));
    assert!(vinfo.duration_ms.unwrap_or(0) >= 1000, "duration_ms={:?}", vinfo.duration_ms);
    let poster = poster.expect("AVAssetImageGenerator должен снять кадр-заставку с реального MP4");
    assert_eq!(poster.mime, "image/jpeg");
    assert_eq!(poster.pixel_size, Some((320, 180)));

    // Кадр в момент 500 мс тоже извлекается.
    let later = session.extract_video_poster(&vinfo.id, 500).unwrap().expect("кадр на 500 мс");
    assert_eq!(later.mime, "image/jpeg");
    assert_eq!(later.pixel_size, Some((320, 180)));
}
