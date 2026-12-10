//! Финансовые функции: платежи и вклады, доходность потоков, амортизация, курсы акций.
use super::*;

/// Сведения, которых нет в открытых данных без ключа (рыночная стоимость, P/E и подобные).
const NO_STOCK_FIELD: Fail = Fail::Error("Этих сведений об акции нет в открытом источнике котировок.");
/// Курсы валют — тоже из интернета.
const NO_CURRENCY_DATA: Fail = Fail::Error("Курсы валют берутся из интернета, а здесь их нет.");
/// Сводные таблицы бывают только в Numbers.
const NO_PIVOT: Fail = Fail::Error("Сводных таблиц в презентации не бывает.");

pub(super) fn call(name: &str, args: &[Arg]) -> Res<Val> {
    match name {
        "PMT" | "ППЛАТ" => {
            let a = between(args, 3, 5)?;
            let (r, k, pv, fv, due) = (num(&a, 0)?, num(&a, 1)?, num(&a, 2)?, opt_number(&a, 3, 0.0)?, when(&a, 4)?);
            n(payment(r, k, pv, fv, due)?)
        }
        "PV" | "ПС" => {
            let a = between(args, 3, 5)?;
            let (r, k, pmt, fv, due) = (num(&a, 0)?, num(&a, 1)?, num(&a, 2)?, opt_number(&a, 3, 0.0)?, when(&a, 4)?);
            n(if r == 0.0 { -(fv + pmt * k) } else { -(fv + pmt * (1.0 + r * due) * annuity(r, k)) / growth(r, k) })
        }
        "FV" | "БС" => {
            let a = between(args, 3, 5)?;
            let (r, k, pmt, pv, due) = (num(&a, 0)?, num(&a, 1)?, num(&a, 2)?, opt_number(&a, 3, 0.0)?, when(&a, 4)?);
            n(future(r, k, pmt, pv, due))
        }
        "NPER" | "КПЕР" => {
            let a = between(args, 3, 5)?;
            let (r, pmt, pv, fv, due) = (num(&a, 0)?, num(&a, 1)?, num(&a, 2)?, opt_number(&a, 3, 0.0)?, when(&a, 4)?);
            if r == 0.0 {
                if pmt == 0.0 {
                    return Err(DIV_ZERO);
                }
                return n(-(pv + fv) / pmt);
            }
            let p = pmt * (1.0 + r * due);
            let ratio = (p - fv * r) / (p + pv * r);
            if ratio <= 0.0 {
                return Err(BAD_VALUE);
            }
            n(ratio.ln() / (1.0 + r).ln())
        }
        "RATE" | "СТАВКА" => {
            let a = between(args, 3, 6)?;
            let (k, pmt, pv, fv, due) = (num(&a, 0)?, num(&a, 1)?, num(&a, 2)?, opt_number(&a, 3, 0.0)?, when(&a, 4)?);
            let guess = opt_number(&a, 5, 0.1)?;
            n(solve(guess, |r| future(r, k, pmt, pv, due) + fv)?)
        }
        "IPMT" | "ПЛПРОЦ" | "PPMT" | "ОСПЛТ" => {
            let a = between(args, 4, 6)?;
            let (r, per, k, pv, fv, due) = (num(&a, 0)?, num(&a, 1)?, num(&a, 2)?, num(&a, 3)?, opt_number(&a, 4, 0.0)?, when(&a, 5)?);
            if per < 1.0 || per > k {
                return Err(BAD_VALUE);
            }
            let pmt = payment(r, k, pv, fv, due)?;
            let interest = interest_part(r, per, pmt, pv, due);
            n(if matches!(name, "IPMT" | "ПЛПРОЦ") { interest } else { pmt - interest })
        }
        "CUMIPMT" | "ОБЩПЛАТ" | "CUMPRINC" | "ОБЩДОХОД" => {
            let a = fixed(args, 6)?;
            let (r, k, pv, from, to, due) = (num(&a, 0)?, num(&a, 1)?, num(&a, 2)?, num(&a, 3)?.trunc(), num(&a, 4)?.trunc(), when(&a, 5)?);
            if r <= 0.0 || k <= 0.0 || from < 1.0 || to < from || to > k {
                return Err(BAD_VALUE);
            }
            if to - from > MAX_STEPS {
                return Err(TOO_BIG);
            }
            let pmt = payment(r, k, pv, 0.0, due)?;
            let interest = interest_between(r, from, to, pmt, pv, due);
            n(if matches!(name, "CUMIPMT" | "ОБЩПЛАТ") { interest } else { (to - from + 1.0) * pmt - interest })
        }
        "ISPMT" | "ПРОЦПЛАТ" => {
            let a = fixed(args, 4)?;
            let (r, per, k, pv) = (num(&a, 0)?, num(&a, 1)?, num(&a, 2)?, num(&a, 3)?);
            if k == 0.0 {
                return Err(DIV_ZERO);
            }
            n(pv * r * (per / k - 1.0))
        }
        "NPV" | "ЧПС" => {
            let Some((r, flows)) = args.split_first() else { return Err(ARGUMENTS) };
            let r = r.one()?.number()?;
            n(npv(r, &numbers(flows)?))
        }
        "IRR" | "ВНДОХ" => {
            if !(1..=2).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let flows = numbers(&args[..1])?;
            if !(flows.iter().any(|v| *v > 0.0) && flows.iter().any(|v| *v < 0.0)) {
                return Err(BAD_VALUE);
            }
            let guess = args.get(1).map_or(Ok(0.1), |g| g.one()?.number())?;
            n(solve(guess, |r| flows.iter().enumerate().map(|(i, v)| v / (1.0 + r).powi(i as i32)).sum())?)
        }
        "MIRR" | "МВСД" => {
            if args.len() != 3 {
                return Err(ARGUMENTS);
            }
            let flows = numbers(&args[..1])?;
            let (pay, reinvest) = (args[1].one()?.number()?, args[2].one()?.number()?);
            let k = flows.len() as f64;
            let gains: Vec<f64> = flows.iter().map(|v| v.max(0.0)).collect();
            let costs: Vec<f64> = flows.iter().map(|v| v.min(0.0)).collect();
            let (g, c) = (npv(reinvest, &gains), npv(pay, &costs));
            if c == 0.0 || g == 0.0 || k < 2.0 {
                return Err(DIV_ZERO);
            }
            n((-g * (1.0 + reinvest).powf(k) / (c * (1.0 + pay))).powf(1.0 / (k - 1.0)) - 1.0)
        }
        "XNPV" | "НЕРЕГ.ЧПС" => {
            if args.len() != 3 {
                return Err(ARGUMENTS);
            }
            let r = args[0].one()?.number()?;
            let (flows, days) = dated(&args[1], &args[2])?;
            n(xnpv(r, &flows, &days))
        }
        "XIRR" | "НЕРЕГ.ВНДОХ" => {
            if !(2..=3).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let (flows, days) = dated(&args[0], &args[1])?;
            let guess = args.get(2).map_or(Ok(0.1), |g| g.one()?.number())?;
            n(solve(guess, |r| xnpv(r, &flows, &days))?)
        }
        "EFFECT" | "ЭФФЕКТ" => {
            let a = fixed(args, 2)?;
            let (r, k) = (num(&a, 0)?, num(&a, 1)?.trunc());
            if r <= 0.0 || k < 1.0 {
                return Err(BAD_VALUE);
            }
            n((1.0 + r / k).powf(k) - 1.0)
        }
        "NOMINAL" | "НОМИНАЛ" => {
            let a = fixed(args, 2)?;
            let (r, k) = (num(&a, 0)?, num(&a, 1)?.trunc());
            if r <= 0.0 || k < 1.0 {
                return Err(BAD_VALUE);
            }
            n(k * ((1.0 + r).powf(1.0 / k) - 1.0))
        }
        "SLN" | "АПЛ" => {
            let a = fixed(args, 3)?;
            let life = num(&a, 2)?;
            if life == 0.0 {
                return Err(DIV_ZERO);
            }
            n((num(&a, 0)? - num(&a, 1)?) / life)
        }
        "SYD" | "АСЧ" => {
            let a = fixed(args, 4)?;
            let (cost, salvage, life, per) = (num(&a, 0)?, num(&a, 1)?, num(&a, 2)?, num(&a, 3)?);
            if life <= 0.0 || per < 1.0 || per > life {
                return Err(BAD_VALUE);
            }
            n((cost - salvage) * (life - per + 1.0) * 2.0 / (life * (life + 1.0)))
        }
        "DB" | "ДОБ" => {
            let a = between(args, 4, 5)?;
            let (cost, salvage, life, per, months) = (num(&a, 0)?, num(&a, 1)?, num(&a, 2)?.trunc(), num(&a, 3)?.trunc(), opt_number(&a, 4, 12.0)?.trunc());
            if cost <= 0.0 || salvage < 0.0 || life < 1.0 || per < 1.0 || per > life + 1.0 || !(1.0..=12.0).contains(&months) {
                return Err(BAD_VALUE);
            }
            if per > MAX_STEPS {
                return Err(TOO_BIG);
            }
            let rate = ((1.0 - (salvage / cost).powf(1.0 / life)) * 1000.0).round() / 1000.0;
            let mut total = 0.0;
            let mut dep = 0.0;
            for p in 1..=per as i64 {
                dep = match p {
                    1 => cost * rate * months / 12.0,
                    p if p as f64 == life + 1.0 => (cost - total) * rate * (12.0 - months) / 12.0,
                    _ => (cost - total) * rate,
                };
                total += dep;
            }
            n(dep)
        }
        "DDB" | "ДДОБ" => {
            let a = between(args, 4, 5)?;
            let (cost, salvage, life, per, factor) = (num(&a, 0)?, num(&a, 1)?, num(&a, 2)?, num(&a, 3)?.trunc(), opt_number(&a, 4, 2.0)?);
            if cost < 0.0 || salvage < 0.0 || life < 1.0 || per < 1.0 || per > life || factor <= 0.0 {
                return Err(BAD_VALUE);
            }
            if per > MAX_STEPS {
                return Err(TOO_BIG);
            }
            let mut total = 0.0;
            let mut dep = 0.0;
            for _ in 0..per as i64 {
                dep = ((cost - total) * factor / life).min(cost - salvage - total).max(0.0);
                total += dep;
            }
            n(dep)
        }
        "VDB" | "ПУО" => {
            let a = between(args, 5, 7)?;
            let (cost, salvage, life, from, to) = (num(&a, 0)?, num(&a, 1)?, num(&a, 2)?, num(&a, 3)?, num(&a, 4)?);
            let factor = opt_number(&a, 5, 2.0)?;
            let straight_never = a.get(6).map_or(Ok(false), Val::truthy)?;
            if cost < 0.0 || salvage < 0.0 || life < 1.0 || from < 0.0 || to < from || to > life || factor <= 0.0 {
                return Err(BAD_VALUE);
            }
            if to > MAX_STEPS {
                return Err(TOO_BIG);
            }
            let mut book = cost;
            let mut out = 0.0;
            // Периоды после `to` в сумму не входят.
            for p in 0..to.ceil() as i64 {
                let p = p as f64;
                let declining = book * factor / life;
                let straight = (book - salvage) / (life - p);
                let dep = if !straight_never && straight > declining { straight } else { declining.min(book - salvage) }.max(0.0);
                // Доля периода внутри [from; to).
                let share = (to.min(p + 1.0) - from.max(p)).clamp(0.0, 1.0);
                out += dep * share;
                book -= dep;
            }
            n(out)
        }
        "STOCK" | "АКЦИЯ" => {
            let a = between(args, 1, 2)?;
            let attr = opt_number(&a, 1, 0.0)?;
            let q = super::quotes::latest(&ticker(&a[0])?).map_err(Fail::Error)?;
            stock_attribute(&q, attr)
        }
        "STOCKH" | "АКЦИЯП" => {
            let a = between(args, 2, 3)?;
            let (attr, date) = if a.len() == 3 { (a[1].number()?, &a[2]) } else { (0.0, &a[1]) };
            let day = super::dates::as_date(date)?.floor() as i64;
            let q = super::quotes::day(&ticker(&a[0])?, day).map_err(Fail::Error)?;
            let money = |v: f64| stock_money(v, &q.currency);
            match attr.trunc() as i64 {
                0 => money(q.close),
                1 => money(q.open),
                2 => money(q.high),
                3 => money(q.low),
                4 => Ok(Val::Shown(q.volume, Look::Grouped)),
                _ => Err(BAD_VALUE),
            }
        }
        "CURRENCY" | "ВАЛЮТА" => between(args, 2, 3).and(Err(NO_CURRENCY_DATA)),
        "CURRENCYCONVERT" | "ВАЛЮТАКОНВ" => between(args, 2, 2).and(Err(NO_CURRENCY_DATA)),
        "CURRENCYH" | "ВАЛЮТАП" => between(args, 3, 4).and(Err(NO_CURRENCY_DATA)),
        "CURRENCYCODE" | "ВАЛЮТАКОД" => {
            let a = between(args, 0, 1)?;
            // Как у Keynote: число и пустой аргумент — валюта по умолчанию, текст без
            // знака или кода валюты — ошибка.
            match a.first() {
                None | Some(Val::Number(_) | Val::Empty) => Ok(Val::Text(crate::locale::current_currency().code.into())),
                Some(Val::Money(_, m)) => Ok(Val::Text(m.code.into())),
                Some(v) => currency_code(&v.text()).map(|c| Val::Text(c.into())).ok_or(BAD_VALUE),
            }
        }
        "GETPIVOTDATA" | "ПОЛУЧСВОДДАНН" => between(args, 2, 254).and(Err(NO_PIVOT)),
        _ => Err(UNKNOWN_FUNCTION),
    }
}

/// Код ISO валюты по её знаку в тексте значения, как у Keynote: знак валюты региона документа —
/// его код (в регионе Китай «¥5» — CNY, в Японии — JPY); остальные знаки — по таблице macOS
/// для языка и региона документа. Код словом — валюта, только если в этом языке он и есть
/// знак («RUB5» в китайском — RUB, в русском — ошибка; «5 USD» — ошибка; замеры 30.11 и 01.12).
/// Число — по разделителям документа: в Гватемале «Q3,5» — не деньги, ошибка.
fn currency_code(text: &str) -> Option<&'static str> {
    crate::currency_signs::money(text).map(|m| m.code)
}

/// Биржевой код из аргумента: текст, не пустой.
fn ticker(v: &Val) -> Res<String> {
    match v {
        Val::Text(t) if !t.trim().is_empty() => Ok(t.trim().to_string()),
        _ => Err(BAD_VALUE),
    }
}

/// Цена в валюте акции, с копейками, как у Keynote («354,00 US$»); валюта неизвестна — число.
fn stock_money(v: f64, code: &str) -> Res<Val> {
    if !v.is_finite() {
        return Err(NO_STOCK_FIELD);
    }
    Ok(match crate::locale::current_currency_signs().sign_of(code) {
        Some((code, sign)) => Val::Money(v, Money { code, sign: sign.to_string(), fixed: true }),
        None => Val::Number(v),
    })
}

/// Сведение `attr` об акции, номера — как у Keynote (замер 02.12). Чего нет в открытых
/// данных графиков — ошибка с причиной; номера, на которых и Keynote даёт ошибку, — ошибка значения.
fn stock_attribute(q: &super::quotes::StockQuote, attr: f64) -> Res<Val> {
    let money = |v: f64| stock_money(v, &q.currency);
    let change = q.close - q.previous_close;
    match attr.trunc() as i64 {
        0 | 24 => money(q.close),
        1 => Ok(Val::Text(q.name.clone())),
        2 => money(change),
        3 => Ok(Val::Shown(change / q.previous_close, Look::Percent)),
        4 => money(q.open),
        5 => money(q.high),
        6 => money(q.low),
        8 => Ok(Val::Shown(q.volume, Look::Grouped)),
        11 => money(q.year_high),
        12 => money(q.year_low),
        19 => Ok(Val::Text(q.currency.clone())),
        22 => Ok(Val::Text(q.exchange.clone())),
        25 => Ok(Val::Text(q.symbol.clone())),
        7 | 9 | 10 | 15 | 16 | 20 | 21 | 23 => {
            let f = &q.figures;
            let shown = |v: Option<f64>, look: Look| v.filter(|v| v.is_finite()).map(|v| Val::Shown(v, look)).ok_or(NO_STOCK_FIELD);
            match attr.trunc() as i64 {
                7 => money(f.market_cap.unwrap_or(f64::NAN)),
                9 => shown(f.dividend_yield, Look::Percent),
                10 => money(f.average_price.unwrap_or(f64::NAN)),
                15 => shown(f.average_volume, Look::Grouped),
                16 => shown(f.beta, Look::TwoPlaces),
                20 => money(f.dividend.unwrap_or(f64::NAN)),
                21 => money(f.earnings.unwrap_or(f64::NAN)),
                _ => shown(f.price_earnings, Look::TwoPlaces),
            }
        }
        _ => Err(BAD_VALUE),
    }
}

fn num(a: &[Val], i: usize) -> Res<f64> {
    a[i].number()
}

/// Когда платёж: 0 — в конце периода, 1 — в начале.
fn when(a: &[Val], i: usize) -> Res<f64> {
    Ok(if a.get(i).map_or(Ok(false), Val::truthy)? { 1.0 } else { 0.0 })
}

fn growth(r: f64, k: f64) -> f64 {
    (1.0 + r).powf(k)
}

/// Сумма множителей ренты: ((1+r)^k − 1) / r.
fn annuity(r: f64, k: f64) -> f64 {
    (growth(r, k) - 1.0) / r
}

/// Будущая стоимость вклада и платежей.
fn future(r: f64, k: f64, pmt: f64, pv: f64, due: f64) -> f64 {
    if r == 0.0 {
        -(pv + pmt * k)
    } else {
        -(pv * growth(r, k) + pmt * (1.0 + r * due) * annuity(r, k))
    }
}

/// Постоянный платёж за период.
fn payment(r: f64, k: f64, pv: f64, fv: f64, due: f64) -> Res<f64> {
    if k == 0.0 {
        return Err(DIV_ZERO);
    }
    Ok(if r == 0.0 { -(pv + fv) / k } else { -(pv * growth(r, k) + fv) / ((1.0 + r * due) * annuity(r, k)) })
}

/// Проценты в платеже периода `per`.
fn interest_part(r: f64, per: f64, pmt: f64, pv: f64, due: f64) -> f64 {
    if due == 1.0 {
        if per == 1.0 { 0.0 } else { (future(r, per - 2.0, pmt, pv, 1.0) - pmt) * r }
    } else {
        future(r, per - 1.0, pmt, pv, 0.0) * r
    }
}

/// Сумма `future` за `m` периодов подряд, начиная с `a`-го, — без перебора (r > 0).
fn future_sum(r: f64, a: f64, m: f64, pmt: f64, pv: f64, due: f64) -> f64 {
    let powers = growth(r, a) * annuity(r, m); // Σ (1+r)^j, j = a..a+m−1
    -(pv * powers + pmt * (1.0 + r * due) * (powers - m) / r)
}

/// Сумма `interest_part` по периодам `from..=to` — без перебора (r > 0).
fn interest_between(r: f64, from: f64, to: f64, pmt: f64, pv: f64, due: f64) -> f64 {
    if due == 1.0 {
        // Первый платёж — в начале, процентов в нём нет.
        let start = from.max(2.0);
        if start > to { 0.0 } else { (future_sum(r, start - 2.0, to - start + 1.0, pmt, pv, 1.0) - pmt * (to - start + 1.0)) * r }
    } else {
        future_sum(r, from - 1.0, to - from + 1.0, pmt, pv, 0.0) * r
    }
}

/// Чистая приведённая стоимость: первый поток — в конце первого периода.
fn npv(r: f64, flows: &[f64]) -> f64 {
    sum_without_residue(flows.iter().enumerate().map(|(i, v)| v / (1.0 + r).powi(i as i32 + 1)))
}

/// Потоки и их даты одного размера.
fn dated(flows: &Arg, dates: &Arg) -> Res<(Vec<f64>, Vec<f64>)> {
    let (flows, days) = (numbers(std::slice::from_ref(flows))?, numbers(std::slice::from_ref(dates))?);
    if flows.len() != days.len() || flows.is_empty() {
        return Err(SIZES_DIFFER);
    }
    Ok((flows, days))
}

fn xnpv(r: f64, flows: &[f64], days: &[f64]) -> f64 {
    sum_without_residue(flows.iter().zip(days).map(|(v, d)| v / (1.0 + r).powf((d - days[0]) / 365.0)))
}

/// Корень уравнения f(r) = 0 методом Ньютона от `guess`.
pub(super) fn solve(guess: f64, f: impl Fn(f64) -> f64) -> Res<f64> {
    let mut r = guess;
    for _ in 0..100 {
        let y = f(r);
        if y.abs() < 1e-10 {
            return Ok(r);
        }
        let h = 1e-7_f64.max(r.abs() * 1e-7);
        let slope = (f(r + h) - f(r - h)) / (2.0 * h);
        if slope == 0.0 || !slope.is_finite() {
            break;
        }
        let next = r - y / slope;
        if !next.is_finite() || next <= -1.0 {
            break;
        }
        if (next - r).abs() < 1e-12 {
            return Ok(next);
        }
        r = next;
    }
    Err(NO_CONVERGENCE)
}
