//! Ссылки формул едут за ячейками, как в Keynote: вставили строку — ссылки ниже
//! неё сдвигаются, диапазон через неё растёт; удалили — диапазон сжимается, а
//! ссылка на саму удалённую строку становится «#REF!» (формула — «Ошибка»).
//! Сортировка переставляет строки — ссылка смотрит на ту же ячейку, куда бы та ни уехала.
//! Перенос строк (столбцов) — тоже; диапазон при этом меняется, как если бы строки удалили
//! и вставили на новом месте (уехал весь диапазон — едет за ним).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::formula::table_prefix;
use super::{slide_tables, TableObject};
use crate::{ObjectContent, ObjectId, SlideObject};

/// Ссылка на исчезнувшую ячейку.
const BROKEN: &str = "#REF!";

/// Что случилось с таблицей: вставка или удаление строки (столбца) перед `at`, перестановка строк,
/// перенос `count` строк (столбцов) с `from` на место перед `to` (номер до переноса).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RefShift {
    InsertRow { at: usize },
    DeleteRow { at: usize },
    InsertColumn { at: usize },
    DeleteColumn { at: usize },
    /// Строки переставлены: `moved[старая] = новая`.
    Rows { moved: Vec<usize> },
    MoveRows { from: usize, count: usize, to: usize },
    MoveColumns { from: usize, count: usize, to: usize },
}

/// Куда встанет строка (столбец) `x`, когда `count` строк с `from` переносят на место перед `to`.
pub fn moved_line(x: usize, from: usize, count: usize, to: usize) -> usize {
    let end = from + count;
    if (from..=end).contains(&to) {
        return x;
    }
    if (from..end).contains(&x) {
        if to > end { x + to - end } else { x + to - from }
    } else if to > end && x >= end && x < to {
        x - count
    } else if to < from && x >= to && x < from {
        x + count
    } else {
        x
    }
}

/// Края диапазона `a..=b` после переноса: весь в переносимых — едет за ними; иначе
/// переносимые строки уходят из него, как при удалении, и встают, как при вставке.
fn moved_span(a: usize, b: usize, from: usize, count: usize, to: usize) -> (usize, usize) {
    let (lo, hi) = (a.min(b), a.max(b));
    let end = from + count;
    let (lo, hi) = if lo >= from && hi < end {
        (moved_line(lo, from, count, to), moved_line(hi, from, count, to))
    } else {
        let mut s = (lo, hi);
        for _ in 0..count {
            s = span(s.0, s.1, from, false).expect("в диапазоне есть строка вне переносимых");
        }
        let gap = if to > from { to - count } else { to };
        for _ in 0..count {
            s = span(s.0, s.1, gap, true).expect("вставка не ломает диапазон");
        }
        s
    };
    if a <= b { (lo, hi) } else { (hi, lo) }
}

#[derive(Clone, Copy)]
struct Ref {
    col_fixed: bool,
    col: usize,
    row_fixed: bool,
    row: usize,
}

impl Ref {
    fn write(self, out: &mut String) {
        if self.col_fixed {
            out.push('$');
        }
        out.push_str(&column_letters(self.col));
        if self.row_fixed {
            out.push('$');
        }
        out.push_str(&(self.row + 1).to_string());
    }
}

enum Piece {
    Text(String),
    Ref(Ref),
}

fn column_letters(mut col: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push((b'A' + (col % 26) as u8) as char);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    s.iter().rev().collect()
}

/// Слово «$A$1» — ссылка (за ним не «(»: «LOG10(» — функция).
fn parse_ref(word: &str) -> Option<Ref> {
    let b = word.as_bytes();
    let mut i = 0;
    let col_fixed = b.first() == Some(&b'$');
    i += col_fixed as usize;
    let letters = b[i..].iter().take_while(|c| c.is_ascii_alphabetic()).count();
    if letters == 0 || letters > 3 {
        return None;
    }
    let col = b[i..i + letters].iter().fold(0usize, |n, c| n * 26 + (c.to_ascii_uppercase() - b'A' + 1) as usize) - 1;
    i += letters;
    let row_fixed = b.get(i) == Some(&b'$');
    i += row_fixed as usize;
    let digits = &word[i..];
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let row: usize = digits.parse().ok()?;
    (row > 0).then_some(Ref { col_fixed, col, row_fixed, row: row - 1 })
}

/// Текст формулы кусками: ссылки отдельно, остальное (строки в кавычках, имена) как есть.
fn pieces(src: &str) -> Vec<Piece> {
    let s: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c == '"' || c == '«' {
            let close = if c == '"' { '"' } else { '»' };
            text.push(c);
            i += 1;
            while i < s.len() {
                text.push(s[i]);
                i += 1;
                if s[i - 1] == close {
                    break;
                }
            }
            continue;
        }
        let word_start = c.is_alphabetic() || c == '_' || (c == '$' && s.get(i + 1).is_some_and(|n| n.is_ascii_alphabetic()));
        if !word_start {
            text.push(c);
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < s.len() && (s[i].is_alphanumeric() || s[i] == '_' || s[i] == '.' || s[i] == '$') {
            i += 1;
        }
        let word: String = s[start..i].iter().collect();
        // «Таблица 2::B1» и «Цены::A1:B3» — ячейки другой таблицы: правка этой их не двигает.
        if text.ends_with("::") {
            text.push_str(&word);
            if s.get(i) == Some(&':') {
                let end = (i + 1..s.len()).find(|&j| !(s[j].is_ascii_alphanumeric() || s[j] == '$')).unwrap_or(s.len());
                if parse_ref(&s[i + 1..end].iter().collect::<String>()).is_some() {
                    text.extend(&s[i..end]);
                    i = end;
                }
            }
            continue;
        }
        // «Q1 Sales::B2», «Итого A1::C3»: слово-ссылка внутри имени таблицы — часть имени.
        let mut j = i;
        while j < s.len() && (s[j].is_alphanumeric() || matches!(s[j], ' ' | '\u{a0}' | '_' | '.' | '$')) {
            j += 1;
        }
        if s.get(j) == Some(&':') && s.get(j + 1) == Some(&':') {
            text.push_str(&word);
            continue;
        }
        match parse_ref(&word).filter(|_| s.get(i) != Some(&'(')) {
            Some(r) => {
                out.push(Piece::Text(std::mem::take(&mut text)));
                out.push(Piece::Ref(r));
            }
            None => text.push_str(&word),
        }
    }
    out.push(Piece::Text(text));
    out
}

/// Новый номер одной строки (столбца) при вставке или удалении перед `at`.
fn line(x: usize, at: usize, insert: bool) -> Option<usize> {
    match (insert, x.cmp(&at)) {
        (true, std::cmp::Ordering::Less) => Some(x),
        (true, _) => Some(x + 1),
        (false, std::cmp::Ordering::Less) => Some(x),
        (false, std::cmp::Ordering::Equal) => None,
        (false, std::cmp::Ordering::Greater) => Some(x - 1),
    }
}

/// Новые края диапазона строк (столбцов) `a..=b`: вставка внутри растягивает, удаление сжимает.
fn span(a: usize, b: usize, at: usize, insert: bool) -> Option<(usize, usize)> {
    let (lo, hi) = (a.min(b), a.max(b));
    if insert {
        return Some((a + (a >= at) as usize, b + (b >= at) as usize));
    }
    if lo == at && hi == at {
        return None;
    }
    let lo2 = lo - (lo > at) as usize;
    let hi2 = hi - (hi >= at) as usize;
    Some(if a <= b { (lo2, hi2) } else { (hi2, lo2) })
}

fn shift_one(r: Ref, shift: &RefShift) -> Option<Ref> {
    Some(match shift {
        RefShift::InsertRow { at } => Ref { row: line(r.row, *at, true)?, ..r },
        RefShift::DeleteRow { at } => Ref { row: line(r.row, *at, false)?, ..r },
        RefShift::InsertColumn { at } => Ref { col: line(r.col, *at, true)?, ..r },
        RefShift::DeleteColumn { at } => Ref { col: line(r.col, *at, false)?, ..r },
        RefShift::Rows { moved } => Ref { row: moved.get(r.row).copied().unwrap_or(r.row), ..r },
        RefShift::MoveRows { from, count, to } => Ref { row: moved_line(r.row, *from, *count, *to), ..r },
        RefShift::MoveColumns { from, count, to } => Ref { col: moved_line(r.col, *from, *count, *to), ..r },
    })
}

fn shift_range(a: Ref, b: Ref, shift: &RefShift) -> Option<(Ref, Ref)> {
    let rows = |at, insert| span(a.row, b.row, at, insert).map(|(x, y)| (Ref { row: x, ..a }, Ref { row: y, ..b }));
    let cols = |at, insert| span(a.col, b.col, at, insert).map(|(x, y)| (Ref { col: x, ..a }, Ref { col: y, ..b }));
    match shift {
        RefShift::InsertRow { at } => rows(*at, true),
        RefShift::DeleteRow { at } => rows(*at, false),
        RefShift::InsertColumn { at } => cols(*at, true),
        RefShift::DeleteColumn { at } => cols(*at, false),
        // Диапазон после сортировки — те же строки: в нём те же ячейки в другом порядке.
        RefShift::Rows { .. } => Some((a, b)),
        RefShift::MoveRows { from, count, to } => {
            let (x, y) = moved_span(a.row, b.row, *from, *count, *to);
            Some((Ref { row: x, ..a }, Ref { row: y, ..b }))
        }
        RefShift::MoveColumns { from, count, to } => {
            let (x, y) = moved_span(a.col, b.col, *from, *count, *to);
            Some((Ref { col: x, ..a }, Ref { col: y, ..b }))
        }
    }
}

/// Формула `src` после правки таблицы.
pub(super) fn shift_references(src: &str, shift: &RefShift) -> String {
    let ps = pieces(src);
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < ps.len() {
        match &ps[i] {
            Piece::Text(t) => out.push_str(t),
            Piece::Ref(a) => {
                let colon = matches!(ps.get(i + 1), Some(Piece::Text(t)) if t.trim() == ":");
                if let (true, Some(Piece::Ref(b))) = (colon, ps.get(i + 2)) {
                    match shift_range(*a, *b, shift) {
                        Some((a2, b2)) => {
                            a2.write(&mut out);
                            out.push(':');
                            b2.write(&mut out);
                        }
                        None => out.push_str(BROKEN),
                    }
                    i += 3;
                    continue;
                }
                match shift_one(*a, shift) {
                    Some(r) => r.write(&mut out),
                    None => out.push_str(BROKEN),
                }
            }
        }
        i += 1;
    }
    out
}

/// Формула `src` после правки таблицы номер `target` из `names` (имена таблиц слайда):
/// едут только ссылки «Имя::B1» и «Имя::A1:B3» на неё; текст в кавычках не трогаем.
fn shift_named_references(src: &str, names: &[String], target: usize, shift: &RefShift) -> String {
    let s: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < s.len() {
        // Имя — раньше кавычек, как при разборе формулы: в имени они бывают.
        let Some((k, len)) = table_prefix(&s, i, names) else {
            let c = s[i];
            if c == '"' || c == '«' {
                let close = if c == '"' { '"' } else { '»' };
                let end = (i + 1..s.len()).find(|&j| s[j] == close).map_or(s.len(), |j| j + 1);
                out.extend(&s[i..end]);
                i = end;
            } else {
                out.push(c);
                i += 1;
            }
            continue;
        };
        // Адрес за «Имя::»: ссылка или диапазон.
        let word_end = |from: usize| (from..s.len()).find(|&j| !(s[j].is_ascii_alphanumeric() || s[j] == '$')).unwrap_or(s.len());
        let a_end = word_end(i + len);
        let a = parse_ref(&s[i + len..a_end].iter().collect::<String>());
        let b_end = (s.get(a_end) == Some(&':')).then(|| word_end(a_end + 1));
        let b = b_end.and_then(|e| parse_ref(&s[a_end + 1..e].iter().collect::<String>()));
        let end = if b.is_some() { b_end.unwrap_or(a_end) } else { a_end };
        let (Some(a), true) = (a, k == target) else {
            out.extend(&s[i..end]);
            i = end;
            continue;
        };
        let prefix: String = s[i..i + len].iter().collect();
        let moved = match b {
            Some(b) => shift_range(a, b, shift).map(|(a, b)| {
                let mut t = String::new();
                a.write(&mut t);
                t.push(':');
                b.write(&mut t);
                t
            }),
            None => shift_one(a, shift).map(|a| {
                let mut t = String::new();
                a.write(&mut t);
                t
            }),
        };
        match moved {
            Some(text) => {
                out.push_str(&prefix);
                out.push_str(&text);
            }
            None => out.push_str(BROKEN),
        }
        i = end;
    }
    out
}

/// После правки таблицы `table` переписать ссылки на неё по имени во всех таблицах слайда,
/// в том числе в ней самой («Таблица 1::A2»), как в Keynote.
pub fn shift_slide_references(objects: &mut [SlideObject], table: &ObjectId, shift: &RefShift) {
    let tables = slide_tables(objects);
    let Some(target) = tables.iter().position(|t| &t.id == table) else { return };
    let names: Vec<String> = tables.into_iter().map(|t| t.name).collect();
    fn walk(objects: &mut [SlideObject], rewrite: &dyn Fn(&str) -> String) {
        for o in objects {
            match &mut o.content {
                ObjectContent::Table(t) => t.rewrite_formulas(rewrite),
                ObjectContent::Group(g) => walk(&mut g.objects, rewrite),
                _ => {}
            }
        }
    }
    walk(objects, &|src| shift_named_references(src, &names, target, shift));
}

/// Имена таблиц слайда (для `rename_slide_references`).
pub fn slide_table_names(objects: &[SlideObject]) -> Vec<(ObjectId, String)> {
    slide_tables(objects).into_iter().map(|t| (t.id, t.name)).collect()
}

/// Ссылки «Имя::B2» на таблицы, чьё имя сменилось после правки (`before` — имена до неё),
/// получают новое имя, как в Keynote. Имена таблиц слайда всегда разные (`slide_tables`),
/// поэтому ссылки не сливаются с чужими, даже если заголовок совпал с именем другой таблицы.
pub fn rename_slide_references(objects: &mut [SlideObject], before: &[(ObjectId, String)]) {
    let after = slide_table_names(objects);
    let renamed: Vec<Option<String>> = before
        .iter()
        .map(|(id, was)| after.iter().find(|(a, _)| a == id).map(|(_, n)| n).filter(|n| *n != was).cloned())
        .collect();
    if renamed.iter().all(Option::is_none) {
        return;
    }
    let names: Vec<String> = before.iter().map(|(_, n)| n.clone()).collect();
    fn walk(objects: &mut [SlideObject], rewrite: &dyn Fn(&str) -> String) {
        for o in objects {
            match &mut o.content {
                ObjectContent::Table(t) => t.rewrite_formulas(rewrite),
                ObjectContent::Group(g) => walk(&mut g.objects, rewrite),
                _ => {}
            }
        }
    }
    walk(objects, &|src| rename_table_prefixes(src, &names, &renamed));
}

/// Формула, где «Старое::» каждой переименованной таблицы стало «Новое::»; текст в кавычках — как был.
fn rename_table_prefixes(src: &str, names: &[String], renamed: &[Option<String>]) -> String {
    let s: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < s.len() {
        // Имя — раньше кавычек, как при разборе формулы: в имени они бывают.
        if let Some((k, len)) = table_prefix(&s, i, names) {
            match &renamed[k] {
                Some(name) => {
                    out.push_str(name);
                    out.push_str("::");
                }
                None => out.extend(&s[i..i + len]),
            }
            i += len;
            continue;
        }
        let c = s[i];
        if c == '"' || c == '«' {
            let close = if c == '"' { '"' } else { '»' };
            let end = (i + 1..s.len()).find(|&j| s[j] == close).map_or(s.len(), |j| j + 1);
            out.extend(&s[i..end]);
            i = end;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

impl TableObject {
    /// Переписать формулы всех ячеек после правки таблицы.
    pub(super) fn shift_formula_references(&mut self, shift: &RefShift) {
        self.rewrite_formulas(&|src| shift_references(src, shift));
    }

    fn rewrite_formulas(&mut self, rewrite: &dyn Fn(&str) -> String) {
        for row in &mut self.rows {
            for cell in &mut row.cells {
                let raw = cell.raw_text();
                if !raw.starts_with('=') {
                    continue;
                }
                let next = rewrite(&raw);
                if next == raw {
                    continue;
                }
                // Формула — один кусок текста: его вид остаётся, лишние куски уходят.
                let body = &mut cell.text.body;
                body.paragraphs.truncate(1);
                if let Some(p) = body.paragraphs.first_mut() {
                    p.runs.truncate(1);
                    if let Some(run) = p.runs.first_mut() {
                        run.text = next;
                    }
                }
            }
        }
    }
}

/// Формула, перенесённая на `rows` строк вниз и `cols` столбцов вправо (автозаполнение):
/// ссылки без «$» едут вместе с ней, с «$» стоят.
pub(super) fn move_references(src: &str, rows: usize, cols: usize) -> String {
    let mut out = String::with_capacity(src.len());
    for p in pieces(src) {
        match p {
            Piece::Text(t) => out.push_str(&t),
            Piece::Ref(r) => Ref { row: if r.row_fixed { r.row } else { r.row + rows }, col: if r.col_fixed { r.col } else { r.col + cols }, ..r }.write(&mut out),
        }
    }
    out
}
