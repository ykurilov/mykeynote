//! Текстовые функции: склейка, части строки, поиск и замена, запись чисел.
use super::*;

/// Образец поиска: РЕГВЫРАЖЕН — как задан; текст — регулярное выражение с учётом регистра
/// или (`literal`) сам текст без учёта регистра.
fn pattern(v: &Val, literal: bool) -> Res<regex::Regex> {
    let (source, case) = match v {
        Val::Regex(p, case) => (p.clone(), *case),
        v if literal => (regex::escape(&v.text()), false),
        v => (v.text(), true),
    };
    regex::RegexBuilder::new(&source).case_insensitive(!case).size_limit(1 << 20).build().map_err(|_| BAD_REGEX)
}

const BAD_REGEX: Fail = Fail::Error("Неверное регулярное выражение.");

pub(super) fn call(name: &str, args: &[Arg]) -> Res<Val> {
    match name {
        "REGEX" | "РЕГВЫРАЖЕН" => {
            let a = between(args, 1, 2)?;
            let case = a.get(1).map_or(Ok(true), Val::truthy)?;
            let v = Val::Regex(a[0].text(), case);
            pattern(&v, false)?;
            Ok(v)
        }
        "COUNTMATCHES" | "СЧЕТСООТВ" | "СЧЁТСООТВ" => {
            let a = fixed(args, 2)?;
            n(pattern(&a[1], true)?.find_iter(&a[0].text()).count() as f64)
        }
        "REGEX.EXTRACT" | "РЕГВЫРАЖЕН.ИЗВЛЕЧ" => {
            let a = between(args, 2, 4)?;
            let source = a[0].text();
            let found: Vec<regex::Captures> = pattern(&a[1], false)?.captures_iter(&source).collect();
            // Номер совпадения: с начала, а отрицательный — с конца.
            let k = opt_number(&a, 2, 1.0)?.trunc();
            let at = if k > 0.0 { k as usize - 1 } else if k < 0.0 && (-k) as usize <= found.len() { found.len() - (-k) as usize } else { usize::MAX };
            let m = found.get(at).ok_or(NOT_FOUND)?;
            let group = opt_number(&a, 3, 0.0)?.trunc();
            if group < 0.0 {
                return Err(BAD_VALUE);
            }
            Ok(Val::Text(m.get(group as usize).ok_or(NOT_FOUND)?.as_str().to_string()))
        }
        "CONCATENATE" | "СЦЕПИТЬ" | "CONCAT" | "СЦЕП" | "КОНКАТ" => Ok(Val::Text(flatten(args).iter().map(|(v, _)| v.text()).collect())),
        "TEXTJOIN" | "СОЕДТЕКСТ" => {
            if args.len() < 3 {
                return Err(ARGUMENTS);
            }
            let sep = args[0].one()?.text();
            let skip_empty = args[1].one()?.truthy()?;
            let parts: Vec<String> = flatten(&args[2..]).iter().map(|(v, _)| v.text()).filter(|t| !(skip_empty && t.is_empty())).collect();
            Ok(Val::Text(parts.join(&sep)))
        }
        "CHAR" | "СИМВОЛ" => {
            let code = fixed(args, 1)?[0].number()?.trunc();
            if !(1.0..=1_114_111.0).contains(&code) {
                return Err(BAD_VALUE);
            }
            char::from_u32(code as u32).map(|c| Val::Text(c.to_string())).ok_or(BAD_VALUE)
        }
        "CODE" | "КОДСИМВ" => {
            let t = text_arg(args, 0, 1, 1)?;
            t.chars().next().map_or(Err(BAD_VALUE), |c| n(c as u32 as f64))
        }
        "PLAINTEXT" | "ПРОСТОЙ ТЕКСТ" => Ok(Val::Text(fixed(args, 1)?[0].text())),
        "CLEAN" | "ПЕЧСИМВ" => Ok(Val::Text(text_arg(args, 0, 1, 1)?.chars().filter(|c| !c.is_control()).collect())),
        "TRIM" | "СЖПРОБЕЛЫ" => Ok(Val::Text(text_arg(args, 0, 1, 1)?.split_whitespace().collect::<Vec<_>>().join(" "))),
        "LOWER" | "СТРОЧН" => Ok(Val::Text(text_arg(args, 0, 1, 1)?.to_lowercase())),
        "UPPER" | "ПРОПИСН" => Ok(Val::Text(text_arg(args, 0, 1, 1)?.to_uppercase())),
        "PROPER" | "ПРОПНАЧ" => {
            let mut out = String::new();
            let mut start = true;
            for c in text_arg(args, 0, 1, 1)?.chars() {
                if c.is_alphabetic() {
                    out.extend(if start { c.to_uppercase().collect::<Vec<_>>() } else { c.to_lowercase().collect() });
                    start = false;
                } else {
                    out.push(c);
                    start = !c.is_alphanumeric();
                }
            }
            Ok(Val::Text(out))
        }
        "LEN" | "ДЛСТР" => n(text_arg(args, 0, 1, 1)?.chars().count() as f64),
        "LEFT" | "ЛЕВСИМВ" | "RIGHT" | "ПРАВСИМВ" => {
            let a = between(args, 1, 2)?;
            let chars: Vec<char> = a[0].text().chars().collect();
            let k = count(opt_number(&a, 1, 1.0)?)?.min(chars.len());
            let part = if matches!(name, "LEFT" | "ЛЕВСИМВ") { &chars[..k] } else { &chars[chars.len() - k..] };
            Ok(Val::Text(part.iter().collect()))
        }
        "MID" | "ПСТР" => {
            let a = fixed(args, 3)?;
            let chars: Vec<char> = a[0].text().chars().collect();
            let start = position(a[1].number()?)?;
            let k = count(a[2].number()?)?;
            Ok(Val::Text(chars.iter().skip(start - 1).take(k).collect()))
        }
        "REPT" | "ПОВТОР" => {
            let a = fixed(args, 2)?;
            let k = count(a[1].number()?)?;
            let t = a[0].text();
            if t.chars().count().saturating_mul(k) > 32_767 {
                return Err(TOO_BIG);
            }
            Ok(Val::Text(t.repeat(k)))
        }
        "EXACT" | "СОВПАД" => {
            let a = fixed(args, 2)?;
            Ok(Val::Bool(a[0].text() == a[1].text()))
        }
        "FIND" | "НАЙТИ" | "SEARCH" | "ПОИСК" => {
            let a = between(args, 2, 3)?;
            let exact = matches!(name, "FIND" | "НАЙТИ");
            let (what, within) = (a[0].text(), a[1].text());
            let start = position(opt_number(&a, 2, 1.0)?)?;
            let hay: Vec<char> = within.chars().collect();
            if start > hay.len() + 1 {
                return Err(BAD_VALUE);
            }
            let found = (start - 1..=hay.len()).find(|i| {
                let rest: String = hay[*i..].iter().collect();
                if exact {
                    rest.starts_with(&what)
                } else {
                    prefix_wildcard(&what.to_lowercase(), &rest.to_lowercase())
                }
            });
            found.map_or(Err(NOT_FOUND), |i| n(i as f64 + 1.0))
        }
        "REPLACE" | "ЗАМЕНИТЬ" => {
            let a = fixed(args, 4)?;
            let chars: Vec<char> = a[0].text().chars().collect();
            let start = (position(a[1].number()?)? - 1).min(chars.len());
            let end = (start + count(a[2].number()?)?).min(chars.len());
            let mut out: String = chars[..start].iter().collect();
            out.push_str(&a[3].text());
            out.extend(&chars[end..]);
            Ok(Val::Text(out))
        }
        "SUBSTITUTE" | "ПОДСТАВИТЬ" => {
            let a = between(args, 3, 4)?;
            let (t, old, new) = (a[0].text(), a[1].text(), a[2].text());
            if old.is_empty() {
                return Ok(Val::Text(t));
            }
            match a.get(3) {
                None => Ok(Val::Text(t.replace(&old, &new))),
                Some(k) => {
                    let k = position(k.number()?)?;
                    let at = t.match_indices(&old).nth(k - 1).map(|(i, _)| i);
                    Ok(Val::Text(match at {
                        Some(i) => format!("{}{}{}", &t[..i], new, &t[i + old.len()..]),
                        None => t,
                    }))
                }
            }
        }
        "T" => Ok(match fixed(args, 1)?.remove(0) {
            Val::Text(t) => Val::Text(t),
            _ => Val::Text(String::new()),
        }),
        "VALUE" | "ЗНАЧЕН" => match fixed(args, 1)?.remove(0) {
            Val::Text(t) => match literal(&t) {
                Val::Text(_) | Val::Empty => Err(NOT_NUMBER),
                v => n(v.number()?),
            },
            v => n(v.number()?),
        },
        "FIXED" | "ФИКСИРОВАННЫЙ" => {
            let a = between(args, 1, 3)?;
            let places = opt_number(&a, 1, 2.0)?.trunc();
            let plain = a.get(2).map_or(Ok(false), Val::truthy)?;
            Ok(Val::Text(written(a[0].number()?, places, !plain)))
        }
        "DOLLAR" | "РУБЛЬ" => {
            let a = between(args, 1, 2)?;
            // Как у Keynote: знак валюты — по региону документа, знаков по умолчанию два.
            let currency = crate::locale::current_currency();
            let places = opt_number(&a, 1, 2.0)?.trunc();
            Ok(Val::Text(format!("{}\u{a0}{}", written(a[0].number()?, places, true), currency.symbol)))
        }
        "TEXTBEFORE" | "ТЕКСТПЕРЕД" | "TEXTAFTER" | "ТЕКСТПОСЛЕ" => {
            let a = between(args, 2, 3)?;
            let (t, mark) = (a[0].text(), a[1].text());
            let (start, end) = occurrence(&t, &mark, opt_number(&a, 2, 1.0)?)?;
            Ok(Val::Text(if matches!(name, "TEXTBEFORE" | "ТЕКСТПЕРЕД") { t[..start].to_string() } else { t[end..].to_string() }))
        }
        "TEXTBETWEEN" | "ТЕКСТМЕЖДУ" => {
            let a = between(args, 3, 5)?;
            let t = a[0].text();
            let (_, after_first) = occurrence(&t, &a[1].text(), opt_number(&a, 3, 1.0)?)?;
            let rest = &t[after_first..];
            let (before_second, _) = occurrence(rest, &a[2].text(), opt_number(&a, 4, 1.0)?)?;
            Ok(Val::Text(rest[..before_second].to_string()))
        }
        _ => Err(UNKNOWN_FUNCTION),
    }
}

/// Текст аргумента `i` при числе аргументов от `min` до `max`.
fn text_arg(args: &[Arg], i: usize, min: usize, max: usize) -> Res<String> {
    Ok(between(args, min, max)?[i].text())
}

/// Сколько знаков: целое не меньше нуля.
fn count(x: f64) -> Res<usize> {
    if x < 0.0 { Err(BAD_VALUE) } else { Ok(x.trunc() as usize) }
}

/// Позиция знака: целое от единицы.
fn position(x: f64) -> Res<usize> {
    if x < 1.0 { Err(BAD_VALUE) } else { Ok(x.trunc() as usize) }
}

/// Начинается ли `text` с образца, где «*» — любые знаки, «?» — один.
fn prefix_wildcard(pattern: &str, text: &str) -> bool {
    if !pattern.contains(['*', '?']) {
        return text.starts_with(pattern);
    }
    let chars: Vec<char> = text.chars().collect();
    (0..=chars.len()).any(|k| stats::wildcard(pattern, &chars[..k].iter().collect::<String>()))
}

/// Число с `places` знаками после запятой (отрицательные — округление до десятков…).
fn written(x: f64, places: f64, thousands: bool) -> String {
    let k = 10f64.powf(places);
    let rounded = (x * k).round() / k;
    format_cell_number(rounded, Some(places.max(0.0) as u8), thousands)
}

/// Байтовые границы `k`-го вхождения `mark` (отрицательное `k` — с конца).
fn occurrence(t: &str, mark: &str, k: f64) -> Res<(usize, usize)> {
    if mark.is_empty() {
        return Err(BAD_VALUE);
    }
    let found: Vec<usize> = t.match_indices(mark).map(|(i, _)| i).collect();
    let k = k.trunc() as i64;
    let at = match k {
        0 => return Err(BAD_VALUE),
        k if k > 0 => found.get(k as usize - 1),
        k => found.len().checked_sub(k.unsigned_abs() as usize).and_then(|i| found.get(i)),
    };
    at.map(|i| (*i, i + mark.len())).ok_or(NOT_FOUND)
}
