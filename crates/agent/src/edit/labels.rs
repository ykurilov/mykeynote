//! Поля `title` и `caption` операции `update`: «Заголовок» и «Подпись» объекта,
//! как флажки внизу вкладки «Стиль» в Keynote.
use serde_json::Value;

use mk_model::*;

use super::EditCtx;
use crate::output::{AResult, AgentError};
use crate::values::Fields;

const DEFAULT_TITLE: &str = "Заголовок";
const DEFAULT_CAPTION: &str = "Подпись";

impl EditCtx<'_> {
    pub(super) fn update_label_fields(&self, f: &Fields, o: &mut SlideObject) -> AResult<()> {
        let (had_title, had_caption) = (o.title.is_some(), o.caption.is_some());
        if f.has("title") {
            o.title = match f.get("title") {
                None | Some(Value::Null) | Some(Value::Bool(false)) => None,
                Some(Value::String(s)) if s == "none" => None,
                Some(Value::Bool(true)) => Some(o.title.clone().unwrap_or_else(|| ObjectTitle::new(DEFAULT_TITLE))),
                Some(Value::String(s)) => Some(retitled(o.title.clone(), s)),
                Some(Value::Object(m)) => {
                    let mut t = match m.get("text") {
                        Some(Value::String(s)) => retitled(o.title.clone(), s),
                        None => o.title.clone().unwrap_or_else(|| ObjectTitle::new(DEFAULT_TITLE)),
                        Some(_) => return Err(AgentError::new("'title.text' must be a string")),
                    };
                    if let Some(p) = m.get("position") {
                        t.position = match p.as_str() {
                            Some("top") => TitlePosition::Top,
                            Some("bottom") => TitlePosition::Bottom,
                            _ => return Err(AgentError::new("'title.position' must be \"top\" or \"bottom\"")),
                        };
                    }
                    Some(t)
                }
                Some(_) => return Err(AgentError::new("'title' must be text, true, {text, position:top|bottom} or \"none\"")),
            };
        }
        if f.has("caption") {
            // У галереи подпись своя: по центру и крупнее, как у Keynote 14.5.
            let fresh: fn(&str) -> TextContent = if matches!(o.content, ObjectContent::Gallery(_)) { gallery_caption_text } else { object_label_text };
            o.caption = match f.get("caption") {
                None | Some(Value::Null) | Some(Value::Bool(false)) => None,
                Some(Value::String(s)) if s == "none" => None,
                Some(Value::Bool(true)) => Some(o.caption.clone().unwrap_or_else(|| {
                    // У галереи — нетронутая заготовка: «Подпись» видна только в редакторе.
                    if matches!(o.content, ObjectContent::Gallery(_)) { gallery_caption_placeholder() } else { fresh(DEFAULT_CAPTION) }
                })),
                Some(Value::String(s)) => Some(o.caption.clone().map_or_else(|| fresh(s), |old| relabelled(Some(old), s))),
                Some(_) => return Err(AgentError::new("'caption' must be text, true or \"none\"")),
            };
        }
        // У заголовка и основного текста слайда новые подписи по центру, как у Keynote 14 (замер k11).
        if matches!(o.content, ObjectContent::Text(_)) {
            if let (false, Some(t)) = (had_title, o.title.as_mut()) {
                t.text.paragraph_style.align = Some(TextAlign::Center);
            }
            if let (false, Some(c)) = (had_caption, o.caption.as_mut()) {
                c.paragraph_style.align = Some(TextAlign::Center);
            }
        }
        Ok(())
    }
}

/// Новый текст заголовка; положение и оформление прежнего сохраняются.
fn retitled(old: Option<ObjectTitle>, text: &str) -> ObjectTitle {
    match old {
        Some(t) => ObjectTitle { text: relabelled(Some(t.text), text), position: t.position },
        None => ObjectTitle::new(text),
    }
}

fn relabelled(old: Option<TextContent>, text: &str) -> TextContent {
    match old {
        Some(mut t) => {
            t.body = TextBody::plain(text);
            t
        }
        None => object_label_text(text),
    }
}
