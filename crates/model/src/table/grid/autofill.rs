//! Автозаполнение, как в Keynote: жёлтую точку выбранных ячеек тянут вниз или вправо,
//! и ячейки дальше заполняются по ряду. Из одной ячейки (замер Keynote 14.5): число и
//! дата копируются, текст с числом на конце растёт на единицу, дни недели и месяцы идут
//! по кругу (месяцы — строчными), формула едет со ссылками без «$». Из нескольких (по
//! справке Apple, не замерено): числа, даты и номера в тексте — тем же шагом, остальное
//! повторяется по кругу. Вид ячейки едет вместе с текстом. Так же — в редакторе
//! (app/src/editor/logic/tableAutofill.ts), общие случаи — fixtures/tableAutofillCases.json.
use super::super::formula_refs::move_references;
use super::super::parse_cell_number;
use crate::{TableCell, TableObject, TextBody};

/// Списки, по которым идёт ряд; ряд пишет их слова так, как они здесь.
const LISTS: &[&[&str]] = &[
    &["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"],
    &["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"],
    &["январь", "февраль", "март", "апрель", "май", "июнь", "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь"],
    &["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
    &["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
    &["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
];

/// Шаг ряда: одно значение — `single`, несколько — средний, если ряд ровный.
fn step_of(v: &[f64], single: f64) -> Option<f64> {
    if v.len() == 1 {
        return Some(single);
    }
    let step = (v[v.len() - 1] - v[0]) / (v.len() - 1) as f64;
    v.iter().enumerate().all(|(i, x)| (x - (v[0] + step * i as f64)).abs() < 1e-9).then_some(step)
}

/// Номер дня от 1970-01-01 и обратно (григорианский календарь).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}

/// «дд.мм.гггг» — номер дня.
fn date_day(s: &str) -> Option<i64> {
    let b = s.trim().as_bytes();
    if b.len() != 10 || b[2] != b'.' || b[5] != b'.' || ![0, 1, 3, 4, 6, 7, 8, 9].iter().all(|&i| b[i].is_ascii_digit()) {
        return None;
    }
    let n = |a: usize, z: usize| std::str::from_utf8(&b[a..z]).ok()?.parse::<i64>().ok();
    Some(days_from_civil(n(6, 10)?, n(3, 5)?, n(0, 2)?))
}

/// Текст до числа на конце и само число: «Пункт 7» — («Пункт », «7»).
fn numbered(s: &str) -> Option<(&str, &str)> {
    let cut = s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    (cut > 0 && cut < s.len()).then(|| s.split_at(cut))
}

/// Текст `k`-й новой ячейки (с единицы) после исходных; `None` — повторять исходные по кругу.
fn series_text(src: &[String], k: usize) -> Option<String> {
    if src.iter().any(|s| s.is_empty() || s.starts_with('=')) {
        return None;
    }
    let k = k as f64;
    if let Some(days) = src.iter().map(|s| date_day(s)).collect::<Option<Vec<_>>>() {
        let step = step_of(&days.iter().map(|&d| d as f64).collect::<Vec<_>>(), 0.0)?;
        if step == 0.0 || step.fract() != 0.0 {
            return None;
        }
        let (y, m, d) = civil_from_days(days[days.len() - 1] + (step * k) as i64);
        return Some(format!("{d:02}.{m:02}.{y}"));
    }
    if let Some(numbers) = src.iter().map(|s| parse_cell_number(s)).collect::<Option<Vec<_>>>() {
        let step = step_of(&numbers, 0.0)?;
        if step == 0.0 {
            return None;
        }
        let value = numbers[numbers.len() - 1] + step * k;
        // Дальше 15 знаков числа неточны — ряд не продолжаем; запись без «e», как в редакторе.
        if value.abs() >= 1e15 {
            return None;
        }
        let fixed = format!("{value:.10}");
        let text = fixed.trim_end_matches('0').trim_end_matches('.').to_string();
        return Some(if src.iter().any(|s| s.contains(',')) { text.replace('.', ",") } else { text });
    }
    if let Some(tails) = src.iter().map(|s| numbered(s)).collect::<Option<Vec<_>>>() {
        if tails.iter().all(|t| t.0 == tails[0].0) {
            let step = step_of(&tails.iter().map(|t| t.1.parse::<f64>().unwrap_or(0.0)).collect::<Vec<_>>(), 1.0)?;
            if step.fract() != 0.0 {
                return None;
            }
            let last = tails[tails.len() - 1].1;
            let n = last.parse::<f64>().ok()? + step * k;
            if n < 0.0 {
                return None;
            }
            let width = if last.starts_with('0') { last.len() } else { 0 };
            return Some(format!("{}{:0width$}", tails[0].0, n as u64));
        }
    }
    for list in LISTS {
        let Some(at) = src.iter().map(|s| list.iter().position(|w| w.to_lowercase() == s.trim().to_lowercase()).map(|i| i as f64)).collect::<Option<Vec<_>>>() else { continue };
        let step = step_of(&at, 1.0)?;
        if step.fract() != 0.0 {
            return None;
        }
        let n = list.len() as i64;
        return Some(list[(at[at.len() - 1] as i64 + step as i64 * k as i64).rem_euclid(n) as usize].to_string());
    }
    None
}

/// Ячейка `cell` с текстом `text`: вид первого абзаца и первого куска остаётся.
fn with_text(cell: &TableCell, text: &str) -> TableCell {
    let mut c = cell.clone();
    let mut p = cell.text.body.paragraphs.first().cloned().unwrap_or_default();
    let mut run = p.runs.first().cloned().unwrap_or_default();
    run.text = text.to_string();
    p.runs = vec![run];
    c.text.body = TextBody { paragraphs: vec![p] };
    c.col_span = 1;
    c.row_span = 1;
    c
}

impl TableObject {
    /// Протянуть жёлтую точку ячеек `from` (концы включительно) на `count` строк вниз
    /// (`down`) или столбцов вправо; за край таблицы — нет. Объединённые ячейки
    /// по пути — таблица не меняется, ответ `false`.
    pub fn autofill(&mut self, from: (usize, usize, usize, usize), down: bool, count: usize) -> bool {
        let (r0, c0, r1, c1) = from;
        if r0 > r1 || c0 > c1 || r1 >= self.rows.len() || c1 >= self.columns.len() {
            return false;
        }
        let n = count.min(if down { self.rows.len() - 1 - r1 } else { self.columns.len() - 1 - c1 });
        if n == 0 {
            return false;
        }
        let (re, ce) = if down { (r1 + n, c1) } else { (r1, c1 + n) };
        let layout = self.layout();
        if layout.places.iter().any(|p| p.r <= re && p.r_end > r0 && p.c <= ce && p.c_end > c0 && (p.r_end - p.r > 1 || p.c_end - p.c > 1)) {
            return false;
        }
        let at = |t: &TableObject, r: usize, c: usize| t.cell_index_at(r, c).map(|i| t.rows[r].cells[i].clone());
        let (lines, len) = if down { (c0..=c1, r1 - r0 + 1) } else { (r0..=r1, c1 - c0 + 1) };
        for line in lines {
            let place = |i: usize| if down { (r0 + i, line) } else { (line, c0 + i) };
            let Some(cells) = (0..len).map(|i| at(self, place(i).0, place(i).1)).collect::<Option<Vec<_>>>() else { return false };
            let src: Vec<String> = cells.iter().map(TableCell::raw_text).collect();
            for k in 1..=n {
                let j = len - 1 + k;
                let i = j % len;
                let series = series_text(&src, k);
                let source = &cells[if series.is_some() { len - 1 } else { i }];
                let text = series.unwrap_or_else(|| if src[i].starts_with('=') { if down { move_references(&src[i], j - i, 0) } else { move_references(&src[i], 0, j - i) } } else { src[i].clone() });
                let (r, c) = place(j);
                if let Some(cell) = self.cell_at_mut(r, c) {
                    *cell = with_text(source, &text);
                }
            }
        }
        true
    }
}
