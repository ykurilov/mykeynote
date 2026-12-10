//! Миг открытия документа для СЕГОДНЯ, ТДАТА, СЛЧИС и СЛУЧМЕЖДУ, как в Keynote: значения
//! держатся, пока документ открыт, и пересчитываются при новом открытии
//! (у документа — свой `DocumentMoment`). Тесты задают свой миг через `with_formula_moment`.
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use super::dates;

/// Миг открытия: местные дата и время (дни от 30.12.1899) и зерно случайных чисел.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormulaMoment {
    pub now: f64,
    pub seed: u64,
}

impl FormulaMoment {
    /// Миг по местным дате и времени и зерну.
    pub fn at(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64, seed: u64) -> Self {
        FormulaMoment { now: dates::serial(year, month, day) + (hour * 3600 + minute * 60 + second) as f64 / dates::DAY, seed }
    }

    /// Сейчас по часам компьютера, зерно — новое.
    fn current() -> Self {
        let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let secs = since.as_secs() as i64;
        let local = secs + local_offset(secs);
        // 25569 — 01.01.1970 в днях от 30.12.1899.
        let now = 25569.0 + local as f64 / dates::DAY;
        FormulaMoment { now, seed: mix(since.as_nanos() as u64 ^ (std::process::id() as u64) << 32) }
    }
}

/// Сегодня по часам компьютера: год, месяц, день.
pub fn today() -> (i64, i64, i64) {
    dates::ymd(FormulaMoment::current().now.floor())
}

/// Миг открытия одного документа: у каждого документа свои СЕГОДНЯ, ТДАТА и СЛЧИС, как в
/// Keynote, — открытие другого документа их не меняет. Не содержимое: в файл не пишется,
/// при сравнении презентаций не учитывается. Нет мига — общий миг процесса.
#[derive(Clone, Copy, Debug, Default)]
pub struct DocumentMoment(Option<FormulaMoment>);

impl PartialEq for DocumentMoment {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

static OPENED: AtomicU64 = AtomicU64::new(0);

impl DocumentMoment {
    /// Документ открыт сейчас: текущие дата и время, свои случайные числа.
    pub fn opened_now() -> Self {
        let mut m = FormulaMoment::current();
        // Два документа, открытых в одну наносекунду, — всё равно разные числа.
        m.seed = mix(m.seed ^ OPENED.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        DocumentMoment(Some(m))
    }

    /// `f` считает формулы в миг этого документа; миг, заданный тестом, главнее.
    pub fn run<T>(&self, f: impl FnOnce() -> T) -> T {
        match self.0 {
            Some(m) if OVERRIDE.with(Cell::get).is_none() => with_formula_moment(m, f),
            _ => f(),
        }
    }
}

static MOMENT: Mutex<Option<FormulaMoment>> = Mutex::new(None);

thread_local! {
    static OVERRIDE: Cell<Option<FormulaMoment>> = const { Cell::new(None) };
}

/// Новый миг: документ открыт — текущие дата и время, новые случайные числа.
pub fn refresh_formula_moment() {
    let mut m = MOMENT.lock().unwrap_or_else(|e| e.into_inner());
    let mut next = FormulaMoment::current();
    // Два открытия в одну наносекунду — всё равно разные числа.
    if let Some(prev) = *m {
        if prev.seed == next.seed {
            next.seed = mix(next.seed.wrapping_add(1));
        }
    }
    *m = Some(next);
}

/// `f` считает формулы в миг `moment` (только в этом потоке).
pub fn with_formula_moment<T>(moment: FormulaMoment, f: impl FnOnce() -> T) -> T {
    let before = OVERRIDE.with(|o| o.replace(Some(moment)));
    let out = f();
    OVERRIDE.with(|o| o.set(before));
    out
}

/// Миг, в котором считаются формулы: заданный тестом или миг открытия.
pub(super) fn moment() -> FormulaMoment {
    if let Some(m) = OVERRIDE.with(Cell::get) {
        return m;
    }
    let mut m = MOMENT.lock().unwrap_or_else(|e| e.into_inner());
    *m.get_or_insert_with(FormulaMoment::current)
}

/// Перемешивание битов (splitmix64): из зерна и места — случайное 64-битное число.
pub(super) fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Сдвиг местного времени от всемирного в секундах для момента `secs` (секунды от 1970 по всемирному).
#[cfg(unix)]
pub fn local_offset(secs: i64) -> i64 {
    let t = secs as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: localtime_r пишет только в переданную структуру.
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return 0;
    }
    tm.tm_gmtoff as i64
}

#[cfg(not(unix))]
pub fn local_offset(_secs: i64) -> i64 {
    0
}
