//! «Заменить шрифты…»: начертания документа и замена одного другим.
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn session() -> Session {
    Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() })
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

/// Слайд с текстом «Раз два»: «Раз» обычным, «два» жирным.
fn slide_with_text(s: &mut Session) -> (SlideId, ObjectId) {
    let r = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap();
    let slide = r.result.created_slides[0].clone();
    let mut text = TextContent::new(TextRole::Body, "Раз ");
    let mut bold = TextRun { text: "два".into(), ..Default::default() };
    bold.style.bold = Some(true);
    text.body.paragraphs[0].runs.push(bold);
    let o = SlideObject::text(Frame::new(100.0, 100.0, 400.0, 100.0), text);
    let id = o.id.clone();
    s.execute(Command::InsertObjects { slide: slide.clone(), objects: vec![o], index: None }, &user()).unwrap();
    (slide, id)
}

fn runs(s: &Session, slide: &SlideId, id: &ObjectId) -> Vec<UsedFont> {
    let p = s.presentation();
    let o = p.slide(slide).unwrap().object(id).unwrap();
    let t = o.text_content().unwrap();
    let cascade = TextStyleCascade::new(&p.theme, t);
    t.body.paragraphs[0].runs.iter().map(|r| cascade.text_run(r)).map(|r| UsedFont { family: r.font_family, weight: r.font_weight, italic: r.italic }).collect()
}

#[test]
fn замена_одного_начертания_не_трогает_другие() {
    let mut s = session();
    let (slide, id) = slide_with_text(&mut s);
    let [regular, bold] = <[UsedFont; 2]>::try_from(runs(&s, &slide, &id)).unwrap();
    assert_eq!(bold.weight, 700);
    assert!(used_fonts(s.presentation()).contains(&regular));
    assert!(used_fonts(s.presentation()).contains(&bold));

    let georgia = UsedFont { family: "Georgia".into(), weight: 400, italic: true };
    s.execute(Command::ReplaceFonts { replacements: vec![FontReplacement { from: regular.clone(), to: georgia.clone() }] }, &user()).unwrap();
    assert_eq!(runs(&s, &slide, &id), vec![georgia.clone(), bold.clone()]);
    let used = used_fonts(s.presentation());
    assert!(!used.contains(&regular), "обычного начертания не осталось ни на слайдах, ни в макетах: {used:?}");
    assert!(used.contains(&georgia) && used.contains(&bold));

    s.undo().expect("есть шаг отмены");
    assert_eq!(runs(&s, &slide, &id), vec![regular, bold]);
}

#[test]
fn новый_шрифт_без_семейства_или_с_чужой_насыщенностью_отклоняется() {
    let mut s = session();
    let (slide, id) = slide_with_text(&mut s);
    let from = runs(&s, &slide, &id)[0].clone();
    for to in [UsedFont { family: " ".into(), weight: 400, italic: false }, UsedFont { family: "Georgia".into(), weight: 1000, italic: false }] {
        assert!(s.execute(Command::ReplaceFonts { replacements: vec![FontReplacement { from: from.clone(), to }] }, &user()).is_err());
    }
}

#[test]
fn замены_разом_не_сливаются_в_цепочку() {
    let mut s = session();
    let (slide, id) = slide_with_text(&mut s);
    let [regular, bold] = <[UsedFont; 2]>::try_from(runs(&s, &slide, &id)).unwrap();
    // Обычное → жирное и жирное → курсив: обычное становится жирным, а не курсивом.
    let italic = UsedFont { italic: true, ..bold.clone() };
    let replacements = vec![FontReplacement { from: regular, to: bold.clone() }, FontReplacement { from: bold.clone(), to: italic.clone() }];
    s.execute(Command::ReplaceFonts { replacements }, &user()).unwrap();
    assert_eq!(runs(&s, &slide, &id), vec![bold, italic]);
}

#[test]
fn шрифт_диаграммы_виден_в_списке_и_заменяется_как_у_keynote() {
    let mut s = session();
    let r = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap();
    let slide = r.result.created_slides[0].clone();
    let mut chart = ChartObject::sample(ChartKind::Column);
    chart.look.font_family = Some("Georgia".into());
    chart.look.bold = true;
    let o = SlideObject::new(Frame::new(100.0, 100.0, 800.0, 500.0), ObjectContent::Chart(chart));
    let id = o.id.clone();
    s.execute(Command::InsertObjects { slide: slide.clone(), objects: vec![o], index: None }, &user()).unwrap();
    let georgia_bold = UsedFont { family: "Georgia".into(), weight: 700, italic: false };
    assert!(used_fonts(s.presentation()).contains(&georgia_bold), "{:?}", used_fonts(s.presentation()));

    let to = UsedFont { family: "Helvetica Neue".into(), weight: 400, italic: true };
    s.execute(Command::ReplaceFonts { replacements: vec![FontReplacement { from: georgia_bold.clone(), to: to.clone() }] }, &user()).unwrap();
    let look = |s: &Session| match &s.presentation().slide(&slide).unwrap().object(&id).unwrap().content {
        ObjectContent::Chart(c) => c.look.clone(),
        _ => unreachable!(),
    };
    let l = look(&s);
    assert_eq!((l.font_family.as_deref(), l.bold, l.italic), (Some("Helvetica Neue"), false, true));
    assert!(!used_fonts(s.presentation()).contains(&georgia_bold));
    assert!(used_fonts(s.presentation()).contains(&to));
    s.undo().expect("есть шаг отмены");
    assert_eq!((look(&s).font_family.as_deref(), look(&s).bold), (Some("Georgia"), true));
}
