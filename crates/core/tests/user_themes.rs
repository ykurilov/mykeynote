//! «Файл › Сохранить тему…», как у Keynote: презентация становится своей темой —
//! в окне выбора тем («Мои темы») или файлом; на ней создаются новые презентации,
//! и её можно поставить вместо темы документа.
use std::sync::Arc;

use mk_core::*;
use mk_model::*;

fn workspace(themes: &std::path::Path) -> Arc<Workspace> {
    let ws = Workspace::new();
    ws.set_themes_folder(Some(themes.to_path_buf()));
    ws
}

/// Документ «Отчёт» с тёмно-синим фоном темы и картинкой на первом слайде.
fn styled_doc(ws: &Workspace) -> DocId {
    let doc = ws.create_document(None);
    let opts = ExecOptions::new(Origin::User);
    ws.execute(&doc, Command::SetTitle { title: "Отчёт".into() }, &opts).unwrap();
    let mut theme = ws.read(&doc, |s| (*s.presentation().theme).clone()).unwrap();
    theme.background = Fill::Solid { color: Color::rgb(10, 20, 80) };
    ws.execute(&doc, Command::SetTheme { theme }, &opts).unwrap();
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(4, 4, image::Rgb([200, 10, 10])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let info = ws.add_media(&doc, png.into_inner()).unwrap();
    let mut layout_theme = ws.read(&doc, |s| (*s.presentation().theme).clone()).unwrap();
    layout_theme.layouts[0].background = Some(Fill::Image { media: info.id, fit: ImageFit::Cover, scale: None, tint: None });
    ws.execute(&doc, Command::SetTheme { theme: layout_theme }, &opts).unwrap();
    doc
}

fn background(ws: &Workspace, doc: &DocId) -> Fill {
    ws.read(doc, |s| s.presentation().theme.background.clone()).unwrap()
}

#[test]
fn added_theme_appears_under_its_name_and_names_do_not_collide() {
    let dir = tempfile::tempdir().unwrap();
    let ws = workspace(dir.path());
    let doc = styled_doc(&ws);
    assert!(ws.user_themes().is_empty());
    let first = ws.add_user_theme(&doc, None).unwrap();
    assert_eq!(first, UserTheme { id: "user:Отчёт".into(), name: "Отчёт".into() }, "без имени — заглавие несохранённой презентации");
    let second = ws.add_user_theme(&doc, None).unwrap();
    assert_eq!(second.name, "Отчёт 2", "имя занято — следующее свободное");
    let named = ws.add_user_theme(&doc, Some("Синяя/тёмная")).unwrap();
    assert_eq!(named.name, "Синяя-тёмная", "косая черта не попадает в имя файла");
    assert_eq!(ws.user_themes().iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Отчёт", "Отчёт 2", "Синяя-тёмная"]);
    let theme = ws.user_theme_document(&first.id).unwrap().presentation.theme;
    assert_eq!(theme.id.as_str(), "user:Отчёт");
    assert_eq!(theme.name, "Отчёт");
    assert!(ws.user_theme_document("user:../x").is_err(), "из папки тем не выйти");
}

#[test]
fn new_presentation_on_a_user_theme_has_its_slides_and_pictures() {
    let dir = tempfile::tempdir().unwrap();
    let ws = workspace(dir.path());
    let doc = styled_doc(&ws);
    let slides = ws.read(&doc, |s| s.presentation().slides.len()).unwrap();
    let theme = ws.add_user_theme(&doc, None).unwrap();
    let new = ws.create_document_from_user_theme(&theme.id, Origin::User).unwrap();
    assert_eq!(background(&ws, &new), background(&ws, &doc));
    assert_eq!(ws.read(&new, |s| s.presentation().slides.len()).unwrap(), slides);
    assert_eq!(ws.read(&new, |s| s.presentation().title.clone()).unwrap(), "Без названия");
    let missing: Vec<MediaId> = ws.read(&new, |s| s.document().referenced_media().into_iter().filter(|m| !s.document().media.contains(m)).collect()).unwrap();
    assert!(missing.is_empty(), "картинки темы в документе: {missing:?}");
}

#[test]
fn changing_to_a_user_theme_brings_its_pictures_and_is_one_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let ws = workspace(dir.path());
    let theme = ws.add_user_theme(&styled_doc(&ws), None).unwrap();
    let other = ws.create_document(None);
    let before = background(&ws, &other);
    ws.change_theme(&other, &theme.id, Origin::User).unwrap();
    assert_eq!(ws.read(&other, |s| s.presentation().theme.id.as_str().to_string()).unwrap(), "user:Отчёт");
    assert_eq!(background(&ws, &other), Fill::Solid { color: Color::rgb(10, 20, 80) });
    let missing = ws.read(&other, |s| s.document().referenced_media().into_iter().filter(|m| !s.document().media.contains(m)).count()).unwrap();
    assert_eq!(missing, 0, "картинки макетов темы перенесены");
    ws.undo(&other, Origin::User).unwrap();
    assert_eq!(background(&ws, &other), before);
}

#[test]
fn theme_file_is_written_anywhere_and_opening_it_installs_the_theme() {
    let (themes, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ws = workspace(themes.path());
    let doc = styled_doc(&ws);
    let path = ws.write_theme_file(&doc, &out.path().join("Корпоративная.mykey")).unwrap();
    assert_eq!(path, out.path().join("Корпоративная.mykeytheme"), "расширение файла темы");
    assert!(ws.user_themes().is_empty(), "файл темы не добавляет её в окно выбора");
    let installed = ws.install_theme_file(&path).unwrap();
    assert_eq!(installed.name, "Корпоративная");
    assert_eq!(ws.user_themes(), vec![installed]);
}

#[test]
fn saved_custom_theme_becomes_an_ordinary_named_theme() {
    let dir = tempfile::tempdir().unwrap();
    let ws = workspace(dir.path());
    let doc = styled_doc(&ws);
    let mut theme = ws.read(&doc, |s| (*s.presentation().theme).clone()).unwrap();
    theme.custom = true;
    theme.name = "Пользовательская тема".into();
    ws.execute(&doc, Command::SetTheme { theme }, &ExecOptions::new(Origin::User)).unwrap();
    let saved = ws.add_user_theme(&doc, Some("Моя")).unwrap();
    let theme = ws.user_theme_document(&saved.id).unwrap().presentation.theme;
    assert_eq!(theme.name, "Моя");
    assert!(!theme.custom, "сохранённая тема — обычная, как у Keynote");
}
