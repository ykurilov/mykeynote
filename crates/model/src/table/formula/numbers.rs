//! Числовые функции: суммы, округление, степени и логарифмы, делители.
use super::*;

pub(super) fn call(name: &str, args: &[Arg]) -> Res<Val> {
    match name {
        "SUM" | "СУММ" => money_of(args, n(sum_without_residue(numbers(args)?))),
        "PRODUCT" | "ПРОИЗВЕД" => {
            // Как у Keynote: одни деньги среди чисел — деньги с копейками («$5», 4 — «20,00 $»),
            // деньги на деньги — число (35).
            let product = n(numbers(args)?.iter().product())?;
            let mut money = flatten(args).into_iter().filter_map(|(v, _)| v.money().cloned());
            Ok(match (money.next(), money.next()) {
                (Some(m), None) => keep_money(product, Some(&m.with_cents())),
                _ => product,
            })
        }
        "ROUND" | "ОКРУГЛ" => {
            let a = between(args, 1, 2)?;
            n(round_to(a[0].number()?, opt_number(&a, 1, 0.0)?, f64::round))
        }
        "ROUNDDOWN" | "ОКРУГЛВНИЗ" => {
            let a = fixed(args, 2)?;
            n(round_to(a[0].number()?, a[1].number()?, f64::trunc))
        }
        "ROUNDUP" | "ОКРУГЛВВЕРХ" => {
            let a = fixed(args, 2)?;
            n(round_to(a[0].number()?, a[1].number()?, |x| x.abs().ceil().copysign(x)))
        }
        "TRUNC" | "ОТБР" => {
            let a = between(args, 1, 2)?;
            n(round_to(a[0].number()?, opt_number(&a, 1, 0.0)?, f64::trunc))
        }
        "CEILING" | "ОКРВВЕРХ" => multiple(args, f64::ceil),
        "FLOOR" | "ОКРВНИЗ" => multiple(args, f64::floor),
        "MROUND" | "ОКРУГЛТ" => multiple(args, f64::round),
        "INT" | "ЦЕЛОЕ" => n(fixed(args, 1)?[0].number()?.floor()),
        "ABS" => {
            let a = fixed(args, 1)?;
            Ok(keep_money(n(a[0].number()?.abs())?, a[0].money()))
        }
        "SIGN" | "ЗНАК" => n(fixed(args, 1)?[0].number()?.signum_zero()),
        "EVEN" | "ЧЁТН" | "ЧЕТН" => n(to_parity(fixed(args, 1)?[0].number()?, 0.0)),
        "ODD" | "НЕЧЁТ" | "НЕЧЕТ" => n(to_parity(fixed(args, 1)?[0].number()?, 1.0)),
        "SQRT" | "КОРЕНЬ" => {
            let v = fixed(args, 1)?[0].number()?;
            if v < 0.0 { Err(NEGATIVE_ROOT) } else { n(v.sqrt()) }
        }
        "SQRTPI" | "КОРЕНЬПИ" => {
            let v = fixed(args, 1)?[0].number()?;
            if v < 0.0 { Err(NEGATIVE_ROOT) } else { n((v * std::f64::consts::PI).sqrt()) }
        }
        "MOD" | "ОСТАТ" => {
            let a = fixed(args, 2)?;
            let (x, y) = (a[0].number()?, a[1].number()?);
            if y == 0.0 { Err(DIV_ZERO) } else { n(x - y * (x / y).floor()) }
        }
        "QUOTIENT" | "ЧАСТНОЕ" => {
            let a = fixed(args, 2)?;
            let (x, y) = (a[0].number()?, a[1].number()?);
            if y == 0.0 { Err(DIV_ZERO) } else { n((x / y).trunc()) }
        }
        "POWER" | "СТЕПЕНЬ" => {
            let a = fixed(args, 2)?;
            n(a[0].number()?.powf(a[1].number()?))
        }
        "PI" | "ПИ" => {
            fixed(args, 0)?;
            n(std::f64::consts::PI)
        }
        "EXP" => n(fixed(args, 1)?[0].number()?.exp()),
        "LN" => n(positive(fixed(args, 1)?[0].number()?)?.ln()),
        "LOG10" | "LG" => n(positive(fixed(args, 1)?[0].number()?)?.log10()),
        "LOG" => {
            let a = between(args, 1, 2)?;
            let base = positive(opt_number(&a, 1, 10.0)?)?;
            if base == 1.0 {
                return Err(DIV_ZERO);
            }
            n(positive(a[0].number()?)?.log(base))
        }
        "FACT" | "ФАКТР" => n(factorial(whole(fixed(args, 1)?[0].number()?)?, 1)?),
        "FACTDOUBLE" | "ДВФАКТР" => n(factorial(whole(fixed(args, 1)?[0].number()?)?, 2)?),
        "COMBIN" | "ЧИСЛКОМБ" => {
            let a = fixed(args, 2)?;
            let (total, k) = (whole(a[0].number()?)?, whole(a[1].number()?)?);
            if k > total {
                return Err(BAD_VALUE);
            }
            n(combinations(total, k))
        }
        "MULTINOMIAL" | "МУЛЬТИНОМ" => {
            let v = numbers(args)?.into_iter().map(whole).collect::<Res<Vec<_>>>()?;
            let mut out = 1.0;
            let mut total = 0.0;
            for k in v {
                total += k;
                out *= combinations(total, k);
            }
            n(out)
        }
        "GCD" | "НОД" => n(integers(args)?.into_iter().fold(0.0, gcd)),
        "LCM" | "НОК" => n(integers(args)?.into_iter().fold(1.0, |a, b| if a == 0.0 || b == 0.0 { 0.0 } else { a / gcd(a, b) * b })),
        "POLYNOMIAL" | "ПОЛИНОМИАЛЬНЫЙ" => {
            let v = numbers(args)?;
            let Some((x, coeffs)) = v.split_first() else { return Err(ARGUMENTS) };
            n(coeffs.iter().enumerate().map(|(i, c)| c * x.powi(i as i32)).sum())
        }
        "SERIESSUM" | "СУММСТЕП" => {
            if args.len() != 4 {
                return Err(ARGUMENTS);
            }
            let (x, first, step) = (args[0].one()?.number()?, args[1].one()?.number()?, args[2].one()?.number()?);
            let coeffs = numbers(&args[3..])?;
            n(coeffs.iter().enumerate().map(|(i, c)| c * x.powf(first + step * i as f64)).sum())
        }
        "SUMSQ" | "СУММКВ" => n(numbers(args)?.iter().map(|x| x * x).sum()),
        "SUMPRODUCT" | "СУММПРОИЗВ" => {
            let lists = args.iter().map(|a| a.values()).collect::<Vec<_>>();
            let len = lists.first().map_or(0, Vec::len);
            if lists.iter().any(|l| l.len() != len) {
                return Err(SIZES_DIFFER);
            }
            let total = n((0..len).map(|i| lists.iter().map(|l| l[i].numeric().unwrap_or(0.0)).product::<f64>()).sum());
            // Один диапазон денег — сумма денег, как у Keynote.
            if lists.len() == 1 { money_of(args, total) } else { total }
        }
        "SUMX2MY2" | "СУММРАЗНКВ" => pairs(args, |x, y| x * x - y * y),
        "SUMX2PY2" | "СУММСУММКВ" => pairs(args, |x, y| x * x + y * y),
        "SUMXMY2" | "СУММКВРАЗН" => pairs(args, |x, y| (x - y) * (x - y)),
        "SUMIF" | "СУММЕСЛИ" => {
            if !(2..=3).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let test = args[0].values();
            let sum = args.get(2).map_or_else(|| test.clone(), Arg::values);
            let fits = stats::criterion(&args[1].one()?);
            let picked: Vec<Val> = test.iter().zip(&sum).filter(|(t, _)| fits(t)).map(|(_, v)| v.clone()).collect();
            // По диапазону разных валют Keynote пишет итог с копейками: «12,00 $».
            let mixed = money_among(sum.iter().cloned()).is_err();
            let money = money_among(picked.iter().cloned())?.map(|m| if mixed { m.with_cents() } else { m });
            Ok(keep_money(n(picked.iter().filter_map(Val::numeric).sum())?, money.as_ref()))
        }
        "SUMIFS" | "СУММЕСЛИМН" => {
            let mixed = money_among(args.first().ok_or(ARGUMENTS)?.values()).is_err();
            stats::over_chosen(args, |xs| n(xs.iter().sum())).map(|v| if mixed { v.with_cents() } else { v })
        }
        "SUBTOTAL" | "ПОДЫТОГ" => {
            let Some((how, rest)) = args.split_first() else { return Err(ARGUMENTS) };
            let name = match how.one()?.number()? as i64 % 100 {
                1 => "СРЗНАЧ",
                2 => "СЧЕТ",
                3 => "СЧЕТЗ",
                4 => "МАКС",
                5 => "МИН",
                6 => "ПРОИЗВЕД",
                7 => "СТАНДОТКЛОН",
                8 => "СТАНДОТКЛОНП",
                9 => "СУММ",
                10 => "ДИСП",
                11 => "ДИСПР",
                _ => return Err(BAD_VALUE),
            };
            super::call(name, rest)
        }
        "ROMAN" | "РИМСКОЕ" => {
            let a = between(args, 1, 2)?;
            let mut v = whole(a[0].number()?)? as u32;
            if v >= 4000 {
                return Err(BAD_VALUE);
            }
            let mut out = String::new();
            for (k, s) in [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
                while v >= k {
                    out.push_str(s);
                    v -= k;
                }
            }
            Ok(Val::Text(out))
        }
        _ => Err(UNKNOWN_FUNCTION),
    }
}

trait SignumZero {
    fn signum_zero(self) -> f64;
}

impl SignumZero for f64 {
    /// Знак числа: −1, 0 или 1.
    fn signum_zero(self) -> f64 {
        if self == 0.0 { 0.0 } else { self.signum() }
    }
}

/// Округление до `digits` знаков после запятой (отрицательные — до десятков, сотен…).
fn round_to(x: f64, digits: f64, how: fn(f64) -> f64) -> f64 {
    let k = 10f64.powf(digits.trunc());
    how(x * k) / k
}

/// ОКРВВЕРХ, ОКРВНИЗ, ОКРУГЛТ: до кратного; у числа и кратного один знак.
fn multiple(args: &[Arg], how: fn(f64) -> f64) -> Res<Val> {
    let a = fixed(args, 2)?;
    let (x, m) = (a[0].number()?, a[1].number()?);
    if m == 0.0 || x == 0.0 {
        return n(0.0);
    }
    if x.signum() != m.signum() {
        return Err(BAD_VALUE);
    }
    n(how(x / m) * m)
}

/// ЧЁТН и НЕЧЁТ: от нуля до ближайшего чётного (`parity` 0) или нечётного (1).
fn to_parity(x: f64, parity: f64) -> f64 {
    let mut v = x.abs().ceil();
    if v % 2.0 != parity {
        v += 1.0;
    }
    v.copysign(if x == 0.0 { 1.0 } else { x })
}

fn positive(x: f64) -> Res<f64> {
    if x > 0.0 { Ok(x) } else { Err(BAD_VALUE) }
}

/// Целое неотрицательное (дробь отбрасывается).
fn whole(x: f64) -> Res<f64> {
    if x < 0.0 || !x.is_finite() { Err(BAD_VALUE) } else { Ok(x.trunc()) }
}

fn integers(args: &[Arg]) -> Res<Vec<f64>> {
    numbers(args)?.into_iter().map(whole).collect()
}

/// Факториал (шаг 1) или двойной факториал (шаг 2); 171! и 301!! уже больше f64.
fn factorial(x: f64, step: usize) -> Res<f64> {
    if x > if step == 1 { 170.0 } else { 300.0 } {
        return Err(TOO_BIG);
    }
    Ok((1..=x as usize).rev().step_by(step).map(|k| k as f64).product())
}

/// Сочетания: до тысячи множителей — точно, дальше — через логарифм гамма-функции.
fn combinations(total: f64, k: f64) -> f64 {
    let k = k.min(total - k);
    if k <= 1000.0 {
        (0..k as usize).fold(1.0, |acc, i| acc * (total - i as f64) / (i as f64 + 1.0)).round()
    } else {
        (distributions::ln_gamma(total + 1.0) - distributions::ln_gamma(k + 1.0) - distributions::ln_gamma(total - k + 1.0)).exp().round()
    }
}

fn gcd(mut a: f64, mut b: f64) -> f64 {
    while b != 0.0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Суммы по парам двух диапазонов одного размера.
fn pairs(args: &[Arg], f: fn(f64, f64) -> f64) -> Res<Val> {
    if args.len() != 2 {
        return Err(ARGUMENTS);
    }
    let (a, b) = (args[0].values(), args[1].values());
    if a.len() != b.len() {
        return Err(SIZES_DIFFER);
    }
    n(a.iter().zip(&b).filter_map(|(x, y)| Some(f(x.numeric()?, y.numeric()?))).sum())
}
