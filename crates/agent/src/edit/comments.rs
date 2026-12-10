//! Комментарии к слайду: addComment, updateComment, deleteComment.
use std::time::{SystemTime, UNIX_EPOCH};

use mk_core::Command;
use mk_model::*;

use serde_json::Value;

use super::{EditCtx, LAYOUT_PREFIX};
use crate::output::{AResult, AgentError};
use crate::values::Fields;

/// Автор комментариев агента.
const AGENT_AUTHOR: &str = "Агент";

const AUTHOR_COLORS: &str = "yellow, green, blue, pink, purple, turquoise, orange, red, brown, blueGray";

impl EditCtx<'_> {
    pub(super) fn add_comment(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "slide", "text", "object", "at", "author"])?;
        let slide = self.slide_field(f)?;
        if slide.0.starts_with(LAYOUT_PREFIX) {
            return Err(AgentError::new("comments go on slides, not layouts"));
        }
        let text = comment_text(f)?;
        let (object, (x, y)) = match f.get("object") {
            Some(v) => {
                let (_, o) = self.object(v, f.get("slide"))?;
                (Some(o.id.clone()), (o.frame.x, o.frame.y))
            }
            // Без точки — середина слайда, как «Вставить › Комментарий» у Keynote и в приложении.
            None => {
                let size = self.p().slide_size;
                (None, f.get("at").map(parse_point).transpose()?.unwrap_or((size.width / 2.0, size.height / 2.0)))
            }
        };
        let author = f.str("author")?.map(str::to_string).unwrap_or_else(|| AGENT_AUTHOR.to_string());
        let comment = SlideComment { id: CommentId::random(), author, created: utc_now(), text, object, x, y };
        let id = comment.id.0.clone();
        let mut list = self.p().slide(&slide).map(|s| s.comments.clone()).unwrap_or_default();
        list.push(comment);
        self.push(Command::SetComments { slide, comments: list })?;
        self.created.push(id);
        Ok(())
    }

    pub(super) fn update_comment(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "comment", "text"])?;
        let (slide, mut list, i) = self.comment_field(f)?;
        list[i].text = comment_text(f)?;
        self.push(Command::SetComments { slide, comments: list }).map(drop)
    }

    pub(super) fn delete_comment(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "comment"])?;
        let (slide, mut list, i) = self.comment_field(f)?;
        list.remove(i);
        self.push(Command::SetComments { slide, comments: list }).map(drop)
    }

    /// «Вид › Комментарии › Авторский цвет»: цвет стикеров автора (по умолчанию — агента).
    pub(super) fn set_author_color(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "color", "author"])?;
        let color: CommentColor = serde_json::from_value(Value::String(f.req_str("color")?.to_string()))
            .map_err(|_| AgentError::new(format!("'color' must be one of {AUTHOR_COLORS}")))?;
        let author = f.str("author")?.map(str::to_string).unwrap_or_else(|| AGENT_AUTHOR.to_string());
        self.push(Command::SetAuthorColor { author, color }).map(drop)
    }

    fn comment_field(&self, f: &Fields) -> AResult<(SlideId, Vec<SlideComment>, usize)> {
        let id = f.req_str("comment")?;
        self.p()
            .slides
            .iter()
            .find_map(|s| s.comments.iter().position(|c| c.id.0 == id).map(|i| (s.id.clone(), s.comments.clone(), i)))
            .ok_or_else(|| AgentError::new(format!("no comment '{id}'; read shows comment ids")))
    }
}

/// Точка на слайде `[x, y]` в пунктах.
fn parse_point(v: &Value) -> AResult<(f64, f64)> {
    match v.as_array().map(|a| a.iter().map(Value::as_f64).collect::<Option<Vec<_>>>()) {
        Some(Some(p)) if p.len() == 2 => Ok((p[0], p[1])),
        _ => Err(AgentError::new("'at' must be [x, y] in points")),
    }
}

fn comment_text(f: &Fields) -> AResult<String> {
    let text = f.req_str("text")?.trim();
    if text.is_empty() {
        return Err(AgentError::new("'text' must not be empty"));
    }
    Ok(text.to_string())
}

/// Сейчас в UTC: `2026-11-28T10:00:00Z`.
pub(crate) fn utc_now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Дни от 1970-01-01 в дату (алгоритм Хиннанта).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}
