//! Операция `copyStyle` — «Формат › Скопировать стиль» и «Вставить стиль», как в Keynote:
//! стиль объекта (заливка, обводка, тень, отражение, цвет текста) на другие объекты
//! или стиль ячейки (заливка, начертание, выравнивание) на ячейки таблиц,
//! или стиль текста у позиции ввода (шрифт и абзац) на отрезок текста или на абзацы.
use serde_json::Value;

use mk_core::Command;
use mk_model::*;

use super::EditCtx;
use crate::output::{AResult, AgentError};
use crate::values::Fields;

/// Ячейка `[row, col]` (с 0).
fn cell_pos(v: &Value, what: &str) -> AResult<(usize, usize)> {
    match v.as_array().map(|a| a.iter().map(Value::as_u64).collect::<Vec<_>>()).as_deref() {
        Some([Some(r), Some(c)]) => Ok((*r as usize, *c as usize)),
        _ => Err(AgentError::new(format!("{what} must be [row, col], 0-based"))),
    }
}

fn table_of(o: &SlideObject) -> AResult<&TableObject> {
    match &o.content {
        ObjectContent::Table(t) => Ok(t),
        _ => Err(AgentError::new(format!("'{}' is not a table: cell styles go between table cells", o.id))),
    }
}

fn cell_of(t: &TableObject, (r, c): (usize, usize)) -> AResult<&TableCell> {
    t.cell_owner(r, c).and_then(|(r, c)| Some(&t.rows[r].cells[t.cell_index_at(r, c)?])).ok_or_else(|| AgentError::new(format!("no cell [{r}, {c}]: the table is {} rows × {} cols", t.rows.len(), t.columns.len())))
}

/// Позиция в тексте `[paragraph, offset]` или отрезок `[paragraph, start, end]` (с 0, в символах).
fn text_pos(v: &Value, what: &str, len: usize) -> AResult<Vec<usize>> {
    let nums: Option<Vec<usize>> = v.as_array().and_then(|a| a.iter().map(|x| x.as_u64().map(|n| n as usize)).collect());
    match nums {
        Some(n) if n.len() == len => Ok(n),
        _ => Err(AgentError::new(format!("{what} must be {}", if len == 2 { "[paragraph, offset], 0-based" } else { "[paragraph, start, end], 0-based" }))),
    }
}

fn text_of(o: &SlideObject) -> AResult<&TextContent> {
    o.text_content().ok_or_else(|| AgentError::new(format!("'{}' has no text", o.id)))
}

fn paragraph_of(t: &TextContent, i: usize, what: &str) -> AResult<()> {
    if i < t.body.paragraphs.len() {
        Ok(())
    } else {
        Err(AgentError::new(format!("{what}: no paragraph {i}, the text has {}", t.body.paragraphs.len())))
    }
}

/// Кусок, чей стиль берёт «Скопировать стиль» при вводе, как в Keynote: буква перед позицией, в начале абзаца — первая.
fn run_at(p: &Paragraph, offset: usize) -> Option<&TextRun> {
    let mut seen = 0;
    let target = offset.max(1);
    for r in &p.runs {
        seen += r.text.chars().count();
        if seen >= target && !r.text.is_empty() {
            return Some(r);
        }
    }
    p.runs.iter().rev().find(|r| !r.text.is_empty()).or(p.runs.first())
}

/// Отрезок `start..end` абзаца получает стиль символов целиком: куски на границах делятся.
fn restyle_range(p: &mut Paragraph, start: usize, end: usize, style: &CharStyle, name: &Option<String>) {
    let mut out = Vec::new();
    let mut at = 0;
    for r in p.runs.drain(..) {
        let chars: Vec<char> = r.text.chars().collect();
        let (a, b) = (start.clamp(at, at + chars.len()) - at, end.clamp(at, at + chars.len()) - at);
        at += chars.len();
        let piece = |from: usize, to: usize| chars[from..to].iter().collect::<String>();
        if a > 0 {
            out.push(TextRun { text: piece(0, a), ..r.clone() });
        }
        if b > a {
            out.push(TextRun { text: piece(a, b), style: style.clone(), char_style_name: name.clone() });
        }
        if b < chars.len() {
            out.push(TextRun { text: piece(b.max(a), chars.len()), ..r.clone() });
        }
        if chars.is_empty() && out.is_empty() {
            out.push(r);
        }
    }
    p.runs = out;
}

impl EditCtx<'_> {
    /// Стиль текста: from {object, text:[paragraph, offset]} → to {object, text:[paragraph, start, end]} (шрифт)
    /// или {object, paragraphs:[i]} (стиль абзаца), как «Скопировать/Вставить стиль» при вводе в Keynote.
    fn copy_text_style(&mut self, f: &Fields, ff: &Fields) -> AResult<()> {
        let theme = self.theme();
        let (_, src) = self.object(ff.get("object").ok_or_else(|| AgentError::new("from.object is required"))?, f.get("slide"))?;
        let content = text_of(&src)?;
        let pos = text_pos(ff.get("text").expect("есть"), "from.text", 2)?;
        paragraph_of(content, pos[0], "from.text")?;
        let para = &content.body.paragraphs[pos[0]];
        let run = run_at(para, pos[1]).cloned().unwrap_or_default();
        let cascade = TextStyleCascade::new(&theme, content);
        let named = run.char_style_name.as_deref().and_then(|n| theme.char_style(n)).cloned().unwrap_or_default();
        let char = cascade.char_partial_in(&para.style, &named.merged(&run.style));
        let paragraph = content.paragraph_style.merged(&para.style);
        let to = Fields::of(f.get("to").ok_or_else(|| AgentError::new("'to' is required: {object, text:[paragraph, start, end]} or {object, paragraphs:[i]}"))?, "to")?;
        to.allow(&["object", "text", "paragraphs"]).map_err(|e| e.context("to"))?;
        let (slide, mut o) = self.object(to.get("object").ok_or_else(|| AgentError::new("to.object is required"))?, f.get("slide"))?;
        let target = text_of(&o)?.clone();
        let mut body = target.body.clone();
        match (to.get("text"), to.get("paragraphs")) {
            (Some(v), None) => {
                let r = text_pos(v, "to.text", 3)?;
                paragraph_of(&target, r[0], "to.text")?;
                if r[1] > r[2] {
                    return Err(AgentError::new("to.text: start is after end"));
                }
                restyle_range(&mut body.paragraphs[r[0]], r[1], r[2], &char, &run.char_style_name);
            }
            (None, Some(Value::Array(list))) => {
                for (i, v) in list.iter().enumerate() {
                    let n = v.as_u64().ok_or_else(|| AgentError::new(format!("to.paragraphs[{i}] must be a paragraph number")))? as usize;
                    paragraph_of(&target, n, "to.paragraphs")?;
                    body.paragraphs[n].style = paragraph.clone();
                }
            }
            _ => return Err(AgentError::new("to takes text:[paragraph, start, end] or paragraphs:[i], one of them")),
        }
        o.text_content_mut().expect("проверено выше").body = body;
        self.push(Command::UpdateObjects { slide, objects: vec![o] }).map(drop)
    }

    pub(super) fn copy_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "from", "to", "slide"])?;
        let from = Fields::of(f.get("from").ok_or_else(|| AgentError::new("'from' is required: object id, {object, cell:[row,col]} or {object, text:[paragraph, offset]}"))?, "from");
        // Стиль ячейки: from {object, cell}.
        if let Ok(ff) = &from {
            if ff.get("text").is_some() {
                ff.allow(&["object", "text"]).map_err(|e| e.context("from"))?;
                return self.copy_text_style(f, ff);
            }
            ff.allow(&["object", "cell"]).map_err(|e| e.context("from"))?;
            let (_, src) = self.object(ff.get("object").ok_or_else(|| AgentError::new("from.object is required"))?, f.get("slide"))?;
            let pos = cell_pos(ff.get("cell").ok_or_else(|| AgentError::new("from.cell is required: [row, col]"))?, "from.cell")?;
            let source = cell_of(table_of(&src)?, pos)?.clone();
            let to = Fields::of(f.get("to").ok_or_else(|| AgentError::new("'to' is required: {object, cells?:[[row,col]]}"))?, "to")?;
            to.allow(&["object", "cells"]).map_err(|e| e.context("to"))?;
            let (slide, mut o) = self.object(to.get("object").ok_or_else(|| AgentError::new("to.object is required"))?, f.get("slide"))?;
            let cells: Option<Vec<(usize, usize)>> = match to.get("cells") {
                None => None,
                Some(Value::Array(a)) => Some(a.iter().enumerate().map(|(i, v)| cell_pos(v, &format!("to.cells[{i}]"))).collect::<AResult<_>>()?),
                Some(_) => return Err(AgentError::new("to.cells must be a list of [row, col]")),
            };
            table_of(&o)?;
            let ObjectContent::Table(t) = &mut o.content else { unreachable!("проверено выше") };
            match cells {
                None => t.rows.iter_mut().flat_map(|r| r.cells.iter_mut()).for_each(|c| c.paste_style_from(&source)),
                Some(list) => {
                    for pos in list {
                        cell_of(t, pos)?;
                        t.cell_at_mut(pos.0, pos.1).expect("проверено выше").paste_style_from(&source);
                    }
                }
            }
            return self.push(Command::UpdateObjects { slide, objects: vec![o] }).map(drop);
        }
        // Стиль объекта: from — id, to — id или список id одного слайда.
        let (_, src) = self.object(f.get("from").expect("есть"), f.get("slide"))?;
        let style = src.style().ok_or_else(|| AgentError::new(format!("'{}' has no object style to copy (images, tables and groups have none; for a cell use from:{{object, cell}})", src.id)))?;
        let list: Vec<&Value> = match f.get("to") {
            Some(Value::Array(a)) => a.iter().collect(),
            Some(v) => vec![v],
            None => return Err(AgentError::new("'to' is required: object id or list of ids")),
        };
        let mut slide: Option<SlideId> = None;
        let mut objects = Vec::new();
        for v in list {
            let (s, o) = self.object(v, f.get("slide"))?;
            if slide.as_ref().is_some_and(|prev| *prev != s) {
                return Err(AgentError::new("all 'to' objects must be on the same slide"));
            }
            if o.style().is_none() {
                return Err(AgentError::new(format!("'{}' takes no object style (images, tables and groups)", o.id)));
            }
            slide = Some(s);
            objects.push(o.id);
        }
        let slide = slide.ok_or_else(|| AgentError::new("'to' is empty"))?;
        self.push(Command::PasteStyle { slide, objects, style }).map(drop)
    }
}
