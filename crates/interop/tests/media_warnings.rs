use mk_interop::{export_pdf, export_pptx_with_report, PdfOptions};
use mk_model::*;
use mk_render::FontLibrary;
use mk_themes::{default_theme, new_presentation};

#[test]
fn pptx_export_reports_only_unsupported_media_features_and_pdf_renders_video_without_poster() {
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let vid_id = media.insert_with_duration(b"\x00\x00\x00\x14ftypisom\x00\x00\x00\x00isom".to_vec(), "video/mp4", Some((1280, 720)), Some(4000));
    let aud_id = media.insert_with_duration(b"ID3\x03\x00\x00\x00\x00\x00\x00".to_vec(), "audio/mpeg", None, Some(3000));

    let mut video = VideoObject::new(vid_id);
    video.repeat = MediaRepeat::LoopBackAndForth;
    let mut audio = AudioObject::new(aud_id);
    audio.repeat = MediaRepeat::LoopBackAndForth;

    let slide = std::sync::Arc::make_mut(&mut p.slides[0]);
    slide.objects = vec![
        SlideObject::video(Frame::new(100.0, 100.0, 640.0, 360.0), video),
        SlideObject::audio(Frame::new(900.0, 480.0, 126.0, 126.0), audio),
    ];
    let doc = Document { presentation: p, media };

    // PPTX: видео и аудио переносятся, предупреждение только про «туда-обратно».
    let (pptx, report) = export_pptx_with_report(&doc).unwrap();
    assert!(!pptx.is_empty());
    assert!(report.warnings.iter().any(|w| w.contains("туда-обратно") && w.contains("видео")), "{:?}", report.warnings);
    assert!(report.warnings.iter().any(|w| w.contains("туда-обратно") && w.contains("аудио")), "{:?}", report.warnings);
    assert!(!report.warnings.iter().any(|w| w.contains("не переносится")), "{:?}", report.warnings);

    // PDF: видео без постера (честная заглушка) и аудио экспортируются в валидный PDF без ошибок.
    let fonts = FontLibrary::bundled_only();
    let pdf = export_pdf(&doc, &fonts, &PdfOptions::default()).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
}
