use std::sync::Arc;

use mk_interop::movie::audio::{decode_wav_to_stereo_48k, mix_movie_audio, MovieAudioMixer, MOVIE_AUDIO_RATE};
use mk_interop::movie::media_plan::{map_media_time, MovieMediaPlan};
use mk_interop::movie::timeline::{blend_frames, build_stages_for_slide, plan_movie_timeline, SceneKey, SegmentKind, TransitionBlend};
use mk_interop::movie::video::{DecodedVideoFrame, VideoFrameSource};
use mk_interop::movie::{
    resolve_movie_dimensions, validate_movie_output_path, MovieCodec, MovieColorSpace,
    MovieFrameRate, MovieOptions, MoviePlayback, MovieResolution, SceneFrameCache, SlideRange,
};
#[cfg(target_os = "macos")]
use mk_interop::{export_movie_to_path, export_movie_with_control};
use mk_model::*;
use mk_render::FontLibrary;
use mk_themes::{default_theme, new_presentation};

fn make_sine_wav(sample_rate: u32, duration_ms: u32, freq_hz: f32) -> Vec<u8> {
    let frames = ((sample_rate as u64 * duration_ms as u64) / 1000) as usize;
    let data_len = (frames * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..frames {
        let t = i as f32 / sample_rate as f32;
        let v = ((2.0 * std::f32::consts::PI * freq_hz * t).sin() * 0.4 * 32767.0) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn colored_slide(id: &str, bg: Color, rect_color: Color) -> Slide {
    let mut s = Slide::new(LayoutId("blank".into()));
    s.id = SlideId(id.into());
    s.background = Some(Fill::solid(bg));
    let rect = SlideObject::shape(
        Frame::new(300.0, 200.0, 600.0, 400.0),
        ShapeGeometry::Rectangle,
        Fill::solid(rect_color),
    );
    s.objects = vec![rect];
    s
}

#[test]
fn resolve_dimensions_preserves_aspect_and_even_bounds() {
    let hd = Size::new(1920.0, 1080.0);
    assert_eq!(resolve_movie_dimensions(hd, MovieResolution::P720).unwrap(), (1280, 720));
    assert_eq!(resolve_movie_dimensions(hd, MovieResolution::P1080).unwrap(), (1920, 1080));
    assert_eq!(resolve_movie_dimensions(hd, MovieResolution::Uhd4K).unwrap(), (3840, 2160));
    // Нечётные значения округляются вниз до чётных для H.264/HEVC.
    assert_eq!(resolve_movie_dimensions(hd, MovieResolution::Custom { width: 641, height: 361 }).unwrap(), (640, 360));
    assert!(resolve_movie_dimensions(hd, MovieResolution::Custom { width: 8, height: 8 }).is_err());
    assert!(resolve_movie_dimensions(hd, MovieResolution::Custom { width: 9999, height: 1080 }).is_err());
}

#[test]
fn self_playing_timeline_respects_range_skipped_builds_and_transitions() {
    let mut p = new_presentation(default_theme());
    let mut s1 = colored_slide("s1", Color::WHITE, Color::rgb(220, 40, 40));
    s1.transition = Some(Transition {
        effect: TransitionEffect::Dissolve,
        duration_ms: 500,
        trigger: TransitionTrigger::OnClick,
    });
    let obj_id = s1.objects[0].id.clone();
    s1.builds.push(Build {
        id: BuildId("b1".into()),
        object: obj_id,
        phase: BuildPhase::In,
        effect: BuildEffect::Appear,
        trigger: BuildTrigger::OnClick,
        duration_ms: 300,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    });
    let mut s2 = colored_slide("s2", Color::BLACK, Color::rgb(40, 200, 80));
    s2.skipped = true;
    let s3 = colored_slide("s3", Color::rgb(20, 40, 120), Color::WHITE);
    p.slides = vec![Arc::new(s1), Arc::new(s2), Arc::new(s3)];
    let doc = Document { presentation: p, media: MediaLibrary::default() };

    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 3.0, build_delay_s: 1.0 },
        slides: SlideRange::All,
        frame_rate: MovieFrameRate::Fps24,
        ..Default::default()
    };
    let tl = plan_movie_timeline(&doc, &opts).unwrap();
    // s1 (1s до сборки + 3s после сборки) + 0.5s dissolve + s3 (3s) = 7.5s, s2 пропущен.
    assert_eq!(tl.slide_count, 2);
    assert_eq!(tl.duration_ms, 7_500);
    assert!(tl.segments.iter().any(|s| matches!(s.kind, SegmentKind::Transition { effect: TransitionBlend::Dissolve, .. })));

    // Диапазон только слайд 3: один сегмент 3s без перехода.
    let opts_r = MovieOptions {
        slides: SlideRange::Range { from: 3, to: 3 },
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 2.0, build_delay_s: 1.0 },
        ..Default::default()
    };
    let tl_r = plan_movie_timeline(&doc, &opts_r).unwrap();
    assert_eq!(tl_r.slide_count, 1);
    assert_eq!(tl_r.duration_ms, 2_000);
}

#[test]
fn recording_timeline_and_audio_mixer_combine_voice_and_soundtrack() {
    let mut p = new_presentation(default_theme());
    let s1 = colored_slide("s1", Color::WHITE, Color::rgb(200, 50, 50));
    let s2 = colored_slide("s2", Color::BLACK, Color::rgb(50, 50, 220));
    p.slides = vec![Arc::new(s1), Arc::new(s2)];

    let mut media = MediaLibrary::default();
    let voice_wav = make_sine_wav(22_050, 1500, 440.0);
    let music_wav = make_sine_wav(48_000, 500, 220.0);
    let voice_id = media.insert(voice_wav.clone(), "audio/wav", None);
    let music_id = media.insert(music_wav, "audio/wav", None);

    // Проверка декодера WAV с ресемплингом 22050 → 48000 стерео.
    let decoded = decode_wav_to_stereo_48k(&voice_wav).unwrap();
    assert!(decoded.len() > MOVIE_AUDIO_RATE as usize * 2);

    p.recording = Some(ShowRecording {
        audio: Some(voice_id),
        duration_ms: 2_000,
        events: vec![
            RecordingEvent { at_ms: 0, slide: SlideId("s1".into()), step: 0 },
            RecordingEvent { at_ms: 1_200, slide: SlideId("s2".into()), step: 0 },
        ],
    });
    p.show.soundtrack = Soundtrack {
        mode: SoundtrackMode::Loop,
        volume: 0.3,
        tracks: vec![SoundtrackTrack { media: music_id, name: "bg.wav".into() }],
    };
    let doc = Document { presentation: p, media };

    let opts = MovieOptions {
        playback: MoviePlayback::Recording,
        ..Default::default()
    };
    let tl = plan_movie_timeline(&doc, &opts).unwrap();
    assert_eq!(tl.duration_ms, 2_000);
    assert_eq!(tl.slide_count, 2);
    assert_eq!(tl.segments.len(), 2);

    let mixed = mix_movie_audio(&doc, &opts, tl.duration_ms).expect("должен смикшировать звук");
    assert_eq!(mixed.len(), MOVIE_AUDIO_RATE as usize * 2 * 2);
    // Вторая половина (1.5..2.0 с) не тихая, потому что саундтрек зациклен!
    let tail_energy: f32 = mixed[MOVIE_AUDIO_RATE as usize * 3..].iter().map(|v| v.abs()).sum();
    assert!(tail_energy > 10.0, "зацикленный саундтрек должен звучать до конца фильма");
}

#[test]
fn blend_frames_dissolve_and_wipe_produce_expected_pixels() {
    let from = vec![0u8, 0, 0, 255].repeat(16);
    let to = vec![200u8, 100, 50, 255].repeat(16);
    let mut out = vec![0u8; 64];

    blend_frames(&from, &to, 4, 4, TransitionBlend::Dissolve, 0.5, &mut out);
    assert!((out[0] as i32 - 100).abs() <= 2);
    assert!((out[1] as i32 - 50).abs() <= 2);

    blend_frames(&from, &to, 4, 4, TransitionBlend::Wipe(Direction::Right), 0.5, &mut out);
    // Левая половина — новый кадр (200), правая — старый (0).
    assert_eq!(out[0], 200);
    assert_eq!(out[3 * 4], 0);
}

#[test]
fn map_media_time_handles_trim_loop_and_back_and_forth() {
    // Обрезка [1000..3000] из файла 4000 мс (окно 2000 мс).
    assert_eq!(map_media_time(500.0, 1000, Some(3000), 4000, MediaRepeat::None, true).unwrap().source_ms, 1500.0);
    // После конца при clamp_end=false (аудио) -> тишина, при clamp_end=true (видео) -> последний кадр.
    assert!(map_media_time(2500.0, 1000, Some(3000), 4000, MediaRepeat::None, false).is_none());
    let clamped = map_media_time(2500.0, 1000, Some(3000), 4000, MediaRepeat::None, true).unwrap();
    assert!((clamped.source_ms - 2999.0).abs() <= 1.0);

    // Loop: 2500 мс внутри окна 2000 мс -> 1000 + 500 = 1500 мс.
    let looped = map_media_time(2500.0, 1000, Some(3000), 4000, MediaRepeat::Loop, false).unwrap();
    assert!((looped.source_ms - 1500.0).abs() < 1e-6);
    assert!(!looped.reversed);

    // LoopBackAndForth: 2500 мс -> 500 мс обратного хода от 3000 = 2500 мс (reversed = true).
    let baf = map_media_time(2500.0, 1000, Some(3000), 4000, MediaRepeat::LoopBackAndForth, false).unwrap();
    assert!((baf.source_ms - 2500.0).abs() < 1e-6);
    assert!(baf.reversed);
}

#[test]
fn media_builds_do_not_hide_video_and_plan_across_slides_and_audio_mix() {
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let vid_id = media.insert(vec![0u8; 64], "video/mp4", None);
    let aud_wav = make_sine_wav(48_000, 3_000, 1000.0);
    let aud_id = media.insert(aud_wav, "audio/wav", None);
    let st_wav = make_sine_wav(48_000, 2_000, 250.0);
    let st_id = media.insert(st_wav, "audio/wav", None);

    // Слайд 1: видео с автостартом (StartMovie AfterPrevious) + playAcrossSlides + аудио с playAcrossSlides + обрезкой.
    let mut s1 = Slide::new(LayoutId("blank".into()));
    s1.id = SlideId("s1".into());
    s1.background = Some(Fill::solid(Color::WHITE));
    let mut v1 = VideoObject::new(vid_id.clone());
    v1.duration_ms = Some(4_000);
    v1.trim_start_ms = 500;
    v1.trim_end_ms = Some(3_500);
    v1.play_across_slides = true;
    v1.volume = 0.0; // заглушаем фиктивный video/mp4 в кроссплатформенном тесте
    let v1_obj = SlideObject::video(Frame::new(200.0, 150.0, 800.0, 450.0), v1);
    let v1_id = v1_obj.id.clone();

    let mut a1 = AudioObject::new(aud_id);
    a1.duration_ms = Some(3_000);
    a1.trim_start_ms = 500;
    a1.trim_end_ms = Some(2_500);
    a1.volume = 0.5;
    a1.repeat = MediaRepeat::Loop;
    a1.play_across_slides = true;
    let a1_obj = SlideObject::audio(Frame::new(40.0, 40.0, 48.0, 48.0), a1);
    let a1_id = a1_obj.id.clone();

    s1.objects = vec![v1_obj, a1_obj];
    s1.builds = vec![
        Build {
            id: BuildId("b1".into()),
            object: v1_id.clone(),
            phase: BuildPhase::In,
            effect: BuildEffect::StartMovie,
            trigger: BuildTrigger::AfterPrevious { delay_ms: 0 },
            duration_ms: 0,
            delivery: BuildDelivery::AllAtOnce,
            range: None,
            text_animation: None,
        },
        Build {
            id: BuildId("b2".into()),
            object: a1_id,
            phase: BuildPhase::In,
            effect: BuildEffect::StartAudio,
            trigger: BuildTrigger::AfterPrevious { delay_ms: 0 },
            duration_ms: 0,
            delivery: BuildDelivery::AllAtOnce,
            range: None,
            text_animation: None,
        },
    ];
    // Автозапуск StartMovie/StartAudio не должен скрывать видео или создавать лишний шаг клика.
    assert!(build_stages_for_slide(&s1).is_empty());

    // Слайд 2: то же видео (продолжает с того же места благодаря play_across_slides).
    let mut s2 = Slide::new(LayoutId("blank".into()));
    s2.id = SlideId("s2".into());
    s2.background = Some(Fill::solid(Color::WHITE));
    let mut v2 = VideoObject::new(vid_id);
    v2.duration_ms = Some(4_000);
    v2.trim_start_ms = 500;
    v2.trim_end_ms = Some(3_500);
    v2.volume = 0.0;
    s2.objects = vec![SlideObject::video(Frame::new(200.0, 150.0, 800.0, 450.0), v2)];

    p.slides = vec![Arc::new(s1), Arc::new(s2)];
    p.show.soundtrack = Soundtrack {
        mode: SoundtrackMode::Loop,
        volume: 0.25,
        tracks: vec![SoundtrackTrack { media: st_id, name: "bg.wav".into() }],
    };
    let doc = Document { presentation: p, media };
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 2.0, build_delay_s: 1.0 },
        ..Default::default()
    };
    let tl = plan_movie_timeline(&doc, &opts).unwrap();
    // По правилу Keynote 14.5: каждый слайд с обрезанным видео 3.0с (500..3500) + slide_delay 2.0с = 5.0с; всего 10.0с.
    assert_eq!(tl.duration_ms, 10_000);

    let plan = MovieMediaPlan::build(&doc, &tl);
    assert_eq!(plan.video_clips.len(), 2);
    assert_eq!(plan.video_clips[0].initial_offset_ms, 0);
    assert_eq!(plan.video_clips[1].initial_offset_ms, 5_000, "видео на слайде 2 должно продолжать с 5-й секунды");

    // Аудио со слайда 1 (play_across_slides=true) тянется до конца фильма (10000 мс).
    assert_eq!(plan.audio_clips.len(), 1);
    assert_eq!(plan.audio_clips[0].timeline_start_ms, 0);
    assert_eq!(plan.audio_clips[0].timeline_end_ms, 10_000);

    // Микшер смешивает аудио слайда (loop 2s @ vol 0.5) + саундтрек (vol 0.25) на всех 10 секундах.
    let mixer = MovieAudioMixer::build_with_plan(&doc, &opts, tl.duration_ms, &plan)
        .unwrap()
        .expect("микшер должен собраться");
    let mut tail = Vec::new();
    // Проверяем последние 0.5 секунды (9.5..10.0 с) на слайде 2: звук не тихий и выше одного саундтрека.
    let start_f = (MOVIE_AUDIO_RATE as usize * 19) / 2;
    let count_f = MOVIE_AUDIO_RATE as usize / 2;
    mixer.fill_chunk_i16(start_f, count_f, &mut tail);
    let peak = tail.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
    // Саундтрек amp=0.4 * vol=0.25 = 0.10 (~3276), плюс аудио слайда amp=0.4 * vol=0.5 = 0.20 (~6553) -> пик ~9800!
    assert!(peak > 7_000, "на слайде 2 должен звучать микс аудио слайда и саундтрека, пик={peak}");
}

#[test]
fn scene_frame_cache_composites_live_video_and_preserves_overlay_z_order() {
    struct MockSource {
        red: DecodedVideoFrame,
        green: DecodedVideoFrame,
    }
    impl VideoFrameSource for MockSource {
        fn duration_ms(&self, _media: &MediaId) -> Option<u64> {
            Some(2_000)
        }
        fn frame_at(&mut self, _media: &MediaId, source_ms: f64) -> Option<&DecodedVideoFrame> {
            if source_ms < 1_000.0 {
                Some(&self.red)
            } else {
                Some(&self.green)
            }
        }
    }

    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let vid_id = media.insert(vec![0u8; 32], "video/mp4", None);

    let mut s = Slide::new(LayoutId("blank".into()));
    s.id = SlideId("s1".into());
    s.background = Some(Fill::solid(Color::WHITE));
    let mut vid = VideoObject::new(vid_id);
    vid.duration_ms = Some(2_000);
    vid.volume = 0.0;
    let vid_obj = SlideObject::video(Frame::new(160.0, 90.0, 1600.0, 900.0), vid);
    // Синий прямоугольник ПОВЕРХ центра видео — должен остаться синим поверх живого кадра!
    let top_rect = SlideObject::shape(
        Frame::new(860.0, 440.0, 200.0, 200.0),
        ShapeGeometry::Rectangle,
        Fill::solid(Color::rgb(20, 40, 230)),
    );
    s.objects = vec![vid_obj, top_rect];
    p.slides = vec![Arc::new(s)];

    let doc = Document { presentation: p, media };
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 2.0, build_delay_s: 1.0 },
        ..Default::default()
    };
    let tl = plan_movie_timeline(&doc, &opts).unwrap();
    let plan = MovieMediaPlan::build(&doc, &tl);
    let fonts = FontLibrary::bundled_only();
    let mut cache = SceneFrameCache::new(&doc, &fonts, &tl, 320, 180, false).unwrap();
    let mut src = MockSource {
        red: DecodedVideoFrame { width: 16, height: 9, rgba: [230, 30, 30, 255].repeat(16 * 9) },
        green: DecodedVideoFrame { width: 16, height: 9, rgba: [30, 210, 40, 255].repeat(16 * 9) },
    };

    let key = SceneKey { slide_index: 0, stage_index: None };
    let mut buf0 = Vec::new();
    cache.render_frame_with_videos(key, 200.0, &plan, &mut src, &mut buf0).unwrap();
    let mut buf1 = Vec::new();
    cache.render_frame_with_videos(key, 1400.0, &plan, &mut src, &mut buf1).unwrap();

    let px = |buf: &[u8], x: usize, y: usize| -> [u8; 4] {
        let i = (y * 320 + x) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };
    // Левая часть видео (x=80, y=90): на 0.2с — красный, на 1.4с — зелёный!
    let p0 = px(&buf0, 80, 90);
    let p1 = px(&buf1, 80, 90);
    assert!(p0[0] > 200 && p0[1] < 60, "на 0.2с видео должно быть красным: {p0:?}");
    assert!(p1[1] > 180 && p1[0] < 60, "на 1.4с видео должно быть зелёным: {p1:?}");

    // Центр слайда (x=160, y=90): синий прямоугольник ПОВЕРХ видео должен остаться синим на обоих кадрах!
    let ov0 = px(&buf0, 160, 90);
    let ov1 = px(&buf1, 160, 90);
    assert!(ov0[2] > 200 && ov0[0] < 50, "объект поверх видео должен сохранять Z-порядок: {ov0:?}");
    assert!(ov1[2] > 200 && ov1[0] < 50, "объект поверх видео должен сохранять Z-порядок на кадре 2: {ov1:?}");
}

#[cfg(target_os = "macos")]
#[test]
fn macos_avfoundation_exports_h264_m4v_prores4444_alpha_and_recording_with_audio() {
    use objc2_av_foundation::{AVAsset, AVAssetImageGenerator, AVMediaTypeAudio, AVMediaTypeVideo, AVURLAsset};
    use objc2_core_media::CMTime;
    use objc2_foundation::{NSString, NSURL};

    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();

    // 1. Автовоспроизведение H.264 (.m4v) с 2 слайдами, растворением и саундтреком WAV.
    let mut p = new_presentation(default_theme());
    let mut s1 = colored_slide("s1", Color::rgb(230, 40, 40), Color::WHITE);
    s1.transition = Some(Transition {
        effect: TransitionEffect::Dissolve,
        duration_ms: 400,
        trigger: TransitionTrigger::OnClick,
    });
    let s2 = colored_slide("s2", Color::rgb(30, 90, 220), Color::WHITE);
    p.slides = vec![Arc::new(s1), Arc::new(s2)];
    let mut media = MediaLibrary::default();
    let wav_id = media.insert(make_sine_wav(44_100, 1200, 440.0), "audio/wav", None);
    p.show.soundtrack = Soundtrack {
        mode: SoundtrackMode::Loop,
        volume: 0.5,
        tracks: vec![SoundtrackTrack { media: wav_id.clone(), name: "tone.wav".into() }],
    };
    let doc = Document { presentation: p, media };

    let m4v_path = dir.path().join("demo.m4v");
    let stats = export_movie_to_path(
        &doc,
        &fonts,
        &MovieOptions {
            playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.6, build_delay_s: 0.5 },
            slides: SlideRange::All,
            resolution: MovieResolution::Custom { width: 320, height: 180 },
            frame_rate: MovieFrameRate::Fps24,
            codec: MovieCodec::H264,
            transparent_background: false,
            ..Default::default()
        },
        &m4v_path,
    )
    .expect("H.264 .m4v должен экспортироваться через AVAssetWriter");

    assert!(m4v_path.exists());
    assert!(std::fs::metadata(&m4v_path).unwrap().len() > 2_000);
    assert_eq!((stats.width, stats.height), (320, 180));
    assert!(stats.has_audio);

    // Проверяем реальный файл системным AVURLAsset + AVAssetImageGenerator.
    unsafe {
        let url = NSURL::fileURLWithPath(&NSString::from_str(m4v_path.to_str().unwrap()));
        let url_asset = AVURLAsset::URLAssetWithURL_options(&url, None);
        let asset: &AVAsset = &url_asset;
        #[allow(deprecated)]
        let v_tracks = asset.tracksWithMediaType(AVMediaTypeVideo.unwrap());
        #[allow(deprecated)]
        let a_tracks = asset.tracksWithMediaType(AVMediaTypeAudio.unwrap());
        assert_eq!(v_tracks.len(), 1, "в .m4v должна быть 1 видеодорожка");
        assert_eq!(a_tracks.len(), 1, "в .m4v должна быть 1 аудиодорожка (саундтрек)");
        let dur_s = asset.duration().seconds();
        assert!(dur_s > 1.2 && dur_s < 2.2, "ожидалась длина ~1.6 с, получено {dur_s}");

        #[allow(deprecated)]
        let gen = AVAssetImageGenerator::assetImageGeneratorWithAsset(asset);
        #[allow(deprecated)]
        let frame = gen.copyCGImageAtTime_actualTime_error(CMTime::new(100, 1000), std::ptr::null_mut());
        assert!(frame.is_ok(), "AVAssetImageGenerator должен прочитать видеокадр из нашего .m4v");
    }

    // 2. ProRes 4444 (.mov) с прозрачным фоном (Fill::None).
    let mut p_alpha = new_presentation(default_theme());
    let mut s_alpha = colored_slide("sa", Color::WHITE, Color::rgb(240, 180, 30));
    s_alpha.background = Some(Fill::None);
    p_alpha.slides = vec![Arc::new(s_alpha)];
    let doc_alpha = Document { presentation: p_alpha, media: MediaLibrary::default() };

    let mov_path = dir.path().join("alpha.mov");
    let stats_alpha = export_movie_to_path(
        &doc_alpha,
        &fonts,
        &MovieOptions {
            playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.4, build_delay_s: 0.4 },
            slides: SlideRange::All,
            resolution: MovieResolution::Custom { width: 320, height: 180 },
            frame_rate: MovieFrameRate::Fps24,
            codec: MovieCodec::ProRes4444,
            transparent_background: true,
            ..Default::default()
        },
        &mov_path,
    )
    .expect("Apple ProRes 4444 .mov с прозрачным фоном должен экспортироваться");
    assert!(mov_path.exists());
    assert!(std::fs::metadata(&mov_path).unwrap().len() > 2_000);
    assert!(!stats_alpha.has_audio);

    // 3. Режим «Запись слайд-шоу» с голосом записи (HEVC .m4v).
    let mut doc_rec = doc;
    doc_rec.presentation.show.soundtrack.mode = SoundtrackMode::Off;
    doc_rec.presentation.recording = Some(ShowRecording {
        audio: Some(wav_id),
        duration_ms: 1_000,
        events: vec![
            RecordingEvent { at_ms: 0, slide: SlideId("s1".into()), step: 0 },
            RecordingEvent { at_ms: 500, slide: SlideId("s2".into()), step: 0 },
        ],
    });
    let rec_path = dir.path().join("recording.m4v");
    let stats_rec = export_movie_to_path(
        &doc_rec,
        &fonts,
        &MovieOptions {
            playback: MoviePlayback::Recording,
            resolution: MovieResolution::Custom { width: 320, height: 180 },
            frame_rate: MovieFrameRate::Fps24,
            codec: MovieCodec::Hevc,
            ..Default::default()
        },
        &rec_path,
    )
    .expect("Запись слайд-шоу (HEVC .m4v) должна экспортироваться");
    assert!(rec_path.exists());
    assert!(stats_rec.has_audio);
    assert_eq!(stats_rec.duration_ms, 1_000);
}

#[test]
fn range_validation_extension_rules_fps_number_and_streaming_cache() {
    // 1. Проверка диапазона слайдов (R2 #10): fromSlide или toSlide > числа слайдов → ошибка.
    let mut p = new_presentation(default_theme());
    p.slides = vec![
        Arc::new(colored_slide("s1", Color::WHITE, Color::rgb(200, 40, 40))),
        Arc::new(colored_slide("s2", Color::BLACK, Color::rgb(40, 180, 90))),
    ];
    let doc = Document { presentation: p, media: MediaLibrary::default() };

    let bad_from = MovieOptions { slides: SlideRange::Range { from: 5, to: 6 }, ..Default::default() };
    assert!(plan_movie_timeline(&doc, &bad_from).is_err(), "fromSlide > total должен давать ошибку");
    let bad_to = MovieOptions { slides: SlideRange::Range { from: 1, to: 5 }, ..Default::default() };
    assert!(plan_movie_timeline(&doc, &bad_to).is_err(), "toSlide > total должен давать ошибку");

    // 2. Проверка расширений (R2 #6, #8): ProRes и HEVC+альфа требуют .mov.
    assert!(validate_movie_output_path(std::path::Path::new("a.avi"), MovieCodec::H264, false).is_err());
    assert!(validate_movie_output_path(std::path::Path::new("a.m4v"), MovieCodec::ProRes422, false).is_err());
    assert!(validate_movie_output_path(std::path::Path::new("a.m4v"), MovieCodec::ProRes4444, true).is_err());
    assert!(validate_movie_output_path(std::path::Path::new("a.mp4"), MovieCodec::Hevc, true).is_err());
    assert_eq!(validate_movie_output_path(std::path::Path::new("a.mov"), MovieCodec::ProRes4444, true).unwrap(), "mov");
    assert_eq!(validate_movie_output_path(std::path::Path::new("a.m4v"), MovieCodec::Hevc, false).unwrap(), "m4v");

    // 3. Числовые fps (R2 #9).
    assert_eq!(MovieFrameRate::from_number(24.0), Some(MovieFrameRate::Fps24));
    assert_eq!(MovieFrameRate::from_number(29.97), Some(MovieFrameRate::Fps29_97));
    assert_eq!(MovieFrameRate::from_number(23.98), Some(MovieFrameRate::Fps23_98));
    assert_eq!(MovieFrameRate::from_number(99.0), None);

    // 4. Потоковый SceneFrameCache и MovieAudioMixer (R2 #3).
    let tl = plan_movie_timeline(&doc, &MovieOptions::default()).unwrap();
    let fonts = FontLibrary::bundled_only();
    let mut cache = SceneFrameCache::new(&doc, &fonts, &tl, 160, 90, false).unwrap();
    let k0 = mk_interop::movie::timeline::SceneKey { slide_index: 0, stage_index: None };
    let k1 = mk_interop::movie::timeline::SceneKey { slide_index: 1, stage_index: None };
    let f0 = cache.get_rgba(k0).unwrap();
    let f0_again = cache.get_rgba(k0).unwrap();
    assert!(Arc::ptr_eq(&f0, &f0_again), "повторный запрос должен попадать в LRU-кэш");
    assert_eq!(cache.get_rgba(k1).unwrap().len(), 160 * 90 * 4);

    // Потоковый аудиомикшер отдаёт порции без аллокации на 2 часа.
    let mut doc_st = doc;
    let wav_id = doc_st.media.insert(make_sine_wav(48_000, 500, 440.0), "audio/wav", None);
    doc_st.presentation.show.soundtrack = Soundtrack {
        mode: SoundtrackMode::Loop,
        volume: 0.5,
        tracks: vec![SoundtrackTrack { media: wav_id, name: "loop.wav".into() }],
    };
    let mixer = MovieAudioMixer::build(&doc_st, &MovieOptions::default(), 600_000).unwrap().unwrap();
    let mut chunk = Vec::new();
    mixer.fill_chunk_i16(MOVIE_AUDIO_RATE as usize * 300, 4096, &mut chunk);
    assert_eq!(chunk.len(), 4096 * 2);
    assert!(chunk.iter().any(|&v| v != 0), "на 5-й минуте зацикленный саундтрек должен звучать");
}

#[cfg(target_os = "macos")]
#[test]
fn macos_avfoundation_cancel_mid_write_cleans_tmp_and_keeps_existing_file() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let dir = tempfile::tempdir().unwrap();
    let out_path = dir.path().join("existing.m4v");
    let sentinel = b"PREVIOUS-VALID-MOVIE-BYTES";
    std::fs::write(&out_path, sentinel).unwrap();

    let mut p = new_presentation(default_theme());
    p.slides = vec![
        Arc::new(colored_slide("s1", Color::rgb(220, 40, 40), Color::WHITE)),
        Arc::new(colored_slide("s2", Color::rgb(40, 80, 220), Color::WHITE)),
    ];
    let doc = Document { presentation: p, media: MediaLibrary::default() };
    let fonts = FontLibrary::bundled_only();

    let cancel = AtomicBool::new(false);
    let mut seen_progress = Vec::new();
    let mut on_progress = |prog: f32| {
        seen_progress.push(prog);
        if prog > 0.05 {
            cancel.store(true, Ordering::Relaxed);
        }
    };

    let res = export_movie_with_control(
        &doc,
        &fonts,
        &MovieOptions {
            playback: MoviePlayback::SelfPlaying { slide_delay_s: 2.0, build_delay_s: 1.0 },
            resolution: MovieResolution::Custom { width: 320, height: 180 },
            frame_rate: MovieFrameRate::Fps24,
            codec: MovieCodec::H264,
            ..Default::default()
        },
        &out_path,
        &cancel,
        Some(&mut on_progress),
    );
    assert!(res.is_err(), "отменённый экспорт должен вернуть ошибку");
    assert!(!seen_progress.is_empty(), "прогресс должен приходить по ходу записи");

    // 1) Старый файл по целевому пути цел байт в байт.
    assert_eq!(std::fs::read(&out_path).unwrap(), sentinel);
    // 2) Ни одного временного файла .mykeynote-movie-* не осталось.
    let leftover: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".mykeynote-movie-"))
        .collect();
    assert!(leftover.is_empty(), "остались временные файлы после отмены: {leftover:?}");
}

#[cfg(target_os = "macos")]
#[test]
fn macos_avfoundation_exports_62s_interleaved_audio_video_without_stall() {
    use objc2_av_foundation::{AVAsset, AVMediaTypeAudio, AVMediaTypeVideo, AVURLAsset};
    use objc2_foundation::{NSString, NSURL};

    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();

    let mut p = new_presentation(default_theme());
    p.slides = vec![
        Arc::new(colored_slide("s1", Color::rgb(200, 60, 40), Color::WHITE)),
        Arc::new(colored_slide("s2", Color::rgb(40, 120, 200), Color::WHITE)),
    ];
    let mut media = MediaLibrary::default();
    let wav_id = media.insert(make_sine_wav(48_000, 1_000, 330.0), "audio/wav", None);
    p.show.soundtrack = Soundtrack {
        mode: SoundtrackMode::Loop,
        volume: 0.4,
        tracks: vec![SoundtrackTrack { media: wav_id, name: "loop.wav".into() }],
    };
    let doc = Document { presentation: p, media };

    let out_path = dir.path().join("long62s.m4v");
    let stats = export_movie_to_path(
        &doc,
        &fonts,
        &MovieOptions {
            playback: MoviePlayback::SelfPlaying { slide_delay_s: 31.0, build_delay_s: 1.0 },
            resolution: MovieResolution::Custom { width: 160, height: 90 },
            frame_rate: MovieFrameRate::Fps12,
            codec: MovieCodec::H264,
            ..Default::default()
        },
        &out_path,
    )
    .expect("62-секундный фильм с зацикленным саундтреком должен записываться без зависания");

    assert!(stats.has_audio);
    assert!(stats.duration_ms >= 62_000);
    assert!(stats.frame_count >= 744);

    unsafe {
        let url = NSURL::fileURLWithPath(&NSString::from_str(out_path.to_str().unwrap()));
        let url_asset = AVURLAsset::URLAssetWithURL_options(&url, None);
        let asset: &AVAsset = &url_asset;
        #[allow(deprecated)]
        let v_tracks = asset.tracksWithMediaType(AVMediaTypeVideo.unwrap());
        #[allow(deprecated)]
        let a_tracks = asset.tracksWithMediaType(AVMediaTypeAudio.unwrap());
        assert_eq!(v_tracks.len(), 1);
        assert_eq!(a_tracks.len(), 1);
        let dur_s = asset.duration().seconds();
        assert!(dur_s >= 60.0 && dur_s <= 64.0, "ожидалась длина ~62 с, получено {dur_s}");
    }
}

#[test]
fn hdr_validation_rejects_alpha_h264_and_non_hevc_dolby_vision() {
    use mk_interop::validate_movie_options;

    // HDR + прозрачный фон → явная ошибка для HEVC и ProRes 4444.
    for (codec, cs) in [
        (MovieCodec::Hevc, MovieColorSpace::HdrPq),
        (MovieCodec::Hevc, MovieColorSpace::HdrHlg),
        (MovieCodec::ProRes4444, MovieColorSpace::HdrPq),
    ] {
        let err = validate_movie_options(&MovieOptions {
            codec,
            color_space: cs,
            transparent_background: true,
            ..Default::default()
        })
        .unwrap_err()
        .to_string();
        assert!(err.contains("прозрачн") && err.contains("SDR"), "ожидалась понятная ошибка про прозрачность/SDR, получено: {err}");
    }

    // Dolby Vision 8.4 (HdrHlg) поддерживается только в HEVC (не в ProRes).
    let err_dv_pr = validate_movie_options(&MovieOptions {
        codec: MovieCodec::ProRes422,
        color_space: MovieColorSpace::HdrHlg,
        ..Default::default()
    })
    .unwrap_err()
    .to_string();
    assert!(err_dv_pr.contains("HEVC"), "{err_dv_pr}");

    // H.264 не поддерживает HDR.
    let err_h264 = validate_movie_options(&MovieOptions {
        codec: MovieCodec::H264,
        color_space: MovieColorSpace::HdrPq,
        ..Default::default()
    })
    .unwrap_err()
    .to_string();
    assert!(err_h264.contains("H.264"), "{err_h264}");

    // Корректные комбинации проходят.
    assert!(validate_movie_options(&MovieOptions {
        codec: MovieCodec::Hevc,
        color_space: MovieColorSpace::Sdr,
        transparent_background: true,
        ..Default::default()
    })
    .is_ok());
    assert!(validate_movie_options(&MovieOptions {
        codec: MovieCodec::Hevc,
        color_space: MovieColorSpace::HdrHlg,
        ..Default::default()
    })
    .is_ok());
    assert!(validate_movie_options(&MovieOptions {
        codec: MovieCodec::ProRes422,
        color_space: MovieColorSpace::HdrPq,
        ..Default::default()
    })
    .is_ok());
}

#[cfg(target_os = "macos")]
fn find_isobmff_box_payload<'a>(bytes: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    if bytes.len() < 8 {
        return None;
    }
    for i in 4..=(bytes.len() - 4) {
        if &bytes[i..i + 4] == tag {
            let sz = u32::from_be_bytes(bytes[i - 4..i].try_into().ok()?) as usize;
            if sz >= 8 && i - 4 + sz <= bytes.len() {
                return Some(&bytes[i + 4..i - 4 + sz]);
            }
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn st2084_eotf_nits(norm: f64) -> f64 {
    let m1 = 2610.0 / 16384.0;
    let m2 = 2523.0 / 4096.0 * 128.0;
    let c1 = 3424.0 / 4096.0;
    let c2 = 2413.0 / 4096.0 * 32.0;
    let c3 = 2392.0 / 4096.0 * 32.0;
    let p = norm.max(0.0).powf(1.0 / m2);
    let num = (p - c1).max(0.0);
    let den = c2 - c3 * p;
    if den > 0.0 {
        (num / den).powf(1.0 / m1) * 10_000.0
    } else {
        0.0
    }
}

#[cfg(target_os = "macos")]
#[test]
fn macos_avfoundation_exports_real_hdr_hlg_and_pq_color_space() {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_av_foundation::{
        AVAsset, AVAssetReader, AVAssetReaderTrackOutput, AVMediaTypeVideo, AVURLAsset,
    };
    use objc2_core_media::{CMFormatDescription, CMSampleBuffer};
    use objc2_core_video::{
        kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange,
        CVPixelBufferGetBaseAddressOfPlane, CVPixelBufferGetBytesPerRowOfPlane,
        CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    };
    use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();

    // Чисто белый слайд (sRGB 255,255,255) — для точного замера яркости PQ (ожидаем ≈203 нит).
    let mut p = new_presentation(default_theme());
    p.slides = vec![Arc::new(colored_slide("s1", Color::WHITE, Color::WHITE))];
    let doc = Document { presentation: p, media: MediaLibrary::default() };

    // 1) Dolby Vision 8.4 (HEVC Main10 + HLG + dvvC/dvcC profile 8 compatId 4)
    // 2) PQ HDR10 (HEVC Main10 + ST 2084 + пересчёт яркости белого ≈ 203 нит)
    // 3) ProRes 422 PQ (Rec. 2020 + ST 2084)
    for (name, codec, cs, expect_tf) in [
        ("hdr_dv84.m4v", MovieCodec::Hevc, MovieColorSpace::HdrHlg, "ITU_R_2100_HLG"),
        ("hdr_pq.m4v", MovieCodec::Hevc, MovieColorSpace::HdrPq, "SMPTE_ST_2084_PQ"),
        ("hdr_pr422_pq.mov", MovieCodec::ProRes422, MovieColorSpace::HdrPq, "SMPTE_ST_2084_PQ"),
    ] {
        let out_path = dir.path().join(name);
        export_movie_to_path(
            &doc,
            &fonts,
            &MovieOptions {
                playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.4, build_delay_s: 0.4 },
                resolution: MovieResolution::Custom { width: 320, height: 180 },
                frame_rate: MovieFrameRate::Fps24,
                codec,
                color_space: cs,
                ..Default::default()
            },
            &out_path,
        )
        .unwrap_or_else(|e| panic!("HDR {name} failed: {e}"));

        let file_bytes = std::fs::read(&out_path).unwrap();

        // Проверяем HEVC Main10 (10 бит) по реальному боксу `hvcC`.
        if codec == MovieCodec::Hevc {
            let hvcc = find_isobmff_box_payload(&file_bytes, b"hvcC")
                .unwrap_or_else(|| panic!("{name}: отсутствует бокс hvcC"));
            assert!(hvcc.len() >= 19, "{name}: слишком короткий hvcC");
            let profile_idc = hvcc[1] & 0x1f;
            let luma_bits = (hvcc[17] & 0x07) + 8;
            let chroma_bits = (hvcc[18] & 0x07) + 8;
            eprintln!("[HDR check] {name}: bytes={} hvcC profile_idc={profile_idc} luma={luma_bits}bit chroma={chroma_bits}bit", file_bytes.len());
            assert_eq!(profile_idc, 2, "{name}: ожидался HEVC Main10 (profile_idc=2), получено {profile_idc}");
            assert_eq!(luma_bits, 10, "{name}: ожидалось 10 бит luma, получено {luma_bits}");
            assert_eq!(chroma_bits, 10, "{name}: ожидалось 10 бит chroma, получено {chroma_bits}");
        }

        // Для Dolby Vision 8.4 проверяем реальный бокс `dvvC`/`dvcC` с profile=8 и compatId=4.
        if cs == MovieColorSpace::HdrHlg {
            let dv = find_isobmff_box_payload(&file_bytes, b"dvvC")
                .or_else(|| find_isobmff_box_payload(&file_bytes, b"dvcC"))
                .unwrap_or_else(|| panic!("{name}: отсутствует бокс Dolby Vision dvvC/dvcC"));
            assert!(dv.len() >= 5, "{name}: слишком короткий dvvC/dvcC");
            let dv_profile = (dv[2] >> 1) & 0x7f;
            let compat_id = (dv[4] >> 4) & 0x0f;
            eprintln!("[HDR check] {name}: dvvC/dvcC v{}.{} profile={dv_profile} compatId={compat_id}", dv[0], dv[1]);
            assert_eq!(dv_profile, 8, "{name}: ожидался Dolby Vision profile 8, получено {dv_profile}");
            assert_eq!(compat_id, 4, "{name}: ожидался Dolby Vision 8.4 (compatId=4), получено {compat_id}");
        }

        unsafe {
            let url = NSURL::fileURLWithPath(&NSString::from_str(out_path.to_str().unwrap()));
            let url_asset = AVURLAsset::URLAssetWithURL_options(&url, None);
            let asset: &AVAsset = &url_asset;
            #[allow(deprecated)]
            let v_tracks = asset.tracksWithMediaType(AVMediaTypeVideo.unwrap());
            assert_eq!(v_tracks.len(), 1);
            let track = v_tracks.objectAtIndex(0);
            #[allow(deprecated)]
            let descs = track.formatDescriptions();
            assert!(!descs.is_empty());
            let raw_desc = descs.objectAtIndex(0);
            let cm_desc: &CMFormatDescription =
                &*(Retained::as_ptr(&raw_desc) as *const CMFormatDescription);
            let exts = cm_desc.extensions().expect("должны быть extensions у CMFormatDescription");
            let desc_str = format!("{exts:?}");
            assert!(
                desc_str.contains("ITU_R_2020"),
                "{name}: ожидались primaries ITU_R_2020 в formatDescription, получено: {desc_str}"
            );
            assert!(
                desc_str.contains(expect_tf),
                "{name}: ожидалась передаточная функция {expect_tf} в formatDescription, получено: {desc_str}"
            );

            // Для HEVC PQ проверяем боксы HDR10 `mdcv` и `clli` (из kVTHDRMetadataInsertionMode_Auto)
            // и реальную яркость белого слайда после SDR→PQ пересчёта (≈203 нит, а не 10000).
            if name == "hdr_pq.m4v" {
                let mdcv = find_isobmff_box_payload(&file_bytes, b"mdcv")
                    .unwrap_or_else(|| panic!("{name}: отсутствует бокс HDR10 mdcv"));
                let clli = find_isobmff_box_payload(&file_bytes, b"clli")
                    .unwrap_or_else(|| panic!("{name}: отсутствует бокс HDR10 clli"));
                assert!(mdcv.len() >= 24, "{name}: слишком короткий mdcv ({} байт)", mdcv.len());
                assert!(clli.len() >= 4, "{name}: слишком короткий clli ({} байт)", clli.len());
                eprintln!("[HDR check] {name}: mdcv={}B clli={}B", mdcv.len(), clli.len());
                let reader = AVAssetReader::assetReaderWithAsset_error(asset).unwrap();
                let k_fmt: &NSString = &*(kCVPixelBufferPixelFormatTypeKey as *const _ as *const NSString);
                let v_fmt = NSNumber::new_u32(kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange);
                let keys: [&NSString; 1] = [k_fmt];
                let vals: [&AnyObject; 1] = [&*(Retained::as_ptr(&v_fmt) as *const AnyObject)];
                let out_settings: Retained<NSDictionary<NSString, AnyObject>> =
                    NSDictionary::from_slices(&keys, &vals);
                let track_out = AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
                    &track,
                    Some(&out_settings),
                );
                reader.addOutput(&track_out);
                assert!(reader.startReading());
                let sb = track_out.copyNextSampleBuffer().expect("должен декодироваться кадр PQ");
                let ib = CMSampleBuffer::image_buffer(&sb).expect("кадр PQ должен содержать CVImageBuffer");
                CVPixelBufferLockBaseAddress(&ib, CVPixelBufferLockFlags::ReadOnly);
                let y_base = CVPixelBufferGetBaseAddressOfPlane(&ib, 0) as *const u16;
                let y_stride_u16 = CVPixelBufferGetBytesPerRowOfPlane(&ib, 0) / 2;
                let raw16 = *y_base.add(90 * y_stride_u16 + 160);
                CVPixelBufferUnlockBaseAddress(&ib, CVPixelBufferLockFlags::ReadOnly);
                reader.cancelReading();

                let code10 = (raw16 >> 6) as f64;
                let norm = (code10 - 64.0) / (940.0 - 64.0);
                let nits = st2084_eotf_nits(norm);
                eprintln!("[HDR check] {name}: decoded PQ white raw16={raw16} code10={code10:.0}/1023 norm={norm:.4} nits={nits:.1}");
                assert!(
                    (180.0..=230.0).contains(&nits),
                    "белый SDR-слайд в PQ должен пересчитываться к ≈203 нит (не 10000), получено {nits:.1} нит (code10={code10})"
                );
            }
        }
    }
}

/// Живой macOS end-to-end тест: встроенное видео (живые меняющиеся кадры, обрезка, LoopBackAndForth,
/// объект поверх видео в Z-порядке) + встроенное аудио (playAcrossSlides) + саундтрек + режим Recording.
#[cfg(target_os = "macos")]
#[test]
fn macos_movie_export_renders_live_video_and_mixes_embedded_audio() {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_av_foundation::{AVAsset, AVAssetReader, AVAssetReaderTrackOutput, AVMediaTypeAudio, AVMediaTypeVideo, AVURLAsset};
    use objc2_core_audio_types::kAudioFormatLinearPCM;
    use objc2_core_media::CMSampleBuffer;
    use objc2_core_video::{
        kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_32BGRA, CVPixelBufferGetBaseAddress,
        CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight, CVPixelBufferGetWidth,
        CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    };
    use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();

    // 1. Генерируем реальный 2-секундный H.264 видеофайл с аудиодорожкой через наш AVAssetWriter:
    //    0..1с — ярко-красный, 1..2с — ярко-зелёный, плюс тон 440 Гц.
    let src_vid_path = dir.path().join("src_clip.mp4");
    {
        let mut p = new_presentation(default_theme());
        let s_red = colored_slide("r", Color::rgb(230, 30, 30), Color::rgb(230, 30, 30));
        let s_grn = colored_slide("g", Color::rgb(30, 210, 40), Color::rgb(30, 210, 40));
        p.slides = vec![Arc::new(s_red), Arc::new(s_grn)];
        let mut media = MediaLibrary::default();
        let wav_id = media.insert(make_sine_wav(48_000, 2_000, 440.0), "audio/wav", None);
        p.show.soundtrack = Soundtrack {
            mode: SoundtrackMode::PlayOnce,
            volume: 1.0,
            tracks: vec![SoundtrackTrack { media: wav_id, name: "tone.wav".into() }],
        };
        let src_doc = Document { presentation: p, media };
        let src_opts = MovieOptions {
            playback: MoviePlayback::SelfPlaying { slide_delay_s: 1.0, build_delay_s: 0.5 },
            resolution: MovieResolution::Custom { width: 160, height: 90 },
            frame_rate: MovieFrameRate::Fps15,
            codec: MovieCodec::H264,
            ..Default::default()
        };
        export_movie_to_path(&src_doc, &fonts, &src_opts, &src_vid_path).unwrap();
    }
    let src_vid_bytes = std::fs::read(&src_vid_path).unwrap();

    // 2. Собираем презентацию из 2 слайдов:
    //    - Слайд 1: видео 2с (repeat=LoopBackAndForth, vol=0.5) + синий прямоугольник ПОВЕРХ центра видео
    //      + аудио 1000 Гц (playAcrossSlides=true, vol=0.4). Длительность слайда: 2с + 1.5с = 3.5с.
    //    - Слайд 2: то же видео с обрезкой trim=[1000..2000] (1с — только зелёный!), vol=0.7. Длительность: 1с + 1.5с = 2.5с.
    //    + Саундтрек 250 Гц (Loop, vol=0.2).
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let vid_id = media.insert(src_vid_bytes, "video/mp4", None);
    let aud_id = media.insert(make_sine_wav(48_000, 6_000, 1000.0), "audio/wav", None);
    let st_id = media.insert(make_sine_wav(48_000, 2_000, 250.0), "audio/wav", None);

    let mut s1 = Slide::new(LayoutId("blank".into()));
    s1.id = SlideId("s1".into());
    s1.background = Some(Fill::solid(Color::WHITE));
    let mut v1 = VideoObject::new(vid_id.clone());
    v1.duration_ms = Some(2_000);
    v1.volume = 0.5;
    v1.repeat = MediaRepeat::LoopBackAndForth;
    let v1_obj = SlideObject::video(Frame::new(160.0, 90.0, 1600.0, 900.0), v1);
    let top_blue = SlideObject::shape(
        Frame::new(860.0, 440.0, 200.0, 200.0),
        ShapeGeometry::Rectangle,
        Fill::solid(Color::rgb(20, 40, 230)),
    );
    let mut a1 = AudioObject::new(aud_id);
    a1.duration_ms = Some(6_000);
    a1.volume = 0.4;
    a1.play_across_slides = true;
    let a1_obj = SlideObject::audio(Frame::new(40.0, 40.0, 48.0, 48.0), a1);
    s1.objects = vec![v1_obj, top_blue, a1_obj];

    let mut s2 = Slide::new(LayoutId("blank".into()));
    s2.id = SlideId("s2".into());
    s2.background = Some(Fill::solid(Color::WHITE));
    let mut v2 = VideoObject::new(vid_id);
    v2.duration_ms = Some(2_000);
    v2.trim_start_ms = 1_000;
    v2.trim_end_ms = Some(2_000);
    v2.volume = 0.7;
    s2.objects = vec![SlideObject::video(Frame::new(160.0, 90.0, 1600.0, 900.0), v2)];

    p.slides = vec![Arc::new(s1), Arc::new(s2)];
    p.show.soundtrack = Soundtrack {
        mode: SoundtrackMode::Loop,
        volume: 0.2,
        tracks: vec![SoundtrackTrack { media: st_id, name: "st.wav".into() }],
    };
    let doc = Document { presentation: p, media };

    let out_path = dir.path().join("live_media_export.m4v");
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 1.5, build_delay_s: 0.5 },
        resolution: MovieResolution::Custom { width: 320, height: 180 },
        frame_rate: MovieFrameRate::Fps15,
        codec: MovieCodec::H264,
        ..Default::default()
    };
    let stats = export_movie_to_path(&doc, &fonts, &opts, &out_path).unwrap();
    assert_eq!(stats.duration_ms, 6_000, "слайд 1 (2+1.5с) + слайд 2 (1+1.5с) = 6.0с");
    assert!(stats.has_audio);

    // 3. Декодируем кадры выходного фильма и проверяем цвета видео и объекта поверх него.
    let ns_path = NSString::from_str(out_path.to_str().unwrap());
    let url = NSURL::fileURLWithPath(&ns_path);
    let asset_url = unsafe { AVURLAsset::URLAssetWithURL_options(&url, None) };
    let asset: &AVAsset = &asset_url;

    let mut sampled_frames: Vec<(f64, [u8; 3], [u8; 3])> = Vec::new();
    unsafe {
        #[allow(deprecated)]
        let v_tracks = asset.tracksWithMediaType(AVMediaTypeVideo.unwrap());
        assert_eq!(v_tracks.len(), 1);
        let reader = AVAssetReader::assetReaderWithAsset_error(asset).unwrap();
        let k_fmt: &NSString = &*(kCVPixelBufferPixelFormatTypeKey as *const _ as *const NSString);
        let v_fmt = NSNumber::new_u32(kCVPixelFormatType_32BGRA);
        let settings: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::from_slices(
            &[k_fmt],
            &[&*(Retained::as_ptr(&v_fmt) as *const AnyObject)],
        );
        let out = AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
            &v_tracks.objectAtIndex(0),
            Some(&settings),
        );
        reader.addOutput(&out);
        assert!(reader.startReading());
        while let Some(sb) = out.copyNextSampleBuffer() {
            let pts = sb.presentation_time_stamp();
            let t_s = pts.value as f64 / pts.timescale.max(1) as f64;
            let ib = CMSampleBuffer::image_buffer(&sb).unwrap();
            CVPixelBufferLockBaseAddress(&ib, CVPixelBufferLockFlags::ReadOnly);
            let w = CVPixelBufferGetWidth(&ib);
            let h = CVPixelBufferGetHeight(&ib);
            let stride = CVPixelBufferGetBytesPerRow(&ib);
            let base = CVPixelBufferGetBaseAddress(&ib) as *const u8;
            let read_rgb = |x: usize, y: usize| -> [u8; 3] {
                let p = base.add(y * stride + x * 4);
                [*p.add(2), *p.add(1), *p]
            };
            // (80, 90) — левая область видео; (160, 90) — синий прямоугольник ПОВЕРХ центра видео.
            let vid_rgb = read_rgb(w / 4, h / 2);
            let top_rgb = read_rgb(w / 2, h / 2);
            CVPixelBufferUnlockBaseAddress(&ib, CVPixelBufferLockFlags::ReadOnly);
            sampled_frames.push((t_s, vid_rgb, top_rgb));
        }
        reader.cancelReading();
    }

    let at_time = |target_s: f64| -> ([u8; 3], [u8; 3]) {
        sampled_frames
            .iter()
            .min_by(|a, b| (a.0 - target_s).abs().partial_cmp(&(b.0 - target_s).abs()).unwrap())
            .map(|(_, v, t)| (*v, *t))
            .unwrap()
    };

    let (v_04, top_04) = at_time(0.4);
    let (v_14, top_14) = at_time(1.4);
    let (v_32, _) = at_time(3.2); // LoopBackAndForth на слайде 1: 0..2 вперёд, 2..4 назад (3.2с -> source 0.8с = красный!)
    let (v_38, _) = at_time(3.8); // Слайд 2 (начинается с 3.5с) с trim=[1000..2000]: сразу зелёный!

    assert!(v_04[0] > 180 && v_04[1] < 80, "на 0.4с видео должно быть красным: {v_04:?}");
    assert!(v_14[1] > 160 && v_14[0] < 80, "на 1.4с видео должно быть зелёным: {v_14:?}");
    assert!(v_32[0] > 180 && v_32[1] < 80, "на 3.2с (LoopBackAndForth) видео должно вернуться к красному: {v_32:?}");
    assert!(v_38[1] > 160 && v_38[0] < 80, "на 3.8с (слайд 2, trim 1..2с) видео должно быть зелёным: {v_38:?}");
    assert!(top_04[2] > 180 && top_04[0] < 80, "синий объект поверх видео должен остаться синим на 0.4с: {top_04:?}");
    assert!(top_14[2] > 180 && top_14[0] < 80, "синий объект поверх видео должен остаться синим на 1.4с: {top_14:?}");

    // 4. Проверяем декодированную аудиодорожку выходного .m4v: есть ненулевой звук на обоих слайдах.
    let mut audio_samples: Vec<i16> = Vec::new();
    unsafe {
        #[allow(deprecated)]
        let a_tracks = asset.tracksWithMediaType(AVMediaTypeAudio.unwrap());
        assert_eq!(a_tracks.len(), 1);
        let reader = AVAssetReader::assetReaderWithAsset_error(asset).unwrap();
        let k_fmt = NSString::from_str("AVFormatIDKey");
        let k_rate = NSString::from_str("AVSampleRateKey");
        let k_ch = NSString::from_str("AVNumberOfChannelsKey");
        let k_depth = NSString::from_str("AVLinearPCMBitDepthKey");
        let k_float = NSString::from_str("AVLinearPCMIsFloatKey");
        let k_be = NSString::from_str("AVLinearPCMIsBigEndianKey");
        let k_ni = NSString::from_str("AVLinearPCMIsNonInterleaved");
        let v_fmt = NSNumber::new_u32(kAudioFormatLinearPCM);
        let v_rate = NSNumber::new_f64(48_000.0);
        let v_ch = NSNumber::new_u32(2);
        let v_depth = NSNumber::new_u32(16);
        let v_no = NSNumber::new_bool(false);
        let keys: [&NSString; 7] = [&k_fmt, &k_rate, &k_ch, &k_depth, &k_float, &k_be, &k_ni];
        let vals: [&AnyObject; 7] = [
            &*(Retained::as_ptr(&v_fmt) as *const AnyObject),
            &*(Retained::as_ptr(&v_rate) as *const AnyObject),
            &*(Retained::as_ptr(&v_ch) as *const AnyObject),
            &*(Retained::as_ptr(&v_depth) as *const AnyObject),
            &*(Retained::as_ptr(&v_no) as *const AnyObject),
            &*(Retained::as_ptr(&v_no) as *const AnyObject),
            &*(Retained::as_ptr(&v_no) as *const AnyObject),
        ];
        let settings: Retained<NSDictionary<NSString, AnyObject>> =
            NSDictionary::from_slices(&keys, &vals);
        let out = AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
            &a_tracks.objectAtIndex(0),
            Some(&settings),
        );
        reader.addOutput(&out);
        assert!(reader.startReading());
        let mut raw = Vec::new();
        while let Some(sb) = out.copyNextSampleBuffer() {
            let Some(block) = sb.data_buffer() else { continue };
            let len = block.data_length();
            if len == 0 { continue; }
            raw.resize(len, 0);
            if block.copy_data_bytes(0, len, std::ptr::NonNull::new_unchecked(raw.as_mut_ptr() as *mut std::ffi::c_void)) == 0 {
                for ch in raw.chunks_exact(2) {
                    audio_samples.push(i16::from_le_bytes([ch[0], ch[1]]));
                }
            }
        }
        reader.cancelReading();
    }
    let audio_dur_s = (audio_samples.len() / 2) as f64 / 48_000.0;
    assert!((audio_dur_s - 6.0).abs() < 0.25, "длительность аудиодорожки должна быть ≈6.0с, получено {audio_dur_s:.2}с");
    // Проверяем RMS на слайде 1 (0.5..1.0с) и слайде 2 (4.0..4.5с): оба не тихие!
    let rms_window = |s0: f64, s1: f64| -> f64 {
        let i0 = (s0 * 48_000.0) as usize * 2;
        let i1 = ((s1 * 48_000.0) as usize * 2).min(audio_samples.len());
        let slice = &audio_samples[i0..i1];
        let sum: f64 = slice.iter().map(|&v| { let x = v as f64 / 32768.0; x * x }).sum();
        (sum / slice.len().max(1) as f64).sqrt()
    };
    let rms_s1 = rms_window(0.5, 1.0);
    let rms_s2 = rms_window(4.0, 4.5);
    assert!(rms_s1 > 0.12, "на слайде 1 должен звучать микс видео+аудио+саундтрек, RMS={rms_s1:.4}");
    assert!(rms_s2 > 0.15, "на слайде 2 должен звучать микс обрезанного видео+аудио across+саундтрек, RMS={rms_s2:.4}");

    // 5. Проверка режима «Запись слайд-шоу» (Recording): голос записи + встроенное видео + саундтрек.
    let mut rec_doc = doc.clone();
    let voice_id = rec_doc.media.insert(make_sine_wav(48_000, 3_000, 660.0), "audio/wav", None);
    rec_doc.presentation.recording = Some(ShowRecording {
        audio: Some(voice_id),
        duration_ms: 3_000,
        events: vec![
            RecordingEvent { at_ms: 0, slide: SlideId("s1".into()), step: 0 },
            RecordingEvent { at_ms: 1_800, slide: SlideId("s2".into()), step: 0 },
        ],
    });
    let rec_out = dir.path().join("live_recording_export.m4v");
    let rec_opts = MovieOptions {
        playback: MoviePlayback::Recording,
        resolution: MovieResolution::Custom { width: 320, height: 180 },
        frame_rate: MovieFrameRate::Fps15,
        codec: MovieCodec::H264,
        ..Default::default()
    };
    let rec_stats = export_movie_to_path(&rec_doc, &fonts, &rec_opts, &rec_out).unwrap();
    assert_eq!(rec_stats.duration_ms, 3_000);
    assert!(rec_stats.has_audio);
    assert!(std::fs::metadata(&rec_out).unwrap().len() > 2_000);
}

#[test]
fn build_stages_preserves_non_media_auto_builds_and_ignores_media_auto_start() {
    // 1. Обычная авто-сборка (Appear AfterPrevious) до первого клика должна сохранять 2 стадии
    //    (объект скрыт на стадии 0 и появляется на стадии 1) и задержку build_delay_s в таймлайне.
    let mut s_auto = colored_slide("s_auto", Color::WHITE, Color::rgb(200, 40, 40));
    let rect_id = s_auto.objects[0].id.clone();
    s_auto.builds.push(Build {
        id: BuildId("b_appear".into()),
        object: rect_id.clone(),
        phase: BuildPhase::In,
        effect: BuildEffect::Appear,
        trigger: BuildTrigger::AfterPrevious { delay_ms: 0 },
        duration_ms: 300,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    });
    let stages_auto = build_stages_for_slide(&s_auto);
    assert_eq!(stages_auto.len(), 2, "обычный авто-Appear должен давать 2 стадии");
    assert!(stages_auto[0].hidden.contains(&rect_id.0), "на стадии 0 объект должен быть скрыт");
    assert!(stages_auto[1].hidden.is_empty(), "на стадии 1 объект должен появиться");

    let mut p = new_presentation(default_theme());
    p.slides = vec![Arc::new(s_auto)];
    let doc = Document { presentation: p, media: MediaLibrary::default() };
    let tl = plan_movie_timeline(
        &doc,
        &MovieOptions {
            playback: MoviePlayback::SelfPlaying { slide_delay_s: 3.0, build_delay_s: 2.0 },
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        tl.duration_ms, 5_000,
        "обычный авто-Appear должен удерживать build_delay_s (2с) + slide_delay_s (3с)"
    );

    // 2. Ведущая медиа-сборка StartMovie AfterPrevious (без других сборок) не создаёт лишних стадий.
    let mut s_vid = Slide::new(LayoutId("blank".into()));
    s_vid.id = SlideId("s_vid".into());
    let vid_obj = SlideObject::video(
        Frame::new(100.0, 100.0, 640.0, 360.0),
        VideoObject::new(MediaId("m1".into())),
    );
    let vid_id = vid_obj.id.clone();
    s_vid.objects = vec![vid_obj];
    s_vid.builds.push(Build {
        id: BuildId("b_start".into()),
        object: vid_id.clone(),
        phase: BuildPhase::Action,
        effect: BuildEffect::StartMovie,
        trigger: BuildTrigger::AfterPrevious { delay_ms: 0 },
        duration_ms: 0,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    });
    assert!(
        build_stages_for_slide(&s_vid).is_empty(),
        "автозапуск StartMovie без других сборок не должен плодить лишние стадии"
    );

    // 3. Совместно: ведущий StartMovie (AfterPrevious) + обычный Appear (AfterPrevious) на фигуре
    //    дают 2 стадии, при этом скрывается только фигура, а видео видно на обеих стадиях.
    let shape_obj = SlideObject::shape(
        Frame::new(800.0, 100.0, 200.0, 200.0),
        ShapeGeometry::Rectangle,
        Fill::solid(Color::rgb(30, 80, 220)),
    );
    let shape_id = shape_obj.id.clone();
    s_vid.objects.push(shape_obj);
    s_vid.builds.push(Build {
        id: BuildId("b_shape".into()),
        object: shape_id.clone(),
        phase: BuildPhase::In,
        effect: BuildEffect::Appear,
        trigger: BuildTrigger::AfterPrevious { delay_ms: 0 },
        duration_ms: 300,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    });
    let stages_mix = build_stages_for_slide(&s_vid);
    assert_eq!(stages_mix.len(), 2);
    assert!(stages_mix[0].hidden.contains(&shape_id.0));
    assert!(!stages_mix[0].hidden.contains(&vid_id.0));
    assert!(stages_mix[1].hidden.is_empty());
}

#[test]
fn audio_mixer_decodes_only_trimmed_window_and_reports_warnings() {
    // WAV длиной 4с: 0..2с тишина, 2..4с синус 440 Гц.
    let sr = 48_000u32;
    let total_frames = (sr as usize) * 4;
    let data_len = (total_frames * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sr.to_le_bytes());
    wav.extend_from_slice(&(sr * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..total_frames {
        let v: i16 = if i < (sr as usize) * 2 {
            0
        } else {
            let t = i as f32 / sr as f32;
            ((2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.5 * 32767.0) as i16
        };
        wav.extend_from_slice(&v.to_le_bytes());
    }

    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let good_id = media.insert(wav, "audio/wav", None);
    let mut s1 = Slide::new(LayoutId("blank".into()));
    s1.id = SlideId("s1".into());
    let mut aud = AudioObject::new(good_id);
    aud.duration_ms = Some(4_000);
    aud.trim_start_ms = 2_000;
    aud.trim_end_ms = Some(3_000);
    aud.volume = 1.0;
    s1.objects = vec![SlideObject::audio(Frame::new(20.0, 20.0, 48.0, 48.0), aud)];
    p.slides = vec![Arc::new(s1)];

    let doc = Document { presentation: p, media };
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 2.0, build_delay_s: 0.5 },
        ..Default::default()
    };
    let tl = plan_movie_timeline(&doc, &opts).unwrap();
    let plan = MovieMediaPlan::build(&doc, &tl);
    let (mixer, warnings) = MovieAudioMixer::build_with_plan_and_warnings(&doc, &opts, tl.duration_ms, &plan).unwrap();
    assert!(warnings.is_empty(), "не должно быть предупреждений на валидном WAV: {warnings:?}");
    let mixer = mixer.expect("микшер должен быть создан");

    // 0.2..0.8с фильма соответствуют 2.2..2.8с исходника (громкий синус).
    let mut chunk = Vec::new();
    mixer.fill_chunk_i16((0.2 * MOVIE_AUDIO_RATE as f64) as usize, (0.6 * MOVIE_AUDIO_RATE as f64) as usize, &mut chunk);
    let rms_active = (chunk.iter().map(|&v| { let x = v as f64 / 32768.0; x * x }).sum::<f64>() / chunk.len() as f64).sqrt();
    assert!(rms_active > 0.25, "обрезанное окно [2..3с] должно звучать в 0.2..0.8с фильма, RMS={rms_active:.4}");

    // 1.2..1.8с фильма — после конца обрезанного окна (длина 1с) должна быть тишина.
    mixer.fill_chunk_i16((1.2 * MOVIE_AUDIO_RATE as f64) as usize, (0.6 * MOVIE_AUDIO_RATE as f64) as usize, &mut chunk);
    let peak_after = chunk.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
    assert_eq!(peak_after, 0, "после конца обрезанного окна 1с должен наступить ноль");

    // Битый аудиообъект должен порождать предупреждение вместо молчаливого пропуска.
    let mut doc_bad = doc.clone();
    let bad_id = doc_bad.media.insert(b"not-a-valid-audio-file".to_vec(), "audio/wav", None);
    let mut bad_aud = AudioObject::new(bad_id);
    bad_aud.duration_ms = Some(1_000);
    bad_aud.volume = 1.0;
    Arc::make_mut(&mut doc_bad.presentation.slides[0])
        .objects
        .push(SlideObject::audio(Frame::new(80.0, 20.0, 48.0, 48.0), bad_aud));
    let tl_bad = plan_movie_timeline(&doc_bad, &opts).unwrap();
    let plan_bad = MovieMediaPlan::build(&doc_bad, &tl_bad);
    let (_mixer_bad, bad_warnings) =
        MovieAudioMixer::build_with_plan_and_warnings(&doc_bad, &opts, tl_bad.duration_ms, &plan_bad).unwrap();
    assert!(
        bad_warnings.iter().any(|w| w.contains("слайде 1")),
        "битый аудиообъект должен попадать в warnings, получено: {bad_warnings:?}"
    );
}

/// Живой macOS-тест на обратный ход (`LoopBackAndForth`) на видео 1080p:
/// 1 кадр 1920×1080 RGBA занимает ≈8,3 МБ, так что потолок окна 64 МБ вмещает ≈7 кадров (≈230 мс).
/// Проверяем, что обратный проход плавно доходит от зелёной половины обратно до красной
/// через несколько окон и не застывает, а при переходе на следующий слайд декодер освобождается.
#[cfg(target_os = "macos")]
#[test]
fn macos_reverse_window_handles_1080p_back_and_forth() {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_av_foundation::{AVAsset, AVAssetReader, AVAssetReaderTrackOutput, AVMediaTypeVideo, AVURLAsset};
    use objc2_core_media::CMSampleBuffer;
    use objc2_core_video::{
        kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_32BGRA, CVPixelBufferGetBaseAddress,
        CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight, CVPixelBufferGetWidth,
        CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    };
    use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();

    // 1. Генерируем реальное 1080p 30 fps видео длиной 1.5с: 0..0.75с красный, 0.75..1.5с зелёный.
    let src_1080p_path = dir.path().join("src_1080p.mp4");
    {
        let mut p = new_presentation(default_theme());
        let s_red = colored_slide("r", Color::rgb(230, 30, 30), Color::rgb(230, 30, 30));
        let s_grn = colored_slide("g", Color::rgb(30, 210, 40), Color::rgb(30, 210, 40));
        p.slides = vec![Arc::new(s_red), Arc::new(s_grn)];
        let src_doc = Document { presentation: p, media: MediaLibrary::default() };
        let src_opts = MovieOptions {
            playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.75, build_delay_s: 0.5 },
            resolution: MovieResolution::P1080,
            frame_rate: MovieFrameRate::Fps30,
            codec: MovieCodec::H264,
            ..Default::default()
        };
        export_movie_to_path(&src_doc, &fonts, &src_opts, &src_1080p_path).unwrap();
    }
    let src_bytes = std::fs::read(&src_1080p_path).unwrap();

    // 2. Презентация: слайд 1 с 1080p видео (LoopBackAndForth, 1.5с + 1.5с задержки = 3.0с:
    //    0..1.5с вперёд красный→зелёный, 1.5..3.0с назад зелёный→красный) + слайд 2 синий.
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let vid_id = media.insert(src_bytes, "video/mp4", None);

    let mut s1 = Slide::new(LayoutId("blank".into()));
    s1.id = SlideId("s1".into());
    s1.background = Some(Fill::solid(Color::WHITE));
    let mut v1 = VideoObject::new(vid_id);
    v1.duration_ms = Some(1_500);
    v1.repeat = MediaRepeat::LoopBackAndForth;
    s1.objects = vec![SlideObject::video(Frame::new(0.0, 0.0, 1920.0, 1080.0), v1)];

    let s2 = colored_slide("s2", Color::rgb(25, 50, 225), Color::rgb(25, 50, 225));
    p.slides = vec![Arc::new(s1), Arc::new(s2)];
    let doc = Document { presentation: p, media };

    let out_path = dir.path().join("reverse_1080p.m4v");
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 1.5, build_delay_s: 0.5 },
        resolution: MovieResolution::Custom { width: 320, height: 180 },
        frame_rate: MovieFrameRate::Fps24,
        codec: MovieCodec::H264,
        ..Default::default()
    };
    let stats = export_movie_to_path(&doc, &fonts, &opts, &out_path).unwrap();
    assert_eq!(stats.duration_ms, 4_500, "слайд 1 (1.5+1.5с) + слайд 2 (1.5с) = 4.5с");
    assert!(stats.warnings.is_empty(), "не должно быть предупреждений: {:?}", stats.warnings);

    // 3. Декодируем и сверяем цвета на прямом и обратном проходе 1080p + слайд 2.
    let ns_path = NSString::from_str(out_path.to_str().unwrap());
    let url = NSURL::fileURLWithPath(&ns_path);
    let asset_url = unsafe { AVURLAsset::URLAssetWithURL_options(&url, None) };
    let asset: &AVAsset = &asset_url;

    let mut sampled: Vec<(f64, [u8; 3])> = Vec::new();
    unsafe {
        #[allow(deprecated)]
        let v_tracks = asset.tracksWithMediaType(AVMediaTypeVideo.unwrap());
        let reader = AVAssetReader::assetReaderWithAsset_error(asset).unwrap();
        let k_fmt: &NSString = &*(kCVPixelBufferPixelFormatTypeKey as *const _ as *const NSString);
        let v_fmt = NSNumber::new_u32(kCVPixelFormatType_32BGRA);
        let settings: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::from_slices(
            &[k_fmt],
            &[&*(Retained::as_ptr(&v_fmt) as *const AnyObject)],
        );
        let out = AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
            &v_tracks.objectAtIndex(0),
            Some(&settings),
        );
        reader.addOutput(&out);
        assert!(reader.startReading());
        while let Some(sb) = out.copyNextSampleBuffer() {
            let pts = sb.presentation_time_stamp();
            let t_s = pts.value as f64 / pts.timescale.max(1) as f64;
            let ib = CMSampleBuffer::image_buffer(&sb).unwrap();
            CVPixelBufferLockBaseAddress(&ib, CVPixelBufferLockFlags::ReadOnly);
            let w = CVPixelBufferGetWidth(&ib);
            let h = CVPixelBufferGetHeight(&ib);
            let stride = CVPixelBufferGetBytesPerRow(&ib);
            let base = CVPixelBufferGetBaseAddress(&ib) as *const u8;
            let p = base.add((h / 2) * stride + (w / 2) * 4);
            let rgb = [*p.add(2), *p.add(1), *p];
            CVPixelBufferUnlockBaseAddress(&ib, CVPixelBufferLockFlags::ReadOnly);
            sampled.push((t_s, rgb));
        }
        reader.cancelReading();
    }

    let at_time = |target_s: f64| -> [u8; 3] {
        sampled
            .iter()
            .min_by(|a, b| (a.0 - target_s).abs().partial_cmp(&(b.0 - target_s).abs()).unwrap())
            .map(|(_, rgb)| *rgb)
            .unwrap()
    };

    let c_fwd_red = at_time(0.30);
    let c_fwd_grn = at_time(1.15);
    let c_rev_grn = at_time(1.80); // 1.5 + 0.30 -> обратный ход, source ≈ 1.20с (зелёный)
    let c_rev_red = at_time(2.65); // 1.5 + 1.15 -> обратный ход, source ≈ 0.35с (красный!)
    let c_slide2 = at_time(3.60);

    assert!(c_fwd_red[0] > 180 && c_fwd_red[1] < 80, "прямой ход 0.30с должен быть красным: {c_fwd_red:?}");
    assert!(c_fwd_grn[1] > 160 && c_fwd_grn[0] < 80, "прямой ход 1.15с должен быть зелёным: {c_fwd_grn:?}");
    assert!(c_rev_grn[1] > 160 && c_rev_grn[0] < 80, "обратный ход 1.80с (source 1.20с) должен быть зелёным: {c_rev_grn:?}");
    assert!(
        c_rev_red[0] > 180 && c_rev_red[1] < 80,
        "обратный ход 2.65с на 1080p (source 0.35с, через несколько окон 64 МБ) обязан вернуться к красному: {c_rev_red:?}"
    );
    assert!(c_slide2[2] > 180 && c_slide2[0] < 80, "слайд 2 должен быть синим: {c_slide2:?}");
}

#[test]
fn all_20_extended_transitions_render_distinct_geometry_and_clean_endpoints() {
    let w = 160u32;
    let h = 90u32;
    let n = (w * h * 4) as usize;
    let mut from = vec![0u8; n];
    let mut to = vec![0u8; n];
    for px in from.chunks_exact_mut(4) {
        px.copy_from_slice(&[220, 30, 30, 255]); // красный
    }
    for px in to.chunks_exact_mut(4) {
        px.copy_from_slice(&[30, 210, 40, 255]); // зелёный
    }
    let px_at = |buf: &[u8], x: u32, y: u32| -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };

    // 1. Все 20 эффектов корректно отображаются из TransitionEffect, не падают на краях
    //    и совпадают с `from` при t=0 и с `to` при t=1.
    let effects = vec![
        TransitionEffect::Zoom { motion: ZoomMotion::Up, bounce: false },
        TransitionEffect::Zoom { motion: ZoomMotion::Up, bounce: true },
        TransitionEffect::Zoom { motion: ZoomMotion::Down, bounce: false },
        TransitionEffect::Zoom { motion: ZoomMotion::In, bounce: false },
        TransitionEffect::Zoom { motion: ZoomMotion::In, bounce: true },
        TransitionEffect::Zoom { motion: ZoomMotion::Out, bounce: false },
        TransitionEffect::Iris { inward: false },
        TransitionEffect::Iris { inward: true },
        TransitionEffect::FadeAndMove { direction: Direction::Left },
        TransitionEffect::Cube { direction: Direction::Left, bounce: false },
        TransitionEffect::Cube { direction: Direction::Up, bounce: true },
        TransitionEffect::Flip { direction: Direction::Left, bounce: false },
        TransitionEffect::Flip { direction: Direction::Right, bounce: true },
        TransitionEffect::Swing,
        TransitionEffect::Revolve { direction: RevolveCorner::TopLeft },
        TransitionEffect::Revolve { direction: RevolveCorner::BottomRight },
        TransitionEffect::Fall,
        TransitionEffect::Drop,
        TransitionEffect::Twirl,
        TransitionEffect::Switch,
        TransitionEffect::Swap,
        TransitionEffect::Clothesline { direction: Direction::Left },
        TransitionEffect::Droplet,
        TransitionEffect::Confetti { gravity: false },
        TransitionEffect::Confetti { gravity: true },
        TransitionEffect::Grid { direction: Direction::Right },
        TransitionEffect::Blinds { direction: Direction::Left },
        TransitionEffect::Blinds { direction: Direction::Down },
        TransitionEffect::Twist { direction: Direction::Right, tilt: 3.3 },
        TransitionEffect::Doors,
        TransitionEffect::PageFlip { direction: Direction::Left },
    ];

    let mut out = vec![0u8; n];
    for eff in &effects {
        let blend = TransitionBlend::from_effect(eff);
        assert_ne!(blend, TransitionBlend::Dissolve, "{eff:?} не должен откатываться к Dissolve");

        // Крайние и промежуточные значения прогресса не вызывают паник.
        for &t in &[-0.25f32, 0.0, 0.25, 0.5, 0.75, 1.0, 1.25] {
            blend_frames(&from, &to, w, h, blend, t, &mut out);
        }

        // t = 0 → центр должен быть красным (`from`).
        blend_frames(&from, &to, w, h, blend, 0.0, &mut out);
        let c0 = px_at(&out, w / 2, h / 2);
        assert!(c0[0] > 180 && c0[1] < 80, "{eff:?} при t=0 центр должен быть красным: {c0:?}");

        // t = 1 → центр должен быть зелёным (`to`).
        blend_frames(&from, &to, w, h, blend, 1.0, &mut out);
        let c1 = px_at(&out, w / 2, h / 2);
        assert!(c1[1] > 170 && c1[0] < 80, "{eff:?} при t=1 центр должен быть зелёным: {c1:?}");
    }

    // 2. Геометрические проверки на ключевых переходах (доказываем, что это не равномерный Dissolve):
    // Zoom Up: при t=0.35 центр уже зелёный (масштаб < 0.6), угол ещё красный.
    blend_frames(&from, &to, w, h, TransitionBlend::Zoom { motion: ZoomMotion::Up, bounce: false }, 0.35, &mut out);
    assert!(px_at(&out, w / 2, h / 2)[1] > 80, "Zoom Up: центр должен зеленеть");
    assert!(px_at(&out, 4, 4)[0] > 200 && px_at(&out, 4, 4)[1] < 40, "Zoom Up: угол должен оставаться красным");

    // Zoom Down: при t=0.65 центр ещё красный, угол уже зелёный.
    blend_frames(&from, &to, w, h, TransitionBlend::Zoom { motion: ZoomMotion::Down, bounce: false }, 0.65, &mut out);
    assert!(px_at(&out, w / 2, h / 2)[0] > 80, "Zoom Down: центр ещё хранит красный слайд");
    assert!(px_at(&out, 4, 4)[1] > 190 && px_at(&out, 4, 4)[0] < 50, "Zoom Down: угол уже зелёный");

    // Iris outward / inward при t=0.5.
    blend_frames(&from, &to, w, h, TransitionBlend::Iris { inward: false }, 0.5, &mut out);
    assert!(px_at(&out, w / 2, h / 2)[1] > 190 && px_at(&out, 2, 2)[0] > 200, "Iris наружу: центр зелёный, угол красный");
    blend_frames(&from, &to, w, h, TransitionBlend::Iris { inward: true }, 0.5, &mut out);
    assert!(px_at(&out, w / 2, h / 2)[0] > 200 && px_at(&out, 2, 2)[1] > 190, "Iris внутрь: центр красный, угол зелёный");

    // Cube Left при t=0.5: слева виден красный слайд, справа — зелёный.
    blend_frames(&from, &to, w, h, TransitionBlend::Cube { direction: Direction::Left, bounce: false }, 0.5, &mut out);
    assert!(px_at(&out, w / 4, h / 2)[0] > 180, "Cube Left: левая грань красная");
    assert!(px_at(&out, w * 3 / 4, h / 2)[1] > 170, "Cube Left: правая грань зелёная");

    // Doors при t=0.36 (створки открыты на ~40°): по центру виден зелёный слайд, по краям — притемнённые красные створки.
    blend_frames(&from, &to, w, h, TransitionBlend::Doors, 0.36, &mut out);
    let d_mid = px_at(&out, w / 2, h / 2);
    let d_edge = px_at(&out, 6, h / 2);
    assert!(d_mid[1] > d_mid[0] + 30, "Doors: в центре виден новый зелёный слайд: {d_mid:?}");
    assert!(d_edge[0] > d_edge[1] + 30, "Doors: у левого края ещё видна красная створка: {d_edge:?}");

    // Drop при t=0.30: верхняя полоса уже зелёная, нижняя ещё красная.
    blend_frames(&from, &to, w, h, TransitionBlend::Drop, 0.30, &mut out);
    assert!(px_at(&out, w / 2, 5)[1] > 180 && px_at(&out, w / 2, h - 5)[0] > 180, "Drop: сверху падает зелёный");

    // PageFlip Left при t=0.72: нижний правый угол уже зелёный, верхний левый ещё красный.
    blend_frames(&from, &to, w, h, TransitionBlend::PageFlip { direction: Direction::Left }, 0.72, &mut out);
    assert!(px_at(&out, w - 4, h - 4)[1] > 180, "PageFlip Left: правый нижний угол открыл зелёный");
    assert!(px_at(&out, 4, 4)[0] > 180, "PageFlip Left: левый верхний угол ещё красный");

    // Twist Right при t=0.45: левый край уже перевернулся (зелёный), правый ещё не успел (красный).
    blend_frames(&from, &to, w, h, TransitionBlend::Twist { direction: Direction::Right, tilt: 3.3 }, 0.45, &mut out);
    assert!(px_at(&out, 6, h / 2)[1] > px_at(&out, 6, h / 2)[0], "Twist Right: левый край уже зелёный");
    assert!(px_at(&out, w - 6, h / 2)[0] > px_at(&out, w - 6, h / 2)[1], "Twist Right: правый край ещё красный");

    // Grid Right при t=0.35 (K101): в центре уменьшенный красный слайд, вокруг чёрный шов, за ним пустая клетка стены.
    blend_frames(&from, &to, w, h, TransitionBlend::Grid { direction: Direction::Right, bg: [220, 30, 30] }, 0.35, &mut out);
    let g_corner = px_at(&out, 2, 2);
    assert!(g_corner[0] > 180 && g_corner[1] < 60, "Grid: по углам пустая клетка фона from: {g_corner:?}");
    let g_seam = px_at(&out, w / 2, ((0.5 - 0.669 * 0.5) * h as f32) as u32 - 1);
    assert!(g_seam[0] < 25 && g_seam[1] < 25 && g_seam[2] < 25, "Grid: между клетками чёрный шов: {g_seam:?}");
    assert!(px_at(&out, w / 2, h / 2)[0] > 180, "Grid: в центре уменьшенный красный слайд");
}

#[cfg(target_os = "macos")]
#[test]
fn macos_movie_export_renders_extended_transitions_end_to_end() {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_av_foundation::{AVAsset, AVAssetReader, AVAssetReaderTrackOutput, AVMediaTypeVideo, AVURLAsset};
    use objc2_core_media::CMSampleBuffer;
    use objc2_core_video::{
        kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_32BGRA, CVPixelBufferGetBaseAddress,
        CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight, CVPixelBufferGetWidth,
        CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    };
    use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();
    let mut p = new_presentation(default_theme());

    let mut s1 = colored_slide("s1", Color::rgb(220, 30, 30), Color::rgb(220, 30, 30));
    s1.transition = Some(Transition {
        effect: TransitionEffect::Zoom { motion: ZoomMotion::Up, bounce: true },
        duration_ms: 1_000,
        trigger: TransitionTrigger::OnClick,
    });
    let mut s2 = colored_slide("s2", Color::rgb(30, 210, 40), Color::rgb(30, 210, 40));
    s2.transition = Some(Transition {
        effect: TransitionEffect::Cube { direction: Direction::Left, bounce: true },
        duration_ms: 1_000,
        trigger: TransitionTrigger::OnClick,
    });
    let mut s3 = colored_slide("s3", Color::rgb(30, 60, 225), Color::rgb(30, 60, 225));
    s3.transition = Some(Transition {
        effect: TransitionEffect::Doors,
        duration_ms: 1_000,
        trigger: TransitionTrigger::OnClick,
    });
    let s4 = colored_slide("s4", Color::rgb(240, 200, 20), Color::rgb(240, 200, 20));
    p.slides = vec![Arc::new(s1), Arc::new(s2), Arc::new(s3), Arc::new(s4)];

    let doc = Document { presentation: p, media: MediaLibrary::default() };
    let out_path = dir.path().join("transitions_e2e.m4v");
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.5, build_delay_s: 0.5 },
        resolution: MovieResolution::Custom { width: 320, height: 180 },
        frame_rate: MovieFrameRate::Fps24,
        codec: MovieCodec::H264,
        ..Default::default()
    };
    let stats = export_movie_to_path(&doc, &fonts, &opts, &out_path).unwrap();
    // 4 слайда × 0.5с + 3 перехода × 1.0с = 5.0с.
    assert_eq!(stats.duration_ms, 5_000);
    assert!(stats.warnings.is_empty());

    let ns_path = NSString::from_str(out_path.to_str().unwrap());
    let url = NSURL::fileURLWithPath(&ns_path);
    let asset_url = unsafe { AVURLAsset::URLAssetWithURL_options(&url, None) };
    let asset: &AVAsset = &asset_url;

    let mut frames: Vec<(f64, [u8; 3], [u8; 3], [u8; 3], [u8; 3])> = Vec::new();
    unsafe {
        #[allow(deprecated)]
        let v_tracks = asset.tracksWithMediaType(AVMediaTypeVideo.unwrap());
        let reader = AVAssetReader::assetReaderWithAsset_error(asset).unwrap();
        let k_fmt: &NSString = &*(kCVPixelBufferPixelFormatTypeKey as *const _ as *const NSString);
        let v_fmt = NSNumber::new_u32(kCVPixelFormatType_32BGRA);
        let settings: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::from_slices(
            &[k_fmt],
            &[&*(Retained::as_ptr(&v_fmt) as *const AnyObject)],
        );
        let out = AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
            &v_tracks.objectAtIndex(0),
            Some(&settings),
        );
        reader.addOutput(&out);
        assert!(reader.startReading());
        while let Some(sb) = out.copyNextSampleBuffer() {
            let pts = sb.presentation_time_stamp();
            let t_s = pts.value as f64 / pts.timescale.max(1) as f64;
            let ib = CMSampleBuffer::image_buffer(&sb).unwrap();
            CVPixelBufferLockBaseAddress(&ib, CVPixelBufferLockFlags::ReadOnly);
            let w = CVPixelBufferGetWidth(&ib);
            let h = CVPixelBufferGetHeight(&ib);
            let stride = CVPixelBufferGetBytesPerRow(&ib);
            let base = CVPixelBufferGetBaseAddress(&ib) as *const u8;
            let rgb = |x: usize, y: usize| -> [u8; 3] {
                let p = base.add(y * stride + x * 4);
                [*p.add(2), *p.add(1), *p]
            };
            frames.push((t_s, rgb(12, h / 2), rgb(w / 4, h / 2), rgb(w / 2, h / 2), rgb(w * 3 / 4, h / 2)));
            CVPixelBufferUnlockBaseAddress(&ib, CVPixelBufferLockFlags::ReadOnly);
        }
        reader.cancelReading();
    }

    let at = |t: f64| {
        frames
            .iter()
            .min_by(|a, b| (a.0 - t).abs().partial_cmp(&(b.0 - t).abs()).unwrap())
            .unwrap()
    };

    // Переход 1 (Zoom Up bounce: 0.5..1.5с): в 0.72с (t≈0.22) центр зелёный/смешанный, левый край ещё красный.
    let (_, z_edge, _, z_mid, _) = at(0.72);
    assert!(z_edge[0] > 180 && z_edge[1] < 80, "Zoom Up 0.72с: левый край ещё красный: {z_edge:?}");
    assert!(z_mid[1] > 70, "Zoom Up 0.72с: в центре растёт зелёный слайд: {z_mid:?}");

    // Переход 2 (Cube Left bounce: 2.0..3.0с): в 2.35с (t≈0.35, turned≈50°) слева зелёная грань, справа синяя.
    let (_, _, c_left, _, c_right) = at(2.35);
    assert!(c_left[1] > c_left[2] + 50, "Cube Left 2.35с: слева уходит зелёная грань: {c_left:?}");
    assert!(c_right[2] > c_right[1] + 50, "Cube Left 2.35с: справа поворачивается синяя грань: {c_right:?}");

    // Переход 3 (Doors: 3.5..4.5с): в 3.86с (t≈0.36, створки ~40°) в центре проступает жёлтый слайд, у края ещё синяя створка.
    let (_, d_edge, _, d_mid, _) = at(3.86);
    assert!(d_edge[2] > d_edge[0] + 40, "Doors 3.86с: у левого края ещё синяя створка: {d_edge:?}");
    assert!(d_mid[0] > d_mid[2] + 30 && d_mid[1] > d_mid[2] + 20, "Doors 3.86с: в центре жёлтый слайд: {d_mid:?}");
}

#[test]
fn magic_move_renders_object_motion_unmatched_fade_and_text_units() {
    let fonts = FontLibrary::bundled_only();
    let mut p = new_presentation(default_theme());

    let mk_rect = |id: &str, x: f64, y: f64, w: f64, h: f64, color: Color| -> SlideObject {
        let mut obj = SlideObject::shape(Frame::new(x, y, w, h), ShapeGeometry::Rectangle, Fill::solid(color));
        obj.id = ObjectId(id.into());
        obj
    };
    let mk_text = |id: &str, x: f64, y: f64, w: f64, h: f64, txt: &str, color: Color| -> SlideObject {
        let mut content = TextContent::new(TextRole::Body, txt);
        content.body.paragraphs[0].runs[0].style.font_size = Some(96.0);
        content.body.paragraphs[0].runs[0].style.color = Some(color);
        content.body.paragraphs[0].runs[0].style.bold = Some(true);
        let mut obj = SlideObject::text(Frame::new(x, y, w, h), content);
        obj.id = ObjectId(id.into());
        obj
    };
    let blank = |id: &str, bg: Color| -> Slide {
        let mut s = Slide::new(LayoutId("blank".into()));
        s.id = SlideId(id.into());
        s.background = Some(Fill::solid(bg));
        s
    };

    // Слайд 1 → Слайд 2: общий синий прямоугольник едет слева направо по центру по высоте,
    // красный (unmatched old) сверху слева, зелёный (unmatched new) сверху справа.
    let mut s1 = blank("mm1", Color::rgb(16, 16, 24));
    s1.objects = vec![
        mk_rect("mover", 100.0, 440.0, 260.0, 200.0, Color::rgb(30, 120, 245)),
        mk_rect("old-only", 160.0, 80.0, 240.0, 160.0, Color::rgb(230, 35, 35)),
    ];
    s1.transition = Some(Transition {
        effect: TransitionEffect::MagicMove { fade_unmatched: true, matching: TextUnit::Object },
        duration_ms: 1_000,
        trigger: TransitionTrigger::OnClick,
    });

    let mut s2 = blank("mm2", Color::rgb(16, 16, 24));
    s2.objects = vec![
        mk_rect("mover", 1560.0, 440.0, 260.0, 200.0, Color::rgb(30, 120, 245)),
        mk_rect("new-only", 1500.0, 80.0, 240.0, 160.0, Color::rgb(30, 210, 70)),
    ];

    // Слайд 3 → Слайд 4: сопоставление по символам ("LISTEN" сверху слева → "SILENT" снизу справа).
    let mut s3 = blank("mm3", Color::rgb(12, 12, 20));
    s3.objects = vec![mk_text("t-from", 120.0, 140.0, 800.0, 180.0, "LISTEN", Color::WHITE)];
    s3.transition = Some(Transition {
        effect: TransitionEffect::MagicMove { fade_unmatched: true, matching: TextUnit::Character },
        duration_ms: 1_000,
        trigger: TransitionTrigger::OnClick,
    });

    let mut s4 = blank("mm4", Color::rgb(12, 12, 20));
    s4.objects = vec![mk_text("t-to", 960.0, 760.0, 800.0, 180.0, "SILENT", Color::rgb(100, 220, 255))];

    p.slides = vec![Arc::new(s1), Arc::new(s2), Arc::new(s3), Arc::new(s4)];
    let doc = Document { presentation: p, media: MediaLibrary::default() };
    let opts = MovieOptions::default();
    let tl = plan_movie_timeline(&doc, &opts).unwrap();
    let (w, h) = (320u32, 180u32);
    let mut cache = SceneFrameCache::new(&doc, &fonts, &tl, w, h, false).unwrap();
    let mut buf = Vec::new();
    let px = |buf: &[u8], x_frac: f32, y_frac: f32| -> [u8; 3] {
        let x = ((w as f32 * x_frac) as usize).min(w as usize - 1);
        let y = ((h as f32 * y_frac) as usize).min(h as usize - 1);
        let i = (y * w as usize + x) * 4;
        [buf[i], buf[i + 1], buf[i + 2]]
    };

    let k1 = SceneKey { slide_index: 0, stage_index: None };
    let k2 = SceneKey { slide_index: 1, stage_index: None };

    // При t=0.50 (ease-in-out Keynote 14.5 → p=0.50) синий прямоугольник ровно в середине слайда,
    // красный уже погас (>1/3), а зелёный ещё скрыт (<2/3).
    cache.render_magic_move_frame(k1, k2, true, TextUnit::Object, 0.50, &mut buf).unwrap();
    let mid_50 = px(&buf, 0.50, 0.50);
    let left_50 = px(&buf, 0.12, 0.50);
    let old_50 = px(&buf, 0.15, 0.15);
    let new_50 = px(&buf, 0.85, 0.15);
    assert!(mid_50[2] > 180 && mid_50[0] < 80, "MagicMove t=0.50: синий объект должен быть в середине: {mid_50:?}");
    assert!(left_50[2] < 60, "MagicMove t=0.50: слева объект уже уехал: {left_50:?}");
    assert!(old_50[0] < 50, "MagicMove fade=true t=0.50: старый красный объект уже погас (>1/3): {old_50:?}");
    assert!(new_50[1] < 50, "MagicMove fade=true t=0.50: новый зелёный ещё не появился (<2/3): {new_50:?}");

    // При t=0.10 старый красный ещё виден (~82%), при t=0.90 новый зелёный уже виден (~82%).
    cache.render_magic_move_frame(k1, k2, true, TextUnit::Object, 0.10, &mut buf).unwrap();
    assert!(px(&buf, 0.15, 0.15)[0] > 140, "MagicMove fade=true t=0.10: старый красный ещё виден");
    cache.render_magic_move_frame(k1, k2, true, TextUnit::Object, 0.90, &mut buf).unwrap();
    let new_90 = px(&buf, 0.85, 0.15);
    assert!(new_90[1] > 140, "MagicMove fade=true t=0.90: новый зелёный должен быть виден: {new_90:?}");

    // При fade_unmatched=false: старый исчезает сразу (t=0.05), новый не виден до конца (t=0.90).
    cache.render_magic_move_frame(k1, k2, false, TextUnit::Object, 0.05, &mut buf).unwrap();
    assert!(px(&buf, 0.15, 0.15)[0] < 50, "fade=false: старый исчезает сразу");
    cache.render_magic_move_frame(k1, k2, false, TextUnit::Object, 0.90, &mut buf).unwrap();
    assert!(px(&buf, 0.85, 0.15)[1] < 50, "fade=false: новый скрыт до конца");

    // Сопоставление по словам и символам: при t=0.50 (p=0.50) буквы/слова летят через середину экрана!
    let k3 = SceneKey { slide_index: 2, stage_index: None };
    let k4 = SceneKey { slide_index: 3, stage_index: None };
    cache.render_magic_move_frame(k3, k4, true, TextUnit::Character, 0.50, &mut buf).unwrap();
    let count_mid_bright = |buf: &[u8]| -> usize {
        let mut n = 0usize;
        for y in (h as usize / 3)..(h as usize * 2 / 3) {
            for x in (w as usize / 4)..(w as usize * 3 / 4) {
                let i = (y * w as usize + x) * 4;
                if buf[i] > 120 || buf[i + 1] > 120 || buf[i + 2] > 120 {
                    n += 1;
                }
            }
        }
        n
    };
    let bright_char = count_mid_bright(&buf);
    assert!(
        bright_char > 30,
        "MagicMove Character: при t=0.50 буквы LISTEN→SILENT должны пролетать через среднюю полосу (bright={bright_char})"
    );
    // В режиме Word у разных слов "LISTEN" и "SILENT" нет совпадения → при t=0.50 середина пуста!
    cache.render_magic_move_frame(k3, k4, true, TextUnit::Word, 0.50, &mut buf).unwrap();
    let bright_word_unmatched = count_mid_bright(&buf);
    assert!(
        bright_word_unmatched < 10,
        "MagicMove Word: разные слова LISTEN/SILENT не должны лететь посимвольно (bright={bright_word_unmatched})"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn macos_movie_export_renders_magic_move_end_to_end() {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_av_foundation::{AVAsset, AVAssetReader, AVAssetReaderTrackOutput, AVMediaTypeVideo, AVURLAsset};
    use objc2_core_media::CMSampleBuffer;
    use objc2_core_video::{
        kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_32BGRA, CVPixelBufferGetBaseAddress,
        CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight, CVPixelBufferGetWidth,
        CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    };
    use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();
    let mut p = new_presentation(default_theme());

    let mk_rect = |id: &str, x: f64, y: f64, color: Color| -> SlideObject {
        let mut obj = SlideObject::shape(Frame::new(x, y, 260.0, 200.0), ShapeGeometry::Rectangle, Fill::solid(color));
        obj.id = ObjectId(id.into());
        obj
    };

    let mut s1 = Slide::new(LayoutId("blank".into()));
    s1.id = SlideId("m1".into());
    s1.background = Some(Fill::solid(Color::rgb(18, 18, 26)));
    s1.objects = vec![mk_rect("box", 100.0, 440.0, Color::rgb(35, 130, 245))];
    s1.transition = Some(Transition {
        effect: TransitionEffect::MagicMove { fade_unmatched: true, matching: TextUnit::Object },
        duration_ms: 1_000,
        trigger: TransitionTrigger::OnClick,
    });

    let mut s2 = Slide::new(LayoutId("blank".into()));
    s2.id = SlideId("m2".into());
    s2.background = Some(Fill::solid(Color::rgb(18, 18, 26)));
    s2.objects = vec![mk_rect("box", 1560.0, 440.0, Color::rgb(35, 130, 245))];

    p.slides = vec![Arc::new(s1), Arc::new(s2)];
    let doc = Document { presentation: p, media: MediaLibrary::default() };
    let out_path = dir.path().join("magic_move_e2e.m4v");
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.5, build_delay_s: 0.5 },
        resolution: MovieResolution::Custom { width: 320, height: 180 },
        frame_rate: MovieFrameRate::Fps24,
        codec: MovieCodec::H264,
        ..Default::default()
    };
    let stats = export_movie_to_path(&doc, &fonts, &opts, &out_path).unwrap();
    assert_eq!(stats.duration_ms, 2_000);
    assert!(stats.warnings.is_empty());

    let ns_path = NSString::from_str(out_path.to_str().unwrap());
    let url = NSURL::fileURLWithPath(&ns_path);
    let asset_url = unsafe { AVURLAsset::URLAssetWithURL_options(&url, None) };
    let asset: &AVAsset = &asset_url;

    let mut frames: Vec<(f64, [u8; 3], [u8; 3])> = Vec::new();
    unsafe {
        #[allow(deprecated)]
        let v_tracks = asset.tracksWithMediaType(AVMediaTypeVideo.unwrap());
        let reader = AVAssetReader::assetReaderWithAsset_error(asset).unwrap();
        let k_fmt: &NSString = &*(kCVPixelBufferPixelFormatTypeKey as *const _ as *const NSString);
        let v_fmt = NSNumber::new_u32(kCVPixelFormatType_32BGRA);
        let settings: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::from_slices(
            &[k_fmt],
            &[&*(Retained::as_ptr(&v_fmt) as *const AnyObject)],
        );
        let out = AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
            &v_tracks.objectAtIndex(0),
            Some(&settings),
        );
        reader.addOutput(&out);
        assert!(reader.startReading());
        while let Some(sb) = out.copyNextSampleBuffer() {
            let pts = sb.presentation_time_stamp();
            let t_s = pts.value as f64 / pts.timescale.max(1) as f64;
            let ib = CMSampleBuffer::image_buffer(&sb).unwrap();
            CVPixelBufferLockBaseAddress(&ib, CVPixelBufferLockFlags::ReadOnly);
            let w = CVPixelBufferGetWidth(&ib);
            let h = CVPixelBufferGetHeight(&ib);
            let stride = CVPixelBufferGetBytesPerRow(&ib);
            let base = CVPixelBufferGetBaseAddress(&ib) as *const u8;
            let rgb = |x: usize, y: usize| -> [u8; 3] {
                let p = base.add(y * stride + x * 4);
                [*p.add(2), *p.add(1), *p]
            };
            frames.push((t_s, rgb(w / 10, h / 2), rgb(w / 2, h / 2)));
            CVPixelBufferUnlockBaseAddress(&ib, CVPixelBufferLockFlags::ReadOnly);
        }
        reader.cancelReading();
    }

    let at = |t: f64| {
        frames
            .iter()
            .min_by(|a, b| (a.0 - t).abs().partial_cmp(&(b.0 - t).abs()).unwrap())
            .unwrap()
    };

    // На 0.25с объект слева; на 1.00с (t=0.50 перехода 0.5..1.5с, ease-in-out = 0.50) объект едет через центр!
    let (_, hold_left, hold_mid) = at(0.25);
    assert!(hold_left[2] > 180, "на 0.25с синий объект должен быть слева: {hold_left:?}");
    assert!(hold_mid[2] < 60, "на 0.25с центр должен быть тёмным: {hold_mid:?}");

    let (_, mm_left, mm_mid) = at(1.00);
    assert!(mm_mid[2] > 170, "в 1.00с (Magic Move t=0.50) синий объект должен проезжать через центр: {mm_mid:?}");
    assert!(mm_left[2] < 60, "в 1.00с слева объект уже уехал: {mm_left:?}");
}

/// Замер производительности Magic Move «По словам» на 4K (3840×2160), 30 кадров, ~300 слов.
#[test]
#[ignore]
fn bench_magic_move_4k_300_words() {
    use std::time::Instant;

    let fonts = FontLibrary::bundled_only();
    let mut p = new_presentation(default_theme());

    let vocab = [
        "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa",
        "lambda", "mu", "nu", "xi", "omicron", "pi", "rho", "sigma", "tau", "upsilon",
        "phi", "chi", "psi", "omega", "vector", "motion", "frame", "render", "slide", "movie",
    ];
    let mut words1 = Vec::with_capacity(300);
    for i in 0..300 {
        words1.push(format!("{}{}", vocab[i % vocab.len()], i / vocab.len()));
    }
    let mut words2 = words1.clone();
    // Перемешиваем половину слов и меняем часть на новые, чтобы слова активно летели.
    words2.rotate_left(120);
    for i in (0..300).step_by(5) {
        words2[i] = format!("new{i}");
    }

    let mk_text = |id: &str, words: &[String], color: Color| -> SlideObject {
        let mut content = TextContent::new(TextRole::Body, &words.join(" "));
        content.body.paragraphs[0].runs[0].style.font_size = Some(28.0);
        content.body.paragraphs[0].runs[0].style.color = Some(color);
        let mut obj = SlideObject::text(Frame::new(80.0, 60.0, 1760.0, 960.0), content);
        obj.id = ObjectId(id.into());
        obj
    };

    let mut s1 = Slide::new(LayoutId("blank".into()));
    s1.id = SlideId("b1".into());
    s1.background = Some(Fill::solid(Color::rgb(16, 20, 32)));
    s1.objects = vec![mk_text("w-from", &words1, Color::WHITE)];
    s1.transition = Some(Transition {
        effect: TransitionEffect::MagicMove { fade_unmatched: true, matching: TextUnit::Word },
        duration_ms: 1_000,
        trigger: TransitionTrigger::OnClick,
    });

    let mut s2 = Slide::new(LayoutId("blank".into()));
    s2.id = SlideId("b2".into());
    s2.background = Some(Fill::solid(Color::rgb(24, 18, 36)));
    s2.objects = vec![mk_text("w-to", &words2, Color::rgb(255, 220, 120))];

    p.slides = vec![Arc::new(s1), Arc::new(s2)];
    let doc = Document { presentation: p, media: MediaLibrary::default() };
    let tl = plan_movie_timeline(&doc, &MovieOptions::default()).unwrap();
    let (w, h) = (3840u32, 2160u32);
    let mut cache = SceneFrameCache::new(&doc, &fonts, &tl, w, h, false).unwrap();
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let k1 = SceneKey { slide_index: 0, stage_index: None };
    let k2 = SceneKey { slide_index: 1, stage_index: None };

    // Первый кадр (включает подготовку MagicMovePlan).
    let t0 = Instant::now();
    cache.render_magic_move_frame(k1, k2, true, TextUnit::Word, 1.0 / 30.0, &mut buf).unwrap();
    let first_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 28 промежуточных кадров (t = 2/30 .. 29/30) — чистый рендер кадра на 4K при 30 fps.
    let t1 = Instant::now();
    for f in 2..=29 {
        let prog = f as f32 / 30.0;
        cache.render_magic_move_frame(k1, k2, true, TextUnit::Word, prog, &mut buf).unwrap();
    }
    let total_28_ms = t1.elapsed().as_secs_f64() * 1000.0;
    let avg_frame_ms = total_28_ms / 28.0;
    eprintln!(
        "[BENCH 4K MagicMove 300 words] first_with_prepare={first_ms:.1} ms, avg_frame={avg_frame_ms:.1} ms ({:.2} s for 30 frames)",
        (first_ms + total_28_ms) / 1000.0
    );
    assert!(buf.len() == (w * h * 4) as usize);
}

#[test]
fn all_4_k108_transitions_render_distinct_geometry_and_clean_endpoints() {
    let (w, h) = (160u32, 90u32);
    let mut from = vec![0u8; (w * h * 4) as usize];
    let mut to = vec![0u8; (w * h * 4) as usize];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let i = (y * w as usize + x) * 4;
            from[i..i + 4].copy_from_slice(&[215, 45 + (x as u8 / 3), 45, 255]);
            to[i..i + 4].copy_from_slice(&[35 + (x as u8 / 2), 110 + (y as u8 / 2), 235, 255]);
        }
    }

    let cases: &[(&str, TransitionEffect)] = &[
        ("Reflection Left", TransitionEffect::Reflection { direction: Direction::Left }),
        ("Reflection Right", TransitionEffect::Reflection { direction: Direction::Right }),
        ("RevolvingDoor Left Bounce", TransitionEffect::RevolvingDoor { direction: Direction::Left, bounce: true }),
        ("RevolvingDoor Right Calm", TransitionEffect::RevolvingDoor { direction: Direction::Right, bounce: false }),
        ("Swoosh Left", TransitionEffect::Swoosh { direction: SwooshFrom::Left }),
        ("Swoosh Right", TransitionEffect::Swoosh { direction: SwooshFrom::Right }),
        ("Swoosh Center", TransitionEffect::Swoosh { direction: SwooshFrom::Center }),
        ("Flop Down", TransitionEffect::Flop { direction: Direction::Down }),
        ("Flop Up", TransitionEffect::Flop { direction: Direction::Up }),
        ("Flop Left", TransitionEffect::Flop { direction: Direction::Left }),
        ("Flop Right", TransitionEffect::Flop { direction: Direction::Right }),
        ("Mosaic Left", TransitionEffect::Mosaic { direction: Direction::Left }),
        ("Mosaic Right", TransitionEffect::Mosaic { direction: Direction::Right }),
        ("Mosaic Down", TransitionEffect::Mosaic { direction: Direction::Down }),
        ("Mosaic Up", TransitionEffect::Mosaic { direction: Direction::Up }),
        ("ColorPlanes Right", TransitionEffect::ColorPlanes { direction: Direction::Right }),
        ("ColorPlanes Left", TransitionEffect::ColorPlanes { direction: Direction::Left }),
        ("ColorPlanes Down", TransitionEffect::ColorPlanes { direction: Direction::Down }),
        ("ColorPlanes Up", TransitionEffect::ColorPlanes { direction: Direction::Up }),
    ];

    let mut dissolve_mid = vec![0u8; from.len()];
    blend_frames(&from, &to, w, h, TransitionBlend::Dissolve, 0.5, &mut dissolve_mid);

    let mut out = vec![0u8; from.len()];
    for (name, eff) in cases {
        let blend = TransitionBlend::from_effect(eff);
        assert_ne!(blend, TransitionBlend::Dissolve, "{name}: должен маппиться в свой переход, а не Dissolve");

        blend_frames(&from, &to, w, h, blend, 0.0, &mut out);
        assert_eq!(out, from, "{name}: при t=0.0 кадр должен совпадать с from");

        blend_frames(&from, &to, w, h, blend, 1.0, &mut out);
        assert_eq!(out, to, "{name}: при t=1.0 кадр должен совпадать с to");

        blend_frames(&from, &to, w, h, blend, 0.5, &mut out);
        let diff_vs_dissolve: u64 = out
            .iter()
            .zip(dissolve_mid.iter())
            .map(|(a, b)| (*a as i32 - *b as i32).unsigned_abs() as u64)
            .sum();
        assert!(
            diff_vs_dissolve > 50_000,
            "{name}: при t=0.5 кадр должен отличаться от Dissolve (diff={diff_vs_dissolve})"
        );
    }

    // Проверяем, что bounce=true и bounce=false у RevolvingDoor различаются на t=0.57 (пик отскока 79° vs 70.6°).
    let mut b_on = vec![0u8; from.len()];
    let mut b_off = vec![0u8; from.len()];
    blend_frames(&from, &to, w, h, TransitionBlend::RevolvingDoor { direction: Direction::Left, bounce: true }, 0.57, &mut b_on);
    blend_frames(&from, &to, w, h, TransitionBlend::RevolvingDoor { direction: Direction::Left, bounce: false }, 0.57, &mut b_off);
    assert_ne!(b_on, b_off, "RevolvingDoor bounce=true и bounce=false должны отличаться на t=0.57");
}

#[cfg(target_os = "macos")]
#[test]
fn macos_movie_export_renders_k108_transitions_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();
    let mut p = new_presentation(default_theme());

    let colors = [
        Color::rgb(235, 240, 248),
        Color::rgb(35, 110, 225),
        Color::rgb(235, 145, 30),
        Color::rgb(30, 175, 110),
        Color::rgb(130, 60, 215),
    ];
    let transitions = [
        Some(Transition { effect: TransitionEffect::Swoosh { direction: SwooshFrom::Left }, duration_ms: 1_000, trigger: TransitionTrigger::OnClick }),
        Some(Transition { effect: TransitionEffect::Reflection { direction: Direction::Left }, duration_ms: 1_500, trigger: TransitionTrigger::OnClick }),
        Some(Transition { effect: TransitionEffect::RevolvingDoor { direction: Direction::Left, bounce: true }, duration_ms: 2_000, trigger: TransitionTrigger::OnClick }),
        Some(Transition { effect: TransitionEffect::Flop { direction: Direction::Down }, duration_ms: 1_000, trigger: TransitionTrigger::OnClick }),
        None,
    ];
    p.slides = (0..5)
        .map(|i| {
            let mut s = colored_slide(&format!("k108_{i}"), colors[i], Color::WHITE);
            s.transition = transitions[i].clone();
            Arc::new(s)
        })
        .collect();

    let doc = Document { presentation: p, media: MediaLibrary::default() };
    let out_path = dir.path().join("k108_e2e.m4v");
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.5, build_delay_s: 0.5 },
        resolution: MovieResolution::Custom { width: 320, height: 180 },
        frame_rate: MovieFrameRate::Fps24,
        codec: MovieCodec::H264,
        ..Default::default()
    };
    let stats = export_movie_to_path(&doc, &fonts, &opts, &out_path).unwrap();
    // 5 слайдов * 0.5с + (1.0 + 1.5 + 2.0 + 1.0)с = 8.0с
    assert_eq!(stats.duration_ms, 8_000);
    assert!(stats.warnings.is_empty());
    assert!(std::fs::metadata(&out_path).unwrap().len() > 20_000);
}

/// Проверка тайминга первого изменённого кадра в выгруженном H.264-фильме (.m4v и .mp4)
/// против эталонного фильма Keynote 14.5 (`kn_movie.mov`, 30 fps, переход 0,5 с):
/// на `t_start` (`f30 = 1,000 с`) — ещё чистый слайд `from` (`progress = 0`),
/// на `t_start + 1/30 с` (`f31 = 1,033 с`) — уже первый изменённый кадр (`progress = 1/15`),
/// середина (`f37`/`f38`) — ровно в `1,250 с`, конец (`f45 = 1,500 с`) — чистый слайд `to`.
/// Сдвига кодировщика (`+0,067 с` от B-frames / `elst`) нет.
#[cfg(target_os = "macos")]
#[test]
fn macos_movie_export_transition_starts_on_exact_first_frame() {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_av_foundation::{AVAsset, AVAssetReader, AVAssetReaderTrackOutput, AVMediaTypeVideo, AVURLAsset};
    use objc2_core_media::CMSampleBuffer;
    use objc2_core_video::{
        kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_32BGRA, CVPixelBufferGetBaseAddress,
        CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight, CVPixelBufferGetWidth,
        CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    };
    use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();
    let mut p = new_presentation(default_theme());

    let mut s1 = colored_slide("s1", Color::WHITE, Color::WHITE);
    s1.transition = Some(Transition {
        effect: TransitionEffect::Wipe { direction: Direction::Right },
        duration_ms: 500,
        trigger: TransitionTrigger::OnClick,
    });
    let s2 = colored_slide("s2", Color::BLACK, Color::BLACK);
    p.slides = vec![Arc::new(s1), Arc::new(s2)];
    let doc = Document { presentation: p, media: MediaLibrary::default() };

    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 1.0, build_delay_s: 1.0 },
        resolution: MovieResolution::Custom { width: 640, height: 360 },
        frame_rate: MovieFrameRate::Fps30,
        codec: MovieCodec::H264,
        ..Default::default()
    };

    for ext in ["m4v", "mp4"] {
        let out_path = dir.path().join(format!("timing.{ext}"));
        let stats = export_movie_to_path(&doc, &fonts, &opts, &out_path).unwrap();
        assert_eq!(stats.duration_ms, 2_500);
        assert_eq!(stats.frame_count, 75);

        let ns_path = NSString::from_str(out_path.to_str().unwrap());
        let url = NSURL::fileURLWithPath(&ns_path);
        let asset_url = unsafe { AVURLAsset::URLAssetWithURL_options(&url, None) };
        let asset: &AVAsset = &asset_url;

        // (pts_s, left_edge x=2, mid x=320, right_edge x=w-3)
        let mut frames: Vec<(f64, u8, u8, u8)> = Vec::new();
        unsafe {
            #[allow(deprecated)]
            let v_tracks = asset.tracksWithMediaType(AVMediaTypeVideo.unwrap());
            let reader = AVAssetReader::assetReaderWithAsset_error(asset).unwrap();
            let k_fmt: &NSString = &*(kCVPixelBufferPixelFormatTypeKey as *const _ as *const NSString);
            let v_fmt = NSNumber::new_u32(kCVPixelFormatType_32BGRA);
            let settings: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::from_slices(
                &[k_fmt],
                &[&*(Retained::as_ptr(&v_fmt) as *const AnyObject)],
            );
            let out = AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
                &v_tracks.objectAtIndex(0),
                Some(&settings),
            );
            reader.addOutput(&out);
            assert!(reader.startReading());
            while let Some(sb) = out.copyNextSampleBuffer() {
                let pts = sb.presentation_time_stamp();
                let t_s = pts.value as f64 / pts.timescale.max(1) as f64;
                let ib = CMSampleBuffer::image_buffer(&sb).unwrap();
                CVPixelBufferLockBaseAddress(&ib, CVPixelBufferLockFlags::ReadOnly);
                let w = CVPixelBufferGetWidth(&ib);
                let h = CVPixelBufferGetHeight(&ib);
                let stride = CVPixelBufferGetBytesPerRow(&ib);
                let base = CVPixelBufferGetBaseAddress(&ib) as *const u8;
                let luma = |x: usize| -> u8 {
                    let p = base.add((h / 2) * stride + x * 4);
                    ((*p as u16 + *p.add(1) as u16 + *p.add(2) as u16) / 3) as u8
                };
                frames.push((t_s, luma(2), luma(w / 2), luma(w - 3)));
                CVPixelBufferUnlockBaseAddress(&ib, CVPixelBufferLockFlags::ReadOnly);
            }
            reader.cancelReading();
        }

        assert_eq!(frames.len(), 75, "{ext}: ожидалось 75 кадров (2,5 с при 30 fps)");
        assert!(frames[0].0.abs() < 1e-4, "{ext}: первый кадр должен начинаться в 0,000 с, получено {}", frames[0].0);
        assert!((frames[30].0 - 1.0).abs() < 1e-4, "{ext}: кадр 30 должен быть на 1,000 с, получено {}", frames[30].0);
        assert!((frames[31].0 - 31.0 / 30.0).abs() < 1e-4, "{ext}: кадр 31 должен быть на 1,0333 с, получено {}", frames[31].0);

        // f29 (0,967 с) и f30 (1,000 с, p=0): ещё полностью белый слайд 1.
        assert!(frames[29].1 > 235 && frames[30].1 > 235, "{ext}: f29/f30 ещё слайд 1: {:?} {:?}", frames[29], frames[30]);
        // f31 (1,033 с, p=1/15, cut_x≈8 px): ПЕРВЫЙ изменённый кадр — левый край уже чёрный, центр ещё белый.
        assert!(frames[31].1 < 45 && frames[31].2 > 235, "{ext}: f31 (t=1,033 с) должен быть первым изменённым кадром без сдвига кодировщика: {:?}", frames[31]);
        // Середина (1,250 с между f37=1,233 с и f38=1,267 с): центр переключается ровно между f37 и f38.
        assert!(frames[37].2 > 235 && frames[38].2 < 45, "{ext}: середина Wipe должна проходить между f37 и f38: {:?} {:?}", frames[37], frames[38]);
        // f44 (1,467 с, p=14/15): правый край ещё белый; f45 (1,500 с): уже полностью чёрный слайд 2.
        assert!(frames[44].3 > 200, "{ext}: f44 (1,467 с) — последний кадр перехода, правый край ещё белый: {:?}", frames[44]);
        assert!(frames[45].1 < 20 && frames[45].2 < 20 && frames[45].3 < 20, "{ext}: f45 (1,500 с) должен быть чистым слайдом 2: {:?}", frames[45]);
    }
}

/// «Сетка» в фильме должна брать цвет пустых клеток 3×3 из фона модели слайда
/// (как `cost.background` в показе `stage.ts`), а не из угловых пикселей растра:
/// если углы слайда закрыты картинкой другого цвета, пустые клетки всё равно цвета фона слайда.
#[test]
fn grid_empty_cells_use_slide_background_even_when_corners_are_covered() {
    let fonts = FontLibrary::bundled_only();
    let (w, h) = (320u32, 180u32);

    // Делаем 4×4 PNG красного цвета, который закроет все 4 угла (весь холст) слайда 1.
    let mut red_png = Vec::new();
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([224, 32, 32, 255]));
    img.write_to(&mut std::io::Cursor::new(&mut red_png), image::ImageFormat::Png).unwrap();

    let render_at_32 = |doc: &Document| -> Vec<u8> {
        let opts = MovieOptions {
            playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.5, build_delay_s: 0.5 },
            ..Default::default()
        };
        let tl = plan_movie_timeline(doc, &opts).unwrap();
        let tr_seg = tl
            .segments
            .iter()
            .find(|s| matches!(s.kind, SegmentKind::Transition { .. }))
            .expect("ожидался сегмент перехода Grid");
        let SegmentKind::Transition { from, to, effect } = tr_seg.kind else { unreachable!() };
        let mut cache = SceneFrameCache::new(doc, &fonts, &tl, w, h, false).unwrap();
        let from_rgba = cache.get_rgba(from).unwrap();
        let to_rgba = cache.get_rgba(to).unwrap();
        let mut out = vec![0u8; (w * h * 4) as usize];
        blend_frames(&from_rgba, &to_rgba, w, h, effect, 0.32, &mut out);
        out
    };
    let px = |buf: &[u8], x: u32, y: u32| -> [u8; 3] {
        let i = ((y * w + x) * 4) as usize;
        [buf[i], buf[i + 1], buf[i + 2]]
    };

    // Кейс 1: у слайда синий сплошной фон (32, 96, 192), но все углы закрыты красной картинкой.
    let mut media = MediaLibrary::default();
    let red_id = media.insert(red_png.clone(), "image/png", None);
    let mut p = new_presentation(default_theme());
    let mut s1 = Slide::new(LayoutId("blank".into()));
    s1.id = SlideId("s1".into());
    s1.background = Some(Fill::solid(Color::rgb(32, 96, 192)));
    s1.objects = vec![SlideObject::image(Frame::new(0.0, 0.0, 1920.0, 1080.0), red_id.clone())];
    s1.transition = Some(Transition {
        effect: TransitionEffect::Grid { direction: Direction::Right },
        duration_ms: 2_000,
        trigger: TransitionTrigger::OnClick,
    });
    let s2 = colored_slide("s2", Color::WHITE, Color::WHITE);
    p.slides = vec![Arc::new(s1), Arc::new(s2)];
    let doc1 = Document { presentation: p, media: media.clone() };
    let out1 = render_at_32(&doc1);

    // В центре — красная картинка на слайде 1; в пустых клетках стены — синий фон слайда!
    let center = px(&out1, w / 2, h / 2);
    assert!(center[0] > 200 && center[2] < 60, "в центре красная картинка: {center:?}");
    for (name, (x, y)) in [("right_cell", (305, h / 2)), ("top_cell", (w / 2, 8)), ("corner", (15, 8))] {
        let c = px(&out1, x, y);
        assert!(
            (c[0] as i32 - 32).abs() <= 2 && (c[1] as i32 - 96).abs() <= 2 && (c[2] as i32 - 192).abs() <= 2,
            "пустая клетка {name} должна брать синий фон слайда (32,96,192), а не красную картинку в углах: {c:?}"
        );
    }

    // Кейс 2: slide.background = None → фон наследуется из theme.background (зелёный), углы снова закрыты красной картинкой.
    let mut theme = default_theme();
    theme.background = Fill::solid(Color::rgb(24, 150, 72));
    for lay in &mut theme.layouts {
        lay.background = None;
    }
    let mut p2 = new_presentation(theme);
    let mut s1_t = Slide::new(LayoutId("blank".into()));
    s1_t.id = SlideId("s1".into());
    s1_t.background = None;
    s1_t.objects = vec![SlideObject::image(Frame::new(0.0, 0.0, 1920.0, 1080.0), red_id.clone())];
    s1_t.transition = Some(Transition {
        effect: TransitionEffect::Grid { direction: Direction::Right },
        duration_ms: 2_000,
        trigger: TransitionTrigger::OnClick,
    });
    p2.slides = vec![Arc::new(s1_t), Arc::new(colored_slide("s2", Color::WHITE, Color::WHITE))];
    let doc2 = Document { presentation: p2, media: media.clone() };
    let out2 = render_at_32(&doc2);
    let c2 = px(&out2, 305, h / 2);
    assert!(
        (c2[0] as i32 - 24).abs() <= 2 && (c2[1] as i32 - 150).abs() <= 2 && (c2[2] as i32 - 72).abs() <= 2,
        "при slide.background=None пустая клетка должна наследовать theme.background (24,150,72): {c2:?}"
    );

    // Кейс 3: градиентный (несплошной) фон слайда → как в `stage.ts`/`gridFrames`, дефолтный белый (255,255,255).
    let mut p3 = new_presentation(default_theme());
    let mut s1_g = Slide::new(LayoutId("blank".into()));
    s1_g.id = SlideId("s1".into());
    s1_g.background = Some(Fill::LinearGradient {
        angle: 90.0,
        stops: vec![
            GradientStop { offset: 0.0, color: Color::rgb(10, 20, 30), midpoint: None },
            GradientStop { offset: 1.0, color: Color::rgb(80, 90, 100), midpoint: None },
        ],
    });
    s1_g.objects = vec![SlideObject::image(Frame::new(0.0, 0.0, 1920.0, 1080.0), red_id)];
    s1_g.transition = Some(Transition {
        effect: TransitionEffect::Grid { direction: Direction::Right },
        duration_ms: 2_000,
        trigger: TransitionTrigger::OnClick,
    });
    p3.slides = vec![Arc::new(s1_g), Arc::new(colored_slide("s2", Color::WHITE, Color::WHITE))];
    let doc3 = Document { presentation: p3, media };
    let out3 = render_at_32(&doc3);
    let c3 = px(&out3, 305, h / 2);
    assert!(c3[0] > 250 && c3[1] > 250 && c3[2] > 250, "при градиентном фоне пустые клетки — белые (как в показе): {c3:?}");
}

/// Отражение (`reflection`) у встроенного видео в фильме должно показывать перевёрнутый живой
/// кадр видео с плавным затуханием к 40 % высоты, а не застывший постер-кадр.
#[test]
fn scene_frame_cache_renders_live_video_reflection_not_static_poster() {
    let fonts = FontLibrary::bundled_only();
    let (w, h) = (320u32, 180u32);

    // Синий постер-кадр (30, 60, 220) — если отражение статичное, под видео окажется синий цвет.
    let mut blue_png = Vec::new();
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([30, 60, 220, 255]));
    img.write_to(&mut std::io::Cursor::new(&mut blue_png), image::ImageFormat::Png).unwrap();

    let mut media = MediaLibrary::default();
    let poster_id = media.insert(blue_png, "image/png", None);
    let vid_id = media.insert(vec![0u8; 64], "video/mp4", None);

    let mut v = VideoObject::new(vid_id.clone());
    v.poster = Some(poster_id);
    v.duration_ms = Some(2_000);
    v.volume = 0.0;
    // Видео 640×360 по центру сверху (y=180..540 на 1920×1080 → в 320×180 это x=107..213, y=30..90; отражение y=90..114).
    let mut v_obj = SlideObject::video(Frame::new(640.0, 180.0, 640.0, 360.0), v);
    v_obj.reflection = Some(Reflection { opacity: 0.65 });
    let v_id = v_obj.id.clone();

    let mut p = new_presentation(default_theme());
    let mut s1 = Slide::new(LayoutId("blank".into()));
    s1.id = SlideId("s1".into());
    s1.background = Some(Fill::solid(Color::WHITE));
    s1.objects = vec![v_obj];
    s1.builds.push(Build {
        id: BuildId("b_start".into()),
        object: v_id,
        phase: BuildPhase::In,
        effect: BuildEffect::StartMovie,
        trigger: BuildTrigger::AfterPrevious { delay_ms: 0 },
        duration_ms: 0,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    });
    p.slides = vec![Arc::new(s1)];

    let doc = Document { presentation: p, media };
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.5, build_delay_s: 0.5 },
        ..Default::default()
    };
    let tl = plan_movie_timeline(&doc, &opts).unwrap();
    let plan = MovieMediaPlan::build(&doc, &tl);
    let mut cache = SceneFrameCache::new(&doc, &fonts, &tl, w, h, false).unwrap();

    // Двухцветные живые кадры 16×16:
    // - при source_ms < 1000: верх красный (230, 30, 30), низ зелёный (20, 220, 40)
    // - при source_ms >= 1000: верх красный (230, 30, 30), низ фиолетовый (210, 30, 210)
    let make_split = |top: [u8; 4], bot: [u8; 4]| -> DecodedVideoFrame {
        let mut rgba = Vec::with_capacity(16 * 16 * 4);
        for y in 0..16 {
            let c = if y < 8 { top } else { bot };
            for _ in 0..16 {
                rgba.extend_from_slice(&c);
            }
        }
        DecodedVideoFrame { width: 16, height: 16, rgba }
    };
    struct TwoStepVideo {
        early: DecodedVideoFrame,
        late: DecodedVideoFrame,
    }
    impl VideoFrameSource for TwoStepVideo {
        fn duration_ms(&self, _: &MediaId) -> Option<u64> {
            Some(2_000)
        }
        fn frame_at(&mut self, _: &MediaId, source_ms: f64) -> Option<&DecodedVideoFrame> {
            Some(if source_ms < 1000.0 { &self.early } else { &self.late })
        }
    }
    let mut src = TwoStepVideo {
        early: make_split([230, 30, 30, 255], [20, 220, 40, 255]),
        late: make_split([230, 30, 30, 255], [210, 30, 210, 255]),
    };

    let px = |buf: &[u8], x: u32, y: u32| -> [u8; 3] {
        let i = ((y * w + x) * 4) as usize;
        [buf[i], buf[i + 1], buf[i + 2]]
    };

    let key = SceneKey { slide_index: 0, stage_index: None };
    let mut out_early = Vec::new();
    cache.render_frame_with_videos(key, 400.0, &plan, &mut src, &mut out_early).unwrap();

    // Внутри видео (x=160): верх (y=45) красный, низ (y=75) зелёный.
    let v_top = px(&out_early, 160, 45);
    let v_bot = px(&out_early, 160, 75);
    assert!(v_top[0] > 200 && v_top[1] < 60, "верх видео должен быть красным: {v_top:?}");
    assert!(v_bot[1] > 190 && v_bot[0] < 60, "низ видео должен быть зелёным: {v_bot:?}");

    // Сразу под нижним краем (y=93, верх отражения): должен отражаться ЗЕЛЁНЫЙ низ живого кадра (НЕ синий постер!).
    let refl_near = px(&out_early, 160, 93);
    assert!(
        refl_near[1] > refl_near[0] + 40 && refl_near[1] > refl_near[2] + 40,
        "вверху отражения должен быть живой зелёный кадр, а не синий постер: {refl_near:?}"
    );
    // Ниже (y=100, середина отражения): всё ещё зеленоватый, но светлее (затухает к белому фону).
    let refl_mid = px(&out_early, 160, 100);
    assert!(refl_mid[1] > refl_mid[0] + 10 && refl_mid[0] > refl_near[0] + 20, "отражение должно плавно затухать вниз: near={refl_near:?} mid={refl_mid:?}");
    // Ниже области отражения (y=120 > 90+20=110): чистый белый фон.
    let below_refl = px(&out_early, 160, 120);
    assert!(below_refl[0] > 250 && below_refl[1] > 250 && below_refl[2] > 250, "ниже 40 % высоты отражения — чистый белый фон: {below_refl:?}");

    // На t = 1400 мс живой кадр поменял низ на фиолетовый (210, 30, 210) → отражение должно стать фиолетовым!
    let mut out_late = Vec::new();
    cache.render_frame_with_videos(key, 1400.0, &plan, &mut src, &mut out_late).unwrap();
    let refl_late = px(&out_late, 160, 93);
    assert!(
        refl_late[0] > refl_late[1] + 40 && refl_late[2] > refl_late[1] + 40,
        "отражение должно обновляться вместе с живым кадром видео (фиолетовый на 1,4 с): {refl_late:?}"
    );
}

/// Повёрнутое и отражённое по вертикали (`flip_vertical`) видео с `reflection`:
/// в отражении должна отображаться именно нижняя (после `flip_vertical`) часть живого кадра,
/// повёрнутая под тем же углом и плавно затухающая вдоль локальной оси Y.
#[test]
fn scene_frame_cache_renders_rotated_flipped_live_video_reflection() {
    let fonts = FontLibrary::bundled_only();
    let (w, h) = (320u32, 180u32);

    let mut blue_png = Vec::new();
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([30, 60, 220, 255]));
    img.write_to(&mut std::io::Cursor::new(&mut blue_png), image::ImageFormat::Png).unwrap();

    let mut media = MediaLibrary::default();
    let poster_id = media.insert(blue_png, "image/png", None);
    let vid_id = media.insert(vec![0u8; 64], "video/mp4", None);

    let mut v = VideoObject::new(vid_id.clone());
    v.poster = Some(poster_id);
    v.duration_ms = Some(2_000);
    v.volume = 0.0;
    // Центр видео на слайде 1920×1080: (960, 360), размер 480×360, поворот 20° и flip_vertical.
    let mut frame = Frame::new(720.0, 180.0, 480.0, 360.0);
    frame.rotation = 20.0;
    let mut v_obj = SlideObject::video(frame, v);
    v_obj.flip_vertical = true;
    v_obj.reflection = Some(Reflection { opacity: 0.7 });
    let v_id = v_obj.id.clone();

    let mut p = new_presentation(default_theme());
    let mut s1 = Slide::new(LayoutId("blank".into()));
    s1.id = SlideId("s1".into());
    s1.background = Some(Fill::solid(Color::WHITE));
    s1.objects = vec![v_obj];
    s1.builds.push(Build {
        id: BuildId("b_start".into()),
        object: v_id,
        phase: BuildPhase::In,
        effect: BuildEffect::StartMovie,
        trigger: BuildTrigger::AfterPrevious { delay_ms: 0 },
        duration_ms: 0,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    });
    p.slides = vec![Arc::new(s1)];

    let doc = Document { presentation: p, media };
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.5, build_delay_s: 0.5 },
        ..Default::default()
    };
    let tl = plan_movie_timeline(&doc, &opts).unwrap();
    let plan = MovieMediaPlan::build(&doc, &tl);
    let mut cache = SceneFrameCache::new(&doc, &fonts, &tl, w, h, false).unwrap();

    // Верх исходного кадра — КРАСНЫЙ (230, 30, 30), низ — ЖЁЛТЫЙ (230, 220, 20).
    // После `flip_vertical` внизу видео оказывается КРАСНЫЙ → именно КРАСНЫЙ должен отражаться под видео!
    let mut rgba = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16 {
        let c = if y < 8 { [230u8, 30, 30, 255] } else { [230, 220, 20, 255] };
        for _ in 0..16 {
            rgba.extend_from_slice(&c);
        }
    }
    struct OneFrame(DecodedVideoFrame);
    impl VideoFrameSource for OneFrame {
        fn duration_ms(&self, _: &MediaId) -> Option<u64> { Some(2_000) }
        fn frame_at(&mut self, _: &MediaId, _: f64) -> Option<&DecodedVideoFrame> { Some(&self.0) }
    }
    let mut src = OneFrame(DecodedVideoFrame { width: 16, height: 16, rgba });
    let mut out = Vec::new();
    cache
        .render_frame_with_videos(SceneKey { slide_index: 0, stage_index: None }, 300.0, &plan, &mut src, &mut out)
        .unwrap();

    // У повёрнутого на +20° видео [720, 180, 480, 360] (центр 960, 360) отражение лежит
    // горизонтально («полом») под самой нижней вершиной (правый нижний угол ≈ 1124, 611).
    let px = |sx: f64, sy: f64| -> [u8; 3] {
        let px_x = (sx / 6.0).round() as u32;
        let px_y = (sy / 6.0).round() as u32;
        let i = ((px_y * w + px_x) * 4) as usize;
        [out[i], out[i + 1], out[i + 2]]
    };

    // Сразу под нижней вершиной (1124, 642): отражается КРАСНЫЙ (перевёрнутый верх после flip_vertical).
    let refl_near = px(1120.0, 642.0);
    assert!(
        refl_near[0] > refl_near[1] + 40 && refl_near[0] > refl_near[2] + 40,
        "под нижней вершиной повёрнутого flip_vertical видео должен отражаться красный, а не постер/жёлтый: {refl_near:?}"
    );
    // Под приподнятым левым нижним углом (673, 447 → на y=486): чисто белый фон (горизонтальный пол!).
    let under_raised = px(700.0, 492.0);
    assert!(
        under_raised[0] > 250 && under_raised[1] > 250 && under_raised[2] > 250,
        "под приподнятым углом повёрнутого видео отражения быть не должно (горизонтальный пол): {under_raised:?}"
    );
    // Ниже потолка 120 pt (611 + 135 = 746): чистый белый фон.
    let refl_far = px(1120.0, 748.0);
    assert!(
        refl_far[0] > 250 && refl_far[1] > 250 && refl_far[2] > 250,
        "ниже потолка 120 pt повёрнутого отражения — чистый белый фон: {refl_far:?}"
    );
}

/// Во время перехода «Волшебный сдвиг» встроенное видео (и его отражение) должно оставаться
/// живым — без отката к статичному постеру — как при обычном переносе (`same`), так и при
/// смене вида (`crossfade`) и для входящего видео на целевом слайде.
#[test]
fn magic_move_renders_live_video_and_reflection_mid_transition() {
    let fonts = FontLibrary::bundled_only();
    let (w, h) = (320u32, 180u32);

    let mut blue_png = Vec::new();
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([30, 60, 220, 255]));
    img.write_to(&mut std::io::Cursor::new(&mut blue_png), image::ImageFormat::Png).unwrap();

    let mut media = MediaLibrary::default();
    let poster_id = media.insert(blue_png, "image/png", None);
    let vid1_media = media.insert(vec![1u8; 64], "video/mp4", None);
    let vid2_media = media.insert(vec![2u8; 64], "video/mp4", None);

    let make_video = |m: &MediaId, poster: &MediaId, play_across: bool| -> VideoObject {
        let mut v = VideoObject::new(m.clone());
        v.poster = Some(poster.clone());
        v.duration_ms = Some(1_000);
        v.repeat = MediaRepeat::Loop;
        v.volume = 0.0;
        v.play_across_slides = play_across;
        v
    };

    // Слайд 1: видео `vid1` слева (x=120..600, y=180..450) с отражением, переход MagicMove 1.0 с.
    let mut v1_from = SlideObject::video(
        Frame::new(120.0, 180.0, 480.0, 270.0),
        make_video(&vid1_media, &poster_id, true),
    );
    v1_from.reflection = Some(Reflection { opacity: 0.6 });
    let v1_id = v1_from.id.clone();

    // Слайд 2: то же `vid1` справа (x=1080..1560, y=180..450) с тем же отражением + новое входящее `vid2` внизу слева.
    let mut v1_to = v1_from.clone();
    v1_to.frame = Frame::new(1080.0, 180.0, 480.0, 270.0);
    let v2_to = SlideObject::video(
        Frame::new(120.0, 660.0, 360.0, 240.0),
        make_video(&vid2_media, &poster_id, false),
    );

    let mut p = new_presentation(default_theme());
    let mut s1 = Slide::new(LayoutId("blank".into()));
    s1.id = SlideId("s1".into());
    s1.background = Some(Fill::solid(Color::WHITE));
    s1.objects = vec![v1_from];
    s1.transition = Some(Transition {
        effect: TransitionEffect::MagicMove {
            matching: TextUnit::Object,
            fade_unmatched: true,
        },
        duration_ms: 1_000,
        trigger: TransitionTrigger::OnClick,
    });
    s1.builds.push(Build {
        id: BuildId("b_start_1".into()),
        object: v1_id.clone(),
        phase: BuildPhase::In,
        effect: BuildEffect::StartMovie,
        trigger: BuildTrigger::AfterPrevious { delay_ms: 0 },
        duration_ms: 0,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    });

    let mut s2 = Slide::new(LayoutId("blank".into()));
    s2.id = SlideId("s2".into());
    s2.background = Some(Fill::solid(Color::WHITE));
    s2.objects = vec![v1_to, v2_to];
    p.slides = vec![Arc::new(s1), Arc::new(s2)];

    let doc = Document { presentation: p, media: media.clone() };
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 1.0, build_delay_s: 0.5 },
        ..Default::default()
    };
    let tl = plan_movie_timeline(&doc, &opts).unwrap();
    let plan = MovieMediaPlan::build(&doc, &tl);
    let mut cache = SceneFrameCache::new(&doc, &fonts, &tl, w, h, false).unwrap();

    // Находим сегмент перехода MagicMove, чтобы взять точное `time_ms` его середины и 75%.
    let mm_seg = tl
        .segments
        .iter()
        .find(|s| matches!(s.kind, SegmentKind::Transition { .. }))
        .expect("сегмент перехода MagicMove должен существовать");
    let t_start = mm_seg.start_ms as f64;
    let t_end = mm_seg.end_ms as f64;
    let t_mid = (t_start + t_end) * 0.5;
    let t_late = t_start + (t_end - t_start) * 0.75;

    let make_solid = |c: [u8; 4]| DecodedVideoFrame {
        width: 8,
        height: 8,
        rgba: c.repeat(64),
    };
    struct TwoVideos {
        m1: MediaId,
        m1_early: DecodedVideoFrame,
        m1_late: DecodedVideoFrame,
        m2_frame: DecodedVideoFrame,
        split_ms: f64,
    }
    impl VideoFrameSource for TwoVideos {
        fn duration_ms(&self, _: &MediaId) -> Option<u64> { Some(1_000) }
        fn frame_at(&mut self, media: &MediaId, source_ms: f64) -> Option<&DecodedVideoFrame> {
            if *media == self.m1 {
                Some(if source_ms < self.split_ms { &self.m1_early } else { &self.m1_late })
            } else {
                Some(&self.m2_frame)
            }
        }
    }
    let mut src = TwoVideos {
        m1: vid1_media.clone(),
        m1_early: make_solid([20, 215, 40, 255]),   // зелёный при source_ms < 650 (50% перехода)
        m1_late: make_solid([240, 120, 20, 255]),   // оранжевый при source_ms >= 650 (75% перехода)
        m2_frame: make_solid([190, 30, 210, 255]),  // фиолетовый для входящего vid2
        split_ms: 650.0,
    };

    let px = |buf: &[u8], x: u32, y: u32| -> [u8; 3] {
        let i = ((y * w + x) * 4) as usize;
        [buf[i], buf[i + 1], buf[i + 2]]
    };

    let k_from = SceneKey { slide_index: 0, stage_index: None };
    let k_to = SceneKey { slide_index: 1, stage_index: None };
    let mut buf = Vec::new();

    // 1) Середина перехода (progress = 0.5): vid1 едет в центре x≈600..1080 → в 320×180 центр x=140, y=52; отражение y=78.
    cache
        .render_magic_move_frame_with_videos(k_from, k_to, true, TextUnit::Object, 0.5, t_mid, &plan, &mut src, &mut buf)
        .unwrap();
    let mid_vid = px(&buf, 140, 52);
    let mid_refl = px(&buf, 140, 78);
    assert!(
        mid_vid[1] > 180 && mid_vid[2] < 80,
        "в середине Magic Move видео должно быть живым зелёным, а не синим постером: {mid_vid:?}"
    );
    assert!(
        mid_refl[1] > mid_refl[0] + 30 && mid_refl[1] > mid_refl[2] + 30,
        "в середине Magic Move отражение видео должно быть живым зелёным, а не синим постером: {mid_refl:?}"
    );

    // 2) На 75% перехода видео уже сменило кадр на оранжевый, и входящее `vid2` (x=50, y=130) проявляется фиолетовым.
    cache
        .render_magic_move_frame_with_videos(k_from, k_to, true, TextUnit::Object, 0.75, t_late, &plan, &mut src, &mut buf)
        .unwrap();
    // При ease(0.75)≈0.84, x ≈ 120 + 0.84*960 = 926 → центр видео ~1166 → 1166/6 ≈ 194.
    let late_vid = px(&buf, 194, 52);
    let late_refl = px(&buf, 194, 78);
    let incoming_vid = px(&buf, 50, 130);
    assert!(
        late_vid[0] > 200 && late_vid[2] < 80,
        "по ходу Magic Move кадр видео должен продолжать меняться (оранжевый на 75%): {late_vid:?}"
    );
    assert!(
        late_refl[0] > late_refl[2] + 40,
        "отражение видео в Magic Move тоже должно обновляться (оранжевое на 75%): {late_refl:?}"
    );
    assert!(
        incoming_vid[0] > incoming_vid[1] + 20 && incoming_vid[2] > incoming_vid[1] + 20,
        "входящее на целевом слайде видео в Magic Move должно быть живым фиолетовым, не синим постером: {incoming_vid:?}"
    );

    // 3) Crossfade (`same == false`): тот же ObjectId, но меняется размер и прозрачность (1.0 -> 0.5).
    // Сквозь полупрозрачный кроссфейд НЕ должен просвечивать синий постер.
    let mut cf_from = SlideObject::video(
        Frame::new(640.0, 240.0, 480.0, 360.0),
        make_video(&vid1_media, &poster_id, true),
    );
    cf_from.opacity = 1.0;
    let cf_id = cf_from.id.clone();
    let mut cf_to = cf_from.clone();
    cf_to.frame = Frame::new(560.0, 200.0, 640.0, 480.0);
    cf_to.opacity = 0.5;

    let mut p2 = new_presentation(default_theme());
    let mut cs1 = Slide::new(LayoutId("blank".into()));
    cs1.id = SlideId("cs1".into());
    cs1.background = Some(Fill::solid(Color::WHITE));
    cs1.objects = vec![cf_from];
    cs1.transition = Some(Transition {
        effect: TransitionEffect::MagicMove {
            matching: TextUnit::Object,
            fade_unmatched: true,
        },
        duration_ms: 1_000,
        trigger: TransitionTrigger::OnClick,
    });
    cs1.builds.push(Build {
        id: BuildId("b_cf".into()),
        object: cf_id,
        phase: BuildPhase::In,
        effect: BuildEffect::StartMovie,
        trigger: BuildTrigger::AfterPrevious { delay_ms: 0 },
        duration_ms: 0,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    });
    let mut cs2 = Slide::new(LayoutId("blank".into()));
    cs2.id = SlideId("cs2".into());
    cs2.background = Some(Fill::solid(Color::WHITE));
    cs2.objects = vec![cf_to];
    p2.slides = vec![Arc::new(cs1), Arc::new(cs2)];

    let doc2 = Document { presentation: p2, media };
    let tl2 = plan_movie_timeline(&doc2, &opts).unwrap();
    let plan2 = MovieMediaPlan::build(&doc2, &tl2);
    let mut cache2 = SceneFrameCache::new(&doc2, &fonts, &tl2, w, h, false).unwrap();
    let seg2 = tl2.segments.iter().find(|s| matches!(s.kind, SegmentKind::Transition { .. })).unwrap();
    let mid2 = (seg2.start_ms + seg2.end_ms) as f64 * 0.5;
    cache2
        .render_magic_move_frame_with_videos(k_from, k_to, true, TextUnit::Object, 0.5, mid2, &plan2, &mut src, &mut buf)
        .unwrap();
    // Центр видео ~ (880, 430) → в 320×180 это (147, 72).
    let cf_px = px(&buf, 147, 72);
    assert!(
        cf_px[1] > cf_px[2] + 60 && cf_px[1] > cf_px[0] + 60,
        "при crossfade Magic Move центр видео должен быть живым зелёным без просвечивания синего постера: {cf_px:?}"
    );
}

/// Сквозной macOS-экспорт `.m4v` с встроенным видео, отражением (`reflection`) и переходом
/// «Волшебный сдвиг»: и на удержании слайда, и в середине перехода живое видео и его отражение
/// показывают реальный кадр ролика, а не синий постер.
#[cfg(target_os = "macos")]
#[test]
fn macos_movie_export_renders_live_video_reflection_and_magic_move() {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_av_foundation::{AVAsset, AVAssetReader, AVAssetReaderTrackOutput, AVMediaTypeVideo, AVURLAsset};
    use objc2_core_media::CMSampleBuffer;
    use objc2_core_video::{
        kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_32BGRA, CVPixelBufferGetBaseAddress,
        CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight, CVPixelBufferGetWidth,
        CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    };
    use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();

    // 1. Генерируем 2-секундный H.264 видеоролик: 0..1 с красный (230, 30, 30), 1..2 с зелёный (30, 210, 40).
    let src_vid_path = dir.path().join("src_clip.mp4");
    {
        let mut p = new_presentation(default_theme());
        let s_red = colored_slide("r", Color::rgb(230, 30, 30), Color::rgb(230, 30, 30));
        let s_grn = colored_slide("g", Color::rgb(30, 210, 40), Color::rgb(30, 210, 40));
        p.slides = vec![Arc::new(s_red), Arc::new(s_grn)];
        let src_doc = Document { presentation: p, media: MediaLibrary::default() };
        let src_opts = MovieOptions {
            playback: MoviePlayback::SelfPlaying { slide_delay_s: 1.0, build_delay_s: 0.5 },
            resolution: MovieResolution::Custom { width: 160, height: 90 },
            frame_rate: MovieFrameRate::Fps15,
            codec: MovieCodec::H264,
            ..Default::default()
        };
        export_movie_to_path(&src_doc, &fonts, &src_opts, &src_vid_path).unwrap();
    }
    let src_vid_bytes = std::fs::read(&src_vid_path).unwrap();

    // Синий постер (30, 60, 220): любое падение обратно на постер сразу видно по синему каналу.
    let mut blue_png = Vec::new();
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([30, 60, 220, 255]));
    img.write_to(&mut std::io::Cursor::new(&mut blue_png), image::ImageFormat::Png).unwrap();

    let mut media = MediaLibrary::default();
    let poster_id = media.insert(blue_png, "image/png", None);
    let vid_id = media.insert(src_vid_bytes, "video/mp4", None);

    // 2. Слайд 1: видео слева (x=120..600, y=180..450) с отражением, переход MagicMove 1.0 с →
    //    Слайд 2: то же видео справа (x=1080..1560, y=180..450) с тем же отражением.
    //    `duration_ms = 1000` (удержание слайда 1 = 1.0 с, переход MagicMove = 1.0..2.0 с,
    //    так что на 0.4 с ролик красный, а в середине перехода на 1.5 с — зелёный!).
    let mut v = VideoObject::new(vid_id);
    v.poster = Some(poster_id);
    v.duration_ms = Some(1_000);
    v.volume = 0.0;
    v.play_across_slides = true;

    let mut v_from = SlideObject::video(Frame::new(120.0, 180.0, 480.0, 270.0), v);
    v_from.reflection = Some(Reflection { opacity: 0.65 });
    let mut v_to = v_from.clone();
    v_to.frame = Frame::new(1080.0, 180.0, 480.0, 270.0);

    let mut p = new_presentation(default_theme());
    let mut s1 = Slide::new(LayoutId("blank".into()));
    s1.id = SlideId("s1".into());
    s1.background = Some(Fill::solid(Color::WHITE));
    s1.objects = vec![v_from];
    s1.transition = Some(Transition {
        effect: TransitionEffect::MagicMove {
            matching: TextUnit::Object,
            fade_unmatched: true,
        },
        duration_ms: 1_000,
        trigger: TransitionTrigger::OnClick,
    });
    let mut s2 = Slide::new(LayoutId("blank".into()));
    s2.id = SlideId("s2".into());
    s2.background = Some(Fill::solid(Color::WHITE));
    s2.objects = vec![v_to];
    p.slides = vec![Arc::new(s1), Arc::new(s2)];

    let doc = Document { presentation: p, media };
    let out_path = dir.path().join("refl_magic_move.m4v");
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.0, build_delay_s: 0.0 },
        resolution: MovieResolution::Custom { width: 320, height: 180 },
        frame_rate: MovieFrameRate::Fps15,
        codec: MovieCodec::H264,
        ..Default::default()
    };
    export_movie_to_path(&doc, &fonts, &opts, &out_path).unwrap();

    // 3. Декодируем кадры экспортированного `.m4v` и проверяем цвета видео и отражения.
    let ns_path = NSString::from_str(out_path.to_str().unwrap());
    let url = NSURL::fileURLWithPath(&ns_path);
    let asset_url = unsafe { AVURLAsset::URLAssetWithURL_options(&url, None) };
    let asset: &AVAsset = &asset_url;

    let mut frames: Vec<(f64, Vec<u8>, usize, usize)> = Vec::new();
    unsafe {
        #[allow(deprecated)]
        let v_tracks = asset.tracksWithMediaType(AVMediaTypeVideo.unwrap());
        assert_eq!(v_tracks.len(), 1);
        let reader = AVAssetReader::assetReaderWithAsset_error(asset).unwrap();
        let k_fmt: &NSString = &*(kCVPixelBufferPixelFormatTypeKey as *const _ as *const NSString);
        let v_fmt = NSNumber::new_u32(kCVPixelFormatType_32BGRA);
        let settings: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::from_slices(
            &[k_fmt],
            &[&*(Retained::as_ptr(&v_fmt) as *const AnyObject)],
        );
        let out = AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
            &v_tracks.objectAtIndex(0),
            Some(&settings),
        );
        reader.addOutput(&out);
        assert!(reader.startReading());
        while let Some(sb) = out.copyNextSampleBuffer() {
            let pts = sb.presentation_time_stamp();
            let t_s = pts.value as f64 / pts.timescale.max(1) as f64;
            let ib = CMSampleBuffer::image_buffer(&sb).unwrap();
            CVPixelBufferLockBaseAddress(&ib, CVPixelBufferLockFlags::ReadOnly);
            let w = CVPixelBufferGetWidth(&ib);
            let h = CVPixelBufferGetHeight(&ib);
            let stride = CVPixelBufferGetBytesPerRow(&ib);
            let base = CVPixelBufferGetBaseAddress(&ib) as *const u8;
            let mut rgb = vec![0u8; w * h * 3];
            for y in 0..h {
                for x in 0..w {
                    let p = base.add(y * stride + x * 4);
                    let o = (y * w + x) * 3;
                    rgb[o] = *p.add(2);
                    rgb[o + 1] = *p.add(1);
                    rgb[o + 2] = *p;
                }
            }
            CVPixelBufferUnlockBaseAddress(&ib, CVPixelBufferLockFlags::ReadOnly);
            frames.push((t_s, rgb, w, h));
        }
        reader.cancelReading();
    }

    let sample_at = |target_s: f64, x: usize, y: usize| -> [u8; 3] {
        let (_, rgb, w, _) = frames
            .iter()
            .min_by(|a, b| (a.0 - target_s).abs().partial_cmp(&(b.0 - target_s).abs()).unwrap())
            .unwrap();
        let o = (y * w + x) * 3;
        [rgb[o], rgb[o + 1], rgb[o + 2]]
    };

    // На 0.4 с (слайд 1, x=20..100, y=30..75, отражение y=75..93): и видео, и отражение КРАСНЫЕ (не синий постер).
    let hold_vid = sample_at(0.4, 60, 52);
    let hold_refl = sample_at(0.4, 60, 78);
    assert!(hold_vid[0] > 180 && hold_vid[2] < 80, "на 0.4 с видео должно быть красным: {hold_vid:?}");
    assert!(
        hold_refl[0] > hold_refl[1] + 35 && hold_refl[0] > hold_refl[2] + 35,
        "на 0.4 с отражение видео должно быть живым красным, а не синим постером: {hold_refl:?}"
    );

    // На 1.5 с (середина MagicMove, видео посередине x≈100..180): и видео, и отражение ЗЕЛЁНЫЕ (не синий постер!).
    let mm_vid = sample_at(1.5, 140, 52);
    let mm_refl = sample_at(1.5, 140, 78);
    assert!(mm_vid[1] > 160 && mm_vid[2] < 80, "в середине MagicMove (1.5 с) видео должно быть живым зелёным: {mm_vid:?}");
    assert!(
        mm_refl[1] > mm_refl[0] + 30 && mm_refl[1] > mm_refl[2] + 30,
        "в середине MagicMove (1.5 с) отражение должно быть живым зелёным, а не синим постером: {mm_refl:?}"
    );
}

/// Когда самым первым слоем в сцене идёт живое видео (`Fill::None` + полупрозрачное видео без тени,
/// так что базовый слой пуст, а следом идёт `Static` с обводкой), оба пути — обычный рендер и
/// «Волшебный сдвиг» — следуют единому правилу подложки:
/// - при `transparent_background = false`: вокруг видео непрозрачная чёрная подложка `[0, 0, 0, 255]`,
///   живое видео видно (обводка поверх не затирает его фоном), обводка видна по краю;
/// - при `transparent_background = true`: вокруг видео прозрачность `alpha = 0`, видео и обводка на месте.
#[test]
fn video_as_first_layer_keeps_backdrop_and_overlay_in_both_hold_and_magic_move() {
    let fonts = FontLibrary::bundled_only();
    let (w, h) = (320u32, 180u32);

    let mut media = MediaLibrary::default();
    let vid_id = media.insert(vec![3u8; 64], "video/mp4", None);

    let mut v = VideoObject::new(vid_id);
    v.duration_ms = Some(1_000);
    v.repeat = MediaRepeat::Loop;
    v.volume = 0.0;
    v.play_across_slides = true;
    v.stroke = Some(Stroke {
        color: Color::rgb(230, 30, 30),
        width: 18.0,
        dash: DashStyle::Solid,
    });

    // Полупрозрачное видео без тени: `strip_video_base_node` снимает базу целиком,
    // и `split_scene_for_videos` выдаёт `[Video, Static(stroke)]` (при `Fill::None` на слайде).
    let mut v1 = SlideObject::video(Frame::new(480.0, 240.0, 480.0, 360.0), v);
    v1.opacity = 0.7;
    let mut v2 = v1.clone();
    v2.frame = Frame::new(960.0, 240.0, 480.0, 360.0);

    let mut p = new_presentation(default_theme());
    let mut s1 = Slide::new(LayoutId("blank".into()));
    s1.id = SlideId("s1".into());
    s1.background = Some(Fill::None);
    s1.objects = vec![v1];
    s1.transition = Some(Transition {
        effect: TransitionEffect::MagicMove {
            matching: TextUnit::Object,
            fade_unmatched: true,
        },
        duration_ms: 1_000,
        trigger: TransitionTrigger::OnClick,
    });
    let mut s2 = Slide::new(LayoutId("blank".into()));
    s2.id = SlideId("s2".into());
    s2.background = Some(Fill::None);
    s2.objects = vec![v2];
    p.slides = vec![Arc::new(s1), Arc::new(s2)];

    let doc = Document { presentation: p, media };
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.0, build_delay_s: 0.0 },
        ..Default::default()
    };
    let tl = plan_movie_timeline(&doc, &opts).unwrap();
    let plan = MovieMediaPlan::build(&doc, &tl);

    struct GreenSource(DecodedVideoFrame);
    impl VideoFrameSource for GreenSource {
        fn duration_ms(&self, _: &MediaId) -> Option<u64> { Some(1_000) }
        fn frame_at(&mut self, _: &MediaId, _: f64) -> Option<&DecodedVideoFrame> { Some(&self.0) }
    }
    let mut src = GreenSource(DecodedVideoFrame {
        width: 8,
        height: 8,
        rgba: [20u8, 220, 40, 255].repeat(64),
    });

    let px4 = |buf: &[u8], x: u32, y: u32| -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };

    let k1 = SceneKey { slide_index: 0, stage_index: None };
    let k2 = SceneKey { slide_index: 1, stage_index: None };
    let mut buf = Vec::new();

    for transparent in [false, true] {
        let mut cache = SceneFrameCache::new(&doc, &fonts, &tl, w, h, transparent).unwrap();

        // 1) Обычный рендер удержания слайда 1 (x=80..160, y=40..100).
        cache.render_frame_with_videos(k1, 300.0, &plan, &mut src, &mut buf).unwrap();
        let corner = px4(&buf, 5, 5);
        let center = px4(&buf, 120, 70);
        let border = px4(&buf, 120, 40);
        if transparent {
            assert_eq!(corner, [0, 0, 0, 0], "hold transparent: угол должен быть прозрачным");
        } else {
            assert_eq!(corner, [255, 255, 255, 255], "hold opaque: угол должен иметь непрозрачный фон темы");
        }
        assert!(center[1] > 110 && center[0] < 100, "hold (transparent={transparent}): видео не должно затираться overlay-слоем: {center:?}");
        assert!(border[0] > 110 && border[0] > border[1], "hold (transparent={transparent}): красная обводка поверх видео: {border:?}");

        // 2) Переход MagicMove (progress = 0.5, видео посередине x=120..200, y=40..100).
        cache
            .render_magic_move_frame_with_videos(k1, k2, true, TextUnit::Object, 0.5, 1500.0, &plan, &mut src, &mut buf)
            .unwrap();
        let mm_corner = px4(&buf, 5, 5);
        let mm_center = px4(&buf, 160, 70);
        let mm_border = px4(&buf, 160, 40);
        if transparent {
            assert_eq!(mm_corner, [0, 0, 0, 0], "mm transparent: угол должен быть прозрачным");
        } else {
            assert_eq!(mm_corner, [255, 255, 255, 255], "mm opaque: угол должен иметь непрозрачный фон темы");
        }
        assert!(mm_center[1] > 110 && mm_center[0] < 100, "mm (transparent={transparent}): видео не должно затираться overlay-слоем: {mm_center:?}");
        assert!(mm_border[0] > 110 && mm_border[0] > mm_border[1], "mm (transparent={transparent}): красная обводка поверх видео: {mm_border:?}");
    }

    // Явно подтверждаем, что при `transparent_background = true` и `Fill::None` самым первым слоем
    // действительно идёт `Video`, а за ним `Static(overlay)` (обводка).
    let scene = mk_render::slide_scene(
        &doc.presentation,
        &doc.presentation.slides[0],
        &fonts,
        &mk_render::SceneOptions { transparent_background: true, ..Default::default() },
    );
    let mut video_info = std::collections::HashMap::new();
    for clip in &plan.video_clips {
        if clip.slide_index == 0 {
            video_info.insert(
                clip.object_id.clone(),
                (clip.media.clone(), clip.frame.width as f32, clip.frame.height as f32),
            );
        }
    }
    let split = mk_interop::movie::video::split_scene_for_videos(&scene, &video_info, w, h);
    assert!(
        matches!(split.layers.first(), Some(mk_interop::movie::video::SplitSceneLayer::Video(_))),
        "первым слоем должен идти Video"
    );
    assert!(
        matches!(split.layers.last(), Some(mk_interop::movie::video::SplitSceneLayer::Static(_))),
        "вторым слоем должен идти Static (обводка)"
    );
}

/// Замер скорости 2-секундного перехода (60 кадров 1080p @ 30 fps) с крупным видео 1280×720,
/// отражением, обводкой и фигурами на слайде: `MagicMove` с живым видео против обычного
/// `MagicMove` (без видео) и `Dissolve` с живым видео.
#[test]
#[ignore]
fn bench_magic_move_1080p_large_video_2s() {
    use std::time::Instant;

    let fonts = FontLibrary::bundled_only();
    let (w, h) = (1920u32, 1080u32);

    let mut poster_png = Vec::new();
    let img = image::RgbaImage::from_pixel(32, 18, image::Rgba([30, 60, 220, 255]));
    img.write_to(&mut std::io::Cursor::new(&mut poster_png), image::ImageFormat::Png).unwrap();

    let mut media = MediaLibrary::default();
    let poster_id = media.insert(poster_png, "image/png", None);
    let vid_id = media.insert(vec![5u8; 64], "video/mp4", None);

    let mut v = VideoObject::new(vid_id);
    v.poster = Some(poster_id);
    v.duration_ms = Some(2_000);
    v.repeat = MediaRepeat::Loop;
    v.volume = 0.0;
    v.play_across_slides = true;
    v.stroke = Some(Stroke { color: Color::rgb(30, 30, 34), width: 4.0, dash: DashStyle::Solid });

    let mut v1 = SlideObject::video(Frame::new(120.0, 140.0, 1280.0, 720.0), v);
    v1.reflection = Some(Reflection { opacity: 0.65 });
    let mut v2 = v1.clone();
    v2.frame = Frame::new(520.0, 180.0, 1280.0, 720.0);
    v2.frame.rotation = -8.0;

    let badge = SlideObject::shape(
        Frame::new(80.0, 40.0, 420.0, 70.0),
        ShapeGeometry::RoundedRectangle { corner_radius: 16.0 },
        Fill::solid(Color::rgb(28, 100, 220)),
    );
    let mut badge2 = badge.clone();
    badge2.frame = Frame::new(1420.0, 40.0, 420.0, 70.0);

    let mut p = new_presentation(default_theme());
    let mut s1 = Slide::new(LayoutId("blank".into()));
    s1.id = SlideId("bm1".into());
    s1.background = Some(Fill::solid(Color::WHITE));
    s1.objects = vec![v1, badge];
    s1.transition = Some(Transition {
        effect: TransitionEffect::MagicMove { matching: TextUnit::Object, fade_unmatched: true },
        duration_ms: 2_000,
        trigger: TransitionTrigger::OnClick,
    });
    let mut s2 = Slide::new(LayoutId("blank".into()));
    s2.id = SlideId("bm2".into());
    s2.background = Some(Fill::solid(Color::WHITE));
    s2.objects = vec![v2, badge2];
    p.slides = vec![Arc::new(s1), Arc::new(s2)];

    let doc = Document { presentation: p, media };
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.0, build_delay_s: 0.0 },
        ..Default::default()
    };
    let tl = plan_movie_timeline(&doc, &opts).unwrap();
    let plan = MovieMediaPlan::build(&doc, &tl);

    let frame_1280 = DecodedVideoFrame {
        width: 1280,
        height: 720,
        rgba: [40u8, 190, 90, 255].repeat(1280 * 720),
    };
    struct BenchSrc(DecodedVideoFrame);
    impl VideoFrameSource for BenchSrc {
        fn duration_ms(&self, _: &MediaId) -> Option<u64> { Some(2_000) }
        fn frame_at(&mut self, _: &MediaId, _: f64) -> Option<&DecodedVideoFrame> { Some(&self.0) }
    }
    let mut src = BenchSrc(frame_1280);
    let k1 = SceneKey { slide_index: 0, stage_index: None };
    let k2 = SceneKey { slide_index: 1, stage_index: None };
    let mut out = Vec::new();

    // Прогрев
    let mut cache_mm_vid = SceneFrameCache::new(&doc, &fonts, &tl, w, h, false).unwrap();
    cache_mm_vid.render_magic_move_frame_with_videos(k1, k2, true, TextUnit::Object, 0.5, 3000.0, &plan, &mut src, &mut out).unwrap();

    let frames = 60usize;
    let t0 = Instant::now();
    for i in 1..frames {
        let prog = i as f32 / frames as f32;
        let ms = 2000.0 + prog as f64 * 2000.0;
        cache_mm_vid.render_magic_move_frame_with_videos(k1, k2, true, TextUnit::Object, prog, ms, &plan, &mut src, &mut out).unwrap();
    }
    let dt_mm_vid = t0.elapsed();

    let mut cache_mm_plain = SceneFrameCache::new(&doc, &fonts, &tl, w, h, false).unwrap();
    cache_mm_plain.render_magic_move_frame(k1, k2, true, TextUnit::Object, 0.5, &mut out).unwrap();
    let t1 = Instant::now();
    for i in 1..frames {
        let prog = i as f32 / frames as f32;
        cache_mm_plain.render_magic_move_frame(k1, k2, true, TextUnit::Object, prog, &mut out).unwrap();
    }
    let dt_mm_plain = t1.elapsed();

    let mut cache_dissolve = SceneFrameCache::new(&doc, &fonts, &tl, w, h, false).unwrap();
    let mut buf_a = Vec::new();
    let mut buf_b = Vec::new();
    cache_dissolve.render_frame_with_videos(k1, 2500.0, &plan, &mut src, &mut buf_a).unwrap();
    cache_dissolve.render_frame_with_videos(k2, 2500.0, &plan, &mut src, &mut buf_b).unwrap();
    let t2 = Instant::now();
    for i in 1..frames {
        let prog = i as f32 / frames as f32;
        let ms = 2000.0 + prog as f64 * 2000.0;
        cache_dissolve.render_frame_with_videos(k1, ms, &plan, &mut src, &mut buf_a).unwrap();
        cache_dissolve.render_frame_with_videos(k2, ms, &plan, &mut src, &mut buf_b).unwrap();
        blend_frames(&buf_a, &buf_b, w, h, TransitionBlend::Dissolve, prog, &mut out);
    }
    let dt_dissolve_vid = t2.elapsed();

    eprintln!(
        "1080p 2s (59 frames, 1280x720 video + refl + stroke + badge): MM+video={:.3}s ({:.1} ms/f), MM-plain={:.3}s ({:.1} ms/f), Dissolve+video={:.3}s ({:.1} ms/f)",
        dt_mm_vid.as_secs_f64(),
        dt_mm_vid.as_secs_f64() * 1000.0 / (frames - 1) as f64,
        dt_mm_plain.as_secs_f64(),
        dt_mm_plain.as_secs_f64() * 1000.0 / (frames - 1) as f64,
        dt_dissolve_vid.as_secs_f64(),
        dt_dissolve_vid.as_secs_f64() * 1000.0 / (frames - 1) as f64,
    );
}

#[test]
fn nv12_decode_to_rgba_and_reverse_window_budget_4k() {
    use mk_interop::movie::video::{
        compute_decode_target_size, reverse_window_budget_bytes, reverse_window_span_ms,
        Nv12Frame, YCbCrMatrix, REVERSE_WINDOW_BUDGET_HD_BYTES, REVERSE_WINDOW_BUDGET_UHD_BYTES,
    };

    // 1. NV12 → RGBA: чистый серый (Y=126, Cb=128, Cr=128) и повороты 0/90/180/270.
    // Для video range (Y=16..235): Y=16 -> 0, Y=235 -> 255, Y=126 -> ~128.
    let nv12 = Nv12Frame {
        width: 4,
        height: 2,
        y_plane: vec![
            16, 235, 126, 126,
            16, 235, 126, 126,
        ],
        uv_plane: vec![128, 128, 128, 128],
        matrix: YCbCrMatrix::Bt709,
    };
    assert_eq!(nv12.byte_len(), 12);
    let mut out = DecodedVideoFrame { width: 0, height: 0, rgba: Vec::new() };
    nv12.decode_to_rgba(0, &mut out);
    assert_eq!((out.width, out.height), (4, 2));
    assert_eq!(&out.rgba[0..4], &[0, 0, 0, 255]);
    assert_eq!(&out.rgba[4..8], &[255, 255, 255, 255]);
    assert!((out.rgba[8] as i32 - 128).abs() <= 1);
    assert_eq!(out.rgba[11], 255);

    // Поворот 90°: 4×2 -> 2×4, пиксель (x=1, y=0) белый -> (dx=h-1-0=1, dy=1).
    nv12.decode_to_rgba(90, &mut out);
    assert_eq!((out.width, out.height), (2, 4));
    let idx = (1 * 2 + 1) * 4;
    assert_eq!(&out.rgba[idx..idx + 4], &[255, 255, 255, 255]);

    // 2. Бюджет и длина окна обратного хода на 4K NV12 (12,44 МБ/кадр) против 1080p NV12 (3,11 МБ/кадр).
    let hd_nv12 = 1920 * 1080 * 3 / 2;
    let uhd_nv12 = 3840 * 2160 * 3 / 2;
    assert_eq!(reverse_window_budget_bytes(hd_nv12), REVERSE_WINDOW_BUDGET_HD_BYTES);
    assert_eq!(reverse_window_budget_bytes(uhd_nv12), REVERSE_WINDOW_BUDGET_UHD_BYTES);
    let uhd_span_ms = reverse_window_span_ms(uhd_nv12, 30.0, 1000.0);
    assert!(
        uhd_span_ms >= 400.0,
        "4K обратное окно NV12 при 30 fps должно покрывать ≥400 мс (~14–15 кадров), получено {uhd_span_ms:.1} мс"
    );

    // 3. Целевой размер декодирования при даунскейле 4K -> 1080p / PiP, но без даунскейла на 4K 1:1.
    let ds = compute_decode_target_size(3840, 2160, 0, 1920.0, 1080.0).expect("должен уменьшить 4K до ~1080p");
    assert_eq!(ds.0 % 2, 0);
    assert_eq!(ds.1 % 2, 0);
    assert!(ds.0 < 2100 && ds.1 < 1200);
    assert!(compute_decode_target_size(3840, 2160, 0, 3840.0, 2160.0).is_none());
    // Повёрнутое на 90° вертикальное видео 2160×3840 в 1080×1920.
    let rot_ds = compute_decode_target_size(3840, 2160, 90, 1080.0, 1920.0).expect("должен уменьшить повёрнутое");
    assert!(rot_ds.0 < 2100 && rot_ds.1 < 1200);
}

#[test]
fn crop_transparent_rgba_and_alpha_over_rect_match_full_blend() {
    use mk_interop::movie::video::{alpha_over_rgba, alpha_over_rgba_rect, crop_transparent_rgba};

    let (w, h) = (32u32, 24u32);
    // Полностью прозрачный буфер -> None.
    assert!(crop_transparent_rgba(&vec![0u8; (w * h * 4) as usize], w, h).is_none());

    // Небольшой полупрозрачный прямоугольник в [10..18, 6..14).
    let mut overlay = vec![0u8; (w * h * 4) as usize];
    for y in 6..14usize {
        for x in 10..18usize {
            let i = (y * w as usize + x) * 4;
            overlay[i] = 100;
            overlay[i + 1] = 40;
            overlay[i + 2] = 20;
            overlay[i + 3] = if (x + y) % 2 == 0 { 255 } else { 140 };
        }
    }
    let cropped = crop_transparent_rgba(&overlay, w, h).expect("должен вырезать прямоугольник");
    assert_eq!((cropped.x, cropped.y, cropped.width, cropped.height), (10, 6, 8, 8));
    assert_eq!(cropped.rgba.len(), 8 * 8 * 4);

    let bg: Vec<u8> = (0..(w * h))
        .flat_map(|i| [(i % 255) as u8, ((i * 3) % 255) as u8, 200u8, 255u8])
        .collect();
    let mut full_dst = bg.clone();
    let mut rect_dst = bg;
    alpha_over_rgba(&mut full_dst, &overlay);
    alpha_over_rgba_rect(&mut rect_dst, w, h, &cropped);
    assert_eq!(full_dst, rect_dst, "alpha_over_rgba_rect должен быть побайтно равен alpha_over_rgba");
}

#[test]
fn scene_cache_enforces_hard_byte_cap_on_alternating_video_static_layers() {
    let fonts = FontLibrary::bundled_only();
    let mut media = MediaLibrary::default();
    let vid_id = media.insert(vec![0u8; 32], "video/mp4", None);

    // Один слайд с 6 чередующимися полноэкранными статическими фигурами и 6 видеообъектами (13 слоёв!).
    let mut p = new_presentation(default_theme());
    let mut s = Slide::new(LayoutId("blank".into()));
    s.id = SlideId("heavy".into());
    s.background = Some(Fill::solid(Color::rgb(240, 240, 245)));

    let mut objs = Vec::new();
    for i in 0..6 {
        let mut v = VideoObject::new(vid_id.clone());
        v.duration_ms = Some(2_000);
        v.volume = 0.0;
        let x = 60.0 + (i as f64) * 280.0;
        let y = 120.0 + ((i % 2) as f64) * 240.0;
        objs.push(SlideObject::video(Frame::new(x, y, 220.0, 160.0), v));

        // Полноширинная полупрозрачная полоса поверх видео, чтобы слой после обрезки всё равно весил немало.
        let mut bar = SlideObject::shape(
            Frame::new(0.0, 80.0 + (i as f64) * 140.0, 1920.0, 120.0),
            ShapeGeometry::Rectangle,
            Fill::solid(Color::rgba(30 + (i as u8) * 30, 80, 200 - (i as u8) * 20, 180)),
        );
        bar.opacity = 0.7;
        objs.push(bar);
    }
    s.objects = objs;
    p.slides = vec![Arc::new(s)];

    let doc = Document { presentation: p, media };
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 1.0, build_delay_s: 0.0 },
        ..Default::default()
    };
    let tl = plan_movie_timeline(&doc, &opts).unwrap();
    let plan = MovieMediaPlan::build(&doc, &tl);

    let (w, h) = (320u32, 180u32);
    let frame_bytes = (w as usize) * (h as usize) * 4;
    let frame = DecodedVideoFrame {
        width: 16,
        height: 16,
        rgba: [20u8, 190, 70, 255].repeat(16 * 16),
    };
    struct SolidSrc(DecodedVideoFrame);
    impl VideoFrameSource for SolidSrc {
        fn duration_ms(&self, _: &MediaId) -> Option<u64> { Some(2_000) }
        fn frame_at(&mut self, _: &MediaId, _: f64) -> Option<&DecodedVideoFrame> { Some(&self.0) }
    }
    let mut src = SolidSrc(frame);
    let key = SceneKey { slide_index: 0, stage_index: None };

    // 1. Жёсткий бюджет в 1.5 кадра: кэш ОБЯЗАН уложиться в потолок даже на одном тяжёлом слайде.
    let tight_cap = frame_bytes + frame_bytes / 2;
    let mut tight_cache = SceneFrameCache::new(&doc, &fonts, &tl, w, h, false)
        .unwrap()
        .with_cache_budget_bytes(tight_cap);
    let mut out_tight = Vec::new();
    tight_cache
        .render_frame_with_videos(key, 200.0, &plan, &mut src, &mut out_tight)
        .unwrap();
    assert!(
        tight_cache.video_layers_cached_bytes() <= tight_cap,
        "video_layers_bytes={} превысил потолок {tight_cap}",
        tight_cache.video_layers_cached_bytes()
    );
    assert!(
        tight_cache.cached_bytes() <= tight_cap,
        "cached_bytes={} превысил потолок {tight_cap}",
        tight_cache.cached_bytes()
    );

    // 2. Свободный кэш (все слои помещаются в StaticFull/StaticRect): пиксельный результат обязан совпасть 1:1.
    let mut full_cache = SceneFrameCache::new(&doc, &fonts, &tl, w, h, false)
        .unwrap()
        .with_cache_budget_bytes(frame_bytes * 32);
    let mut out_full = Vec::new();
    full_cache
        .render_frame_with_videos(key, 200.0, &plan, &mut src, &mut out_full)
        .unwrap();
    assert_eq!(out_tight, out_full, "кадр с StaticOnDemand обязан быть побайтно равен полностью кэшированному");

    // Благодаря обрезке StaticRect даже полный кэш из 7 статических слоёв весит заметно меньше 7 полных кадров.
    assert!(
        full_cache.video_layers_cached_bytes() < frame_bytes * 3,
        "обрезанные накладные слои должны экономить память: {} против {}",
        full_cache.video_layers_cached_bytes(),
        frame_bytes * 7
    );
}

#[test]
fn duplicate_video_objects_use_distinct_stream_keys_in_renderer() {
    let fonts = FontLibrary::bundled_only();
    let mut media = MediaLibrary::default();
    let vid_id = media.insert(vec![0u8; 32], "video/mp4", None);

    let mut p = new_presentation(default_theme());
    let mut s = Slide::new(LayoutId("blank".into()));
    s.id = SlideId("two-vids".into());
    s.background = Some(Fill::solid(Color::WHITE));

    let mut va = VideoObject::new(vid_id.clone());
    va.duration_ms = Some(4_000);
    va.trim_start_ms = 0;
    va.volume = 0.0;
    let obj_a = SlideObject::video(Frame::new(80.0, 100.0, 600.0, 400.0), va);
    let id_a = obj_a.id.clone();

    let mut vb = VideoObject::new(vid_id.clone());
    vb.duration_ms = Some(4_000);
    vb.trim_start_ms = 2_000;
    vb.volume = 0.0;
    let obj_b = SlideObject::video(Frame::new(1000.0, 100.0, 600.0, 400.0), vb);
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

    struct TrackingSrc {
        calls: Vec<(ObjectId, MediaId, f64)>,
        red: DecodedVideoFrame,
        blue: DecodedVideoFrame,
    }
    impl VideoFrameSource for TrackingSrc {
        fn duration_ms(&self, _: &MediaId) -> Option<u64> { Some(4_000) }
        fn frame_at(&mut self, _: &MediaId, _: f64) -> Option<&DecodedVideoFrame> {
            panic!("render_frame_with_videos обязан вызывать frame_at_stream, а не frame_at");
        }
        fn frame_at_stream(
            &mut self,
            stream_key: &ObjectId,
            media: &MediaId,
            source_ms: f64,
        ) -> Option<&DecodedVideoFrame> {
            self.calls.push((stream_key.clone(), media.clone(), source_ms));
            if source_ms < 1_500.0 { Some(&self.red) } else { Some(&self.blue) }
        }
    }

    let mut src = TrackingSrc {
        calls: Vec::new(),
        red: DecodedVideoFrame { width: 8, height: 8, rgba: [230, 20, 20, 255].repeat(64) },
        blue: DecodedVideoFrame { width: 8, height: 8, rgba: [20, 40, 230, 255].repeat(64) },
    };
    let (w, h) = (320u32, 180u32);
    let mut cache = SceneFrameCache::new(&doc, &fonts, &tl, w, h, false).unwrap();
    let mut out = Vec::new();
    cache
        .render_frame_with_videos(SceneKey { slide_index: 0, stage_index: None }, 500.0, &plan, &mut src, &mut out)
        .unwrap();

    assert_eq!(src.calls.len(), 2);
    assert_eq!(src.calls[0].0, id_a);
    assert_eq!(src.calls[0].1, vid_id);
    assert!((src.calls[0].2 - 500.0).abs() < 1.0);
    assert_eq!(src.calls[1].0, id_b);
    assert_eq!(src.calls[1].1, vid_id);
    assert!((src.calls[1].2 - 2_500.0).abs() < 1.0);

    // Слева красный (объект A), справа синий (объект B).
    let px = |x: usize, y: usize| -> [u8; 4] {
        let i = (y * w as usize + x) * 4;
        [out[i], out[i + 1], out[i + 2], out[i + 3]]
    };
    let left = px(60, 50);
    let right = px(220, 50);
    assert!(left[0] > 200 && left[2] < 50, "левое видео должно быть красным: {left:?}");
    assert!(right[2] > 200 && right[0] < 50, "правое видео должно быть синим: {right:?}");
}
