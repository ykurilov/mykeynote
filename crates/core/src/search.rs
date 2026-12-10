//! «Правка › Поиск»: найти текст во всём документе и заменить его — как в Keynote.
//!
//! Ищется по слайдам по порядку: тексты объектов (и членов групп), ячейки таблиц,
//! заголовки и подписи объектов, потом заметки докладчика. Совпадение не выходит
//! за абзац. Позиции — в единицах UTF-16 текста объекта с абзацами через `\n`,
//! как у поля ввода в окне. Замена берёт стиль куска, где начиналось совпадение,
//! и вся идёт одной командой — один шаг отмены.
use mk_model::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::Command;

/// Что искать.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    pub text: String,
    /// «Учитывать регистр».
    #[serde(default)]
    pub match_case: bool,
    /// «Целые слова».
    #[serde(default)]
    pub whole_words: bool,
}

/// Где у объекта текст.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TextPlace {
    /// Текст самого объекта: текстового блока или фигуры.
    Body,
    Cell { row: u32, col: u32 },
    /// «Заголовок» объекта.
    Title,
    /// «Подпись» объекта.
    Caption,
    /// Заметки докладчика слайда.
    Notes,
}

/// Одно совпадение.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextMatch {
    pub slide: SlideId,
    /// Объект (у членов группы — сам член); у заметок — нет.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub object: Option<ObjectId>,
    pub place: TextPlace,
    pub start: u32,
    pub len: u32,
}

/// Все совпадения документа по порядку.
pub fn find_text(p: &Presentation, q: &SearchQuery) -> Vec<TextMatch> {
    let needle: Vec<char> = q.text.chars().collect();
    let mut out = Vec::new();
    if needle.is_empty() {
        return out;
    }
    for s in &p.slides {
        let mut visit = |object: Option<&ObjectId>, place: TextPlace, text: &str| {
            for (start, len) in hits(text, &needle, q) {
                out.push(TextMatch { slide: s.id.clone(), object: object.cloned(), place: place.clone(), start, len });
            }
        };
        for o in &s.objects {
            object_texts(o, &mut |o, place, c| visit(Some(&o.id), place, &c.body.text()));
        }
        visit(None, TextPlace::Notes, &s.notes);
    }
    out
}

/// Команда замены: всех совпадений или только `only`. Возвращает и число замен; нечего менять — `None`.
pub fn replace_text(p: &Presentation, q: &SearchQuery, with: &str, only: Option<&TextMatch>) -> Option<(Command, usize)> {
    let needle: Vec<char> = q.text.chars().collect();
    if needle.is_empty() {
        return None;
    }
    let mut commands = Vec::new();
    let mut total = 0;
    for s in &p.slides {
        if only.is_some_and(|m| m.slide != s.id) {
            continue;
        }
        let wanted = |o: Option<&ObjectId>, place: &TextPlace| only.is_none_or(|m| m.object.as_ref() == o && &m.place == place);
        let mut changed = Vec::new();
        for o in &s.objects {
            let mut copy = o.clone();
            let mut n = 0;
            object_texts_mut(&mut copy, &mut |id, place, c| {
                if wanted(Some(id), &place) {
                    n += replace_in_body(&mut c.body, &needle, q, with, only.map(|m| m.start));
                }
            });
            if n > 0 {
                total += n;
                changed.push(copy);
            }
        }
        if !changed.is_empty() {
            commands.push(Command::UpdateObjects { slide: s.id.clone(), objects: changed });
        }
        if wanted(None, &TextPlace::Notes) {
            // Оформление заметок замена сохраняет: меняется только текст кусков.
            let mut notes = s.notes_body.clone().unwrap_or_else(|| TextBody::plain(&s.notes));
            let n = replace_in_body(&mut notes, &needle, q, with, only.map(|m| m.start));
            if n > 0 {
                total += n;
                let body = s.notes_body.is_some().then(|| notes.clone());
                commands.push(Command::SetNotes { slide: s.id.clone(), notes: notes.text(), body });
            }
        }
    }
    (total > 0).then(|| (Command::Batch { label: "замену".into(), commands }, total))
}

fn object_texts<'a>(o: &'a SlideObject, f: &mut impl FnMut(&'a SlideObject, TextPlace, &'a TextContent)) {
    match &o.content {
        ObjectContent::Text(t) => f(o, TextPlace::Body, &t.text),
        ObjectContent::Shape(s) => s.text.iter().for_each(|t| f(o, TextPlace::Body, t)),
        ObjectContent::Table(t) => {
            for (r, row) in t.rows.iter().enumerate() {
                for (c, cell) in row.cells.iter().enumerate() {
                    f(o, TextPlace::Cell { row: r as u32, col: c as u32 }, &cell.text);
                }
            }
        }
        ObjectContent::Group(g) => g.objects.iter().for_each(|m| object_texts(m, f)),
        // У диаграммы своих текстов нет: подписи берутся из данных, только название и подпись объекта.
        ObjectContent::Image(_) | ObjectContent::Video(_) | ObjectContent::WebVideo(_) | ObjectContent::LiveVideo(_) | ObjectContent::Gallery(_) | ObjectContent::Audio(_) | ObjectContent::Chart(_) => {}
    }
    if let Some(t) = &o.title {
        f(o, TextPlace::Title, &t.text);
    }
    if let Some(c) = &o.caption {
        f(o, TextPlace::Caption, c);
    }
}

fn object_texts_mut(o: &mut SlideObject, f: &mut impl FnMut(&ObjectId, TextPlace, &mut TextContent)) {
    let id = o.id.clone();
    match &mut o.content {
        ObjectContent::Text(t) => f(&id, TextPlace::Body, &mut t.text),
        ObjectContent::Shape(s) => s.text.iter_mut().for_each(|t| f(&id, TextPlace::Body, t)),
        ObjectContent::Table(t) => {
            for (r, row) in t.rows.iter_mut().enumerate() {
                for (c, cell) in row.cells.iter_mut().enumerate() {
                    f(&id, TextPlace::Cell { row: r as u32, col: c as u32 }, &mut cell.text);
                }
            }
        }
        ObjectContent::Group(g) => g.objects.iter_mut().for_each(|m| object_texts_mut(m, f)),
        ObjectContent::Image(_) | ObjectContent::Video(_) | ObjectContent::WebVideo(_) | ObjectContent::LiveVideo(_) | ObjectContent::Gallery(_) | ObjectContent::Audio(_) | ObjectContent::Chart(_) => {}
    }
    if let Some(t) = &mut o.title {
        f(&id, TextPlace::Title, &mut t.text);
    }
    if let Some(c) = &mut o.caption {
        f(&id, TextPlace::Caption, c);
    }
}

fn same(a: char, b: char, match_case: bool) -> bool {
    a == b || (!match_case && a.to_lowercase().eq(b.to_lowercase()))
}

fn word_char(c: Option<&char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || *c == '_')
}

/// Совпадения в строке символов: начала и длины в символах, без наложений.
fn char_hits(text: &[char], needle: &[char], q: &SearchQuery) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + needle.len() <= text.len() {
        let hit = needle.iter().zip(&text[i..]).all(|(a, b)| same(*a, *b, q.match_case))
            && (!q.whole_words || (!word_char(i.checked_sub(1).and_then(|k| text.get(k))) && !word_char(text.get(i + needle.len()))));
        if hit {
            out.push(i);
            i += needle.len();
        } else {
            i += 1;
        }
    }
    out
}

fn utf16_len(chars: &[char]) -> u32 {
    chars.iter().map(|c| c.len_utf16() as u32).sum()
}

/// Совпадения в тексте с абзацами через `\n`: начала и длины в UTF-16.
fn hits(text: &str, needle: &[char], q: &SearchQuery) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut base = 0;
    for para in text.split('\n') {
        let chars: Vec<char> = para.chars().collect();
        for i in char_hits(&chars, needle, q) {
            out.push((base + utf16_len(&chars[..i]), utf16_len(&chars[i..i + needle.len()])));
        }
        base += utf16_len(&chars) + 1;
    }
    out
}

/// Заменить в тексте все совпадения или только начинающееся в `at` (UTF-16 всего текста). Сколько заменено.
fn replace_in_body(body: &mut TextBody, needle: &[char], q: &SearchQuery, with: &str, at: Option<u32>) -> usize {
    let mut n = 0;
    let mut base = 0;
    for para in &mut body.paragraphs {
        let chars: Vec<char> = para.text().chars().collect();
        let starts: Vec<usize> = char_hits(&chars, needle, q).into_iter().filter(|&i| at.is_none_or(|a| a == base + utf16_len(&chars[..i]))).collect();
        base += utf16_len(&chars) + 1;
        for &i in starts.iter().rev() {
            splice(para, i, needle.len(), with);
            n += 1;
        }
    }
    n
}

/// Заменить в абзаце `len` символов с `start` на `with`: вставка — в кусок, где начало.
fn splice(para: &mut Paragraph, start: usize, len: usize, with: &str) {
    let mut pos = 0;
    let mut left = len;
    let mut inserted = false;
    for run in para.runs.iter_mut() {
        let chars: Vec<char> = run.text.chars().collect();
        let (from, to) = (pos, pos + chars.len());
        pos = to;
        if left == 0 && inserted {
            break;
        }
        let cut_from = if inserted { from } else { start };
        if !inserted && !(start >= from && (start < to || (start == to && left == 0))) {
            continue;
        }
        let a = cut_from - from;
        let b = (a + left).min(chars.len());
        left -= b - a;
        let mut s: String = chars[..a].iter().collect();
        if !inserted {
            s.push_str(with);
            inserted = true;
        }
        s.extend(&chars[b..]);
        run.text = s;
    }
    if para.runs.len() > 1 {
        para.runs.retain(|r| !r.text.is_empty());
        if para.runs.is_empty() {
            para.runs.push(TextRun::default());
        }
    }
}
