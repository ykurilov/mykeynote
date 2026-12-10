//! Свои «Стили изображений», как «Новый набор параметров стиля» Keynote: стиль картинки
//! (обводка, тень, отражение) встаёт в сетку после шести стилей Keynote и хранится в документе.
use mk_core::Command;
use mk_model::*;

use super::EditCtx;
use crate::output::{AResult, AgentError};
use crate::values::Fields;

impl EditCtx<'_> {
    /// `addImageStyle {object, slide?}`: стиль картинки — новым стилем в конец сетки.
    pub(super) fn add_image_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "object", "slide"])?;
        let (_, o) = self.object(f.get("object").ok_or_else(|| AgentError::new("'object' is required: the image whose look becomes a style"))?, f.get("slide"))?;
        let style = o.image_style().ok_or_else(|| AgentError::new(format!("addImageStyle takes an image, not {}", super::kind_name(&o.content))))?;
        let mut styles = self.theme().image_styles.clone();
        styles.push(style);
        self.push(Command::SetImageStyles { styles }).map(drop)
    }

    /// `deleteImageStyle {preset}`: убрать свой стиль; стили Keynote 1..6 не удаляются.
    pub(super) fn delete_image_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "preset"])?;
        let builtin = self.theme().theme_styles(ObjectStyleGrid::Image).len();
        let mut styles = self.theme().image_styles.clone();
        let range = || if styles.is_empty() { "the document has no own image styles".to_string() } else { format!("own image styles are {}..{}", builtin + 1, builtin + styles.len()) };
        let n = f.uint("preset")?.ok_or_else(|| AgentError::new(format!("'preset' is required; {}", range())))? as usize;
        if n <= builtin || n > builtin + styles.len() {
            return Err(AgentError::new(format!("'preset' {n} cannot be deleted: the theme's styles 1..{builtin} stay (deleteStyle and redefineStyle change them); {}", range())));
        }
        styles.remove(n - builtin - 1);
        self.push(Command::SetImageStyles { styles }).map(drop)
    }

    /// `updateImageStyle {preset, object, slide?}`: «Вновь определить стиль из выбранного» —
    /// свой стиль на своём месте берёт вид картинки; стили Keynote 1..6 не меняются.
    pub(super) fn update_image_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "preset", "object", "slide"])?;
        let builtin = self.theme().theme_styles(ObjectStyleGrid::Image).len();
        let mut styles = self.theme().image_styles.clone();
        let range = || if styles.is_empty() { "the document has no own image styles".to_string() } else { format!("own image styles are {}..{}", builtin + 1, builtin + styles.len()) };
        let n = f.uint("preset")?.ok_or_else(|| AgentError::new(format!("'preset' is required; {}", range())))? as usize;
        if n <= builtin || n > builtin + styles.len() {
            return Err(AgentError::new(format!("'preset' {n} cannot be redefined: the theme's styles 1..{builtin} stay (deleteStyle and redefineStyle change them); {}", range())));
        }
        let (_, o) = self.object(f.get("object").ok_or_else(|| AgentError::new("'object' is required: the image whose look the style takes"))?, f.get("slide"))?;
        let style = o.image_style().ok_or_else(|| AgentError::new(format!("updateImageStyle takes an image, not {}", super::kind_name(&o.content))))?;
        styles[n - builtin - 1] = style;
        self.push(Command::SetImageStyles { styles }).map(drop)
    }
}
