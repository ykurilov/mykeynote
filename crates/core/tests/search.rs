//! «Правка › Поиск»: найти текст во всём документе и заменить — как в Keynote.
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn session() -> Session {
    Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() })
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn blank(s: &mut Session) -> SlideId {
    s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap().result.created_slides[0].clone()
}

fn put(s: &mut Session, slide: &SlideId, o: SlideObject) -> ObjectId {
    let id = o.id.clone();
    s.execute(Command::InsertObjects { slide: slide.clone(), objects: vec![o], index: None }, &user()).unwrap();
    id
}

fn text_box(text: &str) -> SlideObject {
    SlideObject::text(Frame::new(100.0, 100.0, 400.0, 100.0), TextContent::new(TextRole::Body, text))
}

/// Текст «Кот и кот»: «Кот и » обычным, «кот» жирным.
fn two_runs() -> SlideObject {
    let mut text = TextContent::new(TextRole::Body, "Кот и ");
    let mut bold = TextRun { text: "кот".into(), ..Default::default() };
    bold.style.bold = Some(true);
    text.body.paragraphs[0].runs.push(bold);
    SlideObject::text(Frame::new(100.0, 100.0, 400.0, 100.0), text)
}

fn q(text: &str) -> SearchQuery {
    SearchQuery { text: text.into(), match_case: false, whole_words: false }
}

fn body(s: &Session, slide: &SlideId, id: &ObjectId) -> TextBody {
    s.presentation().slide(slide).unwrap().object(id).unwrap().text_content().unwrap().body.clone()
}

#[test]
fn находит_по_порядку_слайдов_без_учёта_регистра() {
    let mut s = session();
    let first = blank(&mut s);
    let a = put(&mut s, &first, two_runs());
    let second = blank(&mut s);
    let b = put(&mut s, &second, text_box("котлета\nещё кот"));
    let found = find_text(s.presentation(), &q("кот"));
    let at: Vec<_> = found.iter().map(|m| (m.slide.clone(), m.object.clone(), m.start, m.len)).collect();
    assert_eq!(
        at,
        vec![
            (first.clone(), Some(a.clone()), 0, 3),
            (first.clone(), Some(a.clone()), 6, 3),
            (second.clone(), Some(b.clone()), 0, 3),
            (second.clone(), Some(b.clone()), 12, 3),
        ],
        "позиции — в тексте объекта, абзацы через перевод строки"
    );
    assert_eq!(find_text(s.presentation(), &SearchQuery { match_case: true, ..q("кот") }).len(), 3, "с учётом регистра «Кот» не подходит");
    assert_eq!(find_text(s.presentation(), &SearchQuery { whole_words: true, ..q("кот") }).len(), 3, "целые слова: «котлета» не подходит");
    assert!(find_text(s.presentation(), &q("")).is_empty());
}

#[test]
fn ищет_в_таблицах_фигурах_группах_и_заметках() {
    let mut s = session();
    let slide = blank(&mut s);
    let row = TableRow { height: 40.0, cells: vec![TableCell::new("один"), TableCell::new("кот")] };
    let table = put(&mut s, &slide, SlideObject::new(Frame::new(0.0, 0.0, 200.0, 40.0), ObjectContent::Table(TableObject::new(vec![100.0, 100.0], vec![row]))));
    let inner = text_box("кот в группе");
    let inner_id = inner.id.clone();
    put(&mut s, &slide, SlideObject::new(Frame::new(0.0, 0.0, 400.0, 100.0), ObjectContent::Group(GroupObject { objects: vec![inner] })));
    s.execute(Command::SetNotes { slide: slide.clone(), notes: "про кота".into(), body: None }, &user()).unwrap();
    let found = find_text(s.presentation(), &q("кот"));
    let places: Vec<_> = found.iter().map(|m| (m.object.clone(), m.place.clone())).collect();
    assert_eq!(places, vec![(Some(table), TextPlace::Cell { row: 0, col: 1 }), (Some(inner_id), TextPlace::Body), (None, TextPlace::Notes)]);
}

#[test]
fn заменить_всё_одним_шагом_и_со_стилем_куска() {
    let mut s = session();
    let slide = blank(&mut s);
    let id = put(&mut s, &slide, two_runs());
    s.execute(Command::SetNotes { slide: slide.clone(), notes: "кот".into(), body: None }, &user()).unwrap();
    let before = body(&s, &slide, &id);
    let (cmd, n) = replace_text(s.presentation(), &q("кот"), "пёс", None).expect("есть что менять");
    assert_eq!(n, 3);
    s.execute(cmd, &user()).unwrap();
    let after = body(&s, &slide, &id);
    assert_eq!(after.text(), "пёс и пёс");
    assert_eq!(after.paragraphs[0].runs[1].text, "пёс");
    assert_eq!(after.paragraphs[0].runs[1].style.bold, Some(true), "замена берёт стиль заменённого куска");
    assert_eq!(s.presentation().slide(&slide).unwrap().notes, "пёс");
    s.undo().expect("шаг отмены");
    assert_eq!(body(&s, &slide, &id), before, "вся замена отменяется одним шагом");
    assert!(replace_text(s.presentation(), &q("мышь"), "пёс", None).is_none());
}

#[test]
fn заменить_одно_найденное_и_через_границу_кусков() {
    let mut s = session();
    let slide = blank(&mut s);
    let id = put(&mut s, &slide, two_runs());
    let found = find_text(s.presentation(), &q("и к"));
    assert_eq!(found.len(), 1, "совпадение через границу кусков текста");
    let (cmd, n) = replace_text(s.presentation(), &q("и к"), "+", Some(&found[0])).unwrap();
    assert_eq!(n, 1);
    s.execute(cmd, &user()).unwrap();
    let after = body(&s, &slide, &id);
    assert_eq!(after.text(), "Кот +от");
    assert_eq!(after.paragraphs[0].runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), vec!["Кот +", "от"]);

    let first = find_text(s.presentation(), &q("от"))[0].clone();
    s.execute(replace_text(s.presentation(), &q("от"), "ит", Some(&first)).unwrap().0, &user()).unwrap();
    assert_eq!(body(&s, &slide, &id).text(), "Кит +от", "заменено только выбранное совпадение");
}

#[test]
fn позиции_в_utf16_как_у_поля_ввода() {
    let mut s = session();
    let slide = blank(&mut s);
    put(&mut s, &slide, text_box("😀 кот"));
    let m = &find_text(s.presentation(), &q("кот"))[0];
    assert_eq!((m.start, m.len), (3, 3));
}

/// Заметки «Кот и кот»: «кот» в конце жирный.
fn bold_notes() -> TextBody {
    let mut b = TextBody::plain("Кот и ");
    let mut bold = TextRun { text: "кот".into(), ..Default::default() };
    bold.style.bold = Some(true);
    b.paragraphs[0].runs.push(bold);
    b
}

#[test]
fn заметки_с_оформлением_хранят_куски_а_простой_текст_без_оформления() {
    let mut s = session();
    let slide = blank(&mut s);
    s.execute(Command::SetNotes { slide: slide.clone(), notes: "не важно".into(), body: Some(bold_notes()) }, &user()).unwrap();
    let sl = s.presentation().slide(&slide).unwrap().clone();
    assert_eq!(sl.notes, "Кот и кот", "простой текст заметок всегда равен тексту кусков");
    assert_eq!(sl.notes_body.as_ref().unwrap().paragraphs[0].runs[1].style.bold, Some(true));
    s.execute(Command::SetNotes { slide: slide.clone(), notes: "x".into(), body: Some(TextBody::plain("просто")) }, &user()).unwrap();
    let sl = s.presentation().slide(&slide).unwrap().clone();
    assert_eq!((sl.notes.as_str(), sl.notes_body.is_none()), ("просто", true), "без оформления куски не хранятся");
}

#[test]
fn замена_в_заметках_сохраняет_оформление() {
    let mut s = session();
    let slide = blank(&mut s);
    s.execute(Command::SetNotes { slide: slide.clone(), notes: String::new(), body: Some(bold_notes()) }, &user()).unwrap();
    let (cmd, n) = replace_text(s.presentation(), &q("кот"), "пёс", None).expect("есть что менять");
    assert_eq!(n, 2);
    s.execute(cmd, &user()).unwrap();
    let sl = s.presentation().slide(&slide).unwrap().clone();
    assert_eq!(sl.notes, "пёс и пёс");
    let runs = &sl.notes_body.as_ref().expect("оформление осталось").paragraphs[0].runs;
    assert_eq!(runs.last().unwrap().text, "пёс");
    assert_eq!(runs.last().unwrap().style.bold, Some(true));
}
