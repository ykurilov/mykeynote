use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

use mk_model::*;

use crate::DocId;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("документ {0} не открыт")]
    DocumentNotFound(DocId),
    #[error("нет слайда {0}")]
    SlideNotFound(SlideId),
    #[error("нет объекта {0}")]
    ObjectNotFound(ObjectId),
    #[error("в теме нет макета {0}")]
    LayoutNotFound(LayoutId),
    #[error("в документе нет медиафайла {0}")]
    MediaNotFound(MediaId),
    #[error("id {0} уже занят")]
    DuplicateId(String),
    #[error("индекс {index} вне диапазона 0..={max}")]
    InvalidIndex { index: u32, max: u32 },
    #[error("неверные данные: {0}")]
    Invalid(String),
    #[error("у документа ещё нет файла — укажите путь для сохранения")]
    NoPath,
    #[error("файл «{0}» уже существует — выберите другое имя")]
    FileExists(String),
    #[error("не удалось перенести файл: {0}")]
    Io(String),
    #[error("файл: {0}")]
    Format(#[from] mk_format::FormatError),
    #[error("запись в «{0}» не закончилась вовремя: диск не отвечает или macOS ждёт разрешения на доступ к нему — ответьте в системном окне. Запись закончится сама, когда диск ответит")]
    SaveStalled(String),
    #[error("прошлая запись этого документа ещё не закончилась (диск не отвечает или macOS ждёт разрешения на доступ к нему) — повторите позже")]
    SaveInProgress,
    #[error("операция отменена")]
    Cancelled,
}

impl CoreError {
    /// Короткий код для интерфейса и агентов.
    pub fn code(&self) -> &'static str {
        match self {
            CoreError::DocumentNotFound(_) => "documentNotFound",
            CoreError::SlideNotFound(_) => "slideNotFound",
            CoreError::ObjectNotFound(_) => "objectNotFound",
            CoreError::LayoutNotFound(_) => "layoutNotFound",
            CoreError::MediaNotFound(_) => "mediaNotFound",
            CoreError::DuplicateId(_) => "duplicateId",
            CoreError::InvalidIndex { .. } => "invalidIndex",
            CoreError::Invalid(_) => "invalid",
            CoreError::NoPath => "noPath",
            CoreError::FileExists(_) => "fileExists",
            CoreError::Io(_) => "io",
            CoreError::SaveStalled(_) => "saveStalled",
            CoreError::SaveInProgress => "saveInProgress",
            CoreError::Cancelled => "cancelled",
            CoreError::Format(mk_format::FormatError::PasswordRequired { .. }) => "passwordRequired",
            CoreError::Format(mk_format::FormatError::WrongPassword { .. }) => "wrongPassword",
            CoreError::Format(_) => "format",
        }
    }
}

/// В IPC и агентский пульт ошибка уходит как `{ code, message }`.
impl Serialize for CoreError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut st = s.serialize_struct("CoreError", 2)?;
        st.serialize_field("code", self.code())?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}
