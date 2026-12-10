//! Локальное соединение с запущенным приложением: Unix-сокет.
//!
//! Защита от чужих процессов: папка сокета 0700, сам сокет 0600, и каждое
//! подключение проверяется по uid собеседника — только тот же пользователь.
//! Протокол — строки JSON: приветствие сервера, затем на каждую строку
//! `ToolCall` одна строка `ToolOutput`. Сразу после приветствия клиент
//! спрашивает, какая копия приложения отвечает ([`AppIdentity`]): агент
//! не должен молча говорить с чужой копией. Приложение до этой правки на
//! вопрос отвечает ошибкой — тогда копия просто «старая, без адреса».
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::backend::Backend;
use crate::output::{AgentError, ToolCall, ToolOutput};
use crate::Console;

const GREETING: &str = r#"{"mykeynote":1}"#;
/// Служебный вызов «кто ты»: отвечает сам сервер, до обработчика не доходит.
const IDENTITY_CALL: &str = "_identity";
/// Сколько ждать приветствия и ответа «кто ты».
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);

/// Какая копия приложения отвечает агенту.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppIdentity {
    /// Пакет `.app` (или исполняемый файл вне пакета).
    pub app: String,
    pub version: String,
    pub pid: u32,
}

impl AppIdentity {
    /// Этот процесс.
    pub fn current(version: &str) -> Self {
        let exe = std::env::current_exe().unwrap_or_default();
        let app = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).unwrap_or(&exe);
        Self { app: app.display().to_string(), version: version.to_string(), pid: std::process::id() }
    }
}

impl std::fmt::Display for AppIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MyKeynote {} at {} (pid {})", self.version, self.app, self.pid)
    }
}

/// Как назвать отвечающую копию в тексте для агента.
pub fn describe_copy(identity: Option<&AppIdentity>) -> String {
    identity.map_or_else(|| "an older MyKeynote that does not report its location".to_string(), ToString::to_string)
}

/// Метка «приложение запускается»: рядом с сокетом, внутри номер процесса.
pub fn starting_marker_path(socket: &Path) -> PathBuf {
    socket.with_extension("starting")
}

/// Приложение ставит метку в самом начале запуска и убирает, когда пульт
/// открыт (или не открылся). Агент, увидев метку живого процесса, ждёт
/// пульт, а не уходит сразу в режим файлов.
pub struct StartupMarker {
    path: PathBuf,
}

impl StartupMarker {
    pub fn create(socket: &Path) -> io::Result<Self> {
        if let Some(dir) = socket.parent() {
            if !dir.exists() {
                std::fs::create_dir_all(dir)?;
                std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
            }
        }
        let path = starting_marker_path(socket);
        std::fs::write(&path, std::process::id().to_string())?;
        Ok(Self { path })
    }
}

impl Drop for StartupMarker {
    fn drop(&mut self) {
        // Метку могла уже переписать другая запускающаяся копия — её не трогаем.
        if std::fs::read_to_string(&self.path).is_ok_and(|s| s.trim() == std::process::id().to_string()) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Номер процесса приложения, которое сейчас запускается, если он жив.
pub fn starting_app(socket: &Path) -> Option<u32> {
    let pid: u32 = std::fs::read_to_string(starting_marker_path(socket)).ok()?.trim().parse().ok()?;
    process_alive(pid).then_some(pid)
}

pub fn process_alive(pid: u32) -> bool {
    pid != 0 && (unsafe { libc::kill(pid as libc::pid_t, 0) } == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
}

/// Имя процесса приложения (`MyKeynote.app/Contents/MacOS/mykeynote-app`).
pub const APP_PROCESS: &str = "mykeynote-app";

/// Процесс старше этого уже не «запускается»: его не ждём.
const JUST_LAUNCHED: Duration = Duration::from_secs(30);

/// Только что запущенный процесс приложения этого пользователя. Нужен, пока
/// метки ещё нет: первый запуск свежего пакета macOS проверяет ещё до `main`.
/// Давно работающие копии (например, с другим сокетом) не в счёт.
pub fn running_app_process(name: &str) -> Option<u32> {
    let uid = unsafe { libc::geteuid() };
    let out = std::process::Command::new("pgrep").args(["-x", "-U", &uid.to_string(), name]).output().ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .filter(|&p| p != std::process::id())
        .find(|&p| process_age(p).is_some_and(|age| age < JUST_LAUNCHED))
}

/// Сколько работает процесс: `ps -o etime=` пишет `[[дд-]чч:]мм:сс`.
fn process_age(pid: u32) -> Option<Duration> {
    let out = std::process::Command::new("ps").args(["-o", "etime=", "-p", &pid.to_string()]).output().ok()?;
    parse_elapsed(String::from_utf8_lossy(&out.stdout).trim())
}

pub(crate) fn parse_elapsed(text: &str) -> Option<Duration> {
    let (days, rest) = match text.split_once('-') {
        Some((d, r)) => (d.parse::<u64>().ok()?, r),
        None => (0, text),
    };
    let parts: Vec<u64> = rest.split(':').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let (h, m, s) = match parts[..] {
        [m, s] => (0, m, s),
        [h, m, s] => (h, m, s),
        _ => return None,
    };
    Some(Duration::from_secs(((days * 24 + h) * 60 + m) * 60 + s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_time_of_ps() {
        assert_eq!(parse_elapsed("00:07"), Some(Duration::from_secs(7)));
        assert_eq!(parse_elapsed("01:02:03"), Some(Duration::from_secs(3723)));
        assert_eq!(parse_elapsed("2-00:00:01"), Some(Duration::from_secs(172801)));
        assert_eq!(parse_elapsed(""), None);
    }
}

/// Переменная окружения с другим путём к сокету (тесты, несколько копий).
pub const SOCKET_ENV: &str = "MYKEYNOTE_SOCKET";

/// `~/Library/Application Support/MyKeynote/agent.sock` или путь из `MYKEYNOTE_SOCKET`.
pub fn default_socket_path() -> PathBuf {
    if let Some(p) = std::env::var_os(SOCKET_ENV) {
        return PathBuf::from(p);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));
    home.join("Library/Application Support/MyKeynote/agent.sock")
}

/// Сколько клиент ждёт ответа приложения на обычный вызов.
pub const REPLY_TIMEOUT: Duration = Duration::from_secs(60);
/// Экспорт и снимки дольше: множитель к обычному ожиданию.
const SLOW_TOOL_FACTOR: u32 = 5;

/// Обработчик вызова на стороне приложения.
pub type Handler = Arc<dyn Fn(&ToolCall) -> ToolOutput + Send + Sync>;

/// Сервер пульта внутри приложения. Остановка — `drop`: сокет удаляется,
/// открытые соединения закрываются.
pub struct LiveServer {
    path: PathBuf,
    identity: AppIdentity,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
    connections: Arc<Mutex<Vec<UnixStream>>>,
}

impl LiveServer {
    pub fn start(console: Arc<Console>, path: &Path) -> io::Result<Self> {
        Self::start_with_handler(Arc::new(move |call: &ToolCall| Console::call(&console, call)), path)
    }

    pub fn start_with_handler(handler: Handler, path: &Path) -> io::Result<Self> {
        Self::start_with_identity(handler, path, AppIdentity::current(env!("CARGO_PKG_VERSION")))
    }

    /// Какая копия держит сокет: `None` — никто, `Some(None)` — старая копия без адреса.
    pub fn socket_owner(path: &Path) -> Option<Option<AppIdentity>> {
        LiveClient::connect_within(path, Duration::from_secs(1)).ok().map(|c| c.identity)
    }

    /// `identity` — как назовётся эта копия агенту.
    pub fn start_with_identity(handler: Handler, path: &Path, identity: AppIdentity) -> io::Result<Self> {
        if let Some(dir) = path.parent() {
            if !dir.exists() {
                std::fs::create_dir_all(dir)?;
                std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
            }
        }
        if path.exists() {
            if UnixStream::connect(path).is_ok() {
                let owner = Self::socket_owner(path).map_or_else(|| "another MyKeynote".to_string(), |who| describe_copy(who.as_ref()));
                return Err(io::Error::new(io::ErrorKind::AddrInUse, format!("{owner} is already listening on {}", path.display())));
            }
            std::fs::remove_file(path)?;
        }
        let listener = UnixListener::bind(path)?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = stop.clone();
        let connections: Arc<Mutex<Vec<UnixStream>>> = Arc::default();
        let open = connections.clone();
        let me_as_copy = identity.clone();
        let accept = std::thread::Builder::new().name("mykeynote-agent".into()).spawn(move || {
            let me = unsafe { libc::geteuid() };
            for stream in listener.incoming() {
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(stream) = stream else { continue };
                if peer_uid(&stream) != Some(me) {
                    continue; // чужой процесс — молча закрыть
                }
                if let (Ok(copy), Ok(mut list)) = (stream.try_clone(), open.lock()) {
                    list.push(copy);
                }
                let (handler, who) = (handler.clone(), me_as_copy.clone());
                let _ = std::thread::Builder::new().name("mykeynote-agent-conn".into()).spawn(move || serve_connection(stream, &*handler, &who));
            }
        })?;
        Ok(Self { path: path.to_path_buf(), identity, accept: Some(accept), stop, connections })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn identity(&self) -> &AppIdentity {
        &self.identity
    }
}

impl Drop for LiveServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = UnixStream::connect(&self.path); // разбудить accept
        if let Some(t) = self.accept.take() {
            let _ = t.join();
        }
        if let Ok(list) = self.connections.lock() {
            for s in list.iter() {
                let _ = s.shutdown(std::net::Shutdown::Both);
            }
        }
        let _ = std::fs::remove_file(&self.path);
    }
}

fn serve_connection(stream: UnixStream, handler: &(dyn Fn(&ToolCall) -> ToolOutput + Send + Sync), identity: &AppIdentity) {
    let Ok(mut writer) = stream.try_clone() else { return };
    if writeln!(writer, "{GREETING}").is_err() {
        return;
    }
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { return };
        if line.trim().is_empty() {
            continue;
        }
        let out = match serde_json::from_str::<ToolCall>(&line) {
            Ok(call) if call.tool == IDENTITY_CALL => ToolOutput::text_only(&serde_json::to_string(identity).unwrap_or_default()),
            // Сбой в обработке вызова — ответ-ошибка, соединение и приложение живут дальше.
            Ok(call) => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handler(&call))).unwrap_or_else(|_| {
                ToolOutput::error(AgentError::new(format!("internal error in MyKeynote while running {}; the presentation was not changed by this call, call read to check", call.tool)))
            }),
            Err(e) => ToolOutput::error(AgentError::new(format!("bad request: {e}"))),
        };
        let json = serde_json::to_string(&out).unwrap_or_default();
        if writeln!(writer, "{json}").is_err() {
            return;
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd"))]
fn peer_uid(stream: &UnixStream) -> Option<u32> {
    use std::os::fd::AsRawFd;
    let (mut uid, mut gid) = (0, 0);
    let rc = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
    (rc == 0).then_some(uid)
}

#[cfg(target_os = "linux")]
fn peer_uid(stream: &UnixStream) -> Option<u32> {
    use std::os::fd::AsRawFd;
    let mut cred: libc::ucred = unsafe { std::mem::zeroed() };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    let rc = unsafe { libc::getsockopt(stream.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, &mut cred as *mut _ as *mut _, &mut len) };
    (rc == 0).then_some(cred.uid)
}

/// Подключение к приложению из MCP или терминала.
pub struct LiveClient {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    reply_timeout: Duration,
    identity: Option<AppIdentity>,
}

/// Почему вызов в приложение не удался.
#[derive(Debug)]
pub enum CallFailure {
    /// Вызов не дошёл до приложения: соединение уже было закрыто.
    NotSent(io::Error),
    /// Вызов ушёл, ответа нет: соединение оборвалось.
    Lost(io::Error),
    /// Вызов ушёл, приложение не ответило вовремя.
    TimedOut(Duration),
}

impl std::fmt::Display for CallFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CallFailure::NotSent(e) | CallFailure::Lost(e) => write!(f, "{e}"),
            CallFailure::TimedOut(d) => write!(f, "no answer in {}s", d.as_secs_f32()),
        }
    }
}

impl From<CallFailure> for io::Error {
    fn from(e: CallFailure) -> Self {
        match e {
            CallFailure::NotSent(e) | CallFailure::Lost(e) => e,
            CallFailure::TimedOut(d) => io::Error::new(io::ErrorKind::TimedOut, format!("no answer in {}s", d.as_secs_f32())),
        }
    }
}

impl LiveClient {
    pub fn connect(path: &Path) -> io::Result<Self> {
        Self::connect_within(path, HELLO_TIMEOUT)
    }

    /// Подключиться; приветствие и ответ «кто ты» ждать не дольше `hello`.
    pub fn connect_within(path: &Path, hello: Duration) -> io::Result<Self> {
        let stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(hello))?;
        let writer = stream.try_clone()?;
        let mut reader = BufReader::new(stream);
        let mut greeting = String::new();
        reader.read_line(&mut greeting)?;
        if greeting.trim() != GREETING {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "not a MyKeynote socket"));
        }
        let mut client = Self { reader, writer, reply_timeout: hello, identity: None };
        let answer = client.call_checked(&ToolCall::new(IDENTITY_CALL, serde_json::json!({}))).map_err(io::Error::from)?;
        client.identity = if answer.is_error { None } else { serde_json::from_str(&answer.text()).ok() };
        client.reply_timeout = REPLY_TIMEOUT;
        Ok(client)
    }

    /// Какая копия приложения отвечает; `None` — старая, без адреса.
    pub fn identity(&self) -> Option<&AppIdentity> {
        self.identity.as_ref()
    }

    /// Ожидание ответа на обычный вызов; экспорт и снимки ждут дольше.
    pub fn set_reply_timeout(&mut self, timeout: Duration) {
        self.reply_timeout = timeout;
    }

    /// Вызов; ошибка — только если ответа нет. После ошибки соединение не годится.
    pub fn try_call(&mut self, call: &ToolCall) -> io::Result<ToolOutput> {
        self.call_checked(call).map_err(io::Error::from)
    }

    /// Как `try_call`, но говорит, дошёл ли вызов до приложения.
    pub fn call_checked(&mut self, call: &ToolCall) -> Result<ToolOutput, CallFailure> {
        let json = serde_json::to_string(call).map_err(|e| CallFailure::NotSent(io::Error::other(e)))?;
        writeln!(self.writer, "{json}").map_err(CallFailure::NotSent)?;
        let wait = if matches!(call.tool.as_str(), "export" | "snapshot" | "reduce_file_size" | "optimize_movies") { self.reply_timeout * SLOW_TOOL_FACTOR } else { self.reply_timeout };
        self.reader.get_ref().set_read_timeout(Some(wait)).map_err(CallFailure::Lost)?;
        let mut line = String::new();
        match self.reader.read_line(&mut line) {
            Ok(0) => Err(CallFailure::Lost(io::Error::new(io::ErrorKind::UnexpectedEof, "MyKeynote closed the connection"))),
            Ok(_) => serde_json::from_str(&line).map_err(|e| CallFailure::Lost(io::Error::other(e))),
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => Err(CallFailure::TimedOut(wait)),
            Err(e) => Err(CallFailure::Lost(e)),
        }
    }
}

impl Backend for LiveClient {
    fn call(&mut self, call: ToolCall) -> ToolOutput {
        self.try_call(&call).unwrap_or_else(|e| ToolOutput::error(AgentError::new(format!("lost connection to {}: {e}", describe_copy(self.identity.as_ref())))))
    }
}
