//! Сетки стилей объектов, как контекстное меню плитки Keynote: «Новый набор параметров стиля»,
//! «Вновь определить стиль из выбранного», «Удалить стиль» — у стилей темы и у своих стилей документа.
use mk_core::Command;
use mk_model::{ObjectStyleGrid, SlideObject};

use super::EditCtx;
use crate::output::{AResult, AgentError};
use crate::values::Fields;

const GRIDS: &str = "a shape, text box, image, line or open pen path";

impl EditCtx<'_> {
    /// `addStyle {object, slide?}`: вид объекта — новым своим стилем в конец его сетки.
    pub(super) fn add_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "object", "slide"])?;
        let (grid, style) = self.grid_style_of(f)?;
        let mut own = self.theme().own_styles(grid).to_vec();
        own.push(style);
        self.push(Command::SetObjectStyles { grid, own: true, styles: own }).map(drop)
    }

    /// `redefineStyle {object, preset, slide?}`: стиль `preset` сетки объекта становится его видом.
    pub(super) fn redefine_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "object", "preset", "slide"])?;
        let (grid, style) = self.grid_style_of(f)?;
        let (own, i, mut styles) = self.preset_in(grid, f)?;
        styles[i] = style;
        self.push(Command::SetObjectStyles { grid, own, styles }).map(drop)
    }

    /// `deleteStyle {object, preset, slide?}`: убрать стиль `preset` из сетки объекта — свой или темы.
    pub(super) fn delete_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "object", "preset", "slide"])?;
        let o = self.grid_object(f)?;
        let grid = ObjectStyleGrid::of(&o).ok_or_else(|| not_gridded(&o))?;
        let (own, i, mut styles) = self.preset_in(grid, f)?;
        styles.remove(i);
        self.push(Command::SetObjectStyles { grid, own, styles }).map(drop)
    }

    fn grid_object(&self, f: &Fields) -> AResult<SlideObject> {
        let (_, o) = self.object(f.get("object").ok_or_else(|| AgentError::new(format!("'object' is required: {GRIDS} — its grid is the one changed")))?, f.get("slide"))?;
        Ok(o)
    }

    fn grid_style_of(&self, f: &Fields) -> AResult<(ObjectStyleGrid, mk_model::ObjectStyle)> {
        let o = self.grid_object(f)?;
        let grid = ObjectStyleGrid::of(&o).ok_or_else(|| not_gridded(&o))?;
        let style = o.grid_style().ok_or_else(|| not_gridded(&o))?;
        Ok((grid, style))
    }

    /// Где стоит `preset` (1-based): в стилях темы или в своих, индекс и весь список той части.
    fn preset_in(&self, grid: ObjectStyleGrid, f: &Fields) -> AResult<(bool, usize, Vec<mk_model::ObjectStyle>)> {
        let theme = self.theme();
        let (ours, own) = (theme.theme_styles(grid), theme.own_styles(grid).to_vec());
        let total = ours.len() + own.len();
        let n = f.uint("preset")?.ok_or_else(|| AgentError::new(format!("'preset' is required: 1..{total}")))? as usize;
        match n {
            0 => Err(AgentError::new(format!("'preset' must be 1..{total}"))),
            n if n <= ours.len() => Ok((false, n - 1, ours)),
            n if n <= total => Ok((true, n - ours.len() - 1, own)),
            _ => Err(AgentError::new(format!("'preset' must be 1..{total} ({} theme styles, then {} own)", ours.len(), own.len()))),
        }
    }
}

fn not_gridded(o: &SlideObject) -> AgentError {
    AgentError::new(format!("styles belong to {GRIDS}, not {}", super::kind_name(&o.content)))
}
