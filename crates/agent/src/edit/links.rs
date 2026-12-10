//! Операция `setLink`: ссылка объекта, как «Формат › Добавить ссылку» и Cmd‑K в Keynote.
use serde_json::Value;

use mk_core::Command;
use mk_model::*;

use super::{find_deep, EditCtx};
use crate::output::{AResult, AgentError};
use crate::values::Fields;

const TO_HELP: &str = "'to' must be next, previous, first, last, lastViewed, endShow, none, {slide}, {url}, {email,subject?} or {phone}";

impl EditCtx<'_> {
    /// `setLink {objects|object, slide?, to}` — одна ссылка всем объектам; `to: "none"` убирает.
    pub(super) fn set_link(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "objects", "object", "slide", "to"])?;
        let link = self.link_target(f.get("to").ok_or_else(|| AgentError::new(TO_HELP))?)?;
        for (slide, ids) in self.objects_by_slide(f)? {
            let surface = self.surface(&slide).ok_or_else(|| AgentError::new(format!("no slide {slide}")))?;
            let found: Vec<&SlideObject> = ids.iter().filter_map(|id| find_deep(&surface.objects, id)).collect();
            // Как Keynote: у закреплённого «Добавить ссылку» недоступно.
            if let Some(o) = found.iter().find(|o| o.locked) {
                return Err(AgentError::new(format!("'{}' is locked; unlock it first (update locked:false)", o.id)));
            }
            let objects = found.into_iter().map(|o| SlideObject { link: link.clone(), ..o.clone() }).collect();
            self.push(Command::UpdateObjects { slide, objects })?;
        }
        Ok(())
    }

    fn link_target(&self, v: &Value) -> AResult<Option<ObjectLink>> {
        Ok(Some(match v {
            Value::String(s) => match s.as_str() {
                "none" => return Ok(None),
                "next" => ObjectLink::NextSlide,
                "previous" => ObjectLink::PreviousSlide,
                "first" => ObjectLink::FirstSlide,
                "last" => ObjectLink::LastSlide,
                "lastViewed" => ObjectLink::LastViewedSlide,
                "endShow" => ObjectLink::EndShow,
                _ => return Err(AgentError::new(TO_HELP)),
            },
            Value::Null => return Ok(None),
            Value::Object(m) => {
                let g = Fields::of(v, "to")?;
                g.allow(&["slide", "url", "email", "subject", "phone"])?;
                let kinds = ["slide", "url", "email", "phone"].iter().filter(|k| m.contains_key(**k)).count();
                if kinds != 1 {
                    return Err(AgentError::new("'to' takes one of slide, url, email or phone"));
                }
                let text = |k: &str| -> AResult<String> { Ok(g.str(k)?.unwrap_or_default().to_string()) };
                if m.contains_key("url") {
                    return Ok(Some(ObjectLink::WebPage { url: text("url")? }));
                }
                if m.contains_key("email") {
                    return Ok(Some(ObjectLink::Email { to: text("email")?, subject: text("subject")? }));
                }
                if m.contains_key("phone") {
                    return Ok(Some(ObjectLink::Phone { number: text("phone")? }));
                }
                let slide = self.slide(m.get("slide").ok_or_else(|| AgentError::new("'to.slide' is required: a slide number or id"))?)?;
                if slide.0.starts_with(super::LAYOUT_PREFIX) {
                    return Err(AgentError::new("a link leads to a slide, not a layout"));
                }
                ObjectLink::Slide { slide }
            }
            _ => return Err(AgentError::new(TO_HELP)),
        }))
    }
}
