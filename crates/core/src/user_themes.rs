//! Свои темы («Файл › Сохранить тему…»), как у Keynote: презентация целиком —
//! тема, макеты, слайды и картинки — становится темой. Тема лежит файлом
//! `<имя>.mykeytheme` (тот же формат, что `.mykey`) в папке тем программы и видна
//! в окне выбора тем разделом «Мои темы»; её же можно сохранить файлом куда угодно.
use std::path::{Path, PathBuf};

use mk_model::*;

use crate::CoreError;

/// Расширение файла темы.
pub const THEME_EXTENSION: &str = "mykeytheme";
/// Начало id своей темы: `user:<имя файла>`.
pub const USER_THEME_PREFIX: &str = "user:";

/// Своя тема в окне выбора тем.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct UserTheme {
    /// `user:<имя>` — так тема называется у агента и в окне выбора тем.
    pub id: String,
    pub name: String,
}

/// Папка своих тем по умолчанию.
pub fn default_themes_folder() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/cloud.kurilov.mykeynote/Themes"))
}

pub fn is_user_theme(id: &str) -> bool {
    id.starts_with(USER_THEME_PREFIX)
}

fn id_for(name: &str) -> String {
    format!("{USER_THEME_PREFIX}{name}")
}

/// Темы в папке по имени.
pub(crate) fn list(folder: &Path) -> Vec<UserTheme> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut out: Vec<UserTheme> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == THEME_EXTENSION))
        .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .map(|name| UserTheme { id: id_for(&name), name })
        .collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

fn file_of(folder: &Path, id: &str) -> Result<PathBuf, CoreError> {
    let name = id.strip_prefix(USER_THEME_PREFIX).filter(|n| !n.is_empty() && !n.contains(['/', '\\']) && *n != "." && *n != "..");
    let path = name.map(|n| folder.join(format!("{n}.{THEME_EXTENSION}"))).filter(|p| p.is_file());
    path.ok_or_else(|| CoreError::Invalid(format!("нет темы «{id}»")))
}

/// Документ темы: презентация, из которой сделана тема.
pub(crate) fn load(folder: &Path, id: &str) -> Result<Document, CoreError> {
    Ok(mk_format::load_from_path(&file_of(folder, id)?)?)
}

/// Документ, готовый стать темой `name`: id и имя темы — свои, вид окна — по умолчанию.
pub(crate) fn as_theme(document: &Document, name: &str) -> Document {
    let mut presentation = document.presentation.clone();
    let theme = std::sync::Arc::make_mut(&mut presentation.theme);
    theme.id = ThemeId::from(id_for(name).as_str());
    theme.name = name.to_string();
    // Сохранённая «Пользовательская тема» — обычная тема со своим именем, как у Keynote.
    theme.custom = false;
    presentation.view = ViewSettings::default();
    let referenced = Document { presentation: presentation.clone(), media: MediaLibrary::default() }.referenced_media();
    let mut media = MediaLibrary::default();
    for entry in document.media.iter().filter(|e| referenced.contains(&e.info.id)) {
        media.insert(entry.bytes.to_vec(), &entry.info.mime, entry.info.pixel_size);
    }
    Document { presentation, media }
}

/// Добавить тему в папку под свободным именем: «Имя», «Имя 2»…
pub(crate) fn add(folder: &Path, document: &Document, name: &str) -> Result<UserTheme, CoreError> {
    let base = clean_name(name);
    let free = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base} {n}") }).find(|n| !folder.join(format!("{n}.{THEME_EXTENSION}")).exists()).expect("свободное имя найдётся");
    std::fs::create_dir_all(folder).map_err(|e| CoreError::Io(e.to_string()))?;
    write(&as_theme(document, &free), &folder.join(format!("{free}.{THEME_EXTENSION}")))?;
    Ok(UserTheme { id: id_for(&free), name: free })
}

/// Записать документ темы в файл (без пароля: тема — образец для других презентаций).
pub(crate) fn write(theme: &Document, path: &Path) -> Result<(), CoreError> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|e| CoreError::Io(e.to_string()))?;
    }
    mk_format::save_to_path(theme, path).map_err(CoreError::from)
}

/// Имя темы без символов, которых не бывает в имени файла.
fn clean_name(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if matches!(c, '/' | '\\' | ':') { '-' } else { c }).collect();
    let trimmed = cleaned.trim().trim_start_matches('.').trim();
    if trimmed.is_empty() { "Моя тема".to_string() } else { trimmed.to_string() }
}

/// Название своей темы по пути её файла.
pub fn theme_name_of(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}
