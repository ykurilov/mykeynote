//! Дата и время, длительность: значения, запись, разбор, арифметика и функции.
use super::*;

/// Секунд в сутках.
pub(super) const DAY: f64 = 86400.0;

const DAY_NAMES: [&str; 7] = ["воскресенье", "понедельник", "вторник", "среда", "четверг", "пятница", "суббота"];
const MONTH_NAMES: [&str; 12] = ["январь", "февраль", "март", "апрель", "май", "июнь", "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь"];

/// Дней от 1.3.0000 по григорианскому календарю (счёт Говарда Хиннанта).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

fn epoch() -> i64 {
    days_from_civil(1899, 12, 30)
}

/// Порядковый номер дня по году, месяцу и дню; лишние месяцы и дни переносятся, как в Keynote.
pub(super) fn serial(y: i64, m: i64, d: i64) -> f64 {
    let months = y * 12 + (m - 1);
    (days_from_civil(months.div_euclid(12), months.rem_euclid(12) + 1, 1) + d - 1 - epoch()) as f64
}

/// Год, месяц, день даты.
pub(super) fn ymd(d: f64) -> (i64, i64, i64) {
    civil_from_days(d.floor() as i64 + epoch())
}

/// Время суток даты в целых секундах.
fn seconds_of_day(d: f64) -> i64 {
    (((d - d.floor()) * DAY).round() as i64).min(DAY as i64 - 1)
}

pub(super) fn days_in_month(y: i64, m: i64) -> i64 {
    (serial(y, m + 1, 1) - serial(y, m, 1)) as i64
}

/// «29.11.2026», «29.11.2026 14:30», только время — «14:30».
pub(super) fn format_date(d: f64) -> String {
    let secs = seconds_of_day(d);
    let time = if secs % 60 == 0 {
        format!("{:02}:{:02}", secs / 3600, secs / 60 % 60)
    } else {
        format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    };
    if d.floor() == 0.0 && secs > 0 {
        return time;
    }
    let (y, m, day) = ymd(d);
    let date = format!("{day:02}.{m:02}.{y:04}");
    if secs == 0 { date } else { format!("{date} {time}") }
}

/// «1нед 2д 3ч 4м 5с»; ноль — «0с».
pub(super) fn format_duration(s: f64) -> String {
    let sign = if s < 0.0 { "-" } else { "" };
    let total_ms = (s.abs() * 1000.0).round() as i64;
    let mut rest = total_ms;
    let mut parts = Vec::new();
    for (unit, ms) in [("нед", 604_800_000), ("д", 86_400_000), ("ч", 3_600_000), ("м", 60_000), ("с", 1000), ("мс", 1)] {
        if rest >= ms {
            parts.push(format!("{}{unit}", rest / ms));
            rest %= ms;
        }
    }
    if parts.is_empty() {
        return "0с".to_string();
    }
    format!("{sign}{}", parts.join(" "))
}

/// Время «чч:мм» или «чч:мм:сс» — доля суток.
fn parse_time(t: &str) -> Option<f64> {
    let parts: Vec<&str> = t.split(':').collect();
    if !(2..=3).contains(&parts.len()) || parts.iter().any(|p| p.is_empty() || p.len() > 2 || !p.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let h: f64 = parts[0].parse().ok()?;
    let m: f64 = parts[1].parse().ok()?;
    let s: f64 = parts.get(2).map_or(Some(0.0), |p| p.parse().ok())?;
    (h < 24.0 && m < 60.0 && s < 60.0).then_some((h * 3600.0 + m * 60.0 + s) / DAY)
}

/// Дата из текста: «29.11.2026», «29.11.2026 14:30», «2026-11-29», «14:30».
pub(super) fn parse_date(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    let (date, time) = match raw.split_once(' ') {
        Some((d, t)) => (d, Some(t.trim())),
        None if raw.contains(':') => return parse_time(raw),
        None => (raw, None),
    };
    let nums: Vec<&str> = if date.contains('.') { date.split('.').collect() } else { date.split('-').collect() };
    if nums.len() != 3 || nums.iter().any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let (y, m, d) = if date.contains('.') { (nums[2], nums[1], nums[0]) } else { (nums[0], nums[1], nums[2]) };
    if y.len() != 4 {
        return None;
    }
    let (y, m, d): (i64, i64, i64) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    if !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
        return None;
    }
    let t = match time {
        Some(t) => parse_time(t)?,
        None => 0.0,
    };
    Some(serial(y, m, d) + t)
}

/// Длительность из текста: «2нед 3д 4ч 5м 6с 7мс», «1h 30m»; единицы обязательны.
pub(super) fn parse_duration(raw: &str) -> Option<f64> {
    let s: Vec<char> = raw.trim().chars().collect();
    let (s, sign) = match s.first() {
        Some('-') => (&s[1..], -1.0),
        _ => (&s[..], 1.0),
    };
    let mut i = 0;
    let mut total = 0.0;
    let mut any = false;
    while i < s.len() {
        while i < s.len() && s[i] == ' ' {
            i += 1;
        }
        if i == s.len() {
            break;
        }
        let start = i;
        while i < s.len() && (s[i].is_ascii_digit() || s[i] == ',' || s[i] == '.') {
            i += 1;
        }
        let number: f64 = s[start..i].iter().collect::<String>().replace(',', ".").parse().ok()?;
        while i < s.len() && s[i] == ' ' {
            i += 1;
        }
        let ustart = i;
        while i < s.len() && s[i].is_alphabetic() {
            i += 1;
        }
        let unit: String = s[ustart..i].iter().collect::<String>().to_lowercase();
        let seconds = match unit.as_str() {
            "нед" | "н" | "w" | "wk" => 604_800.0,
            "д" | "дн" | "d" => DAY,
            "ч" | "h" => 3600.0,
            "м" | "мин" | "m" | "min" => 60.0,
            "с" | "сек" | "s" | "sec" => 1.0,
            "мс" | "ms" => 0.001,
            _ => return None,
        };
        total += number * seconds;
        any = true;
    }
    any.then_some(sign * total)
}

/// Даты — от 1 января 1 года до 31 декабря 9999 года, как в Keynote; иначе ошибка,
/// чтобы счёт календаря не переполнялся и циклы по дням не уходили в бесконечность.
fn checked(d: f64) -> Res<f64> {
    if (-693_593.0..2_958_466.0).contains(&d) { Ok(d) } else { Err(TOO_BIG) }
}

fn date(d: f64) -> Res<Val> {
    checked(d).map(Val::Date)
}

/// Сдвиг в месяцах и слагаемые ДАТА — не дальше календаря Keynote.
fn months_arg(v: f64) -> Res<i64> {
    if v.abs() <= 120_000.0 { Ok(v.trunc() as i64) } else { Err(TOO_BIG) }
}

/// Сложение и вычитание с датами и длительностями.
pub(super) fn add(a: Val, b: Val, minus: bool) -> Res<Val> {
    let k = if minus { -1.0 } else { 1.0 };
    Ok(match (&a, &b) {
        (Val::Date(d), Val::Date(e)) if minus => Val::Duration((d - e) * DAY),
        (Val::Date(_), Val::Date(_)) => return Err(NOT_DURATION),
        (Val::Date(d), Val::Duration(s)) => date(d + k * s / DAY)?,
        (Val::Duration(s), Val::Date(d)) if !minus => date(d + s / DAY)?,
        (Val::Date(d), other) => date(d + k * other.number()?)?,
        (other, Val::Date(d)) if !minus => date(d + other.number()?)?,
        (Val::Duration(s), Val::Duration(t)) => Val::Duration(s + k * t),
        _ => {
            return n(sum_without_residue([a.number()?, k * b.number()?]));
        }
    })
}

/// Умножение и деление длительностей на число; длительность на длительность — число.
pub(super) fn mul(a: Val, b: Val, div: bool) -> Res<Val> {
    let y = b.number()?;
    if div && y == 0.0 {
        return Err(DIV_ZERO);
    }
    Ok(match (&a, &b, div) {
        (Val::Duration(s), Val::Duration(t), true) => Val::Number(s / t),
        (Val::Duration(s), Val::Number(_), false) => Val::Duration(s * y),
        (Val::Number(x), Val::Duration(s), false) => Val::Duration(s * x),
        (Val::Duration(s), Val::Number(_), true) => Val::Duration(s / y),
        _ => return n(if div { a.number()? / y } else { a.number()? * y }),
    })
}

/// Значение как дата: дата, текст с датой или число дней.
pub(super) fn as_date(v: &Val) -> Res<f64> {
    match v {
        Val::Date(d) => Ok(*d),
        Val::Number(x) => checked(*x),
        Val::Text(t) => parse_date(t).ok_or(NOT_DATE),
        _ => Err(NOT_DATE),
    }
}

/// Значение как длительность в секундах.
fn as_duration(v: &Val) -> Res<f64> {
    match v {
        Val::Duration(s) => Ok(*s),
        Val::Text(t) => parse_duration(t).ok_or(NOT_DURATION),
        _ => Err(NOT_DURATION),
    }
}

fn date_arg(args: &[Arg], i: usize) -> Res<f64> {
    as_date(&args.get(i).ok_or(ARGUMENTS)?.one()?)
}

/// День недели: 0 — воскресенье.
fn weekday(d: f64) -> i64 {
    (d.floor() as i64 + 6).rem_euclid(7)
}

/// Дата плюс `months` месяцев; день уменьшается до конца месяца.
fn shift_months(d: f64, months: i64) -> f64 {
    let (y, m, day) = ymd(d);
    let total = y * 12 + m - 1 + months;
    let (y2, m2) = (total.div_euclid(12), total.rem_euclid(12) + 1);
    serial(y2, m2, day.min(days_in_month(y2, m2)))
}

/// Выходные: суббота и воскресенье, и даты из списка праздников.
/// Праздники по возрастанию, без повторов.
fn holidays(args: &[Arg], i: usize) -> Res<Vec<f64>> {
    let mut off: Vec<f64> = args.get(i).map_or(Ok(Vec::new()), |a| a.values().iter().filter(|v| **v != Val::Empty).map(|v| as_date(v).map(f64::floor)).collect())?;
    off.sort_by(f64::total_cmp);
    off.dedup();
    Ok(off)
}

fn is_workday(d: f64, off: &[f64]) -> bool {
    !matches!(weekday(d), 0 | 6) && off.binary_search_by(|h| h.total_cmp(&d)).is_err()
}

/// Будни с `lo` по `hi` включительно без праздников — без перебора дней.
fn workdays_between(lo: f64, hi: f64, off: &[f64]) -> f64 {
    let days = hi - lo + 1.0;
    let weeks = (days / 7.0).floor();
    let rest = (0..(days - weeks * 7.0) as i64).filter(|k| !matches!(weekday(lo + weeks * 7.0 + *k as f64), 0 | 6)).count() as f64;
    let holidays = off.iter().filter(|h| (lo..=hi).contains(*h) && !matches!(weekday(**h), 0 | 6)).count() as f64;
    weeks * 5.0 + rest - holidays
}

/// ISO-номер недели: неделя с понедельника, первая — с четвергом года.
fn iso_week(d: f64) -> f64 {
    let d = d.floor();
    let monday_based = (weekday(d) + 6) % 7;
    let thursday = d - monday_based as f64 + 3.0;
    let (y, _, _) = ymd(thursday);
    ((thursday - serial(y, 1, 1)) / 7.0).floor() + 1.0
}

/// Дни между датами по 30 дней в месяце: американское правило или европейское.
pub(super) fn days360(a: f64, b: f64, european: bool) -> f64 {
    let ((y1, m1, mut d1), (y2, m2, mut d2)) = (ymd(a), ymd(b));
    let last_of_feb = |y: i64, m: i64, d: i64| m == 2 && d == days_in_month(y, 2);
    if european {
        d1 = d1.min(30);
        d2 = d2.min(30);
    } else {
        if last_of_feb(y1, m1, d1) && last_of_feb(y2, m2, d2) {
            d2 = 30;
        }
        if last_of_feb(y1, m1, d1) || d1 == 31 {
            d1 = 30;
        }
        if d2 == 31 && d1 == 30 {
            d2 = 30;
        }
    }
    ((y2 - y1) * 360 + (m2 - m1) * 30 + d2 - d1) as f64
}

fn is_leap(y: i64) -> bool {
    days_in_month(y, 2) == 29
}

/// Доля года между датами по способу счёта дней: 0 — 30/360 американский, 1 — фактический,
/// 2 — фактические дни из 360, 3 — из 365, 4 — 30/360 европейский.
pub(super) fn year_fraction(a: f64, b: f64, basis: f64) -> Res<f64> {
    let (a, b) = (a.floor().min(b.floor()), a.floor().max(b.floor()));
    let days = b - a;
    Ok(match basis.trunc() as i64 {
        0 => days360(a, b, false) / 360.0,
        2 => days / 360.0,
        3 => days / 365.0,
        4 => days360(a, b, true) / 360.0,
        1 => {
            let ((y1, m1, d1), (y2, ..)) = (ymd(a), ymd(b));
            let within_year = b <= serial(y1 + 1, m1, d1);
            let year = if y1 == y2 {
                if is_leap(y1) { 366.0 } else { 365.0 }
            } else if within_year {
                // Через 29 февраля — год из 366 дней.
                let leap_day = |y: i64| is_leap(y) && (a..=b).contains(&serial(y, 2, 29));
                if leap_day(y1) || leap_day(y2) { 366.0 } else { 365.0 }
            } else {
                (serial(y2 + 1, 1, 1) - serial(y1, 1, 1)) / (y2 - y1 + 1) as f64
            };
            days / year
        }
        _ => return Err(BAD_VALUE),
    })
}

pub(super) fn call(name: &str, args: &[Arg]) -> Res<Val> {
    match name {
        "DAYS360" | "ДНЕЙ360" => {
            between(args, 2, 3)?;
            let european = args.get(2).map_or(Ok(false), |a| a.one()?.truthy())?;
            n(days360(date_arg(args, 0)?, date_arg(args, 1)?, european))
        }
        "YEARFRAC" | "ДОЛЯГОДА" => {
            let a = between(args, 2, 3)?;
            n(year_fraction(date_arg(args, 0)?, date_arg(args, 1)?, opt_number(&a, 2, 0.0)?)?)
        }
        "DATE" | "ДАТА" => {
            let a = fixed(args, 3)?;
            let (y, m) = (months_arg(a[0].number()?)?, months_arg(a[1].number()?)?);
            let d = a[2].number()?;
            if d.abs() > 4e6 {
                return Err(TOO_BIG);
            }
            date(serial(y, m, d.trunc() as i64))
        }
        "TIME" | "ВРЕМЯ" => {
            let a = fixed(args, 3)?;
            let secs = a[0].number()? * 3600.0 + a[1].number()? * 60.0 + a[2].number()?;
            Ok(Val::Date((secs / DAY).rem_euclid(1.0)))
        }
        "DATEVALUE" | "ДАТАЗНАЧ" => Ok(Val::Date(as_date(&fixed(args, 1)?[0])?.floor())),
        "TIMEVALUE" | "ВРЕМЗНАЧ" => {
            let d = as_date(&fixed(args, 1)?[0])?;
            n(seconds_of_day(d) as f64 / DAY)
        }
        "DAY" | "ДЕНЬ" => n(ymd(date_arg(args, 0)?).2 as f64),
        "MONTH" | "МЕСЯЦ" => n(ymd(date_arg(args, 0)?).1 as f64),
        "YEAR" | "ГОД" => n(ymd(date_arg(args, 0)?).0 as f64),
        "HOUR" | "ЧАС" => n((seconds_of_day(date_arg(args, 0)?) / 3600) as f64),
        "MINUTE" | "МИНУТЫ" => n((seconds_of_day(date_arg(args, 0)?) / 60 % 60) as f64),
        "SECOND" | "СЕКУНДЫ" => n((seconds_of_day(date_arg(args, 0)?) % 60) as f64),
        "DAYNAME" | "ИМЯДНЯ" => {
            let v = fixed(args, 1)?.remove(0);
            let day = match v {
                Val::Number(k) if (1.0..8.0).contains(&k) => k.trunc() as i64 - 1,
                Val::Number(_) => return Err(BAD_VALUE),
                other => weekday(as_date(&other)?),
            };
            Ok(Val::Text(DAY_NAMES[day as usize].to_string()))
        }
        "MONTHNAME" | "ИМЯМЕСЯЦ" => {
            let k = fixed(args, 1)?[0].number()?.trunc();
            if !(1.0..=12.0).contains(&k) {
                return Err(BAD_VALUE);
            }
            Ok(Val::Text(MONTH_NAMES[k as usize - 1].to_string()))
        }
        "WEEKDAY" | "ДЕНЬНЕД" => {
            let a = between(args, 1, 2)?;
            let w = weekday(as_date(&a[0])?);
            n(match opt_number(&a, 1, 1.0)? as i64 {
                1 => w + 1,
                2 => (w + 6) % 7 + 1,
                3 => (w + 6) % 7,
                _ => return Err(BAD_VALUE),
            } as f64)
        }
        "ISOWEEKNUM" | "НОМНЕДЕЛISO" => n(iso_week(date_arg(args, 0)?)),
        "WEEKNUM" | "НОМНЕДЕЛИ" => {
            let a = between(args, 1, 2)?;
            let d = as_date(&a[0])?.floor();
            // Первая неделя — с 1 января; неделя начинается с воскресенья (1) или понедельника (2).
            let shift = match opt_number(&a, 1, 1.0)? as i64 {
                1 => 0,
                2 => 6,
                _ => return Err(BAD_VALUE),
            };
            let (y, _, _) = ymd(d);
            let jan1 = serial(y, 1, 1);
            let lead = (weekday(jan1) + shift) % 7;
            n(((d - jan1 + lead as f64) / 7.0).floor() + 1.0)
        }
        "EDATE" | "ДАТАМЕС" => {
            let a = fixed(args, 2)?;
            date(shift_months(as_date(&a[0])?, months_arg(a[1].number()?)?))
        }
        "EOMONTH" | "КОНМЕСЯЦА" => {
            let a = fixed(args, 2)?;
            let (y, m, _) = ymd(as_date(&a[0])?);
            date(serial(y, m + months_arg(a[1].number()?)? + 1, 1) - 1.0)
        }
        "DATEDIF" | "РАЗНДАТ" => {
            let a = fixed(args, 3)?;
            let (start, end) = (as_date(&a[0])?.floor(), as_date(&a[1])?.floor());
            if start > end {
                return Err(BAD_VALUE);
            }
            let ((y1, m1, d1), (y2, m2, d2)) = (ymd(start), ymd(end));
            let months = (y2 * 12 + m2) - (y1 * 12 + m1) - i64::from(d2 < d1);
            n(match a[2].text().to_uppercase().as_str() {
                "D" => end - start,
                "M" => months as f64,
                "Y" => (months / 12) as f64,
                "YM" => (months % 12) as f64,
                "MD" => end - shift_months(start, months),
                "YD" => {
                    let years = months / 12;
                    end - shift_months(start, years * 12)
                }
                _ => return Err(BAD_VALUE),
            })
        }
        "NETWORKDAYS" | "ЧИСТРАБДНИ" => {
            if !(2..=3).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let (a, b) = (date_arg(args, 0)?.floor(), date_arg(args, 1)?.floor());
            let off = holidays(args, 2)?;
            let (lo, hi) = (a.min(b), a.max(b));
            let count = workdays_between(lo, hi, &off);
            n(if a > b { -count } else { count })
        }
        "WORKDAY" | "РАБДЕНЬ" => {
            if !(2..=3).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let mut d = date_arg(args, 0)?.floor();
            let mut left = args[1].one()?.number()?.trunc();
            let off = holidays(args, 2)?;
            if left.abs() > MAX_STEPS {
                return Err(TOO_BIG);
            }
            let step = left.signum();
            // Целыми неделями: 7 дней — 5 будней; праздники-будни на пропущенном отрезке
            // возвращают свои дни в остаток. Остаток сокращается, пока не уложится в неделю.
            while left.abs() > 5.0 {
                let weeks = ((left.abs() - 1.0) / 5.0).floor();
                let next = d + step * weeks * 7.0;
                let (lo, hi) = if step > 0.0 { (d + 1.0, next) } else { (next, d - 1.0) };
                let skipped = off[off.partition_point(|h| *h < lo)..off.partition_point(|h| *h <= hi)].iter().filter(|h| !matches!(weekday(**h), 0 | 6)).count();
                d = next;
                left -= step * (weeks * 5.0 - skipped as f64);
            }
            while left != 0.0 {
                d += step;
                if is_workday(d, &off) {
                    left -= step;
                }
            }
            date(d)
        }
        "DURATION" | "ДЛИТ" => {
            let a = between(args, 1, 6)?;
            let units = [604_800.0, DAY, 3600.0, 60.0, 1.0, 0.001];
            let mut total = 0.0;
            for (v, k) in a.iter().zip(units) {
                total += v.number()? * k;
            }
            Ok(Val::Duration(total))
        }
        "DUR2WEEKS" | "ДЛИТ.В.НЕД" => in_units(args, 604_800.0),
        "DUR2DAYS" | "ДЛИТ.В.ДНИ" => in_units(args, DAY),
        "DUR2HOURS" | "ДЛИТ.В.ЧАС" => in_units(args, 3600.0),
        "DUR2MINUTES" | "ДЛИТ.В.МИН" => in_units(args, 60.0),
        "DUR2SECONDS" | "ДЛИТ.В.СЕК" => in_units(args, 1.0),
        "DUR2MILLISECONDS" | "ДЛИТ.В.МИЛЛИСЕК" => in_units(args, 0.001),
        "STRIPDURATION" | "УДАЛДЛИТИЗЧИСЕЛ" => match fixed(args, 1)?.remove(0) {
            Val::Duration(s) => n(s / DAY),
            Val::Text(t) => parse_duration(&t).map_or(Err(NOT_NUMBER), |s| n(s / DAY)),
            v => n(v.number()?),
        },
        _ => Err(UNKNOWN_FUNCTION),
    }
}

/// Длительность в выбранных единицах.
fn in_units(args: &[Arg], unit: f64) -> Res<Val> {
    n(as_duration(&fixed(args, 1)?[0])? / unit)
}
