//! Функции, которые дают массив: ЛИНЕЙН и ЧАСТОТА. Значение массива читается ИНДЕКС.
use super::*;

/// Числа набора: каждый элемент обязан читаться числом (дата — числом дней).
fn all_numbers(vs: &[Val]) -> Res<Vec<f64>> {
    vs.iter()
        .map(|v| match v {
            Val::Date(d) => Ok(*d),
            Val::Number(n) | Val::Money(n, _) => Ok(*n),
            _ => Err(BAD_VALUE),
        })
        .collect()
}

/// ЛИНЕЙН(y; [x]; [b не ноль]; [статистика]) — наименьшие квадраты y = m₁x₁ + … + mₖxₖ + b.
/// Первая строка: mₖ … m₁, b; со статистикой ещё четыре: ошибки коэффициентов, R² и
/// ошибка y, F и степени свободы, суммы квадратов регрессии и остатков.
pub(super) fn linest(args: &[Arg]) -> Res<Arg> {
    if !(1..=4).contains(&args.len()) {
        return Err(ARGUMENTS);
    }
    for a in args {
        if let Arg::Failed(f) = a {
            return Err(*f);
        }
    }
    let (yv, ycols) = args[0].grid();
    let y = all_numbers(&yv)?;
    let n = y.len();
    let yrows = n / ycols.max(1);
    // xs[j][i] — j-й набор x, i-е наблюдение.
    let xs: Vec<Vec<f64>> = match args.get(1) {
        None => vec![(1..=n).map(|i| i as f64).collect()],
        Some(a) => {
            let (xv, xcols) = a.grid();
            let x = all_numbers(&xv)?;
            let xrows = x.len() / xcols.max(1);
            if x.len() == n {
                vec![x]
            } else if ycols == 1 && xrows == n {
                (0..xcols).map(|j| (0..n).map(|i| x[i * xcols + j]).collect()).collect()
            } else if yrows == 1 && xcols == n {
                (0..xrows).map(|j| x[j * xcols..(j + 1) * xcols].to_vec()).collect()
            } else {
                return Err(SIZES_DIFFER);
            }
        }
    };
    let opt_flag = |i: usize, default: bool| args.get(i).map_or(Ok(default), |a| a.one()?.truthy());
    let (with_b, stats) = (opt_flag(2, true)?, opt_flag(3, false)?);
    let k = xs.len();
    let p = k + with_b as usize;
    if n < p.max(1) {
        return Err(BAD_VALUE);
    }
    let row = |i: usize| -> Vec<f64> { xs.iter().map(|x| x[i]).chain(with_b.then_some(1.0)).collect() };
    // Нормальные уравнения XᵀX·β = Xᵀy.
    let mut xtx = vec![vec![0.0; p]; p];
    let mut xty = vec![0.0; p];
    for i in 0..n {
        let r = row(i);
        for a in 0..p {
            xty[a] += r[a] * y[i];
            for b in 0..p {
                xtx[a][b] += r[a] * r[b];
            }
        }
    }
    let inverse = invert(&xtx).ok_or(DIV_ZERO)?;
    let beta: Vec<f64> = (0..p).map(|a| (0..p).map(|b| inverse[a][b] * xty[b]).sum()).collect();
    let b = if with_b { beta[k] } else { 0.0 };
    let mut out: Vec<Val> = (0..k).rev().map(|j| Val::Number(beta[j])).chain(std::iter::once(Val::Number(b))).collect();
    if stats {
        let df = n as f64 - p as f64;
        let mean = if with_b { y.iter().sum::<f64>() / n as f64 } else { 0.0 };
        let ss_resid: f64 = (0..n).map(|i| (y[i] - row(i).iter().zip(&beta).map(|(a, c)| a * c).sum::<f64>()).powi(2)).sum();
        let ss_total: f64 = y.iter().map(|v| (v - mean).powi(2)).sum();
        let ss_reg = ss_total - ss_resid;
        let var = if df > 0.0 { ss_resid / df } else { f64::NAN };
        let se = |a: usize| (inverse[a][a] * var).sqrt();
        let width = k + 1;
        let pad = |out: &mut Vec<Val>, used: usize| out.extend(std::iter::repeat_n(Val::Empty, width - used));
        out.extend((0..k).rev().map(|j| Val::Number(se(j))));
        out.push(if with_b { Val::Number(se(k)) } else { Val::Empty });
        out.extend([Val::Number(ss_reg / ss_total), Val::Number(var.sqrt())]);
        pad(&mut out, 2);
        out.extend([Val::Number((ss_reg / k as f64) / var), Val::Number(df)]);
        pad(&mut out, 2);
        out.extend([Val::Number(ss_reg), Val::Number(ss_resid)]);
        pad(&mut out, 2);
        for v in &out {
            if let Val::Number(x) = v {
                if !x.is_finite() {
                    return Err(DIV_ZERO);
                }
            }
        }
        // Таблица шириной 1 (одна переменная без статистики не бывает здесь): k + 1 ≥ 2.
        return Ok(Arg::Range(out, width));
    }
    Ok(Arg::Range(out, k + 1))
}

/// Обратная матрица методом Гаусса с выбором ведущего элемента; вырожденная — `None`.
fn invert(m: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let p = m.len();
    let mut a: Vec<Vec<f64>> = m.iter().enumerate().map(|(i, r)| r.iter().copied().chain((0..p).map(|j| (i == j) as u8 as f64)).collect()).collect();
    let scale = m.iter().flatten().fold(0.0f64, |s, v| s.max(v.abs())).max(1.0);
    for c in 0..p {
        let pivot = (c..p).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[pivot][c].abs() < 1e-12 * scale {
            return None;
        }
        a.swap(c, pivot);
        let d = a[c][c];
        a[c].iter_mut().for_each(|v| *v /= d);
        for r in 0..p {
            if r != c {
                let f = a[r][c];
                if f != 0.0 {
                    let pivot_row = a[c].clone();
                    a[r].iter_mut().zip(&pivot_row).for_each(|(v, q)| *v -= f * q);
                }
            }
        }
    }
    Some(a.into_iter().map(|r| r[p..].to_vec()).collect())
}

/// ЧАСТОТА(данные; интервалы) — столбец из числа интервалов + 1: сколько значений не
/// больше первого интервала, сколько между соседними, сколько больше самого большого.
pub(super) fn frequency(args: &[Arg]) -> Res<Arg> {
    if args.len() != 2 {
        return Err(ARGUMENTS);
    }
    let data = numbers(&args[..1])?;
    let bins = numbers(&args[1..])?;
    let mut order: Vec<usize> = (0..bins.len()).collect();
    order.sort_by(|&a, &b| bins[a].total_cmp(&bins[b]));
    let mut counts = vec![0.0; bins.len() + 1];
    for v in data {
        let slot = order.iter().find(|&&i| v <= bins[i]).copied().unwrap_or(bins.len());
        counts[slot] += 1.0;
    }
    Ok(Arg::Range(counts.into_iter().map(Val::Number).collect(), 1))
}
