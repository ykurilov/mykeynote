use serde::{Deserialize, Serialize};
use ts_rs::TS;

use mk_model::*;

use crate::Origin;

/// Открытый документ в рабочем пространстве.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(transparent)]
pub struct DocId(pub String);

impl From<&str> for DocId {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

impl std::fmt::Display for DocId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Что изменилось. Интерфейс перерисовывает только перечисленное.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChangeSummary {
    /// Название, размер слайда или тема (тогда перерисовать всё).
    pub document_changed: bool,
    /// Изменился порядок или набор слайдов.
    pub slide_order_changed: bool,
    /// Новые и изменённые слайды.
    pub changed_slides: Vec<SlideId>,
    pub removed_slides: Vec<SlideId>,
}

impl ChangeSummary {
    pub fn compute(before: &Presentation, after: &Presentation) -> Self {
        let document_changed = before.title != after.title
            || before.slide_size != after.slide_size
            || !std::sync::Arc::ptr_eq(&before.theme, &after.theme) && before.theme != after.theme;
        let ids = |p: &Presentation| p.slides.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
        let slide_order_changed = ids(before) != ids(after);
        let changed_slides = after
            .slides
            .iter()
            .filter(|s| match before.slides.iter().find(|b| b.id == s.id) {
                Some(b) => !std::sync::Arc::ptr_eq(b, s) && b != *s,
                None => true,
            })
            .map(|s| s.id.clone())
            .collect();
        let removed_slides = before.slides.iter().filter(|b| after.slide(&b.id).is_none()).map(|b| b.id.clone()).collect();
        Self { document_changed, slide_order_changed, changed_slides, removed_slides }
    }

    pub fn is_empty(&self) -> bool {
        !self.document_changed && !self.slide_order_changed && self.changed_slides.is_empty() && self.removed_slides.is_empty()
    }
}

/// Состояние истории для меню «Правка».
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryState {
    pub can_undo: bool,
    pub can_redo: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub undo_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub redo_label: Option<String>,
    /// Готовые подписи пунктов меню, как у Keynote: «Отменить вставку», без шагов — «Отменить».
    #[serde(default)]
    pub undo_title: String,
    #[serde(default)]
    pub redo_title: String,
}

/// Подписи шагов истории, сначала самые свежие.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct HistorySteps {
    pub undo: Vec<String>,
    pub redo: Vec<String>,
}

pub const UNDO: &str = "Отменить";
pub const REDO: &str = "Повторить";

/// Пункт меню «Отменить …» / «Повторить …» с названием шага со строчной буквы, как у Keynote.
/// Заглавная остаётся у сокращений («PDF»): там и вторая буква заглавная.
pub fn history_title(verb: &str, label: Option<&str>) -> String {
    let Some(label) = label.map(str::trim).filter(|l| !l.is_empty()) else { return verb.to_string() };
    let mut chars = label.chars();
    let first = chars.next().unwrap_or_default();
    let abbreviation = chars.next().is_some_and(char::is_uppercase);
    let name = if abbreviation { label.to_string() } else { first.to_lowercase().chain(label.chars().skip(1)).collect() };
    format!("{verb} {name}")
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DocumentChanged {
    pub doc: DocId,
    pub revision: u64,
    pub origin: Origin,
    pub change: ChangeSummary,
    pub history: HistoryState,
    pub dirty: bool,
}

/// Событие рабочего пространства. Рассылается всем подписчикам после
/// изменения, уже без блокировок: подписчик может сразу читать документ.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum WorkspaceEvent {
    DocumentChanged(DocumentChanged),
    DocumentOpened {
        doc: DocId,
        origin: Origin,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        path: Option<String>,
    },
    DocumentSaved { doc: DocId, origin: Origin, path: String },
    /// Файл документа переименован или перенесён (правки и «Изменено» не трогаются).
    DocumentMoved { doc: DocId, origin: Origin, path: String },
    DocumentClosed { doc: DocId },
    /// Добавлен медиафайл (картинку можно запрашивать).
    MediaAdded { doc: DocId, media: MediaInfo },
    /// Пароль поставлен, сменён или снят (действует со следующего сохранения).
    DocumentProtectionChanged { doc: DocId, protected: bool, dirty: bool },
    /// Тип файла сменён: один файл или пакет (действует со следующего сохранения).
    DocumentFileKindChanged { doc: DocId, package: bool, dirty: bool },
}

/// Краткие сведения об открытом документе.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSummary {
    pub id: DocId,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
    pub dirty: bool,
    /// Черновик «Без названия N» без данного имени: закрытие удаляет его файл.
    #[serde(default)]
    pub draft: bool,
    /// Черновик вернулся после «Сохранить и завершить» прошлого запуска.
    #[serde(default)]
    pub reopened: bool,
    /// Копия «Дублировать», которую ещё не правили: спросит при закрытии,
    /// но «Изменено» в заголовке нет, как у Keynote.
    #[serde(default)]
    pub untouched_copy: bool,
    /// Версия файла, открытая только для окна версий: своего окна у неё нет,
    /// в списке документов её не видно.
    #[serde(default)]
    pub preview: bool,
    /// Файл требует пароль для открытия.
    pub protected: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub password_hint: Option<String>,
    /// Файл — пакет (папка, которую Finder показывает одним файлом), а не один файл.
    #[serde(default)]
    pub package: bool,
    pub revision: u64,
    pub slide_count: u32,
    pub history: HistoryState,
}

impl DocumentSummary {
    /// Закрыть можно только после ответа человека: есть несохранённые правки
    /// или это тронутый (или вернувшийся после выхода) черновик — его файл
    /// при закрытии удалится, даже если правки в нём записаны. Нетронутый
    /// черновик закрывается молча.
    pub fn asks_on_close(&self) -> bool {
        self.dirty || (self.draft && (self.revision > 0 || self.reopened))
    }

    /// «— Изменено» в заголовке окна: как [`Self::asks_on_close`], кроме нетронутой копии.
    pub fn shows_edited(&self) -> bool {
        self.asks_on_close() && !self.untouched_copy
    }
}
