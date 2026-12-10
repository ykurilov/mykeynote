//! Логика окон без Tauri: какой документ в каком окне и что делать при
//! закрытии документа с несохранёнными правками.
use std::collections::BTreeMap;

use mk_core::DocId;

/// Префикс метки окна редактора: `editor-1`, `editor-2`, …
pub const EDITOR_PREFIX: &str = "editor-";

/// Какой документ показывает какое окно редактора. Одна презентация — одно окно.
#[derive(Default)]
pub struct Registry {
    /// Метка окна → документ, в порядке открытия окон.
    windows: BTreeMap<u32, DocId>,
    next: u32,
}

impl Registry {
    /// Документ открыт. Возвращает метку нового окна или `None`, если у
    /// документа окно уже есть.
    pub fn open(&mut self, doc: &DocId) -> Option<String> {
        if self.label_of(doc).is_some() {
            return None;
        }
        self.next += 1;
        self.windows.insert(self.next, doc.clone());
        Some(format!("{EDITOR_PREFIX}{}", self.next))
    }

    pub fn label_of(&self, doc: &DocId) -> Option<String> {
        self.windows.iter().find(|(_, d)| *d == doc).map(|(n, _)| format!("{EDITOR_PREFIX}{n}"))
    }

    pub fn doc_of(&self, label: &str) -> Option<DocId> {
        let n: u32 = label.strip_prefix(EDITOR_PREFIX)?.parse().ok()?;
        self.windows.get(&n).cloned()
    }

    /// Документ закрыт: забыть его окно и вернуть метку, чтобы окно убрать.
    pub fn close(&mut self, doc: &DocId) -> Option<String> {
        let label = self.label_of(doc)?;
        self.windows.retain(|_, d| d != doc);
        Some(label)
    }

    /// Документы в порядке открытия окон (для вопросов при выходе).
    pub fn docs(&self) -> Vec<DocId> {
        self.windows.values().cloned().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }
}

/// Ответ на вопрос «Сохранить изменения?».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Save,
    /// Лист сохранения черновика уже сохранил его под новым именем.
    SavedAs,
    DontSave,
    Cancel,
}

/// Чем кончился системный лист «Вы хотите оставить этот новый документ?».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeepDraftSheet {
    Cancelled,
    /// «Сохранить»: файл записан туда, куда указал человек.
    Saved,
    /// «Удалить».
    Deleted,
}

/// Ответ листа черновика для [`close_step`]. Решает кнопка листа, а не то,
/// остался ли документ черновиком: «Сохранить» с тем же именем в той же
/// папке оставляет файл на месте, и закрытие не должно его удалить.
pub fn keep_draft_answer(workspace: &mk_core::Workspace, doc: &DocId, sheet: KeepDraftSheet) -> Answer {
    match sheet {
        KeepDraftSheet::Cancelled => Answer::Cancel,
        KeepDraftSheet::Deleted => Answer::DontSave,
        KeepDraftSheet::Saved => {
            let _ = workspace.keep_draft_in_place(doc);
            Answer::SavedAs
        }
    }
}

pub const REVIEW_CHANGES: &str = "Просмотреть изменения…";
pub const CANCEL: &str = "Отменить";
pub const SAVE_AND_QUIT: &str = "Сохранить и завершить";

/// Ответ окна «Хотите просмотреть эти изменения перед завершением?».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuitReview {
    /// Спросить про каждый документ и выйти.
    Review,
    /// Записать все правки и выйти; черновики вернутся при запуске.
    SaveAndQuit,
    /// Остаться.
    Cancel,
}

/// Какую кнопку окна выхода нажали: `pressed` — её текст, `None` — окно
/// закрылось без кнопки.
pub fn quit_review_answer(pressed: Option<&str>) -> QuitReview {
    match pressed {
        Some(CANCEL) | None => QuitReview::Cancel,
        Some(SAVE_AND_QUIT) => QuitReview::SaveAndQuit,
        Some(_) => QuitReview::Review,
    }
}

/// Клавиша кнопки `index` в предупреждении, как у Keynote: первая — Return,
/// кнопка отмены — Esc, остальные — без клавиши.
pub fn alert_key_equivalent(index: usize, cancel: Option<usize>) -> &'static str {
    if Some(index) == cancel {
        "\u{1b}"
    } else if index == 0 {
        "\r"
    } else {
        ""
    }
}

/// Какую кнопку нажали: ответ `NSAlert` — 1000 для первой кнопки, дальше по
/// порядку. Другой ответ — окно закрылось без кнопки.
pub fn alert_pressed<'a>(response: isize, buttons: &[&'a str]) -> Option<&'a str> {
    usize::try_from(response - 1000).ok().and_then(|i| buttons.get(i).copied())
}

/// Где показать предупреждение.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertPlace {
    /// Листом на окне.
    Sheet,
    /// Посреди экрана.
    Centered,
    /// Окно, о котором спрашивали, уже закрыто — не показывать, ответа нет.
    WindowGone,
}

/// `wanted_sheet` — спрашивали про окно; `window_alive` — его `NSWindow` ещё есть.
pub fn alert_place(wanted_sheet: bool, window_alive: bool) -> AlertPlace {
    match (wanted_sheet, window_alive) {
        (false, _) => AlertPlace::Centered,
        (true, true) => AlertPlace::Sheet,
        (true, false) => AlertPlace::WindowGone,
    }
}

/// Ждать ответа предупреждения. Окно закрыли, пока висел лист, или ответ уже
/// не придёт — `None`, чтобы закрытие и выход не зависли навсегда.
pub fn wait_alert_answer<T>(answers: &std::sync::mpsc::Receiver<T>, mut window_alive: impl FnMut() -> bool, tick: std::time::Duration) -> Option<T> {
    use std::sync::mpsc::RecvTimeoutError;
    loop {
        match answers.recv_timeout(tick) {
            Ok(response) => return Some(response),
            Err(RecvTimeoutError::Disconnected) => return None,
            Err(RecvTimeoutError::Timeout) if !window_alive() => return None,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

/// Что делать после ответа в окне выхода.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuitStep {
    /// Остаться.
    Stay,
    /// Всё записано — выйти.
    Exit,
    /// Спросить про каждый документ.
    ReviewEach,
}

/// Решение после окна выхода. `save_all` вызывается только для «Сохранить и
/// завершить»; не вышло записать — спросить про каждый документ, ничего не
/// бросая.
pub fn quit_step(review: QuitReview, save_all: impl FnOnce() -> bool) -> QuitStep {
    match review {
        QuitReview::Cancel => QuitStep::Stay,
        QuitReview::SaveAndQuit if save_all() => QuitStep::Exit,
        QuitReview::Review | QuitReview::SaveAndQuit => QuitStep::ReviewEach,
    }
}

/// «Сохранить и завершить», как у Keynote: правки всех документов
/// записываются, тронутые черновики остаются в папке черновиков (их вернёт
/// следующий запуск), нетронутые удаляются. Если хоть один документ не
/// записался, ничего не закрывается и список для запуска не пишется.
/// Ошибка — текст для человека.
pub fn save_and_quit_into(workspace: &mk_core::Workspace, drafts: Option<&std::path::Path>) -> Result<(), String> {
    let documents = workspace.documents();
    for s in documents.iter().filter(|s| s.dirty) {
        let name = s.path.as_deref().and_then(|p| std::path::Path::new(p).file_stem()).map_or(s.title.clone(), |n| n.to_string_lossy().into_owned());
        workspace.save(&s.id, None, mk_core::Origin::User).map_err(|e| format!("Документ «{name}» не сохранён: {e}"))?;
    }
    let mut kept = vec![];
    for s in &documents {
        if s.draft && !s.asks_on_close() {
            workspace.close(&s.id).map_err(|e| e.to_string())?;
        } else if s.draft {
            kept.extend(s.path.as_deref().map(std::path::PathBuf::from));
        }
    }
    match drafts {
        Some(folder) => {
            // Не открывшиеся в прошлый раз остаются в списке вместе с новыми.
            for earlier in kept_drafts_in(folder) {
                if !kept.contains(&earlier) {
                    kept.push(earlier);
                }
            }
            remember_kept_drafts(folder, &kept).map_err(|e| format!("Список черновиков для следующего запуска не записан: {e}"))
        }
        None if kept.is_empty() => Ok(()),
        None => Err("Нет папки черновиков — черновики не вернутся при запуске.".into()),
    }
}

/// Список черновиков для следующего запуска — в папке черновиков, как у
/// Keynote список «Autosave Information».
const KEPT_DRAFTS: &str = ".open-at-launch.json";

/// Запомнить черновики для следующего запуска (файл в папке черновиков).
pub fn remember_kept_drafts(drafts: &std::path::Path, kept: &[std::path::PathBuf]) -> std::io::Result<()> {
    let list = drafts.join(KEPT_DRAFTS);
    if kept.is_empty() {
        return match std::fs::remove_file(&list) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    std::fs::create_dir_all(drafts)?;
    std::fs::write(list, serde_json::to_vec(kept)?)
}

/// Файлы из списка для запуска, которые ещё лежат прямо в папке черновиков.
fn kept_drafts_in(drafts: &std::path::Path) -> Vec<std::path::PathBuf> {
    let listed: Vec<std::path::PathBuf> = std::fs::read(drafts.join(KEPT_DRAFTS)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let folder = drafts.canonicalize().unwrap_or_else(|_| drafts.to_path_buf());
    listed.into_iter().filter(|p| p.canonicalize().is_ok_and(|p| p.parent() == Some(folder.as_path()) && (p.is_file() || is_package(&p)))).collect()
}

/// Папка — черновик, только если это пакет презентации.
fn is_package(path: &std::path::Path) -> bool {
    path.is_dir() && mk_format::inspect_path(path).is_ok()
}

/// Открыть черновики, оставленные «Сохранить и завершить». Берутся только
/// файлы прямо в папке черновиков: черновик удаляется по «Не сохранять», чужой
/// файл так потерять нельзя. Не открывшиеся остаются в списке до следующего
/// запуска, пропавшие и чужие из него уходят.
pub fn reopen_kept_drafts(workspace: &mk_core::Workspace, drafts: &std::path::Path) -> Vec<DocId> {
    if !drafts.join(KEPT_DRAFTS).exists() {
        return vec![];
    }
    let (mut opened, mut failed) = (vec![], vec![]);
    for path in kept_drafts_in(drafts) {
        match workspace.open_kept_draft(&path, mk_core::Origin::System) {
            Ok(id) => opened.push(id),
            Err(e) => {
                eprintln!("черновик {} не открылся: {e}", path.display());
                failed.push(path);
            }
        }
    }
    if let Err(e) = remember_kept_drafts(drafts, &failed) {
        eprintln!("список черновиков для запуска не обновлён: {e}");
    }
    opened
}

/// Что делать с документом, который просят закрыть.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloseStep {
    /// Правок нет или лист сам сохранил — закрыть.
    Close,
    /// Правки решили не сохранять («Не сохранять», «Удалить», «Удалить копию») — закрыть.
    Discard,
    /// Сохранить в его файл, затем закрыть.
    SaveThenClose,
    /// Файла нет — спросить, куда сохранить, затем закрыть.
    AskPathThenClose,
    /// Отменили — документ остаётся открытым.
    Keep,
}

/// Сколько пустая презентация запуска ждёт файл из Finder. Дольше — она уже
/// рабочее окно человека и не закрывается сама.
pub const LAUNCH_DRAFT_WAITS: std::time::Duration = std::time::Duration::from_secs(60);

/// Пустая презентация, созданная при запуске, уступает место файлу, открытому
/// из Finder, — как у Keynote: если её не трогали и файл пришёл вскоре после запуска.
pub fn gives_way_to_opened_file(summary: &mk_core::DocumentSummary, age: std::time::Duration) -> bool {
    age < LAUNCH_DRAFT_WAITS && summary.draft && !summary.asks_on_close()
}

/// Решить, как закрывать документ. `ask` вызывается, только если без
/// ответа человека закрывать нельзя.
pub fn close_step(summary: &mk_core::DocumentSummary, ask: impl FnOnce() -> Answer) -> CloseStep {
    if !summary.asks_on_close() {
        return CloseStep::Close;
    }
    let has_path = summary.path.is_some() && !summary.draft;
    match ask() {
        Answer::Save if has_path => CloseStep::SaveThenClose,
        Answer::Save => CloseStep::AskPathThenClose,
        Answer::SavedAs => CloseStep::Close,
        Answer::DontSave => CloseStep::Discard,
        Answer::Cancel => CloseStep::Keep,
    }
}

/// Спросить ли снова после шага закрытия: правки, сделанные, пока висела
/// запись, в файл не попали; черновик, сохранённый из листа, тоже уже не
/// черновик и проверяется ещё раз.
pub fn asks_again(step: &CloseStep, was_draft: bool, dirty_now: bool) -> bool {
    dirty_now && match step {
        CloseStep::SaveThenClose | CloseStep::AskPathThenClose => true,
        CloseStep::Close => was_draft,
        CloseStep::Discard | CloseStep::Keep => false,
    }
}

/// Чем кончилась попытка закрыть документ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closing {
    Closed,
    /// Пользователь отменил вопрос или запись не удалась — документ открыт.
    Kept,
    /// Документ уже закрывается (окно ждёт записи): второй вопрос не нужен.
    AlreadyClosing,
}

/// Выход из приложения: закрывать документы по очереди. Первая отмена
/// останавливает выход (остальные документы не трогаются). Документ, который
/// уже закрывается, — дождаться (`wait_closed`: `true` — закрылся). `true` —
/// все документы закрыты, можно выходить.
pub fn quit_all(docs: &[DocId], mut try_close: impl FnMut(&DocId) -> Closing, mut wait_closed: impl FnMut(&DocId) -> bool) -> bool {
    docs.iter().all(|d| match try_close(d) {
        Closing::Closed => true,
        Closing::Kept => false,
        Closing::AlreadyClosing => wait_closed(d),
    })
}

/// Что делать, пока запись перед закрытием не отвечает.
pub trait SlowWriteUi {
    /// Идёт выход из приложения (⌘Q).
    fn quitting(&self) -> bool;
    /// ⌘Q нажали ещё раз после прошлого вопроса (флаг сбрасывается).
    fn quit_pressed_again(&mut self) -> bool;
    /// «Диск не отвечает. Выйти без сохранения этого документа / Подождать».
    /// `true` — выйти без сохранения.
    fn ask_quit_without_saving(&mut self) -> bool;
    /// Обычное закрытие окна: сообщить, что диск не отвечает (один раз).
    fn warn(&mut self);
}

#[derive(Debug, PartialEq, Eq)]
pub enum Waited<T> {
    Done(T),
    /// Пользователь выбрал «Выйти без сохранения».
    Abandoned,
}

/// Ожидание записи перед закрытием. Время считается шагами ожидания, общими
/// для всех стадий закрытия (дождаться прошлой записи, затем своей).
pub struct SlowWrite {
    slow: std::time::Duration,
    waited: std::time::Duration,
    warned: bool,
    asked: bool,
}

impl SlowWrite {
    pub fn new(slow: std::time::Duration) -> Self {
        Self { slow, waited: std::time::Duration::ZERO, warned: false, asked: false }
    }

    /// Ждать, пока `poll` (ждёт не дольше шага) не вернёт итог. После `slow`:
    /// при выходе — вопрос «выйти без сохранения» (и снова на каждый
    /// повторный ⌘Q), при обычном закрытии — одно сообщение, ждать дальше.
    pub fn wait<T>(&mut self, tick: std::time::Duration, mut poll: impl FnMut(std::time::Duration) -> Option<T>, ui: &mut impl SlowWriteUi) -> Waited<T> {
        loop {
            if let Some(done) = poll(tick) {
                return Waited::Done(done);
            }
            self.waited += tick;
            if self.waited < self.slow {
                continue;
            }
            if ui.quitting() {
                let again = ui.quit_pressed_again();
                if !self.asked || again {
                    self.asked = true;
                    if ui.ask_quit_without_saving() {
                        return Waited::Abandoned;
                    }
                }
            } else if !self.warned {
                self.warned = true;
                ui.warn();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> DocId {
        DocId::from(s)
    }

    #[test]
    fn each_document_gets_its_own_window_once() {
        let mut r = Registry::default();
        let a = r.open(&d("d1")).unwrap();
        let b = r.open(&d("d2")).unwrap();
        assert!(a.starts_with(EDITOR_PREFIX) && b.starts_with(EDITOR_PREFIX));
        assert_ne!(a, b);
        assert_eq!(r.open(&d("d1")), None, "второе окно тому же документу не нужно");
        assert_eq!(r.label_of(&d("d2")), Some(b.clone()));
        assert_eq!(r.doc_of(&a), Some(d("d1")));
        assert_eq!(r.docs(), vec![d("d1"), d("d2")]);
    }

    #[test]
    fn closing_document_frees_its_window_and_labels_are_not_reused() {
        let mut r = Registry::default();
        let a = r.open(&d("d1")).unwrap();
        assert_eq!(r.close(&d("d1")), Some(a.clone()));
        assert_eq!(r.close(&d("d1")), None);
        assert!(r.is_empty());
        let b = r.open(&d("d2")).unwrap();
        assert_ne!(a, b, "у старого окна могли остаться события — метку не повторяем");
        assert_eq!(r.doc_of(&a), None);
    }

    fn summary(dirty: bool, draft: bool, revision: u64, path: Option<&str>) -> mk_core::DocumentSummary {
        mk_core::DocumentSummary {
            id: d("d1"),
            title: "Без названия".into(),
            path: path.map(Into::into),
            dirty,
            draft,
            reopened: false,
            untouched_copy: false,
            preview: false,
            protected: false,
            password_hint: None,
            package: false,
            revision,
            slide_count: 1,
            history: Default::default(),
        }
    }

    #[test]
    fn clean_document_and_untouched_draft_close_without_question() {
        assert_eq!(close_step(&summary(false, false, 3, Some("/a.mykey")), || panic!("не спрашивать")), CloseStep::Close);
        assert_eq!(close_step(&summary(false, true, 0, Some("/Без названия.mykey")), || panic!("не спрашивать")), CloseStep::Close);
    }

    #[test]
    fn only_an_untouched_launch_draft_gives_way_to_an_opened_file() {
        let fresh = std::time::Duration::from_millis(500);
        assert!(gives_way_to_opened_file(&summary(false, true, 0, Some("/Без названия.mykey")), fresh));
        assert!(!gives_way_to_opened_file(&summary(false, true, 2, Some("/Без названия.mykey")), fresh), "в черновике уже работали");
        assert!(!gives_way_to_opened_file(&summary(true, true, 1, Some("/Без названия.mykey")), fresh));
        assert!(!gives_way_to_opened_file(&summary(false, false, 0, Some("/План.mykey")), fresh), "файл не черновик");
    }

    #[test]
    fn launch_draft_left_open_for_a_minute_no_longer_gives_way() {
        let empty = summary(false, true, 0, Some("/Без названия.mykey"));
        assert!(gives_way_to_opened_file(&empty, LAUNCH_DRAFT_WAITS - std::time::Duration::from_secs(1)));
        assert!(!gives_way_to_opened_file(&empty, LAUNCH_DRAFT_WAITS), "через минуту пустая презентация — уже окно человека");
        assert!(!gives_way_to_opened_file(&empty, std::time::Duration::from_secs(3600)), "через час файл из Finder её не закрывает");
    }

    #[test]
    fn dirty_document_follows_the_answer() {
        let saved = summary(true, false, 1, Some("/a.mykey"));
        let new = summary(true, false, 1, None);
        assert_eq!(close_step(&saved, || Answer::Save), CloseStep::SaveThenClose);
        assert_eq!(close_step(&new, || Answer::Save), CloseStep::AskPathThenClose);
        assert_eq!(close_step(&new, || Answer::DontSave), CloseStep::Discard);
        assert_eq!(close_step(&saved, || Answer::Cancel), CloseStep::Keep);
    }

    #[test]
    fn edited_draft_closes_only_after_an_answer() {
        // Агент сохранил черновик на месте: правок «не сохранено» нет, но у
        // презентации нет ни имени, ни места — закрыть молча значит потерять её.
        let dir = std::env::temp_dir().join(format!("mk-close-draft-{}", std::process::id()));
        let ws = mk_core::Workspace::new();
        ws.set_drafts_folder(Some(dir.clone()));
        let doc = ws.create_document(None);
        let first = ws.read(&doc, |s| s.presentation().slides[0].id.clone()).unwrap();
        ws.execute(&doc, mk_core::Command::SetSlideSkipped { slide: first, skipped: true }, &mk_core::ExecOptions::new(mk_core::Origin::Agent)).unwrap();
        ws.save(&doc, None, mk_core::Origin::Agent).unwrap();
        let s = ws.summary(&doc).unwrap();
        let mut asked = 0;
        assert_eq!(
            close_step(&s, || {
                asked += 1;
                Answer::Cancel
            }),
            CloseStep::Keep
        );
        assert_eq!(asked, 1, "без ответа черновик с правками не закрывается");
        assert_eq!(close_step(&s, || Answer::SavedAs), CloseStep::Close, "лист сам сохранил под новым именем");
        assert_eq!(close_step(&s, || Answer::DontSave), CloseStep::Discard, "«Удалить»");
        ws.close(&doc).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn draft_saved_in_place_from_the_sheet_is_kept() {
        // В листе «Сохранить» оставили имя и папку черновика: файл тот же,
        // ядро считает его черновиком, но человек выбрал «Сохранить».
        let dir = std::env::temp_dir().join(format!("mk-keep-draft-{}", std::process::id()));
        let ws = mk_core::Workspace::new();
        ws.set_drafts_folder(Some(dir.clone()));
        let doc = ws.create_document(None);
        let first = ws.read(&doc, |s| s.presentation().slides[0].id.clone()).unwrap();
        ws.execute(&doc, mk_core::Command::SetSlideSkipped { slide: first, skipped: true }, &mk_core::ExecOptions::new(mk_core::Origin::User)).unwrap();
        let file = std::path::PathBuf::from(ws.summary(&doc).unwrap().path.unwrap());
        ws.save(&doc, Some(file.clone()), mk_core::Origin::User).unwrap();
        let answer = keep_draft_answer(&ws, &doc, KeepDraftSheet::Saved);
        assert_eq!(answer, Answer::SavedAs);
        assert_eq!(close_step(&ws.summary(&doc).unwrap(), || answer), CloseStep::Close);
        ws.close(&doc).unwrap();
        assert!(file.exists(), "сохранённый в листе файл не удаляется при закрытии");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn deleting_an_edited_copy_closes_it_without_asking_again() {
        // «Удалить копию» у правленой копии: лист не появляется снова, файл копии удаляется.
        let dir = std::env::temp_dir().join(format!("mk-delete-copy-{}", std::process::id()));
        let ws = mk_core::Workspace::new();
        ws.set_drafts_folder(Some(dir.clone()));
        let doc = ws.create_document(None);
        let copy = ws.duplicate(&doc, mk_core::Origin::User).unwrap();
        let first = ws.read(&copy, |s| s.presentation().slides[0].id.clone()).unwrap();
        ws.execute(&copy, mk_core::Command::SetSlideSkipped { slide: first, skipped: true }, &mk_core::ExecOptions::new(mk_core::Origin::Agent)).unwrap();
        let s = ws.summary(&copy).unwrap();
        assert!(s.draft && s.dirty, "копия — черновик с правками");
        let file = std::path::PathBuf::from(s.path.clone().unwrap());
        let step = close_step(&s, || keep_draft_answer(&ws, &copy, KeepDraftSheet::Deleted));
        assert!(!asks_again(&step, s.draft, ws.summary(&copy).unwrap().dirty), "после «Удалить копию» лист не спрашивает снова");
        ws.close(&copy).unwrap();
        assert!(!file.exists(), "файл удалённой копии стёрт");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn deleting_or_cancelling_in_the_draft_sheet() {
        let ws = mk_core::Workspace::new();
        let doc = ws.create_document(None);
        assert_eq!(keep_draft_answer(&ws, &doc, KeepDraftSheet::Deleted), Answer::DontSave);
        assert_eq!(keep_draft_answer(&ws, &doc, KeepDraftSheet::Cancelled), Answer::Cancel);
    }

    #[test]
    fn cancel_in_the_quit_alert_does_not_quit() {
        assert_eq!(quit_review_answer(Some(CANCEL)), QuitReview::Cancel, "«Отменить» в окне предупреждения — выхода нет");
        assert_eq!(quit_review_answer(None), QuitReview::Cancel, "окно закрылось без кнопки — выхода нет");
        assert_eq!(quit_review_answer(Some(REVIEW_CHANGES)), QuitReview::Review);
    }

    fn temp_folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("mk-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn skip_first(ws: &mk_core::Workspace, doc: &DocId) {
        let first = ws.read(doc, |s| s.presentation().slides[0].id.clone()).unwrap();
        ws.execute(doc, mk_core::Command::SetSlideSkipped { slide: first, skipped: true }, &mk_core::ExecOptions::new(mk_core::Origin::User)).unwrap();
    }

    #[test]
    fn save_and_quit_writes_edits_and_keeps_edited_drafts_for_next_launch() {
        let drafts = temp_folder("save-quit-drafts");
        let named_dir = temp_folder("save-quit-named");
        let ws = mk_core::Workspace::new();
        ws.set_drafts_folder(Some(drafts.clone()));
        let edited = ws.create_document(None);
        skip_first(&ws, &edited);
        let untouched = ws.create_document(None);
        let named = ws.create_document(None);
        ws.place_file(&named, &named_dir.join("Доклад"), mk_core::Origin::User).unwrap();
        skip_first(&ws, &named);
        let edited_file = std::path::PathBuf::from(ws.summary(&edited).unwrap().path.unwrap());
        let untouched_file = std::path::PathBuf::from(ws.summary(&untouched).unwrap().path.unwrap());

        save_and_quit_into(&ws, Some(&drafts)).unwrap();

        assert_eq!(kept_list(&drafts), vec![edited_file.clone()], "вернутся только тронутые черновики");
        assert!(!ws.summary(&edited).unwrap().dirty && !ws.summary(&named).unwrap().dirty, "все правки записаны");
        assert!(edited_file.exists());
        assert!(!untouched_file.exists(), "нетронутый черновик не нужен");
        let _ = (std::fs::remove_dir_all(drafts), std::fs::remove_dir_all(named_dir));
    }

    #[test]
    fn kept_drafts_reopen_once_at_next_launch() {
        let drafts = temp_folder("restore-drafts");
        let ws = mk_core::Workspace::new();
        ws.set_drafts_folder(Some(drafts.clone()));
        let a = ws.create_document(None);
        skip_first(&ws, &a);
        let b = ws.create_document(None);
        skip_first(&ws, &b);
        save_and_quit_into(&ws, Some(&drafts)).unwrap();
        let kept = kept_list(&drafts);
        std::fs::remove_file(&kept[1]).unwrap(); // файл убрали между запусками

        let next = mk_core::Workspace::new();
        next.set_drafts_folder(Some(drafts.clone()));
        let reopened = reopen_kept_drafts(&next, &drafts);
        assert_eq!(reopened.len(), 1, "пропавший файл пропускается");
        let s = next.summary(&reopened[0]).unwrap();
        assert!(s.draft && s.asks_on_close());
        assert!(reopen_kept_drafts(&mk_core::Workspace::new(), &drafts).is_empty(), "только при следующем запуске, не всегда");
        let _ = std::fs::remove_dir_all(drafts);
    }

    /// Черновик со слайдом, на котором таблица `=СЛЧИС()`.
    fn draft_with_random_number(drafts: &std::path::Path, name: &str) -> std::path::PathBuf {
        use mk_model::*;
        let mut doc = Document { presentation: mk_themes::new_presentation(mk_themes::default_theme()), media: Default::default() };
        let table = TableObject::new(vec![100.0], vec![TableRow { height: 40.0, cells: vec![TableCell::new("=СЛЧИС()")] }]);
        let frame = Frame { x: 0.0, y: 0.0, width: 100.0, height: 40.0, rotation: 0.0 };
        std::sync::Arc::make_mut(&mut doc.presentation.slides[0]).objects.push(SlideObject::new(frame, ObjectContent::Table(table)));
        let path = drafts.join(name);
        mk_format::save_to_path(&doc, &path).unwrap();
        path
    }

    #[test]
    fn kept_drafts_reopen_each_with_its_own_formula_moment() {
        // Как в Keynote: у каждого вернувшегося черновика свой миг для СЛЧИС,
        // СЕГОДНЯ и ТДАТА, а не общий запасной миг процесса.
        let drafts = temp_folder("restore-moment");
        let kept = [draft_with_random_number(&drafts, "Без названия.mykey"), draft_with_random_number(&drafts, "Без названия 2.mykey")];
        remember_kept_drafts(&drafts, &kept).unwrap();
        let ws = mk_core::Workspace::new();
        ws.set_drafts_folder(Some(drafts.clone()));
        let reopened = reopen_kept_drafts(&ws, &drafts);
        assert_eq!(reopened.len(), 2);
        let random = |id: &DocId| {
            ws.read(id, |s| {
                let p = s.presentation();
                let o = &p.slides[0].objects.iter().find(|o| matches!(o.content, mk_model::ObjectContent::Table(_))).unwrap();
                let mk_model::ObjectContent::Table(t) = &o.content else { unreachable!() };
                t.values_in(&o.id, p).text(t, 0, 0)
            })
            .unwrap()
        };
        assert_ne!(random(&reopened[0]), random(&reopened[1]), "у черновиков общий миг — одинаковые СЛЧИС");
        let _ = std::fs::remove_dir_all(drafts);
    }

    fn kept_list(drafts: &std::path::Path) -> Vec<std::path::PathBuf> {
        std::fs::read(drafts.join(KEPT_DRAFTS)).map(|b| serde_json::from_slice(&b).unwrap()).unwrap_or_default()
    }

    #[test]
    fn failed_save_during_save_and_quit_loses_nothing() {
        let drafts = temp_folder("save-fail-drafts");
        let named_dir = temp_folder("save-fail-named");
        let ws = mk_core::Workspace::new();
        ws.set_drafts_folder(Some(drafts.clone()));
        let edited = ws.create_document(None);
        skip_first(&ws, &edited);
        let untouched = ws.create_document(None);
        let broken = ws.create_document(None);
        ws.place_file(&broken, &named_dir.join("Доклад"), mk_core::Origin::User).unwrap();
        skip_first(&ws, &broken);
        // Папку документа подменили файлом — записать его нельзя.
        std::fs::remove_dir_all(&named_dir).unwrap();
        std::fs::write(&named_dir, b"").unwrap();
        let edited_file = std::path::PathBuf::from(ws.summary(&edited).unwrap().path.unwrap());
        let untouched_file = std::path::PathBuf::from(ws.summary(&untouched).unwrap().path.unwrap());

        let error = save_and_quit_into(&ws, Some(&drafts)).unwrap_err();

        assert!(error.contains("Доклад"), "человеку названа причина: {error}");
        assert!(!drafts.join(KEPT_DRAFTS).exists(), "список для запуска не записан");
        assert!(ws.summary(&broken).unwrap().dirty, "незаписанная правка осталась в документе");
        assert!(edited_file.exists() && ws.summary(&edited).is_ok(), "тронутый черновик на месте и открыт");
        assert!(untouched_file.exists() && ws.summary(&untouched).is_ok(), "ничего не закрыто до успеха");
        assert_eq!(quit_step(QuitReview::SaveAndQuit, || false), QuitStep::ReviewEach, "дальше — вопрос про каждый документ");
        let _ = (std::fs::remove_dir_all(drafts), std::fs::remove_file(named_dir));
    }

    #[test]
    fn quit_step_after_the_quit_alert() {
        assert_eq!(quit_step(QuitReview::SaveAndQuit, || true), QuitStep::Exit);
        assert_eq!(quit_step(QuitReview::SaveAndQuit, || false), QuitStep::ReviewEach);
        assert_eq!(quit_step(QuitReview::Review, || panic!("не записывать")), QuitStep::ReviewEach);
        assert_eq!(quit_step(QuitReview::Cancel, || panic!("не записывать")), QuitStep::Stay);
    }

    #[test]
    fn draft_that_fails_to_open_stays_in_the_launch_list() {
        let drafts = temp_folder("restore-broken");
        let broken = drafts.join("Без названия.mykey");
        std::fs::write(&broken, b"not a presentation").unwrap();
        remember_kept_drafts(&drafts, &[broken.clone()]).unwrap();

        assert!(reopen_kept_drafts(&mk_core::Workspace::new(), &drafts).is_empty());
        assert_eq!(kept_list(&drafts), vec![broken.clone()], "следующий запуск о нём знает");
        assert!(broken.exists());
        let _ = std::fs::remove_dir_all(drafts);
    }

    #[test]
    fn draft_that_failed_to_open_survives_the_next_save_and_quit() {
        let drafts = temp_folder("restore-broken-again");
        let broken = drafts.join("Без названия.mykey");
        std::fs::write(&broken, b"not a presentation").unwrap();
        remember_kept_drafts(&drafts, &[broken.clone()]).unwrap();
        let ws = mk_core::Workspace::new();
        ws.set_drafts_folder(Some(drafts.clone()));
        assert!(reopen_kept_drafts(&ws, &drafts).is_empty());
        let fresh = ws.create_document(None);
        skip_first(&ws, &fresh);
        let fresh_file = std::path::PathBuf::from(ws.summary(&fresh).unwrap().path.unwrap());

        save_and_quit_into(&ws, Some(&drafts)).unwrap();

        let list = kept_list(&drafts);
        assert!(list.contains(&fresh_file) && list.contains(&broken), "прежний не открывшийся остался вместе с новым: {list:?}");
        let _ = std::fs::remove_dir_all(drafts);
    }

    #[test]
    fn launch_list_opens_only_files_in_the_drafts_folder() {
        let drafts = temp_folder("restore-foreign-drafts");
        let elsewhere = temp_folder("restore-foreign-other");
        let ws = mk_core::Workspace::new();
        let doc = ws.create_document(None);
        ws.place_file(&doc, &elsewhere.join("Чужой"), mk_core::Origin::User).unwrap();
        let foreign = std::path::PathBuf::from(ws.summary(&doc).unwrap().path.unwrap());
        remember_kept_drafts(&drafts, &[foreign.clone(), drafts.join("../restore-foreign-other/Чужой.mykey")]).unwrap();

        assert!(reopen_kept_drafts(&mk_core::Workspace::new(), &drafts).is_empty(), "чужой файл не открывается черновиком");
        assert!(foreign.exists());
        assert!(kept_list(&drafts).is_empty(), "чужие пути уходят из списка");
        let _ = (std::fs::remove_dir_all(drafts), std::fs::remove_dir_all(elsewhere));
    }

    #[test]
    fn quit_alert_keys_like_keynote() {
        let keys: Vec<_> = (0..3).map(|i| alert_key_equivalent(i, Some(2))).collect();
        assert_eq!(keys, ["\r", "", "\u{1b}"], "«Просмотреть изменения…» — Return, «Отменить» — Esc");
        assert_eq!(alert_key_equivalent(0, None), "\r", "единственная кнопка — Return");
        assert_eq!(alert_key_equivalent(0, Some(0)), "\u{1b}");
    }

    #[test]
    fn alert_reply_names_the_pressed_button() {
        let buttons = [REVIEW_CHANGES, SAVE_AND_QUIT, CANCEL];
        assert_eq!(alert_pressed(1000, &buttons), Some(REVIEW_CHANGES));
        assert_eq!(alert_pressed(1001, &buttons), Some(SAVE_AND_QUIT));
        assert_eq!(quit_review_answer(alert_pressed(1002, &buttons)), QuitReview::Cancel);
        assert_eq!(quit_review_answer(alert_pressed(1003, &buttons)), QuitReview::Cancel, "лишний номер — не выход");
        assert_eq!(quit_review_answer(alert_pressed(-1001, &buttons)), QuitReview::Cancel, "окно закрылось без кнопки — выхода нет");
    }

    #[test]
    fn alert_for_a_closed_window_is_not_shown() {
        assert_eq!(alert_place(true, false), AlertPlace::WindowGone);
        assert_eq!(alert_place(true, true), AlertPlace::Sheet);
        assert_eq!(alert_place(false, false), AlertPlace::Centered);
    }

    #[test]
    fn closing_the_window_under_a_sheet_ends_the_wait() {
        let tick = std::time::Duration::from_millis(5);
        let (tx, rx) = std::sync::mpsc::channel::<isize>();
        let mut checks = 0;
        assert_eq!(wait_alert_answer(&rx, || { checks += 1; checks < 3 }, tick), None, "окно закрыли, ответа нет — ожидание кончается");
        tx.send(1001).unwrap();
        assert_eq!(wait_alert_answer(&rx, || true, tick), Some(1001));
        drop(tx);
        assert_eq!(wait_alert_answer(&rx, || true, tick), None, "ответ уже не придёт");
        assert_eq!(quit_review_answer(None), QuitReview::Cancel, "без ответа выхода нет");
    }

    #[test]
    fn save_and_quit_in_the_quit_alert() {
        assert_eq!(quit_review_answer(Some(SAVE_AND_QUIT)), QuitReview::SaveAndQuit);
    }

    fn no_wait(_: &DocId) -> bool {
        panic!("ждать нечего")
    }

    #[test]
    fn quit_stops_at_first_cancel() {
        let docs = [d("d1"), d("d2"), d("d3")];
        let mut asked = vec![];
        let done = quit_all(
            &docs,
            |doc| {
                asked.push(doc.clone());
                if doc == &d("d2") { Closing::Kept } else { Closing::Closed }
            },
            no_wait,
        );
        assert!(!done);
        assert_eq!(asked, vec![d("d1"), d("d2")]);
        assert!(quit_all(&docs, |_| Closing::Closed, no_wait));
        assert!(quit_all(&[], |_| Closing::Kept, no_wait));
    }

    #[test]
    fn quit_waits_for_a_document_already_closing() {
        let docs = [d("d1"), d("d2")];
        let mut waited = vec![];
        let closing = |doc: &DocId| if doc == &d("d1") { Closing::AlreadyClosing } else { Closing::Closed };
        assert!(
            quit_all(&docs, closing, |doc| {
                waited.push(doc.clone());
                true
            }),
            "окно закрылось — выход идёт дальше"
        );
        assert_eq!(waited, vec![d("d1")]);
        let mut next = vec![];
        let done = quit_all(
            &docs,
            |doc| {
                next.push(doc.clone());
                closing(doc)
            },
            |_| false,
        );
        assert!(!done, "в окне отменили вопрос — выхода нет");
        assert_eq!(next, vec![d("d1")], "дальше не идём");
    }

    #[derive(Default)]
    struct Ui {
        quitting: bool,
        again: Vec<bool>,
        answers: Vec<bool>,
        asked: usize,
        warned: usize,
    }

    impl SlowWriteUi for Ui {
        fn quitting(&self) -> bool {
            self.quitting
        }
        fn quit_pressed_again(&mut self) -> bool {
            if self.again.is_empty() { false } else { self.again.remove(0) }
        }
        fn ask_quit_without_saving(&mut self) -> bool {
            self.asked += 1;
            self.answers.remove(0)
        }
        fn warn(&mut self) {
            self.warned += 1;
        }
    }

    const TICK: Duration = Duration::from_millis(250);
    use std::time::Duration;

    /// Опрос, который отвечает на `n`-м шаге.
    fn answers_at(n: usize) -> impl FnMut(Duration) -> Option<&'static str> {
        let mut step = 0;
        move |_| {
            step += 1;
            (step == n).then_some("записано")
        }
    }

    #[test]
    fn quick_write_asks_nothing() {
        let mut ui = Ui { quitting: true, ..Ui::default() };
        let mut wait = SlowWrite::new(Duration::from_secs(10));
        assert_eq!(wait.wait(TICK, answers_at(3), &mut ui), Waited::Done("записано"));
        assert_eq!((ui.asked, ui.warned), (0, 0));
    }

    #[test]
    fn quitting_asks_after_ten_seconds_and_can_abandon() {
        let mut ui = Ui { quitting: true, answers: vec![true], ..Ui::default() };
        let mut wait = SlowWrite::new(Duration::from_secs(10));
        let mut steps = 0;
        let result = wait.wait(
            TICK,
            |_| {
                steps += 1;
                None::<()>
            },
            &mut ui,
        );
        assert_eq!(result, Waited::Abandoned);
        assert_eq!(steps, 40, "вопрос — ровно через 10 с");
        assert_eq!((ui.asked, ui.warned), (1, 0));
    }

    #[test]
    fn wait_answer_asks_again_only_on_repeated_quit() {
        // «Подождать», потом шаги без повторного ⌘Q — тишина; повторный ⌘Q — тот же вопрос.
        let mut ui = Ui { quitting: true, answers: vec![false, true], again: vec![false, false, false, false, false, true], ..Ui::default() };
        let mut wait = SlowWrite::new(Duration::from_secs(10));
        assert_eq!(wait.wait(TICK, |_| None::<()>, &mut ui), Waited::Abandoned);
        assert_eq!(ui.asked, 2);
    }

    #[test]
    fn plain_close_warns_once_and_keeps_waiting() {
        let mut ui = Ui::default();
        let mut wait = SlowWrite::new(Duration::from_secs(10));
        assert_eq!(wait.wait(TICK, answers_at(100), &mut ui), Waited::Done("записано"));
        assert_eq!((ui.asked, ui.warned), (0, 1));
    }

    #[test]
    fn quit_during_a_slow_window_close_asks_at_once() {
        // Окно закрывалось, диск завис, сообщение уже показано; потом ⌘Q.
        let mut ui = Ui { answers: vec![true], ..Ui::default() };
        let mut wait = SlowWrite::new(Duration::from_secs(10));
        let step = std::cell::Cell::new(0);
        let result = wait.wait(
            TICK,
            |_| {
                step.set(step.get() + 1);
                None::<()>
            },
            &mut WhenQuit { ui: &mut ui, step: &step, at: 60 },
        );
        assert_eq!(result, Waited::Abandoned);
        assert_eq!((ui.asked, ui.warned), (1, 1));
        assert_eq!(step.get(), 60, "вопрос на первом шаге после ⌘Q");
    }

    /// Ui, у которого выход начинается с шага `at`.
    struct WhenQuit<'a> {
        ui: &'a mut Ui,
        step: &'a std::cell::Cell<usize>,
        at: usize,
    }

    impl SlowWriteUi for WhenQuit<'_> {
        fn quitting(&self) -> bool {
            self.step.get() >= self.at
        }
        fn quit_pressed_again(&mut self) -> bool {
            self.ui.quit_pressed_again()
        }
        fn ask_quit_without_saving(&mut self) -> bool {
            self.ui.ask_quit_without_saving()
        }
        fn warn(&mut self) {
            self.ui.warn()
        }
    }

    #[test]
    fn time_is_shared_between_waits() {
        // 6 с ждали прошлую запись, 4 с — свою: вопрос на 10-й секунде.
        let mut ui = Ui { quitting: true, answers: vec![true], ..Ui::default() };
        let mut wait = SlowWrite::new(Duration::from_secs(10));
        assert_eq!(wait.wait(TICK, answers_at(25), &mut ui), Waited::Done("записано"));
        let mut steps = 0;
        let result = wait.wait(
            TICK,
            |_| {
                steps += 1;
                None::<()>
            },
            &mut ui,
        );
        assert_eq!(result, Waited::Abandoned);
        assert_eq!(steps, 16);
    }
}
