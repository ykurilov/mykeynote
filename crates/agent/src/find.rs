//! Инструмент `find`: слайды по тексту — заголовки, тело, заметки, ячейки
//! таблиц, текст фигур, alt-текст картинок. Простой текст (без регистра,
//! ё = е) или регулярное выражение; ответ — строка на совпадение с куском
//! текста вокруг и позицией «абзац:знак».
use mk_core::{DocId, Workspace};
use mk_model::*;
use regex::{Regex, RegexBuilder};
use serde_json::Value;

use crate::outline::slide_number;
use crate::output::{AResult, AgentError};
use crate::snapshot::{parse_range, slide_range};
use crate::values::Fields;

const PLACES: [&str; 6] = ["title", "body", "notes", "table", "shape", "alt"];
const DEFAULT_LIMIT: u32 = 50;
const MAX_LIMIT: u32 = 500;
/// Знаков текста по сторонам от совпадения.
const AROUND: usize = 30;
/// Длиннее — совпадение в ответе обрезается с «…».
const MATCH_MAX: usize = 80;

/// Где лежит текст: место (одно из `PLACES`) и подпись для ответа.
struct Unit {
    place: &'static str,
    label: String,
    text: String,
}

pub(crate) fn find(ws: &Workspace, doc: &DocId, f: &Fields) -> AResult<String> {
    let queries: Vec<String> = match f.get("query") {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a.iter().map(|v| v.as_str().map(str::to_string).ok_or_else(|| AgentError::new("query: a string or a list of strings"))).collect::<AResult<_>>()?,
        _ => return Err(AgentError::new("query is required: text to find (or a list of words: any of them)")),
    };
    if queries.iter().any(|q| q.is_empty()) {
        return Err(AgentError::new("query must not be empty"));
    }
    let regex = f.bool("regex")?.unwrap_or(false);
    let flags = f.str("flags")?.unwrap_or("");
    if !regex && !flags.is_empty() {
        return Err(AgentError::new("flags work with regex:true; plain text already ignores case and ё/е"));
    }
    let matcher = Matcher::new(&queries, regex, flags)?;
    let places: Vec<&str> = match f.get("where") {
        None => PLACES.to_vec(),
        Some(Value::String(s)) => vec![place(s)?],
        Some(Value::Array(a)) => a.iter().map(|v| place(v.as_str().unwrap_or(""))).collect::<AResult<_>>()?,
        Some(_) => return Err(AgentError::new(format!("where: one of {} or a list of them", PLACES.join(", ")))),
    };
    let limit = match f.uint("limit")? {
        Some(l) if (1..=MAX_LIMIT).contains(&l) => l as usize,
        Some(_) => return Err(AgentError::new(format!("limit must be 1..{MAX_LIMIT}"))),
        None => DEFAULT_LIMIT as usize,
    };
    let p = ws.read(doc, |s| s.presentation().clone())?;
    let n = p.slides.len();
    let numbers: Vec<usize> = match f.get("slides") {
        None => (1..=n).collect(),
        Some(Value::String(s)) => match parse_range(s) {
            Some((from, to)) => slide_range(from, to, n)?,
            None => vec![slide_number(&p, &Value::String(s.clone()))?],
        },
        Some(Value::Array(a)) => a.iter().map(|v| slide_number(&p, v)).collect::<AResult<_>>()?,
        Some(v) => vec![slide_number(&p, v)?],
    };

    let mut lines = Vec::new();
    let mut total = 0;
    let mut slides_hit = 0;
    for &i in &numbers {
        let s = &p.slides[i - 1];
        let mut units = Vec::new();
        for o in &s.objects {
            object_units(o, &mut units);
        }
        if !s.notes.is_empty() {
            units.push(Unit { place: "notes", label: "notes".into(), text: s.notes.clone() });
        }
        let mut hit = false;
        for u in units.iter().filter(|u| places.contains(&u.place)) {
            for (start, end) in matcher.find_all(&u.text) {
                hit = true;
                total += 1;
                if lines.len() < limit {
                    let skipped = if s.skipped { " skipped" } else { "" };
                    lines.push(format!("#{i} {}{skipped}: {} @{} \"{}\"", s.id, u.label, position(&u.text, start), snippet(&u.text, start, end)));
                }
            }
        }
        slides_hit += hit as usize;
    }
    let what = queries.iter().map(|q| format!("\"{q}\"")).collect::<Vec<_>>().join(" or ");
    if total == 0 {
        let hint = if regex { "" } else { "; try fewer letters, a list of words, or regex:true" };
        let searched = if numbers.len() < n { format!("{} of {n}", numbers.len()) } else { n.to_string() };
        return Ok(format!("no matches for {what} in {searched} slides{hint}"));
    }
    let mut out = format!("{total} matches on {slides_hit} slides (of {n}) for {what}\n{}", lines.join("\n"));
    if total > lines.len() {
        out.push_str(&format!("\n… {} more matches: narrow slides or where, or raise limit (up to {MAX_LIMIT})", total - lines.len()));
    }
    Ok(out)
}

fn place(s: &str) -> AResult<&'static str> {
    PLACES.iter().copied().find(|p| *p == s).ok_or_else(|| AgentError::new(format!("where \"{s}\": use {}", PLACES.join(", "))))
}

fn object_units(o: &SlideObject, out: &mut Vec<Unit>) {
    let id = &o.id;
    match &o.content {
        ObjectContent::Text(_) => {
            if let Some(t) = o.text_content() {
                let title = o.placeholder == Some(PlaceholderKind::Title) || t.role == TextRole::Title;
                let place = if title { "title" } else { "body" };
                out.push(Unit { place, label: format!("{place} {id}"), text: t.body.text() });
            }
        }
        ObjectContent::Shape(_) => {
            if let Some(t) = o.text_content() {
                out.push(Unit { place: "shape", label: format!("shape {id}"), text: t.body.text() });
            }
        }
        ObjectContent::Table(t) => {
            for (r, row) in t.rows.iter().enumerate() {
                for (c, cell) in row.cells.iter().enumerate() {
                    out.push(Unit { place: "table", label: format!("table {id} r{}c{}", r + 1, c + 1), text: cell.text.body.text() });
                }
            }
        }
        ObjectContent::Image(img) => {
            out.push(Unit { place: "alt", label: format!("alt {id}"), text: img.description.clone() });
        }
        ObjectContent::Video(v) => {
            out.push(Unit { place: "alt", label: format!("alt {id}"), text: v.description.clone() });
        }
        ObjectContent::WebVideo(wv) => {
            out.push(Unit { place: "alt", label: format!("alt {id}"), text: wv.description.clone() });
        }
        ObjectContent::LiveVideo(lv) => {
            out.push(Unit { place: "alt", label: format!("alt {id}"), text: lv.description.clone() });
        }
        ObjectContent::Gallery(g) => {
            for (n, img) in g.images.iter().enumerate() {
                out.push(Unit { place: "alt", label: format!("alt {id} image {}", n + 1), text: img.description.clone() });
                if let Some(c) = &img.caption {
                    out.push(Unit { place: "body", label: format!("body {id} (image {} caption)", n + 1), text: c.body.text() });
                }
            }
        }
        ObjectContent::Audio(a) => {
            out.push(Unit { place: "alt", label: format!("alt {id}"), text: a.description.clone() });
        }
        ObjectContent::Group(g) => g.objects.iter().for_each(|m| object_units(m, out)),
        // У диаграммы своих текстов нет: поиск её пропускает, как и поиск в окне.
        ObjectContent::Chart(_) => {}
    }
    if let Some(t) = &o.title {
        out.push(Unit { place: "body", label: format!("body {id} (object title)"), text: t.text.body.text() });
    }
    if let Some(c) = &o.caption {
        out.push(Unit { place: "body", label: format!("body {id} (caption)"), text: c.body.text() });
    }
}

enum Matcher {
    /// Простой текст: запросы в нижнем регистре и с е вместо ё.
    Plain(Vec<String>),
    Regex(Regex),
}

impl Matcher {
    fn new(queries: &[String], regex: bool, flags: &str) -> AResult<Self> {
        if !regex {
            return Ok(Matcher::Plain(queries.iter().map(|q| fold(q).0).collect()));
        }
        if let Some(bad) = flags.chars().find(|c| !"ims".contains(*c)) {
            return Err(AgentError::new(format!("flags: '{bad}' is unknown; use i (ignore case), m (^ and $ at line ends), s (. matches a newline)")));
        }
        let pattern = if queries.len() == 1 { queries[0].clone() } else { queries.iter().map(|q| format!("(?:{q})")).collect::<Vec<_>>().join("|") };
        RegexBuilder::new(&pattern)
            .case_insensitive(flags.contains('i'))
            .multi_line(flags.contains('m'))
            .dot_matches_new_line(flags.contains('s'))
            .size_limit(1 << 20)
            .build()
            .map(Matcher::Regex)
            .map_err(|e| AgentError::new(format!("regex error (Rust regex syntax): {}", e.to_string().replace('\n', " "))))
    }

    /// Совпадения: байтовые границы в исходном тексте, без наложений.
    fn find_all(&self, text: &str) -> Vec<(usize, usize)> {
        match self {
            Matcher::Regex(re) => re.find_iter(text).filter(|m| !m.is_empty()).map(|m| (m.start(), m.end())).collect(),
            Matcher::Plain(queries) => {
                let (folded, map) = fold(text);
                let mut found: Vec<(usize, usize)> = queries.iter().flat_map(|q| folded.match_indices(q.as_str()).map(|(at, m)| (map[at], map[at + m.len()])).collect::<Vec<_>>()).collect();
                found.sort();
                let mut last_end = 0;
                found.retain(|&(s, e)| {
                    let keep = s >= last_end;
                    if keep {
                        last_end = e;
                    }
                    keep
                });
                found
            }
        }
    }
}

/// Нижний регистр и е вместо ё; для каждого байта результата — байт исходного
/// текста, где начинается его знак (и конец текста последним).
fn fold(s: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(s.len());
    let mut map = Vec::with_capacity(s.len() + 1);
    for (at, c) in s.char_indices() {
        for l in c.to_lowercase() {
            let l = if l == 'ё' { 'е' } else { l };
            let before = out.len();
            out.push(l);
            map.extend(std::iter::repeat(at).take(out.len() - before));
        }
    }
    map.push(s.len());
    (out, map)
}

/// «абзац:знак», оба с 1.
fn position(text: &str, at: usize) -> String {
    let before = &text[..at];
    let para = before.matches('\n').count() + 1;
    let col = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    format!("{para}:{col}")
}

/// Кусок текста вокруг совпадения; совпадение — в «», переводы строк — `/`.
fn snippet(text: &str, start: usize, end: usize) -> String {
    let flat = |s: &str| s.replace('\n', " / ").replace('"', "'");
    let before: Vec<char> = text[..start].chars().collect();
    let after: Vec<char> = text[end..].chars().collect();
    let head: String = before[before.len().saturating_sub(AROUND)..].iter().collect();
    let tail: String = after[..after.len().min(AROUND)].iter().collect();
    format!(
        "{}{}«{}»{}{}",
        if before.len() > AROUND { "…" } else { "" },
        flat(&head),
        flat(&cut(&text[start..end])),
        flat(&tail),
        if after.len() > AROUND { "…" } else { "" }
    )
}

fn cut(m: &str) -> String {
    match m.char_indices().nth(MATCH_MAX) {
        Some((at, _)) => format!("{}…", &m[..at]),
        None => m.to_string(),
    }
}
