//! Текстовые эффекты Keynote («Клавиатура», «Мерцание», «Сверкание») в PPTX: по буквам,
//! ближайшим эффектом PowerPoint и с предупреждением, чем заменены.
mod common;

use std::sync::Arc;

use common::*;
use mk_interop::export_pptx_with_report;
use mk_model::*;

fn keyboard() -> BuildEffect {
    BuildEffect::Keyboard { order: TextOrder::Forward, cursor: true }
}

/// Документ, где у текста «Печатная машинка» одно появление с эффектом `effect`.
fn doc_with(effect: BuildEffect) -> (Document, usize) {
    let mut doc = sample_document();
    let mut slide = Slide::new("blank".into());
    let obj = SlideObject::text(Frame::new(100.0, 300.0, 800.0, 200.0), TextContent::new(TextRole::Body, "Печатная машинка"));
    slide.builds = vec![Build {
        id: BuildId::random(),
        object: obj.id.clone(),
        phase: BuildPhase::In,
        duration_ms: effect.keynote_default_ms().unwrap_or(1000),
        effect,
        trigger: BuildTrigger::OnClick,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    }];
    slide.objects.push(obj);
    doc.presentation.slides.push(Arc::new(slide));
    let n = doc.presentation.slides.len();
    (doc, n)
}

fn export(effect: BuildEffect) -> (String, Vec<String>, usize) {
    let (doc, n) = doc_with(effect);
    let (bytes, report) = export_pptx_with_report(&doc).unwrap();
    (unzip_entry(&bytes, &format!("ppt/slides/slide{n}.xml")), report.warnings, n)
}

fn unzip_entry(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    std::io::Read::read_to_string(&mut zip.by_name(name).unwrap(), &mut s).unwrap();
    s
}

#[test]
fn keynote_text_effects_go_to_pptx_letter_by_letter() {
    for effect in [keyboard(), BuildEffect::Shimmer, BuildEffect::Sparkle { direction: Direction::Right }] {
        let (xml, _, _) = export(effect.clone());
        assert!(xml.contains(r#"<p:iterate type="lt">"#), "{effect:?}: по буквам — p:iterate type=lt");
    }
}

#[test]
fn keynote_text_effects_use_the_closest_powerpoint_preset() {
    let (xml, _, _) = export(keyboard());
    assert!(xml.contains(r#"presetID="53""#) && xml.contains(r#"presetSubtype="16""#), "«Клавиатура» — «Масштаб»");
    let (xml, _, _) = export(BuildEffect::Shimmer);
    assert!(xml.contains(r#"presetID="10""#), "«Мерцание» — «Растворение»");
    let (xml, _, _) = export(BuildEffect::Sparkle { direction: Direction::Right });
    assert!(xml.contains(r#"presetID="22""#) && xml.contains(r#"presetSubtype="8""#), "«Сверкание» слева направо — «Стирание» слева");
    let (xml, _, _) = export(BuildEffect::Sparkle { direction: Direction::Up });
    assert!(xml.contains(r#"presetID="22""#) && xml.contains(r#"presetSubtype="4""#), "«Сверкание» снизу вверх — «Стирание» снизу");
    let (xml, _, _) = export(BuildEffect::Drift { direction: Direction::Right });
    assert!(xml.contains(r#"presetID="2""#) && xml.contains(r#"presetSubtype="8""#), "«Дрейф» слева направо — «Вылет» слева");
}

#[test]
fn keynote_text_effects_are_reported_with_their_replacement() {
    let cases = [
        (keyboard(), "Анимация «Клавиатура» в PowerPoint заменена «Масштабом», курсор не переносится."),
        (BuildEffect::Keyboard { order: TextOrder::Forward, cursor: false }, "Анимация «Клавиатура» в PowerPoint заменена «Масштабом»."),
        (BuildEffect::Shimmer, "Анимация «Мерцание» в PowerPoint заменена «Растворением»."),
        (BuildEffect::Sparkle { direction: Direction::Left }, "Анимация «Сверкание» в PowerPoint заменена «Стиранием»."),
        (BuildEffect::Orbital, "Анимация «По кругу» в PowerPoint заменена «Масштабом»."),
        (BuildEffect::Drift { direction: Direction::Right }, "Анимация «Дрейф» в PowerPoint заменена «Вылетом»: объект остаётся на слайде, а не уплывает."),
    ];
    for (effect, line) in cases {
        let (_, w, n) = export(effect);
        assert!(w.iter().any(|s| s.starts_with(&format!("Слайд {n}:")) && s.ends_with(line)), "{line}: {w:?}");
    }
}

#[test]
fn keyboard_backward_types_from_the_last_letter_in_pptx() {
    let (xml, _, _) = export(BuildEffect::Keyboard { order: TextOrder::Backward, cursor: true });
    assert!(xml.contains(r#"<p:iterate type="lt" backwards="1">"#), "«Назад» — p:iterate backwards: {xml}");
    let (xml, _, _) = export(keyboard());
    assert!(!xml.contains("backwards"), "«Вперед» — без backwards");
}
