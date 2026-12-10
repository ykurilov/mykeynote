//! Ценные бумаги: купоны, цена, доходность, дюрация, накопленный доход, бумаги со скидкой.
//! Даты — дата расчёта (исполнение), погашения (срок) и выпуска; счёт дней — «дни-базис»
//! от 0 до 4, как у ДОЛЯГОДА.
use super::dates::{as_date, days360, days_in_month, serial, year_fraction, ymd};
use super::finance::solve;
use super::*;

pub(super) fn call(name: &str, args: &[Arg]) -> Res<Val> {
    match name {
        "COUPDAYBS" | "ДНЕЙКУПОНДО" => n(Coupons::read(args, 0)?.before()),
        "COUPDAYS" | "ДНЕЙКУПОН" => n(Coupons::read(args, 0)?.length()),
        "COUPDAYSNC" | "ДНЕЙКУПОНПОСЛЕ" => n(Coupons::read(args, 0)?.after()),
        "COUPNUM" | "ЧИСЛКУПОН" => n(Coupons::read(args, 0)?.count),
        "PRICE" | "ЦЕНА" => {
            // исполнение; срок; ставка; доход; погашение; частота; [базис]
            let c = Coupons::read(args, 3)?;
            let a = values(args)?;
            let (rate, yld, redemption) = (non_negative(&a, 2)?, non_negative(&a, 3)?, positive(&a, 4)?);
            n(c.price(rate, yld, redemption))
        }
        "YIELD" | "ДОХОД" => {
            // исполнение; срок; ставка; цена; погашение; частота; [базис]
            let c = Coupons::read(args, 3)?;
            let a = values(args)?;
            let (rate, price, redemption) = (non_negative(&a, 2)?, positive(&a, 3)?, positive(&a, 4)?);
            n(c.yield_of(rate, price, redemption)?)
        }
        "DURATION" | "ДЛИТОБЛИГ" | "MDURATION" | "МДЛИТОБЛИГ" => {
            // исполнение; срок; ставка; доход; частота; [базис]
            let c = Coupons::read(args, 2)?;
            let a = values(args)?;
            let (rate, yld) = (non_negative(&a, 2)?, non_negative(&a, 3)?);
            let d = c.duration(rate, yld);
            n(if matches!(name, "DURATION" | "ДЛИТОБЛИГ") { d } else { d / (1.0 + yld / c.freq) })
        }
        "ACCRINT" | "НАКОПДОХОД" => {
            // выпуск; первый купон; исполнение; ставка; номинал; частота; [базис]
            let a = sized(args, 6, 7)?;
            let (issue, _first, settle) = (date(&a, 0)?, date(&a, 1)?, date(&a, 2)?);
            let (rate, par) = (positive(&a, 3)?, positive(&a, 4)?);
            frequency(&a, 5)?;
            if issue >= settle {
                return Err(BAD_VALUE);
            }
            n(par * rate * year_fraction(issue, settle, basis(&a, 6)?)?)
        }
        "ACCRINTM" | "НАКОПДОХОДПОГАШ" => {
            // выпуск; исполнение; ставка; номинал; [базис]
            let a = sized(args, 4, 5)?;
            let (issue, settle) = (date(&a, 0)?, date(&a, 1)?);
            let (rate, par) = (positive(&a, 2)?, positive(&a, 3)?);
            if issue >= settle {
                return Err(BAD_VALUE);
            }
            n(par * rate * year_fraction(issue, settle, basis(&a, 4)?)?)
        }
        "INTRATE" | "ИНОРМА" | "RECEIVED" | "ПОЛУЧЕНО" | "DISC" | "СКИДКА" | "PRICEDISC" | "ЦЕНАСКИДКА" | "YIELDDISC" | "ДОХОДСКИДКА" => {
            // исполнение; срок; два числа; [базис]
            let a = sized(args, 4, 5)?;
            let years = term(&a, 4)?;
            let (p, q) = (positive(&a, 2)?, positive(&a, 3)?);
            n(match name {
                // вложено; к погашению
                "INTRATE" | "ИНОРМА" => (q - p) / p / years,
                // вложено; скидка
                "RECEIVED" | "ПОЛУЧЕНО" => {
                    let left = 1.0 - q * years;
                    if left <= 0.0 {
                        return Err(BAD_VALUE);
                    }
                    p / left
                }
                // цена; погашение
                "DISC" | "СКИДКА" => (q - p) / q / years,
                // скидка; погашение
                "PRICEDISC" | "ЦЕНАСКИДКА" => q * (1.0 - p * years),
                // цена; погашение
                _ => (q - p) / p / years,
            })
        }
        "PRICEMAT" | "ЦЕНАПОГАШ" | "YIELDMAT" | "ДОХОДПОГАШ" => {
            // исполнение; срок; выпуск; ставка; доход или цена; [базис]
            let a = sized(args, 5, 6)?;
            let (settle, maturity, issue) = (date(&a, 0)?, date(&a, 1)?, date(&a, 2)?);
            let b = basis(&a, 5)?;
            if settle >= maturity || issue > settle {
                return Err(BAD_VALUE);
            }
            let rate = non_negative(&a, 3)?;
            // У ЦЕНАПОГАШ фактический базис — дни на 365, как у Keynote; ДОХОДПОГАШ считает по году.
            let b = if b.trunc() == 1.0 && matches!(name, "PRICEMAT" | "ЦЕНАПОГАШ") { 3.0 } else { b };
            let (whole, passed, left) = (year_fraction(issue, maturity, b)?, year_fraction(issue, settle, b)?, year_fraction(settle, maturity, b)?);
            n(if matches!(name, "PRICEMAT" | "ЦЕНАПОГАШ") {
                let yld = non_negative(&a, 4)?;
                (100.0 + whole * rate * 100.0) / (1.0 + left * yld) - passed * rate * 100.0
            } else {
                let paid = positive(&a, 4)? / 100.0 + passed * rate;
                ((1.0 + whole * rate) - paid) / paid / left
            })
        }
        _ => Err(UNKNOWN_FUNCTION),
    }
}

/// Купонный график: соседние с датой расчёта даты купонов и сколько их до погашения.
struct Coupons {
    settle: f64,
    /// Прошлый купон (или дата, на которую он пришёлся бы) и следующий.
    last: f64,
    next: f64,
    /// Купонов от следующего до погашения включительно.
    count: f64,
    freq: f64,
    basis: i64,
}

impl Coupons {
    /// Исполнение и срок — первые два аргумента, частота — после `extra` чисел, затем
    /// необязательный базис.
    fn read(args: &[Arg], extra: usize) -> Res<Self> {
        let a = sized(args, 3 + extra, 4 + extra)?;
        let (settle, maturity) = (date(&a, 0)?, date(&a, 1)?);
        let freq = frequency(&a, 2 + extra)?;
        let basis = basis(&a, 3 + extra)?.trunc() as i64;
        if settle >= maturity {
            return Err(BAD_VALUE);
        }
        let months = 12 / freq as i64;
        let (y, m, d) = ymd(maturity);
        // Срок в последний день месяца — и все купоны в последние дни месяцев.
        let month_end = d == days_in_month(y, m);
        let back = |k: i64| {
            let total = y * 12 + (m - 1) - k * months;
            let (yy, mm) = (total.div_euclid(12), total.rem_euclid(12) + 1);
            let last_day = days_in_month(yy, mm);
            serial(yy, mm, if month_end { last_day } else { d.min(last_day) })
        };
        // Первая оценка — по числу месяцев, затем шаг до точного купона.
        let (sy, sm, _) = ymd(settle.floor());
        let mut k = (((y - sy) * 12 + (m - sm)) / months).max(1);
        while k > 1 && back(k - 1) <= settle.floor() {
            k -= 1;
        }
        while back(k) > settle.floor() {
            k += 1;
        }
        Ok(Coupons { settle: settle.floor(), last: back(k), next: back(k - 1), count: k as f64, freq: freq as f64, basis })
    }

    /// Дней от прошлого купона до даты расчёта.
    fn before(&self) -> f64 {
        match self.basis {
            0 => days360(self.last, self.settle, false),
            4 => days360(self.last, self.settle, true),
            _ => self.settle - self.last,
        }
    }

    /// Дней в купонном периоде с датой расчёта.
    fn length(&self) -> f64 {
        match self.basis {
            1 => self.next - self.last,
            3 => 365.0 / self.freq,
            _ => 360.0 / self.freq,
        }
    }

    /// Дней от даты расчёта до следующего купона.
    fn after(&self) -> f64 {
        match self.basis {
            0 | 4 => self.length() - self.before(),
            _ => self.next - self.settle,
        }
    }

    /// Цена на 100 номинала: дисконт купонов и погашения минус накопленный купон.
    fn price(&self, rate: f64, yld: f64, redemption: f64) -> f64 {
        let (e, a, dsc) = (self.length(), self.before(), self.after());
        let coupon = 100.0 * rate / self.freq;
        let step = 1.0 + yld / self.freq;
        if self.count == 1.0 {
            return (redemption + coupon) / (1.0 + dsc / e * yld / self.freq) - coupon * a / e;
        }
        let first = dsc / e;
        let flows: f64 = (0..self.count as i64).map(|k| coupon / step.powf(k as f64 + first)).sum();
        redemption / step.powf(self.count - 1.0 + first) + flows - coupon * a / e
    }

    /// Доходность, при которой цена — `price`.
    fn yield_of(&self, rate: f64, price: f64, redemption: f64) -> Res<f64> {
        let (e, a, dsc) = (self.length(), self.before(), self.after());
        if self.count == 1.0 {
            let paid = price / 100.0 + a / e * rate / self.freq;
            return Ok(((redemption / 100.0 + rate / self.freq) - paid) / paid * self.freq * e / dsc);
        }
        solve(rate.max(0.05), |y| self.price(rate, y, redemption) - price)
    }

    /// Дюрация Маколея в годах.
    fn duration(&self, rate: f64, yld: f64) -> f64 {
        // Доля первого периода — остаток периода после прошедших дней, как у Keynote.
        let first = (self.length() - self.before()) / self.length();
        let coupon = 100.0 * rate / self.freq;
        let step = 1.0 + yld / self.freq;
        let (mut weighted, mut total) = (0.0, 0.0);
        for k in 0..self.count as i64 {
            let t = k as f64 + first;
            let flow = if k as f64 == self.count - 1.0 { coupon + 100.0 } else { coupon };
            let pv = flow / step.powf(t);
            weighted += t * pv;
            total += pv;
        }
        weighted / total / self.freq
    }
}

fn values(args: &[Arg]) -> Res<Vec<Val>> {
    args.iter().map(Arg::one).collect()
}

fn sized(args: &[Arg], min: usize, max: usize) -> Res<Vec<Val>> {
    between(args, min, max)
}

fn date(a: &[Val], i: usize) -> Res<f64> {
    as_date(&a[i]).map(f64::floor)
}

fn positive(a: &[Val], i: usize) -> Res<f64> {
    let v = a[i].number()?;
    if v > 0.0 { Ok(v) } else { Err(BAD_VALUE) }
}

fn non_negative(a: &[Val], i: usize) -> Res<f64> {
    let v = a[i].number()?;
    if v >= 0.0 { Ok(v) } else { Err(BAD_VALUE) }
}

/// Купонов в год: 1, 2 или 4.
fn frequency(a: &[Val], i: usize) -> Res<u32> {
    match a[i].number()?.trunc() {
        1.0 => Ok(1),
        2.0 => Ok(2),
        4.0 => Ok(4),
        _ => Err(BAD_VALUE),
    }
}

/// Способ счёта дней, по умолчанию 0.
fn basis(a: &[Val], i: usize) -> Res<f64> {
    let b = opt_number(a, i, 0.0)?.trunc();
    if (0.0..=4.0).contains(&b) { Ok(b) } else { Err(BAD_VALUE) }
}

/// Доля года от даты расчёта (0) до погашения (1); дата расчёта раньше погашения.
fn term(a: &[Val], basis_at: usize) -> Res<f64> {
    let (settle, maturity) = (date(a, 0)?, date(a, 1)?);
    if settle >= maturity {
        return Err(BAD_VALUE);
    }
    year_fraction(settle, maturity, basis(a, basis_at)?)
}
