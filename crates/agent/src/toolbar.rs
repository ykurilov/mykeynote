//! Набор кнопок панели инструментов окна, как «Вид › Настроить панель инструментов…»
//! у Keynote. Набор один на всю программу и хранится в её настройках, поэтому
//! инструмент `toolbar` работает только с открытым приложением ([`ToolbarHost`]).
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::output::{AResult, AgentError, ToolOutput};
use crate::values::Fields;

/// Объекты окна настройки Keynote в его порядке (подписи — в `app/src/editor/logic/toolbarSet.ts`).
pub const TOOLBAR_ITEMS: [&str; 48] = [
    "view", "zoom", "addSlide", "play", "table", "chart", "text", "shape", "media", "comment", "share", "inspector",
    "playWindow", "rehearse", "objectList", "layouts", "skip", "record", "forward", "backward", "front", "back", "flipH", "flipV",
    "group", "ungroup", "fontBigger", "fontSmaller", "superscript", "subscript", "outdent", "indent", "connect", "copyStyle", "pasteStyle", "guides", "mask",
    "removeBackground", "lock", "unlock", "fonts", "link", "imageAdjust", "find", "print", "colors", "space", "flexSpace",
];

/// Пробелы ставятся сколько угодно раз, остальное — по одному.
const SPACES: [&str; 2] = ["space", "flexSpace"];

pub const DEFAULT_ITEMS: [&str; 16] = [
    "view", "zoom", "addSlide", "flexSpace", "play", "flexSpace", "table", "chart", "text", "shape", "media", "comment", "flexSpace", "share", "flexSpace", "inspector",
];

/// «Показывать» у Keynote: «Значок и текст» и «Только значок».
const DISPLAYS: [&str; 2] = ["iconAndText", "icon"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolbarSetup {
    pub items: Vec<String>,
    pub display: String,
}

impl Default for ToolbarSetup {
    fn default() -> Self {
        Self { items: DEFAULT_ITEMS.map(str::to_string).to_vec(), display: DISPLAYS[0].into() }
    }
}

impl ToolbarSetup {
    /// Набор из файла настроек: неизвестное выброшено, обычные кнопки — по одной; испорченный — по умолчанию.
    pub fn from_saved(v: &Value) -> Self {
        let Ok(raw) = serde_json::from_value::<ToolbarSetup>(v.clone()) else { return Self::default() };
        let mut items: Vec<String> = Vec::new();
        for id in raw.items {
            if TOOLBAR_ITEMS.contains(&id.as_str()) && (SPACES.contains(&id.as_str()) || !items.contains(&id)) {
                items.push(id);
            }
        }
        let display = if DISPLAYS.contains(&raw.display.as_str()) { raw.display } else { DISPLAYS[0].into() };
        Self { items, display }
    }
}

/// Настройки панели у приложения.
pub trait ToolbarHost: Send + Sync {
    fn toolbar(&self) -> ToolbarSetup;
    fn set_toolbar(&self, setup: ToolbarSetup) -> Result<(), String>;
}

const NO_APP: &str = "toolbar needs the MyKeynote app: the toolbar belongs to its windows. Open MyKeynote and call toolbar again";

pub(crate) fn toolbar(host: Option<&dyn ToolbarHost>, f: &Fields) -> AResult<ToolOutput> {
    f.allow(&["action", "items", "display"])?;
    let host = host.ok_or_else(|| AgentError::new(NO_APP))?;
    let action = f.str("action")?.unwrap_or("get");
    let setup = match action {
        "get" => {
            if f.has("items") || f.has("display") {
                return Err(AgentError::new("toolbar get takes no items or display; use set"));
            }
            host.toolbar()
        }
        "reset" => {
            if f.has("items") || f.has("display") {
                return Err(AgentError::new("toolbar reset takes no items or display"));
            }
            let setup = ToolbarSetup::default();
            host.set_toolbar(setup.clone()).map_err(AgentError::new)?;
            setup
        }
        "set" => {
            let mut setup = host.toolbar();
            if let Some(items) = f.get("items") {
                setup.items = checked_items(items)?;
            }
            if let Some(display) = f.str("display")? {
                if !DISPLAYS.contains(&display) {
                    return Err(AgentError::new(format!("display '{display}': use {}", DISPLAYS.join(", "))));
                }
                setup.display = display.into();
            }
            if !f.has("items") && !f.has("display") {
                return Err(AgentError::new("toolbar set needs items and/or display"));
            }
            host.set_toolbar(setup.clone()).map_err(AgentError::new)?;
            setup
        }
        other => return Err(AgentError::new(format!("action '{other}': use get, set or reset"))),
    };
    Ok(ToolOutput::text_only(describe(&setup)))
}

fn checked_items(v: &Value) -> AResult<Vec<String>> {
    let list = v.as_array().ok_or_else(|| AgentError::new("'items' must be an array of item ids"))?;
    let mut items: Vec<String> = Vec::new();
    for id in list {
        let id = id.as_str().ok_or_else(|| AgentError::new("'items' must be an array of item ids"))?;
        if !TOOLBAR_ITEMS.contains(&id) {
            return Err(AgentError::new(format!("unknown toolbar item '{id}'; items: {}", TOOLBAR_ITEMS.join(", "))));
        }
        if !SPACES.contains(&id) && items.iter().any(|i| i == id) {
            return Err(AgentError::new(format!("'{id}' twice: only space and flexSpace may repeat")));
        }
        items.push(id.into());
    }
    Ok(items)
}

fn describe(s: &ToolbarSetup) -> String {
    format!("display: {}\nitems: {}", s.display, s.items.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn saved_setup_is_cleaned() {
        let s = ToolbarSetup::from_saved(&json!({ "items": ["view", "nope", "view", "space", "space"], "display": "icon" }));
        assert_eq!(s.items, ["view", "space", "space"]);
        assert_eq!(s.display, "icon");
        assert_eq!(ToolbarSetup::from_saved(&json!(42)), ToolbarSetup::default());
        assert_eq!(ToolbarSetup::from_saved(&json!({ "items": [], "display": "big" })).display, "iconAndText");
    }

    struct FakeHost(std::sync::Mutex<ToolbarSetup>);
    impl ToolbarHost for FakeHost {
        fn toolbar(&self) -> ToolbarSetup {
            self.0.lock().unwrap().clone()
        }
        fn set_toolbar(&self, setup: ToolbarSetup) -> Result<(), String> {
            *self.0.lock().unwrap() = setup;
            Ok(())
        }
    }

    fn run(host: &FakeHost, args: Value) -> AResult<ToolOutput> {
        toolbar(Some(host), &Fields::of(&args, "arguments")?)
    }

    #[test]
    fn agent_sets_and_resets_the_toolbar() {
        let host = FakeHost(Default::default());
        run(&host, json!({ "action": "set", "items": ["view", "group", "flexSpace", "flexSpace", "inspector"], "display": "icon" })).unwrap();
        assert_eq!(host.toolbar().items, ["view", "group", "flexSpace", "flexSpace", "inspector"]);
        assert_eq!(host.toolbar().display, "icon");
        assert!(run(&host, json!({ "action": "set", "items": ["view", "view"] })).is_err());
        assert!(run(&host, json!({ "action": "set", "items": ["nope"] })).is_err());
        assert!(run(&host, json!({ "action": "set" })).is_err());
        run(&host, json!({ "action": "reset" })).unwrap();
        assert_eq!(host.toolbar(), ToolbarSetup::default());
        assert!(toolbar(None, &Fields::of(&json!({}), "arguments").unwrap()).is_err());
    }

    #[test]
    fn default_set_is_from_the_catalog() {
        assert!(DEFAULT_ITEMS.iter().all(|i| TOOLBAR_ITEMS.contains(i)));
    }
}
