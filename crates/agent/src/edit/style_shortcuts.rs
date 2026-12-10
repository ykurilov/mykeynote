//! «Сочетание клавиш» в меню «>» стиля Keynote: F1–F8 у стиля абзаца, символов или списка.
use mk_core::Command;
use mk_model::*;

use super::EditCtx;
use crate::output::{AResult, AgentError};
use crate::values::Fields;

impl EditCtx<'_> {
    /// `setStyleShortcut {kind: paragraph|char|list, style, key: "F1".."F8"|"none"}`.
    pub(super) fn set_style_shortcut(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "kind", "style", "key"])?;
        let kind = match f.req_str("kind")? {
            "paragraph" => StyleKind::Paragraph,
            "char" => StyleKind::Character,
            "list" => StyleKind::List,
            k => return Err(AgentError::new(format!("bad kind '{k}': paragraph, char or list"))),
        };
        let style = f.req_str("style")?.to_string();
        let key = parse_key(f.req_str("key")?)?;
        self.push(Command::SetStyleShortcut { kind, style, key }).map(drop)
    }
}

fn parse_key(key: &str) -> AResult<Option<u8>> {
    if key.eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    key.strip_prefix(['F', 'f'])
        .and_then(|n| n.parse::<u8>().ok())
        .filter(|n| STYLE_SHORTCUT_KEYS.contains(n))
        .map(Some)
        .ok_or_else(|| AgentError::new(format!("bad key '{key}': F1..F8 or none")))
}
