use crate::user_shapes::{self, UserShape};
use crate::user_themes::{self, UserTheme};
use crate::versions::{VersionInfo, VersionStore};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use parking_lot::{Mutex, RwLock};

use mk_format::FileKind;
use mk_model::*;

use crate::{
    Applied, Command, CommandResult, CoreError, DocId, DocumentChanged, DocumentSummary,
    ExecOptions, FileSizeEstimate, OptimizeMoviesResult, Origin, Session, WorkspaceEvent,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SubscriptionId(u64);

type Listener = Arc<dyn Fn(&WorkspaceEvent) + Send + Sync>;
type Listeners = Arc<RwLock<Vec<(u64, Listener)>>>;

/// Чем документ пишется в файл. Подменяется в тестах (запись, которая висит).
pub type FileWriter = Arc<dyn Fn(&Document, &Path, Option<&mk_format::Protection>, FileKind) -> Result<(), mk_format::FormatError> + Send + Sync>;

/// Сколько сохранение ждёт записи, прежде чем ответить «диск не отвечает».
/// Сама запись при этом продолжается и заканчивается, когда диск ответит.
const SAVE_TIMEOUT: Duration = Duration::from_secs(10);
/// Сколько список версий ждёт копий, которые пишутся в фоне.
const VERSIONS_WAIT: Duration = Duration::from_secs(10);

/// Сколько сводка ждёт замок документа; дольше — отдаёт последнюю известную.
/// Её зовёт главная нить на каждое событие: ждать без предела ей нельзя.
const SUMMARY_WAIT: Duration = Duration::from_millis(100);

struct OpenDocument {
    session: Session,
    path: Option<PathBuf>,
    /// Пароль файла: применяется при сохранении. В историю отмены не входит.
    protection: Option<mk_format::Protection>,
    /// Пароль поставлен, сменён или снят после последнего сохранения.
    protection_dirty: bool,
    /// Растёт при каждой смене пароля: запись снимает «пароль изменён»,
    /// только если пароль не меняли, пока она шла.
    protection_version: u64,
    /// Каким сохранять файл: одним файлом или пакетом (Файл › Дополнения ›
    /// Изменить тип файла). В историю отмены не входит.
    file_kind: FileKind,
    /// Какого типа файл документа на диске; `None` — файла нет.
    saved_kind: Option<FileKind>,
    /// Черновик, как у Keynote: файл «Без названия N» в папке черновиков,
    /// которому ещё не дали имя. Закрыли — файл удаляется.
    draft: bool,
    /// Черновик вернулся после «Сохранить и завершить»: закрытие спрашивает,
    /// оставить ли его, даже без новых правок.
    reopened: bool,
    /// Версия, открытая для окна версий ([`Workspace::open_version_preview`]):
    /// документ, чья это версия. Закрывается вместе с ним.
    preview_of: Option<DocId>,
}

impl OpenDocument {
    fn is_dirty(&self) -> bool {
        self.session.is_dirty() || self.protection_dirty || self.saved_kind.is_some_and(|k| k != self.file_kind)
    }

    /// Новый открытый документ: тип файла — тот, что уже лежит по пути.
    fn new(session: Session, path: Option<PathBuf>, protection: Option<mk_format::Protection>, draft: bool) -> Self {
        let saved_kind = path.as_deref().and_then(mk_format::file_kind_of);
        Self { session, path, protection, protection_dirty: false, protection_version: 0, file_kind: saved_kind.unwrap_or_default(), saved_kind, draft, reopened: false, preview_of: None }
    }

    /// Версию в окне версий только смотрят: не правят, не пишут, не переносят.
    fn writable(&self) -> Result<(), CoreError> {
        match self.preview_of {
            Some(_) => Err(CoreError::Invalid("версия открыта только для просмотра".into())),
            None => Ok(()),
        }
    }
}

/// Открытый документ. Под замком `doc` — только работа в памяти: запись,
/// перенос и чтение файлов идут вне его (диск может не отвечать минутами).
struct DocEntry {
    doc: Mutex<OpenDocument>,
    /// Идёт запись или перенос файла документа.
    busy: AtomicBool,
    /// Документ закрыт: запись, которая ещё идёт, о нём не сообщает.
    closed: AtomicBool,
    /// Последняя сводка — ответ, если замок занят дольше [`SUMMARY_WAIT`].
    last_summary: Mutex<DocumentSummary>,
}

impl DocEntry {
    fn lock(&self) -> parking_lot::MutexGuard<'_, OpenDocument> {
        self.doc.lock()
    }
}

/// Снимает «идёт запись» и когда работа закончилась, и когда упала.
struct BusyRelease(Arc<DocEntry>);

impl Drop for BusyRelease {
    fn drop(&mut self) {
        self.0.busy.store(false, Ordering::Release);
    }
}

/// Открытые документы и рассылка событий. Один на процесс; им пользуются
/// и окно (через Tauri), и агентский пульт. Потокобезопасен.
pub struct Workspace {
    docs: RwLock<BTreeMap<DocId, Arc<DocEntry>>>,
    listeners: Listeners,
    writer: RwLock<FileWriter>,
    save_timeout: RwLock<Duration>,
    next_id: AtomicU64,
    /// Куда класть новые документы файлами-черновиками; `None` — новые живут без файла.
    drafts_folder: RwLock<Option<PathBuf>>,
    /// Журнал записи и переноса файлов; `None` — без журнала.
    file_log: Arc<RwLock<Option<Arc<crate::FileLog>>>>,
    /// Где хранить версии файлов («Вернуть к версии»); `None` — версий нет.
    versions: RwLock<Option<Arc<VersionStore>>>,
    /// Папка своих тем («Сохранить тему…»); `None` — своих тем нет.
    themes_folder: RwLock<Option<PathBuf>>,
    /// Папка «Моих фигур»; `None` — раздела нет.
    shapes_folder: RwLock<Option<PathBuf>>,
    /// Медиа скопированных слайдов и объектов: общие для всех документов.
    clipboard_media: crate::clipboard_media::ClipboardMedia,
}

/// Команда `mykeynote` выходит сразу после сохранения: версия, которая ещё
/// пишется в фоне, дописывается до выхода.
impl Drop for Workspace {
    fn drop(&mut self) {
        self.wait_versions_written(VERSIONS_WAIT);
    }
}

impl Workspace {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            docs: RwLock::new(BTreeMap::new()),
            listeners: Arc::new(RwLock::new(Vec::new())),
            writer: RwLock::new(Arc::new(|doc: &Document, path: &Path, protection: Option<&mk_format::Protection>, kind: FileKind| mk_format::save_to_path_as(doc, path, protection, kind))),
            save_timeout: RwLock::new(SAVE_TIMEOUT),
            next_id: AtomicU64::new(1),
            drafts_folder: RwLock::new(None),
            file_log: Arc::new(RwLock::new(None)),
            versions: RwLock::new(None),
            themes_folder: RwLock::new(None),
            shapes_folder: RwLock::new(None),
            clipboard_media: Default::default(),
        })
    }

    /// Чем писать файлы документов (для тестов: запись, которая висит).
    pub fn set_file_writer(&self, writer: impl Fn(&Document, &Path, Option<&mk_format::Protection>, FileKind) -> Result<(), mk_format::FormatError> + Send + Sync + 'static) {
        *self.writer.write() = Arc::new(writer);
    }

    /// Куда писать журнал записи и переноса файлов (`None` — не писать).
    pub fn set_file_log(&self, log: Option<crate::FileLog>) {
        *self.file_log.write() = log.map(Arc::new);
    }

    /// Дописать журнал файлов перед выходом, но не дольше `limit`.
    pub fn flush_file_log(&self, limit: std::time::Duration) {
        if let Some(log) = self.file_log.read().clone() {
            log.wait_written_for(limit);
        }
    }

    /// `done`, который сперва пишет итог в журнал; запись о начале — сразу.
    fn logged(&self, action: &'static str, doc: &DocId, origin: Origin, to: Option<&Path>, done: impl FnOnce(Result<PathBuf, CoreError>) + Send + 'static) -> impl FnOnce(Result<PathBuf, CoreError>) + Send + 'static {
        let log = self.file_log.read().clone();
        let entry = log.as_ref().map(|l| {
            let from = self.entry(doc).ok().and_then(|e| e.lock().path.clone());
            l.begin(action, doc, origin, from.as_deref(), to.or(from.as_deref()))
        });
        move |result| {
            if let (Some(log), Some(entry)) = (&log, &entry) {
                log.finish(entry, &result);
            }
            done(result)
        }
    }

    /// Сколько сохранение ждёт записи до ошибки `saveStalled` (по умолчанию 10 с).
    pub fn set_save_timeout(&self, timeout: Duration) {
        *self.save_timeout.write() = timeout;
    }

    /// Подписаться на все события. Слушатель вызывается в потоке, где
    /// произошло изменение, без удержания блокировок документа.
    pub fn subscribe(&self, listener: impl Fn(&WorkspaceEvent) + Send + Sync + 'static) -> SubscriptionId {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.listeners.write().push((id, Arc::new(listener)));
        SubscriptionId(id)
    }

    pub fn unsubscribe(&self, id: SubscriptionId) {
        self.listeners.write().retain(|(i, _)| *i != id.0);
    }

    fn emit(&self, event: WorkspaceEvent) {
        emit_to(&self.listeners, event);
    }

    fn entry(&self, doc: &DocId) -> Result<Arc<DocEntry>, CoreError> {
        self.docs.read().get(doc).cloned().ok_or_else(|| CoreError::DocumentNotFound(doc.clone()))
    }

    fn insert(&self, document: Document, path: Option<PathBuf>, protection: Option<mk_format::Protection>, origin: Origin) -> DocId {
        self.insert_as(document, path, protection, false, origin)
    }

    /// Положить документ в рабочую область и сообщить об этом. Всё о документе
    /// (в том числе «черновик») задаётся до события: окно строится по нему.
    fn insert_as(&self, document: Document, path: Option<PathBuf>, protection: Option<mk_format::Protection>, draft: bool, origin: Origin) -> DocId {
        self.insert_session(Session::new(document), path, protection, draft, origin)
    }

    fn insert_session(&self, session: Session, path: Option<PathBuf>, protection: Option<mk_format::Protection>, draft: bool, origin: Origin) -> DocId {
        self.insert_open(OpenDocument::new(session, path, protection, draft), origin)
    }

    fn insert_open(&self, open: OpenDocument, origin: Origin) -> DocId {
        let id = DocId(format!("d{}", self.next_id.fetch_add(1, Ordering::Relaxed)));
        let path_str = open.path.as_ref().map(|p| p.to_string_lossy().into_owned());
        let last_summary = Mutex::new(summary_of(&id, &open));
        self.docs.write().insert(id.clone(), Arc::new(DocEntry { doc: Mutex::new(open), busy: AtomicBool::new(false), closed: AtomicBool::new(false), last_summary }));
        self.emit(WorkspaceEvent::DocumentOpened { doc: id.clone(), origin, path: path_str });
        id
    }

    /// Папка черновиков: с ней каждый новый документ сразу лежит файлом
    /// «Без названия N» (как у Keynote), без неё — живёт без файла.
    pub fn set_drafts_folder(&self, folder: Option<PathBuf>) {
        *self.drafts_folder.write() = folder;
    }

    /// Дождаться копий версий, которые пишутся в фоне; `false` — не дождались.
    pub fn wait_versions_written(&self, limit: Duration) -> bool {
        self.versions.read().clone().is_none_or(|store| store.wait_all_idle(limit))
    }

    /// Папка версий: с ней каждое сохранение и открытие файла оставляет его
    /// версию («Вернуть к версии», как у Keynote).
    pub fn set_versions_folder(&self, folder: Option<PathBuf>) {
        let log = self.file_log.clone();
        // Сбой уборки старых версий не мешает ни записи, ни возврату к версии — он в журнале.
        let report = move |problem: &str| {
            eprintln!("версии: {problem}");
            if let Some(log) = log.read().as_ref() {
                log.note(&format!("версии: {problem}"));
            }
        };
        *self.versions.write() = folder.map(|f| Arc::new(VersionStore::new(f).reporting(report)));
    }

    /// Версии файла документа, новые первыми. У черновика и документа без файла их нет.
    pub fn versions(&self, doc: &DocId) -> Result<Vec<VersionInfo>, CoreError> {
        let Some(file) = self.versioned_file(doc)? else { return Ok(Vec::new()) };
        let Some(store) = self.versions.read().clone() else { return Ok(Vec::new()) };
        // Копии с открытия и сохранения пишутся в фоне — список ждёт копию этого файла.
        store.wait_idle(&file, VERSIONS_WAIT);
        Ok(store.list(&file))
    }

    /// Документ из версии — для просмотра. Защищённый файл открывается нынешним паролем.
    pub fn version_document(&self, doc: &DocId, id: &str) -> Result<Document, CoreError> {
        let path = self.version_path(doc, id)?;
        let password = self.entry(doc)?.lock().protection.as_ref().map(|p| p.password().to_string());
        Ok(load_document(&path, password.as_deref())?.0)
    }

    /// Открыть версию отдельным документом только для показа в окне версий:
    /// без файла, без окна, без версий. Закрывается обычным [`Workspace::close`].
    pub fn open_version_preview(&self, doc: &DocId, id: &str) -> Result<DocId, CoreError> {
        let document = self.version_document(doc, id)?;
        let open = OpenDocument { preview_of: Some(doc.clone()), ..OpenDocument::new(Session::new(document), None, None, false) };
        Ok(self.insert_open(open, Origin::System))
    }

    /// Открыть снимок документа `doc` отдельным документом без файла, окна и версий — для окна съёмки
    /// фильма: показ снимает тот же документ, по которому построен план фильма, даже если
    /// исходный правят во время экспорта. Закрывается обычным [`Workspace::close`] и вместе с `doc`.
    pub fn open_snapshot_preview(&self, doc: &DocId, document: Document) -> Result<DocId, CoreError> {
        self.entry(doc)?;
        let open = OpenDocument { preview_of: Some(doc.clone()), ..OpenDocument::new(Session::new(document), None, None, false) };
        Ok(self.insert_open(open, Origin::System))
    }

    /// Вернуть документ к версии и сразу записать её в файл, как Keynote.
    /// Несохранённые правки перед этим остаются версией; сам возврат — шаг отмены.
    pub fn restore_version(&self, doc: &DocId, id: &str, origin: Origin) -> Result<CommandResult, CoreError> {
        self.entry(doc)?.lock().writable()?;
        let version = self.version_document(doc, id)?;
        let file = self.versioned_file(doc)?.ok_or(CoreError::NoPath)?;
        let (current, protection) = {
            let entry = self.entry(doc)?;
            let d = entry.lock();
            (d.is_dirty().then(|| d.session.document().clone()), d.protection.clone())
        };
        if let (Some(current), Some(store)) = (current, self.versions.read().clone()) {
            let writer = self.writer.read().clone();
            store
                .record_with(&file, |to| writer(&current, to, protection.as_ref(), FileKind::SingleFile).map_err(|e| std::io::Error::other(e.to_string())))
                .map_err(|e| CoreError::Io(format!("не удалось оставить версию: {e}")))?;
        }
        let result = self.change(doc, origin, |s| Ok(Some(s.restore(version))))?.expect("возврат всегда даёт результат");
        self.save(doc, None, origin)?;
        Ok(result)
    }

    /// Оставить версию файла в фоне; сбой записи версии — в журнал файлов.
    fn record_version_later(&self, doc: &DocId, file: PathBuf, origin: Origin) {
        if let Some(record) = self.version_recorder(doc, origin) {
            record(file);
        }
    }

    fn version_recorder(&self, doc: &DocId, origin: Origin) -> Option<impl FnOnce(PathBuf) + Send + 'static> {
        let store = self.versions.read().clone()?;
        let log = self.file_log.read().clone();
        let doc = doc.clone();
        Some(move |file: PathBuf| {
            let entry = log.as_ref().map(|l| l.begin("версия", &doc, origin, Some(&file), None));
            store.record_later(file.clone(), move |result| {
                let result = result.map(|_| file).map_err(|e| CoreError::Io(format!("не удалось оставить версию: {e}")));
                if let Err(e) = &result {
                    eprintln!("версии: {e}");
                }
                if let (Some(log), Some(entry)) = (&log, &entry) {
                    log.finish(entry, &result);
                }
            });
        })
    }

    /// Файл документа, у которого ведутся версии: сохранённый, не черновик.
    fn versioned_file(&self, doc: &DocId) -> Result<Option<PathBuf>, CoreError> {
        let entry = self.entry(doc)?;
        let d = entry.lock();
        Ok(d.path.clone().filter(|_| !d.draft))
    }

    fn version_path(&self, doc: &DocId, id: &str) -> Result<PathBuf, CoreError> {
        let file = self.versioned_file(doc)?;
        let store = self.versions.read().clone();
        file.zip(store).and_then(|(f, v)| v.path(&f, id)).ok_or_else(|| CoreError::Invalid(format!("нет версии «{id}»")))
    }

    /// Папка своих тем («Файл › Сохранить тему…»).
    pub fn set_themes_folder(&self, folder: Option<PathBuf>) {
        *self.themes_folder.write() = folder;
    }

    fn themes_folder(&self) -> Result<PathBuf, CoreError> {
        self.themes_folder.read().clone().ok_or_else(|| CoreError::Invalid("своих тем здесь нет: не задана папка тем".into()))
    }

    pub fn set_shapes_folder(&self, folder: Option<PathBuf>) {
        *self.shapes_folder.write() = folder;
    }

    fn shapes_folder(&self) -> Result<PathBuf, CoreError> {
        self.shapes_folder.read().clone().ok_or_else(|| CoreError::Invalid("«Моих фигур» здесь нет: не задана их папка".into()))
    }

    /// «Мои фигуры» по порядку сохранения.
    pub fn user_shapes(&self) -> Vec<UserShape> {
        self.shapes_folder.read().as_deref().map(user_shapes::list).unwrap_or_default()
    }

    /// «Сохранить в Моих фигурах»: фигура слайда с её видом, текстом и картинками заливки.
    pub fn save_user_shape(&self, doc: &DocId, slide: &SlideId, object: &ObjectId, name: Option<&str>) -> Result<UserShape, CoreError> {
        let (o, media) = self.read(doc, |s| {
            let o = s.presentation().slide(slide).and_then(|sl| sl.object(object)).cloned().ok_or_else(|| CoreError::Invalid(format!("нет объекта {object} на слайде {slide}")))?;
            let media: Vec<MediaEntry> = o.media_refs().into_iter().filter_map(|id| s.document().media.get(id).cloned()).collect();
            Ok::<_, CoreError>((o, media))
        })??;
        self.add_user_shape(&o, &media, name)
    }

    /// Положить фигуру в «Мои фигуры»; `media` — картинки, на которые она ссылается.
    pub fn add_user_shape(&self, object: &SlideObject, media: &[MediaEntry], name: Option<&str>) -> Result<UserShape, CoreError> {
        user_shapes::add(&self.shapes_folder()?, object, media, name)
    }

    /// Фигура из «Моих фигур» и картинки её заливки, без вставки.
    pub fn user_shape(&self, id: &str) -> Result<(SlideObject, Vec<MediaEntry>), CoreError> {
        user_shapes::take(&self.shapes_folder()?, id)
    }

    pub fn rename_user_shape(&self, id: &str, name: &str) -> Result<UserShape, CoreError> {
        user_shapes::rename(&self.shapes_folder()?, id, name)
    }

    pub fn delete_user_shape(&self, id: &str) -> Result<(), CoreError> {
        user_shapes::remove(&self.shapes_folder()?, id)
    }

    /// Фигура из «Моих фигур» для вставки в документ: картинки её заливки уже в документе,
    /// id новый, место — в начале координат.
    pub fn prepare_user_shape(&self, doc: &DocId, id: &str) -> Result<SlideObject, CoreError> {
        let (mut object, media) = self.user_shape(id)?;
        for entry in media {
            self.add_prepared_media(doc, entry)?;
        }
        object.id = ObjectId::random();
        Ok(object)
    }

    /// Вставить фигуру из «Моих фигур» посередине слайда обычным объектом; вернуть её id.
    pub fn insert_user_shape(&self, doc: &DocId, slide: &SlideId, id: &str, opts: &ExecOptions) -> Result<ObjectId, CoreError> {
        let mut object = self.prepare_user_shape(doc, id)?;
        let size = self.read(doc, |s| s.presentation().slide_size)?;
        object.frame.x = (size.width - object.frame.width) / 2.0;
        object.frame.y = (size.height - object.frame.height) / 2.0;
        let placed = object.id.clone();
        self.execute(doc, Command::InsertObjects { slide: slide.clone(), objects: vec![object], index: None }, opts)?;
        Ok(placed)
    }

    /// Свои темы для окна выбора тем (раздел «Мои темы»).
    pub fn user_themes(&self) -> Vec<UserTheme> {
        self.themes_folder.read().as_deref().map(user_themes::list).unwrap_or_default()
    }

    /// Документ своей темы: по нему рисуется миниатюра и создаётся презентация.
    pub fn user_theme_document(&self, id: &str) -> Result<Document, CoreError> {
        user_themes::load(&self.themes_folder()?, id)
    }

    /// «Сохранить тему… › Добавить в окно выбора тем»: презентация целиком становится
    /// своей темой `name` (имя занято — «name 2»…). Без имени — имя файла или заглавие.
    pub fn add_user_theme(&self, doc: &DocId, name: Option<&str>) -> Result<UserTheme, CoreError> {
        let (document, fallback) = self.theme_source(doc)?;
        user_themes::add(&self.themes_folder()?, &document, name.unwrap_or(&fallback))
    }

    /// «Сохранить тему… › Сохранить»: тема файлом `.mykeytheme` по пути `to`.
    pub fn write_theme_file(&self, doc: &DocId, to: &Path) -> Result<PathBuf, CoreError> {
        let (document, _) = self.theme_source(doc)?;
        let path = to.with_extension(user_themes::THEME_EXTENSION);
        user_themes::write(&user_themes::as_theme(&document, &user_themes::theme_name_of(&path)), &path)?;
        Ok(path)
    }

    /// Открыть файл темы, как Keynote: тема встаёт в «Мои темы» (своим именем).
    pub fn install_theme_file(&self, path: &Path) -> Result<UserTheme, CoreError> {
        let document = mk_format::load_from_path(path)?;
        user_themes::add(&self.themes_folder()?, &document, &user_themes::theme_name_of(path))
    }

    /// Новая презентация на своей теме: её слайды, макеты и картинки, имя «Без названия».
    pub fn create_document_from_user_theme(&self, id: &str, origin: Origin) -> Result<DocId, CoreError> {
        let mut document = self.user_theme_document(id)?;
        document.presentation.title = mk_themes::new_presentation(mk_themes::default_theme()).title;
        Ok(self.create_from(document, origin))
    }

    /// «Изменить тему…» с правками стиля и без смены размера — как у агента.
    pub fn change_theme(&self, doc: &DocId, id: &str, origin: Origin) -> Result<CommandResult, CoreError> {
        self.change_theme_with(doc, id, crate::ThemeChange::default(), origin)
    }

    /// «Изменить тему…»: встроенная тема по id или своя (`user:…`, её картинки добавляются
    /// в документ), флажок «Сохранить изменения стиля» и размер слайда из окна.
    /// Одним шагом отмены, как [`crate::theme_change_command`].
    pub fn change_theme_with(&self, doc: &DocId, id: &str, change: crate::ThemeChange, origin: Origin) -> Result<CommandResult, CoreError> {
        self.entry(doc)?.lock().writable()?;
        let (theme, theme_size) = if crate::user_themes::is_user_theme(id) {
            let theme_doc = self.user_theme_document(id)?;
            for entry in theme_doc.media.iter() {
                self.add_prepared_media(doc, entry.clone())?;
            }
            ((*theme_doc.presentation.theme).clone(), theme_doc.presentation.slide_size)
        } else {
            let theme = mk_themes::theme_by_id(id).ok_or_else(|| CoreError::Invalid(format!("нет темы «{id}»")))?;
            // Картинки новой темы (фактуры, фото украшений и образцы) — в документ до смены.
            for entry in mk_themes::theme_media(&theme) {
                self.add_prepared_media(doc, entry)?;
            }
            (theme, mk_themes::DEFAULT_SLIDE_SIZE)
        };
        // Команда строится и выполняется под одним замком: документ не меняется между ними.
        let opts = ExecOptions::new(origin);
        self.change(doc, origin, |s| {
            let command = crate::theme_change::theme_change_command_sized(s.presentation(), theme, theme_size, change);
            s.execute(command, &opts).map(Some)
        })
        .map(|r| r.expect("execute всегда даёт результат"))
    }

    /// Что становится темой: документ и имя по умолчанию (имя файла или заглавие).
    fn theme_source(&self, doc: &DocId) -> Result<(Document, String), CoreError> {
        let entry = self.entry(doc)?;
        let d = entry.lock();
        let saved = d.path.as_deref().filter(|_| !d.draft).and_then(|p| p.file_stem());
        let name = saved.map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| d.session.presentation().title.clone());
        Ok((d.session.document().clone(), name))
    }

    /// Новый документ с темой (по умолчанию — тема по умолчанию).
    pub fn create_document(&self, theme: Option<Theme>) -> DocId {
        self.create_document_as(theme, Origin::System)
    }

    /// Новый документ от имени `origin` (агент создаёт свои документы так,
    /// чтобы окно знало, кто их открыл).
    pub fn create_document_as(&self, theme: Option<Theme>, origin: Origin) -> DocId {
        self.create_document_sized(theme, None, origin)
    }

    /// Новый документ с размером слайда из окна «Выбрать тему» («Широкие (16:9)»,
    /// «Стандартные (4:3)»). Размер задан сразу, а не правкой: отменять нечего.
    pub fn create_document_sized(&self, theme: Option<Theme>, size: Option<Size>, origin: Origin) -> DocId {
        let presentation = sized_presentation(theme.unwrap_or_else(mk_themes::default_theme), size);
        let mut document = Document { presentation, media: MediaLibrary::default() };
        // Черновик пишется сразу: образцы фото макетов нужны уже в нём.
        mk_themes::add_builtin_media_for(&mut document);
        self.create_from(document, origin)
    }

    /// «Выбрать тему» › «Создать» и агент `new_document`: встроенная тема по id или своя
    /// (`user:…` — со своими слайдами и размером, как у Keynote), размер слайда и «Язык и регион»
    /// заданы сразу, а не правкой: отменять нечего. Неизвестная тема — ошибка, документа нет.
    pub fn create_chosen_document(&self, theme: &str, size: Option<Size>, locale: mk_model::DocumentLocale, origin: Origin) -> Result<DocId, CoreError> {
        let mut document = if user_themes::is_user_theme(theme) {
            let mut document = self.user_theme_document(theme)?;
            document.presentation.title = mk_themes::new_presentation(mk_themes::default_theme()).title;
            document
        } else {
            let found = mk_themes::theme_by_id(theme).ok_or_else(|| CoreError::Invalid(format!("нет темы «{theme}»")))?;
            let presentation = sized_presentation(found, size);
            let mut document = Document { presentation, media: MediaLibrary::default() };
            mk_themes::add_builtin_media_for(&mut document);
            document
        };
        document.presentation.locale = locale;
        Ok(self.create_from(document, origin))
    }

    /// Новый документ «Без названия» из готового содержимого — сразу черновиком.
    fn create_from(&self, document: Document, origin: Origin) -> DocId {
        let draft = self.drafts_folder.read().clone().and_then(|folder| {
            let path = with_extension(&folder.join(untitled_name(&document.presentation.title, &folder, &[])));
            // Не вышло записать черновик — документ живёт без файла, как раньше.
            std::fs::create_dir_all(&folder).ok()?;
            mk_format::save_to_path(&document, &path).ok()?;
            Some(canonical_path(&path))
        });
        let is_draft = draft.is_some();
        self.insert_as(document, draft, None, is_draft, origin)
    }

    /// «Файл › Дублировать», как у Keynote: копия со всеми правками (и паролем) —
    /// черновик «Копия Имя» (дальше «Имя — копия 2»…, см. [`copy_name`]) в папке
    /// черновиков; у ещё не сохранённого документа имя — его заглавие «Без названия».
    /// Закрыть её молча нельзя: её ещё никто не сохранял. Без папки черновиков копия живёт без файла.
    pub fn duplicate(&self, doc: &DocId, origin: Origin) -> Result<DocId, CoreError> {
        let (document, protection, kind, name) = {
            let entry = self.entry(doc)?;
            let d = entry.lock();
            let saved = d.path.as_deref().filter(|_| !d.draft).and_then(|p| p.file_stem());
            let name = saved.map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| d.session.presentation().title.clone());
            (d.session.document().clone(), d.protection.clone(), d.file_kind, name)
        };
        let writer = self.writer.read().clone();
        let draft = self.drafts_folder.read().clone().and_then(|folder| {
            let path = with_extension(&folder.join(copy_name(&name, &folder)));
            std::fs::create_dir_all(&folder).ok()?;
            writer(&document, &path, protection.as_ref(), kind).ok()?;
            Some(canonical_path(&path))
        });
        let is_draft = draft.is_some();
        Ok(self.insert_open(OpenDocument { file_kind: kind, ..OpenDocument::new(Session::copied(document, is_draft), draft, protection, is_draft) }, origin))
    }

    /// Копия нынешнего состояния в файл `to` (с паролем документа) — для «Поделиться…».
    /// Сам документ не меняется: путь, «Изменено» и черновик остаются прежними.
    pub fn write_copy_to(&self, doc: &DocId, to: &Path) -> Result<(), CoreError> {
        let (document, protection) = {
            let entry = self.entry(doc)?;
            let d = entry.lock();
            (d.session.document().clone(), d.protection.clone())
        };
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder).map_err(|e| CoreError::Io(e.to_string()))?;
        }
        let writer = self.writer.read().clone();
        // Копию отправляют: ей нужен один файл, даже если документ — пакет.
        writer(&document, to, protection.as_ref(), FileKind::SingleFile).map_err(CoreError::from)
    }

    /// «Уменьшить размер файла…»: сколько весит файл сейчас и сколько будет весить.
    /// Работа над копией документа, без блокировки.
    pub fn file_size_estimate(&self, doc: &DocId) -> Result<FileSizeEstimate, CoreError> {
        self.file_size_estimate_with(doc, crate::ReduceFileSizeOptions::default())
    }

    /// Оценка уменьшения размера файла с заданными параметрами картинок, фильмов и аудио.
    pub fn file_size_estimate_with(&self, doc: &DocId, options: crate::ReduceFileSizeOptions) -> Result<FileSizeEstimate, CoreError> {
        Ok(crate::file_size::estimate_with(&self.snapshot(doc)?, options).0)
    }

    /// «Уменьшить этот файл» по настройкам по умолчанию. Возвращает общее число уменьшенных медиафайлов.
    pub fn reduce_file_size(&self, doc: &DocId, origin: Origin) -> Result<u32, CoreError> {
        Ok(self.reduce_file_size_with(doc, crate::ReduceFileSizeOptions::default(), origin)?.total())
    }

    /// «Уменьшить этот файл» с заданными настройками, одним шагом отмены.
    pub fn reduce_file_size_with(
        &self,
        doc: &DocId,
        options: crate::ReduceFileSizeOptions,
        origin: Origin,
    ) -> Result<crate::ReduceFileSizeCounts, CoreError> {
        self.entry(doc)?.lock().writable()?;
        // Уменьшение долгое (картинки + AVFoundation) — без блокировки; проверка и замена — под одной.
        let before = self.snapshot(doc)?;
        let plan = crate::file_size::build_reduce_plan(&before, options);
        if plan.is_empty() {
            return Ok(plan.counts());
        }
        let mut applied = crate::ReduceFileSizeCounts {
            failed_movies: plan.media.failed_movies,
            failed_audio: plan.media.failed_audio,
            ..Default::default()
        };
        let changed = self.change(doc, origin, |s| {
            let fresh = crate::file_size::still_valid_plan(&before.presentation, s.document(), &plan);
            let res = s.apply_reduce_plan(&fresh);
            if res.is_some() {
                applied = fresh.counts();
            }
            Ok(res)
        })?;
        Ok(changed.map_or(
            crate::ReduceFileSizeCounts {
                failed_movies: plan.media.failed_movies,
                failed_audio: plan.media.failed_audio,
                ..Default::default()
            },
            |_| applied,
        ))
    }

    /// «Уменьшить копию…» по настройкам по умолчанию. Сам документ не меняется.
    pub fn write_reduced_copy(&self, doc: &DocId, to: &Path) -> Result<u32, CoreError> {
        Ok(self.write_reduced_copy_with(doc, to, crate::ReduceFileSizeOptions::default())?.total())
    }

    /// «Уменьшить копию…» с заданными настройками (и паролем документа) в файл `to`.
    pub fn write_reduced_copy_with(
        &self,
        doc: &DocId,
        to: &Path,
        options: crate::ReduceFileSizeOptions,
    ) -> Result<crate::ReduceFileSizeCounts, CoreError> {
        if self.find_by_path(to).is_some() || self.same_file_open(to) {
            return Err(CoreError::Invalid("Копию нельзя записать поверх открытой презентации. Выберите другое имя.".into()));
        }
        let (document, protection, kind) = {
            let entry = self.entry(doc)?;
            let d = entry.lock();
            (d.session.document().clone(), d.protection.clone(), d.file_kind)
        };
        let plan = crate::file_size::build_reduce_plan(&document, options);
        let counts = plan.counts();
        let smaller = crate::file_size::with_reduce_plan(&document, &plan);
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder).map_err(|e| CoreError::Io(e.to_string()))?;
        }
        let writer = self.writer.read().clone();
        writer(&smaller, to, protection.as_ref(), kind).map_err(CoreError::from)?;
        Ok(counts)
    }

    /// Открыть готовый документ (например, после импорта) без файла и
    /// без истории отмены.
    pub fn add_document(&self, document: Document, origin: Origin) -> DocId {
        self.insert(document, None, None, origin)
    }

    /// Открыть файл. Если он уже открыт — вернуть его документ.
    pub fn open_file(&self, path: &Path, origin: Origin) -> Result<DocId, CoreError> {
        self.open_file_with_password(path, None, origin)
    }

    /// Открыть файл, защищённый паролем (к обычному файлу пароль не нужен).
    /// Без пароля или с неверным — ошибки с кодами `passwordRequired` и
    /// `wrongPassword`.
    pub fn open_file_with_password(&self, path: &Path, password: Option<&str>, origin: Origin) -> Result<DocId, CoreError> {
        let canonical = canonical_path(path);
        if let Some(id) = self.find_by_path(&canonical) {
            return Ok(id);
        }
        let (document, protection) = load_document(&canonical, password)?;
        let id = self.insert(document, Some(canonical.clone()), protection, origin);
        self.record_version_later(&id, canonical, origin); // «Последнее открытое»
        Ok(id)
    }

    /// Поставить, сменить или снять пароль (`new = None`). Если пароль уже
    /// есть, нужен текущий. Действует со следующего сохранения; документ
    /// помечается изменённым, история отмены не меняется.
    pub fn set_password(&self, doc: &DocId, current: Option<&str>, new: Option<(&str, Option<String>)>, origin: Origin) -> Result<(), CoreError> {
        let _ = origin;
        let entry = self.entry(doc)?;
        // Проверка и расчёт ключа долгие — вне замка документа.
        let (old, version) = {
            let d = entry.lock();
            d.writable()?;
            (d.protection.clone(), d.protection_version)
        };
        if let Some(old) = &old {
            if !current.is_some_and(|c| old.matches(c)) {
                return Err(mk_format::FormatError::WrongPassword { hint: old.hint.clone() }.into());
            }
        }
        let next = match new {
            None => None,
            Some((password, hint)) => Some(match &old {
                Some(old) => old.with_password(password, hint)?,
                None => mk_format::Protection::new(password, hint)?,
            }),
        };
        if next.is_none() && old.is_none() {
            return Ok(());
        }
        let (protected, dirty) = {
            let mut d = entry.lock();
            if d.protection_version != version {
                return Err(CoreError::Invalid("пароль документа как раз меняют — повторите".into()));
            }
            d.protection = next;
            d.protection_dirty = true;
            d.protection_version += 1;
            *entry.last_summary.lock() = summary_of(doc, &d);
            (d.protection.is_some(), d.is_dirty())
        };
        self.emit(WorkspaceEvent::DocumentProtectionChanged { doc: doc.clone(), protected, dirty });
        Ok(())
    }

    /// «Файл › Дополнения › Изменить тип файла»: один файл или пакет. Действует
    /// со следующего сохранения, как пароль: документ помечается изменённым,
    /// история отмены не меняется. Вернули прежний тип — пометка снимается.
    pub fn set_file_kind(&self, doc: &DocId, kind: FileKind, origin: Origin) -> Result<(), CoreError> {
        let _ = origin;
        let entry = self.entry(doc)?;
        let dirty = {
            let mut d = entry.lock();
            d.writable()?;
            if d.file_kind == kind {
                return Ok(());
            }
            d.file_kind = kind;
            *entry.last_summary.lock() = summary_of(doc, &d);
            d.is_dirty()
        };
        self.emit(WorkspaceEvent::DocumentFileKindChanged { doc: doc.clone(), package: kind == FileKind::Package, dirty });
        Ok(())
    }

    /// Текущий пароль документа (для связки ключей). Только в памяти процесса.
    pub fn protection(&self, doc: &DocId) -> Result<Option<mk_format::Protection>, CoreError> {
        Ok(self.entry(doc)?.lock().protection.clone())
    }

    /// Открыт ли документ из того же файла, что `path`, под другим написанием
    /// (на macOS `Doc.mykey` и `doc.mykey` — один файл) или по ссылке.
    fn same_file_open(&self, path: &Path) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let Ok(target) = std::fs::metadata(path) else { return false };
            let entries: Vec<Arc<DocEntry>> = self.docs.read().values().cloned().collect();
            entries.into_iter().any(|e| {
                let file = e.lock().path.clone();
                file.and_then(|f| std::fs::metadata(f).ok()).is_some_and(|m| m.dev() == target.dev() && m.ino() == target.ino())
            })
        }
        #[cfg(not(unix))]
        {
            let _ = path;
            false
        }
    }

    fn find_by_path(&self, path: &Path) -> Option<DocId> {
        // Список документов не держим, пока ждём замок каждого.
        let entries: Vec<(DocId, Arc<DocEntry>)> = self.docs.read().iter().map(|(id, e)| (id.clone(), e.clone())).collect();
        let path = nfc(path);
        entries.into_iter().find(|(_, d)| d.lock().path.as_deref().map(nfc).as_ref() == Some(&path)).map(|(id, _)| id)
    }

    /// Сохранить и дождаться записи. Без `path` — в текущий файл документа.
    ///
    /// Ждёт не дольше `save_timeout`: дальше — ошибка `saveStalled`, а запись
    /// заканчивается сама и тогда присылает `DocumentSaved`. Главной нити
    /// ждать нельзя — ей [`Workspace::start_save`].
    pub fn save(&self, doc: &DocId, path: Option<PathBuf>, origin: Origin) -> Result<PathBuf, CoreError> {
        let shown = self.shown_path(doc, path.as_deref());
        self.waiting(&shown, |done| self.start_save(doc, path, origin, done))
    }

    /// Начать сохранение и сразу вернуться. Итог — в `done` (ровно один раз,
    /// из потока записи; отказ сразу — из вызывающего) и событием `DocumentSaved`.
    ///
    /// Под замком документа берётся только копия (дешёвая); пишется она вне
    /// замка. «Сохранено» ставится состоянию на момент копии: правки,
    /// сделанные во время записи, остаются несохранёнными.
    pub fn start_save(&self, doc: &DocId, path: Option<PathBuf>, origin: Origin, done: impl FnOnce(Result<PathBuf, CoreError>) + Send + 'static) {
        let done = self.logged("сохранение", doc, origin, path.as_deref(), done);
        let job = self.entry(doc).and_then(|entry| {
            let copy = SaveCopy::take(&entry, path)?;
            let writer = self.writer.read().clone();
            let version = self.version_recorder(doc, origin);
            let pending_versions = self.versions.read().clone();
            let doc = doc.clone();
            Ok((entry.clone(), move || {
                // Копия с открытия ещё пишется — файл не меняем под ней,
                // иначе «Последнее открытое» получит уже новое содержимое.
                if let Some(store) = pending_versions {
                    store.wait_idle(&copy.target, VERSIONS_WAIT);
                }
                let target = copy.target.clone();
                let saved = write_copy(&entry, &doc, copy, target, &writer, origin)?;
                if let Some(record) = version.filter(|_| !entry.lock().draft) {
                    record(saved.0.clone());
                }
                Ok((saved.0, saved.1.into_iter().collect()))
            }))
        });
        self.start_job(job, done);
    }

    /// Вызвать `start` и ждать его итога не дольше `save_timeout`.
    fn waiting<T: Send + 'static>(&self, shown: &Path, start: impl FnOnce(Done<T>)) -> Result<T, CoreError> {
        let (tx, rx) = mpsc::channel();
        start(Box::new(move |result| {
            let _ = tx.send(result);
        }));
        match rx.recv_timeout(*self.save_timeout.read()) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => Err(CoreError::SaveStalled(shown.to_string_lossy().into_owned())),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(CoreError::Io("запись файла прервалась".into())),
        }
    }

    /// Путь для сообщения «диск не отвечает».
    fn shown_path(&self, doc: &DocId, path: Option<&Path>) -> PathBuf {
        path.map(Path::to_path_buf).or_else(|| self.entry(doc).ok().and_then(|e| e.last_summary.lock().path.clone().map(PathBuf::from))).unwrap_or_default()
    }

    /// Работа с файлом документа вне его замка, в своём потоке. Пока она
    /// идёт, вторая запись или перенос получают `saveInProgress`. События
    /// уходят после снятия «идёт запись», и только если документ не закрыли.
    fn start_job<T: Send + 'static>(&self, job: Result<(Arc<DocEntry>, impl FnOnce() -> Result<(T, Vec<WorkspaceEvent>), CoreError> + Send + 'static), CoreError>, done: impl FnOnce(Result<T, CoreError>) + Send + 'static) {
        let (entry, job) = match job {
            Ok(job) => job,
            Err(e) => return done(Err(e)),
        };
        if entry.busy.swap(true, Ordering::AcqRel) {
            return done(Err(CoreError::SaveInProgress));
        }
        let release = BusyRelease(entry.clone());
        let listeners = self.listeners.clone();
        let done = Arc::new(Mutex::new(Some(Box::new(done) as Done<T>)));
        let done_here = done.clone();
        let spawned = std::thread::Builder::new().name("mykeynote-file".into()).spawn(move || {
            let result = job();
            drop(release);
            let result = result.map(|(value, events)| {
                if !entry.closed.load(Ordering::Acquire) {
                    for event in events {
                        emit_to(&listeners, event);
                    }
                }
                value
            });
            if let Some(done) = done.lock().take() {
                done(result);
            }
        });
        if let Err(e) = spawned {
            if let Some(done) = done_here.lock().take() {
                done(Err(CoreError::Io(e.to_string())));
            }
        }
    }

    /// Идёт ли запись или перенос файла документа.
    pub fn file_busy(&self, doc: &DocId) -> bool {
        self.entry(doc).is_ok_and(|e| e.busy.load(Ordering::Acquire))
    }

    /// Дождаться конца записи или переноса файла, не дольше `limit`.
    /// `true` — файл свободен (или документа уже нет). Не для главной нити.
    pub fn wait_file_idle(&self, doc: &DocId, limit: Duration) -> bool {
        let start = std::time::Instant::now();
        while self.file_busy(doc) {
            if start.elapsed() >= limit {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }

    /// Переименовать файл документа в той же папке. `name` — без расширения.
    pub fn rename_file(&self, doc: &DocId, name: &str, origin: Origin) -> Result<PathBuf, CoreError> {
        let name = name.trim();
        if name.is_empty() || name.contains('/') || name.starts_with('.') {
            return Err(CoreError::Invalid(format!("недопустимое имя файла «{name}»")));
        }
        let current = self.entry(doc)?.lock().path.clone().ok_or(CoreError::NoPath)?;
        let folder = current.parent().map(Path::to_path_buf).unwrap_or_default();
        self.move_file(doc, &folder.join(name), origin)
    }

    /// Положить документ туда, куда указала панель заголовка окна, и
    /// дождаться (см. [`Workspace::save`]).
    pub fn place_file(&self, doc: &DocId, to: &Path, origin: Origin) -> Result<PathBuf, CoreError> {
        let shown = self.shown_path(doc, Some(to));
        self.waiting(&shown, |done| self.start_place_file(doc, to, origin, done))
    }

    /// Положить документ туда, куда указала панель заголовка окна: у нового
    /// документа — сохранить в `to`, у черновика — перенести файл и записать
    /// в нём правки, у сохранённого — перенести файл. Сразу возвращается;
    /// итог — в `done` и событиями, как у [`Workspace::start_save`].
    pub fn start_place_file(&self, doc: &DocId, to: &Path, origin: Origin, done: impl FnOnce(Result<PathBuf, CoreError>) + Send + 'static) {
        let (has_file, draft) = match self.entry(doc) {
            Ok(entry) => {
                let d = entry.lock();
                (d.path.is_some(), d.draft)
            }
            Err(e) => return done(Err(e)),
        };
        if draft {
            // Черновику дали имя и место: перенести файл и сохранить в нём правки.
            let done = self.logged("перенос черновика с сохранением", doc, origin, Some(to), done);
            let job = self.entry(doc).and_then(|entry| {
                let current = entry.lock().path.clone().ok_or(CoreError::NoPath)?;
                let copy = SaveCopy::take(&entry, None)?;
                let writer = self.writer.read().clone();
                let (doc, to) = (doc.clone(), to.to_path_buf());
                Ok((entry.clone(), move || {
                    let (moved, move_event) = move_on(&entry, &doc, current, &to, origin)?;
                    let (saved, save_event) = write_copy(&entry, &doc, copy, moved, &writer, origin)?;
                    Ok((saved, move_event.into_iter().chain(save_event).collect()))
                }))
            });
            return self.start_job(job, done);
        }
        if has_file {
            return self.start_move_file(doc, to, origin, done);
        }
        let target = with_extension(to);
        if target.exists() {
            return done(Err(CoreError::FileExists(target.to_string_lossy().into_owned())));
        }
        self.start_save(doc, Some(target), origin, done)
    }

    /// Перенести файл документа по пути `to` (другая папка и/или имя; без
    /// расширения добавится `.mykey`) и дождаться (см. [`Workspace::save`]).
    /// Занятое имя — ошибка `fileExists`, файл и документ не меняются.
    /// Несохранённые правки остаются в памяти.
    pub fn move_file(&self, doc: &DocId, to: &Path, origin: Origin) -> Result<PathBuf, CoreError> {
        let shown = self.shown_path(doc, None);
        self.waiting(&shown, |done| self.start_move_file(doc, to, origin, done))
    }

    /// Начать перенос файла и сразу вернуться; итог — в `done` и событием `DocumentMoved`.
    pub fn start_move_file(&self, doc: &DocId, to: &Path, origin: Origin, done: impl FnOnce(Result<PathBuf, CoreError>) + Send + 'static) {
        let done = self.logged("перенос", doc, origin, Some(to), done);
        let job = self.entry(doc).and_then(|entry| {
            let current = {
                let d = entry.lock();
                d.writable()?;
                d.path.clone().ok_or(CoreError::NoPath)?
            };
            let (doc, to) = (doc.clone(), to.to_path_buf());
            let versions = self.versions.read().clone();
            Ok((entry.clone(), move || {
                // Копия версии ещё читает файл: перенести его — значит потерять версию.
                if let Some(store) = &versions {
                    store.wait_idle(&current, VERSIONS_WAIT);
                }
                let (moved, event) = move_on(&entry, &doc, current.clone(), &to, origin)?;
                if let Some(Err(e)) = versions.map(|store| store.moved(&current, &moved)) {
                    eprintln!("версии: не удалось перенести версии «{}»: {e}", current.display());
                }
                Ok((moved, event.into_iter().collect()))
            }))
        });
        self.start_job(job, done);
    }

    /// Открыть черновик, оставленный «Сохранить и завершить» прошлого запуска.
    /// Открывается черновиком: без имени, закрытие спросит, оставить ли его.
    pub fn open_kept_draft(&self, path: &Path, origin: Origin) -> Result<DocId, CoreError> {
        let canonical = canonical_path(path);
        if let Some(id) = self.find_by_path(&canonical) {
            return Ok(id);
        }
        let (document, protection) = load_document(&canonical, None)?;
        let open = OpenDocument { reopened: true, ..OpenDocument::new(Session::new(document), Some(canonical), protection, true) };
        Ok(self.insert_open(open, origin))
    }

    /// Человек оставил черновик там, где он лежит (в листе «оставить новый
    /// документ» сохранил с тем же именем в той же папке): это больше не
    /// черновик, и закрытие его файл не удаляет.
    pub fn keep_draft_in_place(&self, doc: &DocId) -> Result<(), CoreError> {
        let entry = self.entry(doc)?;
        let mut d = entry.lock();
        d.writable()?;
        d.draft = false;
        *entry.last_summary.lock() = summary_of(doc, &d);
        Ok(())
    }

    /// Закрыть документ. Запись, которая ещё идёт, доделывается, но о
    /// закрытом документе не сообщает, а черновик за собой убирает.
    pub fn close(&self, doc: &DocId) -> Result<(), CoreError> {
        let closed = self.docs.write().remove(doc).ok_or_else(|| CoreError::DocumentNotFound(doc.clone()))?;
        let draft_file = {
            let d = closed.lock();
            closed.closed.store(true, Ordering::Release);
            d.draft.then(|| d.path.clone()).flatten()
        };
        // Черновик без имени закрыли — как у Keynote, его файла больше нет.
        if let Some(path) = draft_file {
            let _ = remove_document_file(&path);
        }
        self.emit(WorkspaceEvent::DocumentClosed { doc: doc.clone() });
        // Версии этого документа в окне версий без него не нужны.
        let previews: Vec<DocId> = {
            let entries: Vec<(DocId, Arc<DocEntry>)> = self.docs.read().iter().map(|(id, e)| (id.clone(), e.clone())).collect();
            entries.into_iter().filter(|(_, e)| e.lock().preview_of.as_ref() == Some(doc)).map(|(id, _)| id).collect()
        };
        for preview in previews {
            let _ = self.close(&preview);
        }
        Ok(())
    }

    pub fn documents(&self) -> Vec<DocumentSummary> {
        let ids: Vec<DocId> = self.docs.read().keys().cloned().collect();
        ids.iter().filter_map(|id| self.summary(id).ok()).filter(|s| !s.preview).collect()
    }

    /// Сводка документа. Замок занят дольше [`SUMMARY_WAIT`] — последняя
    /// известная сводка: главная нить не ждёт документ без предела.
    pub fn summary(&self, doc: &DocId) -> Result<DocumentSummary, CoreError> {
        let entry = self.entry(doc)?;
        let Some(d) = entry.doc.try_lock_for(SUMMARY_WAIT) else {
            return Ok(entry.last_summary.lock().clone());
        };
        let summary = summary_of(doc, &d);
        drop(d);
        *entry.last_summary.lock() = summary.clone();
        Ok(summary)
    }

    pub fn execute(&self, doc: &DocId, cmd: Command, opts: &ExecOptions) -> Result<CommandResult, CoreError> {
        self.change(doc, opts.origin, |s| s.execute(cmd, opts).map(Some)).map(|r| r.expect("execute всегда даёт результат"))
    }

    /// Команда, посчитанная по текущему документу, применяется под тем же замком:
    /// между чтением и записью чужая правка не вклинится. `None` — менять нечего.
    pub fn execute_computed(&self, doc: &DocId, opts: &ExecOptions, compute: impl FnOnce(&Session) -> Option<Command>) -> Result<Option<CommandResult>, CoreError> {
        self.change(doc, opts.origin, |s| match compute(s) {
            Some(cmd) => s.execute(cmd, opts).map(Some),
            None => Ok(None),
        })
    }

    /// «Скопировать»: запомнить медиафайлы копируемых слайдов и объектов,
    /// чтобы вставка в другой документ (и после закрытия этого) их получила.
    pub fn copy_clipboard_media(&self, doc: &DocId, slides: &[Slide], objects: &[SlideObject]) -> Result<(), CoreError> {
        let refs = crate::clipboard_media::media_refs(slides, objects);
        let entries = self.read(doc, |s| refs.iter().filter_map(|id| s.document().media.get(id).cloned()).collect())?;
        self.clipboard_media.replace(entries);
        Ok(())
    }

    /// «Вставить»: команда вставки вместе с медиафайлами из буфера, которых нет
    /// в документе. Один шаг отмены; при ошибке документ и его медиа не меняются.
    pub fn execute_paste(&self, doc: &DocId, cmd: Command, opts: &ExecOptions) -> Result<CommandResult, CoreError> {
        let media = self.clipboard_media.for_command(&cmd);
        let mut added = Vec::new();
        let result = self
            .change(doc, opts.origin, |s| {
                let applied = s.execute_with_media(cmd, media, opts)?;
                added = applied.1;
                Ok(Some(applied.0))
            })
            .map(|r| r.expect("вставка всегда даёт результат"))?;
        for media in added {
            self.emit(WorkspaceEvent::MediaAdded { doc: doc.clone(), media });
        }
        Ok(result)
    }

    pub fn undo(&self, doc: &DocId, origin: Origin) -> Result<Option<CommandResult>, CoreError> {
        self.change(doc, origin, |s| Ok(s.undo()))
    }

    pub fn redo(&self, doc: &DocId, origin: Origin) -> Result<Option<CommandResult>, CoreError> {
        self.change(doc, origin, |s| Ok(s.redo()))
    }

    fn change(&self, doc: &DocId, origin: Origin, f: impl FnOnce(&mut Session) -> Result<Option<Applied>, CoreError>) -> Result<Option<CommandResult>, CoreError> {
        let entry = self.entry(doc)?;
        let (applied, event) = {
            let mut d = entry.lock();
            d.writable()?;
            let Some(applied) = f(&mut d.session)? else { return Ok(None) };
            let event = DocumentChanged {
                doc: doc.clone(),
                revision: d.session.revision(),
                origin,
                change: applied.change.clone(),
                history: d.session.history(),
                dirty: d.is_dirty(),
            };
            *entry.last_summary.lock() = summary_of(doc, &d);
            (applied, event)
        };
        self.emit(WorkspaceEvent::DocumentChanged(event));
        Ok(Some(applied.result))
    }

    pub fn seal_coalescing(&self, doc: &DocId) -> Result<(), CoreError> {
        self.entry(doc)?.lock().session.seal_coalescing();
        Ok(())
    }

    pub fn add_media(&self, doc: &DocId, bytes: Vec<u8>) -> Result<MediaInfo, CoreError> {
        let (info, _note) = self.add_media_with(doc, bytes, crate::MediaInsertOptions::default())?;
        Ok(info)
    }

    /// Добавить картинку с учётом настроек форматов при вставке (декодирование вне блокировки документа);
    /// возвращает также пояснение при преобразовании или неудачной оптимизации.
    pub fn add_media_with(
        &self,
        doc: &DocId,
        bytes: Vec<u8>,
        opts: crate::MediaInsertOptions,
    ) -> Result<(MediaInfo, Option<crate::ConversionNote>), CoreError> {
        {
            let entry = self.entry(doc)?;
            entry.lock().writable()?;
        }
        let mut prepared = crate::picture::prepare_picture_with(bytes, opts)?;
        let note = prepared.conversion_note.take();
        let info = {
            let entry = self.entry(doc)?;
            let mut d = entry.lock();
            d.writable()?;
            d.session.insert_prepared_picture(prepared)
        };
        self.emit(WorkspaceEvent::MediaAdded { doc: doc.clone(), media: info.clone() });
        Ok((info, note))
    }

    /// Уже подготовленная картинка; см. [`Session::add_prepared_media`].
    pub fn add_prepared_media(&self, doc: &DocId, entry: MediaEntry) -> Result<MediaInfo, CoreError> {
        let info = {
            let open = self.entry(doc)?;
            let mut d = open.lock();
            d.writable()?;
            d.session.add_prepared_media(entry)
        };
        self.emit(WorkspaceEvent::MediaAdded { doc: doc.clone(), media: info.clone() });
        Ok(info)
    }

    /// Голос записи показа; см. [`Session::add_audio`].
    pub fn add_audio(&self, doc: &DocId, bytes: Vec<u8>, mime: &str) -> Result<MediaInfo, CoreError> {
        let info = {
            let entry = self.entry(doc)?;
            let mut d = entry.lock();
            d.writable()?;
            d.session.add_audio(bytes, mime)?
        };
        self.emit(WorkspaceEvent::MediaAdded { doc: doc.clone(), media: info.clone() });
        Ok(info)
    }

    /// Песня саундтрека; см. [`Session::add_soundtrack_audio`].
    pub fn add_soundtrack_audio(&self, doc: &DocId, bytes: Vec<u8>) -> Result<MediaInfo, CoreError> {
        let (info, _note) = self.add_soundtrack_audio_with(doc, bytes, crate::MediaInsertOptions::default())?;
        Ok(info)
    }

    /// Песня саундтрека с учётом настроек форматов при вставке (перекодирование вне блокировки документа);
    /// возвращает также пояснение при преобразовании.
    pub fn add_soundtrack_audio_with(
        &self,
        doc: &DocId,
        bytes: Vec<u8>,
        opts: crate::MediaInsertOptions,
    ) -> Result<(MediaInfo, Option<crate::ConversionNote>), CoreError> {
        {
            let entry = self.entry(doc)?;
            entry.lock().writable()?;
        }
        let mut prepared = crate::media_file::prepare_audio_with(bytes, opts)?;
        let note = prepared.conversion_note.take();
        let info = {
            let entry = self.entry(doc)?;
            let mut d = entry.lock();
            d.writable()?;
            d.session.insert_prepared_audio(prepared)
        };
        self.emit(WorkspaceEvent::MediaAdded { doc: doc.clone(), media: info.clone() });
        Ok((info, note))
    }

    /// Видеофайл для слайда (с постер-кадром, если извлёкся); см. [`Session::add_video`].
    pub fn add_video(&self, doc: &DocId, bytes: Vec<u8>) -> Result<(MediaInfo, Option<MediaInfo>), CoreError> {
        let (info, poster, _note) = self.add_video_with(doc, bytes, crate::MediaInsertOptions::default())?;
        Ok((info, poster))
    }

    /// Видеофайл для слайда с учётом настроек форматов при вставке; возвращает также пояснение при перекодировании.
    pub fn add_video_with(
        &self,
        doc: &DocId,
        bytes: Vec<u8>,
        opts: crate::MediaInsertOptions,
    ) -> Result<(MediaInfo, Option<MediaInfo>, Option<crate::ConversionNote>), CoreError> {
        {
            let entry = self.entry(doc)?;
            entry.lock().writable()?;
        }
        let mut prepared = crate::media_file::prepare_video_with(bytes, opts)?;
        let note = prepared.conversion_note.take();
        let (info, poster) = {
            let entry = self.entry(doc)?;
            let mut d = entry.lock();
            d.writable()?;
            d.session.insert_prepared_video(prepared)
        };
        self.emit(WorkspaceEvent::MediaAdded { doc: doc.clone(), media: info.clone() });
        if let Some(p) = &poster {
            self.emit(WorkspaceEvent::MediaAdded { doc: doc.clone(), media: p.clone() });
        }
        Ok((info, poster, note))
    }

    /// Потоково добавить видеофайл по пути на диске без блокировки документа на время чтения и декодирования.
    pub fn add_video_from_path(&self, doc: &DocId, path: &std::path::Path) -> Result<(MediaInfo, Option<MediaInfo>), CoreError> {
        let (info, poster, _note) = self.add_video_from_path_with(doc, path, crate::MediaInsertOptions::default())?;
        Ok((info, poster))
    }

    /// Потоково добавить видеофайл по пути на диске с учётом настроек форматов при вставке.
    pub fn add_video_from_path_with(
        &self,
        doc: &DocId,
        path: &std::path::Path,
        opts: crate::MediaInsertOptions,
    ) -> Result<(MediaInfo, Option<MediaInfo>, Option<crate::ConversionNote>), CoreError> {
        self.add_video_from_path_with_control(doc, path, opts, None, None)
    }

    /// Потоково добавить видеофайл по пути на диске с поддержкой отмены и прогресса перекодирования `[0.0 .. 1.0]`.
    pub fn add_video_from_path_with_control(
        &self,
        doc: &DocId,
        path: &std::path::Path,
        opts: crate::MediaInsertOptions,
        cancel: Option<&std::sync::atomic::AtomicBool>,
        on_progress: Option<&(dyn Fn(f32) + Sync)>,
    ) -> Result<(MediaInfo, Option<MediaInfo>, Option<crate::ConversionNote>), CoreError> {
        {
            let entry = self.entry(doc)?;
            entry.lock().writable()?;
        }
        let mut prepared = crate::media_file::prepare_video_path_with_control(path, opts, cancel, on_progress)?;
        if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed)) {
            return Err(CoreError::Cancelled);
        }
        let note = prepared.conversion_note.take();
        let (info, poster) = {
            let entry = self.entry(doc)?;
            let mut d = entry.lock();
            d.writable()?;
            d.session.insert_prepared_video(prepared)
        };
        self.emit(WorkspaceEvent::MediaAdded { doc: doc.clone(), media: info.clone() });
        if let Some(p) = &poster {
            self.emit(WorkspaceEvent::MediaAdded { doc: doc.clone(), media: p.clone() });
        }
        Ok((info, poster, note))
    }

    /// Звуковой файл для слайда; см. [`Session::add_slide_audio`].
    pub fn add_slide_audio(&self, doc: &DocId, bytes: Vec<u8>) -> Result<MediaInfo, CoreError> {
        let (info, _note) = self.add_slide_audio_with(doc, bytes, crate::MediaInsertOptions::default())?;
        Ok(info)
    }

    /// Звуковой файл для слайда с учётом настроек форматов при вставке.
    pub fn add_slide_audio_with(
        &self,
        doc: &DocId,
        bytes: Vec<u8>,
        opts: crate::MediaInsertOptions,
    ) -> Result<(MediaInfo, Option<crate::ConversionNote>), CoreError> {
        {
            let entry = self.entry(doc)?;
            entry.lock().writable()?;
        }
        let mut prepared = crate::media_file::prepare_audio_with(bytes, opts)?;
        let note = prepared.conversion_note.take();
        let info = {
            let entry = self.entry(doc)?;
            let mut d = entry.lock();
            d.writable()?;
            d.session.insert_prepared_audio(prepared)
        };
        self.emit(WorkspaceEvent::MediaAdded { doc: doc.clone(), media: info.clone() });
        Ok((info, note))
    }

    /// Потоково добавить звуковой файл для слайда по пути на диске.
    pub fn add_slide_audio_from_path(&self, doc: &DocId, path: &std::path::Path) -> Result<MediaInfo, CoreError> {
        let (info, _note) = self.add_slide_audio_from_path_with(doc, path, crate::MediaInsertOptions::default())?;
        Ok(info)
    }

    /// Потоково добавить звуковой файл для слайда по пути на диске с учётом настроек форматов при вставке.
    pub fn add_slide_audio_from_path_with(
        &self,
        doc: &DocId,
        path: &std::path::Path,
        opts: crate::MediaInsertOptions,
    ) -> Result<(MediaInfo, Option<crate::ConversionNote>), CoreError> {
        self.add_slide_audio_from_path_with_control(doc, path, opts, None, None)
    }

    /// Потоково добавить звуковой файл по пути на диске с поддержкой отмены и прогресса перекодирования `[0.0 .. 1.0]`.
    pub fn add_slide_audio_from_path_with_control(
        &self,
        doc: &DocId,
        path: &std::path::Path,
        opts: crate::MediaInsertOptions,
        cancel: Option<&std::sync::atomic::AtomicBool>,
        on_progress: Option<&(dyn Fn(f32) + Sync)>,
    ) -> Result<(MediaInfo, Option<crate::ConversionNote>), CoreError> {
        {
            let entry = self.entry(doc)?;
            entry.lock().writable()?;
        }
        let mut prepared = crate::media_file::prepare_audio_path_with_control(path, opts, cancel, on_progress)?;
        if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed)) {
            return Err(CoreError::Cancelled);
        }
        let note = prepared.conversion_note.take();
        let info = {
            let entry = self.entry(doc)?;
            let mut d = entry.lock();
            d.writable()?;
            d.session.insert_prepared_audio(prepared)
        };
        self.emit(WorkspaceEvent::MediaAdded { doc: doc.clone(), media: info.clone() });
        Ok((info, note))
    }

    /// «Формат › Фильм › Оптимизировать для iPhone и iPad»: перекодировать выбранные фильмы
    /// (или все фильмы презентации, если `object_ids` пуст) в совместимый H.264 ≤ 1080p SDR одним шагом отмены.
    pub fn optimize_movies(
        &self,
        doc: &DocId,
        object_ids: &[ObjectId],
        origin: Origin,
    ) -> Result<OptimizeMoviesResult, CoreError> {
        self.optimize_movies_with_control(doc, object_ids, origin, None, None)
    }

    /// «Формат › Фильм › Оптимизировать для iPhone и iPad» с поддержкой отмены и прогресса `[0.0 .. 1.0]`.
    pub fn optimize_movies_with_control(
        &self,
        doc: &DocId,
        object_ids: &[ObjectId],
        origin: Origin,
        cancel: Option<&std::sync::atomic::AtomicBool>,
        on_progress: Option<&(dyn Fn(f32) + Sync)>,
    ) -> Result<OptimizeMoviesResult, CoreError> {
        if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed)) {
            return Err(CoreError::Cancelled);
        }
        self.entry(doc)?.lock().writable()?;
        let snap = self.snapshot(doc)?;
        let wanted: std::collections::HashSet<&ObjectId> = object_ids.iter().collect();

        // Собираем выбранные видеообъекты (включая вложенные в группы) и их исходные медиа-записи.
        struct Target {
            slide_id: SlideId,
            object_id: ObjectId,
            old_media: MediaId,
            poster_time_ms: u64,
            entry: MediaEntry,
        }
        fn collect_video_targets(
            objects: &[SlideObject],
            slide_id: &SlideId,
            wanted: &std::collections::HashSet<&ObjectId>,
            parent_wanted: bool,
            media: &mk_model::MediaLibrary,
            out: &mut Vec<Target>,
        ) {
            for obj in objects {
                let matched = wanted.is_empty() || parent_wanted || wanted.contains(&obj.id);
                match &obj.content {
                    ObjectContent::Video(v) if matched => {
                        if let Some(entry) = media.get(&v.media) {
                            out.push(Target {
                                slide_id: slide_id.clone(),
                                object_id: obj.id.clone(),
                                old_media: v.media.clone(),
                                poster_time_ms: v.poster_time_ms,
                                entry: entry.clone(),
                            });
                        }
                    }
                    ObjectContent::Group(g) => {
                        collect_video_targets(&g.objects, slide_id, wanted, matched, media, out);
                    }
                    _ => {}
                }
            }
        }
        fn find_object_recursive<'a>(objects: &'a [SlideObject], id: &ObjectId) -> Option<&'a SlideObject> {
            for obj in objects {
                if obj.id == *id {
                    return Some(obj);
                }
                if let ObjectContent::Group(g) = &obj.content {
                    if let Some(found) = find_object_recursive(&g.objects, id) {
                        return Some(found);
                    }
                }
            }
            None
        }
        let mut targets = Vec::new();
        for slide in &snap.presentation.slides {
            collect_video_targets(&slide.objects, &slide.id, &wanted, false, &snap.media, &mut targets);
        }
        if targets.is_empty() {
            return Ok(OptimizeMoviesResult::default());
        }

        // Перекодируем вне блокировки документа; одинаковые (media_id, poster_time_ms) кодируем один раз.
        let mut unique_keys: Vec<((MediaId, u64), usize)> = Vec::new();
        let mut seen_keys: std::collections::HashSet<(MediaId, u64)> = std::collections::HashSet::new();
        for (idx, t) in targets.iter().enumerate() {
            let key = (t.old_media.clone(), t.poster_time_ms);
            if seen_keys.insert(key.clone()) {
                unique_keys.push((key, idx));
            }
        }
        let work_total = unique_keys
            .iter()
            .filter(|(_, idx)| crate::media_file::movie_needs_ios_optimization(&targets[*idx].entry.bytes))
            .count();

        let mut cache: std::collections::HashMap<(MediaId, u64), Result<Option<crate::PreparedVideo>, String>> =
            std::collections::HashMap::new();
        let mut result = OptimizeMoviesResult::default();
        let mut work_done = 0usize;
        for (key, idx) in unique_keys {
            if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed)) {
                return Err(CoreError::Cancelled);
            }
            let t = &targets[idx];
            let needs = crate::media_file::movie_needs_ios_optimization(&t.entry.bytes);
            if !needs {
                cache.insert(key, Ok(None));
                continue;
            }
            let slot_idx = work_done;
            let total_f = work_total.max(1) as f32;
            let mapped = |p: f32| {
                if let Some(cb) = on_progress {
                    let overall = ((slot_idx as f32) + p.clamp(0.0, 1.0)) / total_f;
                    cb(overall.clamp(0.0, 1.0));
                }
            };
            let cb_opt: Option<&(dyn Fn(f32) + Sync)> = if on_progress.is_some() { Some(&mapped) } else { None };
            match crate::media_file::optimize_movie_entry_with_control(&t.entry, t.poster_time_ms, cancel, cb_opt) {
                Err(CoreError::Cancelled) => return Err(CoreError::Cancelled),
                Ok(v) => {
                    work_done += 1;
                    cache.insert(key, Ok(v));
                }
                Err(e) => {
                    work_done += 1;
                    cache.insert(key, Err(e.to_string()));
                }
            }
        }
        if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed)) {
            return Err(CoreError::Cancelled);
        }

        let mut prepared_by_obj: Vec<(SlideId, ObjectId, MediaId, crate::PreparedVideo)> = Vec::new();
        for t in targets {
            let key = (t.old_media.clone(), t.poster_time_ms);
            match cache.get(&key) {
                Some(Ok(Some(pv))) => {
                    if let Some(n) = &pv.conversion_note {
                        if !result.notes.contains(&n.text) {
                            result.notes.push(n.text.clone());
                        }
                    }
                    prepared_by_obj.push((t.slide_id, t.object_id, t.old_media, pv.clone()));
                }
                Some(Ok(None)) => result.already_optimal += 1,
                Some(Err(_)) | None => result.failed += 1,
            }
        }
        if prepared_by_obj.is_empty() {
            return Ok(result);
        }

        // Вставляем готовые видео в медиатеку и обновляем объекты одним шагом отмены (проверяя, что объект не сменился).
        let mut added_media: Vec<MediaInfo> = Vec::new();
        let mut per_slide: std::collections::BTreeMap<SlideId, Vec<SlideObject>> = std::collections::BTreeMap::new();
        {
            let open = self.entry(doc)?;
            let mut d = open.lock();
            d.writable()?;
            let mut inserted_map: std::collections::HashMap<MediaId, (MediaInfo, Option<MediaInfo>)> =
                std::collections::HashMap::new();
            for (slide_id, obj_id, expected_old, pv) in prepared_by_obj {
                let Some(slide) = d.session.presentation().slides.iter().find(|s| s.id == slide_id) else {
                    continue;
                };
                let Some(existing) = find_object_recursive(&slide.objects, &obj_id) else {
                    continue;
                };
                let ObjectContent::Video(v) = &existing.content else {
                    continue;
                };
                if v.media != expected_old {
                    continue;
                }
                let mut updated = existing.clone();
                let new_id = pv.id.clone();
                let (info, poster) = inserted_map.entry(new_id).or_insert_with(|| {
                    let pair = d.session.insert_prepared_video(pv);
                    added_media.push(pair.0.clone());
                    if let Some(p) = &pair.1 {
                        added_media.push(p.clone());
                    }
                    pair
                });
                if let ObjectContent::Video(ref mut uv) = updated.content {
                    uv.media = info.id.clone();
                    if let Some(p) = poster {
                        uv.poster = Some(p.id.clone());
                    }
                    if let Some(dur) = info.duration_ms {
                        uv.duration_ms = Some(dur);
                        if uv.trim_start_ms >= dur {
                            uv.trim_start_ms = 0;
                        }
                        if uv.trim_end_ms.is_some_and(|e| e > dur) {
                            uv.trim_end_ms = Some(dur);
                        }
                    }
                }
                per_slide.entry(slide_id).or_default().push(updated);
                result.optimized += 1;
            }
        }

        for m in added_media {
            self.emit(WorkspaceEvent::MediaAdded { doc: doc.clone(), media: m });
        }
        if per_slide.is_empty() {
            return Ok(result);
        }

        let cmds: Vec<Command> = per_slide
            .into_iter()
            .map(|(slide, objects)| Command::UpdateObjects { slide, objects })
            .collect();
        let cmd = Command::Batch { label: "оптимизацию фильмов".into(), commands: cmds };
        let opts = ExecOptions { origin, coalesce_key: None };
        self.execute(doc, cmd, &opts)?;
        Ok(result)
    }

    /// Проверить ссылку YouTube/Vimeo и (при наличии сети) сохранить её постер в медиатеке документа.
    pub fn prepare_web_video(&self, doc: &DocId, raw_url: &str) -> Result<crate::PreparedWebVideo, CoreError> {
        {
            let entry = self.entry(doc)?;
            entry.lock().writable()?;
        }
        let raw = crate::fetch_web_video_metadata(raw_url)?;
        let prepared = {
            let entry = self.entry(doc)?;
            let mut d = entry.lock();
            d.writable()?;
            d.session.insert_prepared_web_video(raw)
        };
        if let Some(p) = &prepared.poster {
            self.emit(WorkspaceEvent::MediaAdded { doc: doc.clone(), media: p.clone() });
        }
        Ok(prepared)
    }

    /// Извлечь кадр-заставку видео на `time_ms` без удержания блокировки документа на время декодирования.
    pub fn extract_video_poster(&self, doc: &DocId, media: &MediaId, time_ms: u64) -> Result<Option<MediaInfo>, CoreError> {
        let entry_media = {
            let entry = self.entry(doc)?;
            let d = entry.lock();
            d.writable()?;
            d.session.document().media.get(media).ok_or_else(|| CoreError::MediaNotFound(media.clone()))?.clone()
        };
        let Some(jpg) = crate::media_file::extract_video_poster_bytes(&entry_media.bytes, &entry_media.info.mime, time_ms) else {
            return Ok(None);
        };
        let prepared = crate::picture::prepare_picture(jpg)?;
        let poster = {
            let entry = self.entry(doc)?;
            let mut d = entry.lock();
            d.writable()?;
            let pid = d.session.document_mut_media().insert(prepared.bytes, prepared.mime, prepared.pixel_size);
            d.session.document().media.get(&pid).expect("только что добавлен").info.clone()
        };
        self.emit(WorkspaceEvent::MediaAdded { doc: doc.clone(), media: poster.clone() });
        Ok(Some(poster))
    }

    /// Прочитать документ под блокировкой. Долгую работу (отрисовку, экспорт)
    /// лучше делать над копией: `read(doc, |s| s.document().clone())` —
    /// копия дешёвая.
    pub fn read<R>(&self, doc: &DocId, f: impl FnOnce(&Session) -> R) -> Result<R, CoreError> {
        let entry = self.entry(doc)?;
        let d = entry.lock();
        Ok(f(&d.session))
    }

    /// Копия документа (дешёвая) для отрисовки и экспорта без блокировки.
    pub fn snapshot(&self, doc: &DocId) -> Result<Document, CoreError> {
        self.read(doc, |s| s.document().clone())
    }
}

fn emit_to(listeners: &Listeners, event: WorkspaceEvent) {
    let listeners: Vec<Listener> = listeners.read().iter().map(|(_, l)| l.clone()).collect();
    for l in listeners {
        l(&event);
    }
}

/// Итог работы с файлом: вызывается ровно один раз.
type Done<T> = Box<dyn FnOnce(Result<T, CoreError>) + Send>;

/// Что сохраняется: копия документа на момент «Сохранить».
struct SaveCopy {
    document: Document,
    target: PathBuf,
    protection: Option<mk_format::Protection>,
    mark: crate::SaveMark,
    protection_version: u64,
    file_kind: FileKind,
}

impl SaveCopy {
    fn take(entry: &DocEntry, path: Option<PathBuf>) -> Result<Self, CoreError> {
        let d = entry.lock();
        d.writable()?;
        let target = path.or_else(|| d.path.clone()).ok_or(CoreError::NoPath)?;
        Ok(Self { document: d.session.document().clone(), target, protection: d.protection.clone(), mark: d.session.save_mark(), protection_version: d.protection_version, file_kind: d.file_kind })
    }
}

/// Записать копию в `target` (в потоке записи). Событие — `None`, если
/// документ закрыли, пока шла запись: тогда записанный черновик удаляется,
/// иначе он остался бы призраком «Без названия N».
fn write_copy(entry: &DocEntry, doc: &DocId, copy: SaveCopy, target: PathBuf, writer: &FileWriter, origin: Origin) -> Result<(PathBuf, Option<WorkspaceEvent>), CoreError> {
    // Тот же файл под другой формой букв — писать в имя, что уже на диске.
    let target = canonical_path(&target);
    refuse_non_file(&target)?;
    writer(&copy.document, &target, copy.protection.as_ref(), copy.file_kind)?;
    let target = canonical_path(&target);
    let key = nfc(&target);
    let (stale, closed) = {
        let mut d = entry.lock();
        if entry.closed.load(Ordering::Acquire) {
            let ghost = (d.draft && d.path.as_deref().map(nfc) == Some(key.clone())).then(|| target.clone());
            (ghost, true)
        } else {
            // Черновик сохранили в другое место — его файл больше не нужен.
            // Сохранили на месте — он остаётся черновиком: имени и места
            // у него всё ещё нет, и закрытие спросит, оставить ли его.
            let moved_away = d.draft && d.path.as_deref().map(nfc) != Some(key.clone());
            let old = if moved_away {
                d.draft = false;
                d.path.clone()
            } else {
                None
            };
            d.path = Some(target.clone());
            d.saved_kind = Some(copy.file_kind);
            d.session.mark_saved_as(copy.mark);
            if d.protection_version == copy.protection_version {
                d.protection_dirty = false;
            }
            *entry.last_summary.lock() = summary_of(doc, &d);
            (old, false)
        }
    };
    if let Some(stale) = stale {
        let _ = remove_document_file(&stale);
    }
    let event = (!closed).then(|| WorkspaceEvent::DocumentSaved { doc: doc.clone(), origin, path: target.to_string_lossy().into_owned() });
    Ok((target, event))
}

/// Перенести файл документа из `current` в `to` (в потоке записи).
fn move_on(entry: &DocEntry, doc: &DocId, current: PathBuf, to: &Path, origin: Origin) -> Result<(PathBuf, Option<WorkspaceEvent>), CoreError> {
    let target = with_extension(to);
    let folder = target.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let folder = folder.canonicalize().map_err(|e| CoreError::Io(format!("{}: {e}", folder.display())))?;
    let target = folder.join(target.file_name().ok_or_else(|| CoreError::Invalid("нет имени файла".into()))?);
    if nfc(&target) == nfc(&current) {
        return Ok((current, None));
    }
    // На диске без учёта регистра «доклад» → «Доклад» — тот же файл, не занятое имя.
    let same_file = target.canonicalize().is_ok_and(|t| nfc(&t) == nfc(&current));
    if target.exists() && !same_file {
        return Err(CoreError::FileExists(target.to_string_lossy().into_owned()));
    }
    move_on_disk(&current, &target)?;
    let ghost = {
        let mut d = entry.lock();
        if entry.closed.load(Ordering::Acquire) {
            // Закрытый черновик уехал на новое место — убрать и там.
            d.draft
        } else {
            d.path = Some(target.clone());
            d.draft = false;
            *entry.last_summary.lock() = summary_of(doc, &d);
            return Ok((target.clone(), Some(WorkspaceEvent::DocumentMoved { doc: doc.clone(), origin, path: target.to_string_lossy().into_owned() })));
        }
    };
    if ghost {
        let _ = remove_document_file(&target);
    }
    Ok((target, None))
}

/// Папка, канал (FIFO), устройство — не файл документа. Открыть канал на
/// запись без читателя — зависнуть навсегда.
/// Пакет презентации — папка, но это файл документа.
fn refuse_non_file(path: &Path) -> Result<(), CoreError> {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_dir() && mk_format::inspect_path(path).is_ok() => Ok(()),
        Ok(meta) if !meta.is_file() => Err(CoreError::Invalid(format!("«{}» — не обычный файл (папка, канал или устройство): сохранить туда нельзя", path.display()))),
        _ => Ok(()),
    }
}

/// Имя нового документа, как у Keynote: первое свободное из «база», «база 2»,
/// «база 3»… Занято, если в `folder` уже есть такой файл документа или так
/// зовут другой открытый новый документ (`in_use`).
pub fn untitled_name(base: &str, folder: &Path, in_use: &[String]) -> String {
    (1..)
        .map(|n| if n == 1 { base.to_string() } else { format!("{base} {n}") })
        .find(|name| !in_use.contains(name) && !with_extension(&folder.join(name)).exists())
        .expect("свободное имя есть всегда")
}

/// Имя копии, как у Keynote: первая — «Копия Имя», если такого файла в `folder`
/// нет, дальше «Имя — копия 2», «Имя — копия 3»… (перед тире неразрывный пробел).
pub fn copy_name(name: &str, folder: &Path) -> String {
    let free = |n: &String| !with_extension(&folder.join(n)).exists();
    let first = format!("Копия {name}");
    if free(&first) {
        return first;
    }
    (2..).map(|n| format!("{name}\u{a0}— копия {n}")).find(free).expect("свободное имя есть всегда")
}

fn with_extension(path: &Path) -> PathBuf {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(mk_format::FILE_EXTENSION)) {
        path.to_path_buf()
    } else {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".");
        name.push(mk_format::FILE_EXTENSION);
        path.with_file_name(name)
    }
}

/// Переименование; между дисками — копия и удаление старого.
fn move_on_disk(from: &Path, to: &Path) -> Result<(), CoreError> {
    let io = |e: std::io::Error| CoreError::Io(e.to_string());
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(e) if e.raw_os_error() == Some(18) => {
            if let Err(e) = copy_tree(from, to) {
                let _ = remove_document_file(to);
                return Err(io(e));
            }
            remove_document_file(from).map_err(io)
        }
        Err(e) => Err(io(e)),
    }
}

/// Скопировать файл или пакет со всем, что в нём лежит.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    if !std::fs::symlink_metadata(from)?.is_dir() {
        return std::fs::copy(from, to).map(drop);
    }
    std::fs::create_dir(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        // Ссылки внутри пакета не разыменовываем: в пакете их не бывает, а
        // чужая ссылка не должна утянуть в копию то, что лежит вне его.
        if !entry.file_type()?.is_symlink() {
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

/// Убрать файл документа: один файл или пакет.
fn remove_document_file(path: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(path)?.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

/// Прочитать файл и привести старые файлы к нынешнему виду.
fn load_document(path: &Path, password: Option<&str>) -> Result<(Document, Option<mk_format::Protection>), CoreError> {
    let (mut document, protection) = mk_format::load_from_path_with_password(path, password)?;
    if needs_style_grids(&document.presentation.theme) {
        restore_style_grids(Arc::make_mut(&mut document.presentation.theme));
    }
    if needs_theme_image_styles(&document.presentation.theme) {
        restore_theme_image_styles(Arc::make_mut(&mut document.presentation.theme));
    }
    document.presentation.normalize_gallery_builds();
    Ok((document, protection))
}

fn summary_of(id: &DocId, d: &OpenDocument) -> DocumentSummary {
    let p = d.session.presentation();
    DocumentSummary {
        id: id.clone(),
        title: p.title.clone(),
        path: d.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
        dirty: d.is_dirty(),
        draft: d.draft,
        reopened: d.draft && d.reopened,
        untouched_copy: d.session.is_untouched_copy(),
        preview: d.preview_of.is_some(),
        protected: d.protection.is_some(),
        password_hint: d.protection.as_ref().and_then(|p| p.hint.clone()),
        package: d.file_kind == FileKind::Package,
        revision: d.session.revision(),
        slide_count: p.slides.len() as u32,
        history: d.session.history(),
    }
}

/// Нужно ли дополнить сетку стилей из встроенной темы: пустой набор или
/// стили фигур только с первой страницы (файлы до второй страницы).
fn needs_style_grids(theme: &Theme) -> bool {
    !theme.style_grids_edited && (theme.shape_styles.is_empty() || theme.text_box_styles.is_empty() || theme.table_styles.is_empty() || theme.shape_styles.len() == 6)
}

/// Файлы, сохранённые до появления сетки стилей, хранят тему с пустой сеткой:
/// берём наборы встроенной темы с тем же id. Старые шесть стилей фигур
/// встроенной темы дополняем её второй страницей.
fn restore_style_grids(theme: &mut Theme) {
    let Some(builtin) = mk_themes::theme_by_id(theme.id.as_str()) else { return };
    if theme.shape_styles.is_empty() {
        theme.shape_styles = builtin.shape_styles;
    } else if theme.shape_styles.len() < builtin.shape_styles.len() && builtin.shape_styles.starts_with(&theme.shape_styles) {
        theme.shape_styles = builtin.shape_styles;
    }
    if theme.text_box_styles.is_empty() {
        theme.text_box_styles = builtin.text_box_styles;
    }
    if theme.table_styles.is_empty() {
        theme.table_styles = builtin.table_styles;
    }
}

/// Файлы до наборов стилей изображений по темам хранят тему без своего
/// набора: тема известна по id — берём набор встроенной темы, как у нового
/// документа той же темы. Набор, изменённый документом, лежит отдельно
/// (`keynote_image_styles`) и остаётся главнее.
fn needs_theme_image_styles(theme: &Theme) -> bool {
    theme.theme_image_styles.is_empty()
}

fn restore_theme_image_styles(theme: &mut Theme) {
    if let Some(builtin) = mk_themes::theme_by_id(theme.id.as_str()) {
        theme.theme_image_styles = builtin.theme_image_styles;
    }
}

/// Полный путь к файлу для чтения, записи и хранения: без ссылок и `..`, а
/// имя файла — в той форме букв, в какой оно лежит в папке. macOS отдаёт «й»
/// то одним символом (NFC), то «и» со знаком краткости (NFD); на флешке или
/// сетевом диске это могут быть разные имена, и открыть файл можно только по
/// записанному. Сравнивать пути — по [`path_key`].
pub fn canonical_path(path: &Path) -> PathBuf {
    name_on_disk(path.canonicalize().unwrap_or_else(|_| path.to_path_buf()))
}

/// Ключ сравнения путей: тот же файл при любой форме букв даёт один ключ.
pub fn path_key(path: &Path) -> PathBuf {
    nfc(&canonical_path(path))
}

/// Имя из папки, совпадающее с последней частью пути по форме NFC; нет
/// такого (или есть точно такое же) — путь как есть.
fn name_on_disk(path: PathBuf) -> PathBuf {
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else { return path };
    let Ok(entries) = std::fs::read_dir(if folder.as_os_str().is_empty() { Path::new(".") } else { folder }) else { return path };
    let key = nfc(Path::new(name));
    let mut similar = None;
    for entry in entries.filter_map(Result::ok).map(|e| e.file_name()) {
        if entry == name {
            return path;
        }
        if similar.is_none() && nfc(Path::new(&entry)) == key {
            similar = Some(entry);
        }
    }
    match similar {
        Some(n) => folder.join(n),
        None => path,
    }
}

/// Путь с буквами в форме NFC.
pub fn nfc(path: &Path) -> PathBuf {
    use unicode_normalization::UnicodeNormalization;
    match path.to_str() {
        Some(s) => PathBuf::from(s.nfc().collect::<String>()),
        None => path.to_path_buf(),
    }
}

/// Новая презентация на теме `theme` (встроенной, 16:9) со слайдами `size`: макеты темы —
/// этого размера, как «Стандартные (4:3)» у Keynote.
fn sized_presentation(theme: Theme, size: Option<Size>) -> Presentation {
    let Some(size) = size.filter(|s| s.width > 0.0 && s.height > 0.0) else { return mk_themes::new_presentation(theme) };
    let mut presentation = mk_themes::new_presentation(mk_themes::theme_for_size(&theme, mk_themes::DEFAULT_SLIDE_SIZE, size));
    presentation.slide_size = size;
    presentation
}
