use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use mk_interop::{export_pdf, export_pptx_with_report, import_pptx, PdfOptions};
use mk_model::*;
use mk_render::FontLibrary;
use mk_themes::{default_theme, new_presentation};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

fn sample_png() -> Vec<u8> {
    let mut img = image::RgbaImage::new(16, 12);
    for (x, y, px) in img.enumerate_pixels_mut() {
        *px = image::Rgba([(x * 16) as u8, (y * 20) as u8, 180, 255]);
    }
    let mut buf = Vec::new();
    image::DynamicImage::ImageRgba8(img).write_to(&mut Cursor::new(&mut buf), image::ImageFormat::Png).unwrap();
    buf
}

fn sample_mp4() -> Vec<u8> {
    // Минимальный валидный ISO BMFF с ftyp isom.
    b"\x00\x00\x00\x14ftypisom\x00\x00\x00\x00isom\x00\x00\x00\x08free".to_vec()
}

fn sample_mp3() -> Vec<u8> {
    b"ID3\x03\x00\x00\x00\x00\x00\x00\xff\xfb\x90\x00\x00\x00\x00\x00".to_vec()
}

fn zip_text(bytes: &[u8], path: &str) -> String {
    let mut z = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut f = z.by_name(path).unwrap_or_else(|e| panic!("нет части {path}: {e}"));
    let mut s = String::new();
    f.read_to_string(&mut s).unwrap();
    s
}

#[test]
fn pptx_roundtrip_video_and_audio_preserves_bytes_poster_trim_and_playback() {
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let mp4 = sample_mp4();
    let mp3 = sample_mp3();
    let png = sample_png();

    let vid_id = media.insert_with_duration(mp4.clone(), "video/mp4", Some((1280, 720)), Some(5000));
    let poster_id = media.insert(png.clone(), "image/png", Some((16, 12)));
    let aud_id = media.insert_with_duration(mp3.clone(), "audio/mpeg", None, Some(4000));

    let mut video = VideoObject::new(vid_id);
    video.poster = Some(poster_id);
    video.duration_ms = Some(5000);
    video.volume = 0.65;
    video.play_across_slides = true;
    video.repeat = MediaRepeat::Loop;
    video.trim_start_ms = 500;
    video.trim_end_ms = Some(3500);
    video.stroke = Some(Stroke { color: Color::rgb(0x40, 0x60, 0x80), width: 3.0, dash: DashStyle::Solid });
    video.file_name = Some("demo.mp4".into());
    video.description = "Демо-ролик".into();

    let mut audio = AudioObject::new(aud_id);
    audio.duration_ms = Some(4000);
    audio.volume = 0.4;
    audio.play_across_slides = false;
    audio.repeat = MediaRepeat::None;
    audio.trim_start_ms = 200;
    audio.trim_end_ms = Some(2800);
    audio.file_name = Some("voice.mp3".into());
    audio.description = "Озвучка".into();

    let mut vid_obj = SlideObject::video(Frame::new(120.0, 90.0, 640.0, 360.0), video);
    vid_obj.name = Some("demo.mp4".into());
    let vid_oid = vid_obj.id.clone();
    let mut aud_obj = SlideObject::audio(Frame::new(960.0, 540.0, 90.0, 90.0), audio);
    aud_obj.name = Some("voice.mp3".into());

    let slide0 = Arc::make_mut(&mut p.slides[0]);
    slide0.objects = vec![vid_obj, aud_obj];
    // Как в Keynote 14: автостарт видео задан первой сборкой StartMovie («После перехода»).
    slide0.set_media_start_on_click(&vid_oid, true, false);
    let doc = Document { presentation: p, media };

    let (pptx, export_report) = export_pptx_with_report(&doc).unwrap();
    assert_eq!(export_report.warnings.len(), 1, "ожидалось одно предупреждение про «После перехода»: {:?}", export_report.warnings);
    assert!(
        export_report.warnings[0].contains("После перехода") && export_report.warnings[0].contains("без ведущей сборки"),
        "{:?}",
        export_report.warnings
    );

    // Проверяем OOXML-структуру, как у Keynote 14 / PowerPoint.
    let sld1 = zip_text(&pptx, "ppt/slides/slide1.xml");
    let rels1 = zip_text(&pptx, "ppt/slides/_rels/slide1.xml.rels");
    let ct = zip_text(&pptx, "[Content_Types].xml");
    assert!(sld1.contains("<a:videoFile r:link="), "{sld1}");
    assert!(sld1.contains("<a:audioFile r:link="), "{sld1}");
    assert!(sld1.contains("p14:media"), "{sld1}");
    assert!(sld1.contains("<p14:trim st=\"500\" end=\"3500\"/>"), "{sld1}");
    assert!(sld1.contains("<p14:trim st=\"200\" end=\"2800\"/>"), "{sld1}");
    assert!(sld1.contains("<p:video fullScrn=\"0\"><p:cMediaNode mute=\"0\" showWhenStopped=\"1\" numSld=\"999\" vol=\"65000\">"), "{sld1}");
    assert!(sld1.contains("repeatCount=\"indefinite\""), "{sld1}");
    assert!(sld1.contains("<p:audio isNarration=\"0\"><p:cMediaNode mute=\"0\" showWhenStopped=\"0\" numSld=\"1\" vol=\"40000\">"), "{sld1}");
    assert!(rels1.contains("relationships/video") && rels1.contains("relationships/audio") && rels1.contains("2007/relationships/media"), "{rels1}");
    assert!(ct.contains("Extension=\"mp4\"") && ct.contains("Extension=\"mp3\""), "{ct}");

    // Обратный импорт PPTX → MyKeynote.
    let (imported, import_report) = import_pptx(&pptx).unwrap();
    assert!(import_report.skipped.is_empty(), "неожиданные пропуски при импорте: {:?}", import_report.skipped);

    let s0 = &imported.presentation.slides[0];
    let objs = &s0.objects;
    assert_eq!(objs.len(), 2);

    let ObjectContent::Video(v) = &objs[0].content else { panic!("ожидали видео: {:?}", objs[0].content) };
    assert_eq!(imported.media.get(&v.media).unwrap().bytes.as_ref(), mp4.as_slice());
    let poster = v.poster.as_ref().expect("постер видео должен восстановиться");
    assert_eq!(imported.media.get(poster).unwrap().bytes.as_ref(), png.as_slice());
    assert!((v.volume - 0.65).abs() < 0.01, "vol={}", v.volume);
    assert!(!s0.media_starts_on_click(&objs[0].id), "автостарт видео должен сохраниться");
    assert!(v.play_across_slides);
    assert_eq!(v.repeat, MediaRepeat::Loop);
    assert_eq!(v.trim_start_ms, 500);
    assert_eq!(v.trim_end_ms, Some(3500));
    assert!(v.stroke.is_some());
    assert_eq!(v.file_name.as_deref(), Some("demo.mp4"));
    assert_eq!(v.description, "Демо-ролик");

    let ObjectContent::Audio(a) = &objs[1].content else { panic!("ожидали аудио: {:?}", objs[1].content) };
    // Как у Keynote 14: мелкий значок аудио 90×90 из PPTX при импорте получает стандартный размер (~6,6% ширины: 127 пт на 1920) с тем же центром.
    assert_eq!((objs[1].frame.width, objs[1].frame.height), (127.0, 127.0));
    assert!((objs[1].frame.center().0 - 1005.0).abs() < 1.0 && (objs[1].frame.center().1 - 585.0).abs() < 1.0);
    assert_eq!(imported.media.get(&a.media).unwrap().bytes.as_ref(), mp3.as_slice());
    assert!((a.volume - 0.4).abs() < 0.01, "vol={}", a.volume);
    assert!(s0.media_starts_on_click(&objs[1].id), "старт аудио по клику должен сохраниться");
    assert!(!a.play_across_slides);
    assert_eq!(a.repeat, MediaRepeat::None);
    assert_eq!(a.trim_start_ms, 200);
    assert_eq!(a.trim_end_ms, Some(2800));
    assert_eq!(a.file_name.as_deref(), Some("voice.mp3"));
    assert_eq!(a.description, "Озвучка");
    // Как в Keynote 14: автостарт видео — первая сборка StartMovie (После перехода), а аудио — StartAudio по клику.
    let builds = &s0.builds;
    assert_eq!(builds.len(), 2, "{builds:?}");
    assert_eq!((&builds[0].effect, &builds[0].trigger), (&BuildEffect::StartMovie, &BuildTrigger::AfterPrevious { delay_ms: 0 }));
    assert_eq!((&builds[1].effect, &builds[1].trigger), (&BuildEffect::StartAudio, &BuildTrigger::OnClick));
}

#[test]
fn pptx_roundtrip_explicit_media_builds_and_order() {
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let vid_id = media.insert_with_duration(sample_mp4(), "video/mp4", Some((1280, 720)), Some(4000));
    let aud_id = media.insert_with_duration(sample_mp3(), "audio/mpeg", None, Some(3000));

    let txt = SlideObject::text(Frame::new(100.0, 50.0, 500.0, 80.0), TextContent::new(TextRole::Title, "Заголовок"));
    let vid = SlideObject::video(Frame::new(100.0, 180.0, 640.0, 360.0), VideoObject::new(vid_id));
    let aud = SlideObject::audio(Frame::new(820.0, 180.0, 126.0, 126.0), AudioObject::new(aud_id));
    let (txt_id, vid_oid, aud_oid) = (txt.id.clone(), vid.id.clone(), aud.id.clone());

    let slide = Arc::make_mut(&mut p.slides[0]);
    slide.objects = vec![txt, vid, aud];
    slide.builds = vec![
        Build { id: BuildId::from("b1"), object: txt_id, phase: BuildPhase::In, effect: BuildEffect::Appear, trigger: BuildTrigger::OnClick, duration_ms: 300, delivery: BuildDelivery::AllAtOnce, range: None, text_animation: None },
        Build { id: BuildId::from("b2"), object: vid_oid.clone(), phase: BuildPhase::In, effect: BuildEffect::StartMovie, trigger: BuildTrigger::AfterPrevious { delay_ms: 500 }, duration_ms: 0, delivery: BuildDelivery::AllAtOnce, range: None, text_animation: None },
        Build { id: BuildId::from("b3"), object: aud_oid.clone(), phase: BuildPhase::In, effect: BuildEffect::StartAudio, trigger: BuildTrigger::WithPrevious, duration_ms: 0, delivery: BuildDelivery::AllAtOnce, range: None, text_animation: None },
        Build { id: BuildId::from("b4"), object: vid_oid, phase: BuildPhase::Out, effect: BuildEffect::StopMovie, trigger: BuildTrigger::OnClick, duration_ms: 0, delivery: BuildDelivery::AllAtOnce, range: None, text_animation: None },
        Build { id: BuildId::from("b5"), object: aud_oid, phase: BuildPhase::Out, effect: BuildEffect::StopAudio, trigger: BuildTrigger::WithPrevious, duration_ms: 0, delivery: BuildDelivery::AllAtOnce, range: None, text_animation: None },
    ];
    let doc = Document { presentation: p, media };

    let (pptx, _) = export_pptx_with_report(&doc).unwrap();
    let (imported, report) = import_pptx(&pptx).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);

    let builds = &imported.presentation.slides[0].builds;
    let sig: Vec<(&BuildEffect, &BuildTrigger)> = builds.iter().map(|b| (&b.effect, &b.trigger)).collect();
    assert_eq!(
        sig,
        vec![
            (&BuildEffect::Appear, &BuildTrigger::OnClick),
            (&BuildEffect::StartMovie, &BuildTrigger::AfterPrevious { delay_ms: 500 }),
            (&BuildEffect::StartAudio, &BuildTrigger::WithPrevious),
            (&BuildEffect::StopMovie, &BuildTrigger::OnClick),
            (&BuildEffect::StopAudio, &BuildTrigger::WithPrevious),
        ]
    );
}

#[test]
fn pptx_import_keynote14_structure_and_external_link_warning() {
    // Создаём минимальный чистый PPTX и подменяем слайд на точную структуру Keynote 14 (с видео) + слайд с внешней ссылкой.
    let mut base = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let vid_id = media.insert_with_duration(sample_mp4(), "video/mp4", Some((640, 360)), Some(3000));
    Arc::make_mut(&mut base.slides[0]).objects = vec![SlideObject::video(Frame::new(100.0, 100.0, 640.0, 360.0), VideoObject::new(vid_id))];
    let (pptx_ok, _) = export_pptx_with_report(&Document { presentation: base, media }).unwrap();

    // 1) Слайд с видео по клику (как экспортирует Keynote 14) → импорт сохраняет сборку StartMovie по клику (видна в «Порядке», как в Keynote 14).
    let (doc_kn, rep_kn) = import_pptx(&pptx_ok).unwrap();
    assert!(rep_kn.skipped.is_empty(), "{:?}", rep_kn.skipped);
    assert_eq!(doc_kn.presentation.slides[0].builds.len(), 1, "{:?}", doc_kn.presentation.slides[0].builds);
    assert_eq!(doc_kn.presentation.slides[0].builds[0].effect, BuildEffect::StartMovie);
    assert_eq!(doc_kn.presentation.slides[0].builds[0].trigger, BuildTrigger::OnClick);
    let ObjectContent::Video(v) = &doc_kn.presentation.slides[0].objects[0].content else { panic!("ожидали видео") };
    assert!(doc_kn.presentation.slides[0].media_starts_on_click(&doc_kn.presentation.slides[0].objects[0].id));
    assert!(v.poster.is_some(), "должен восстановиться постер/заглушка из blipFill");

    // 2) Перепаковываем с TargetMode="External" у видео — импорт должен предупредить и не упасть.
    let mut zin = ZipArchive::new(Cursor::new(&pptx_ok)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).unwrap();
        let name = f.name().unwrap().to_string();
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).unwrap();
        if name == "ppt/slides/_rels/slide1.xml.rels" {
            let xml = String::from_utf8(buf).unwrap();
            let replaced = xml
                .replace("Target=\"../media/media1.mp4\"/>", "Target=\"https://example.com/movie.mp4\" TargetMode=\"External\"/>");
            buf = replaced.into_bytes();
        }
        out.start_file(&name, opt).unwrap();
        out.write_all(&buf).unwrap();
    }
    let ext_pptx = out.finish().unwrap().into_inner();
    let (doc_ext, rep_ext) = import_pptx(&ext_pptx).unwrap();
    assert!(doc_ext.presentation.slides[0].objects.is_empty());
    assert!(rep_ext.skipped.iter().any(|s| s.contains("внешней ссылке")), "{:?}", rep_ext.skipped);

    // 3) Неподдерживаемый формат (.wmv) → предупреждение, без падения.
    let mut zin = ZipArchive::new(Cursor::new(&pptx_ok)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).unwrap();
        let mut name = f.name().unwrap().to_string();
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).unwrap();
        if name == "ppt/media/media1.mp4" {
            name = "ppt/media/media1.wmv".into();
            buf = b"FAKEWMVDATA1234567890".to_vec();
        } else if name == "ppt/slides/_rels/slide1.xml.rels" {
            buf = String::from_utf8(buf).unwrap().replace("media1.mp4", "media1.wmv").into_bytes();
        }
        out.start_file(&name, opt).unwrap();
        out.write_all(&buf).unwrap();
    }
    let wmv_pptx = out.finish().unwrap().into_inner();
    let (doc_wmv, rep_wmv) = import_pptx(&wmv_pptx).unwrap();
    assert!(doc_wmv.presentation.slides[0].objects.is_empty());
    assert!(rep_wmv.skipped.iter().any(|s| s.contains("WMV")), "{:?}", rep_wmv.skipped);

    // 4) Экспорт видео, чьих байтов нет в MediaLibrary → предупреждение, без падения и без битых ссылок в timing.
    let mut broken = new_presentation(default_theme());
    Arc::make_mut(&mut broken.slides[0]).objects = vec![SlideObject::video(Frame::new(0.0, 0.0, 320.0, 180.0), VideoObject::new(MediaId("missing".into())))];
    let (broken_pptx, broken_rep) = export_pptx_with_report(&Document { presentation: broken, media: MediaLibrary::default() }).unwrap();
    assert!(broken_rep.warnings.iter().any(|w| w.contains("отсутствует в документе")), "{:?}", broken_rep.warnings);
    let sld_broken = zip_text(&broken_pptx, "ppt/slides/slide1.xml");
    assert!(!sld_broken.contains("<p:video"), "не должно быть битого p:video без объекта: {sld_broken}");

    // 5) repeatCount в тысячных: 1000 = один раз (Repeat::None), 2000 = повтор (Repeat::Loop);
    //    неизвестная медиа-команда (togglePause) попадает в отчёт потерь.
    let patch_slide1 = |pptx: &[u8], f: &dyn Fn(String) -> String| -> Vec<u8> {
        let mut zin = ZipArchive::new(Cursor::new(pptx)).unwrap();
        let mut out = ZipWriter::new(Cursor::new(Vec::new()));
        for i in 0..zin.len() {
            let mut entry = zin.by_index(i).unwrap();
            let name = entry.name().unwrap().to_string();
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).unwrap();
            if name == "ppt/slides/slide1.xml" {
                buf = f(String::from_utf8(buf).unwrap()).into_bytes();
            }
            out.start_file(&name, opt).unwrap();
            out.write_all(&buf).unwrap();
        }
        out.finish().unwrap().into_inner()
    };

    let rc1000 = patch_slide1(&pptx_ok, &|xml| xml.replace("display=\"0\">", "display=\"0\" repeatCount=\"1000\">"));
    let (doc_1000, rep_1000) = import_pptx(&rc1000).unwrap();
    assert!(rep_1000.skipped.is_empty(), "{:?}", rep_1000.skipped);
    let ObjectContent::Video(v1000) = &doc_1000.presentation.slides[0].objects[0].content else { panic!("ожидали видео") };
    assert_eq!(v1000.repeat, MediaRepeat::None, "repeatCount=1000 в OOXML означает 1 воспроизведение без повтора");

    let rc2000 = patch_slide1(&pptx_ok, &|xml| xml.replace("display=\"0\">", "display=\"0\" repeatCount=\"2000\">"));
    let (doc_2000, _) = import_pptx(&rc2000).unwrap();
    let ObjectContent::Video(v2000) = &doc_2000.presentation.slides[0].objects[0].content else { panic!("ожидали видео") };
    assert_eq!(v2000.repeat, MediaRepeat::Loop, "repeatCount=2000 в OOXML означает повтор");

    let toggle_pptx = patch_slide1(&pptx_ok, &|xml| xml.replace("cmd=\"playFrom(0.0)\"", "cmd=\"togglePause\""));
    let (_, rep_toggle) = import_pptx(&toggle_pptx).unwrap();
    assert!(rep_toggle.skipped.iter().any(|s| s.contains("управления видео или аудио")), "{:?}", rep_toggle.skipped);

    let empty_cmd_pptx = patch_slide1(&pptx_ok, &|xml| xml.replace("cmd=\"playFrom(0.0)\"", "cmd=\"\""));
    let (_, rep_empty) = import_pptx(&empty_cmd_pptx).unwrap();
    assert!(rep_empty.skipped.iter().any(|s| s.contains("управления видео или аудио")), "{:?}", rep_empty.skipped);
}

#[test]
fn pdf_export_draws_video_poster_and_hides_audio_icon() {
    let fonts = FontLibrary::bundled_only();
    let png = sample_png();

    // Пустой слайд (база для сравнения).
    let mut empty_p = new_presentation(default_theme());
    Arc::make_mut(&mut empty_p.slides[0]).objects.clear();
    let empty_doc = Document { presentation: empty_p.clone(), media: MediaLibrary::default() };
    let pdf_empty = export_pdf(&empty_doc, &fonts, &PdfOptions::default()).unwrap();

    // Слайд только с аудио: значок аудио в PDF скрыт (как в Keynote 14) → нет дополнительных картинок/фигур.
    let mut audio_p = empty_p.clone();
    let mut audio_media = MediaLibrary::default();
    let aud_id = audio_media.insert_with_duration(sample_mp3(), "audio/mpeg", None, Some(3000));
    Arc::make_mut(&mut audio_p.slides[0]).objects = vec![SlideObject::audio(Frame::new(800.0, 400.0, 126.0, 126.0), AudioObject::new(aud_id))];
    let pdf_audio = export_pdf(&Document { presentation: audio_p, media: audio_media }, &fonts, &PdfOptions::default()).unwrap();
    assert_eq!(pdf_audio.len(), pdf_empty.len(), "значок аудио не должен попадать в PDF");

    // Слайд с видео и PNG-постером (плюс тегирование с описанием).
    let mut vid_p = empty_p;
    let mut vid_media = MediaLibrary::default();
    let vid_id = vid_media.insert_with_duration(sample_mp4(), "video/mp4", Some((640, 360)), Some(3000));
    let poster_id = vid_media.insert(png, "image/png", Some((16, 12)));
    let mut v = VideoObject::new(vid_id);
    v.poster = Some(poster_id);
    v.description = "Постер видео".into();
    Arc::make_mut(&mut vid_p.slides[0]).objects = vec![SlideObject::video(Frame::new(200.0, 150.0, 640.0, 360.0), v)];
    let pdf_video = export_pdf(&Document { presentation: vid_p, media: vid_media }, &fonts, &PdfOptions { tagged: true, ..Default::default() }).unwrap();
    assert!(pdf_video.starts_with(b"%PDF-"));
    assert!(pdf_video.len() > pdf_empty.len(), "PDF с постером видео должен быть больше пустого");
    let lp = lopdf::Document::load_mem(&pdf_video).unwrap();
    let has_image = lp
        .objects
        .values()
        .filter_map(|o| o.as_stream().ok())
        .any(|s| s.dict.get(b"Subtype").and_then(|v| v.as_name()).map(|n| n == b"Image").unwrap_or(false));
    assert!(has_image, "в PDF должен быть встроен постер видео");
    let has_alt = lp
        .objects
        .values()
        .filter_map(|o| o.as_dict().ok())
        .filter_map(|d| d.get(b"Alt").ok().and_then(|a| lopdf::decode_text_string(a).ok()))
        .any(|alt| alt == "Постер видео");
    assert!(has_alt, "в tagged PDF должно сохраняться описание видео");
}

#[test]
fn pptx_export_warns_after_transition_only_for_media_and_deduplicates_across_slides() {
    let mut media = MediaLibrary::default();
    let vid_id = media.insert_with_duration(sample_mp4(), "video/mp4", Some((640, 360)), Some(3000));
    let v_obj = SlideObject::video(Frame::new(100.0, 100.0, 640.0, 360.0), VideoObject::new(vid_id));
    let v_oid = v_obj.id.clone();

    // 1. Десять слайдов подряд с автостартом видео «После перехода» без ведущей сборки
    //    → строка в отчёте сворачивается в одну (не 10 повторов).
    {
        let mut p10 = new_presentation(default_theme());
        let layout = p10.slides[0].layout.clone();
        p10.slides.clear();
        for _ in 0..10 {
            let mut s = Slide::new(layout.clone());
            let obj = SlideObject::video(Frame::new(100.0, 100.0, 640.0, 360.0), VideoObject::new(v_obj.media_refs()[0].clone()));
            let oid = obj.id.clone();
            s.objects = vec![obj];
            s.set_media_start_on_click(&oid, true, false);
            p10.slides.push(Arc::new(s));
        }
        let (_, rep) = export_pptx_with_report(&Document { presentation: p10, media: media.clone() }).unwrap();
        let matched: Vec<_> = rep
            .warnings
            .iter()
            .filter(|w| w.contains("После перехода") && w.contains("без ведущей сборки"))
            .collect();
        assert_eq!(matched.len(), 1, "одинаковая строка с 10 слайдов должна свернуться в одну: {:?}", rep.warnings);
    }

    // 2. Обычная (не медиа) первая сборка «После перехода» — в PowerPoint и так стартует при показе слайда,
    //    предупреждения быть не должно.
    {
        let mut p_shape = new_presentation(default_theme());
        let sh = SlideObject::shape(Frame::new(100.0, 100.0, 300.0, 200.0), ShapeGeometry::Rectangle, Fill::None);
        let sh_id = sh.id.clone();
        let s = Arc::make_mut(&mut p_shape.slides[0]);
        s.objects = vec![sh];
        s.builds = vec![Build {
            id: BuildId::from("b_shape_auto"),
            object: sh_id,
            phase: BuildPhase::In,
            effect: BuildEffect::Dissolve,
            trigger: BuildTrigger::AfterPrevious { delay_ms: 0 },
            duration_ms: 500,
            delivery: BuildDelivery::AllAtOnce,
            range: None,
            text_animation: None,
        }];
        let (_, rep) = export_pptx_with_report(&Document { presentation: p_shape, media: MediaLibrary::default() }).unwrap();
        assert!(
            !rep.warnings.iter().any(|w| w.contains("После перехода")),
            "для обычной не-медиа анимации предупреждения быть не должно: {:?}",
            rep.warnings
        );
    }

    // 3. Ведущая клик-сборка, затем StartMovie «После сборки 1» → предупреждения нет.
    {
        let mut p_lead = new_presentation(default_theme());
        let s = Arc::make_mut(&mut p_lead.slides[0]);
        s.objects = vec![v_obj];
        s.builds = vec![Build {
            id: BuildId::from("b_lead"),
            object: v_oid.clone(),
            phase: BuildPhase::In,
            effect: BuildEffect::Dissolve,
            trigger: BuildTrigger::OnClick,
            duration_ms: 500,
            delivery: BuildDelivery::AllAtOnce,
            range: None,
            text_animation: None,
        }];
        s.set_media_start_on_click(&v_oid, true, false);
        let (_, rep) = export_pptx_with_report(&Document { presentation: p_lead, media }).unwrap();
        assert!(
            !rep.warnings.iter().any(|w| w.contains("После перехода")),
            "при ведущей сборке предупреждения быть не должно: {:?}",
            rep.warnings
        );
    }
}

#[test]
fn web_video_exports_as_linked_image_with_warning_and_round_trips_safely() {
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let poster_img = image::RgbaImage::from_pixel(64, 36, image::Rgba([30, 120, 210, 255]));
    let mut poster_bytes = Vec::new();
    poster_img.write_to(&mut std::io::Cursor::new(&mut poster_bytes), image::ImageFormat::Png).unwrap();
    let pid = media.insert(poster_bytes, "image/png", Some((64, 36)));

    let mut wv = WebVideoObject::from_parsed(parse_web_video_url("https://youtu.be/dQw4w9WgXcQ?t=45").unwrap());
    wv.title = Some("Пример".into());
    wv.author = Some("Rick Astley".into());
    wv.load_on_click = false;
    wv.poster = Some(pid);
    wv.description = "Описание ролика".into();
    let mut obj = SlideObject::web_video(Frame::new(200.0, 120.0, 640.0, 360.0), wv);
    obj.apply_image_style(&builtin_image_styles()[5]);
    Arc::make_mut(&mut p.slides[0]).objects = vec![obj];

    let (bytes, rep) = export_pptx_with_report(&Document { presentation: p, media }).unwrap();
    assert!(
        rep.warnings.iter().any(|w| w.contains("Видео из интернета были преобразованы в изображения со ссылками")),
        "должно быть предупреждение совместимости Keynote: {:?}",
        rep.warnings
    );

    // Проверить внешний hyperlink в rels и a:hlinkClick на слайде.
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let mut slide_xml = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("ppt/slides/slide1.xml").unwrap(), &mut slide_xml).unwrap();
    let mut rels_xml = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("ppt/slides/_rels/slide1.xml.rels").unwrap(), &mut rels_xml).unwrap();
    assert!(slide_xml.contains("<a:hlinkClick"), "{slide_xml}");
    assert!(rels_xml.contains("TargetMode=\"External\"") && rels_xml.contains("https://www.youtube.com/watch?v=dQw4w9WgXcQ&amp;t=45s"), "{rels_xml}");

    // Обратный импорт восстанавливает WebVideoObject с теми же полями.
    let (back, _) = import_pptx(&bytes).unwrap();
    let ObjectContent::WebVideo(back_wv) = &back.presentation.slides[0].objects[0].content else {
        panic!("ожидали WebVideo после обратного импорта: {:?}", back.presentation.slides[0].objects[0].content);
    };
    assert_eq!(back_wv.provider, WebVideoProvider::YouTube);
    assert_eq!(back_wv.video_id, "dQw4w9WgXcQ");
    assert_eq!(back_wv.start_sec, Some(45));
    assert_eq!(back_wv.title.as_deref(), Some("Пример"));
    assert_eq!(back_wv.author.as_deref(), Some("Rick Astley"));
    assert!(!back_wv.load_on_click);
    assert_eq!(back_wv.description, "Описание ролика");
    assert!(back_wv.poster.is_some());

    // Поддельный PPTX с чужим хостом в mk:webVideo должен безопасно деградировать в обычную картинку.
    let mut tampered = Vec::new();
    {
        let mut zin = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
        let mut zout = zip::ZipWriter::new(std::io::Cursor::new(&mut tampered));
        for i in 0..zin.len() {
            let mut f = zin.by_index(i).unwrap();
            let name = f.name().unwrap().to_string();
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut f, &mut data).unwrap();
            if name == "ppt/slides/slide1.xml" {
                let s = String::from_utf8(data).unwrap().replace("https://www.youtube.com/watch?v=dQw4w9WgXcQ&amp;t=45s", "https://evil.example.com/phish");
                data = s.into_bytes();
            }
            zout.start_file(&name, zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut zout, &data).unwrap();
        }
        zout.finish().unwrap();
    }
    let (back_tampered, _) = import_pptx(&tampered).unwrap();
    assert!(
        matches!(back_tampered.presentation.slides[0].objects[0].content, ObjectContent::Image(_)),
        "недопустимый URL в mk:webVideo не должен становиться WebVideo"
    );

    // Слишком длинные `title` и `author` в PPTX обрезаются при импорте до MAX_WEB_VIDEO_META_CHARS.
    let long_title = "З".repeat(450);
    let long_author = "А".repeat(420);
    let mut oversized = Vec::new();
    {
        let mut zin = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
        let mut zout = zip::ZipWriter::new(std::io::Cursor::new(&mut oversized));
        for i in 0..zin.len() {
            let mut f = zin.by_index(i).unwrap();
            let name = f.name().unwrap().to_string();
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut f, &mut data).unwrap();
            if name == "ppt/slides/slide1.xml" {
                let s = String::from_utf8(data)
                    .unwrap()
                    .replace("title=\"Пример\"", &format!("title=\"{long_title}\""))
                    .replace("author=\"Rick Astley\"", &format!("author=\"{long_author}\""));
                data = s.into_bytes();
            }
            zout.start_file(&name, zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut zout, &data).unwrap();
        }
        zout.finish().unwrap();
    }
    let (back_long, _) = import_pptx(&oversized).unwrap();
    let ObjectContent::WebVideo(clamped_wv) = &back_long.presentation.slides[0].objects[0].content else {
        panic!("ожидали WebVideo с обрезанными метаданными");
    };
    assert_eq!(clamped_wv.title.as_deref().unwrap().chars().count(), MAX_WEB_VIDEO_META_CHARS);
    assert_eq!(clamped_wv.author.as_deref().unwrap().chars().count(), MAX_WEB_VIDEO_META_CHARS);
}

/// Поддельный цветовой профиль: кодировщик его не проверяет, нужен только сегмент APP2 «ICC_PROFILE» в выходе.
const FAKE_ICC: &[u8] = b"fake display p3 profile for the test";

fn has_icc(jpeg: &[u8]) -> bool {
    jpeg.windows(12).any(|w| w == b"ICC_PROFILE\0")
}

/// Снимок с телефона: пиксели лежат боком (30×50), EXIF Orientation = 6 ставит его прямо (50×30).
fn sideways_photo_jpeg() -> Vec<u8> {
    let stored = image::RgbImage::from_fn(30, 50, |x, y| image::Rgb([(x * 8) as u8, (y * 5) as u8, 90]));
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
fn pptx_export_puts_exif_rotated_photo_upright() {
    // PowerPoint и Keynote по-разному читают EXIF, поэтому в файл кладём уже прямые пиксели без поворота.
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let id = media.insert(sideways_photo_jpeg(), "image/jpeg", Some((50, 30)));
    Arc::make_mut(&mut p.slides[0]).objects.push(SlideObject::image(Frame::new(10.0, 10.0, 250.0, 150.0), id));
    let (bytes, _) = export_pptx_with_report(&Document { presentation: p, media }).unwrap();

    let mut z = ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let names: Vec<String> = (0..z.len()).map(|i| z.by_index(i).unwrap().name().unwrap().into_owned()).filter(|n| n.starts_with("ppt/media/")).collect();
    assert_eq!(names.len(), 1, "{names:?}");
    let mut part = Vec::new();
    z.by_name(&names[0]).unwrap().read_to_end(&mut part).unwrap();
    assert_eq!(mk_model::jpeg_orientation(&part).unwrap_or(1), 1, "поворот уже применён");
    let img = image::load_from_memory(&part).unwrap();
    assert_eq!((img.width(), img.height()), (50, 30), "стороны прямые, как рамка");
    assert!(has_icc(&part), "цветовой профиль снимка сохранён");
}
