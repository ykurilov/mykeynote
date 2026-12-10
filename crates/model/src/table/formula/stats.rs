//! Статистические функции: средние, счёт по условию, разброс, ранги, распределения.
use super::*;

pub(super) fn call(name: &str, args: &[Arg]) -> Res<Val> {
    match name {
        "AVERAGE" | "СРЗНАЧ" => money_of(args, n(mean(&some(numbers(args)?)?))),
        "AVERAGEA" | "СРЗНАЧА" => n(mean(&some(all_values(args)?)?)),
        "MIN" | "МИН" => extreme(args, f64::min),
        "MAX" | "МАКС" => extreme(args, f64::max),
        "MINA" | "МИНА" => n(all_values(args)?.into_iter().reduce(f64::min).unwrap_or(0.0)),
        "MAXA" | "МАКСА" => n(all_values(args)?.into_iter().reduce(f64::max).unwrap_or(0.0)),
        "MEDIAN" | "МЕДИАНА" => money_of(args, n(percentile(some(numbers(args)?)?, 0.5))),
        // Деньги любых валют — числа, как у Keynote («$5», «3 €», 4 — СЧЁТ 3).
        "COUNT" | "СЧЁТ" | "СЧЕТ" => n(flatten(args).iter().filter(|(v, _)| matches!(v, Val::Number(_) | Val::Money(..) | Val::Shown(..) | Val::Date(_) | Val::Duration(_))).count() as f64),
        "COUNTA" | "СЧЁТЗ" | "СЧЕТЗ" => n(flatten(args).iter().filter(|(v, _)| *v != Val::Empty).count() as f64),
        "COUNTBLANK" | "СЧИТАТЬПУСТОТЫ" => n(flatten(args).iter().filter(|(v, _)| *v == Val::Empty || *v == Val::Text(String::new())).count() as f64),
        "COUNTIF" | "СЧЁТЕСЛИ" | "СЧЕТЕСЛИ" => {
            if args.len() != 2 {
                return Err(ARGUMENTS);
            }
            let fits = criterion(&args[1].one()?);
            n(args[0].values().iter().filter(|v| fits(v)).count() as f64)
        }
        "COUNTIFS" | "СЧЁТЕСЛИМН" | "СЧЕТЕСЛИМН" => n(passing(args)?.iter().filter(|ok| **ok).count() as f64),
        "AVERAGEIF" | "СРЕСЛИ" | "СРЗНАЧЕСЛИ" => {
            if !(2..=3).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let test = args[0].values();
            let values = args.get(2).map_or_else(|| test.clone(), Arg::values);
            let fits = criterion(&args[1].one()?);
            let picked: Vec<Val> = test.iter().zip(&values).filter(|(t, _)| fits(t)).map(|(_, v)| v.clone()).collect();
            // Деньги одной валюты — деньги, как у Keynote: СРЕСЛИ(«$5»; «$7»; «>4») — «6 $».
            let money = money_among(picked.iter().cloned())?;
            Ok(keep_money(n(mean(&some(picked.iter().filter_map(plain_number).collect())?))?, money.as_ref()))
        }
        "AVERAGEIFS" | "СРЕСЛИМН" | "СРЗНАЧЕСЛИМН" => over_chosen(args, |xs| n(mean(&some(xs)?))),
        "MAXIFS" | "МАКС.ЕСЛИМН" => over_chosen(args, |xs| n(xs.into_iter().reduce(f64::max).unwrap_or(0.0))),
        "MINIFS" | "МИН.ЕСЛИМН" => over_chosen(args, |xs| n(xs.into_iter().reduce(f64::min).unwrap_or(0.0))),
        "AVEDEV" | "СРОТКЛ" => {
            let v = some(numbers(args)?)?;
            let m = mean(&v);
            n(v.iter().map(|x| (x - m).abs()).sum::<f64>() / v.len() as f64)
        }
        "DEVSQ" | "КВАДРОТКЛ" => {
            let v = some(numbers(args)?)?;
            let m = mean(&v);
            n(v.iter().map(|x| (x - m).powi(2)).sum())
        }
        "GEOMEAN" | "СРГЕОМ" => {
            let v = some(numbers(args)?)?;
            if v.iter().any(|x| *x <= 0.0) {
                return Err(BAD_VALUE);
            }
            n((v.iter().map(|x| x.ln()).sum::<f64>() / v.len() as f64).exp())
        }
        "HARMEAN" | "СРГАРМ" => {
            let v = some(numbers(args)?)?;
            if v.iter().any(|x| *x <= 0.0) {
                return Err(BAD_VALUE);
            }
            n(v.len() as f64 / v.iter().map(|x| 1.0 / x).sum::<f64>())
        }
        "VAR" | "ДИСП" => n(variance(&numbers(args)?, true)?),
        "VARP" | "ДИСПР" => n(variance(&numbers(args)?, false)?),
        "VARA" | "ДИСПА" => n(variance(&all_values(args)?, true)?),
        "VARPA" | "ДИСПРА" => n(variance(&all_values(args)?, false)?),
        "STDEV" | "СТАНДОТКЛОН" => n(variance(&numbers(args)?, true)?.sqrt()),
        "STDEVP" | "СТАНДОТКЛОНП" => n(variance(&numbers(args)?, false)?.sqrt()),
        "STDEVA" | "СТАНДОТКЛОНА" => n(variance(&all_values(args)?, true)?.sqrt()),
        "STDEVPA" | "СТАНДОТКЛОНПА" => n(variance(&all_values(args)?, false)?.sqrt()),
        "LARGE" | "НАИБОЛЬШИЙ" | "SMALL" | "НАИМЕНЬШИЙ" => {
            let (mut v, k) = set_and_number(args)?;
            v.sort_by(|a, b| a.total_cmp(b));
            if matches!(name, "LARGE" | "НАИБОЛЬШИЙ") {
                v.reverse();
            }
            let k = k.trunc();
            if k < 1.0 || k as usize > v.len() {
                return Err(BAD_VALUE);
            }
            n(v[k as usize - 1])
        }
        "PERCENTILE" | "ПЕРСЕНТИЛЬ" => {
            let (v, p) = set_and_number(args)?;
            if !(0.0..=1.0).contains(&p) {
                return Err(BAD_VALUE);
            }
            n(percentile(some(v)?, p))
        }
        "QUARTILE" | "КВАРТИЛЬ" => {
            let (v, q) = set_and_number(args)?;
            if !(0.0..=4.0).contains(&q.trunc()) {
                return Err(BAD_VALUE);
            }
            n(percentile(some(v)?, q.trunc() / 4.0))
        }
        "PERCENTRANK" | "ПРОЦЕНТРАНГ" => {
            let (mut v, x) = set_and_number(args)?;
            v.sort_by(|a, b| a.total_cmp(b));
            let (lo, hi) = (*v.first().ok_or(NO_NUMBERS)?, *v.last().ok_or(NO_NUMBERS)?);
            if x < lo || x > hi || v.len() < 2 {
                return Err(BAD_VALUE);
            }
            let i = v.iter().rposition(|y| *y <= x).unwrap_or(0);
            let base = i as f64 + if v[i] < x { (x - v[i]) / (v[i + 1] - v[i]) } else { 0.0 };
            n((base / (v.len() - 1) as f64 * 1000.0).floor() / 1000.0)
        }
        "RANK" | "РАНГ" => {
            if !(2..=3).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let x = args[0].one()?.number()?;
            let v = numbers(&args[1..2])?;
            let rising = args.get(2).map_or(Ok(false), |a| a.one()?.truthy())?;
            if !v.contains(&x) {
                return Err(NOT_FOUND);
            }
            n(1.0 + v.iter().filter(|y| if rising { **y < x } else { **y > x }).count() as f64)
        }
        "MODE" | "МОДА" => {
            let v = numbers(args)?;
            let mut best: Option<(f64, usize)> = None;
            for x in &v {
                let count = v.iter().filter(|y| *y == x).count();
                if count > 1 && best.is_none_or(|(_, c)| count > c) {
                    best = Some((*x, count));
                }
            }
            best.map_or(Err(NOT_FOUND), |(x, _)| n(x))
        }
        "CORREL" | "КОРРЕЛ" => {
            let (x, y) = two_sets(args)?;
            let (sx, sy) = (variance(&x, false)?.sqrt(), variance(&y, false)?.sqrt());
            if sx == 0.0 || sy == 0.0 {
                return Err(DIV_ZERO);
            }
            n(covariance(&x, &y) / (sx * sy))
        }
        "COVAR" | "КОВАР" => {
            let (x, y) = two_sets(args)?;
            n(covariance(&x, &y))
        }
        "SLOPE" | "НАКЛОН" => {
            let (y, x) = two_sets(args)?;
            n(slope(&x, &y)?)
        }
        "INTERCEPT" | "ОТРЕЗОК" => {
            let (y, x) = two_sets(args)?;
            n(mean(&y) - slope(&x, &y)? * mean(&x))
        }
        "FORECAST" | "ПРЕДСКАЗ" => {
            if args.len() != 3 {
                return Err(ARGUMENTS);
            }
            let at = args[0].one()?.number()?;
            let (y, x) = two_sets(&args[1..])?;
            let b = slope(&x, &y)?;
            n(mean(&y) - b * mean(&x) + b * at)
        }
        "STANDARDIZE" | "НОРМАЛИЗАЦИЯ" => {
            let a = fixed(args, 3)?;
            let sd = a[2].number()?;
            if sd <= 0.0 {
                return Err(BAD_VALUE);
            }
            n((a[0].number()? - a[1].number()?) / sd)
        }
        "PERMUT" | "ПЕРЕСТ" => {
            let a = fixed(args, 2)?;
            let (total, k) = (a[0].number()?.trunc(), a[1].number()?.trunc());
            if k < 0.0 || total < k {
                return Err(BAD_VALUE);
            }
            if k > 170.0 {
                // Произведение k множителей не меньше k!, а 171! уже больше f64.
                return Err(TOO_BIG);
            }
            n((0..k as usize).map(|i| total - i as f64).product())
        }
        "NORMSDIST" | "НОРМСТРАСП" => n(normal_cdf(fixed(args, 1)?[0].number()?)),
        "NORMDIST" | "НОРМРАСП" => {
            let a = fixed(args, 4)?;
            let (x, m, sd) = (a[0].number()?, a[1].number()?, a[2].number()?);
            if sd <= 0.0 {
                return Err(BAD_VALUE);
            }
            let z = (x - m) / sd;
            n(if a[3].truthy()? { normal_cdf(z) } else { (-z * z / 2.0).exp() / (sd * (2.0 * std::f64::consts::PI).sqrt()) })
        }
        "EXPONDIST" | "ЭКСПРАСП" => {
            let a = fixed(args, 3)?;
            let (x, l) = (a[0].number()?, a[1].number()?);
            if x < 0.0 || l <= 0.0 {
                return Err(BAD_VALUE);
            }
            n(if a[2].truthy()? { 1.0 - (-l * x).exp() } else { l * (-l * x).exp() })
        }
        "POISSON" | "ПУАССОН" => {
            let a = fixed(args, 3)?;
            let (k, m) = (a[0].number()?.trunc(), a[1].number()?);
            if k < 0.0 || m < 0.0 {
                return Err(BAD_VALUE);
            }
            let p = |i: f64| (-m + i * m.ln() - ln_factorial(i)).exp();
            let cumulative = a[2].truthy()?;
            if cumulative && k > MAX_STEPS {
                return Err(TOO_BIG);
            }
            n(if cumulative { (0..=k as usize).map(|i| p(i as f64)).sum() } else { p(k) })
        }
        "BINOMDIST" | "БИНОМРАСП" => {
            let a = fixed(args, 4)?;
            let (k, trials, p) = (a[0].number()?.trunc(), a[1].number()?.trunc(), a[2].number()?);
            if k < 0.0 || k > trials || !(0.0..=1.0).contains(&p) {
                return Err(BAD_VALUE);
            }
            let one = |i: f64| binomial(i, trials, p);
            let cumulative = a[3].truthy()?;
            if cumulative && k > MAX_STEPS {
                return Err(TOO_BIG);
            }
            // Сумма по всем исходам — ровно 1, без остатка округления.
            n(match cumulative {
                true if k == trials => 1.0,
                true => (0..=k as usize).map(|i| one(i as f64)).sum(),
                false => one(k),
            })
        }
        _ => Err(UNKNOWN_FUNCTION),
    }
}

/// Условие отбора, как в Keynote: «>5», «<>да», «=яблоко», число или текст;
/// в тексте «*» — любые знаки, «?» — один знак; регистр не важен.
pub(super) fn criterion(cond: &Val) -> impl Fn(&Val) -> bool {
    let (op, target) = match cond {
        Val::Text(t) => {
            let ops = ["<=", ">=", "<>", "<", ">", "="];
            let op = ops.iter().find(|o| t.starts_with(**o)).copied().unwrap_or("=");
            let rest = t.strip_prefix(op).unwrap_or(t).to_string();
            (op, Val::Text(rest))
        }
        v => ("=", v.clone()),
    };
    let wanted_number = match &target {
        Val::Text(t) => parse_cell_number(t).or_else(|| crate::currency_signs::money(t).map(|m| m.value)),
        v => v.number().ok(),
    };
    let wanted_text = target.text().to_lowercase();
    move |v: &Val| {
        use std::cmp::Ordering::*;
        let ord = match (wanted_number, v) {
            (Some(w), Val::Number(_) | Val::Money(..) | Val::Shown(..) | Val::Date(_) | Val::Duration(_) | Val::Bool(_)) => v.number().ok().and_then(|x| x.partial_cmp(&w)),
            (Some(w), Val::Text(t)) if op == "=" || op == "<>" => parse_cell_number(t).and_then(|x| x.partial_cmp(&w)),
            (Some(_), _) => None,
            (None, Val::Number(_) | Val::Money(..) | Val::Shown(..)) if !wanted_text.is_empty() => None,
            (None, _) if op == "=" || op == "<>" => Some(if wildcard(&wanted_text, &v.text().to_lowercase()) { Equal } else { Less }),
            (None, _) => Some(v.text().to_lowercase().cmp(&wanted_text)),
        };
        match (op, ord) {
            ("<>", None) => true,
            (_, None) => false,
            ("=", Some(o)) => o == Equal,
            ("<>", Some(o)) => o != Equal,
            ("<", Some(o)) => o == Less,
            (">", Some(o)) => o == Greater,
            ("<=", Some(o)) => o != Greater,
            (_, Some(o)) => o != Less,
        }
    }
}

/// Совпадение с образцом: «*» — любые знаки, «?» — один.
pub(super) fn wildcard(pattern: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pattern.chars().collect(), text.chars().collect());
    fn go(p: &[char], t: &[char]) -> bool {
        match (p.first(), t.first()) {
            (None, None) => true,
            (Some('*'), _) => go(&p[1..], t) || (!t.is_empty() && go(p, &t[1..])),
            (Some('?'), Some(_)) => go(&p[1..], &t[1..]),
            (Some(a), Some(b)) if a == b => go(&p[1..], &t[1..]),
            _ => false,
        }
    }
    go(&p, &t)
}

/// Пары «диапазон; условие» начиная с `from`: какие позиции прошли все условия.
fn passing_from(args: &[Arg], from: usize) -> Res<Vec<bool>> {
    let pairs = &args[from..];
    if pairs.is_empty() || pairs.len() % 2 != 0 {
        return Err(ARGUMENTS);
    }
    let len = pairs[0].values().len();
    let mut ok = vec![true; len];
    for pair in pairs.chunks(2) {
        let test = pair[0].values();
        if test.len() != len {
            return Err(SIZES_DIFFER);
        }
        let fits = criterion(&pair[1].one()?);
        for (i, v) in test.iter().enumerate() {
            ok[i] &= fits(v);
        }
    }
    Ok(ok)
}

fn passing(args: &[Arg]) -> Res<Vec<bool>> {
    passing_from(args, 0)
}

/// СУММЕСЛИМН и подобные: числа первого диапазона там, где прошли все условия.
/// Итог `f` над ними — деньги, если отобранные деньги одной валюты.
pub(super) fn over_chosen(args: &[Arg], f: impl FnOnce(Vec<f64>) -> Res<Val>) -> Res<Val> {
    let values = args.first().ok_or(ARGUMENTS)?.values();
    let ok = passing_from(args, 1)?;
    if ok.len() != values.len() {
        return Err(SIZES_DIFFER);
    }
    let picked: Vec<Val> = values.into_iter().zip(ok).filter(|(_, ok)| *ok).map(|(v, _)| v).collect();
    let money = money_among(picked.iter().cloned())?;
    Ok(keep_money(f(picked.iter().filter_map(plain_number).collect())?, money.as_ref()))
}

fn plain_number(v: &Val) -> Option<f64> {
    match v {
        Val::Date(x) => Some(*x),
        v => v.numeric(),
    }
}

/// МАКС и МИН, как у Keynote, дают само найденное значение: из «$5», «$7», 4 — «$7»;
/// разные валюты — ошибка.
fn extreme(args: &[Arg], pick: fn(f64, f64) -> f64) -> Res<Val> {
    common_money(args)?;
    let found = numbers(args)?.into_iter().reduce(pick).unwrap_or(0.0);
    let money = flatten(args).into_iter().find_map(|(v, _)| match v {
        Val::Money(x, m) if x == found => Some(m),
        _ => None,
    });
    Ok(keep_money(n(found)?, money.as_ref()))
}

/// Все значения как числа: текст — 0, ИСТИНА — 1, пустые пропускаются.
fn all_values(args: &[Arg]) -> Res<Vec<f64>> {
    flatten(args)
        .into_iter()
        .filter(|(v, _)| *v != Val::Empty)
        .map(|(v, from_range)| match v {
            Val::Text(_) if from_range => Ok(0.0),
            v => v.number(),
        })
        .collect()
}

fn some(v: Vec<f64>) -> Res<Vec<f64>> {
    if v.is_empty() { Err(NO_NUMBERS) } else { Ok(v) }
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

fn variance(v: &[f64], sample: bool) -> Res<f64> {
    let count = v.len() as f64 - if sample { 1.0 } else { 0.0 };
    if count <= 0.0 {
        return Err(DIV_ZERO);
    }
    let m = mean(v);
    Ok(v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / count)
}

/// Доля `p` упорядоченного набора с промежуточными значениями.
fn percentile(mut v: Vec<f64>, p: f64) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    let at = p * (v.len() - 1) as f64;
    let (lo, hi) = (at.floor() as usize, at.ceil() as usize);
    v[lo] + (v[hi] - v[lo]) * (at - lo as f64)
}

/// Набор чисел и одно число после него.
fn set_and_number(args: &[Arg]) -> Res<(Vec<f64>, f64)> {
    if args.len() != 2 {
        return Err(ARGUMENTS);
    }
    Ok((numbers(&args[..1])?, args[1].one()?.number()?))
}

/// Два набора одного размера: пары, где оба — числа.
fn two_sets(args: &[Arg]) -> Res<(Vec<f64>, Vec<f64>)> {
    if args.len() != 2 {
        return Err(ARGUMENTS);
    }
    let (a, b) = (args[0].values(), args[1].values());
    if a.len() != b.len() {
        return Err(SIZES_DIFFER);
    }
    let (x, y): (Vec<f64>, Vec<f64>) = a.iter().zip(&b).filter_map(|(x, y)| Some((plain_number(x)?, plain_number(y)?))).unzip();
    if x.is_empty() {
        return Err(NO_NUMBERS);
    }
    Ok((x, y))
}

fn covariance(x: &[f64], y: &[f64]) -> f64 {
    let (mx, my) = (mean(x), mean(y));
    x.iter().zip(y).map(|(a, b)| (a - mx) * (b - my)).sum::<f64>() / x.len() as f64
}

fn slope(x: &[f64], y: &[f64]) -> Res<f64> {
    let spread = covariance(x, x);
    if spread == 0.0 { Err(DIV_ZERO) } else { Ok(covariance(x, y) / spread) }
}

/// Вероятность ровно `k` успехов из `trials`; в логарифмах, чтобы большие числа сочетаний не переполнялись.
pub(super) fn binomial(k: f64, trials: f64, p: f64) -> f64 {
    if p == 0.0 || p == 1.0 {
        let sure = if p == 0.0 { 0.0 } else { trials };
        return if k == sure { 1.0 } else { 0.0 };
    }
    (ln_factorial(trials) - ln_factorial(k) - ln_factorial(trials - k) + k * p.ln() + (trials - k) * (1.0 - p).ln()).exp()
}

fn ln_factorial(k: f64) -> f64 {
    distributions::ln_gamma(k + 1.0)
}

/// Функция ошибок: точность около 1e-14 (ряд и цепная дробь).
pub(super) fn erf(x: f64) -> f64 {
    if x.abs() < 2.5 {
        // Ряд Тейлора.
        let mut sum = x;
        let mut term = x;
        let mut k = 0.0;
        loop {
            k += 1.0;
            term *= -x * x / k;
            let add = term / (2.0 * k + 1.0);
            sum += add;
            if add.abs() < 1e-17 {
                break;
            }
        }
        sum * 2.0 / std::f64::consts::PI.sqrt()
    } else {
        x.signum() * (1.0 - erfc_tail(x.abs()))
    }
}

/// Дополнительная функция ошибок для x ≥ 2,5 — цепная дробь.
pub(super) fn erfc_tail(x: f64) -> f64 {
    let mut f = 0.0;
    for k in (1..=60).rev() {
        f = (k as f64 / 2.0) / (x + f);
    }
    (-x * x).exp() / std::f64::consts::PI.sqrt() / (x + f)
}

fn normal_cdf(z: f64) -> f64 {
    0.5 * (1.0 + erf(z / std::f64::consts::SQRT_2))
}
