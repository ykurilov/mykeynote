//! Команда `mykeynote`: с файлом без окна и с запущенным приложением.
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::Arc;

use mk_agent::ipc::LiveServer;
use mk_agent::Console;
use mk_core::Workspace;
use mk_render::FontLibrary;

fn mykeynote(cwd: &Path, socket: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mykeynote")).args(args).current_dir(cwd).env("MYKEYNOTE_SOCKET", socket).output().unwrap()
}

fn ok(out: &Output) -> String {
    assert!(out.status.success(), "ошибка: {}\n{}", String::from_utf8_lossy(&out.stderr), String::from_utf8_lossy(&out.stdout));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn err(out: &Output) -> String {
    assert!(!out.status.success(), "ожидалась ошибка, а вышло: {}", String::from_utf8_lossy(&out.stdout));
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn works_with_file_when_app_is_closed() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let socket = d.join("none.sock");

    ok(&mykeynote(d, &socket, &["new_document", "--path", "deck.mykey", "--title", "Доклад"]));
    assert!(d.join("deck.mykey").exists());

    ok(&mykeynote(d, &socket, &["edit", "--file", "deck.mykey", r#"{"ops":[{"op":"addSlide","layout":"title-body","title":"Цели","body":"Рост"}]}"#]));
    let outline = ok(&mykeynote(d, &socket, &["read", "--file", "deck.mykey"]));
    assert!(outline.contains("Цели") && outline.contains("Доклад"), "правка сохранена в файл: {outline}");

    ok(&mykeynote(d, &socket, &["snapshot", "--file", "deck.mykey", "--slide", "2", "--path", "s2.png"]));
    assert!(d.join("s2.png").exists());

    let e = err(&mykeynote(d, &socket, &["undo", "--file", "deck.mykey"]));
    assert!(e.contains("app"), "объясняет, что отмена между вызовами работает только с приложением: {e}");
}

#[test]
fn without_app_and_file_explains_options() {
    let dir = tempfile::tempdir().unwrap();
    let e = err(&mykeynote(dir.path(), &dir.path().join("none.sock"), &["read"]));
    assert!(e.contains("--file") && e.contains("MyKeynote"), "{e}");
}

#[test]
fn edits_live_app_through_socket() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agent.sock");
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let _server = LiveServer::start(Arc::new(Console::new(ws.clone(), Arc::new(FontLibrary::bundled_only()))), &socket).unwrap();

    ok(&mykeynote(dir.path(), &socket, &["edit", r#"{"ops":[{"op":"addSlide","title":"Живой"}]}"#]));
    assert_eq!(ws.summary(&doc).unwrap().slide_count, 2);
    ok(&mykeynote(dir.path(), &socket, &["undo"]));
    assert_eq!(ws.summary(&doc).unwrap().slide_count, 1, "отмена между вызовами работает в приложении");

    // Снимок по умолчанию сохраняется в текущую папку.
    let out = ok(&mykeynote(dir.path(), &socket, &["snapshot", "--slide", "1"]));
    assert!(dir.path().join("slide-1.png").exists(), "{out}");
}

#[test]
fn ops_can_come_from_stdin() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let socket = d.join("none.sock");
    ok(&mykeynote(d, &socket, &["new_document", "--path", "deck.mykey"]));
    let mut child = Command::new(env!("CARGO_BIN_EXE_mykeynote"))
        .args(["edit", "--file", "deck.mykey", "-"])
        .current_dir(d)
        .env("MYKEYNOTE_SOCKET", &socket)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(r#"{"ops":[{"op":"setTitle","title":"Из stdin"}]}"#.as_bytes()).unwrap();
    ok(&child.wait_with_output().unwrap());
    assert!(ok(&mykeynote(d, &socket, &["list_documents", "--file", "deck.mykey"])).contains("Из stdin"));
}

#[test]
fn help_takes_a_bare_topic_and_bad_json_hints_at_flags() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let socket = d.join("none.sock");
    assert!(ok(&mykeynote(d, &socket, &["help", "tables"])).contains("addTable"));
    let h = ok(&mykeynote(d, &socket, &["snapshot", "--help"]));
    assert!(h.contains("slide-N.png") && h.contains("\"slides\""), "{h}");
    // Читатель закрыл трубу раньше времени (`| head`): тихий выход, без паники.
    let mut child = Command::new(env!("CARGO_BIN_EXE_mykeynote")).args(["help", "--topic", "text"]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    drop(child.stdout.take());
    let out = child.wait_with_output().unwrap();
    assert!(!String::from_utf8_lossy(&out.stderr).contains("panicked"), "{}", String::from_utf8_lossy(&out.stderr));
    let e = err(&mykeynote(d, &socket, &["read", "slides"]));
    assert!(e.contains("--key value"), "{e}");
}

#[test]
fn tools_command_lists_tools() {
    let dir = tempfile::tempdir().unwrap();
    let out = ok(&mykeynote(dir.path(), &dir.path().join("none.sock"), &["tools"]));
    assert!(out.contains("edit") && out.contains("snapshot"), "{out}");
}

#[test]
fn mcp_subcommand_speaks_json_rpc() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_mykeynote"))
        .arg("mcp")
        .current_dir(dir.path())
        .env("MYKEYNOTE_SOCKET", dir.path().join("none.sock"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2025-06-18","capabilities":{{}},"clientInfo":{{"name":"t","version":"0"}}}}}}"#).unwrap();
    writeln!(stdin, r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list"}}"#).unwrap();
    drop(stdin);
    let out = ok(&child.wait_with_output().unwrap());
    let lines: Vec<serde_json::Value> = out.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[1]["result"]["tools"].as_array().unwrap().len() >= 10);
}

#[test]
fn password_on_file_set_used_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let socket = d.join("none.sock");
    ok(&mykeynote(d, &socket, &["new_document", "--path", "deck.mykey", "--title", "Тайна"]));

    ok(&mykeynote(d, &socket, &["set_password", "--file", "deck.mykey", "--password", "secret", "--hint", "кот"]));
    let e = err(&mykeynote(d, &socket, &["read", "--file", "deck.mykey"]));
    assert!(e.contains("password") && e.contains("кот"), "просит пароль и даёт подсказку: {e}");
    let e = err(&mykeynote(d, &socket, &["read", "--file", "deck.mykey", "--password", "bad"]));
    assert!(e.contains("wrong password"), "{e}");
    let outline = ok(&mykeynote(d, &socket, &["read", "--file", "deck.mykey", "--password", "secret"]));
    assert!(outline.contains("Тайна") && outline.contains("password-protected"), "{outline}");

    ok(&mykeynote(d, &socket, &["set_password", "--file", "deck.mykey", "--password", "", "--oldPassword", "secret"]));
    let outline = ok(&mykeynote(d, &socket, &["read", "--file", "deck.mykey"]));
    assert!(!outline.contains("password-protected"), "{outline}");
}

#[test]
fn file_type_package_on_file() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let socket = d.join("none.sock");
    ok(&mykeynote(d, &socket, &["new_document", "--path", "deck.mykey", "--title", "Пакет"]));
    ok(&mykeynote(d, &socket, &["set_file_type", "--file", "deck.mykey", "--type", "package"]));
    assert!(d.join("deck.mykey").is_dir(), "файл стал пакетом");
    let outline = ok(&mykeynote(d, &socket, &["edit", "--file", "deck.mykey", r#"{"ops":[{"op":"addSlide","title":"Два"}]}"#]));
    assert!(d.join("deck.mykey").is_dir(), "правка пакет не разворачивает: {outline}");
    ok(&mykeynote(d, &socket, &["set_file_type", "--file", "deck.mykey", "--type", "singleFile"]));
    assert!(d.join("deck.mykey").is_file(), "снова один файл");
}

#[test]
fn help_topics_fonts_and_import_work_without_app() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let socket = d.join("none.sock");
    assert!(ok(&mykeynote(d, &socket, &["help"])).contains("mykeynote tools"));
    assert!(ok(&mykeynote(d, &socket, &["help", "--topic", "tables"])).contains("insertRow"));
    assert!(ok(&mykeynote(d, &socket, &["fonts"])).contains(", "));

    ok(&mykeynote(d, &socket, &["new_document", "--path", "a.mykey", "--title", "Импорт"]));
    ok(&mykeynote(d, &socket, &["export", "--file", "a.mykey", "--path", "a.pptx"]));
    let e = err(&mykeynote(d, &socket, &["import", "--path", "a.pptx"]));
    assert!(e.contains("--saveAs"), "{e}");
    ok(&mykeynote(d, &socket, &["import", "--path", "a.pptx", "--saveAs", "b.mykey"]));
    assert!(ok(&mykeynote(d, &socket, &["read", "--file", "b.mykey"])).contains("Импорт"));
}

#[test]
fn install_agent_sets_up_the_executor_folder_with_full_command_path() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let home = d.join("home");
    std::fs::create_dir(&home).unwrap();
    let run = |args: &[&str]| Command::new(env!("CARGO_BIN_EXE_mykeynote")).args(args).current_dir(d).env("HOME", &home).env("MYKEYNOTE_SOCKET", d.join("none.sock")).output().unwrap();
    let out = ok(&run(&["install-agent"]));
    let agent = std::fs::canonicalize(home.join(".mykeynote/agent")).unwrap();
    assert!(out.contains(&agent.display().to_string()), "печатает папку: {out}");
    let exe = std::fs::canonicalize(env!("CARGO_BIN_EXE_mykeynote")).unwrap();
    let claude: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(agent.join(".mcp.json")).unwrap()).unwrap();
    assert_eq!(claude["mcpServers"]["mykeynote"]["command"], exe.to_string_lossy().as_ref());
    let codex = std::fs::read_to_string(agent.join(".codex/config.toml")).unwrap();
    assert!(codex.contains(&format!("command = \"{}\"", exe.display())), "{codex}");
    assert!(std::fs::read_to_string(agent.join("AGENTS.md")).unwrap().contains("mcp__mykeynote__"));
    let again = ok(&run(&["install-agent"]));
    assert_eq!(again.matches("nothing changed").count(), 5, "{again}");
    // Своя папка — аргументом.
    ok(&run(&["install-agent", "elsewhere"]));
    assert!(d.join("elsewhere/CLAUDE.md").exists());
}

#[test]
fn flags_are_never_taken_for_folders_and_help_shows_help() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let home = d.join("home");
    std::fs::create_dir(&home).unwrap();
    let run = |args: &[&str]| Command::new(env!("CARGO_BIN_EXE_mykeynote")).args(args).current_dir(d).env("HOME", &home).env("MYKEYNOTE_SOCKET", d.join("none.sock")).stdin(Stdio::null()).output().unwrap();
    for help in ["--help", "-h"] {
        let out = ok(&run(&["install-agent", help]));
        assert!(out.contains("install-agent") && out.contains("~/.mykeynote/agent"), "{help}: {out}");
        let out = ok(&run(&["mcp", help]));
        assert!(out.contains("MCP"), "mcp {help}: {out}");
    }
    let e = err(&run(&["install-agent", "--force"]));
    assert!(e.contains("--force") && e.contains("install-agent --help"), "{e}");
    let e = err(&run(&["install-agent", "a", "b"]));
    assert!(e.contains("one folder"), "{e}");
    let e = err(&run(&["mcp", "--port"]));
    assert!(e.contains("--port"), "{e}");
    // Ничего не создано ни в текущей папке, ни в домашней.
    let created: Vec<_> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name()).filter(|n| n != "home").collect();
    assert!(created.is_empty(), "{created:?}");
    assert!(!home.join(".mykeynote").exists());
}

/// Текст, совпавший с подсказкой макета, в новом файле не пропадает при повторном открытии.
#[test]
fn text_equal_to_layout_prompt_survives_reopening_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let socket = d.join("none.sock");

    ok(&mykeynote(d, &socket, &["new_document", "--path", "deck.mykey", "--title", "Доклад"]));
    ok(&mykeynote(d, &socket, &["edit", "--file", "deck.mykey", r#"{"ops":[{"op":"addSlide","layout":"title-body","title":"Цели"}]}"#]));
    ok(&mykeynote(d, &socket, &["edit", "--file", "deck.mykey", r#"{"ops":[{"op":"setSlide","slide":2,"title":"Заголовок слайда"}]}"#]));
    let outline = ok(&mykeynote(d, &socket, &["read", "--file", "deck.mykey"]));
    assert!(outline.contains("Заголовок слайда"), "текст заголовка на месте после повторного открытия: {outline}");
}
