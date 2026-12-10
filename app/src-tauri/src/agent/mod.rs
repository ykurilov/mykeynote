//! Этап C — агентский пульт (MCP, команда в терминале, снимок слайда).
//!
//! Папка принадлежит этому этапу. Все команды Tauri этапа называются `agent_*`
//! и регистрируются в [`handler`]; запуск фоновых служб — в [`setup`].
//! Файлы вне своих папок этап не правит (см. docs/ARCHITECTURE.md).
//!
//! При запуске приложение открывает локальный сокет пульта
//! (`mk_agent::ipc::LiveServer`) над тем же `Workspace`, что и окно: правки
//! агента приходят в окно обычными событиями ядра, ⌘Z отменяет их.
//!
//! Сокет один на все копии приложения. Копия, которой он не достался,
//! говорит человеку окном, какая копия отвечает агентам, и подхватывает
//! сокет, как только та закроется.
mod play;

use std::io::ErrorKind;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tauri::{ipc::Invoke, AppHandle, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use mk_agent::ipc::{default_socket_path, AppIdentity, Handler, LiveServer, StartupMarker};
use mk_agent::{Console, ToolCall};

/// Метка «запускаюсь» для агента: ставится в начале `run`, убирается, когда пульт открыт или не открылся.
static STARTING: Mutex<Option<StartupMarker>> = Mutex::new(None);

/// Самое начало запуска: агент, пришедший сейчас, подождёт пульт.
pub fn mark_starting() {
    if let (Ok(marker), Ok(mut slot)) = (StartupMarker::create(&default_socket_path()), STARTING.lock()) {
        *slot = Some(marker);
    }
}

fn starting_done() {
    if let Ok(mut slot) = STARTING.lock() {
        slot.take();
    }
}

use crate::AppState;

/// Сервер пульта живёт, пока живёт приложение.
struct AgentServer {
    server: Mutex<Option<LiveServer>>,
    error: Mutex<Option<String>>,
}

pub fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![agent_available, agent_status]
}

pub fn setup<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let state = app.state::<AppState>();
    // Показ по просьбе агента — через те же окна, что и из меню.
    let console = Arc::new(
        Console::new(state.workspace.clone(), state.fonts.clone()).with_player(Arc::new(play::AppPlayer::new(app)))
            .with_toolbar(Arc::new(crate::windows::toolbar_setup::AppToolbar::new(app)))
            .with_recent(Arc::new(crate::recent::AppRecent::new(app)))
            .with_preferences(Arc::new(crate::windows::slideshow_prefs::AppPreferences::new(app)))
            .with_movie_frames(Arc::new(crate::show::movie_frames::AppMovieFrames::new(app))),
    );
    let handler: Handler = Arc::new(move |call: &ToolCall| Console::call(&console, call));
    let me = AppIdentity::current(&app.package_info().version.to_string());
    let socket = default_socket_path();
    let started = LiveServer::start_with_identity(handler.clone(), &socket, me.clone());
    starting_done();
    let (server, error) = match started {
        Ok(s) => (Some(s), None),
        // Сокет держит другая копия: сказать человеку и ждать, пока она закроется.
        Err(e) if e.kind() == ErrorKind::AddrInUse => {
            eprintln!("MyKeynote: пульт агента у другой копии: {e}");
            if let Some(owner) = LiveServer::socket_owner(&socket) {
                tell_agents_use_other_copy(app, owner.as_ref());
            }
            take_over_when_free(app.clone(), handler, socket, me);
            (None, Some(e.to_string()))
        }
        // Не мешаем работать окну: агент просто не увидит это приложение.
        Err(e) => {
            eprintln!("MyKeynote: пульт агента не запущен: {e}");
            (None, Some(e.to_string()))
        }
    };
    app.manage(AgentServer { server: Mutex::new(server), error: Mutex::new(error) });
    Ok(())
}

/// Окно: агенты работают с другой копией MyKeynote. Путь короткий —
/// имя приложения, без папок.
fn tell_agents_use_other_copy<R: Runtime>(app: &AppHandle<R>, owner: Option<&AppIdentity>) {
    let place = match owner {
        Some(o) => {
            let name = std::path::Path::new(&o.app).file_name().map_or_else(|| o.app.clone(), |n| n.to_string_lossy().into_owned());
            format!("Агенты сейчас работают с копией «{name}» {} (процесс {}).", o.version, o.pid)
        }
        None => "Агенты сейчас работают с другой, более старой копией MyKeynote.".to_string(),
    };
    let text = format!("{place} Правки агентов видны только в её окнах. Закройте ту копию — эта сразу начнёт отвечать агентам.");
    // Листом на окне этой копии: без окна macOS показывает сообщение своей
    // службой, и оно остаётся на экране после выхода из программы.
    let app = app.clone();
    let _ = std::thread::Builder::new().name("mykeynote-agent-warning".into()).spawn(move || {
        for _ in 0..300 {
            if let Some(window) = app.webview_windows().into_values().find(|w| w.is_visible().unwrap_or(false)) {
                app.dialog()
                    .message(text)
                    .title("Уже запущена другая копия MyKeynote.")
                    .kind(MessageDialogKind::Warning)
                    .buttons(MessageDialogButtons::OkCustom("OK".into()))
                    .parent(&window)
                    .show(|_| {});
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    });
}

/// Другая копия закрылась — открыть пульт здесь.
fn take_over_when_free<R: Runtime>(app: AppHandle<R>, handler: Handler, socket: std::path::PathBuf, me: AppIdentity) {
    let _ = std::thread::Builder::new().name("mykeynote-agent-wait".into()).spawn(move || loop {
        std::thread::sleep(Duration::from_secs(2));
        match LiveServer::start_with_identity(handler.clone(), &socket, me.clone()) {
            Ok(server) => {
                let state = app.state::<AgentServer>();
                if let Ok(mut slot) = state.server.lock() {
                    *slot = Some(server);
                }
                if let Ok(mut error) = state.error.lock() {
                    *error = None;
                }
                return;
            }
            Err(e) if e.kind() == ErrorKind::AddrInUse => continue,
            Err(e) => {
                eprintln!("MyKeynote: пульт агента не запущен: {e}");
                return;
            }
        }
    });
}

/// Готов ли этап. Окно может прятать его пункты, пока этап не сделан.
#[tauri::command]
fn agent_available() -> bool {
    true
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentStatus {
    /// Путь к сокету, если пульт слушает.
    socket: Option<String>,
    error: Option<String>,
}

#[tauri::command]
fn agent_status(state: tauri::State<'_, AgentServer>) -> AgentStatus {
    let socket = state.server.lock().ok().and_then(|s| s.as_ref().map(|s| s.path().display().to_string()));
    let error = state.error.lock().ok().and_then(|e| e.clone());
    AgentStatus { socket, error }
}
