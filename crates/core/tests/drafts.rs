//! Черновики, как у Keynote: новый документ сразу лежит файлом «Без названия N»
//! в папке черновиков. Закрыли черновик — файл удаляется. Дали имя, перенесли
//! или сохранили в другое место — это уже обычный документ. Сохранили на
//! месте — правки в файле, но это всё ещё черновик.
use std::path::Path;

use mk_core::*;

fn drafts(dir: &Path) -> std::sync::Arc<Workspace> {
    let ws = Workspace::new();
    ws.set_drafts_folder(Some(dir.to_path_buf()));
    ws
}

fn path_of(ws: &Workspace, doc: &DocId) -> std::path::PathBuf {
    ws.summary(doc).unwrap().path.expect("у черновика есть файл").into()
}

fn edit(ws: &Workspace, doc: &DocId) {
    let first = ws.read(doc, |s| s.presentation().slides[0].id.clone()).unwrap();
    ws.execute(doc, Command::SetSlideSkipped { slide: first, skipped: true }, &ExecOptions::new(Origin::User)).unwrap();
}

#[test]
fn new_document_is_a_draft_file_named_like_keynote() {
    let dir = tempfile::tempdir().unwrap();
    let ws = drafts(dir.path());
    let a = ws.create_document(None);
    let b = ws.create_document(None);
    let (sa, sb) = (ws.summary(&a).unwrap(), ws.summary(&b).unwrap());
    assert!(sa.draft && sb.draft);
    assert!(!sa.dirty, "нетронутый черновик не «Изменено»");
    assert_eq!(path_of(&ws, &a).file_name().unwrap(), "Без названия.mykey");
    assert_eq!(path_of(&ws, &b).file_name().unwrap(), "Без названия 2.mykey");
    assert!(path_of(&ws, &a).exists() && path_of(&ws, &b).exists());
}

#[test]
fn closing_a_draft_deletes_its_file_clean_or_edited() {
    let dir = tempfile::tempdir().unwrap();
    let ws = drafts(dir.path());
    let clean = ws.create_document(None);
    let edited = ws.create_document(None);
    edit(&ws, &edited);
    let (p1, p2) = (path_of(&ws, &clean), path_of(&ws, &edited));
    ws.close(&clean).unwrap();
    ws.close(&edited).unwrap();
    assert!(!p1.exists() && !p2.exists());
}

#[test]
fn placing_a_draft_from_the_title_panel_keeps_it_with_edits() {
    let dir = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let ws = drafts(dir.path());
    let doc = ws.create_document(None);
    edit(&ws, &doc);
    let old = path_of(&ws, &doc);
    let placed = ws.place_file(&doc, &other.path().join("Доклад"), Origin::User).unwrap();
    assert_eq!(placed.file_name().unwrap(), "Доклад.mykey");
    assert!(!old.exists());
    let s = ws.summary(&doc).unwrap();
    assert!(!s.draft && !s.dirty, "имя дали — правки сохранены, это уже не черновик");
    ws.close(&doc).unwrap();
    assert!(placed.exists(), "закрытие обычного документа файл не трогает");
    let reopened = ws.open_file(&placed, Origin::User).unwrap();
    assert!(ws.read(&reopened, |s| s.presentation().slides[0].skipped).unwrap());
}

#[test]
fn saving_a_draft_elsewhere_removes_the_draft_file() {
    let dir = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let ws = drafts(dir.path());
    let doc = ws.create_document(None);
    let old = path_of(&ws, &doc);
    let saved = ws.save(&doc, Some(other.path().join("Итог.mykey")), Origin::User).unwrap();
    assert!(saved.exists() && !old.exists());
    assert!(!ws.summary(&doc).unwrap().draft);
}

#[test]
fn saving_a_draft_in_place_keeps_it_a_draft_that_asks_on_close() {
    // Агент сохраняет без пути: правки ложатся в файл черновика, как
    // автосохранение у Keynote, но имени и места у презентации ещё нет —
    // закрытие должно спросить, а не молча закрыть.
    let dir = tempfile::tempdir().unwrap();
    let ws = drafts(dir.path());
    let doc = ws.create_document(None);
    edit(&ws, &doc);
    let path = ws.save(&doc, None, Origin::Agent).unwrap();
    let s = ws.summary(&doc).unwrap();
    assert!(s.draft, "сохранение на месте не даёт черновику имени");
    assert!(!s.dirty);
    assert!(s.asks_on_close(), "черновик с правками закрывается только после ответа");
    let reopened = Workspace::new();
    let copy = reopened.open_file(&path, Origin::User).unwrap();
    assert!(reopened.read(&copy, |s| s.presentation().slides[0].skipped).unwrap(), "правки в файле черновика");
}

#[test]
fn untouched_draft_closes_without_question() {
    let dir = tempfile::tempdir().unwrap();
    let ws = drafts(dir.path());
    let doc = ws.create_document(None);
    assert!(!ws.summary(&doc).unwrap().asks_on_close());
    edit(&ws, &doc);
    assert!(ws.summary(&doc).unwrap().asks_on_close());
}

#[test]
fn moving_a_draft_makes_it_a_document() {
    let dir = tempfile::tempdir().unwrap();
    let ws = drafts(dir.path());
    let moved = ws.create_document(None);
    edit(&ws, &moved);
    let target = ws.move_file(&moved, &dir.path().join("Перенесён"), Origin::Agent).unwrap();
    let s = ws.summary(&moved).unwrap();
    assert!(!s.draft);
    ws.save(&moved, None, Origin::User).unwrap();
    assert!(!ws.summary(&moved).unwrap().asks_on_close(), "у документа с именем вопрос — только о несохранённых правках");
    ws.close(&moved).unwrap();
    assert!(target.exists());
}

#[test]
fn without_drafts_folder_new_document_has_no_file() {
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let s = ws.summary(&doc).unwrap();
    assert!(s.path.is_none() && !s.draft);
}

#[test]
fn window_learns_it_is_a_draft_when_the_document_opens() {
    // Окно строится по событию открытия: в этот момент документ уже черновик,
    // иначе заголовок покажет расширение файла.
    let dir = tempfile::tempdir().unwrap();
    let ws = drafts(dir.path());
    let seen = std::sync::Arc::new(std::sync::Mutex::new(None));
    let (sink, weak) = (seen.clone(), std::sync::Arc::downgrade(&ws));
    ws.subscribe(move |e| {
        if let WorkspaceEvent::DocumentOpened { doc, .. } = e {
            *sink.lock().unwrap() = weak.upgrade().and_then(|ws| ws.summary(doc).ok()).map(|s| s.draft);
        }
    });
    ws.create_document(None);
    assert_eq!(*seen.lock().unwrap(), Some(true));
}

#[test]
fn missing_drafts_folder_is_created_with_the_first_draft() {
    // Своя папка приложения появляется при первом новом документе.
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("MyKeynote");
    let ws = drafts(&folder);
    let doc = ws.create_document(None);
    assert!(ws.summary(&doc).unwrap().draft);
    assert_eq!(path_of(&ws, &doc).parent().unwrap().file_name().unwrap(), "MyKeynote");
}

/// «Файл › Дублировать» (⇧⌘S), как у Keynote: копия со всеми правками — черновик
/// «Копия Имя», дальше «Имя — копия 2»…, рядом с черновиками; закрыть его молча нельзя, лист спросит.
#[test]
fn duplicate_is_a_draft_copy_that_asks_on_close() {
    let dir = tempfile::tempdir().unwrap();
    let saved = tempfile::tempdir().unwrap();
    let ws = drafts(dir.path());
    let doc = ws.create_document(None);
    ws.save(&doc, Some(saved.path().join("План.mykey")), Origin::User).unwrap();
    edit(&ws, &doc); // несохранённая правка тоже попадает в копию

    let copy = ws.duplicate(&doc, Origin::User).unwrap();
    let s = ws.summary(&copy).unwrap();
    assert!(s.draft, "копия — черновик");
    assert!(s.asks_on_close(), "закрыть копию молча нельзя");
    // Файл копии уже записан: после «Удалить» в листе вопрос не повторяется по кругу.
    assert!(!s.dirty, "копия в папке черновиков записана, правок сверх файла нет");
    let path = path_of(&ws, &copy);
    assert_eq!(path.file_name().unwrap(), "Копия План.mykey");
    // Пути документов канонические: на macOS временная папка /var — это /private/var.
    assert!(path.starts_with(dir.path().canonicalize().unwrap()) && path.exists(), "копия лежит в папке черновиков: {path:?}");
    let skipped = |d: &DocId| ws.read(d, |s| s.presentation().slides[0].skipped).unwrap();
    assert!(skipped(&copy), "правка оригинала есть в копии");
    assert!(ws.summary(&doc).unwrap().dirty, "оригинал не тронут");

    let again = ws.duplicate(&doc, Origin::User).unwrap();
    assert_eq!(path_of(&ws, &again).file_name().unwrap(), "План\u{a0}— копия 2.mykey");
    let of_copy = ws.duplicate(&copy, Origin::User).unwrap();
    let of_copy_name = ws.read(&copy, |s| s.presentation().title.clone()).unwrap();
    assert_eq!(path_of(&ws, &of_copy).file_name().unwrap(), format!("Копия {of_copy_name}.mykey").as_str(), "копия черновика зовётся по заглавию");

    ws.close(&copy).unwrap();
    assert!(!path.exists(), "закрытая копия-черновик удаляется, как черновик");
}

/// Новый документ ещё без имени: копии «Копия Без названия», «Без названия — копия 2»
/// (номер черновика «Без названия N» в имя копии не идёт, как у Keynote).
#[test]
fn duplicate_of_untitled_is_named_like_keynote() {
    let dir = tempfile::tempdir().unwrap();
    let ws = drafts(dir.path());
    let first = ws.create_document(None);
    let doc = ws.create_document(None);
    assert!(path_of(&ws, &doc).file_name().unwrap().to_string_lossy().ends_with(" 2.mykey"), "второй черновик с номером");
    let title = ws.read(&doc, |s| s.presentation().title.clone()).unwrap();
    let copy = ws.duplicate(&doc, Origin::User).unwrap();
    assert_eq!(path_of(&ws, &copy).file_name().unwrap(), format!("Копия {title}.mykey").as_str());
    let again = ws.duplicate(&first, Origin::User).unwrap();
    assert_eq!(path_of(&ws, &again).file_name().unwrap(), format!("{title}\u{a0}— копия 2.mykey").as_str());
    let third = ws.duplicate(&copy, Origin::User).unwrap();
    assert_eq!(path_of(&ws, &third).file_name().unwrap(), format!("{title}\u{a0}— копия 3.mykey").as_str());
}

/// Нетронутая копия, как у Keynote: закрыть молча нельзя («Удалить копию»),
/// но «Изменено» в заголовке нет — пока её не правили.
#[test]
fn untouched_copy_asks_on_close_but_is_not_shown_edited() {
    let dir = tempfile::tempdir().unwrap();
    let ws = drafts(dir.path());
    let doc = ws.create_document(None);
    let copy = ws.duplicate(&doc, Origin::User).unwrap();
    let s = ws.summary(&copy).unwrap();
    assert!(s.asks_on_close() && s.untouched_copy && !s.shows_edited());
    edit(&ws, &copy);
    let s = ws.summary(&copy).unwrap();
    assert!(!s.untouched_copy && s.shows_edited());
    ws.undo(&copy, Origin::User).unwrap();
    assert!(ws.summary(&copy).unwrap().untouched_copy, "отмена вернула копию к исходному виду");
    edit(&ws, &doc);
    assert!(!ws.summary(&doc).unwrap().untouched_copy && ws.summary(&doc).unwrap().shows_edited());
}

#[test]
fn duplicate_without_drafts_folder_is_unsaved_and_asks() {
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let copy = ws.duplicate(&doc, Origin::User).unwrap();
    let s = ws.summary(&copy).unwrap();
    assert!(s.path.is_none() && s.asks_on_close());
    assert!(s.dirty, "копия без файла не записана");
}

/// «Файл › Поделиться…»: отправляется копия нынешнего состояния во временном файле;
/// сам документ не меняется — путь, «Изменено» и черновик прежние.
#[test]
fn share_copy_keeps_the_document_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    ws.set_drafts_folder(Some(dir.path().join("drafts")));
    let doc = ws.create_document(None);
    ws.execute(&doc, Command::SetTitle { title: "План".into() }, &ExecOptions::new(Origin::User)).unwrap();
    let before = ws.summary(&doc).unwrap();
    let to = dir.path().join("share").join("План.mykey");
    ws.write_copy_to(&doc, &to).unwrap();
    let copy = mk_format::load_from_path(&to).unwrap();
    assert_eq!(copy.presentation.title, "План");
    let after = ws.summary(&doc).unwrap();
    assert_eq!((after.path, after.dirty, after.draft, after.revision), (before.path, before.dirty, before.draft, before.revision));
}

/// «Выбрать тему» › «Стандартные (4:3)»: новый документ сразу нужного размера,
/// без шага отмены и без «Изменено».
#[test]
fn new_document_takes_slide_size_from_theme_chooser() {
    let dir = tempfile::tempdir().unwrap();
    let ws = drafts(dir.path());
    let doc = ws.create_document_sized(None, Some(mk_model::Size::new(1024.0, 768.0)), Origin::User);
    let size = ws.read(&doc, |s| s.presentation().slide_size).unwrap();
    assert_eq!((size.width, size.height), (1024.0, 768.0));
    assert!(!ws.summary(&doc).unwrap().dirty, "размер — часть нового документа, не правка");
    assert!(ws.undo(&doc, Origin::User).unwrap().is_none(), "отменять нечего");
    let wide = ws.create_document_sized(None, None, Origin::User);
    let size = ws.read(&wide, |s| s.presentation().slide_size).unwrap();
    assert_eq!((size.width, size.height), (1920.0, 1080.0), "по умолчанию широкие 16:9");
}

/// «Выбрать тему» › «Создать» и агент `new_document`: тема, размер слайда и язык — части
/// нового документа сразу, без шага отмены; неизвестная тема — ошибка, документа нет.
#[test]
fn chosen_document_takes_theme_size_and_language_without_undo() {
    let dir = tempfile::tempdir().unwrap();
    let ws = drafts(dir.path());
    let english = mk_model::DocumentLocale { language: Some("en".into()), region: Some("US".into()) };
    let doc = ws.create_chosen_document("black", Some(mk_model::Size::new(1024.0, 768.0)), english.clone(), Origin::User).unwrap();
    let (theme, size, locale) = ws.read(&doc, |s| (s.presentation().theme.id.0.clone(), s.presentation().slide_size, s.presentation().locale.clone())).unwrap();
    assert_eq!(theme, "black");
    assert_eq!((size.width, size.height), (1024.0, 768.0));
    assert_eq!(locale, english);
    assert!(!ws.summary(&doc).unwrap().dirty, "язык и размер — часть нового документа, не правка");
    assert!(ws.undo(&doc, Origin::User).unwrap().is_none(), "отменять нечего");
    let system = ws.create_chosen_document("white", None, Default::default(), Origin::User).unwrap();
    assert!(ws.read(&system, |s| s.presentation().locale.is_system()).unwrap(), "без языка — язык компьютера");
    let before = ws.documents().len();
    assert!(ws.create_chosen_document("нет-такой", None, Default::default(), Origin::User).is_err());
    assert_eq!(ws.documents().len(), before, "неизвестная тема — документа нет");
}

#[test]
fn draft_kept_at_quit_reopens_as_a_draft_that_asks_on_close() {
    // «Сохранить и завершить», как у Keynote: тронутый черновик записан на
    // месте и при следующем запуске открывается снова — без имени, и
    // закрытие опять спрашивает, оставить ли его.
    let dir = tempfile::tempdir().unwrap();
    let ws = drafts(dir.path());
    let doc = ws.create_document(None);
    edit(&ws, &doc);
    let file = path_of(&ws, &doc);
    ws.save(&doc, None, Origin::User).unwrap();

    let next = drafts(dir.path());
    let again = next.open_kept_draft(&file, Origin::System).unwrap();
    let s = next.summary(&again).unwrap();
    assert!(s.draft, "вернулся черновиком, без имени");
    assert!(!s.dirty);
    assert!(s.asks_on_close(), "закрытие без новых правок всё равно спрашивает");
    assert!(next.read(&again, |s| s.presentation().slides[0].skipped).unwrap(), "правки на месте");
    next.close(&again).unwrap();
    assert!(!file.exists(), "«Удалить» после возврата удаляет файл");
}
