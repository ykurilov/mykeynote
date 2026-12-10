//! Логические и информационные функции.
use super::*;

pub(super) fn call(name: &str, args: &[Arg]) -> Res<Val> {
    match name {
        "IF" | "ЕСЛИ" => {
            let a = between(args, 2, 3)?;
            Ok(if a[0].truthy()? { a[1].clone() } else { a.get(2).cloned().unwrap_or(Val::Bool(false)) })
        }
        "IFS" | "ЕСЛИМН" => {
            let a = between(args, 2, usize::MAX)?;
            if a.len() % 2 != 0 {
                return Err(ARGUMENTS);
            }
            for pair in a.chunks(2) {
                if pair[0].truthy()? {
                    return Ok(pair[1].clone());
                }
            }
            Err(NO_MATCH)
        }
        "SWITCH" | "ПЕРЕКЛЮЧ" => {
            let a = between(args, 3, usize::MAX)?;
            let key = &a[0];
            let cases = &a[1..];
            for pair in cases.chunks(2) {
                match pair {
                    [when, then] if same(key, when) => return Ok(then.clone()),
                    [default] => return Ok(default.clone()),
                    _ => {}
                }
            }
            Err(NO_MATCH)
        }
        "IFERROR" | "ЕСЛИОШИБКА" => {
            if args.len() != 2 {
                return Err(ARGUMENTS);
            }
            match &args[0] {
                Arg::Failed(_) => args[1].one(),
                a => a.one(),
            }
        }
        "ISERROR" | "ЕОШИБКА" => {
            if args.len() != 1 {
                return Err(ARGUMENTS);
            }
            Ok(Val::Bool(matches!(args[0], Arg::Failed(_))))
        }
        "AND" | "И" => {
            let mut all = true;
            for (v, _) in flatten(args) {
                all &= v.truthy()?;
            }
            Ok(Val::Bool(all))
        }
        "OR" | "ИЛИ" => {
            let mut any = false;
            for (v, _) in flatten(args) {
                any |= v.truthy()?;
            }
            Ok(Val::Bool(any))
        }
        "NOT" | "НЕ" => Ok(Val::Bool(!fixed(args, 1)?[0].truthy()?)),
        "TRUE" | "ИСТИНА" => {
            fixed(args, 0)?;
            Ok(Val::Bool(true))
        }
        "FALSE" | "ЛОЖЬ" => {
            fixed(args, 0)?;
            Ok(Val::Bool(false))
        }
        "ISBLANK" | "ЕПУСТО" => Ok(Val::Bool(fixed(args, 1)?[0] == Val::Empty)),
        "ISDATE" | "ЕДАТА" => Ok(Val::Bool(matches!(fixed(args, 1)?[0], Val::Date(_)))),
        "ISNUMBER" | "ЕЧИСЛО" => Ok(Val::Bool(matches!(fixed(args, 1)?[0], Val::Number(_) | Val::Money(..) | Val::Shown(..)))),
        "ISTEXT" | "ЕТЕКСТ" => Ok(Val::Bool(matches!(fixed(args, 1)?[0], Val::Text(_)))),
        "ISEVEN" | "ЕЧЁТН" | "ЕЧЕТН" => Ok(Val::Bool(fixed(args, 1)?[0].number()?.trunc() % 2.0 == 0.0)),
        "ISODD" | "ЕНЕЧЁТ" | "ЕНЕЧЕТ" => Ok(Val::Bool(fixed(args, 1)?[0].number()?.trunc() % 2.0 != 0.0)),
        _ => Err(UNKNOWN_FUNCTION),
    }
}

/// Равенство для ПЕРЕКЛЮЧ: числа — по значению, текст — без учёта регистра.
fn same(a: &Val, b: &Val) -> bool {
    match (a.number(), b.number()) {
        (Ok(x), Ok(y)) if !matches!(a, Val::Text(_)) || !matches!(b, Val::Text(_)) => x == y,
        _ => a.text().to_lowercase() == b.text().to_lowercase(),
    }
}
