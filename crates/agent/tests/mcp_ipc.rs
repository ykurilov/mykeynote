//! MCP поверх stdio и локальное соединение с приложением.
use std::io::Cursor;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use mk_agent::ipc::{LiveClient, LiveServer};
use mk_agent::{mcp, AutoBackend, Backend, Console, ToolCall};
use mk_core::{Origin, Workspace, WorkspaceEvent};
use mk_render::FontLibrary;

fn fonts() -> Arc<FontLibrary> {
    Arc::new(FontLibrary::bundled_only())
}

/// Прогнать строки JSON-RPC через MCP-сервер, вернуть ответы.
fn mcp_session(backend: &mut dyn Backend, requests: &[Value]) -> Vec<Value> {
    let input: String = requests.iter().map(|r| format!("{r}\n")).collect();
    let mut output = Vec::new();
    mcp::serve(Cursor::new(input), &mut output, backend).unwrap();
    String::from_utf8(output).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

#[test]
fn mcp_handshake_list_and_call() {
    let console = Console::new(Workspace::new(), fonts());
    let mut backend = console;
    let replies = mcp_session(
        &mut backend,
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "0" } } }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
            json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "new_document", "arguments": { "title": "MCP" } } }),
            json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "read", "arguments": {} } }),
            json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": { "name": "edit", "arguments": { "ops": [{ "op": "bogus" }] } } }),
            json!({ "jsonrpc": "2.0", "id": 6, "method": "nope" }),
            json!({ "jsonrpc": "2.0", "id": 7, "method": "ping" }),
        ],
    );
    assert_eq!(replies.len(), 7, "на уведомление ответа нет: {replies:?}");
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], "mykeynote");
    assert!(replies[0]["result"]["capabilities"]["tools"].is_object());

    let tools = replies[1]["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == "edit" && t["inputSchema"]["type"] == "object"));

    assert_eq!(replies[2]["result"]["isError"], false);
    assert!(replies[3]["result"]["content"][0]["text"].as_str().unwrap().contains("MCP"));
    assert_eq!(replies[4]["result"]["isError"], true, "ошибка инструмента — isError, а не ошибка протокола");
    assert_eq!(replies[5]["error"]["code"], -32601);
    assert_eq!(replies[6]["id"], 7);
}

#[test]
fn mcp_snapshot_is_image_content() {
    let mut backend = Console::new(Workspace::new(), fonts());
    let replies = mcp_session(
        &mut backend,
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "new_document", "arguments": {} } }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "snapshot", "arguments": { "slide": 1, "width": 320 } } }),
        ],
    );
    let content = replies[1]["result"]["content"].as_array().unwrap();
    let img = content.iter().find(|c| c["type"] == "image").expect("картинка");
    assert_eq!(img["mimeType"], "image/png");
    assert!(img["data"].as_str().unwrap().len() > 100);
}

#[test]
fn live_server_applies_agent_edits_to_app_workspace() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let origins = Arc::new(Mutex::new(Vec::new()));
    let sink = origins.clone();
    ws.subscribe(move |e| {
        if let WorkspaceEvent::DocumentChanged(c) = e {
            sink.lock().unwrap().push(c.origin);
        }
    });
    let server = LiveServer::start(Arc::new(Console::new(ws.clone(), fonts())), &socket).unwrap();

    let mut client = LiveClient::connect(&socket).unwrap();
    let out = client.call(ToolCall::new("edit", json!({ "ops": [{ "op": "addSlide", "title": "Из терминала" }] })));
    assert!(!out.is_error, "{}", out.text());
    assert_eq!(ws.summary(&doc).unwrap().slide_count, 2, "правка попала в документ приложения");
    assert_eq!(*origins.lock().unwrap(), vec![Origin::Agent]);

    // Отмена «в окне» (как ⌘Z) откатывает правку агента.
    ws.undo(&doc, Origin::User).unwrap();
    assert_eq!(ws.summary(&doc).unwrap().slide_count, 1);

    // Второй вызов по тому же соединению.
    let out = client.call(ToolCall::new("list_documents", json!({})));
    assert!(!out.is_error);

    drop(server);
    assert!(!socket.exists(), "сокет убран при остановке");
    assert!(LiveClient::connect(&socket).is_err());
}

#[test]
fn live_socket_is_private_to_user() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let _server = LiveServer::start(Arc::new(Console::new(Workspace::new(), fonts())), &socket).unwrap();
    let mode = std::fs::metadata(&socket).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "только владелец");
}

#[test]
fn stale_socket_file_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    std::fs::write(&socket, b"old").unwrap();
    let _server = LiveServer::start(Arc::new(Console::new(Workspace::new(), fonts())), &socket).unwrap();
    assert!(LiveClient::connect(&socket).is_ok());
}

#[test]
fn second_app_does_not_steal_live_socket() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let _first = LiveServer::start(Arc::new(Console::new(Workspace::new(), fonts())), &socket).unwrap();
    assert!(LiveServer::start(Arc::new(Console::new(Workspace::new(), fonts())), &socket).is_err());
}

#[test]
fn auto_backend_uses_app_when_running_and_files_otherwise() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");

    // Приложение закрыто: работа без окна.
    let mut auto = AutoBackend::new(socket.clone(), Console::new(Workspace::new(), fonts()));
    let out = auto.call(ToolCall::new("list_documents", json!({})));
    assert!(out.text().contains("file mode"), "{}", out.text());

    // Приложение открыто: правки идут в него.
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let _server = LiveServer::start(Arc::new(Console::new(ws.clone(), fonts())), &socket).unwrap();
    let out = auto.call(ToolCall::new("list_documents", json!({})));
    assert!(out.text().contains("live"), "{}", out.text());
    let out = auto.call(ToolCall::new("edit", json!({ "ops": [{ "op": "setTitle", "title": "Живое" }] })));
    assert!(!out.is_error, "{}", out.text());
    assert_eq!(ws.summary(&doc).unwrap().title, "Живое");
}

// ---------- Доработки по ревью

use std::time::{Duration, Instant};

use mk_agent::ToolOutput;

#[test]
fn live_server_answers_with_error_when_handler_panics() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let handler = Arc::new(|c: &ToolCall| if c.tool == "boom" { panic!("сбой") } else { ToolOutput::text_only("ok") });
    let _server = LiveServer::start_with_handler(handler, &socket).unwrap();
    let mut client = LiveClient::connect(&socket).unwrap();
    let out = client.try_call(&ToolCall::new("boom", json!({}))).expect("ответ вместо обрыва");
    assert!(out.is_error && out.text().contains("internal error"), "{}", out.text());
    let out = client.try_call(&ToolCall::new("read", json!({}))).expect("соединение живо");
    assert_eq!(out.text(), "ok");
}

/// Приложение, которое здоровается, называет себя (это делает нить
/// соединения, а не окно) и больше не отвечает.
fn hung_app(socket: &std::path::Path) {
    let listener = std::os::unix::net::UnixListener::bind(socket).unwrap();
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let mut s = s.unwrap();
            std::thread::spawn(move || {
                use std::io::{BufRead, Write};
                writeln!(s, r#"{{"mykeynote":1}}"#).unwrap();
                let mut reader = std::io::BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let who = ToolOutput::text_only(r#"{"app":"/Applications/MyKeynote.app","version":"0.1.0","pid":1}"#);
                writeln!(s, "{}", serde_json::to_string(&who).unwrap()).unwrap();
                let mut rest = String::new();
                while reader.read_line(&mut rest).is_ok_and(|n| n > 0) {}
            });
        }
    });
}

#[test]
fn client_times_out_when_app_hangs() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    hung_app(&socket);
    let mut client = LiveClient::connect(&socket).unwrap();
    client.set_reply_timeout(Duration::from_millis(300));
    let t = Instant::now();
    assert!(client.try_call(&ToolCall::new("read", json!({}))).is_err());
    assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());

    let mut auto = AutoBackend::new(socket.clone(), Console::new(Workspace::new(), fonts()));
    auto.set_reply_timeout(Duration::from_millis(300));
    let out = auto.call(ToolCall::new("edit", json!({ "ops": [] })));
    assert!(out.is_error && out.text().contains("did not answer"), "{}", out.text());
}

#[test]
fn auto_backend_reports_lost_app_instead_of_switching_silently() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let ws = Workspace::new();
    ws.create_document(None);
    let server = LiveServer::start(Arc::new(Console::new(ws.clone(), fonts())), &socket).unwrap();
    let mut auto = AutoBackend::new(socket.clone(), Console::new(Workspace::new(), fonts()));
    assert!(auto.call(ToolCall::new("list_documents", json!({}))).text().contains("live"));

    drop(server);
    let out = auto.call(ToolCall::new("edit", json!({ "ops": [{ "op": "setTitle", "title": "Потеряно" }] })));
    assert!(out.is_error && out.text().contains("lost connection") && out.text().contains("unsaved"), "{}", out.text());
    assert!(auto.local().workspace().documents().is_empty(), "вызов не ушёл молча в режим файлов");
    assert!(auto.call(ToolCall::new("list_documents", json!({}))).text().contains("file mode"));
}

#[test]
fn auto_backend_retries_only_reads_after_app_restart() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let start = |title: &str| {
        let ws = Workspace::new();
        let doc = ws.create_document(None);
        ws.execute(&doc, mk_core::Command::SetTitle { title: title.into() }, &mk_core::ExecOptions::new(Origin::User)).unwrap();
        let server = LiveServer::start(Arc::new(Console::new(ws.clone(), fonts())), &socket).unwrap();
        (ws, doc, server)
    };
    let (_ws1, _d1, s1) = start("Первое");
    let mut auto = AutoBackend::new(socket.clone(), Console::new(Workspace::new(), fonts()));
    assert!(auto.call(ToolCall::new("read", json!({}))).text().contains("Первое"));

    drop(s1);
    let (_ws2, _d2, s2) = start("Второе");
    let out = auto.call(ToolCall::new("read", json!({})));
    assert!(!out.is_error && out.text().contains("Второе") && out.text().contains("lost connection"), "{}", out.text());

    drop(s2);
    let (ws3, d3, _s3) = start("Третье");
    let out = auto.call(ToolCall::new("edit", json!({ "ops": [{ "op": "setTitle", "title": "Повтор" }] })));
    assert!(out.is_error, "{}", out.text());
    assert_eq!(ws3.summary(&d3).unwrap().title, "Третье", "правка не повторена молча");
}

/// Агент открывает файл, а `open()` висит (внешний диск, вопрос macOS о
/// доступе). Это подключение ждёт, а другое и окно работают как обычно.
#[test]
fn stuck_open_file_does_not_block_other_connections() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    // Канал без писателя: open() на чтение не возвращается, как при вопросе macOS.
    let pipe = dir.path().join("Внешний.mykey");
    assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let _server = LiveServer::start(Arc::new(Console::new(ws.clone(), fonts())), &socket).unwrap();

    let stuck = {
        let (socket, pipe) = (socket.clone(), pipe.clone());
        std::thread::spawn(move || {
            let mut client = LiveClient::connect(&socket).unwrap();
            client.call(ToolCall::new("open_document", json!({ "path": pipe.to_string_lossy() })))
        })
    };
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(!stuck.is_finished(), "открытие висит в open()");

    let (tx, rx) = std::sync::mpsc::channel();
    let other = socket.clone();
    std::thread::spawn(move || {
        let mut client = LiveClient::connect(&other).unwrap();
        let listed = client.call(ToolCall::new("list_documents", json!({})));
        let edited = client.call(ToolCall::new("edit", json!({ "ops": [{ "op": "addSlide", "title": "Пока открытие висит" }] })));
        let _ = tx.send((listed.is_error, edited.is_error, edited.text()));
    });
    let (list_failed, edit_failed, text) = rx.recv_timeout(std::time::Duration::from_secs(3)).expect("другое подключение ответило, пока open() висит");
    assert!(!list_failed && !edit_failed, "{text}");
    assert_eq!(ws.summary(&doc).unwrap().slide_count, 2);
    assert_eq!(ws.documents().len(), 1, "окно видит документы");

    // Диск ответил: канал открыли на запись и закрыли — открытие кончается ошибкой.
    drop(std::fs::OpenOptions::new().write(true).open(&pipe).unwrap());
    let out = stuck.join().unwrap();
    assert!(out.is_error, "пустой канал — не презентация: {}", out.text());
}
