use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, thiserror::Error)]
pub enum InteropError {
    /// Файл повреждён или неподдерживаемого формата.
    #[error("файл повреждён или неподдерживаемого формата: {0}")]
    BadFile(String),
    /// Файл защищён паролем, а пароль не передан.
    #[error("файл защищён паролем")]
    PasswordRequired { hint: Option<String> },
    /// Переданный пароль не подходит к защищённому файлу.
    #[error("неверный пароль")]
    WrongPassword { hint: Option<String> },
    #[error("не удалось записать файл: {0}")]
    Write(String),
    /// Действие с картинкой здесь невозможно; текст — готовое сообщение для человека.
    #[error("{0}")]
    Refused(String),
}

/// Что при импорте не перенеслось. Показывается пользователю после импорта.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub slide_count: u32,
    /// Понятные человеку строки: «Слайд 3: диаграмма SmartArt не перенесена».
    pub skipped: Vec<String>,
}

/// Что при экспорте в PowerPoint передано упрощённо, — окно «Предупреждения», как у Keynote.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExportReport {
    /// Понятные человеку строки: «Слайд 2: Конец линии «Квадрат» в PowerPoint заменён на «Ромб».».
    pub warnings: Vec<String>,
}
