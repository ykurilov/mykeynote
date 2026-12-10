use mk_model::*;

/// Минимальный валидный контейнер ISO BMFF (`ftyp` + `moov` с `mvhd`, `trak` -> `tkhd`, `mdia` -> `hdlr`).
fn isobmff(brand: &[u8; 4], handler: &[u8; 4], width: u32, height: u32, duration_ms: u32) -> Vec<u8> {
    fn box_of(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + body.len());
        out.extend_from_slice(&((8 + body.len()) as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out
    }
    let mut ftyp = Vec::new();
    ftyp.extend_from_slice(brand);
    ftyp.extend_from_slice(&0u32.to_be_bytes());
    ftyp.extend_from_slice(brand);

    // mvhd v0: 4 (ver/flags) + 4 (create) + 4 (mod) + 4 (timescale=1000) + 4 (duration) + ...
    let mut mvhd = vec![0u8; 100];
    mvhd[12..16].copy_from_slice(&1000u32.to_be_bytes());
    mvhd[16..20].copy_from_slice(&duration_ms.to_be_bytes());

    // tkhd v0: 84 bytes, width at 76..80 (16.16 fixed), height at 80..84 (16.16 fixed)
    let mut tkhd = vec![0u8; 84];
    tkhd[76..80].copy_from_slice(&(width << 16).to_be_bytes());
    tkhd[80..84].copy_from_slice(&(height << 16).to_be_bytes());

    // hdlr: 4 (ver/flags) + 4 (pre_defined) + 4 (handler_type) + 12 (reserved) + 1 (null)
    let mut hdlr = vec![0u8; 25];
    hdlr[8..12].copy_from_slice(handler);

    let mdia = box_of(b"mdia", &box_of(b"hdlr", &hdlr));
    let mut trak_body = box_of(b"tkhd", &tkhd);
    trak_body.extend_from_slice(&mdia);
    let trak = box_of(b"trak", &trak_body);

    let mut moov_body = box_of(b"mvhd", &mvhd);
    moov_body.extend_from_slice(&trak);
    let moov = box_of(b"moov", &moov_body);

    let mut out = box_of(b"ftyp", &ftyp);
    out.extend_from_slice(&moov);
    out
}

fn minimal_wav(duration_ms: u32) -> Vec<u8> {
    let sample_rate: u32 = 8000;
    let channels: u16 = 1;
    let bits: u16 = 16;
    let byte_rate = sample_rate * channels as u32 * (bits as u32 / 8);
    let data_len = (byte_rate as u64 * duration_ms as u64 / 1000) as u32;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_be_bytes()); // note: WAV is LE below
    out.truncate(4);
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&(channels * bits / 8).to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.resize(out.len() + data_len as usize, 0);
    out
}

#[test]
fn sniff_and_probe_video_and_audio_formats() {
    let mp4 = isobmff(b"isom", b"vide", 1280, 720, 4500);
    assert_eq!(sniff_video_mime(&mp4), Some("video/mp4"));
    assert_eq!(sniff_audio_mime(&mp4), None, "видео-MP4 с треком vide не должно считаться аудио");
    let pv = probe_video(&mp4).unwrap();
    assert_eq!(pv.mime, "video/mp4");
    assert_eq!(pv.pixel_size, Some((1280, 720)));
    assert_eq!(pv.duration_ms, Some(4500));

    let mov = isobmff(b"qt  ", b"vide", 1920, 1080, 12000);
    assert_eq!(sniff_video_mime(&mov), Some("video/quicktime"));
    assert_eq!(extension_for_mime("video/quicktime"), "mov");

    let m4v = isobmff(b"M4V ", b"vide", 640, 360, 2000);
    assert_eq!(sniff_video_mime(&m4v), Some("video/x-m4v"));
    assert_eq!(extension_for_mime("video/x-m4v"), "m4v");

    let m4a = isobmff(b"M4A ", b"soun", 0, 0, 3975);
    assert_eq!(sniff_audio_mime(&m4a), Some("audio/mp4"));
    assert_eq!(sniff_video_mime(&m4a), None);
    let pa = probe_audio(&m4a).unwrap();
    assert_eq!(pa.mime, "audio/mp4");
    assert_eq!(pa.duration_ms, Some(3975));

    // Универсальный mp42 только со звуковым треком — аудио
    let mp4_audio_only = isobmff(b"mp42", b"soun", 0, 0, 5000);
    assert_eq!(sniff_audio_mime(&mp4_audio_only), Some("audio/mp4"));
    assert_eq!(sniff_video_mime(&mp4_audio_only), None);

    // WAV
    let wav = minimal_wav(2500);
    let pw = probe_audio(&wav).unwrap();
    assert_eq!(pw.mime, "audio/wav");
    assert_eq!(pw.duration_ms, Some(2500));

    // Raw ADTS AAC
    let aac = vec![0xFF, 0xF1, 0x50, 0x80, 0x02, 0x1F, 0xFC, 0x00, 0x00];
    assert_eq!(sniff_audio_mime(&aac), Some("audio/aac"));
    assert_eq!(extension_for_mime("audio/aac"), "aac");

    // Неподдерживаемый AVI / MKV
    assert_eq!(sniff_video_mime(b"RIFF\x00\x00\x00\x00AVI LIST"), None);
    assert_eq!(sniff_video_mime(b"\x1A\x45\xDF\xA3webm"), None);
}

#[test]
fn video_and_audio_objects_defaults_refs_and_json() {
    let media_id = MediaId("vid_hash".into());
    let poster_id = MediaId("poster_hash".into());
    let mut vid = VideoObject::new(media_id.clone());
    vid.poster = Some(poster_id.clone());
    assert_eq!(vid.volume, 1.0);
    assert!(!vid.play_across_slides);
    assert_eq!(vid.repeat, MediaRepeat::None);
    assert_eq!(vid.trim_start_ms, 0);
    assert_eq!(vid.trim_end_ms, None);
    assert_eq!(vid.poster_time_ms, 0);

    let obj = SlideObject::video(Frame::new(100.0, 100.0, 640.0, 360.0), vid);
    assert!(obj.lock_aspect, "у видео сохранение пропорций включено сразу, как у картинки и в Keynote");
    assert_eq!(obj.media_refs(), vec![&media_id, &poster_id]);

    let json = serde_json::to_string(&obj).unwrap();
    assert!(json.contains("\"type\":\"video\""));
    let back: SlideObject = serde_json::from_str(&json).unwrap();
    assert_eq!(back, obj);

    // Стиль картинки применяется и к видео (обрамление, тень, отражение)
    let mut styled = obj.clone();
    let st = builtin_image_styles()[5].clone();
    styled.apply_image_style(&st);
    assert!(styled.shadow.is_some());
    assert!(matches!(&styled.content, ObjectContent::Video(v) if v.stroke.is_some()));
    assert_eq!(styled.image_style().unwrap().stroke, st.stroke);

    // Аудио
    let audio_id = MediaId("aud_hash".into());
    let aud = AudioObject::new(audio_id.clone());
    assert_eq!(aud.volume, 1.0);
    assert!(!aud.play_across_slides);
    assert_eq!(aud.repeat, MediaRepeat::None);
    let aobj = SlideObject::audio(Frame::new(915.0, 495.0, 90.0, 90.0), aud);
    assert!(!aobj.lock_aspect);
    assert_eq!(aobj.media_refs(), vec![&audio_id]);
    assert!(aobj.image_style().is_none());

    // Автостарт медиа выражается сборкой StartMovie/StartAudio в слайде (как в Keynote 14).
    let mut slide = Slide::new(LayoutId::from("blank"));
    let vid_oid = obj.id.clone();
    let aud_oid = aobj.id.clone();
    slide.objects = vec![obj, aobj];
    assert!(slide.media_starts_on_click(&vid_oid));
    assert!(slide.media_starts_on_click(&aud_oid));
    slide.set_media_start_on_click(&vid_oid, true, false);
    assert!(!slide.media_starts_on_click(&vid_oid));
    assert_eq!(slide.builds.len(), 1);
    assert_eq!(slide.builds[0].effect, BuildEffect::StartMovie);
    assert_eq!(slide.builds[0].trigger, BuildTrigger::AfterPrevious { delay_ms: 0 });
    slide.set_media_start_on_click(&vid_oid, true, true);
    assert!(slide.media_starts_on_click(&vid_oid));
    assert_eq!(slide.builds[0].trigger, BuildTrigger::OnClick);
}

#[test]
fn sniff_audio_accepts_truncated_streamed_m4a_without_moov() {
    // Потоковый или урезанный M4A (mp42/isom/iso2 без moov) по-прежнему принимается звуком (саундтрек, запись).
    for brand in [b"mp42", b"isom", b"iso2", b"M4A "] {
        let mut head = Vec::new();
        head.extend_from_slice(&20u32.to_be_bytes());
        head.extend_from_slice(b"ftyp");
        head.extend_from_slice(brand);
        head.extend_from_slice(&0u32.to_be_bytes());
        head.extend_from_slice(brand);
        assert_eq!(sniff_audio_mime(&head), Some("audio/mp4"), "урезанный {:?} должен считаться аудио", std::str::from_utf8(brand));
        let mut cur = std::io::Cursor::new(&head);
        assert_eq!(probe_audio_reader(&mut cur).map(|p| p.mime), Some("audio/mp4"));
    }
}

#[test]
fn streaming_reader_probes_mp4_with_mdat_before_moov_and_wav() {
    let mp4 = isobmff(b"isom", b"vide", 1280, 720, 4500);
    // Вставить крупный mdat между ftyp (20 байт) и moov, чтобы проверить seek поверх mdat.
    let mut with_mdat = mp4[..20].to_vec();
    let mdat_len = 65536u32;
    with_mdat.extend_from_slice(&mdat_len.to_be_bytes());
    with_mdat.extend_from_slice(b"mdat");
    with_mdat.resize(with_mdat.len() + (mdat_len as usize - 8), 0xAA);
    with_mdat.extend_from_slice(&mp4[20..]);

    let mut cur = std::io::Cursor::new(&with_mdat);
    let pv = probe_video_reader(&mut cur).unwrap();
    assert_eq!(pv.mime, "video/mp4");
    assert_eq!(pv.pixel_size, Some((1280, 720)));
    assert_eq!(pv.duration_ms, Some(4500));

    let wav = minimal_wav(1500);
    let mut wcur = std::io::Cursor::new(&wav);
    let pa = probe_audio_reader(&mut wcur).unwrap();
    assert_eq!(pa.mime, "audio/wav");
    assert_eq!(pa.duration_ms, Some(1500));
}

#[test]
fn malformed_and_fuzzed_inputs_never_panic() {
    // 1. Обрезание валидных файлов на КАЖДОЙ длине
    let samples = [
        isobmff(b"isom", b"vide", 1280, 720, 4500),
        isobmff(b"qt  ", b"vide", 1920, 1080, 12000),
        isobmff(b"M4A ", b"soun", 0, 0, 3975),
        minimal_wav(2000),
        vec![0xFF, 0xF1, 0x50, 0x80, 0x02, 0x1F, 0xFC, 0x00],
        b"ID3\x03\x00\x00\x00\x00\x00\x00\xFF\xFB\x90\x00".to_vec(),
    ];
    for s in &samples {
        for len in 0..=s.len() {
            let cut = &s[..len];
            let _ = probe_video(cut);
            let _ = probe_audio(cut);
            let _ = probe_video_reader(&mut std::io::Cursor::new(cut));
            let _ = probe_audio_reader(&mut std::io::Cursor::new(cut));
        }
    }

    // 2. Размеры бокса 0, 1, 7, >len, u64::MAX, u64::MAX-1, вложенные боксы
    let mut malicious: Vec<Vec<u8>> = Vec::new();
    let ftyp = [0, 0, 0, 20, b'f', b't', b'y', b'p', b'i', b's', b'o', b'm', 0, 0, 0, 0, b'i', b's', b'o', b'm'];
    for &largesize in &[0u64, 1, 7, 15, 16, 17, 1024, u32::MAX as u64, u64::MAX - 1, u64::MAX] {
        let mut buf = ftyp.to_vec();
        buf.extend_from_slice(&1u32.to_be_bytes());
        buf.extend_from_slice(b"moov");
        buf.extend_from_slice(&largesize.to_be_bytes());
        buf.extend_from_slice(&[0u8; 32]);
        malicious.push(buf);
    }
    for &size32 in &[0u32, 1, 2, 7, 8, 9, 9999, u32::MAX] {
        let mut buf = ftyp.to_vec();
        buf.extend_from_slice(&size32.to_be_bytes());
        buf.extend_from_slice(b"moov");
        buf.extend_from_slice(&[0u8; 24]);
        malicious.push(buf);
    }
    // Вложенные битые боксы внутри moov -> trak -> mdia
    {
        let mut inner = Vec::new();
        inner.extend_from_slice(&1u32.to_be_bytes());
        inner.extend_from_slice(b"trak");
        inner.extend_from_slice(&(u64::MAX - 5).to_be_bytes());
        let mut buf = ftyp.to_vec();
        buf.extend_from_slice(&((8 + inner.len()) as u32).to_be_bytes());
        buf.extend_from_slice(b"moov");
        buf.extend_from_slice(&inner);
        malicious.push(buf);
    }
    // WAV с size > файла, u32::MAX, нечётным размером и byte_rate == 0
    for &chunk_size in &[0u32, 1, 3, 12, 999_999, u32::MAX - 1, u32::MAX] {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&u32::MAX.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&chunk_size.to_le_bytes());
        wav.extend_from_slice(&[0u8; 16]);
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&chunk_size.to_le_bytes());
        wav.extend_from_slice(&[0u8; 8]);
        malicious.push(wav);
    }
    for buf in &malicious {
        let _ = probe_video(buf);
        let _ = probe_audio(buf);
        let _ = probe_video_reader(&mut std::io::Cursor::new(buf));
        let _ = probe_audio_reader(&mut std::io::Cursor::new(buf));
    }

    // 3. 1000 случайных вариантов с фиксированным зерном (xorshift64)
    let mut seed: u64 = 0x5EED_CAFE_1234_5678;
    let mut next_u64 = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for i in 0..1000 {
        let len = (next_u64() % 256) as usize;
        let mut buf = vec![0u8; len];
        for b in &mut buf {
            *b = (next_u64() & 0xFF) as u8;
        }
        // Половину случаев заправляем валидным префиксом ftyp или RIFF/WAVE, чтобы глубже бить парсеры.
        if i % 3 == 0 && buf.len() >= 12 {
            buf[4..8].copy_from_slice(b"ftyp");
            buf[8..12].copy_from_slice(b"isom");
        } else if i % 3 == 1 && buf.len() >= 12 {
            buf[0..4].copy_from_slice(b"RIFF");
            buf[8..12].copy_from_slice(b"WAVE");
        }
        let _ = probe_video(&buf);
        let _ = probe_audio(&buf);
        let _ = probe_video_reader(&mut std::io::Cursor::new(&buf));
        let _ = probe_audio_reader(&mut std::io::Cursor::new(&buf));
    }
}

#[test]
fn media_start_on_click_matches_keynote_and_preserves_other_build_timing() {
    let vid = ObjectId::from("o_vid");
    let sh1 = ObjectId::from("o_sh1");
    let sh2 = ObjectId::from("o_sh2");
    let sh3 = ObjectId::from("o_sh3");

    let mk = |id: &str, obj: &ObjectId, phase: BuildPhase, effect: BuildEffect, trigger: BuildTrigger, duration_ms: u32| Build {
        id: BuildId::from(id),
        object: obj.clone(),
        phase,
        effect,
        trigger,
        duration_ms,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    };

    // 1. Замер Keynote 14.5 (слайд 3): StartMovie с WithPrevious после клик-сборки — галка снята (false),
    //    а повторная установка галки переводит его в OnClick.
    let mut s1 = Slide::new(LayoutId::from("blank"));
    s1.builds = vec![
        mk("b1", &sh1, BuildPhase::In, BuildEffect::Appear, BuildTrigger::OnClick, 0),
        mk("b2", &vid, BuildPhase::In, BuildEffect::StartMovie, BuildTrigger::WithPrevious, 0),
    ];
    assert!(!s1.media_starts_on_click(&vid));
    s1.set_media_start_on_click(&vid, true, true);
    assert!(s1.media_starts_on_click(&vid));
    assert_eq!(s1.builds[1].trigger, BuildTrigger::OnClick);

    // 2. У видео есть визуальное появление (Dissolve 1000мс), а следом чужая сборка sh2 WithPrevious (500мс)
    //    и sh3 AfterPrevious. Снятие галки вставляет StartMovie ПОСЛЕ sh2, не сдвигая ни sh2, ни sh3.
    let mut s2 = Slide::new(LayoutId::from("blank"));
    s2.builds = vec![
        mk("b_vis", &vid, BuildPhase::In, BuildEffect::Dissolve, BuildTrigger::OnClick, 1000),
        mk("b_sh2", &sh2, BuildPhase::In, BuildEffect::Dissolve, BuildTrigger::WithPrevious, 500),
        mk("b_sh3", &sh3, BuildPhase::In, BuildEffect::Dissolve, BuildTrigger::AfterPrevious { delay_ms: 0 }, 400),
    ];
    s2.set_media_start_on_click(&vid, true, false);
    assert!(!s2.media_starts_on_click(&vid));
    assert_eq!(s2.builds.len(), 4);
    assert_eq!(s2.builds[0].id, BuildId::from("b_vis"));
    assert_eq!(s2.builds[1].id, BuildId::from("b_sh2"));
    assert_eq!(s2.builds[1].trigger, BuildTrigger::WithPrevious);
    assert_eq!(s2.builds[2].effect, BuildEffect::StartMovie);
    assert_eq!(s2.builds[2].trigger, BuildTrigger::AfterPrevious { delay_ms: 0 });
    assert_eq!(s2.builds[3].id, BuildId::from("b_sh3"));

    // 3. Без визуального появления, но с StopMovie (WithPrevious) в группе чужих сборок:
    //    снятие галки ставит StartMovie в начало («После перехода»), не разрывая чужую группу WithPrevious.
    let mut s3 = Slide::new(LayoutId::from("blank"));
    s3.builds = vec![
        mk("b_sh1", &sh1, BuildPhase::In, BuildEffect::Dissolve, BuildTrigger::OnClick, 1000),
        mk("b_stop", &vid, BuildPhase::Out, BuildEffect::StopMovie, BuildTrigger::WithPrevious, 0),
        mk("b_sh2", &sh2, BuildPhase::In, BuildEffect::Appear, BuildTrigger::WithPrevious, 0),
    ];
    s3.set_media_start_on_click(&vid, true, false);
    assert_eq!(s3.builds.len(), 4);
    assert_eq!(s3.builds[0].effect, BuildEffect::StartMovie);
    assert_eq!(s3.builds[0].trigger, BuildTrigger::AfterPrevious { delay_ms: 0 });
    assert_eq!(s3.builds[1].id, BuildId::from("b_sh1"));
    assert_eq!(s3.builds[2].id, BuildId::from("b_stop"));
    assert_eq!(s3.builds[3].id, BuildId::from("b_sh2"));
}

#[test]
fn media_start_cases_fixture_matches_model() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../app/src/editor/logic/fixtures/mediaStartCases.json"
    ))
    .unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert!(!cases.is_empty());

    let parse_effect = |s: &str| match s {
        "appear" => BuildEffect::Appear,
        "dissolve" => BuildEffect::Dissolve,
        "startMovie" => BuildEffect::StartMovie,
        "stopMovie" => BuildEffect::StopMovie,
        "startAudio" => BuildEffect::StartAudio,
        "stopAudio" => BuildEffect::StopAudio,
        other => panic!("неизвестный эффект в фикстуре: {other}"),
    };
    let parse_trigger = |v: &serde_json::Value| match v["trigger"].as_str().unwrap() {
        "onClick" => BuildTrigger::OnClick,
        "withPrevious" => BuildTrigger::WithPrevious,
        "afterPrevious" => BuildTrigger::AfterPrevious {
            delay_ms: v["delayMs"].as_u64().unwrap_or(0) as u32,
        },
        other => panic!("неизвестный trigger в фикстуре: {other}"),
    };
    let parse_phase = |s: &str| match s {
        "in" => BuildPhase::In,
        "out" => BuildPhase::Out,
        "action" => BuildPhase::Action,
        other => panic!("неизвестная phase в фикстуре: {other}"),
    };

    for case in cases {
        let name = case["name"].as_str().unwrap();
        let oid = ObjectId::from(case["object"].as_str().unwrap());
        let is_video = case["isVideo"].as_bool().unwrap();
        let start_on_click = case["startOnClick"].as_bool().unwrap();

        let mut slide = Slide::new(LayoutId::from("blank"));
        slide.builds = case["builds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| Build {
                id: BuildId::from(b["id"].as_str().unwrap()),
                object: ObjectId::from(b["object"].as_str().unwrap()),
                phase: parse_phase(b["phase"].as_str().unwrap()),
                effect: parse_effect(b["effect"].as_str().unwrap()),
                trigger: parse_trigger(b),
                duration_ms: b["durationMs"].as_u64().unwrap_or(0) as u32,
                delivery: BuildDelivery::AllAtOnce,
                range: None,
                text_animation: None,
            })
            .collect();

        assert_eq!(
            slide.media_starts_on_click(&oid),
            case["expectedStartsOnClickBefore"].as_bool().unwrap(),
            "до переключения: {name}"
        );
        slide.set_media_start_on_click(&oid, is_video, start_on_click);
        assert_eq!(
            slide.media_starts_on_click(&oid),
            case["expectedStartsOnClickAfter"].as_bool().unwrap(),
            "после переключения: {name}"
        );

        let expected = case["expected"].as_array().unwrap();
        assert_eq!(slide.builds.len(), expected.len(), "число сборок: {name}: {:?}", slide.builds);
        for (idx, (got, exp)) in slide.builds.iter().zip(expected.iter()).enumerate() {
            assert_eq!(got.object.0, exp["object"].as_str().unwrap(), "{name} [{idx}] object");
            assert_eq!(got.phase, parse_phase(exp["phase"].as_str().unwrap()), "{name} [{idx}] phase");
            assert_eq!(got.effect, parse_effect(exp["effect"].as_str().unwrap()), "{name} [{idx}] effect");
            assert_eq!(got.trigger, parse_trigger(exp), "{name} [{idx}] trigger");
        }
    }
}

#[test]
fn deserializing_legacy_clipboard_media_with_start_on_click_succeeds() {
    let raw = serde_json::json!({
        "id": "o_grp",
        "frame": { "x": 0.0, "y": 0.0, "width": 640.0, "height": 360.0, "rotation": 0.0 },
        "opacity": 1.0,
        "locked": false,
        "flipHorizontal": false,
        "flipVertical": false,
        "lockAspect": false,
        "content": {
            "type": "group",
            "objects": [
                {
                    "id": "o_v",
                    "frame": { "x": 0.0, "y": 0.0, "width": 640.0, "height": 360.0, "rotation": 0.0 },
                    "opacity": 1.0,
                    "locked": false,
                    "flipHorizontal": false,
                    "flipVertical": false,
                    "lockAspect": true,
                    "content": {
                        "type": "video",
                        "media": "vid_hash",
                        "volume": 0.8,
                        "startOnClick": false,
                        "playAcrossSlides": false,
                        "repeat": "none",
                        "trimStartMs": 0,
                        "posterTimeMs": 0,
                        "description": ""
                    }
                },
                {
                    "id": "o_a",
                    "frame": { "x": 0.0, "y": 0.0, "width": 90.0, "height": 90.0, "rotation": 0.0 },
                    "opacity": 1.0,
                    "locked": false,
                    "flipHorizontal": false,
                    "flipVertical": false,
                    "lockAspect": false,
                    "content": {
                        "type": "audio",
                        "media": "aud_hash",
                        "volume": 0.9,
                        "startOnClick": true,
                        "playAcrossSlides": true,
                        "repeat": "loop",
                        "trimStartMs": 0,
                        "description": ""
                    }
                }
            ]
        }
    });
    let obj: SlideObject = serde_json::from_value(raw).expect("вставка объекта со старым полем startOnClick не должна падать");
    let ObjectContent::Group(g) = obj.content else { panic!("ожидалась группа") };
    assert_eq!(g.objects.len(), 2);
    assert!(matches!(&g.objects[0].content, ObjectContent::Video(v) if (v.volume - 0.8).abs() < 1e-6));
    assert!(matches!(&g.objects[1].content, ObjectContent::Audio(a) if a.play_across_slides));
}

#[test]
fn image_with_removed_background_keeps_its_original_file_referenced() {
    let cut = MediaId("cut".into());
    let original = MediaId("original".into());
    let mut img = ImageObject::new(cut.clone());
    img.original_media = Some(original.clone());
    let obj = SlideObject::new(Frame::new(0.0, 0.0, 100.0, 100.0), ObjectContent::Image(img));
    assert_eq!(obj.media_refs(), vec![&cut, &original], "исходный файл нужен «Сбросить фон» и не выбрасывается при сохранении");
    let json = serde_json::to_string(&obj).unwrap();
    assert!(json.contains("\"originalMedia\":\"original\""), "{json}");
    let back: SlideObject = serde_json::from_str(&json).unwrap();
    assert_eq!(back, obj);
}

/// Картинка, поставленная в рамку не-картинки (заполнитель), получает «Сохранять пропорции», как любая новая картинка;
/// замена картинки на картинку оставляет флажок как был (k91: его можно снять).
#[test]
fn placed_image_keeps_proportions_like_any_new_image() {
    let mut library = MediaLibrary::default();
    let media = library.insert(vec![137, 80, 78, 71], "image/png", Some((1, 1)));
    let mut box_ = SlideObject::text(Frame::new(0.0, 0.0, 200.0, 100.0), TextContent::default());
    assert!(!box_.lock_aspect);
    box_.place_image(media.clone(), Some((800, 800)));
    assert!(box_.lock_aspect);

    let mut pic = SlideObject::image(Frame::new(0.0, 0.0, 200.0, 100.0), media.clone());
    pic.lock_aspect = false;
    pic.place_image(media, Some((800, 800)));
    assert!(!pic.lock_aspect, "снятый человеком флажок не трогаем");
}

/// Обводка заполнителя-фото переходит на поставленную картинку, как у Keynote (белая рамка «Брифинга»);
/// у обычной фигуры, ставшей картинкой, обводки нет.
#[test]
fn placed_image_keeps_media_placeholder_stroke() {
    let mut library = MediaLibrary::default();
    let media = library.insert(vec![137, 80, 78, 71], "image/png", Some((1, 1)));
    let stroke = Stroke { color: Color::WHITE, width: 8.0, dash: DashStyle::Solid };
    let mut ph = SlideObject::shape(Frame::new(0.0, 0.0, 200.0, 100.0), ShapeGeometry::Rectangle, Fill::None);
    if let ObjectContent::Shape(s) = &mut ph.content {
        s.stroke = Some(stroke.clone());
    }
    let mut plain = ph.clone();
    ph.placeholder = Some(PlaceholderKind::Media);
    ph.place_image(media.clone(), Some((800, 800)));
    assert!(matches!(&ph.content, ObjectContent::Image(i) if i.stroke == Some(stroke.clone())));
    plain.place_image(media, Some((800, 800)));
    assert!(matches!(&plain.content, ObjectContent::Image(i) if i.stroke.is_none()));
}
