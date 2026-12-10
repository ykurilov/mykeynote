//! Вызов инструмента и его ответ. Тот же JSON идёт по сокету к приложению,
//! а `Content` совпадает с содержимым ответа MCP.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolCall {
    pub tool: String,
    #[serde(default)]
    pub args: Value,
    /// Папка, от которой считаются относительные пути (папка агента, а не приложения).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<PathBuf>,
}

impl ToolCall {
    pub fn new(tool: &str, args: Value) -> Self {
        Self { tool: tool.to_string(), args, cwd: None }
    }

    pub fn with_cwd(mut self, cwd: &Path) -> Self {
        self.cwd = Some(cwd.to_path_buf());
        self
    }

    /// Путь из аргумента относительно папки вызова.
    pub(crate) fn resolve(&self, path: &str) -> PathBuf {
        let p = PathBuf::from(expand_home(path));
        if p.is_absolute() {
            return p;
        }
        match &self.cwd {
            Some(cwd) => cwd.join(p),
            None => std::env::current_dir().map(|d| d.join(&p)).unwrap_or(p),
        }
    }
}

fn expand_home(path: &str) -> String {
    match (path.strip_prefix("~/"), std::env::var("HOME")) {
        (Some(rest), Ok(home)) => format!("{home}/{rest}"),
        _ => path.to_string(),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Content {
    Text { text: String },
    /// Картинка в base64.
    Image { data: String, mime_type: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolOutput {
    pub content: Vec<Content>,
    pub is_error: bool,
}

impl ToolOutput {
    pub fn text_only(text: impl Into<String>) -> Self {
        Self { content: vec![Content::Text { text: text.into() }], is_error: false }
    }

    pub fn error(err: AgentError) -> Self {
        Self { content: vec![Content::Text { text: format!("Error: {}", err.0) }], is_error: true }
    }

    /// Весь текст ответа.
    pub fn text(&self) -> String {
        self.content
            .iter()
            .filter_map(|c| match c {
                Content::Text { text } => Some(text.as_str()),
                Content::Image { .. } => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Ошибка для агента: что не так и как исправить, одним текстом.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentError(pub String);

impl AgentError {
    pub fn new(msg: impl Into<String>) -> Self {
        Self(msg.into())
    }

    /// Уточнить, где случилась ошибка: `ops[2] (addShape): …`.
    pub fn context(self, prefix: impl std::fmt::Display) -> Self {
        Self(format!("{prefix}: {}", self.0))
    }
}

impl std::fmt::Display for AgentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<mk_core::CoreError> for AgentError {
    fn from(e: mk_core::CoreError) -> Self {
        use mk_core::CoreError as E;
        Self(match e {
            E::DocumentNotFound(d) => format!("presentation {d} is not open; call list_documents"),
            E::SlideNotFound(s) => format!("no slide {s}; call read to see slide ids"),
            E::ObjectNotFound(o) => format!("no object {o}; call read to see object ids"),
            E::LayoutNotFound(l) => format!("no layout {l} in the theme"),
            E::MediaNotFound(m) => format!("image {m} is not in the document; add images with addImage {{path}}"),
            E::DuplicateId(id) => format!("id {id} is already used"),
            E::InvalidIndex { index, max } => format!("position {} is out of range 1..={}", index + 1, max + 1),
            E::Invalid(msg) => format!("invalid data: {msg}"),
            E::NoPath => "this presentation has no file yet: pass path, e.g. \"deck.mykey\"".into(),
            E::FileExists(path) => format!("{path} already exists: choose another name"),
            E::Io(msg) => format!("could not move the file: {msg}"),
            E::Format(f) => format!("file error: {f}"),
            E::SaveStalled(path) => format!("writing {path} did not finish in time: the disk is not responding or macOS is waiting for the user to allow access to it in a system dialog. Ask the user to answer that dialog; the save finishes by itself once the disk responds, then call list_documents to check"),
            E::SaveInProgress => "the previous save of this presentation has not finished yet (the disk is not responding or macOS is waiting for permission to access it); try again later".into(),
            E::Cancelled => "operation cancelled".into(),
        })
    }
}

pub type AResult<T> = Result<T, AgentError>;
