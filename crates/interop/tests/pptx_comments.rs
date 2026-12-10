//! Комментарии в PPTX — как у PowerPoint: классические `p:cm` в `ppt/comments/commentN.xml`
//! и авторы в `ppt/commentAuthors.xml` (авторский цвет — `clrIdx`); современные `p188:cm`
//! (`modernComment_*.xml` и `authors.xml`) тоже читаются.
mod common;

use std::io::{Read, Write};
use std::sync::Arc;

use common::*;
use mk_interop::{export_pptx, import_pptx};
use mk_model::*;

/// Метка единиц MyKeynote в `presentation.xml` (`pptx::units::MK_UNITS_URI`).
const MK_UNITS_URI: &str = "{3B7E2C51-9A64-4F0D-8C1E-5D2A7B9E4F60}";

fn commented_document() -> Document {
    let mut doc = sample_document();
    let slide = Arc::make_mut(&mut doc.presentation.slides[0]);
    let title = slide.objects[0].id.clone();
    slide.comments = vec![
        SlideComment { id: CommentId::random(), author: "Yury Kurilov".into(), created: "2026-12-03T10:15:00Z".into(), text: "Свободный стикер\nвторая строка & <знаки>".into(), object: None, x: 400.0, y: 200.0 },
        SlideComment { id: CommentId::random(), author: "Анна Петрова".into(), created: "2026-12-04T08:00:30Z".into(), text: "К заголовку".into(), object: Some(title), x: 0.0, y: 0.0 },
    ];
    doc.presentation.comment_colors = vec![AuthorColor { author: "Yury Kurilov".into(), color: CommentColor::Blue }, AuthorColor { author: "Анна Петрова".into(), color: CommentColor::Red }];
    doc
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    zip.by_name(name).unwrap_or_else(|_| panic!("нет части {name}")).read_to_string(&mut s).unwrap();
    s
}

fn names(bytes: &[u8]) -> Vec<String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().unwrap().to_string()).collect()
}

/// Пересобрать пакет: части меняет `f` (имя, содержимое) → `None` — выбросить; `extra` — дописать.
/// Наш PPTX, переделанный в чужой: без меток MyKeynote (единицы те же, что у PowerPoint), с правкой `f` и частями `extra`.
fn rebuild(bytes: &[u8], f: impl Fn(&str, String) -> Option<String>, extra: &[(&str, &str)]) -> Vec<u8> {
    let mut src = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..src.len() {
        let mut e = src.by_index(i).unwrap();
        let entry = e.name().unwrap().to_string();
        let mut data = Vec::new();
        e.read_to_end(&mut data).unwrap();
        let data = match String::from_utf8(data.clone()) {
            Ok(s) => match f(&entry, s.replace(MK_UNITS_URI, "{00000000-0000-0000-0000-000000000000}").replace(">MyKeynote<", ">Microsoft Office PowerPoint<")) {
                Some(s) => s.into_bytes(),
                None => continue,
            },
            Err(_) => data,
        };
        out.start_file(entry, zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    for (name, body) in extra {
        out.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(body.as_bytes()).unwrap();
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn comments_are_written_like_powerpoint() {
    let doc = commented_document();
    let bytes = export_pptx(&doc).unwrap();
    let authors = part(&bytes, "ppt/commentAuthors.xml");
    assert!(authors.contains("<p:cmAuthorLst"), "{authors}");
    assert!(authors.contains(r#"name="Yury Kurilov" initials="YK" lastIdx="1" clrIdx="2""#), "синий — третий цвет Keynote: {authors}");
    assert!(authors.contains(r#"name="Анна Петрова" initials="АП" lastIdx="1" clrIdx="7""#), "красный — восьмой: {authors}");

    let cm = part(&bytes, "ppt/comments/comment1.xml");
    assert!(cm.contains("<p:cmLst"), "{cm}");
    let dt = cm.split(r#"<p:cm authorId="0" dt=""#).nth(1).and_then(|r| r.split('"').next()).unwrap_or_default();
    assert!(dt.len() == 19 && dt.starts_with("2026-12-0"), "время — местное, без пояса, как пишет PowerPoint и читает Keynote: {cm}");
    assert!(cm.contains(&format!(r#"<p:cm authorId="0" dt="{dt}" idx="1"><p:pos x="1400" y="550"/>"#)), "место — левый верхний угол стикера 450 × 262,5 пт (у нас точка — его центр), в восьмых долях пункта: {cm}");
    assert!(cm.contains("<p:text>Свободный стикер\nвторая строка &amp; &lt;знаки&gt;</p:text>"), "{cm}");
    let title = &doc.presentation.slides[0].objects[0].frame;
    let at = format!(r#"<p:pos x="{}" y="{}"/>"#, (title.x * 8.0).round() as i64, (title.y * 8.0).round() as i64);
    assert!(cm.contains(&at), "стикер объекта — у его левого верхнего угла {at}: {cm}");

    let slide_rels = part(&bytes, "ppt/slides/_rels/slide1.xml.rels");
    assert!(slide_rels.contains(r#"relationships/comments" Target="../comments/comment1.xml""#), "{slide_rels}");
    let pres_rels = part(&bytes, "ppt/_rels/presentation.xml.rels");
    assert!(pres_rels.contains(r#"relationships/commentAuthors" Target="commentAuthors.xml""#), "{pres_rels}");
    let types = part(&bytes, "[Content_Types].xml");
    assert!(types.contains(r#"PartName="/ppt/comments/comment1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.comments+xml""#), "{types}");
    assert!(types.contains("presentationml.commentAuthors+xml"), "{types}");
    assert!(!names(&bytes).iter().any(|n| n == "ppt/comments/comment2.xml"), "слайд без комментариев — без части");
}

#[test]
fn document_without_comments_has_no_comment_parts() {
    let bytes = export_pptx(&sample_document()).unwrap();
    assert!(!names(&bytes).iter().any(|n| n.contains("comment")), "{:?}", names(&bytes));
}

#[test]
fn comments_and_author_colors_come_back_from_pptx() {
    let doc = commented_document();
    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    let was = &doc.presentation.slides[0];
    let got = &back.presentation.slides[0];
    assert_eq!(got.comments.len(), 2);
    for (a, b) in was.comments.iter().zip(&got.comments) {
        assert_eq!((&a.author, &a.created, &a.text), (&b.author, &b.created, &b.text));
    }
    assert_eq!((got.comments[0].object.clone(), got.comments[0].x, got.comments[0].y), (None, 400.0, 200.0));
    let anchor = got.comments[1].object.clone().expect("стикер снова у объекта");
    let i = was.objects.iter().position(|o| Some(&o.id) == was.comments[1].object.as_ref()).unwrap();
    assert_eq!(anchor, got.objects[i].id, "у того же объекта");
    assert!(back.presentation.slides[1..].iter().all(|s| s.comments.is_empty()));
    let mut colors = back.presentation.comment_colors.clone();
    colors.sort_by(|a, b| a.author.cmp(&b.author));
    assert_eq!(colors, vec![AuthorColor { author: "Yury Kurilov".into(), color: CommentColor::Blue }, AuthorColor { author: "Анна Петрова".into(), color: CommentColor::Red }]);
}

/// Файл PowerPoint без нашего расширения: стикер встаёт по месту, время без пояса — UTC.
#[test]
fn legacy_powerpoint_comments_are_read() {
    let bytes = export_pptx(&sample_document()).unwrap();
    let authors = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:cmAuthorLst xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cmAuthor id="3" name="Bob" initials="B" lastIdx="2" clrIdx="0"/><p:cmAuthor id="7" name="Eve" initials="E" lastIdx="1" clrIdx="11"/></p:cmAuthorLst>"#;
    let cms = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:cmLst xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cm authorId="7" dt="2021-03-01T09:30:00.123" idx="1"><p:pos x="80" y="160"/><p:text>Привет</p:text></p:cm><p:cm authorId="3" dt="2021-03-02T10:00:00" idx="2"><p:pos x="0" y="8"/><p:text>Ответ</p:text></p:cm></p:cmLst>"#;
    let bytes = rebuild(
        &bytes,
        |name, s| {
            Some(match name {
                "ppt/slides/_rels/slide2.xml.rels" => s.replace("</Relationships>", r#"<Relationship Id="rId90" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments" Target="../comments/comment9.xml"/></Relationships>"#),
                "ppt/_rels/presentation.xml.rels" => s.replace("</Relationships>", r#"<Relationship Id="rId90" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/commentAuthors" Target="commentAuthors.xml"/></Relationships>"#),
                _ => s,
            })
        },
        &[("ppt/commentAuthors.xml", authors), ("ppt/comments/comment9.xml", cms)],
    );
    let (doc, _) = import_pptx(&bytes).unwrap();
    let c = &doc.presentation.slides[1].comments;
    assert_eq!(c.len(), 2);
    assert_eq!((c[0].author.as_str(), c[0].text.as_str(), c[0].x, c[0].y, c[0].object.is_none()), ("Eve", "Привет", 235.0, 151.25, true), "угол из файла — в центр стикера");
    assert_eq!((c[1].author.as_str(), c[1].x, c[1].y), ("Bob", 225.0, 132.25));
    assert!(c.iter().all(|c| c.created.ends_with('Z')), "в модели время всемирное: {:?}", c.iter().map(|c| &c.created).collect::<Vec<_>>());
    // Время файла — местное: при выгрузке оно возвращается тем же.
    let again = part(&export_pptx(&doc).unwrap(), "ppt/comments/comment2.xml");
    assert!(again.contains(r#"dt="2021-03-01T09:30:00.123""#) && again.contains(r#"dt="2021-03-02T10:00:00""#), "{again}");
    assert_ne!(c[0].id, c[1].id);
    assert_eq!(
        doc.presentation.comment_colors,
        vec![AuthorColor { author: "Bob".into(), color: CommentColor::Blue }, AuthorColor { author: "Eve".into(), color: CommentColor::Purple }],
        "чужой файл — как у Keynote 14: clrIdx не читается, цвета по порядку авторов — синий, пурпурный…"
    );
}

/// Современные комментарии PowerPoint 365: `p188:cm` с автором-GUID из `authors.xml`, привязка к
/// фигуре — `ac:spMk/@id` (id фигуры слайда), место — EMU от левого верхнего угла привязки;
/// ответы — отдельными стикерами там же.
#[test]
fn modern_powerpoint_comments_are_read() {
    let bytes = export_pptx(&sample_document()).unwrap();
    let slide1 = part(&bytes, "ppt/slides/slide1.xml");
    let spid = slide1.split(r#"<p:cNvPr id=""#).nth(2).unwrap().split('"').next().unwrap().to_string();
    let authors = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p188:authorLst xmlns:p188="http://schemas.microsoft.com/office/powerpoint/2018/8/main"><p188:author id="{AAAAAAAA-0000-0000-0000-000000000001}" name="Мария" initials="М" userId="Мария" providerId="None"/><p188:author id="{AAAAAAAA-0000-0000-0000-000000000002}" name="Олег" initials="О" userId="Олег" providerId="None"/></p188:authorLst>"#;
    let cms = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p188:cmLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p188="http://schemas.microsoft.com/office/powerpoint/2018/8/main" xmlns:pc="http://schemas.microsoft.com/office/powerpoint/2013/main/command" xmlns:ac="http://schemas.microsoft.com/office/drawing/2013/main/command">
<p188:cm id="{BBBBBBBB-0000-0000-0000-000000000001}" authorId="{AAAAAAAA-0000-0000-0000-000000000001}" created="2024-05-06T07:08:09.100"><pc:sldMkLst><pc:docMk/><pc:sldMk cId="1" sldId="256"/></pc:sldMkLst><p188:pos x="1270000" y="635000"/><p188:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Первая </a:t></a:r><a:r><a:t>строка</a:t></a:r></a:p><a:p><a:r><a:t>Вторая</a:t></a:r></a:p></p188:txBody></p188:cm>
<p188:cm id="{BBBBBBBB-0000-0000-0000-000000000002}" authorId="{AAAAAAAA-0000-0000-0000-000000000002}" created="2024-05-06T08:00:00Z"><ac:deMkLst xmlns:ac="http://schemas.microsoft.com/office/drawing/2013/main/command"><pc:docMk/><pc:sldMk cId="1" sldId="256"/><ac:spMk id="SPID" creationId="{CCCCCCCC-0000-0000-0000-000000000001}"/></ac:deMkLst><p188:pos x="0" y="0"/><p188:replyLst><p188:reply id="{BBBBBBBB-0000-0000-0000-000000000003}" authorId="{AAAAAAAA-0000-0000-0000-000000000001}" created="2024-05-06T09:00:00Z"><p188:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Согласна</a:t></a:r></a:p></p188:txBody></p188:reply></p188:replyLst><p188:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Про заголовок</a:t></a:r></a:p></p188:txBody></p188:cm>
</p188:cmLst>"#.replace("SPID", &spid);
    let bytes = rebuild(
        &bytes,
        |name, s| {
            Some(match name {
                "ppt/slides/_rels/slide1.xml.rels" => s.replace("</Relationships>", r#"<Relationship Id="rId90" Type="http://schemas.microsoft.com/office/2018/10/relationships/comments" Target="../comments/modernComment_100_ABCDEF.xml"/></Relationships>"#),
                "ppt/_rels/presentation.xml.rels" => s.replace("</Relationships>", r#"<Relationship Id="rId90" Type="http://schemas.microsoft.com/office/2018/10/relationships/authors" Target="authors.xml"/></Relationships>"#),
                _ => s,
            })
        },
        &[("ppt/authors.xml", authors), ("ppt/comments/modernComment_100_ABCDEF.xml", &cms)],
    );
    let (doc, _) = import_pptx(&bytes).unwrap();
    let slide = &doc.presentation.slides[0];
    let c = &slide.comments;
    assert_eq!(c.len(), 3, "{c:#?}");
    assert_eq!((c[0].author.as_str(), c[0].created.as_str(), c[0].text.as_str(), c[0].x, c[0].y, c[0].object.is_none()), ("Мария", "2024-05-06T07:08:09.100Z", "Первая строка\nВторая", 325.0, 181.25, true));
    let title = &slide.objects[0];
    assert_eq!((c[1].author.as_str(), c[1].text.as_str(), c[1].object.as_ref()), ("Олег", "Про заголовок", Some(&title.id)));
    assert_eq!((c[1].x, c[1].y), (title.frame.x, title.frame.y));
    assert_eq!((c[2].author.as_str(), c[2].text.as_str(), c[2].object.as_ref(), c[2].created.as_str()), ("Мария", "Согласна", Some(&title.id), "2024-05-06T09:00:00Z"));
    assert_eq!(doc.presentation.comment_colors, vec![AuthorColor { author: "Мария".into(), color: CommentColor::Blue }, AuthorColor { author: "Олег".into(), color: CommentColor::Purple }]);
}


/// Стикер без времени (`dt` необязателен): после импорта время пустое, а экспорт не пишет `dt=""`,
/// иначе PowerPoint просит восстановить файл.
#[test]
fn comment_without_time_is_written_without_dt() {
    let bytes = export_pptx(&sample_document()).unwrap();
    let authors = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:cmAuthorLst xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cmAuthor id="0" name="Bob" initials="B" lastIdx="1" clrIdx="0"/></p:cmAuthorLst>"#;
    let cms = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:cmLst xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cm authorId="0" idx="1"><p:pos x="8" y="8"/><p:text>Без даты</p:text></p:cm></p:cmLst>"#;
    let bytes = rebuild(
        &bytes,
        |name, s| {
            Some(match name {
                "ppt/slides/_rels/slide1.xml.rels" => s.replace("</Relationships>", r#"<Relationship Id="rId90" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments" Target="../comments/comment1.xml"/></Relationships>"#),
                "ppt/_rels/presentation.xml.rels" => s.replace("</Relationships>", r#"<Relationship Id="rId90" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/commentAuthors" Target="commentAuthors.xml"/></Relationships>"#),
                _ => s,
            })
        },
        &[("ppt/commentAuthors.xml", authors), ("ppt/comments/comment1.xml", cms)],
    );
    let (doc, _) = import_pptx(&bytes).unwrap();
    let c = &doc.presentation.slides[0].comments;
    assert_eq!((c.len(), c[0].text.as_str(), c[0].created.as_str()), (1, "Без даты", ""));
    let cm = part(&export_pptx(&doc).unwrap(), "ppt/comments/comment1.xml");
    assert!(cm.contains(r#"<p:cm authorId="0" idx="1">"#) && !cm.contains("dt="), "{cm}");
}

/// Круг «наш → PPTX → наш» по времени: всемирное возвращается тем же, время с поясом — тем же моментом во всемирном.
#[test]
fn comment_time_survives_pptx_round_trip() {
    let mut doc = sample_document();
    let s = Arc::make_mut(&mut doc.presentation.slides[0]);
    let at = |created: &str| SlideComment { id: CommentId::random(), author: "Yury Kurilov".into(), created: created.into(), text: created.into(), object: None, x: 10.0, y: 10.0 };
    s.comments = vec![at("2026-12-03T10:15:00Z"), at("2026-06-30T23:59:59.250Z"), at("2026-12-31T22:30:00+03:00"), at("2026-03-29T01:30:00-05:30")];
    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    let times: Vec<_> = back.presentation.slides[0].comments.iter().map(|c| (c.text.as_str(), c.created.as_str())).collect();
    assert_eq!(
        times,
        vec![
            ("2026-12-03T10:15:00Z", "2026-12-03T10:15:00Z"),
            ("2026-06-30T23:59:59.250Z", "2026-06-30T23:59:59.250Z"),
            ("2026-12-31T22:30:00+03:00", "2026-12-31T19:30:00Z"),
            ("2026-03-29T01:30:00-05:30", "2026-03-29T07:00:00Z"),
        ]
    );
}
