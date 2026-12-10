//! Формат «Дата и время»: разбор введённого и показ — по-русски или по языку документа.
use super::{DateStyle, TimeStyle};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Date {
    year: i32,
    month: u32,
    day: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Time {
    hour: u32,
    minute: u32,
    second: u32,
}

const MONTHS: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
const MONTHS_SHORT: [&str; 12] = ["янв.", "февр.", "мар.", "апр.", "мая", "июн.", "июл.", "авг.", "сент.", "окт.", "нояб.", "дек."];
const WEEKDAYS: [&str; 7] = ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"];

/// Текст ячейки в выбранном виде; `None` — не дата и не время, показывать как ввели.
pub(super) fn show(raw: &str, date_style: DateStyle, time_style: TimeStyle) -> Option<String> {
    let (date, time) = parse(raw.trim())?;
    let ymd = date.map(|d| (d.year, d.month as u8, d.day as u8));
    if let Some(s) = crate::locale::date_time_text(ymd, time.map(|t| (t.hour as u8, t.minute as u8, t.second as u8)), date_style, time_style) {
        return Some(s);
    }
    let mut parts = Vec::new();
    if let Some(d) = date {
        if let Some(s) = show_date(d, date_style) {
            parts.push(s);
        }
    }
    if let Some(t) = time {
        match time_style {
            TimeStyle::None => {}
            TimeStyle::Short => parts.push(format!("{}:{:02}", t.hour, t.minute)),
            TimeStyle::Medium => parts.push(format!("{}:{:02}:{:02}", t.hour, t.minute, t.second)),
        }
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

fn show_date(d: Date, style: DateStyle) -> Option<String> {
    let m = (d.month - 1) as usize;
    Some(match style {
        DateStyle::None => return None,
        DateStyle::Short => format!("{:02}.{:02}.{:02}", d.day, d.month, d.year.rem_euclid(100)),
        DateStyle::Numeric => format!("{:02}.{:02}.{}", d.day, d.month, d.year),
        DateStyle::Medium => format!("{} {} {} г.", d.day, MONTHS_SHORT[m], d.year),
        DateStyle::Long => format!("{} {} {} г.", d.day, MONTHS[m], d.year),
        DateStyle::Full => format!("{}, {} {} {} г.", WEEKDAYS[weekday(d)], d.day, MONTHS[m], d.year),
    })
}

/// «2026-11-28», «28.11.2026», «28.11.26», за ними через пробел или «T» — «14:30[:15]»; или только время.
fn parse(s: &str) -> Option<(Option<Date>, Option<Time>)> {
    if s.is_empty() {
        return None;
    }
    if let Some(t) = parse_time(s) {
        return Some((None, Some(t)));
    }
    let (d, rest) = match s.find([' ', 'T']) {
        Some(i) => (&s[..i], Some(s[i + 1..].trim())),
        None => (s, None),
    };
    let date = parse_date(d)?;
    let time = match rest {
        Some(r) if !r.is_empty() => Some(parse_time(r)?),
        _ => None,
    };
    Some((Some(date), time))
}

fn nums(s: &str, sep: char) -> Option<Vec<(u32, usize)>> {
    s.split(sep).map(|p| (!p.is_empty() && p.chars().all(|c| c.is_ascii_digit())).then(|| p.parse().ok().map(|n| (n, p.len()))).flatten()).collect()
}

fn parse_date(s: &str) -> Option<Date> {
    let d = if s.contains('-') {
        match nums(s, '-')?.as_slice() {
            [(y, 4), (m, _), (d, _)] => Date { year: *y as i32, month: *m, day: *d },
            _ => return None,
        }
    } else {
        match nums(s, '.')?.as_slice() {
            [(d, _), (m, _), (y, 4)] => Date { year: *y as i32, month: *m, day: *d },
            [(d, _), (m, _), (y, 2)] => Date { year: 2000 + *y as i32, month: *m, day: *d },
            _ => return None,
        }
    };
    ((1..=12).contains(&d.month) && d.day >= 1 && d.day <= days_in_month(d.year, d.month)).then_some(d)
}

fn parse_time(s: &str) -> Option<Time> {
    let t = match nums(s, ':')?.as_slice() {
        [(h, _), (m, 2)] => Time { hour: *h, minute: *m, second: 0 },
        [(h, _), (m, 2), (sec, 2)] => Time { hour: *h, minute: *m, second: *sec },
        _ => return None,
    };
    (t.hour < 24 && t.minute < 60 && t.second < 60).then_some(t)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// День недели, 0 — понедельник (счёт дней от 1970-01-01, четверга).
fn weekday(d: Date) -> usize {
    let y = d.year as i64 - if d.month <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = d.month as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d.day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    (days + 3).rem_euclid(7) as usize
}
