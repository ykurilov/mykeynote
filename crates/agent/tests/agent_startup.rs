//! Запуск приложения и агент: какая копия отвечает и ожидание запуска.
use std::io::{BufRead, BufReader, Write};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;

use mk_agent::ipc::{starting_marker_path, AppIdentity, LiveClient, LiveServer, StartupMarker};
use mk_agent::{AutoBackend, Backend, Console, ToolCall, ToolOutput};
use mk_core::Workspace;
use mk_render::FontLibrary;

fn fonts() -> Arc<FontLibrary> {
    Arc::new(FontLibrary::bundled_only())
}

fn copy(app: &str, pid: u32) -> AppIdentity {
    AppIdentity { app: app.into(), version: "9.9.1".into(), pid }
}

fn start_copy(ws: &Arc<Workspace>, socket: &std::path::Path, who: AppIdentity) -> LiveServer {
    let console = Arc::new(Console::new(ws.clone(), fonts()));
    LiveServer::start_with_identity(Arc::new(move |c: &ToolCall| Console::call(&console, c)), socket, who).unwrap()
}

fn auto(socket: &std::path::Path) -> AutoBackend {
    let mut auto = AutoBackend::new(socket.to_path_buf(), Console::new(Workspace::new(), fonts()));
    auto.set_app_process("mykeynote-test-no-such-process");
    auto
}

#[test]
fn client_learns_which_copy_answers() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let _server = start_copy(&Workspace::new(), &socket, copy("/Users/me/Downloads/MyKeynote.app", 4242));
    let client = LiveClient::connect(&socket).unwrap();
    assert_eq!(client.identity(), Some(&copy("/Users/me/Downloads/MyKeynote.app", 4242)));
}

#[test]
fn identity_of_this_process_points_at_the_app_bundle() {
    let me = AppIdentity::current("1.2.3");
    assert_eq!(me.pid, std::process::id());
    assert_eq!(me.version, "1.2.3");
    assert!(!me.app.is_empty());
    let text = me.to_string();
    assert!(text.contains("1.2.3") && text.contains(&me.app) && text.contains(&format!("pid {}", me.pid)), "{text}");
}

#[test]
fn list_documents_names_the_answering_copy_even_with_nothing_open() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let _server = start_copy(&Workspace::new(), &socket, copy("/Volumes/Old/MyKeynote.app", 777));
    let out = auto(&socket).call(ToolCall::new("list_documents", json!({})));
    let text = out.text();
    assert!(text.contains("live") && text.contains("/Volumes/Old/MyKeynote.app") && text.contains("9.9.1") && text.contains("pid 777"), "{text}");
    assert!(text.contains("no presentations open"), "{text}");
}

/// Приложение до этой правки: здоровается, на вопрос «кто ты» отвечает ошибкой.
fn older_app(socket: &std::path::Path, ws: Arc<Workspace>) {
    let listener = std::os::unix::net::UnixListener::bind(socket).unwrap();
    let console = Arc::new(Console::new(ws, fonts()));
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let s = s.unwrap();
            let console = console.clone();
            std::thread::spawn(move || {
                let mut w = s.try_clone().unwrap();
                writeln!(w, r#"{{"mykeynote":1}}"#).unwrap();
                for line in BufReader::new(s).lines() {
                    let call: ToolCall = serde_json::from_str(&line.unwrap()).unwrap();
                    let out = Console::call(&console, &call);
                    writeln!(w, "{}", serde_json::to_string(&out).unwrap()).unwrap();
                }
            });
        }
    });
}

#[test]
fn older_app_without_identity_still_works_and_is_called_older() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    older_app(&socket, ws.clone());
    let client = LiveClient::connect(&socket).unwrap();
    assert_eq!(client.identity(), None);
    let mut auto = auto(&socket);
    let text = auto.call(ToolCall::new("list_documents", json!({}))).text();
    assert!(text.contains("live") && text.contains("older MyKeynote"), "{text}");
    let out = auto.call(ToolCall::new("edit", json!({ "ops": [{ "op": "setTitle", "title": "Старое" }] })));
    assert!(!out.is_error, "{}", out.text());
    assert_eq!(ws.summary(&doc).unwrap().title, "Старое");
}

#[test]
fn second_copy_error_names_the_copy_that_holds_the_socket() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let _first = start_copy(&Workspace::new(), &socket, copy("/Applications/MyKeynote.app", 100));
    let err = match LiveServer::start_with_identity(Arc::new(|_: &ToolCall| ToolOutput::text_only("x")), &socket, copy("/tmp/New/MyKeynote.app", 200)) {
        Ok(_) => panic!("второй сервер не должен занять сокет"),
        Err(e) => e,
    };
    assert_eq!(err.kind(), std::io::ErrorKind::AddrInUse);
    let text = err.to_string();
    assert!(text.contains("/Applications/MyKeynote.app") && text.contains("pid 100"), "{text}");
    assert_eq!(LiveServer::socket_owner(&socket), Some(Some(copy("/Applications/MyKeynote.app", 100))));
}

#[test]
fn lost_and_hung_app_errors_name_the_copy() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let ws = Workspace::new();
    ws.create_document(None);
    let server = start_copy(&ws, &socket, copy("/Applications/MyKeynote.app", 31));
    let mut auto = auto(&socket);
    auto.call(ToolCall::new("read", json!({})));
    drop(server);
    let out = auto.call(ToolCall::new("edit", json!({ "ops": [] })));
    assert!(out.is_error && out.text().contains("lost connection") && out.text().contains("pid 31"), "{}", out.text());
}

#[test]
fn reconnecting_to_another_copy_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let ws = Workspace::new();
    ws.create_document(None);
    let first = start_copy(&ws, &socket, copy("/Applications/MyKeynote.app", 1));
    let mut auto = auto(&socket);
    assert!(!auto.call(ToolCall::new("read", json!({}))).is_error);
    drop(first);
    let ws2 = Workspace::new();
    ws2.create_document(None);
    let _second = start_copy(&ws2, &socket, copy("/Users/me/Desktop/MyKeynote.app", 2));
    let text = auto.call(ToolCall::new("read", json!({}))).text();
    assert!(text.contains("/Users/me/Desktop/MyKeynote.app") && text.contains("pid 2"), "{text}");
}

#[test]
fn agent_waits_for_an_app_that_is_still_starting() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let marker = StartupMarker::create(&socket).unwrap();
    assert!(starting_marker_path(&socket).exists());
    let ws = Workspace::new();
    let late = {
        let (ws, socket) = (ws.clone(), socket.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            let server = start_copy(&ws, &socket, copy("/Applications/MyKeynote.app", 9));
            drop(marker);
            server
        })
    };
    let t = Instant::now();
    let text = auto(&socket).call(ToolCall::new("list_documents", json!({}))).text();
    assert!(t.elapsed() >= Duration::from_millis(500), "ждал запуска: {:?}", t.elapsed());
    assert!(text.contains("live") && text.contains("pid 9"), "{text}");
    let _server = late.join().unwrap();
    assert!(!starting_marker_path(&socket).exists(), "метка запуска убрана");
}

#[test]
fn marker_of_a_dead_app_does_not_delay_the_agent() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let mut child = std::process::Command::new("true").spawn().unwrap();
    let dead = child.id();
    child.wait().unwrap();
    std::fs::write(starting_marker_path(&socket), dead.to_string()).unwrap();
    let t = Instant::now();
    let text = auto(&socket).call(ToolCall::new("list_documents", json!({}))).text();
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    assert!(text.contains("file mode"), "{text}");
}

#[test]
fn startup_wait_is_bounded_and_happens_once() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let _marker = StartupMarker::create(&socket).unwrap();
    let mut auto = auto(&socket);
    auto.set_startup_wait(Duration::from_millis(300));
    let t = Instant::now();
    let text = auto.call(ToolCall::new("list_documents", json!({}))).text();
    let first = t.elapsed();
    assert!(first >= Duration::from_millis(250) && first < Duration::from_secs(2), "{first:?}");
    assert!(text.contains("file mode") && text.contains("still starting") && text.contains(&format!("pid {}", std::process::id())), "{text}");
    let t = Instant::now();
    auto.call(ToolCall::new("list_documents", json!({})));
    assert!(t.elapsed() < Duration::from_millis(200), "второй раз не ждёт: {:?}", t.elapsed());
}

/// Первый запуск свежего пакета: macOS проверяет его ещё до `main`, метки
/// нет, но процесс уже есть. Агент ждёт и его.
#[test]
fn agent_waits_for_a_just_launched_process_without_marker() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let mut app = std::process::Command::new("sleep").arg("5").spawn().unwrap();
    let mut auto = auto(&socket);
    auto.set_app_process("sleep");
    auto.set_startup_wait(Duration::from_millis(300));
    let t = Instant::now();
    let text = auto.call(ToolCall::new("list_documents", json!({}))).text();
    assert!(t.elapsed() >= Duration::from_millis(250), "ждал запуска: {:?}", t.elapsed());
    assert!(text.contains("file mode") && text.contains("still starting"), "{text}");
    app.kill().unwrap();
    app.wait().unwrap();
}

/// Процесс с именем `name`, который спит `ms` миллисекунд: копия этого тестового
/// файла под своим именем, чтобы поиск процесса по имени не задевал чужие процессы
/// машины. Копию `/bin/sleep` macOS убивает при запуске (подпись системы).
fn named_sleeper(dir: &std::path::Path, name: &str, ms: u64) -> std::process::Child {
    let bin = dir.join(name);
    if !bin.exists() {
        std::fs::copy(std::env::current_exe().unwrap(), &bin).unwrap();
    }
    std::process::Command::new(&bin)
        .args(["--exact", "sleeper", "--ignored", "-q"])
        .env("MK_SLEEPER_MS", ms.to_string())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap()
}

/// Тело процесса из `named_sleeper`; сам по себе не запускается.
#[test]
#[ignore]
fn sleeper() {
    if let Ok(ms) = std::env::var("MK_SLEEPER_MS") {
        std::thread::sleep(Duration::from_millis(ms.parse().unwrap()));
    }
}

/// Рядом запускаются две копии: первая найденная тут же умирает, вторая ещё
/// запускается. Агент не бросает ожидание, а ждёт оставшуюся.
#[test]
fn agent_keeps_waiting_when_another_just_launched_copy_dies() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let name = format!("mks{}", std::process::id());
    let mut short = named_sleeper(dir.path(), &name, 5000);
    let mut app = named_sleeper(dir.path(), &name, 5000);
    let mut auto = auto(&socket);
    auto.set_app_process(&name);
    auto.set_startup_wait(Duration::from_millis(600));
    // Первая копия умирает, пока агент её ждёт. Умершую сразу убирают, как система
    // убирает чужие процессы: иначе она висит зомби и кажется живой.
    let short = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        short.kill().unwrap();
        short.wait().unwrap()
    });
    let t = Instant::now();
    let text = auto.call(ToolCall::new("list_documents", json!({}))).text();
    assert!(t.elapsed() >= Duration::from_millis(550), "ждал оставшуюся копию: {:?}", t.elapsed());
    assert!(text.contains("still starting") && text.contains(&format!("pid {}", app.id())), "{text}");
    short.join().unwrap();
    app.kill().unwrap();
    app.wait().unwrap();
}

/// Копию убили: файл сокета остался, но никто не слушает. Агент не считает
/// её живой, новая копия занимает сокет.
#[test]
fn socket_file_left_by_killed_copy() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    drop(std::os::unix::net::UnixListener::bind(&socket).unwrap());
    assert!(socket.exists(), "файл сокета остался");
    let mut auto = auto(&socket);
    let t = Instant::now();
    let text = auto.call(ToolCall::new("list_documents", json!({}))).text();
    assert!(t.elapsed() < Duration::from_secs(1) && text.contains("file mode"), "{:?} {text}", t.elapsed());
    assert_eq!(LiveServer::socket_owner(&socket), None);
    let _server = start_copy(&Workspace::new(), &socket, copy("/Applications/MyKeynote.app", 5));
    assert!(auto.call(ToolCall::new("list_documents", json!({}))).text().contains("pid 5"));
}
