//! Формат «Длительность»: разбор «1:30:00», «1ч 30м», «90 мин» и показ по-русски.
use super::{DurationStyle, DurationUnit};

const UNITS: [DurationUnit; 5] = [DurationUnit::Weeks, DurationUnit::Days, DurationUnit::Hours, DurationUnit::Minutes, DurationUnit::Seconds];

impl DurationUnit {
    fn seconds(self) -> f64 {
        match self {
            DurationUnit::Weeks => 604_800.0,
            DurationUnit::Days => 86_400.0,
            DurationUnit::Hours => 3_600.0,
            DurationUnit::Minutes => 60.0,
            DurationUnit::Seconds => 1.0,
        }
    }

    fn short(self) -> &'static str {
        match self {
            DurationUnit::Weeks => "нед",
            DurationUnit::Days => "д",
            DurationUnit::Hours => "ч",
            DurationUnit::Minutes => "м",
            DurationUnit::Seconds => "с",
        }
    }

    /// Одна, две-четыре, пять единиц.
    fn words(self) -> [&'static str; 3] {
        match self {
            DurationUnit::Weeks => ["неделя", "недели", "недель"],
            DurationUnit::Days => ["день", "дня", "дней"],
            DurationUnit::Hours => ["час", "часа", "часов"],
            DurationUnit::Minutes => ["минута", "минуты", "минут"],
            DurationUnit::Seconds => ["секунда", "секунды", "секунд"],
        }
    }
}

/// Текст ячейки; `None` — не длительность, показывать как ввели.
/// Голое число считается в самых мелких единицах диапазона, без них — в минутах.
pub(super) fn show(raw: &str, style: DurationStyle, largest: Option<DurationUnit>, smallest: Option<DurationUnit>) -> Option<String> {
    let total = parse(raw, smallest.unwrap_or(DurationUnit::Minutes))?;
    let (auto_hi, auto_lo) = auto_range(total, style);
    let mut hi = largest.unwrap_or(auto_hi);
    let mut lo = smallest.unwrap_or(auto_lo);
    if hi > lo {
        std::mem::swap(&mut hi, &mut lo);
    }
    let range: Vec<DurationUnit> = UNITS.iter().copied().filter(|u| *u >= hi && *u <= lo).collect();
    let mut rest = (total / lo.seconds()).round() as u64 * lo.seconds() as u64;
    let parts: Vec<(DurationUnit, u64)> = range
        .iter()
        .map(|u| {
            let size = u.seconds() as u64;
            let n = rest / size;
            rest -= n * size;
            (*u, n)
        })
        .collect();
    Some(match style {
        DurationStyle::Compact => parts.iter().enumerate().map(|(i, (_, n))| if i == 0 { n.to_string() } else { format!("{n:02}") }).collect::<Vec<_>>().join(":"),
        DurationStyle::Short => parts.iter().map(|(u, n)| format!("{n}{}", u.short())).collect::<Vec<_>>().join(" "),
        DurationStyle::Full => parts.iter().map(|(u, n)| format!("{n} {}", plural(*n, u.words()))).collect::<Vec<_>>().join(" "),
    })
}

/// Единицы по значению: от крупной ненулевой до мелкой ненулевой; «1:30:00» — не мельче часов и секунд.
fn auto_range(total: f64, style: DurationStyle) -> (DurationUnit, DurationUnit) {
    let mut rest = total.round() as u64;
    let nonzero: Vec<DurationUnit> = UNITS
        .iter()
        .copied()
        .filter(|u| {
            let size = u.seconds() as u64;
            let n = rest / size;
            rest -= n * size;
            n > 0
        })
        .collect();
    let (hi, lo) = match (nonzero.first(), nonzero.last()) {
        (Some(h), Some(l)) => (*h, *l),
        _ => (DurationUnit::Minutes, DurationUnit::Minutes),
    };
    match style {
        DurationStyle::Compact => (hi.min(DurationUnit::Hours), DurationUnit::Seconds),
        _ => (hi, lo),
    }
}

fn plural(n: u64, [one, few, many]: [&'static str; 3]) -> &'static str {
    match (n % 10, n % 100) {
        (1, r) if r != 11 => one,
        (2..=4, r) if !(12..=14).contains(&r) => few,
        _ => many,
    }
}

fn parse(raw: &str, bare_unit: DurationUnit) -> Option<f64> {
    let s = raw.trim().to_lowercase().replace(',', ".");
    if s.is_empty() {
        return None;
    }
    let number = |p: &str| -> Option<f64> { (!p.is_empty() && p.chars().all(|c| c.is_ascii_digit() || c == '.')).then(|| p.parse().ok()).flatten() };
    if let Some(n) = number(&s) {
        return Some(n * bare_unit.seconds());
    }
    if s.contains(':') {
        let parts: Vec<f64> = s.split(':').map(number).collect::<Option<_>>()?;
        let units: &[DurationUnit] = match parts.len() {
            2 => &UNITS[2..4],
            3 => &UNITS[2..5],
            4 => &UNITS[1..5],
            _ => return None,
        };
        return Some(parts.iter().zip(units).map(|(n, u)| n * u.seconds()).sum());
    }
    // «2д 5ч», «1 час 30 минут», «90 мин», «1нед».
    let mut total = 0.0;
    let mut chars = s.chars().peekable();
    let mut any = false;
    loop {
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        if chars.peek().is_none() {
            break;
        }
        let num: String = std::iter::from_fn(|| chars.next_if(|c| c.is_ascii_digit() || *c == '.')).collect();
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        let word: String = std::iter::from_fn(|| chars.next_if(|c| c.is_alphabetic())).collect();
        while chars.next_if(|c| *c == '.').is_some() {}
        let n = number(&num)?;
        total += n * unit_of(&word)?.seconds();
        any = true;
    }
    any.then_some(total)
}

fn unit_of(word: &str) -> Option<DurationUnit> {
    let w = word;
    Some(if w.starts_with("нед") || w == "н" || w.starts_with('w') {
        DurationUnit::Weeks
    } else if w.starts_with('д') || w.starts_with('d') {
        DurationUnit::Days
    } else if w.starts_with('ч') || w.starts_with('h') {
        DurationUnit::Hours
    } else if w.starts_with("мин") || w == "м" || w.starts_with('m') {
        DurationUnit::Minutes
    } else if w.starts_with('с') || w.starts_with('s') {
        DurationUnit::Seconds
    } else {
        return None;
    })
}
