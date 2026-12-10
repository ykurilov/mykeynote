//! Окно MyKeynote. Ядро (`mk-core`) — единственный источник правды; здесь
//! только мост к окну: команды Tauri, события, меню, протокол картинок.
//!
//! Команды разных этапов не пересекаются по файлам: имя команды начинается
//! с префикса этапа, а [`route`] отдаёт её обработчику этого этапа.
//! * без префикса этапа (`doc_*`, `render_*`, `fonts_*`) — этап 0, `core_commands.rs`;
//! * `editor_*` — этап A, папка `editor/`;
//! * `show_*` — этап B, папка `show/`;
//! * `agent_*` — этап C, папка `agent/`;
//! * `window_*` — окна редактора, папка `windows/`;
//! * `password_*` — пароль на файл, папка `password/`.

mod agent;
mod appkit_guard;
mod core_commands;
mod desktop_picture;
mod editor;
mod media_protocol;
mod menu;
#[cfg(target_os = "macos")]
mod menu_look;
mod password;
mod recent;
mod show;
mod spelling;
mod state;
mod windows;

use tauri::{Emitter, Manager};

pub use state::AppState;

/// Имя события Tauri, в котором окно получает [`mk_core::WorkspaceEvent`].
pub const WORKSPACE_EVENT: &str = "workspace-event";

pub fn run() {
    agent::mark_starting();
    let core = core_commands::handler();
    let editor = editor::handler();
    let show = show::handler();
    let agent = agent::handler();
    let windows = windows::handler();
    let password = password::handler();
    appkit_guard::install();
    mk_core::adopt_system_locale();
    spelling::enable_continuous_spell_checking();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::with_file_log())
        .register_uri_scheme_protocol(media_protocol::SCHEME, media_protocol::handle)
        .invoke_handler(move |invoke| {
            let name = invoke.message.command().to_string();
            // Команды без async идут на главной нити: исключение AppKit в них
            // ловим, а вызов в окне получает ошибку вместо вечного ожидания.
            let resolver = invoke.resolver.clone();
            appkit_guard::catch(&name, || match route(&name) {
                Stage::Editor => editor(invoke),
                Stage::Show => show(invoke),
                Stage::Agent => agent(invoke),
                Stage::Window => windows(invoke),
                Stage::Password => password(invoke),
                Stage::Core => core(invoke),
            })
            .unwrap_or_else(|| {
                resolver.reject(format!("{name}: исключение macOS, подробности в журнале {}", appkit_guard::log_place()));
                true
            })
        })
        .setup(|app| {
            let handle = app.handle().clone();
            let state = app.state::<AppState>();
            // События ядра → окно. Слушатель вызывается уже без блокировок документа.
            state.workspace.subscribe(move |event| {
                let _ = handle.emit(WORKSPACE_EVENT, event);
            });
            menu::install(app.handle())?;
            recent::setup(app.handle());
            editor::setup(app.handle())?;
            show::setup(app.handle())?;
            agent::setup(app.handle())?;
            windows::setup(app.handle())?;
            {
                // Пришли котировки АКЦИЯ — окна перерисовывают таблицы с формулами.
                let app = app.handle().clone();
                mk_core::start_quote_loading(move || {
                    let _ = tauri::Emitter::emit(&app, "formula-data", ());
                });
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("не удалось запустить MyKeynote")
        .run(|app, event| {
            let _ = appkit_guard::catch("событие программы", || windows::on_run_event(app, &event));
        });
}

#[derive(Debug, PartialEq, Eq)]
enum Stage {
    Core,
    Editor,
    Show,
    Agent,
    Window,
    Password,
}

fn route(command: &str) -> Stage {
    if command.starts_with("editor_") {
        Stage::Editor
    } else if command.starts_with("show_") {
        Stage::Show
    } else if command.starts_with("agent_") {
        Stage::Agent
    } else if command.starts_with("window_") {
        Stage::Window
    } else if command.starts_with("password_") {
        Stage::Password
    } else {
        Stage::Core
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_routed_by_stage_prefix() {
        assert_eq!(route("doc_execute"), Stage::Core);
        assert_eq!(route("editor_align"), Stage::Editor);
        assert_eq!(route("show_start"), Stage::Show);
        assert_eq!(route("agent_status"), Stage::Agent);
        assert_eq!(route("window_focus_doc"), Stage::Window);
        assert_eq!(route("password_submit"), Stage::Password);
    }
}
