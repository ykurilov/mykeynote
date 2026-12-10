//! Ссылки и поиск: выбор по номеру, размеры диапазона, поиск значения в таблице.
use super::*;
use std::cmp::Ordering;

pub(super) fn call(name: &str, args: &[Arg]) -> Res<Val> {
    match name {
        "CHOOSE" | "ВЫБОР" => {
            let Some((k, options)) = args.split_first() else { return Err(ARGUMENTS) };
            let k = k.one()?.number()?.trunc();
            if k < 1.0 || k as usize > options.len() {
                return Err(BAD_VALUE);
            }
            options[k as usize - 1].one()
        }
        "ROWS" | "ЧСТРОК" | "COLUMNS" | "ЧИСЛСТОЛБ" => {
            if args.len() != 1 {
                return Err(ARGUMENTS);
            }
            let (vs, cols) = args[0].grid();
            let cols = cols.max(1);
            n(if matches!(name, "ROWS" | "ЧСТРОК") { vs.len().div_ceil(cols) } else { cols } as f64)
        }
        "INDEX" | "ИНДЕКС" => {
            if !(2..=3).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let (vs, cols) = args[0].grid();
            let rows = vs.len().div_ceil(cols.max(1));
            let mut r = args[1].one()?.number()?.trunc();
            let mut c = args.get(2).map_or(Ok(0.0), |a| a.one()?.number())?.trunc();
            // Одна строка или один столбец: достаточно одного номера.
            if c == 0.0 && cols == 1 {
                c = 1.0;
            } else if c == 0.0 && rows == 1 {
                (r, c) = (1.0, r);
            }
            if r < 1.0 || c < 1.0 || r as usize > rows || c as usize > cols {
                return Err(BAD_VALUE);
            }
            Ok(vs[(r as usize - 1) * cols + c as usize - 1].clone())
        }
        "MATCH" | "ПОИСКПОЗ" => {
            if !(2..=3).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let wanted = args[0].one()?;
            let list = args[1].values();
            let how = args.get(2).map_or(Ok(1.0), |a| a.one()?.number())?;
            let at = match how.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal) {
                Ordering::Equal => list.iter().position(|v| equal(&wanted, v)),
                Ordering::Greater => last_not_after(&wanted, &list),
                _ => list.iter().enumerate().take_while(|(_, v)| order(v, &wanted).is_some_and(|o| o != Ordering::Less)).last().map(|(i, _)| i),
            };
            at.map_or(Err(NOT_FOUND), |i| n(i as f64 + 1.0))
        }
        "VLOOKUP" | "ВПР" | "HLOOKUP" | "ГПР" => {
            if !(3..=4).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let wanted = args[0].one()?;
            let (vs, cols) = args[1].grid();
            let cols = cols.max(1);
            let rows = vs.len().div_ceil(cols);
            let k = args[2].one()?.number()?.trunc();
            let close = args.get(3).map_or(Ok(true), |a| a.one()?.truthy())?;
            let vertical = matches!(name, "VLOOKUP" | "ВПР");
            let (lines, width) = if vertical { (rows, cols) } else { (cols, rows) };
            if k < 1.0 || k as usize > width {
                return Err(BAD_VALUE);
            }
            let at = |line: usize, pos: usize| if vertical { vs[line * cols + pos].clone() } else { vs[pos * cols + line].clone() };
            let keys: Vec<Val> = (0..lines).map(|i| at(i, 0)).collect();
            let found = if close { last_not_after(&wanted, &keys) } else { keys.iter().position(|v| equal(&wanted, v)) };
            found.map_or(Err(NOT_FOUND), |i| Ok(at(i, k as usize - 1)))
        }
        "LOOKUP" | "ПРОСМОТР" => {
            if !(2..=3).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let wanted = args[0].one()?;
            let keys = args[1].values();
            let results = args.get(2).map_or_else(|| keys.clone(), Arg::values);
            let i = last_not_after(&wanted, &keys).ok_or(NOT_FOUND)?;
            results.get(i).cloned().ok_or(SIZES_DIFFER)
        }
        "XLOOKUP" | "ПОИСКВСТРОКЕ" => {
            if !(3..=6).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let wanted = args[0].one()?;
            let keys = args[1].values();
            let results = args[2].values();
            if keys.len() != results.len() {
                return Err(SIZES_DIFFER);
            }
            let how = opt_arg(args, 4, 0.0)?;
            let from_end = opt_arg(args, 5, 1.0)? < 0.0;
            match find(&wanted, &keys, how, from_end)? {
                Some(i) => Ok(results[i].clone()),
                None => args.get(3).map_or(Err(NOT_FOUND), Arg::one),
            }
        }
        "XMATCH" | "МЕСТОВСТРОКЕ" => {
            if !(2..=4).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let wanted = args[0].one()?;
            let keys = args[1].values();
            let how = opt_arg(args, 2, 0.0)?;
            let from_end = opt_arg(args, 3, 1.0)? < 0.0;
            find(&wanted, &keys, how, from_end)?.map_or(Err(NOT_FOUND), |i| n(i as f64 + 1.0))
        }
        "ADDRESS" | "АДРЕС" => {
            let a = between(args, 2, 5)?;
            let (r, c) = (a[0].number()?.trunc(), a[1].number()?.trunc());
            if r < 1.0 || c < 1.0 || c > 16384.0 {
                return Err(BAD_VALUE);
            }
            let (fix_row, fix_col) = match opt_number(&a, 2, 1.0)? as i64 {
                1 => (true, true),
                2 => (true, false),
                3 => (false, true),
                4 => (false, false),
                _ => return Err(BAD_VALUE),
            };
            let mut letters = String::new();
            let mut k = c as usize;
            while k > 0 {
                letters.insert(0, (b'A' + ((k - 1) % 26) as u8) as char);
                k = (k - 1) / 26;
            }
            // Стиль ЛОЖЬ — R1C1: относительная часть в квадратных скобках, как у Keynote.
            let a1 = a.get(3).map_or(Ok(true), Val::truthy)?;
            let part = |fixed: bool, n: f64| if fixed { format!("{n}") } else { format!("[{n}]") };
            let cell = if a1 {
                format!("{}{letters}{}{}", if fix_col { "$" } else { "" }, if fix_row { "$" } else { "" }, r)
            } else {
                format!("R{}C{}", part(fix_row, r), part(fix_col, c))
            };
            Ok(Val::Text(match a.get(4).map(Val::text).filter(|t| !t.is_empty()) {
                Some(table) => format!("{table}::{cell}"),
                None => cell,
            }))
        }
        "HYPERLINK" | "ГИПЕРССЫЛКА" => {
            let a = between(args, 1, 2)?;
            Ok(Val::Text(a.get(1).unwrap_or(&a[0]).text()))
        }
        _ => Err(UNKNOWN_FUNCTION),
    }
}

fn opt_arg(args: &[Arg], i: usize, default: f64) -> Res<f64> {
    args.get(i).map_or(Ok(default), |a| a.one()?.number())
}

/// Порядок двух значений одного рода: числа (и даты) или текст без учёта регистра.
fn order(a: &Val, b: &Val) -> Option<Ordering> {
    match (a, b) {
        (Val::Text(x), Val::Text(y)) => Some(x.to_lowercase().cmp(&y.to_lowercase())),
        (Val::Text(_), _) | (_, Val::Text(_)) | (Val::Empty, _) | (_, Val::Empty) => None,
        _ => a.number().ok()?.partial_cmp(&b.number().ok()?),
    }
}

/// Точное совпадение; в искомом тексте «*» и «?» — образец.
fn equal(wanted: &Val, v: &Val) -> bool {
    match (wanted, v) {
        (Val::Text(w), Val::Text(t)) => stats::wildcard(&w.to_lowercase(), &t.to_lowercase()),
        _ => order(wanted, v) == Some(Ordering::Equal),
    }
}

/// В списке по возрастанию — последнее значение, не большее искомого.
fn last_not_after(wanted: &Val, list: &[Val]) -> Option<usize> {
    let mut best = None;
    for (i, v) in list.iter().enumerate() {
        match order(v, wanted) {
            Some(Ordering::Greater) => break,
            Some(_) => best = Some(i),
            None => {}
        }
    }
    best
}

/// ПОИСКВСТРОКЕ и МЕСТОВСТРОКЕ: 0 — точно, −1 — точно или ближайшее меньшее,
/// 1 — точно или ближайшее большее, 2 — по образцу; поиск с начала или с конца.
fn find(wanted: &Val, keys: &[Val], how: f64, from_end: bool) -> Res<Option<usize>> {
    let mut order_of: Vec<usize> = (0..keys.len()).collect();
    if from_end {
        order_of.reverse();
    }
    let exact = order_of.iter().copied().find(|i| match how as i64 {
        2 => equal(wanted, &keys[*i]),
        _ => order(wanted, &keys[*i]) == Some(Ordering::Equal),
    });
    let near = |want: Ordering| {
        order_of
            .iter()
            .copied()
            .filter(|i| order(&keys[*i], wanted) == Some(want))
            .reduce(|best, i| if order(&keys[i], &keys[best]) == Some(want.reverse()) { i } else { best })
    };
    Ok(match how as i64 {
        0 | 2 => exact,
        -1 => exact.or_else(|| near(Ordering::Less)),
        1 => exact.or_else(|| near(Ordering::Greater)),
        _ => return Err(BAD_VALUE),
    })
}
