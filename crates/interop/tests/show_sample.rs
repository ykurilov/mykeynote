//! Образец для живой проверки показа: переходы, появления, пропущенный слайд,
//! заметки. Пишет файл .mykey по пути из `MK_SHOW_SAMPLE`. Запуск: `--ignored`.
use std::sync::Arc;

use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn text(t: &str, frame: Frame, size: f64, bullets: bool) -> SlideObject {
    let mut c = TextContent::new(TextRole::Body, t);
    c.char_style.font_size = Some(size);
    if !bullets {
        c.paragraph_style.bullet = Some(Bullet::None);
    }
    SlideObject::text(frame, c)
}

fn build(object: &ObjectId, effect: BuildEffect, trigger: BuildTrigger, delivery: BuildDelivery) -> Build {
    Build { id: BuildId::random(), object: object.clone(), phase: BuildPhase::In, effect, trigger, duration_ms: 600, delivery, range: None, text_animation: None }
}

fn transition(effect: TransitionEffect) -> Option<Transition> {
    Some(Transition { effect, duration_ms: 900, trigger: TransitionTrigger::OnClick })
}

#[test]
#[ignore]
fn write_show_sample() {
    let Ok(path) = std::env::var("MK_SHOW_SAMPLE") else { return };
    let mut p = new_presentation(default_theme());
    p.title = "Проверка показа".into();

    let mut s1 = Slide::new(layout_ids::BLANK.into());
    let title = text("Проверка показа", Frame::new(120.0, 100.0, 1680.0, 160.0), 96.0, false);
    let list = text("Первый пункт\nВторой пункт\nТретий пункт", Frame::new(120.0, 360.0, 1200.0, 400.0), 56.0, true);
    s1.builds.push(build(&list.id, BuildEffect::MoveIn { direction: Direction::Right, bounce: true }, BuildTrigger::OnClick, BuildDelivery::ByParagraph));
    s1.notes = "Сказать про цель показа.\nПотом щёлкнуть три раза.".into();
    s1.objects = vec![title, list];

    let mut s2 = Slide::new(layout_ids::BLANK.into());
    let circle = SlideObject::shape(Frame::new(660.0, 240.0, 600.0, 600.0), ShapeGeometry::Ellipse, Fill::solid(Color::rgb(255, 140, 0)));
    let label = text("Сдвиг влево, круг появляется сам", Frame::new(120.0, 80.0, 1680.0, 120.0), 64.0, false);
    s2.builds.push(build(&circle.id, BuildEffect::Scale, BuildTrigger::AfterPrevious { delay_ms: 300 }, BuildDelivery::AllAtOnce));
    s2.transition = transition(TransitionEffect::Push { direction: Direction::Left });
    s2.notes = "Круг увеличивается без щелчка.".into();
    s2.objects = vec![label, circle];

    let mut s3 = Slide::new(layout_ids::BLANK.into());
    s3.objects = vec![text("ЭТОТ СЛАЙД ПРОПУЩЕН", Frame::new(120.0, 400.0, 1680.0, 200.0), 96.0, false)];
    s3.skipped = true;

    let mut s4 = Slide::new(layout_ids::BLANK.into());
    s4.objects = vec![text("Увеличение", Frame::new(120.0, 400.0, 1680.0, 200.0), 120.0, false)];
    s4.transition = transition(TransitionEffect::Zoom { motion: ZoomMotion::Up, bounce: false });
    s4.background = Some(Fill::solid(Color::rgb(20, 40, 90)));

    let mut s5 = Slide::new(layout_ids::BLANK.into());
    s5.objects = vec![text("Растворение — конец", Frame::new(120.0, 400.0, 1680.0, 200.0), 120.0, false)];
    s5.transition = transition(TransitionEffect::Dissolve);

    p.slides = vec![Arc::new(s1), Arc::new(s2), Arc::new(s3), Arc::new(s4), Arc::new(s5)];
    let doc = Document { presentation: p, media: MediaLibrary::default() };
    mk_format::save_to_path(&doc, std::path::Path::new(&path)).unwrap();
}
