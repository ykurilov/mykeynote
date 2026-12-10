//! Инженерные функции: системы счисления, биты, ступеньки, функция ошибок, функции Бесселя.
use super::*;

/// Наибольшее число, которое переводится между системами.
const MAX_WHOLE: f64 = 281_474_976_710_655.0; // 2^48 − 1

pub(super) fn call(name: &str, args: &[Arg]) -> Res<Val> {
    let convert = |from: u32, to: u32| -> Res<Val> {
        let a = between(args, 1, if to == 10 { 1 } else { 2 })?;
        let x = if from == 10 { whole(a[0].number()?)? } else { parse_base(&a[0].text(), from)? };
        if to == 10 {
            return n(x);
        }
        Ok(Val::Text(in_base(x, to, a.get(1).map(Val::number).transpose()?)?))
    };
    match name {
        "BIN2DEC" | "ДВ.В.ДЕС" => convert(2, 10),
        "BIN2HEX" | "ДВ.В.ШЕСТН" => convert(2, 16),
        "BIN2OCT" | "ДВ.В.ВОСЬМ" => convert(2, 8),
        "DEC2BIN" | "ДЕС.В.ДВ" => convert(10, 2),
        "DEC2HEX" | "ДЕС.В.ШЕСТН" => convert(10, 16),
        "DEC2OCT" | "ДЕС.В.ВОСЬМ" => convert(10, 8),
        "HEX2BIN" | "ШЕСТН.В.ДВ" => convert(16, 2),
        "HEX2DEC" | "ШЕСТН.В.ДЕС" => convert(16, 10),
        "HEX2OCT" | "ШЕСТН.В.ВОСЬМ" => convert(16, 8),
        "OCT2BIN" | "ВОСЬМ.В.ДВ" => convert(8, 2),
        "OCT2DEC" | "ВОСЬМ.В.ДЕС" => convert(8, 10),
        "OCT2HEX" | "ВОСЬМ.В.ШЕСТН" => convert(8, 16),
        "BASETONUM" | "ИЗ.ДРУГОЙ.СЧ.В.ДЕСЯТИЧН." => {
            let a = fixed(args, 2)?;
            n(parse_base(&a[0].text(), base(a[1].number()?)?)?)
        }
        "NUMTOBASE" | "ИЗ.ДЕСЯТИЧН.СЧ.В.ДРУГУЮ" => {
            let a = between(args, 2, 3)?;
            Ok(Val::Text(in_base(whole(a[0].number()?)?, base(a[1].number()?)?, a.get(2).map(Val::number).transpose()?)?))
        }
        "BITAND" | "БИТИ" => bits(args, |a, b| a & b),
        "BITOR" | "БИТИЛИ" => bits(args, |a, b| a | b),
        "BITXOR" | "БИТИСКЛИЛИ" => bits(args, |a, b| a ^ b),
        "BITLSHIFT" | "БИТСДВИГЛ" | "BITRSHIFT" | "БИТСДВИГПР" => {
            let a = fixed(args, 2)?;
            let x = whole(a[0].number()?)? as u64;
            let mut by = a[1].number()?.trunc() as i64;
            if matches!(name, "BITRSHIFT" | "БИТСДВИГПР") {
                by = -by;
            }
            if by.abs() > 53 {
                return Err(BAD_VALUE);
            }
            let v = if by >= 0 { x.checked_shl(by as u32).filter(|v| *v as f64 <= MAX_WHOLE).ok_or(BAD_VALUE)? } else { x >> (-by) };
            n(v as f64)
        }
        "DELTA" | "ДЕЛЬТА" => {
            let a = between(args, 1, 2)?;
            n(if a[0].number()? == opt_number(&a, 1, 0.0)? { 1.0 } else { 0.0 })
        }
        "GESTEP" | "ПОРОГ" => {
            let a = between(args, 1, 2)?;
            n(if a[0].number()? >= opt_number(&a, 1, 0.0)? { 1.0 } else { 0.0 })
        }
        "ERF" | "ФОШ" => {
            let a = between(args, 1, 2)?;
            let lo = a[0].number()?;
            n(match a.get(1) {
                Some(hi) => stats::erf(hi.number()?) - stats::erf(lo),
                None => stats::erf(lo),
            })
        }
        "ERFC" | "ДФОШ" => {
            let x = fixed(args, 1)?[0].number()?;
            n(if x >= 2.5 { stats::erfc_tail(x) } else { 1.0 - stats::erf(x) })
        }
        "BESSELJ" | "БЕССЕЛЬ.J" => {
            let a = fixed(args, 2)?;
            bessel_j(a[0].number()?, order(a[1].number()?)?).and_then(n)
        }
        "BESSELY" | "БЕССЕЛЬ.Y" => {
            let a = fixed(args, 2)?;
            let x = a[0].number()?;
            if x <= 0.0 {
                return Err(BAD_VALUE);
            }
            bessel_y(x, order(a[1].number()?)?).and_then(n)
        }
        _ => Err(UNKNOWN_FUNCTION),
    }
}

/// Порядок функции Бесселя: дробная часть отбрасывается, от 0 до 2^31 − 1, как у Keynote.
fn order(x: f64) -> Res<f64> {
    if (0.0..2_147_483_648.0).contains(&x) { Ok(x.trunc()) } else { Err(BAD_VALUE) }
}

/// Интеграл Симпсона от `f` на [`a`, `b`] по `steps` (чётному) отрезкам.
fn simpson(a: f64, b: f64, steps: usize, f: impl Fn(f64) -> f64) -> f64 {
    let h = (b - a) / steps as f64;
    let inner: f64 = (1..steps).map(|i| f(a + h * i as f64) * if i % 2 == 1 { 4.0 } else { 2.0 }).sum();
    (f(a) + inner + f(b)) * h / 3.0
}

/// С этого |x| функции Бесселя считаются по асимптотике Ханкеля. Ниже — интегралы,
/// число шагов которых растёт с x и потому ограничено.
const HANKEL_X: f64 = 1e4;
/// Предел шагов рекурсии по порядку: дальше расчёт не идёт, а даёт ошибку.
const MAX_ORDER_STEPS: f64 = 1e7;

/// P и Q асимптотики Ханкеля порядка `order` и фаза: f = √(2/πx)·(P·cos(x−φ) ∓ Q·sin(x−φ)).
/// Годится, пока order² ≪ x.
fn hankel(x: f64, order: f64, y: bool) -> f64 {
    use std::f64::consts::PI;
    // aₖ = ∏(4ν² − (2j−1)²) / (k!·8ᵏ·xᵏ), члены с чередующимся знаком.
    let mu = 4.0 * order * order;
    let (mut p, mut q, mut term) = (1.0, 0.0, 1.0);
    for k in 1..40 {
        let odd = (2 * k - 1) as f64;
        term *= (mu - odd * odd) / (k as f64 * 8.0 * x);
        if term.abs() < 1e-17 {
            break;
        }
        match k % 4 {
            1 => q += term,
            2 => p -= term,
            3 => q -= term,
            _ => p += term,
        }
    }
    // cos(x − φ) и sin(x − φ) через sin x и cos x: x − φ при огромном x теряет точность.
    // φ = (order/2 + 1/4)·π; у order берётся остаток от деления на 4 — тот же угол.
    let phi = ((order % 4.0) / 2.0 + 0.25) * PI;
    let (sx, cx) = x.sin_cos();
    let (c, s) = (cx * phi.cos() + sx * phi.sin(), sx * phi.cos() - cx * phi.sin());
    let amp = (2.0 / (PI * x)).sqrt();
    if y { amp * (p * s + q * c) } else { amp * (p * c - q * s) }
}

/// Jₙ или Yₙ при x ≥ HANKEL_X и n < x (у Y — при любом n): при n² ≪ x — сразу Ханкель
/// порядка n, иначе Ханкель порядков 0 и 1 и рекурсия fₖ₊₁ = (2k/x)·fₖ − fₖ₋₁ вверх.
fn bessel_far(x: f64, n: f64, y: bool) -> Res<f64> {
    if n > 1000.0 && n * n < x / 50.0 {
        return Ok(hankel(x, n, y));
    }
    upward(x, n, hankel(x, 0.0, y), hankel(x, 1.0, y))
}

/// Рекурсия fₖ₊₁ = (2k/x)·fₖ − fₖ₋₁ от f₀, f₁ до порядка n; устойчива для J при n < x
/// и для Y всегда. Переполнение — «слишком большой».
fn upward(x: f64, n: f64, f0: f64, f1: f64) -> Res<f64> {
    if n == 0.0 {
        return Ok(f0);
    }
    if n > MAX_ORDER_STEPS {
        return Err(TOO_BIG);
    }
    let (mut a, mut b) = (f0, f1);
    for k in 1..n as usize {
        (a, b) = (b, 2.0 * k as f64 / x * b - a);
        if !b.is_finite() {
            return Err(TOO_BIG);
        }
    }
    Ok(b)
}

/// ln((x/2)ⁿ/n!) — верхняя граница ln|Jₙ(x)|.
fn j_bound(x: f64, n: f64) -> f64 {
    n * (x / 2.0).ln() - distributions::ln_gamma(n + 1.0)
}

/// Jₙ(x). При n < x — интеграл Бесселя (1/π)∫₀^π cos(nτ − x·sin τ) dτ (подынтегральная
/// функция гладкая и периодическая, сумма трапеций сходится очень быстро) или Ханкель;
/// при n ≥ x — рекурсия Миллера вниз; меньше самого малого числа — сразу 0.
fn bessel_j(x: f64, n: f64) -> Res<f64> {
    let sign = if x < 0.0 && n % 2.0 == 1.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    if x == 0.0 {
        return Ok(if n == 0.0 { 1.0 } else { 0.0 });
    }
    if n > 0.0 && j_bound(x, n) < -750.0 {
        return Ok(0.0);
    }
    if n >= x {
        return miller(x, n).map(|v| sign * v);
    }
    if x >= HANKEL_X {
        return bessel_far(x, n, false).map(|v| sign * v);
    }
    let steps = 64 + 2 * (x + n) as usize;
    let h = std::f64::consts::PI / steps as f64;
    let f = |t: f64| (n * t - x * t.sin()).cos();
    let sum: f64 = (1..steps).map(|i| f(h * i as f64)).sum::<f64>() + (f(0.0) + f(std::f64::consts::PI)) / 2.0;
    Ok(sign * sum * h / std::f64::consts::PI)
}

/// Jₙ(x) при n ≥ x > 0 рекурсией Миллера: от порядка m ≫ n вниз, затем деление на
/// J₀ + 2·(J₂ + J₄ + …) = 1. Большие промежуточные числа сдвигаются, сдвиг учитывается
/// в логарифме, поэтому крошечное Jₙ не теряется.
fn miller(x: f64, n: f64) -> Res<f64> {
    let top = n.max(x);
    let m = 2.0 * ((top + (160.0 * top).sqrt() + 20.0) / 2.0).floor();
    if m > MAX_ORDER_STEPS {
        return Err(TOO_BIG);
    }
    const SHIFT: f64 = 1e250;
    let (mut next, mut cur, mut sum) = (0.0f64, 1.0f64, 0.0f64);
    let mut kept: Option<f64> = None;
    let mut shifts_after = 0i32;
    for j in (1..=m as usize).rev() {
        let prev = 2.0 * j as f64 / x * cur - next;
        (next, cur) = (cur, prev);
        if cur.abs() > SHIFT {
            cur /= SHIFT;
            next /= SHIFT;
            sum /= SHIFT;
            // До встречи с Jₙ сдвиг общий и на отношение не влияет.
            if kept.is_some() {
                shifts_after += 1;
            }
        }
        // cur — порядок j − 1.
        if (j - 1) % 2 == 0 {
            sum += cur;
        }
        if j - 1 == n as usize {
            kept = Some(cur);
        }
    }
    // sum — J₀ + J₂ + …; нормировка J₀ + 2·(J₂ + …) = 2·sum − J₀.
    let norm = 2.0 * sum - cur;
    let v = kept.unwrap_or(0.0);
    if v == 0.0 {
        return Ok(0.0);
    }
    let ln = v.abs().ln() - shifts_after as f64 * SHIFT.ln() - norm.abs().ln();
    Ok((v.signum() * norm.signum()) * ln.exp())
}

/// Yₙ(x), x > 0: (1/π)∫₀^π sin(x·sin τ − nτ) dτ − (1/π)∫₀^∞ (eⁿᵗ + (−1)ⁿe⁻ⁿᵗ)·e^(−x·sh t) dt
/// до порядка 1000; выше — рекурсия вверх от Y₀, Y₁. Переполнение — «слишком большой».
fn bessel_y(x: f64, n: f64) -> Res<f64> {
    use std::f64::consts::PI;
    // ln|Yₙ(x)| ≈ ln Γ(n) + n·ln(2/x) − ln π при n ≫ x: заведомо больше самого большого числа.
    if n > x && distributions::ln_gamma(n) + n * (2.0 / x).ln() - PI.ln() > 720.0 {
        return Err(TOO_BIG);
    }
    if x >= HANKEL_X {
        return bessel_far(x, n, true);
    }
    if n > 1000.0 {
        return upward(x, n, y_integral(x, 0.0), y_integral(x, 1.0));
    }
    Ok(y_integral(x, n))
}

fn y_integral(x: f64, n: f64) -> f64 {
    use std::f64::consts::PI;
    let wave = simpson(0.0, PI, 2000 + 200 * (x + n) as usize, |t| (x * t.sin() - n * t).sin());
    // Хвост второго интеграла меньше e⁻⁴⁰ от пика: дальше не считаем.
    let mut end = 1.0;
    while x * f64::sinh(end) - n * end < 40.0 + n.max(1.0).ln() {
        end += 0.5;
    }
    let sign = if n % 2.0 == 0.0 { 1.0 } else { -1.0 };
    // У нуля подынтегральная функция спадает за 1/x: шагов столько, чтобы это разглядеть.
    let steps = 8000.max((40.0 * (x + n) * end) as usize);
    let tail = simpson(0.0, end, steps, |t| ((n * t - x * t.sinh()).exp()) + sign * (-n * t - x * t.sinh()).exp());
    (wave - tail) / PI
}

/// Целое неотрицательное не больше 2^48 − 1.
fn whole(x: f64) -> Res<f64> {
    if x < 0.0 || x > MAX_WHOLE { Err(BAD_VALUE) } else { Ok(x.trunc()) }
}

fn base(b: f64) -> Res<u32> {
    if (2.0..=36.0).contains(&b.trunc()) { Ok(b.trunc() as u32) } else { Err(BAD_VALUE) }
}

/// Число из записи в системе `radix`.
fn parse_base(t: &str, radix: u32) -> Res<f64> {
    let t = t.trim();
    if t.is_empty() {
        return Err(BAD_VALUE);
    }
    let v = u64::from_str_radix(t, radix).map_err(|_| BAD_VALUE)?;
    whole(v as f64)
}

/// Запись числа в системе `radix`, дополненная нулями до `len` знаков.
fn in_base(x: f64, radix: u32, len: Option<f64>) -> Res<String> {
    let mut v = x as u64;
    let mut digits = Vec::new();
    loop {
        digits.push(std::char::from_digit((v % radix as u64) as u32, radix).ok_or(BAD_VALUE)?.to_ascii_uppercase());
        v /= radix as u64;
        if v == 0 {
            break;
        }
    }
    if let Some(len) = len {
        let len = len.trunc();
        if !(1.0..=32.0).contains(&len) {
            return Err(BAD_VALUE);
        }
        while digits.len() < len as usize {
            digits.push('0');
        }
    }
    Ok(digits.iter().rev().collect())
}

fn bits(args: &[Arg], f: fn(u64, u64) -> u64) -> Res<Val> {
    let a = fixed(args, 2)?;
    n(f(whole(a[0].number()?)? as u64, whole(a[1].number()?)? as u64) as f64)
}
