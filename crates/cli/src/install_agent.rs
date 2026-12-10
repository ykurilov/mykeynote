//! `mykeynote install-agent [папка]` — рабочая папка исполнителя MyKeynote вне проектов
//! (по умолчанию `~/.mykeynote/agent`). Основной агент сам презентации не правит: он
//! запускает в этой папке отдельного агента, у которого подключён MCP mykeynote.
//!
//! В папке: `.mcp.json` и `.claude/settings.json` (Claude Code), `.codex/config.toml`
//! (Codex) с сервером mykeynote полным путём к команде, и инструкция исполнителя
//! в CLAUDE.md и AGENTS.md. Чужие серверы и настройки остаются; повтор ничего не меняет.
use std::path::Path;

use indexmap::IndexMap;
use serde_json::value::{to_raw_value, RawValue};
use serde_json::{json, Value};
use toml_edit::{value, Array, DocumentMut, Item, Table};

const SERVER: &str = "mykeynote";

/// Что стало с одним файлом настроек.
#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    Created,
    Added,
    Updated,
    Unchanged,
}

/// Объект JSON, где чужие значения хранятся как есть: порядок ключей и их вид не меняются.
type RawObject = IndexMap<String, Box<RawValue>>;

fn parse_object(text: Option<&str>, what: &str) -> Result<RawObject, String> {
    match text {
        Some(t) if !t.trim().is_empty() => serde_json::from_str(t).map_err(|e| format!("{what} must hold a valid JSON object ({e}); fix it and run again")),
        _ => Ok(RawObject::new()),
    }
}

fn raw(v: &impl serde::Serialize) -> Box<RawValue> {
    to_raw_value(v).expect("JSON из serde_json")
}

fn object_text(o: &RawObject) -> String {
    let mut text = serde_json::to_string_pretty(o).expect("JSON из serde_json");
    text.push('\n');
    text
}

/// Новый текст `.mcp.json` с сервером mykeynote. `existing` — прежний текст файла.
pub fn merge_claude(existing: Option<&str>, command: &str) -> Result<(String, Change), String> {
    let mut root = parse_object(existing, ".mcp.json")?;
    let mut servers = match root.get("mcpServers") {
        Some(v) => serde_json::from_str::<RawObject>(v.get()).map_err(|_| ".mcp.json: \"mcpServers\" must be an object; fix it and run again")?,
        None => RawObject::new(),
    };
    let want = json!({"type": "stdio", "command": command, "args": ["mcp"]});
    let change = match servers.get(SERVER).map(|v| serde_json::from_str::<Value>(v.get())) {
        Some(Ok(old)) if old == want => return Ok((existing.unwrap_or_default().to_string(), Change::Unchanged)),
        Some(_) => Change::Updated,
        None if existing.is_none() => Change::Created,
        None => Change::Added,
    };
    servers.insert(SERVER.into(), raw(&want));
    root.insert("mcpServers".into(), raw(&servers));
    Ok((object_text(&root), change))
}

/// Новый текст `.codex/config.toml` с `[mcp_servers.mykeynote]`; оформление и комментарии файла сохраняются.
pub fn merge_codex(existing: Option<&str>, command: &str) -> Result<(String, Change), String> {
    let mut doc = existing.unwrap_or_default().parse::<DocumentMut>().map_err(|e| format!(".codex/config.toml is not valid TOML ({e}); fix it and run again"))?;
    let servers = doc.entry("mcp_servers").or_insert_with(|| {
        let mut t = Table::new();
        t.set_implicit(true);
        Item::Table(t)
    });
    let servers = servers.as_table_like_mut().ok_or(".codex/config.toml: mcp_servers must be a table; fix it and run again")?;
    let same = servers.get(SERVER).and_then(Item::as_table_like).is_some_and(|t| {
        t.get("command").and_then(Item::as_str) == Some(command)
            && t.get("args").and_then(Item::as_array).is_some_and(|a| a.len() == 1 && a.get(0).and_then(|v| v.as_str()) == Some("mcp"))
    });
    if same {
        return Ok((existing.unwrap_or_default().to_string(), Change::Unchanged));
    }
    let change = match (existing, servers.contains_key(SERVER)) {
        (_, true) => Change::Updated,
        (None, false) => Change::Created,
        (Some(_), false) => Change::Added,
    };
    let mut table = Table::new();
    table.insert("command", value(command));
    table.insert("args", value(Array::from_iter(["mcp"])));
    servers.insert(SERVER, Item::Table(table));
    Ok((doc.to_string(), change))
}

/// Разрешить серверу из `.mcp.json` запускаться и его инструментам работать без вопросов —
/// только в папке исполнителя (`.claude/settings.json`), не в глобальных настройках.
pub fn merge_claude_settings(existing: Option<&str>) -> Result<(String, Change), String> {
    let mut root = parse_object(existing, ".claude/settings.json")?;
    let mut changed = false;
    let mut add = |list: Option<&Box<RawValue>>, item: &str, name: &str| -> Result<Box<RawValue>, String> {
        let mut list: Vec<Box<RawValue>> = match list {
            Some(v) => serde_json::from_str(v.get()).map_err(|_| format!(".claude/settings.json: \"{name}\" must be an array; fix it and run again"))?,
            None => Vec::new(),
        };
        if !list.iter().any(|v| serde_json::from_str::<Value>(v.get()).is_ok_and(|v| v == item)) {
            list.push(raw(&item));
            changed = true;
        }
        Ok(raw(&list))
    };
    let servers = add(root.get("enabledMcpjsonServers"), SERVER, "enabledMcpjsonServers")?;
    let mut permissions = match root.get("permissions") {
        Some(v) => serde_json::from_str::<RawObject>(v.get()).map_err(|_| ".claude/settings.json: \"permissions\" must be an object; fix it and run again")?,
        None => RawObject::new(),
    };
    let allow = add(permissions.get("allow"), "mcp__mykeynote", "permissions.allow")?;
    if !changed {
        return Ok((existing.unwrap_or_default().to_string(), Change::Unchanged));
    }
    root.insert("enabledMcpjsonServers".into(), servers);
    permissions.insert("allow".into(), allow);
    root.insert("permissions".into(), raw(&permissions));
    Ok((object_text(&root), if existing.is_none() { Change::Created } else { Change::Added }))
}

/// Инструкция исполнителя (CLAUDE.md и AGENTS.md) с полным путём к команде.
pub fn executor_instructions(command: &str) -> String {
    include_str!("executor.md").replace("MYKEYNOTE_COMMAND", command)
}

/// Папка исполнителя по умолчанию: `~/.mykeynote/agent`.
pub fn default_dir() -> Result<std::path::PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("HOME is not set; pass the folder: mykeynote install-agent <folder>")?;
    Ok(std::path::PathBuf::from(home).join(".mykeynote").join("agent"))
}

/// Создать или обновить папку исполнителя `dir`; вернуть отчёт для человека.
pub fn install_agent(dir: &Path, command: &str) -> Result<String, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let read = |p: &Path| match std::fs::read_to_string(p) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {}: {e}", p.display())),
    };
    let text_file = |p: &Path, want: String| -> Result<(String, Change), String> {
        Ok(match read(p)? {
            Some(old) if old == want => (old, Change::Unchanged),
            Some(_) => (want, Change::Updated),
            None => (want, Change::Created),
        })
    };
    let paths = [dir.join(".mcp.json"), dir.join(".claude").join("settings.json"), dir.join(".codex").join("config.toml"), dir.join("CLAUDE.md"), dir.join("AGENTS.md")];
    // Сначала посчитать все файлы, потом писать: ошибка в одном не оставит половину сделанной.
    let instructions = executor_instructions(command);
    let planned = [
        merge_claude(read(&paths[0])?.as_deref(), command)?,
        merge_claude_settings(read(&paths[1])?.as_deref())?,
        merge_codex(read(&paths[2])?.as_deref(), command)?,
        text_file(&paths[3], instructions.clone())?,
        text_file(&paths[4], instructions)?,
    ];
    let mut lines = vec![format!("MyKeynote executor folder: {}", dir.display()), format!("MCP server \"mykeynote\" → {command} mcp")];
    for (path, (text, change)) in paths.iter().zip(planned) {
        if change != Change::Unchanged {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
            }
            std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        }
        let what = match change {
            Change::Created => "created",
            Change::Added => "added mykeynote",
            Change::Updated => "updated",
            Change::Unchanged => "already set, nothing changed",
        };
        let name = path.strip_prefix(dir).unwrap_or(path).display().to_string();
        lines.push(format!("  {name} — {what}"));
    }
    lines.push("Start the executor agent with this folder as its working directory; a session started before a change here needs a restart to load the mykeynote tools.".into());
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CMD: &str = "/Users/u/Applications/MyKeynote.app/Contents/MacOS/mykeynote";

    #[test]
    fn claude_new_file_gets_the_server_with_full_path() {
        let (text, change) = merge_claude(None, CMD).unwrap();
        assert_eq!(change, Change::Created);
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["mcpServers"]["mykeynote"], json!({"type": "stdio", "command": CMD, "args": ["mcp"]}));
    }

    #[test]
    fn claude_keeps_other_servers_and_settings() {
        let old = r#"{"mcpServers":{"keynote":{"type":"stdio","command":"/bin/sh","args":["-c","x"]}},"other":1}"#;
        let (text, change) = merge_claude(Some(old), CMD).unwrap();
        assert_eq!(change, Change::Added);
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["mcpServers"]["keynote"]["command"], "/bin/sh");
        assert_eq!(v["other"], 1);
        assert_eq!(v["mcpServers"]["mykeynote"]["command"], CMD);
    }

    #[test]
    fn claude_second_run_changes_nothing_and_old_path_is_updated() {
        let (first, _) = merge_claude(None, CMD).unwrap();
        let (again, change) = merge_claude(Some(&first), CMD).unwrap();
        assert_eq!(change, Change::Unchanged);
        assert_eq!(again, first);
        let (moved, change) = merge_claude(Some(&first), "/new/mykeynote").unwrap();
        assert_eq!(change, Change::Updated);
        assert!(moved.contains("/new/mykeynote") && !moved.contains(CMD));
    }

    #[test]
    fn claude_broken_file_is_an_error_not_overwritten() {
        assert!(merge_claude(Some("{oops"), CMD).unwrap_err().contains("valid JSON object"));
        assert!(merge_claude(Some("[1]"), CMD).is_err());
    }

    #[test]
    fn json_settings_keep_the_order_and_look_of_other_keys() {
        let old = "{\n  \"zeta\": {\"keep\":   [3, 1]},\n  \"mcpServers\": {\"b\": {\"command\": \"b\"}, \"a\": {\"command\": \"a\"}},\n  \"alpha\": 2\n}";
        let (text, _) = merge_claude(Some(old), CMD).unwrap();
        let at = |k: &str| text.find(k).unwrap_or_else(|| panic!("нет {k} в {text}"));
        assert!(at("zeta") < at("mcpServers") && at("mcpServers") < at("alpha"), "{text}");
        assert!(at("\"b\"") < at("\"a\"") && at("\"a\"") < at("mykeynote"), "{text}");
        assert!(text.contains("{\"keep\":   [3, 1]}"), "чужое значение слово в слово: {text}");
        let old = r#"{"zeta":1,"permissions":{"deny":["x"],"allow":["b","a"]},"alpha":2}"#;
        let (text, _) = merge_claude_settings(Some(old)).unwrap();
        assert!(text.find("zeta").unwrap() < text.find("permissions").unwrap() && text.find("permissions").unwrap() < text.find("alpha").unwrap(), "{text}");
        assert!(text.find("deny").unwrap() < text.find("allow").unwrap(), "{text}");
    }

    #[test]
    fn codex_new_file_gets_the_server_table() {
        let (text, change) = merge_codex(None, CMD).unwrap();
        assert_eq!(change, Change::Created);
        let doc: DocumentMut = text.parse().unwrap();
        assert_eq!(doc["mcp_servers"]["mykeynote"]["command"].as_str(), Some(CMD));
        assert_eq!(doc["mcp_servers"]["mykeynote"]["args"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect::<Vec<_>>(), ["mcp"]);
        assert!(text.contains("[mcp_servers.mykeynote]"), "отдельная таблица, без пустой [mcp_servers]: {text}");
        assert!(!text.contains("[mcp_servers]\n"), "{text}");
    }

    #[test]
    fn codex_keeps_comments_settings_and_other_servers() {
        let old = "# мои настройки\nmodel = \"x\"\n\n[mcp_servers.keynote]\ncommand = \"/bin/sh\" # оболочка\nargs = [\"-c\", \"y\"]\n";
        let (text, change) = merge_codex(Some(old), CMD).unwrap();
        assert_eq!(change, Change::Added);
        assert!(text.starts_with(old), "прежний текст не тронут:\n{text}");
        let doc: DocumentMut = text.parse().unwrap();
        assert_eq!(doc["mcp_servers"]["mykeynote"]["command"].as_str(), Some(CMD));
        assert_eq!(doc["model"].as_str(), Some("x"));
    }

    #[test]
    fn codex_second_run_changes_nothing_and_old_path_is_updated() {
        let (first, _) = merge_codex(None, CMD).unwrap();
        let (again, change) = merge_codex(Some(&first), CMD).unwrap();
        assert_eq!(change, Change::Unchanged);
        assert_eq!(again, first);
        let (moved, change) = merge_codex(Some(&first), "/new/mykeynote").unwrap();
        assert_eq!(change, Change::Updated);
        assert!(moved.contains("/new/mykeynote") && !moved.contains(CMD));
        assert_eq!(moved.matches("[mcp_servers.mykeynote]").count(), 1);
    }

    #[test]
    fn codex_broken_file_is_an_error() {
        assert!(merge_codex(Some("model = "), CMD).unwrap_err().contains("not valid TOML"));
    }

    #[test]
    fn claude_settings_enable_the_server_and_its_tools_and_keep_the_rest() {
        let (text, change) = merge_claude_settings(None).unwrap();
        assert_eq!(change, Change::Created);
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["enabledMcpjsonServers"], json!(["mykeynote"]));
        assert_eq!(v["permissions"]["allow"], json!(["mcp__mykeynote"]));
        let old = r#"{"model":"x","enabledMcpjsonServers":["a"],"permissions":{"allow":["Bash(ls)"],"deny":["Read(.env)"]}}"#;
        let (text, change) = merge_claude_settings(Some(old)).unwrap();
        assert_eq!(change, Change::Added);
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["model"], "x");
        assert_eq!(v["enabledMcpjsonServers"], json!(["a", "mykeynote"]));
        assert_eq!(v["permissions"]["allow"], json!(["Bash(ls)", "mcp__mykeynote"]));
        assert_eq!(v["permissions"]["deny"], json!(["Read(.env)"]));
        let (again, change) = merge_claude_settings(Some(&text)).unwrap();
        assert_eq!(change, Change::Unchanged);
        assert_eq!(again, text);
        assert!(merge_claude_settings(Some("{oops")).is_err());
    }

    #[test]
    fn executor_instructions_name_the_tools_and_the_full_command() {
        let text = executor_instructions(CMD);
        assert!(text.contains("mcp__mykeynote__"), "{text}");
        assert!(text.contains(&format!("`{CMD} <tool>")), "{text}");
        assert!(!text.contains("MYKEYNOTE_COMMAND"));
        for part in ["## Modes", "## Work loop", "## Contracts", "## Report"] {
            assert!(text.contains(part), "нет раздела {part}");
        }
    }

    #[test]
    fn install_agent_creates_the_folder_and_second_run_changes_nothing() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("agent");
        let report = install_agent(&dir, CMD).unwrap();
        for f in [".mcp.json", ".claude/settings.json", ".codex/config.toml", "CLAUDE.md", "AGENTS.md"] {
            assert!(dir.join(f).exists(), "нет {f}");
        }
        assert!(report.contains(&dir.display().to_string()), "отчёт называет папку: {report}");
        assert_eq!(std::fs::read_to_string(dir.join("CLAUDE.md")).unwrap(), std::fs::read_to_string(dir.join("AGENTS.md")).unwrap());
        let again = install_agent(&dir, CMD).unwrap();
        assert_eq!(again.matches("nothing changed").count(), 5, "{again}");
        // Команда переехала — путь обновляется везде.
        let moved = install_agent(&dir, "/new/mykeynote").unwrap();
        assert_eq!(moved.matches("nothing changed").count(), 1, "только settings.json без пути: {moved}");
        assert!(std::fs::read_to_string(dir.join("AGENTS.md")).unwrap().contains("/new/mykeynote"));
    }

    #[test]
    fn install_agent_with_one_broken_file_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".mcp.json"), "{oops").unwrap();
        assert!(install_agent(dir.path(), CMD).is_err());
        assert!(!dir.path().join(".codex").exists());
        assert!(!dir.path().join("CLAUDE.md").exists());
        assert_eq!(std::fs::read_to_string(dir.path().join(".mcp.json")).unwrap(), "{oops");
    }
}
