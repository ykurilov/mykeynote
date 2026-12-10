//! Пароль на файл, как в Keynote.
//!
//! * Открытие защищённого файла: сначала пароль из связки ключей macOS
//!   (служба `MyKeynote`, учётная запись — `keychain_id` из заголовка файла),
//!   иначе маленькое окно «Ввод пароля» (`index.html?view=password`).
//!   Неверный пароль — системное предупреждение «Этот пароль неправильный.»,
//!   со второй попытки в нём подсказка.
//! * Задать, сменить, снять — `password_set`; пароль действует со следующего
//!   сохранения (ядро помечает документ изменённым).
//! * PDF защищённой презентации получает её пароль (`password_protect_pdf`).
//!
//! Пароль не пишется в журналы: ошибки ядра его не содержат.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use tauri::menu::MenuItemKind;
use tauri::{ipc::Invoke, AppHandle, Manager, Runtime, WebviewUrl, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use mk_core::{CoreError, DocId, Origin};
use zeroize::Zeroizing;

use crate::state::AppState;

const KEYCHAIN_SERVICE: &str = "MyKeynote";
pub const PROMPT_PREFIX: &str = "password-";
/// Пункт меню «Файл → Задать пароль…» / «Сменить пароль…».
pub const MENU_ITEM: &str = "file.password";
/// Внешний размер окна «Ввод пароля», по замеру Keynote 14.5 (458×206 пунктов,
/// вмещает заголовок в две строки с именем файла и расширением).
const PROMPT_SIZE: (f64, f64) = (458.0, 206.0);

static PROMPT_SEQ: AtomicU32 = AtomicU32::new(0);

pub fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![password_open_file, password_submit, password_cancel, password_set, password_protect_pdf, password_menu_state]
}

/// Открыть файл: обычный — сразу; защищённый — паролем из связки ключей или
/// через окно «Ввод пароля» (тогда `None`: документ откроется после ввода).
pub fn open_file<R: Runtime>(app: &AppHandle<R>, path: &Path) -> Result<Option<DocId>, CoreError> {
    let ws = app.state::<AppState>().workspace.clone();
    match ws.open_file(path, Origin::User) {
        Ok(doc) => return Ok(Some(doc)),
        Err(e) if e.code() == "passwordRequired" => {}
        Err(e) => return Err(e),
    }
    let info = mk_format::inspect_path(path).map_err(CoreError::from)?;
    if let Some(saved) = info.keychain_id.as_deref().and_then(keychain::get).map(Zeroizing::new) {
        if let Ok(doc) = ws.open_file_with_password(path, Some(&saved), Origin::User) {
            return Ok(Some(doc));
        }
    }
    show_prompt(app, path).map_err(|e| CoreError::Invalid(e.to_string()))?;
    Ok(None)
}

/// Открыть Keynote `.key`: обычный — сразу; защищённый — паролем из связки ключей
/// или через окно «Ввод пароля» (тогда `None`: документ откроется после ввода).
pub fn open_keynote<R: Runtime>(app: &AppHandle<R>, path: &Path) -> Result<Option<crate::show::ImportResult>, String> {
    let ws = app.state::<AppState>().workspace.clone();
    let path_str = path.to_string_lossy();
    if let Some(id) = mk_interop::keynote_keychain_id(path) {
        if let Some(saved) = keychain::get(&id).map(Zeroizing::new) {
            match crate::show::import_keynote_file_with_password(&ws, &path_str, Some(&saved)) {
                Ok(imported) => return Ok(Some(imported)),
                Err(mk_interop::InteropError::WrongPassword { .. }) => keychain::delete(&id),
                Err(e) => return Err(e.to_string()),
            }
        }
        show_prompt(app, path).map_err(|e| format!("Не удалось открыть окно ввода пароля: {e}"))?;
        return Ok(None);
    }
    match crate::show::import_keynote_file_with_password(&ws, &path_str, None) {
        Ok(imported) => Ok(Some(imported)),
        Err(mk_interop::InteropError::PasswordRequired { .. }) => {
            show_prompt(app, path).map_err(|e| format!("Не удалось открыть окно ввода пароля: {e}"))?;
            Ok(None)
        }
        Err(e) => Err(e.to_string()),
    }
}

/// Чтение файла, связка ключей и окно пароля — не на главной нити: она не ждёт диск.
#[tauri::command]
async fn password_open_file<R: Runtime>(app: AppHandle<R>, path: String) -> Result<Option<DocId>, CoreError> {
    tauri::async_runtime::spawn_blocking(move || open_file(&app, Path::new(&path))).await.map_err(|e| CoreError::Io(e.to_string()))?
}

fn prompt_file_name(path: &Path) -> String {
    path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn show_prompt<R: Runtime>(app: &AppHandle<R>, path: &Path) -> tauri::Result<()> {
    let name = prompt_file_name(path);
    let label = format!("{PROMPT_PREFIX}{}", PROMPT_SEQ.fetch_add(1, Ordering::SeqCst));
    let url = format!("index.html?view=password&path={}&name={}", encode(&path.to_string_lossy()), encode(&name));
    allow_prompt_dragging(app);
    let builder = crate::windows::separate_window(app, &label, WebviewUrl::App(url.into()))
        .title("Ввод пароля")
        .inner_size(PROMPT_SIZE.0, PROMPT_SIZE.1)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .center();
    // Заголовок рисует страница: системный в таком окне прижат влево, у Keynote — по центру.
    #[cfg(target_os = "macos")]
    let builder = builder.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
    let window = builder.build()?;
    hide_window_buttons(&window);
    let _ = window.set_focus();
    Ok(())
}

/// Окно «Ввод пароля» перетаскивается за свой заголовок. Право выдаётся
/// в работе приложения, общий файл прав окон не меняется.
fn allow_prompt_dragging<R: Runtime>(app: &AppHandle<R>) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let capability = tauri::ipc::CapabilityBuilder::new("password-prompt")
            .window(format!("{PROMPT_PREFIX}*"))
            .permission("core:window:allow-start-dragging");
        if let Err(e) = app.add_capability(capability) {
            eprintln!("окно пароля: право перетаскивания не выдано: {e}");
        }
    });
}

/// У окна «Ввод пароля» в Keynote нет кнопок «закрыть, свернуть, развернуть».
fn hide_window_buttons<R: Runtime>(w: &WebviewWindow<R>) {
    #[cfg(target_os = "macos")]
    {
        let Ok(ptr) = w.ns_window() else { return };
        let ptr = ptr as usize;
        let _ = w.run_on_main_thread(crate::appkit_guard::guarded("password/mod::hide_window_buttons", move || {
            // SAFETY: указатель на живое NSWindow, вызов на главном потоке;
            // -[NSWindow standardWindowButton:] возвращает NSButton или nil.
            unsafe {
                let ns = &*(ptr as *const objc2::runtime::AnyObject);
                for kind in 0usize..3 {
                    let button: *mut objc2::runtime::AnyObject = objc2::msg_send![ns, standardWindowButton: kind];
                    if let Some(button) = button.as_ref() {
                        let _: () = objc2::msg_send![button, setHidden: objc2::runtime::Bool::YES];
                    }
                }
            }
        }));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = w;
}

/// Пароль из окна «Ввод пароля». Неверный — предупреждение и ошибка
/// (окно выделяет поле для новой попытки); верный — документ открыт, окно закрыто.
#[tauri::command]
async fn password_submit<R: Runtime>(app: AppHandle<R>, window: WebviewWindow<R>, path: String, password: String, remember: bool, attempt: u32) -> Result<DocId, CoreError> {
    let password = Zeroizing::new(password);
    let ws = app.state::<AppState>().workspace.clone();
    let path_buf = PathBuf::from(&path);
    if path_buf.extension().is_some_and(|e| e.eq_ignore_ascii_case("key")) {
        let ws_bg = ws.clone();
        let path_bg = path.clone();
        let pwd_bg = Zeroizing::new(password.as_str().to_owned());
        let res = tauri::async_runtime::spawn_blocking(move || {
            crate::show::import_keynote_file_with_password(&ws_bg, &path_bg, Some(&pwd_bg))
        })
        .await
        .map_err(|e| CoreError::Io(e.to_string()))?;
        return match res {
            Ok(imported) => {
                if remember {
                    if let Some(id) = mk_interop::keynote_keychain_id(&path_buf) {
                        keychain::set(&id, &password);
                    }
                }
                let _ = window.destroy();
                crate::windows::focus(&app, &imported.doc);
                if !imported.report.skipped.is_empty() {
                    let app_r = app.clone();
                    let report = imported.report;
                    std::thread::spawn(move || crate::windows::show_import_report(&app_r, "Импорт Keynote", &report));
                }
                Ok(imported.doc)
            }
            Err(mk_interop::InteropError::WrongPassword { hint }) => {
                app.dialog()
                    .message(wrong_password_detail(attempt, hint.as_deref()))
                    .title("Этот пароль неправильный.")
                    .kind(MessageDialogKind::Error)
                    .buttons(MessageDialogButtons::OkCustom("OK".into()))
                    .parent(&window)
                    .blocking_show();
                Err(CoreError::Format(mk_format::FormatError::WrongPassword { hint }))
            }
            Err(e) => Err(CoreError::Invalid(e.to_string())),
        };
    }
    let path = path_buf;
    match ws.open_file_with_password(&path, Some(&password), Origin::User) {
        Ok(doc) => {
            if let Some(p) = ws.protection(&doc)? {
                if remember {
                    keychain::set(&p.keychain_id, &password);
                }
            }
            let _ = window.destroy();
            crate::windows::focus(&app, &doc);
            Ok(doc)
        }
        Err(e) => {
            if let CoreError::Format(mk_format::FormatError::WrongPassword { hint }) = &e {
                app.dialog()
                    .message(wrong_password_detail(attempt, hint.as_deref()))
                    .title("Этот пароль неправильный.")
                    // «Критичный» вид даёт жёлтый треугольник, как у Keynote; «предупреждение» — значок приложения.
                    .kind(MessageDialogKind::Error)
                    .buttons(MessageDialogButtons::OkCustom("OK".into()))
                    // Листом на окне «Ввод пароля», как в Keynote.
                    .parent(&window)
                    .blocking_show();
            }
            Err(e)
        }
    }
}

/// Вторая строка предупреждения: как в Keynote 14.5, подсказка — с третьей неудачи.
fn wrong_password_detail(attempt: u32, hint: Option<&str>) -> String {
    match hint.filter(|h| !h.trim().is_empty()) {
        Some(h) if attempt >= 3 => format!("Подсказка: {h}"),
        _ => "Повторите попытку.".into(),
    }
}

#[tauri::command]
fn password_cancel<R: Runtime>(window: WebviewWindow<R>) {
    if window.label().starts_with(PROMPT_PREFIX) {
        let _ = window.destroy();
    }
}

/// Задать, сменить (`current` — нынешний пароль) или снять (`password = None`).
/// Связка ключей: «Запомнить» записывает пароль, иначе запись удаляется.
#[tauri::command]
fn password_set<R: Runtime>(app: AppHandle<R>, doc: DocId, current: Option<String>, password: Option<String>, hint: Option<String>, remember: bool) -> Result<(), CoreError> {
    let ws = app.state::<AppState>().workspace.clone();
    let before = ws.protection(&doc)?;
    ws.set_password(&doc, current.as_deref(), password.as_deref().map(|p| (p, hint)), Origin::User)?;
    match ws.protection(&doc)? {
        Some(p) if remember => keychain::set(&p.keychain_id, p.password()),
        Some(p) => keychain::delete(&p.keychain_id),
        None => {
            if let Some(b) = before {
                keychain::delete(&b.keychain_id);
            }
        }
    }
    let _ = set_menu_label(&app, ws.protection(&doc)?.is_some());
    Ok(())
}

/// PDF уже записан экспортом; у защищённой презентации — зашифровать его её паролем.
/// Возвращает, был ли поставлен пароль.
#[tauri::command]
async fn password_protect_pdf<R: Runtime>(app: AppHandle<R>, doc: DocId, path: String) -> Result<bool, CoreError> {
    let Some(protection) = app.state::<AppState>().workspace.protection(&doc)? else { return Ok(false) };
    let io = |e: std::io::Error| CoreError::Invalid(format!("PDF {path}: {e}"));
    let plain = std::fs::read(&path).map_err(io)?;
    let sealed = mk_interop::protect_pdf(&plain, protection.password()).map_err(|e| CoreError::Invalid(e.to_string()))?;
    std::fs::write(&path, sealed).map_err(io)?;
    Ok(true)
}

/// Подпись пункта меню по документу в фокусе: «Задать пароль…» или «Сменить пароль…».
#[tauri::command]
fn password_menu_state<R: Runtime>(app: AppHandle<R>, protected: bool) {
    let _ = set_menu_label(&app, protected);
}

fn set_menu_label<R: Runtime>(app: &AppHandle<R>, protected: bool) -> tauri::Result<()> {
    let Some(menu) = app.menu() else { return Ok(()) };
    for item in menu.items()? {
        if let MenuItemKind::Submenu(sub) = item {
            if let Some(MenuItemKind::MenuItem(i)) = sub.get(MENU_ITEM) {
                i.set_text(if protected { "Сменить пароль…" } else { "Задать пароль…" })?;
            }
        }
    }
    Ok(())
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Связка ключей macOS. Сбой связки не мешает работе: пароль просто спросят.
mod keychain {
    use super::KEYCHAIN_SERVICE;

    pub fn get(id: &str) -> Option<String> {
        keyring::Entry::new(KEYCHAIN_SERVICE, id).ok()?.get_password().ok()
    }

    pub fn set(id: &str, password: &str) {
        // В журнал — только текст ошибки связки ключей, без пароля.
        if let Err(e) = keyring::Entry::new(KEYCHAIN_SERVICE, id).and_then(|entry| entry.set_password(password)) {
            eprintln!("связка ключей: пароль не сохранён: {e}");
        }
    }

    pub fn delete(id: &str) {
        if let Ok(entry) = keyring::Entry::new(KEYCHAIN_SERVICE, id) {
            let _ = entry.delete_credential();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{prompt_file_name, wrong_password_detail};

    #[test]
    fn hint_appears_from_third_wrong_attempt() {
        assert_eq!(wrong_password_detail(1, Some("цифры")), "Повторите попытку.");
        assert_eq!(wrong_password_detail(2, Some("цифры")), "Повторите попытку.");
        assert_eq!(wrong_password_detail(3, Some("цифры")), "Подсказка: цифры");
        assert_eq!(wrong_password_detail(3, None), "Повторите попытку.");
        assert_eq!(wrong_password_detail(3, Some("  ")), "Повторите попытку.");
    }

    #[test]
    fn prompt_name_includes_extension_like_keynote() {
        assert_eq!(prompt_file_name(Path::new("/tmp/pwd_test.key")), "pwd_test.key");
        assert_eq!(prompt_file_name(Path::new("/tmp/Отчёт.mykey")), "Отчёт.mykey");
    }
}
