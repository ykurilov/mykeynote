//! `mykeynote` — пульт MyKeynote в терминале и сервер MCP (`mykeynote mcp`).
//!
//! Приложение открыто → команды идут в его окно. Закрыто → работа с файлом
//! `--file deck.mykey` напрямую: открыть, выполнить, сохранить.
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use serde_json::{json, Map, Value};

use mk_agent::ipc::default_socket_path;
use mk_agent::{mcp, tool_specs, AutoBackend, Backend, Console, ToolCall, ToolOutput};
use mk_core::Workspace;
use mk_render::FontLibrary;

mod install_agent;

const HELP: &str = "\
mykeynote — control MyKeynote presentations from a terminal or an AI agent

  mykeynote <tool> [JSON | -] [--key value …] [--file deck.mykey] [--doc ID]
  mykeynote tools        list tools and their arguments
  mykeynote mcp          run the MCP server on stdin/stdout
  mykeynote install-agent [folder]   create or update the MyKeynote executor folder
                         (default ~/.mykeynote/agent): MCP for Claude Code and Codex
                         plus the executor's instructions; prints the folder
  mykeynote help --topic tables   details of edit fields (topics: text, shapes, fill, builds, transitions, tables, layouts, show)

With the MyKeynote app running, commands change the open window live.
Without it, pass --file to work with a .mykey file directly (saved after each command).
JSON (or - to read it from stdin) gives the tool arguments; --key value adds one
argument (value parsed as JSON when possible).

  mykeynote list_documents
  mykeynote edit --file deck.mykey '{\"ops\":[{\"op\":\"addSlide\",\"title\":\"Hello\"}]}'
  mykeynote snapshot --slide 2 --path slide2.png

Password-protected file: add --password to any command. Set or remove the password:
  mykeynote set_password --file deck.mykey --password secret --hint \"pet name\"
  mykeynote set_password --file deck.mykey --password \"\" --oldPassword secret

Save as a package (a folder Finder shows as one file) or back as one file:
  mykeynote set_file_type --file deck.mykey --type package";

const MCP_HELP: &str = "\
mykeynote mcp — run the MyKeynote MCP server on stdin/stdout (JSON-RPC).
Agents start it themselves from their MCP settings; `mykeynote install-agent` writes them.";

const INSTALL_AGENT_HELP: &str = "\
mykeynote install-agent [folder] — create or update the MyKeynote executor folder.

The folder (default ~/.mykeynote/agent) gets the MyKeynote MCP for Claude Code
(.mcp.json, .claude/settings.json) and Codex (.codex/config.toml) with this command's
full path, plus the executor's instructions (CLAUDE.md, AGENTS.md). Other settings in
these files stay as they were. Running it again is safe. Prints the folder.";

/// Флаги команд без своих аргументов-флагов (`mcp`, `install-agent`): `--help`/`-h` —
/// справка, другой флаг или лишние слова — ошибка, чтобы флаг не стал именем папки.
/// `positional` — сколько обычных аргументов команда принимает.
fn subcommand_flags(argv: &[String], help: &str, positional: usize) -> Option<Result<String, String>> {
    let rest = &argv[1..];
    if rest.iter().any(|a| a == "--help" || a == "-h") {
        return Some(Ok(help.into()));
    }
    let name = &argv[0];
    if let Some(flag) = rest.iter().find(|a| a.starts_with('-')) {
        return Some(Err(format!("mykeynote {name}: unknown option '{flag}'; see `mykeynote {name} --help`")));
    }
    if rest.len() > positional {
        let wants = if positional == 1 { "one folder" } else { "no arguments" };
        return Some(Err(format!("mykeynote {name} takes {wants}; see `mykeynote {name} --help`")));
    }
    None
}

/// Аргументы, которые всегда строки (даже «2024» в названии).
const STRING_KEYS: &[&str] = &["path", "title", "theme", "label", "format", "detail", "doc", "password", "oldPassword", "hint", "saveAs", "family", "topic"];

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(text) => {
            // Читатель мог закрыть трубу раньше (`| head`): это не ошибка.
            if !text.is_empty() {
                let _ = writeln!(io::stdout(), "{text}");
            }
            ExitCode::SUCCESS
        }
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::FAILURE
        }
    }
}

fn backend() -> AutoBackend {
    mk_core::adopt_system_locale();
    // Без открытого приложения котировки АКЦИЯ грузит сама команда, только когда формула их просит.
    mk_core::start_quote_loading(|| {});
    let workspace = Workspace::new();
    workspace.set_versions_folder(mk_core::default_versions_folder());
    workspace.set_themes_folder(mk_core::default_themes_folder());
    workspace.set_shapes_folder(mk_core::default_shapes_folder());
    let console = Console::new(workspace, Arc::new(FontLibrary::with_system_fonts()));
    AutoBackend::new(default_socket_path(), console)
}

fn run(argv: Vec<String>) -> Result<String, String> {
    let Some(tool) = argv.first().cloned() else { return Ok(HELP.into()) };
    match tool.as_str() {
        // `help --topic tables` — справка по полям edit; просто `help` — эта подсказка.
        "help" if argv.len() > 1 => {}
        "help" | "--help" | "-h" => return Ok(HELP.into()),
        "mcp" => {
            if let Some(answer) = subcommand_flags(&argv, MCP_HELP, 0) {
                return answer;
            }
            let mut auto = backend();
            let stdin = io::stdin();
            mcp::serve(stdin.lock(), io::stdout().lock(), &mut auto).map_err(|e| format!("mcp: {e}"))?;
            return Ok(String::new());
        }
        "install-agent" => {
            if let Some(answer) = subcommand_flags(&argv, INSTALL_AGENT_HELP, 1) {
                return answer;
            }
            let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
            let dir = match argv.get(1) {
                Some(d) => cwd.join(d),
                None => install_agent::default_dir()?,
            };
            let exe = std::env::current_exe().and_then(|p| p.canonicalize()).map_err(|e| format!("cannot find the mykeynote command path: {e}"))?;
            std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
            let dir = dir.canonicalize().unwrap_or(dir);
            return install_agent::install_agent(&dir, &exe.to_string_lossy());
        }
        "tools" => {
            return Ok(tool_specs()
                .iter()
                .map(|s| format!("{}\n  {}\n  args: {}", s.name, s.description.replace('\n', "\n  "), s.input_schema["properties"]))
                .collect::<Vec<_>>()
                .join("\n\n"))
        }
        _ => {}
    }
    if !tool_specs().iter().any(|s| s.name == tool) {
        return Err(format!("unknown command '{tool}'; run `mykeynote tools` to list tools"));
    }
    // `mykeynote snapshot --help` — описание и поля одной команды.
    if argv[1..].iter().any(|a| a == "--help" || a == "-h") {
        let spec = tool_specs().into_iter().find(|s| s.name == tool).expect("команда проверена выше");
        let props = serde_json::to_string_pretty(&spec.input_schema["properties"]).unwrap_or_default();
        return Ok(format!("{}\n\nargs:\n{props}", spec.description));
    }
    let mut rest = argv[1..].to_vec();
    // `mykeynote help tables` — тема справки без флага.
    if tool == "help" && rest.first().is_some_and(|a| !a.starts_with('{') && !a.starts_with('-')) {
        let topic = rest.remove(0);
        rest.splice(0..0, ["--topic".to_string(), topic]);
    }
    let (mut args, file) = parse_args(&rest)?;
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    if tool == "snapshot" && !args.contains_key("path") {
        args.insert("path".into(), json!("."));
    }

    let mut auto = backend();
    let live = auto.is_live();
    let call = |auto: &mut AutoBackend, tool: &str, args: Map<String, Value>| auto.call(ToolCall::new(tool, Value::Object(args)).with_cwd(&cwd));

    let Some(file) = file else {
        if !live && !matches!(tool.as_str(), "new_document" | "list_documents" | "import" | "fonts" | "help") {
            return Err(format!("{}: start it to work live, or pass --file deck.mykey to work with a file directly", auto.offline_reason()));
        }
        if !live && tool == "new_document" && !args.contains_key("path") {
            return Err(format!("{}: pass --path deck.mykey to save the new presentation", auto.offline_reason()));
        }
        if !live && tool == "import" && !args.contains_key("saveAs") {
            return Err(format!("{}: pass --saveAs deck.mykey to save the imported presentation", auto.offline_reason()));
        }
        return finish(call(&mut auto, &tool, args));
    };

    let file = cwd.join(file).to_string_lossy().into_owned();
    // Пароль для открытия файла: у set_password это текущий (oldPassword),
    // у остальных команд — --password, которого сам инструмент не знает.
    let open_password = match tool.as_str() {
        "set_password" => args.get("oldPassword").cloned(),
        "open_document" => args.get("password").cloned(),
        _ => args.remove("password"),
    };
    let open_args = || {
        let mut a = Map::from_iter([("path".into(), json!(file))]);
        if let Some(p) = &open_password {
            a.insert("password".into(), p.clone());
        }
        a
    };
    if live {
        let opened = call(&mut auto, "open_document", open_args());
        if opened.is_error {
            return finish(opened);
        }
        args.insert("doc".into(), json!(file));
        return finish(call(&mut auto, &tool, args));
    }

    // Режим файла: открыть, выполнить, сохранить.
    if tool == "undo" || tool == "redo" || tool == "history" {
        return Err(format!(
            "{tool} between commands needs the MyKeynote app running (the history lives in the app). Without it, put all changes into one edit call, or use `mykeynote mcp`, which keeps history for the session"
        ));
    }
    let opened = call(&mut auto, "open_document", open_args());
    if opened.is_error {
        return finish(opened);
    }
    let out = call(&mut auto, &tool, args);
    if out.is_error {
        return finish(out);
    }
    let dirty = auto.local().workspace().documents().iter().any(|d| d.dirty);
    if dirty && tool != "save_document" && tool != "close_document" {
        let saved = call(&mut auto, "save_document", Map::new());
        if saved.is_error {
            return Err(format!("{}\n{}", out.text(), saved.text()));
        }
    }
    finish(out)
}

fn finish(out: ToolOutput) -> Result<String, String> {
    if out.is_error { Err(out.text()) } else { Ok(out.text()) }
}

/// JSON или `-`, затем `--key value`; `--file` отдельно.
fn parse_args(rest: &[String]) -> Result<(Map<String, Value>, Option<PathBuf>), String> {
    let mut args = Map::new();
    let mut file = None;
    let mut i = 0;
    while i < rest.len() {
        let a = &rest[i];
        if let Some(key) = a.strip_prefix("--") {
            let value = rest.get(i + 1).ok_or_else(|| format!("--{key} needs a value"))?;
            if key == "file" {
                file = Some(PathBuf::from(value));
            } else {
                let v = if STRING_KEYS.contains(&key) { json!(value) } else { serde_json::from_str(value).unwrap_or_else(|_| json!(value)) };
                args.insert(key.to_string(), v);
            }
            i += 2;
            continue;
        }
        let text = if a == "-" {
            let mut s = String::new();
            io::stdin().read_to_string(&mut s).map_err(|e| format!("cannot read stdin: {e}"))?;
            s
        } else {
            a.clone()
        };
        match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(m)) => args.extend(m),
            Ok(_) => return Err("arguments JSON must be an object, e.g. '{\"ops\":[…]}'".into()),
            Err(e) => return Err(format!("bad arguments JSON ({e}): pass one JSON object, or --key value pairs, e.g. `mykeynote help --topic text`")),
        }
        i += 1;
    }
    let _ = io::stdout().flush();
    Ok((args, file))
}
