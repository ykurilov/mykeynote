//! «Файл › Открыть недавние», как у Keynote: последние открытые и сохранённые
//! презентации, свежие сверху. Список один на всю программу и хранится в её
//! настройках, поэтому инструмент `recent` работает только с открытым
//! приложением ([`RecentHost`]).
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::output::{AResult, AgentError, ToolOutput};
use crate::values::Fields;

/// Сколько пунктов в меню: столько же у Keynote (настройка macOS «Недавние объекты» по умолчанию).
pub const MAX_RECENT: usize = 10;

/// Недавние презентации, свежие первыми.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RecentDocuments {
    items: Vec<RecentItem>,
}

/// Файл в списке: путь и закладка macOS (base64), по которой Keynote находит
/// переименованный или перенесённый файл.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct RecentItem {
    path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bookmark: Option<String>,
}

/// Пункт меню: путь файла, имя файла и — у одноимённых — папка.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RecentEntry {
    pub path: String,
    /// Имя файла с расширением, как у Keynote.
    pub name: String,
    /// Папка, если в списке есть другой файл с тем же именем.
    pub folder: Option<String>,
}

impl RecentEntry {
    /// Подпись пункта: «План.mykey» или «План.mykey — Работа».
    pub fn title(&self) -> String {
        match &self.folder {
            Some(f) => format!("{} — {f}", self.name),
            None => self.name.clone(),
        }
    }
}

impl RecentDocuments {
    /// Список из файла настроек: пустые и повторы выброшены, лишнее обрезано; испорченный — пустой.
    pub fn from_saved(v: &Value) -> Self {
        let mut r = Self::default();
        let Some(items) = v.get("items").and_then(Value::as_array) else { return r };
        for item in items {
            let Some(path) = item.get("path").and_then(Value::as_str).filter(|p| !p.is_empty()) else { continue };
            let bookmark = item.get("bookmark").and_then(Value::as_str).map(String::from);
            if r.items.len() < MAX_RECENT && !r.items.iter().any(|q| same(&q.path, path)) {
                r.items.push(RecentItem { path: path.to_string(), bookmark });
            }
        }
        r
    }

    /// Файл открыт или сохранён: он встаёт первым. `bookmark` — его закладка, если удалось сделать.
    /// Вернёт `true`, если список изменился.
    pub fn note(&mut self, path: &Path, bookmark: Option<String>) -> bool {
        let Some(path) = path.to_str().filter(|p| !p.is_empty()) else { return false };
        if let Some(first) = self.items.first_mut().filter(|i| i.path == path) {
            if bookmark.is_none() || first.bookmark == bookmark {
                return false;
            }
            first.bookmark = bookmark;
            return true;
        }
        let known = self.items.iter().find(|i| same(&i.path, path)).and_then(|i| i.bookmark.clone());
        self.items.retain(|i| !same(&i.path, path));
        self.items.insert(0, RecentItem { path: path.to_string(), bookmark: bookmark.or(known) });
        self.items.truncate(MAX_RECENT);
        true
    }

    /// Закладка файла готова (её делают на диске, позже записи): дописать на место, порядок
    /// не трогать — иначе два открытия подряд встанут наоборот. Вернёт `true`, если изменилось.
    pub fn set_bookmark(&mut self, path: &Path, bookmark: String) -> bool {
        let Some(path) = path.to_str() else { return false };
        match self.items.iter_mut().find(|i| same(&i.path, path)) {
            Some(item) if item.bookmark.as_deref() != Some(bookmark.as_str()) => {
                item.bookmark = Some(bookmark);
                true
            }
            _ => false,
        }
    }

    /// Пройти по закладкам: `locate(путь, закладка)` вернёт, где файл сейчас, и свежую закладку
    /// (`None` — не нашёлся, пункт остаётся как был). Трогает диск — не на главной нити.
    /// Вернёт `true`, если список изменился.
    pub fn follow(&mut self, locate: impl Fn(&str, Option<&str>) -> Option<(String, Option<String>)>) -> bool {
        let mut followed: Vec<RecentItem> = Vec::with_capacity(self.items.len());
        for item in &self.items {
            let moved = item.bookmark.as_deref().and_then(|b| locate(&item.path, Some(b)));
            let item = match moved {
                Some((path, bookmark)) => RecentItem { path, bookmark: bookmark.or_else(|| item.bookmark.clone()) },
                None => item.clone(),
            };
            if !followed.iter().any(|q| same(&q.path, &item.path)) {
                followed.push(item);
            }
        }
        let changed = followed != self.items;
        self.items = followed;
        changed
    }

    /// С какой папки начать окно «Открыть…»: папка текущего файла, иначе последнего в списке.
    pub fn open_folder(&self, current: Option<&Path>) -> Option<String> {
        let file = current.map(Path::to_path_buf).or_else(|| self.items.first().map(|i| Path::new(&i.path).to_path_buf()))?;
        file.parent().and_then(Path::to_str).filter(|d| !d.is_empty()).map(String::from)
    }

    /// Список из файла настроек; нет файла или он испорчен — пустой.
    pub fn load(path: &Path) -> Self {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| Self::from_saved(&v)).unwrap_or_default()
    }

    /// Записать во временный файл рядом и переименовать: оборванная запись не портит прежний список.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(&tmp, path)
    }

    /// [`follow`](Self::follow) и [`entries`](Self::entries) в своей нити: проверка файла на
    /// отключённом диске может висеть, а звать это будет окно. В `deliver` уходят список после
    /// закладок (`None` — не изменился) и готовые пункты.
    pub fn refresh_off_thread(
        &self,
        locate: impl Fn(&str, Option<&str>) -> Option<(String, Option<String>)> + Send + 'static,
        exists: impl Fn(&Path) -> bool + Send + 'static,
        deliver: impl FnOnce(Option<RecentDocuments>, Vec<RecentEntry>) + Send + 'static,
    ) {
        let mut list = self.clone();
        std::thread::spawn(move || {
            let followed = list.follow(locate).then(|| list.clone());
            let entries = list.entries(exists);
            deliver(followed, entries);
        });
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn paths(&self) -> Vec<&str> {
        self.items.iter().map(|i| i.path.as_str()).collect()
    }

    /// Пункты меню: только файлы, которые есть (`exists`). Подпись — имя файла;
    /// у одноимённых, как у Keynote, ещё и папка.
    pub fn entries(&self, exists: impl Fn(&Path) -> bool) -> Vec<RecentEntry> {
        let shown: Vec<&String> = self.items.iter().map(|i| &i.path).filter(|p| !in_trash(p) && exists(Path::new(p))).collect();
        let file = |p: &str| Path::new(p).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string());
        let folder = |p: &str| Path::new(p).parent().and_then(Path::file_name).map(|s| s.to_string_lossy().into_owned());
        shown
            .iter()
            .map(|p| {
                let name = file(p);
                let twins = shown.iter().filter(|q| mk_core::nfc(Path::new(&file(q))) == mk_core::nfc(Path::new(&name))).count() > 1;
                RecentEntry { path: (*p).clone(), folder: folder(p).filter(|_| twins), name }
            })
            .collect()
    }
}

/// Файл в Корзине: закладка ведёт туда выброшенный файл, а в меню его быть не должно.
fn in_trash(path: &str) -> bool {
    path.contains("/.Trash/")
}

/// Один ли это файл: «й» одним символом и «и» со знаком краткости — одно имя.
fn same(a: &str, b: &str) -> bool {
    mk_core::nfc(Path::new(a)) == mk_core::nfc(Path::new(b))
}

/// Недавние у приложения.
pub trait RecentHost: Send + Sync {
    fn recent(&self) -> Vec<RecentEntry>;
    /// Открыть файл, как пункт меню. Ответ — что вышло (окно документа или окно пароля).
    fn open_recent(&self, path: &str) -> Result<String, String>;
    fn clear_recent(&self) -> Result<(), String>;
}

const NO_APP: &str = "recent needs the MyKeynote app: the recent list belongs to its File menu. Open MyKeynote and call recent again";

pub(crate) fn recent(host: Option<&dyn RecentHost>, f: &Fields) -> AResult<ToolOutput> {
    f.allow(&["action", "index", "path"])?;
    let host = host.ok_or_else(|| AgentError::new(NO_APP))?;
    let action = f.str("action")?.unwrap_or("list");
    if action != "open" && (f.has("index") || f.has("path")) {
        return Err(AgentError::new(format!("recent {action} takes no index or path; they are for open")));
    }
    match action {
        "list" => Ok(ToolOutput::text_only(describe(&host.recent()))),
        "open" => {
            let list = host.recent();
            let path = match (f.uint("index")?, f.str("path")?) {
                (Some(i), None) => {
                    let n = list.len();
                    list.into_iter().nth((i as usize).wrapping_sub(1)).ok_or_else(|| AgentError::new(format!("no recent item {i}: the list has {n} (1-based)")))?.path
                }
                (None, Some(p)) => list.into_iter().find(|e| same(&e.path, p)).ok_or_else(|| AgentError::new(format!("'{p}' is not in the recent list; open other files with open_document")))?.path,
                _ => return Err(AgentError::new("recent open needs index (1-based, from list) or path")),
            };
            host.open_recent(&path).map(ToolOutput::text_only).map_err(AgentError::new)
        }
        "clear" => {
            host.clear_recent().map_err(AgentError::new)?;
            Ok(ToolOutput::text_only("recent list cleared"))
        }
        other => Err(AgentError::new(format!("action '{other}': use list, open or clear"))),
    }
}

fn describe(list: &[RecentEntry]) -> String {
    if list.is_empty() {
        return "no recent presentations".into();
    }
    list.iter().enumerate().map(|(i, e)| format!("{}. {} — {}", i + 1, e.title(), e.path)).collect::<Vec<_>>().join("\n")
}

/// Ответ `ask` не позже `limit`, иначе `None`. Для вопросов к диску, которые на мёртвом
/// сетевом томе висят долго: нить с вопросом остаётся ждать сама по себе.
pub fn answer_within<T: Send + 'static>(limit: std::time::Duration, ask: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(ask());
    });
    rx.recv_timeout(limit).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Mutex;

    fn list(paths: &[&str]) -> RecentDocuments {
        let mut r = RecentDocuments::default();
        for p in paths.iter().rev() {
            r.note(Path::new(p), None);
        }
        r
    }

    #[test]
    fn opened_file_goes_first_once() {
        let mut r = list(&["/a/Один.mykey", "/a/Два.mykey"]);
        assert!(r.note(Path::new("/a/Два.mykey"), None));
        assert_eq!(r.paths(), ["/a/Два.mykey", "/a/Один.mykey"]);
        assert!(!r.note(Path::new("/a/Два.mykey"), None), "уже первый — список не меняется");
    }

    #[test]
    fn same_file_in_other_letter_form_is_one_item() {
        // «й» одним символом (NFC) и «и» со знаком краткости (NFD) — один файл.
        let mut r = list(&["/a/Мой.mykey"]);
        r.note(Path::new("/a/Мои\u{306}.mykey"), None);
        assert_eq!(r.paths().len(), 1);
    }

    #[test]
    fn only_ten_newest_are_kept() {
        let mut r = RecentDocuments::default();
        for i in 0..12 {
            r.note(Path::new(&format!("/a/{i}.mykey")), None);
        }
        assert_eq!(r.paths().len(), MAX_RECENT);
        assert_eq!(r.paths()[0], "/a/11.mykey");
        assert_eq!(r.paths()[9], "/a/2.mykey");
    }

    #[test]
    fn names_keep_extension_and_tell_twins_apart_by_folder() {
        // Как у Keynote: «План.key — [папка] Работа».
        let r = list(&["/u/Работа/План.mykey", "/u/Дом/План.mykey", "/u/Отчёт.mykey"]);
        let shown = r.entries(|_| true);
        let names: Vec<&str> = shown.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["План.mykey", "План.mykey", "Отчёт.mykey"]);
        let folders: Vec<Option<&str>> = shown.iter().map(|e| e.folder.as_deref()).collect();
        assert_eq!(folders, [Some("Работа"), Some("Дом"), None]);
        assert_eq!(shown[0].title(), "План.mykey — Работа");
        assert_eq!(shown[2].title(), "Отчёт.mykey");
    }

    #[test]
    fn missing_files_are_not_shown() {
        let r = list(&["/u/Есть.mykey", "/u/Нет.mykey"]);
        let shown = r.entries(|p| !p.ends_with("Нет.mykey"));
        assert_eq!(shown, [RecentEntry { path: "/u/Есть.mykey".into(), name: "Есть.mykey".into(), folder: None }]);
    }

    #[test]
    fn twin_whose_pair_is_missing_has_plain_name() {
        let r = list(&["/u/Работа/План.mykey", "/u/Дом/План.mykey"]);
        let shown = r.entries(|p| p.starts_with("/u/Работа"));
        assert_eq!(shown[0].title(), "План.mykey");
    }

    #[test]
    fn saved_list_is_cleaned() {
        let r = RecentDocuments::from_saved(&json!({ "items": [{ "path": "/a/1.mykey" }, { "path": "" }, { "path": "/a/1.mykey" }, 5, { "path": "/a/2.mykey", "bookmark": "з" }] }));
        assert_eq!(r.paths(), ["/a/1.mykey", "/a/2.mykey"]);
        assert_eq!(RecentDocuments::from_saved(&json!(42)), RecentDocuments::default());
        let many: Vec<Value> = (0..20).map(|i| json!({ "path": format!("/a/{i}.mykey") })).collect();
        assert_eq!(RecentDocuments::from_saved(&json!({ "items": many })).paths().len(), MAX_RECENT);
    }

    #[test]
    fn clear_empties_the_list() {
        let mut r = list(&["/a/1.mykey"]);
        r.clear();
        assert!(r.paths().is_empty());
    }

    #[test]
    fn entries_are_checked_off_the_calling_thread() {
        // Отключённый сетевой диск: проверка файла висит, а окно (вызвавшая нить) — нет.
        let r = list(&["/net/Висит.mykey", "/u/Есть.mykey"]);
        let (release, hung) = std::sync::mpsc::channel::<()>();
        let hung = Mutex::new(hung);
        let (deliver, delivered) = std::sync::mpsc::channel();
        let caller = std::thread::current().id();
        let started = std::time::Instant::now();
        r.refresh_off_thread(
            |_, _| None,
            move |p| {
                assert_ne!(std::thread::current().id(), caller, "файлы проверяются не в вызвавшей нити");
                if p.starts_with("/net") {
                    hung.lock().unwrap().recv().unwrap();
                }
                true
            },
            move |_followed, entries| deliver.send(entries).unwrap(),
        );
        assert!(started.elapsed() < std::time::Duration::from_millis(500), "вызов не ждёт диска");
        assert!(delivered.try_recv().is_err(), "пока диск висит, списка нет");
        release.send(()).unwrap();
        let entries = delivered.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn saved_file_is_replaced_whole() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recent.json");
        std::fs::write(&path, "старое").unwrap();
        let mut r = list(&["/a/Один.mykey"]);
        r.note(Path::new("/a/Два.mykey"), Some("закладка".into()));
        r.save(&path).unwrap();
        assert_eq!(RecentDocuments::load(&path), r);
        let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, ["recent.json"], "временный файл не остаётся");
        assert_eq!(RecentDocuments::load(&dir.path().join("нет.json")), RecentDocuments::default());
    }

    #[test]
    fn renamed_file_is_followed_by_bookmark() {
        // Как у Keynote: файл переименовали или перенесли — пункт остаётся под новым именем.
        let mut r = RecentDocuments::default();
        r.note(Path::new("/u/Отчёт.mykey"), Some("закладка-отчёт".into()));
        r.note(Path::new("/u/План.mykey"), Some("закладка-план".into()));
        let changed = r.follow(|path, bookmark| match bookmark {
            Some("закладка-план") => Some(("/u/Архив/Новый план.mykey".into(), Some("закладка-план-2".into()))),
            _ => Some((path.into(), bookmark.map(String::from))),
        });
        assert!(changed);
        assert_eq!(r.paths(), ["/u/Архив/Новый план.mykey", "/u/Отчёт.mykey"]);
        assert_eq!(r.entries(|_| true)[0].name, "Новый план.mykey");
        assert!(!r.follow(|path, bookmark| Some((path.into(), bookmark.map(String::from)))), "ничего не сдвинулось — список тот же");
    }

    #[test]
    fn bookmark_that_does_not_resolve_keeps_the_old_path() {
        let mut r = RecentDocuments::default();
        r.note(Path::new("/u/План.mykey"), Some("битая".into()));
        assert!(!r.follow(|_, _| None));
        assert_eq!(r.paths(), ["/u/План.mykey"]);
    }

    #[test]
    fn two_items_that_turn_out_one_file_become_one() {
        let mut r = RecentDocuments::default();
        r.note(Path::new("/u/Старое.mykey"), Some("одна".into()));
        r.note(Path::new("/u/Новое.mykey"), Some("одна".into()));
        assert!(r.follow(|_, b| Some(("/u/Новое.mykey".into(), b.map(String::from)))));
        assert_eq!(r.paths(), ["/u/Новое.mykey"]);
    }

    #[test]
    fn file_in_trash_is_not_shown() {
        // Закладка ведёт выброшенный файл в Корзину; у Keynote его в меню нет.
        let r = list(&["/Users/u/.Trash/План.mykey", "/u/Отчёт.mykey"]);
        let names: Vec<String> = r.entries(|_| true).into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["Отчёт.mykey"]);
    }

    #[test]
    fn new_bookmark_of_the_first_file_is_kept() {
        let mut r = RecentDocuments::default();
        r.note(Path::new("/u/План.mykey"), None);
        assert!(r.note(Path::new("/u/План.mykey"), Some("закладка".into())), "закладка появилась — список изменился");
        assert!(!r.note(Path::new("/u/План.mykey"), Some("закладка".into())));
    }

    #[test]
    fn open_panel_starts_in_the_current_or_last_file_folder() {
        let r = list(&["/u/Работа/План.mykey", "/u/Дом/Отчёт.mykey"]);
        assert_eq!(r.open_folder(Some(Path::new("/u/Проекты/Текущий.mykey"))).as_deref(), Some("/u/Проекты"));
        assert_eq!(r.open_folder(None).as_deref(), Some("/u/Работа"));
        assert_eq!(RecentDocuments::default().open_folder(None), None);
    }

    #[test]
    fn late_bookmark_does_not_reorder_files_opened_one_after_another() {
        let mut r = RecentDocuments::default();
        r.note(Path::new("/u/a.mykey"), None);
        r.note(Path::new("/u/b.mykey"), None);
        // Закладка первого файла готова позже, чем открыт второй.
        assert!(r.set_bookmark(Path::new("/u/a.mykey"), "закладка-a".into()));
        assert_eq!(r.paths(), ["/u/b.mykey", "/u/a.mykey"]);
        assert!(!r.set_bookmark(Path::new("/u/a.mykey"), "закладка-a".into()), "та же закладка — без изменений");
        assert!(!r.set_bookmark(Path::new("/u/нет.mykey"), "x".into()), "файла нет в списке — не добавляется");
        assert_eq!(r.paths(), ["/u/b.mykey", "/u/a.mykey"]);
        // Повторное открытие без готовой закладки не теряет прежнюю.
        r.note(Path::new("/u/a.mykey"), None);
        let saved = serde_json::to_string(&r).unwrap();
        assert!(saved.contains("закладка-a"), "{saved}");
    }

    #[test]
    fn slow_disk_answer_is_given_up_on_time() {
        let started = std::time::Instant::now();
        let slow = answer_within(std::time::Duration::from_millis(50), || {
            std::thread::sleep(std::time::Duration::from_secs(2));
            true
        });
        assert_eq!(slow, None);
        assert!(started.elapsed() < std::time::Duration::from_secs(1), "ждали {:?}", started.elapsed());
        assert_eq!(answer_within(std::time::Duration::from_secs(1), || true), Some(true));
    }

    struct FakeHost {
        list: Mutex<RecentDocuments>,
        opened: Mutex<Vec<String>>,
    }
    impl RecentHost for FakeHost {
        fn recent(&self) -> Vec<RecentEntry> {
            self.list.lock().unwrap().entries(|_| true)
        }
        fn open_recent(&self, path: &str) -> Result<String, String> {
            self.opened.lock().unwrap().push(path.into());
            Ok("opened doc d1".into())
        }
        fn clear_recent(&self) -> Result<(), String> {
            self.list.lock().unwrap().clear();
            Ok(())
        }
    }

    fn run(host: &FakeHost, args: Value) -> AResult<ToolOutput> {
        recent(Some(host), &Fields::of(&args, "arguments")?)
    }

    fn text(out: &ToolOutput) -> String {
        serde_json::to_string(out).unwrap()
    }

    #[test]
    fn agent_lists_opens_and_clears_recent() {
        let host = FakeHost { list: Mutex::new(list(&["/u/Работа/План.mykey", "/u/Отчёт.mykey"])), opened: Mutex::default() };
        let listed = text(&run(&host, json!({})).unwrap());
        assert!(listed.contains("1. План.mykey — /u/Работа/План.mykey") && listed.contains("2. Отчёт.mykey — /u/Отчёт.mykey"), "{listed}");
        run(&host, json!({ "action": "open", "index": 2 })).unwrap();
        run(&host, json!({ "action": "open", "path": "/u/Работа/План.mykey" })).unwrap();
        assert_eq!(*host.opened.lock().unwrap(), ["/u/Отчёт.mykey", "/u/Работа/План.mykey"]);
        assert!(run(&host, json!({ "action": "open", "index": 3 })).is_err(), "нет такого пункта");
        assert!(run(&host, json!({ "action": "open", "path": "/u/Чужой.mykey" })).is_err(), "файла нет в списке");
        assert!(run(&host, json!({ "action": "open" })).is_err());
        assert!(run(&host, json!({ "action": "open", "index": 1, "path": "/u/Отчёт.mykey" })).is_err());
        run(&host, json!({ "action": "clear" })).unwrap();
        assert!(text(&run(&host, json!({ "action": "list" })).unwrap()).contains("no recent presentations"));
        assert!(run(&host, json!({ "action": "nope" })).is_err());
        assert!(recent(None, &Fields::of(&json!({}), "arguments").unwrap()).is_err());
    }
}
