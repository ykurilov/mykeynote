//! Статистика: распределения вероятностей, обратные к ним и проверки гипотез.
use super::*;

pub(super) fn call(name: &str, args: &[Arg]) -> Res<Val> {
    match name {
        "NORMSINV" | "НОРМСТОБР" => {
            let p = probability(fixed(args, 1)?[0].number()?)?;
            n(normal_inverse(p))
        }
        "NORMINV" | "НОРМОБР" => {
            let a = fixed(args, 3)?;
            let (p, m, sd) = (probability(a[0].number()?)?, a[1].number()?, positive(a[2].number()?)?);
            n(m + sd * normal_inverse(p))
        }
        "LOGNORMDIST" | "ЛОГНОРМРАСП" => {
            let a = fixed(args, 3)?;
            let (x, m, sd) = (positive(a[0].number()?)?, a[1].number()?, positive(a[2].number()?)?);
            n(normal((x.ln() - m) / sd))
        }
        "LOGINV" | "ЛОГНОРМОБР" => {
            let a = fixed(args, 3)?;
            let (p, m, sd) = (probability(a[0].number()?)?, a[1].number()?, positive(a[2].number()?)?);
            n((m + sd * normal_inverse(p)).exp())
        }
        "CONFIDENCE" | "ДОВЕРИТ" => {
            let a = fixed(args, 3)?;
            let (alpha, sd, size) = (probability(a[0].number()?)?, positive(a[1].number()?)?, a[2].number()?.trunc());
            if size < 1.0 {
                return Err(BAD_VALUE);
            }
            n(normal_inverse(1.0 - alpha / 2.0) * sd / size.sqrt())
        }
        "ZTEST" | "ZТЕСТ" => {
            if !(2..=3).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let v = numbers(&args[..1])?;
            if v.len() < 2 {
                return Err(DIV_ZERO);
            }
            let x = args[1].one()?.number()?;
            let m = v.iter().sum::<f64>() / v.len() as f64;
            let sd = match args.get(2) {
                Some(a) => positive(a.one()?.number()?)?,
                None => (v.iter().map(|y| (y - m).powi(2)).sum::<f64>() / (v.len() - 1) as f64).sqrt(),
            };
            if sd == 0.0 {
                return Err(DIV_ZERO);
            }
            n(1.0 - normal((m - x) / (sd / (v.len() as f64).sqrt())))
        }
        "WEIBULL" | "ВЕЙБУЛЛ" => {
            let a = fixed(args, 4)?;
            let (x, k, l) = (a[0].number()?, positive(a[1].number()?)?, positive(a[2].number()?)?);
            if x < 0.0 {
                return Err(BAD_VALUE);
            }
            let e = (-(x / l).powf(k)).exp();
            n(if a[3].truthy()? { 1.0 - e } else { k / l * (x / l).powf(k - 1.0) * e })
        }
        "NEGBINOMDIST" | "ОТРБИНОМРАСП" => {
            let a = fixed(args, 3)?;
            let (f, s, p) = (a[0].number()?.trunc(), a[1].number()?.trunc(), a[2].number()?);
            if f < 0.0 || s < 1.0 || !(0.0..=1.0).contains(&p) {
                return Err(BAD_VALUE);
            }
            if p == 0.0 || p == 1.0 {
                return n(if p == 1.0 && f == 0.0 { 1.0 } else { 0.0 });
            }
            n((ln_gamma(f + s) - ln_gamma(s) - ln_gamma(f + 1.0) + s * p.ln() + f * (1.0 - p).ln()).exp())
        }
        "CRITBINOM" | "КРИТБИНОМ" => {
            let a = fixed(args, 3)?;
            let (trials, p, alpha) = (a[0].number()?.trunc(), a[1].number()?, a[2].number()?);
            if trials < 0.0 || !(0.0..=1.0).contains(&p) || !(0.0..=1.0).contains(&alpha) {
                return Err(BAD_VALUE);
            }
            if trials > MAX_STEPS {
                return Err(TOO_BIG);
            }
            let mut total = 0.0;
            for k in 0..=trials as i64 {
                let k = k as f64;
                total += stats::binomial(k, trials, p);
                if total >= alpha - 1e-12 {
                    return n(k);
                }
            }
            n(trials)
        }
        "PROB" | "ВЕРОЯТНОСТЬ" => {
            if !(3..=4).contains(&args.len()) {
                return Err(ARGUMENTS);
            }
            let (xs, ps) = (args[0].values(), args[1].values());
            if xs.len() != ps.len() {
                return Err(SIZES_DIFFER);
            }
            let lo = args[2].one()?.number()?;
            let hi = args.get(3).map_or(Ok(lo), |a| a.one()?.number())?;
            let mut sum_p = 0.0;
            let mut out = 0.0;
            for (x, p) in xs.iter().zip(&ps) {
                let (x, p) = (x.number()?, p.number()?);
                if !(0.0..=1.0).contains(&p) {
                    return Err(BAD_VALUE);
                }
                sum_p += p;
                if (lo..=hi).contains(&x) {
                    out += p;
                }
            }
            if (sum_p - 1.0).abs() > 1e-9 {
                return Err(BAD_VALUE);
            }
            n(out)
        }
        "GAMMALN" | "ГАММАНЛОГ" => n(ln_gamma(positive(fixed(args, 1)?[0].number()?)?)),
        "GAMMADIST" | "ГАММАРАСП" => {
            let a = fixed(args, 4)?;
            let (x, k, theta) = (a[0].number()?, positive(a[1].number()?)?, positive(a[2].number()?)?);
            if x < 0.0 {
                return Err(BAD_VALUE);
            }
            n(if a[3].truthy()? {
                lower_gamma(k, x / theta)
            } else {
                ((k - 1.0) * x.ln() - x / theta - ln_gamma(k) - k * theta.ln()).exp()
            })
        }
        "GAMMAINV" | "ГАММАОБР" => {
            let a = fixed(args, 3)?;
            let (p, k, theta) = (probability(a[0].number()?)?, positive(a[1].number()?)?, positive(a[2].number()?)?);
            n(theta * inverse(p, 0.0, |x| lower_gamma(k, x)))
        }
        "CHIDIST" | "ХИ2РАСП" => {
            let a = fixed(args, 2)?;
            let (x, df) = (a[0].number()?, degrees(a[1].number()?)?);
            if x < 0.0 {
                return Err(BAD_VALUE);
            }
            n(1.0 - lower_gamma(df / 2.0, x / 2.0))
        }
        "CHIINV" | "ХИ2ОБР" => {
            let a = fixed(args, 2)?;
            let (p, df) = (probability(a[0].number()?)?, degrees(a[1].number()?)?);
            n(2.0 * inverse(1.0 - p, 0.0, |x| lower_gamma(df / 2.0, x)))
        }
        "CHITEST" | "ХИ2ТЕСТ" => {
            if args.len() != 2 {
                return Err(ARGUMENTS);
            }
            let ((seen, cols), expected) = (args[0].grid(), args[1].values());
            if seen.len() != expected.len() || seen.is_empty() {
                return Err(SIZES_DIFFER);
            }
            let mut chi = 0.0;
            for (o, e) in seen.iter().zip(&expected) {
                let (o, e) = (o.number()?, e.number()?);
                if e == 0.0 {
                    return Err(DIV_ZERO);
                }
                chi += (o - e).powi(2) / e;
            }
            let rows = seen.len() / cols.max(1);
            let df = if rows == 1 || cols == 1 { seen.len() as f64 - 1.0 } else { ((rows - 1) * (cols - 1)) as f64 };
            n(1.0 - lower_gamma(degrees(df)? / 2.0, chi / 2.0))
        }
        "BETADIST" | "БЕТАРАСП" => {
            let a = between(args, 3, 5)?;
            let (x, al, be) = (a[0].number()?, positive(a[1].number()?)?, positive(a[2].number()?)?);
            let (lo, hi) = (opt_number(&a, 3, 0.0)?, opt_number(&a, 4, 1.0)?);
            if x < lo || x > hi || lo >= hi {
                return Err(BAD_VALUE);
            }
            n(beta_regularized((x - lo) / (hi - lo), al, be))
        }
        "BETAINV" | "БЕТАОБР" => {
            let a = between(args, 3, 5)?;
            let (p, al, be) = (probability(a[0].number()?)?, positive(a[1].number()?)?, positive(a[2].number()?)?);
            let (lo, hi) = (opt_number(&a, 3, 0.0)?, opt_number(&a, 4, 1.0)?);
            if lo >= hi {
                return Err(BAD_VALUE);
            }
            n(lo + (hi - lo) * bisect(p, 0.0, 1.0, |x| beta_regularized(x, al, be)))
        }
        "FDIST" | "FРАСП" => {
            let a = fixed(args, 3)?;
            let (x, d1, d2) = (a[0].number()?, degrees(a[1].number()?)?, degrees(a[2].number()?)?);
            if x < 0.0 {
                return Err(BAD_VALUE);
            }
            n(f_tail(x, d1, d2))
        }
        "FINV" | "FРАСПОБР" => {
            let a = fixed(args, 3)?;
            let (p, d1, d2) = (probability(a[0].number()?)?, degrees(a[1].number()?)?, degrees(a[2].number()?)?);
            n(inverse(1.0 - p, 0.0, |x| 1.0 - f_tail(x, d1, d2)))
        }
        "TDIST" | "СТЬЮДРАСП" => {
            let a = fixed(args, 3)?;
            let (t, df) = (a[0].number()?, degrees(a[1].number()?)?);
            let tails = a[2].number()?.trunc();
            if t < 0.0 || !(tails == 1.0 || tails == 2.0) {
                return Err(BAD_VALUE);
            }
            n(tails * t_tail(t, df))
        }
        "TINV" | "СТЬЮДРАСПОБР" => {
            let a = fixed(args, 2)?;
            let (p, df) = (probability(a[0].number()?)?, degrees(a[1].number()?)?);
            n(inverse(1.0 - p / 2.0, 0.0, |t| 1.0 - t_tail(t, df)))
        }
        "TTEST" | "ТТЕСТ" => {
            if args.len() != 4 {
                return Err(ARGUMENTS);
            }
            let (x, y) = (numbers(&args[..1])?, numbers(&args[1..2])?);
            let tails = args[2].one()?.number()?.trunc();
            let kind = args[3].one()?.number()?.trunc();
            if !(tails == 1.0 || tails == 2.0) {
                return Err(BAD_VALUE);
            }
            let (t, df) = t_statistic(&x, &y, kind)?;
            n(tails * t_tail(t.abs(), df))
        }
        _ => Err(UNKNOWN_FUNCTION),
    }
}

fn positive(x: f64) -> Res<f64> {
    if x > 0.0 { Ok(x) } else { Err(BAD_VALUE) }
}

/// Вероятность строго между 0 и 1.
fn probability(p: f64) -> Res<f64> {
    if p > 0.0 && p < 1.0 { Ok(p) } else { Err(BAD_VALUE) }
}

/// Степени свободы: целое от единицы.
fn degrees(df: f64) -> Res<f64> {
    if df >= 1.0 { Ok(df.trunc()) } else { Err(BAD_VALUE) }
}

fn normal(z: f64) -> f64 {
    0.5 * (1.0 + stats::erf(z / std::f64::consts::SQRT_2))
}

fn normal_inverse(p: f64) -> f64 {
    // Середина распределения — точный ноль, а не остаток подбора.
    if p == 0.5 {
        return 0.0;
    }
    bisect(p, -40.0, 40.0, normal)
}

/// x, при котором растущая `cdf(x)` равна `p`, на отрезке [lo; hi].
fn bisect(p: f64, mut lo: f64, mut hi: f64, cdf: impl Fn(f64) -> f64) -> f64 {
    for _ in 0..200 {
        let mid = (lo + hi) / 2.0;
        if cdf(mid) < p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
}

/// Обратная к растущей функции на [lo; ∞): верхняя граница ищется удвоением.
fn inverse(p: f64, lo: f64, cdf: impl Fn(f64) -> f64) -> f64 {
    let mut hi = 1.0;
    while cdf(hi) < p && hi < 1e12 {
        hi *= 2.0;
    }
    bisect(p, lo, hi, cdf)
}

/// Логарифм гамма-функции (приближение Ланцоша).
pub(super) fn ln_gamma(x: f64) -> f64 {
    // Целое x: ln((x−1)!) точно, как у Keynote (ГАММАНЛОГ(1) — 0, ГАММАНЛОГ(3) — 0,693147180559945),
    // а не с ошибкой приближения в последнем знаке.
    if x.fract() == 0.0 && (1.0..=171.0).contains(&x) {
        return (2..x as u32).map(f64::from).product::<f64>().ln();
    }
    const G: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        let pi = std::f64::consts::PI;
        return (pi / (pi * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let t = x + 7.5;
    let sum = G.iter().enumerate().skip(1).fold(G[0], |acc, (i, g)| acc + g / (x + i as f64));
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + sum.ln()
}

/// Регуляризованная нижняя неполная гамма-функция P(a, x).
fn lower_gamma(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x < a + 1.0 {
        let (mut sum, mut term, mut k) = (1.0 / a, 1.0 / a, a);
        for _ in 0..1000 {
            k += 1.0;
            term *= x / k;
            sum += term;
            if term.abs() < sum.abs() * 1e-16 {
                break;
            }
        }
        sum * (-x + a * x.ln() - ln_gamma(a)).exp()
    } else {
        // Цепная дробь для Q(a, x) (метод Ленца).
        let tiny = 1e-300;
        let mut b = x + 1.0 - a;
        let mut c = 1.0 / tiny;
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..1000 {
            let an = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < tiny {
                d = tiny;
            }
            c = b + an / c;
            if c.abs() < tiny {
                c = tiny;
            }
            d = 1.0 / d;
            let step = d * c;
            h *= step;
            if (step - 1.0).abs() < 1e-16 {
                break;
            }
        }
        1.0 - (-x + a * x.ln() - ln_gamma(a)).exp() * h
    }
}

/// Регуляризованная неполная бета-функция I_x(a, b).
fn beta_regularized(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let front = (ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.ln() + b * (1.0 - x).ln()).exp();
    if x < (a + 1.0) / (a + b + 2.0) {
        front * beta_fraction(x, a, b) / a
    } else {
        1.0 - front * beta_fraction(1.0 - x, b, a) / b
    }
}

/// Цепная дробь неполной бета-функции (метод Ленца).
fn beta_fraction(x: f64, a: f64, b: f64) -> f64 {
    let tiny = 1e-300;
    let mut c = 1.0;
    let mut d = 1.0 - (a + b) * x / (a + 1.0);
    if d.abs() < tiny {
        d = tiny;
    }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..1000 {
        let m = m as f64;
        let even = m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m));
        for coeff in [even, -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0))] {
            d = 1.0 + coeff * d;
            if d.abs() < tiny {
                d = tiny;
            }
            c = 1.0 + coeff / c;
            if c.abs() < tiny {
                c = tiny;
            }
            d = 1.0 / d;
            h *= d * c;
        }
        if (d * c - 1.0).abs() < 1e-16 {
            break;
        }
    }
    h
}

/// Правый хвост F-распределения.
fn f_tail(x: f64, d1: f64, d2: f64) -> f64 {
    beta_regularized(d2 / (d2 + d1 * x), d2 / 2.0, d1 / 2.0)
}

/// Правый хвост распределения Стьюдента для t ≥ 0.
fn t_tail(t: f64, df: f64) -> f64 {
    0.5 * beta_regularized(df / (df + t * t), df / 2.0, 0.5)
}

/// t-статистика и степени свободы: 1 — парные выборки, 2 — равные дисперсии, 3 — разные.
fn t_statistic(x: &[f64], y: &[f64], kind: f64) -> Res<(f64, f64)> {
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let var = |v: &[f64]| {
        let m = mean(v);
        v.iter().map(|a| (a - m).powi(2)).sum::<f64>() / (v.len() as f64 - 1.0)
    };
    if x.len() < 2 || y.len() < 2 {
        return Err(DIV_ZERO);
    }
    let (nx, ny) = (x.len() as f64, y.len() as f64);
    let (t, df) = match kind as i64 {
        1 => {
            if x.len() != y.len() {
                return Err(SIZES_DIFFER);
            }
            let d: Vec<f64> = x.iter().zip(y).map(|(a, b)| a - b).collect();
            (mean(&d) / (var(&d) / nx).sqrt(), nx - 1.0)
        }
        2 => {
            let pooled = ((nx - 1.0) * var(x) + (ny - 1.0) * var(y)) / (nx + ny - 2.0);
            ((mean(x) - mean(y)) / (pooled * (1.0 / nx + 1.0 / ny)).sqrt(), nx + ny - 2.0)
        }
        3 => {
            let (sx, sy) = (var(x) / nx, var(y) / ny);
            ((mean(x) - mean(y)) / (sx + sy).sqrt(), (sx + sy).powi(2) / (sx * sx / (nx - 1.0) + sy * sy / (ny - 1.0)))
        }
        _ => return Err(BAD_VALUE),
    };
    if !t.is_finite() {
        return Err(DIV_ZERO);
    }
    Ok((t, df))
}
