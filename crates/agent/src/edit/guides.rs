//! Свои направляющие слайда и макета: addGuide, moveGuide, removeGuide, clearGuides.
//! Направляющая — номер в списке слайда с 1, как в read.
use mk_core::Command;
use mk_model::*;

use super::EditCtx;
use crate::output::{AResult, AgentError};
use crate::values::Fields;

impl EditCtx<'_> {
    pub(super) fn add_guide(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "slide", "axis", "position"])?;
        let slide = self.slide_field(f)?;
        let axis = match f.req_str("axis")? {
            "horizontal" => GuideAxis::Horizontal,
            "vertical" => GuideAxis::Vertical,
            other => return Err(AgentError::new(format!("axis '{other}': horizontal or vertical"))),
        };
        let position = guide_position(f)?;
        let mut list = self.guides_of(&slide)?;
        list.push(SlideGuide { axis, position });
        self.push(Command::SetGuides { slide, guides: list }).map(drop)
    }

    pub(super) fn move_guide(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "slide", "guide", "position"])?;
        let slide = self.slide_field(f)?;
        let mut list = self.guides_of(&slide)?;
        let i = guide_index(f, list.len())?;
        list[i].position = guide_position(f)?;
        self.push(Command::SetGuides { slide, guides: list }).map(drop)
    }

    pub(super) fn remove_guide(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "slide", "guide"])?;
        let slide = self.slide_field(f)?;
        let mut list = self.guides_of(&slide)?;
        let i = guide_index(f, list.len())?;
        list.remove(i);
        self.push(Command::SetGuides { slide, guides: list }).map(drop)
    }

    /// «Вид › Направляющие › Очистить все направляющие на слайде».
    pub(super) fn clear_guides(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "slide"])?;
        let slide = self.slide_field(f)?;
        self.push(Command::clear_guides(slide)).map(drop)
    }

    fn guides_of(&self, slide: &SlideId) -> AResult<Vec<SlideGuide>> {
        self.surface(slide).map(|s| s.guides).ok_or_else(|| AgentError::new(format!("no slide '{slide}'")))
    }
}

/// Место в пунктах от левого (вертикальная) или верхнего (горизонтальная) края слайда.
fn guide_position(f: &Fields) -> AResult<f64> {
    f.num_in("position", -100_000.0, 100_000.0)?.ok_or_else(|| AgentError::new("'position' is required: points from the slide's left edge (vertical) or top edge (horizontal)"))
}

fn guide_index(f: &Fields, len: usize) -> AResult<usize> {
    let n = f.uint("guide")?.ok_or_else(|| AgentError::new("'guide' is required: its number on the slide, 1-based, as in read"))? as usize;
    if len == 0 {
        return Err(AgentError::new("this slide has no guides; addGuide first"));
    }
    if n < 1 || n > len {
        return Err(AgentError::new(format!("'guide' must be 1..={len}")));
    }
    Ok(n - 1)
}
