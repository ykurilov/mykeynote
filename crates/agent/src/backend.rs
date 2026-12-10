//! Куда идут вызовы: в запущенное приложение или в документы без окна.
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::ipc::{describe_copy, process_alive, running_app_process, starting_app, AppIdentity, APP_PROCESS, CallFailure, LiveClient, REPLY_TIMEOUT};
use crate::output::{AgentError, Content, ToolCall, ToolOutput};
use crate::Console;

pub trait Backend {
    fn call(&mut self, call: ToolCall) -> ToolOutput;
}

/// Приложение открыто → вызовы идут в его окно; закрыто → в свой `Console`
/// (режим файлов). Решается на каждый вызов: агент может открыть
/// приложение посреди работы. Если в своём `Console` уже открыт документ,
/// работа продолжается с ним, чтобы не терять несохранённое.
///
/// Связь с приложением оборвалась посреди работы — агент узнаёт об этом
/// ошибкой, а не молча переезжает в режим файлов. Повторяются только вызовы,
/// которые ничего не меняют: правку повторять нельзя, она могла уже пройти.
///
/// Агент всегда знает, какая копия приложения отвечает: её называют
/// `list_documents`, ошибки связи и первый ответ после переезда на другую
/// копию. Приложение ещё запускается (метка запуска живого процесса) —
/// подключение ждёт пульт до [`STARTUP_WAIT`], а не уходит сразу в режим файлов.
pub struct AutoBackend {
    socket: PathBuf,
    local: Console,
    live: Option<LiveClient>,
    reply_timeout: Duration,
    startup_wait: Duration,
    /// Запуск какого процесса уже ждали: второй раз не ждём.
    waited_for: Option<u32>,
    /// Почему режим файлов, если приложение запускается, но пульт не открыло.
    still_starting: Option<String>,
    /// С какой копией говорили последней (`Some(None)` — старая, без адреса).
    copy: Option<Option<AppIdentity>>,
    /// Подключились к другой копии — сказать в следующем ответе.
    announce: bool,
    /// Имя процесса приложения (тесты подставляют своё).
    app_process: String,
}

/// Сколько ждать пульт приложения, которое ещё запускается.
pub const STARTUP_WAIT: Duration = Duration::from_secs(15);

pub(crate) const FILE_MODE_NOTE: &str = "mode: file mode (the MyKeynote app is not running; changes stay in memory until save_document; start the app to see edits live)";

fn live_note(copy: Option<&AppIdentity>) -> String {
    format!("mode: live, answering: {} (edits show in its window; the user can undo them with Cmd+Z)", describe_copy(copy))
}

fn lost_note(copy: Option<&AppIdentity>) -> String {
    format!("lost connection to {} (it was closed, restarted or crashed); unsaved changes in its window may be gone", describe_copy(copy))
}

/// Вызовы, которые ничего не меняют: их можно повторить.
fn is_read_only(tool: &str) -> bool {
    matches!(tool, "list_documents" | "read" | "find" | "snapshot" | "fonts" | "shapes" | "help")
}

impl AutoBackend {
    pub fn new(socket: PathBuf, local: Console) -> Self {
        Self { socket, local, live: None, reply_timeout: REPLY_TIMEOUT, startup_wait: STARTUP_WAIT, waited_for: None, still_starting: None, copy: None, announce: false, app_process: APP_PROCESS.to_string() }
    }

    /// Сколько ждать пульт запускающегося приложения (тесты).
    pub fn set_startup_wait(&mut self, wait: Duration) {
        self.startup_wait = wait;
    }

    /// Имя процесса приложения, запуск которого ждать (тесты).
    pub fn set_app_process(&mut self, name: &str) {
        self.app_process = name.to_string();
    }

    /// Строка режима файлов: почему приложение не отвечает.
    pub fn file_mode_note(&self) -> String {
        match &self.still_starting {
            Some(why) => format!("mode: file mode ({why}; changes stay in memory until save_document)"),
            None => FILE_MODE_NOTE.to_string(),
        }
    }

    /// Почему вызов нельзя отправить в приложение (для ошибок терминала).
    pub fn offline_reason(&self) -> String {
        self.still_starting.clone().unwrap_or_else(|| "the MyKeynote app is not running".to_string())
    }

    fn connect(&mut self) -> bool {
        let Ok(mut client) = LiveClient::connect_within(&self.socket, self.reply_timeout.min(Duration::from_secs(5))) else { return false };
        client.set_reply_timeout(self.reply_timeout);
        let who = client.identity().cloned();
        if self.copy.as_ref().is_some_and(|prev| *prev != who) {
            self.announce = true;
        }
        self.copy = Some(who);
        self.live = Some(client);
        self.still_starting = None;
        true
    }

    /// Приложение запускается (метка запуска или процесс без сокета): ждём
    /// его пульт, один раз на процесс. Процесс без метки — запуск ещё стоит
    /// на проверке macOS до `main`; метка появилась и пропала — пульт открыт
    /// или не открылся, ждать дальше нечего.
    fn wait_for_starting_app(&mut self) {
        let Some(mut pid) = self.starting_app_pid() else { return };
        if self.waited_for == Some(pid) {
            return;
        }
        self.waited_for = Some(pid);
        let deadline = Instant::now() + self.startup_wait;
        let mut marked = starting_app(&self.socket) == Some(pid);
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100).min(self.startup_wait));
            if self.connect() {
                return;
            }
            if !process_alive(pid) {
                // Умерла не та копия, которую ждут: рядом может запускаться другая
                // (только что запущенных процессов с этим именем бывает несколько).
                match self.starting_app_pid().filter(|&p| p != pid) {
                    Some(next) => {
                        pid = next;
                        self.waited_for = Some(pid);
                        marked = starting_app(&self.socket) == Some(pid);
                        continue;
                    }
                    None => {
                        self.connect();
                        return;
                    }
                }
            }
            let marked_now = starting_app(&self.socket) == Some(pid);
            if marked && !marked_now {
                self.connect();
                return;
            }
            marked |= marked_now;
        }
        self.still_starting = Some(format!("MyKeynote (pid {pid}) is still starting and did not open its agent link in {}s", self.startup_wait.as_secs_f32()));
    }

    /// Запускающаяся копия: по метке запуска, иначе только что запущенный процесс приложения.
    fn starting_app_pid(&self) -> Option<u32> {
        starting_app(&self.socket).or_else(|| running_app_process(&self.app_process))
    }

    pub fn local(&self) -> &Console {
        &self.local
    }

    /// Сколько ждать ответа приложения (экспорт и снимки ждут дольше).
    pub fn set_reply_timeout(&mut self, timeout: Duration) {
        self.reply_timeout = timeout;
        if let Some(c) = self.live.as_mut() {
            c.set_reply_timeout(timeout);
        }
    }

    /// Подключено ли приложение (с попыткой подключиться).
    pub fn is_live(&mut self) -> bool {
        if self.live.is_none() && !self.connect() {
            self.wait_for_starting_app();
        }
        self.live.is_some()
    }

    /// Первый ответ новой копии говорит, что отвечает уже она.
    fn announced(&mut self, out: ToolOutput) -> ToolOutput {
        if !std::mem::take(&mut self.announce) {
            return out;
        }
        let who = self.copy.clone().flatten();
        prefixed(&format!("note: now answering: {}", describe_copy(who.as_ref())), out)
    }

    fn uses_local(&self) -> bool {
        !self.local.workspace().documents().is_empty()
    }

    /// Вызов в приложение после обрыва: только чтение, на новом соединении или без окна.
    fn after_loss(&mut self, call: ToolCall, delivered: bool) -> ToolOutput {
        let lost = lost_note(self.copy.clone().flatten().as_ref());
        if !is_read_only(&call.tool) {
            let fate = if delivered { "it may or may not have been applied" } else { "it was not applied" };
            return ToolOutput::error(AgentError::new(format!(
                "{lost}. This {} call was not retried: {fate}. Call list_documents to see the current state, then repeat it if needed.",
                call.tool
            )));
        }
        // Один повтор на новом соединении (приложение могли перезапустить), иначе — без окна.
        let fresh = if self.is_live() { self.live.as_mut().expect("подключено").call_checked(&call).ok() } else { None };
        let (mode, out) = match fresh {
            Some(out) => (live_note(self.copy.clone().flatten().as_ref()), out),
            None => {
                self.live = None;
                (self.file_mode_note(), self.local.call(&call))
            }
        };
        let out = if call.tool == "list_documents" {
            self.announce = false;
            prefixed(&mode, out)
        } else {
            self.announced(out)
        };
        prefixed(&format!("note: {lost}"), out)
    }
}

impl Backend for AutoBackend {
    fn call(&mut self, mut call: ToolCall) -> ToolOutput {
        if call.cwd.is_none() {
            call.cwd = std::env::current_dir().ok();
        }
        let listing = call.tool == "list_documents";
        if !self.uses_local() {
            if self.is_live() {
                match self.live.as_mut().expect("подключено").call_checked(&call) {
                    Ok(out) if listing => {
                        self.announce = false;
                        return prefixed(&live_note(self.copy.clone().flatten().as_ref()), out);
                    }
                    Ok(out) => return self.announced(out),
                    Err(failure) => {
                        self.live = None;
                        return match failure {
                            CallFailure::TimedOut(d) => ToolOutput::error(AgentError::new(format!(
                                "{} did not answer {} in {}s (busy or hung); the call may still be applied. Call list_documents to check before repeating it.",
                                describe_copy(self.copy.clone().flatten().as_ref()),
                                call.tool,
                                d.as_secs()
                            ))),
                            CallFailure::NotSent(_) => self.after_loss(call, false),
                            CallFailure::Lost(_) => self.after_loss(call, true),
                        };
                    }
                }
            }
        }
        let out = self.local.call(&call);
        if listing { prefixed(&self.file_mode_note(), out) } else { out }
    }
}

fn prefixed(note: &str, mut out: ToolOutput) -> ToolOutput {
    out.content.insert(0, Content::Text { text: note.to_string() });
    out
}
