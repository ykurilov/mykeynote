//! «Жалюзи», «Зеркально», «Кручение и масштабирование» (замер K80) в PPTX: жалюзи — родным
//! эффектом PowerPoint туда и обратно, остальные — ближайшим, с предупреждением.
mod common;

use std::sync::Arc;

use common::*;
use mk_interop::{export_pptx_with_report, import_pptx};
use mk_model::*;

fn doc_with(effect: BuildEffect) -> (Document, usize) {
    let mut doc = sample_document();
    let mut slide = Slide::new("blank".into());
    let obj = SlideObject::shape(Frame::new(100.0, 300.0, 800.0, 200.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(0x0a, 0x84, 0xff)));
    slide.builds = vec![Build {
        id: BuildId::random(),
        object: obj.id.clone(),
        phase: BuildPhase::In,
        duration_ms: 1000,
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

fn export(effect: BuildEffect) -> (Vec<u8>, String, Vec<String>, usize) {
    let (doc, n) = doc_with(effect);
    let (bytes, report) = export_pptx_with_report(&doc).unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut zip.by_name(&format!("ppt/slides/slide{n}.xml")).unwrap(), &mut xml).unwrap();
    drop(zip);
    (bytes, xml, report.warnings, n)
}

#[test]
fn blinds_are_powerpoint_blinds_and_come_back() {
    let (bytes, xml, warnings, n) = export(BuildEffect::Blinds { direction: Direction::Left });
    assert!(xml.contains(r#"presetID="3""#) && xml.contains(r#"presetSubtype="5""#), "вертикальные жалюзи");
    assert!(xml.contains(r#"filter="blinds(vertical)""#));
    assert!(!warnings.iter().any(|w| w.contains("Жалюзи")), "{warnings:?}");
    let (back, _) = import_pptx(&bytes).unwrap();
    assert_eq!(back.presentation.slides[n - 1].builds[0].effect, BuildEffect::Blinds { direction: Direction::Left });
    let (bytes, xml, _, n) = export(BuildEffect::Blinds { direction: Direction::Down });
    assert!(xml.contains(r#"presetSubtype="10""#) && xml.contains(r#"filter="blinds(horizontal)""#), "горизонтальные жалюзи");
    let (back, _) = import_pptx(&bytes).unwrap();
    assert_eq!(back.presentation.slides[n - 1].builds[0].effect, BuildEffect::Blinds { direction: Direction::Down });
}

#[test]
fn mirror_and_spin_and_scale_are_replaced_with_a_warning() {
    let (_, xml, warnings, _) = export(BuildEffect::Mirror { direction: Direction::Right, bounce: true });
    assert!(xml.contains(r#"presetID="10""#), "«Зеркально» — «Растворение»");
    assert!(warnings.iter().any(|w| w.ends_with("Анимация «Зеркально» в PowerPoint заменена «Растворением».")), "{warnings:?}");
    let (_, xml, warnings, _) = export(BuildEffect::Cube { direction: Direction::Right, bounce: true });
    assert!(xml.contains(r#"presetID="10""#), "«Куб» — «Растворение»");
    assert!(warnings.iter().any(|w| w.ends_with("Анимация «Куб» в PowerPoint заменена «Растворением».")), "{warnings:?}");
    let (_, xml, warnings, _) = export(BuildEffect::SpinAndScale { clockwise: true });
    assert!(xml.contains(r#"presetID="53""#), "«Кручение и масштабирование» — «Масштаб»");
    assert!(warnings.iter().any(|w| w.ends_with("Анимация «Кручение и масштабирование» в PowerPoint заменена «Масштабом».")), "{warnings:?}");
}

/// Сторону полос PowerPoint не хранит — об этом предупреждение при записи.
#[test]
fn blinds_direction_lost_in_powerpoint_is_reported() {
    let (_, _, warnings, _) = export(BuildEffect::Blinds { direction: Direction::Right });
    assert!(warnings.iter().any(|w| w.contains("«Жалюзи» «Слева направо»")), "{warnings:?}");
    let (_, _, warnings, _) = export(BuildEffect::Blinds { direction: Direction::Up });
    assert!(warnings.iter().any(|w| w.contains("«Жалюзи» «Снизу вверх»")), "{warnings:?}");
    let (_, _, warnings, _) = export(BuildEffect::Blinds { direction: Direction::Left });
    assert!(!warnings.iter().any(|w| w.contains("Жалюзи")), "{warnings:?}");
}
