//! Свои «Стили линии», как «Новый набор параметров стиля» Keynote: обводка и тень линии
//! встают в сетку после стилей цветами акцента и хранятся в документе.
use mk_core::Command;

use super::EditCtx;
use crate::output::{AResult, AgentError};
use crate::values::Fields;

impl EditCtx<'_> {
    /// `addLineStyle {object, slide?}`: стиль линии — новым стилем в конец сетки.
    pub(super) fn add_line_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "object", "slide"])?;
        let (_, o) = self.object(f.get("object").ok_or_else(|| AgentError::new("'object' is required: the line whose look becomes a style"))?, f.get("slide"))?;
        let style = o.line_style().ok_or_else(|| AgentError::new(format!("addLineStyle takes a line or an open pen path, not {}", super::kind_name(&o.content))))?;
        let mut styles = self.theme().line_styles.clone();
        styles.push(style);
        self.push(Command::SetLineStyles { styles }).map(drop)
    }

    /// `deleteLineStyle {preset}`: убрать свой стиль; стили цветами акцента не удаляются.
    pub(super) fn delete_line_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "preset"])?;
        let mut styles = self.theme().line_styles.clone();
        let builtin = self.theme().line_style_grid().len() - styles.len();
        let range = || if styles.is_empty() { "the document has no own line styles".to_string() } else { format!("own line styles are {}..{}", builtin + 1, builtin + styles.len()) };
        let n = f.uint("preset")?.ok_or_else(|| AgentError::new(format!("'preset' is required; {}", range())))? as usize;
        if n <= builtin || n > builtin + styles.len() {
            return Err(AgentError::new(format!("'preset' {n} cannot be deleted: the theme's styles 1..{builtin} stay; {}", range())));
        }
        styles.remove(n - builtin - 1);
        self.push(Command::SetLineStyles { styles }).map(drop)
    }

    /// `updateLineStyle {preset, object, slide?}`: «Вновь определить стиль из выбранного» —
    /// свой стиль на своём месте берёт вид линии; стили цветами акцента не меняются.
    pub(super) fn update_line_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "preset", "object", "slide"])?;
        let mut styles = self.theme().line_styles.clone();
        let builtin = self.theme().line_style_grid().len() - styles.len();
        let range = || if styles.is_empty() { "the document has no own line styles".to_string() } else { format!("own line styles are {}..{}", builtin + 1, builtin + styles.len()) };
        let n = f.uint("preset")?.ok_or_else(|| AgentError::new(format!("'preset' is required; {}", range())))? as usize;
        if n <= builtin || n > builtin + styles.len() {
            return Err(AgentError::new(format!("'preset' {n} cannot be redefined: the theme's styles 1..{builtin} stay; {}", range())));
        }
        let (_, o) = self.object(f.get("object").ok_or_else(|| AgentError::new("'object' is required: the line whose look the style takes"))?, f.get("slide"))?;
        let style = o.line_style().ok_or_else(|| AgentError::new(format!("updateLineStyle takes a line or an open pen path, not {}", super::kind_name(&o.content))))?;
        styles[n - builtin - 1] = style;
        self.push(Command::SetLineStyles { styles }).map(drop)
    }
}
