//! Переход у нас — у слайда, с которого уходим (как у Keynote). В PPTX `p:transition` слайда —
//! эффект входа в него, а `advTm` — когда слайд сам сменяется. Экспорт и импорт сдвигают эффект
//! на соседний показываемый слайд; что PowerPoint не сыграет, MyKeynote хранит в своём расширении.
mod common;

use common::*;
use mk_interop::{export_pptx, export_pptx_with_report, import_pptx};
use mk_model::*;
use std::io::{Read, Write};

fn parts(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut f = zip.by_index(i).unwrap();
            let mut v = Vec::new();
            f.read_to_end(&mut v).unwrap();
            (f.name().unwrap().to_string(), v)
        })
        .collect()
}

fn rezip(parts: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut w = zip::ZipWriter::new(&mut buf);
    for (name, data) in parts {
        w.start_file(name.as_str(), zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap();
    buf.into_inner()
}

fn slide_part(bytes: &[u8], n: usize) -> String {
    let name = format!("ppt/slides/slide{n}.xml");
    let (_, data) = parts(bytes).into_iter().find(|(p, _)| *p == name).unwrap();
    String::from_utf8(data).unwrap()
}

fn t(effect: TransitionEffect, trigger: TransitionTrigger) -> Option<Transition> {
    Some(Transition { effect, duration_ms: 900, trigger })
}

/// Четыре слайда: у первого — сдвиг влево с автосменой, второй пропущен (стирание вверх),
/// у третьего — растворение, у последнего — масштаб.
fn four_slides(loop_show: bool) -> Document {
    let mut doc = sample_document();
    let effects = [
        t(TransitionEffect::Push { direction: Direction::Left }, TransitionTrigger::Automatic { delay_ms: 1500 }),
        t(TransitionEffect::Wipe { direction: Direction::Up }, TransitionTrigger::OnClick),
        t(TransitionEffect::Dissolve, TransitionTrigger::OnClick),
        t(TransitionEffect::Zoom { motion: ZoomMotion::Out, bounce: false }, TransitionTrigger::OnClick),
    ];
    doc.presentation.slides = effects
        .into_iter()
        .enumerate()
        .map(|(i, transition)| {
            let mut s = Slide::new("blank".into());
            s.skipped = i == 1;
            s.transition = transition;
            s.into()
        })
        .collect();
    doc.presentation.show.loop_show = loop_show;
    doc
}

fn transitions(doc: &Document) -> Vec<Option<Transition>> {
    doc.presentation.slides.iter().map(|s| s.transition.clone()).collect()
}

#[test]
fn powerpoint_gets_the_effect_on_the_slide_we_enter_and_the_timing_on_the_slide_we_leave() {
    let bytes = export_pptx(&four_slides(false)).unwrap();
    let first = slide_part(&bytes, 1);
    assert!(first.contains("advTm=\"1500\"") && !first.contains("<p:push"), "первый слайд сам сменяется, но в него не входят: {first}");
    let third = slide_part(&bytes, 3);
    assert!(third.contains("<p:push dir=\"l\""), "в третий входят с первого: пропущенный между ними не играет: {third}");
    let fourth = slide_part(&bytes, 4);
    assert!(fourth.contains("<p:fade"), "в четвёртый входят растворением третьего: {fourth}");

    let looped = export_pptx(&four_slides(true)).unwrap();
    assert!(slide_part(&looped, 1).contains("<p:zoom"), "при повторе в первый входят с последнего");
}

#[test]
fn our_file_keeps_every_transition_on_its_slide() {
    for loop_show in [false, true] {
        let doc = four_slides(loop_show);
        let (back, report) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
        assert_eq!(transitions(&back), transitions(&doc), "повтор {loop_show}");
        assert!(!report.skipped.iter().any(|s| s.contains("переход")), "повтор {loop_show}: {:?}", report.skipped);
    }
}

#[test]
fn export_report_names_transitions_powerpoint_does_not_play() {
    let (_, report) = export_pptx_with_report(&four_slides(false)).unwrap();
    let on = |n: usize| report.warnings.iter().any(|s| s.starts_with(&format!("Слайд {n}:")) && s.contains("PowerPoint не сыграет"));
    assert!(on(2) && on(4) && !on(1) && !on(3), "{:?}", report.warnings);

    let (_, report) = export_pptx_with_report(&four_slides(true)).unwrap();
    let on = |n: usize| report.warnings.iter().any(|s| s.starts_with(&format!("Слайд {n}:")) && s.contains("PowerPoint не сыграет"));
    assert!(on(2) && !on(4), "при повторе переход последнего играет: {:?}", report.warnings);
}

/// Чужой файл: переходы входа и смена по времени — как пишет PowerPoint.
fn foreign(loop_show: bool) -> Vec<u8> {
    let mut doc = four_slides(loop_show);
    for s in &mut doc.presentation.slides {
        std::sync::Arc::make_mut(s).transition = None;
    }
    let incoming = [
        "<p:transition advClick=\"0\" advTm=\"2000\"><p:push dir=\"l\"/></p:transition>",
        "<p:transition><p:wipe dir=\"u\"/></p:transition>",
        "<p:transition spd=\"slow\"><p:cover dir=\"r\"/></p:transition>",
        "<p:transition><p:zoom/></p:transition>",
    ];
    let mut ps = parts(&export_pptx(&doc).unwrap());
    for (name, data) in &mut ps {
        if let Some(n) = name.strip_prefix("ppt/slides/slide").and_then(|r| r.strip_suffix(".xml")).and_then(|r| r.parse::<usize>().ok()) {
            let xml = String::from_utf8(data.clone()).unwrap();
            assert!(!xml.contains("<p:transition"), "{xml}");
            *data = xml.replacen("</p:clrMapOvr>", &format!("</p:clrMapOvr>{}", incoming[n - 1]), 1).into_bytes();
        }
    }
    rezip(&ps)
}

#[test]
fn powerpoint_file_moves_each_effect_to_the_slide_we_leave() {
    let (doc, report) = import_pptx(&foreign(false)).unwrap();
    let got = transitions(&doc);
    assert_eq!(got[0], Some(Transition { effect: TransitionEffect::MoveIn { direction: Direction::Right }, duration_ms: 1000, trigger: TransitionTrigger::Automatic { delay_ms: 2000 } }), "эффект третьего, время — своё");
    assert_eq!(got[1], None, "у пропущенного переход не играет");
    assert_eq!(got[2].as_ref().map(|t| t.effect.clone()), Some(TransitionEffect::Zoom { motion: ZoomMotion::Out, bounce: false }), "у PowerPoint без dir — «Наружу»");
    assert_eq!(got[3], None, "без повтора с последнего никуда не уходят");
    let lost = |n: usize| report.skipped.iter().any(|s| s.starts_with(&format!("Слайд {n}:")) && s.contains("переход"));
    assert!(lost(1) && lost(2) && !lost(3) && !lost(4), "{:?}", report.skipped);

    let (doc, report) = import_pptx(&foreign(true)).unwrap();
    let got = transitions(&doc);
    assert_eq!(got[3].as_ref().map(|t| t.effect.clone()), Some(TransitionEffect::Push { direction: Direction::Left }), "при повторе вход в первый — уход с последнего");
    assert!(!report.skipped.iter().any(|s| s.starts_with("Слайд 1:") && s.contains("переход")), "{:?}", report.skipped);
}
