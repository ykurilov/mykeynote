//! Действия объекта в PPTX: путь, поворот, масштаб, прозрачность, акценты —
//! туда (p:timing) и обратно.
mod common;

use std::sync::Arc;

use common::*;
use mk_interop::{export_pptx, import_pptx};
use mk_model::*;

fn action(object: &ObjectId, effect: BuildEffect, trigger: BuildTrigger) -> Build {
    Build { id: BuildId::random(), object: object.clone(), phase: BuildPhase::Action, effect, trigger, duration_ms: 1200, delivery: BuildDelivery::AllAtOnce, range: None, text_animation: None }
}

fn doc_with_actions() -> Document {
    let mut doc = sample_document();
    let mut slide = (*doc.presentation.slides[0]).clone();
    let shape = SlideObject::shape(Frame::new(200.0, 300.0, 200.0, 100.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(0, 120, 255)));
    let id = shape.id.clone();
    slide.objects.push(shape);
    slide.builds = vec![
        Build { id: BuildId::random(), object: id.clone(), phase: BuildPhase::In, effect: BuildEffect::Dissolve, trigger: BuildTrigger::OnClick, duration_ms: 500, delivery: BuildDelivery::AllAtOnce, range: None, text_animation: None },
        action(
            &id,
            BuildEffect::Move { points: vec![PathPoint { x: 480.0, y: -120.0 }, PathPoint { x: 960.0, y: 0.0 }], curved: true, align_to_path: false, acceleration: Acceleration::EaseIn },
            BuildTrigger::OnClick,
        ),
        action(&id, BuildEffect::Move { points: vec![PathPoint { x: 0.0, y: 240.0 }], curved: false, align_to_path: false, acceleration: Acceleration::None }, BuildTrigger::AfterPrevious { delay_ms: 200 }),
        action(&id, BuildEffect::Rotate { degrees: -405.0, acceleration: Acceleration::EaseInOut }, BuildTrigger::WithPrevious),
        action(&id, BuildEffect::Resize { percent: 150.0, acceleration: Acceleration::EaseOut }, BuildTrigger::OnClick),
        action(&id, BuildEffect::Opacity { opacity: 0.25, acceleration: Acceleration::EaseInOut }, BuildTrigger::OnClick),
    ];
    for kind in [Emphasis::Pulse, Emphasis::Blink, Emphasis::Jiggle, Emphasis::Bounce, Emphasis::Flip, Emphasis::Pop] {
        slide.builds.push(action(&id, BuildEffect::Emphasis { kind }, BuildTrigger::OnClick));
    }
    doc.presentation.slides[0] = Arc::new(slide);
    doc
}

fn slide1_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("ppt/slides/slide1.xml").unwrap(), &mut s).unwrap();
    s
}

#[test]
fn actions_are_written_as_powerpoint_effects() {
    let xml = slide1_xml(&export_pptx(&doc_with_actions()).unwrap());
    assert!(xml.contains(r#"presetClass="path""#) && xml.contains("<p:animMotion"), "путь — траектория: {xml}");
    assert!(xml.contains(r#"<p:animRot by="-24300000""#), "поворот −405° в 1/60000 градуса");
    assert!(xml.contains(r#"<p:by x="150000" y="150000"/>"#), "масштаб 150 %");
    assert!(xml.contains(r#"presetID="9" presetClass="emph""#), "прозрачность — «Прозрачность»");
    assert!(xml.contains(r#"presetID="26" presetClass="emph""#), "импульс — «Пульсация»");
}

#[test]
fn actions_come_back_from_pptx() {
    let doc = doc_with_actions();
    let (back, report) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    assert!(report.skipped.is_empty(), "свои действия не теряются: {:?}", report.skipped);
    let (a, b) = (&doc.presentation.slides[0].builds, &back.presentation.slides[0].builds);
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b) {
        assert_eq!((x.phase, &x.trigger, x.duration_ms), (y.phase, &y.trigger, y.duration_ms), "{:?}", x.effect);
        match (&x.effect, &y.effect) {
            (BuildEffect::Move { points: pa, curved: ca, acceleration: ea, .. }, BuildEffect::Move { points: pb, curved: cb, acceleration: eb, .. }) => {
                assert_eq!((ca, ea), (cb, eb));
                assert_eq!(pa.len(), pb.len(), "точки пути");
                for (p, q) in pa.iter().zip(pb) {
                    assert!((p.x - q.x).abs() < 0.5 && (p.y - q.y).abs() < 0.5, "{p:?} / {q:?}");
                }
            }
            (e, f) => assert_eq!(e, f),
        }
    }
}
