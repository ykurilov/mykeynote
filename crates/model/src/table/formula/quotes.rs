//! Котировки для АКЦИЯ и АКЦИЯП. Keynote берёт их из интернета; ядро в сеть не ходит:
//! формула спрашивает книгу котировок этого запуска, а чего в книге нет — записывает в
//! очередь. Очередь разбирает приложение (сеть, без ключей и платных услуг), кладёт ответ
//! в книгу — и формулы считаются заново. Последнее полученное значение хранится в
//! документе (`StockCache`), как у Keynote: без сети файл показывает его.
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Сведения о бумаге за последний завершённый день торгов.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StockQuote {
    pub symbol: String,
    pub name: String,
    pub exchange: String,
    /// Код валюты ISO, в которой торгуется бумага.
    pub currency: String,
    pub close: f64,
    pub previous_close: f64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub volume: f64,
    pub year_high: f64,
    pub year_low: f64,
    /// Сведения из сводки источника; не ответил — пусто, в ячейке ошибка с причиной.
    #[serde(skip_serializing_if = "StockFigures::is_empty")]
    pub figures: StockFigures,
}

/// Ключевые сведения о бумаге (номера 7, 9, 10, 15, 16, 20, 21, 23 у АКЦИЯ).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StockFigures {
    /// Рыночная капитализация.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub market_cap: Option<f64>,
    /// Дивидендная доходность — доля: 0,0031 — это 0,31 %.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dividend_yield: Option<f64>,
    /// Средняя цена за 50 дней.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub average_price: Option<f64>,
    /// Средний объём торгов за 3 месяца.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub average_volume: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beta: Option<f64>,
    /// Дивиденд на акцию за год.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dividend: Option<f64>,
    /// Прибыль на акцию за 12 месяцев.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earnings: Option<f64>,
    /// Цена к прибыли (P/E).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_earnings: Option<f64>,
}

impl StockFigures {
    pub fn is_empty(&self) -> bool {
        *self == StockFigures::default()
    }

    /// Поле за полем: пришедшее — своё, не пришедшее — из `older`.
    pub fn or(self, older: &StockFigures) -> StockFigures {
        StockFigures {
            market_cap: self.market_cap.or(older.market_cap),
            dividend_yield: self.dividend_yield.or(older.dividend_yield),
            average_price: self.average_price.or(older.average_price),
            average_volume: self.average_volume.or(older.average_volume),
            beta: self.beta.or(older.beta),
            dividend: self.dividend.or(older.dividend),
            earnings: self.earnings.or(older.earnings),
            price_earnings: self.price_earnings.or(older.price_earnings),
        }
    }
}

/// Торги одного прошедшего дня.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StockDay {
    pub currency: String,
    pub close: f64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub volume: f64,
}

/// Почему котировки нет.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteFailure {
    /// Нет связи с интернетом или источник не ответил.
    Offline,
    /// Источник не знает такой бумаги.
    UnknownTicker,
    /// В этот день торгов не было: выходной, будущее или до начала торгов.
    NoTrading,
    /// Источник ответил непонятно.
    BadAnswer,
}

impl QuoteFailure {
    pub(super) fn reason(self) -> &'static str {
        match self {
            QuoteFailure::Offline => "Нет связи с интернетом: котировки акций берутся из сети.",
            QuoteFailure::UnknownTicker => "Такой акции нет: проверьте биржевой код.",
            QuoteFailure::NoTrading => "За этот день торгов по акции нет.",
            QuoteFailure::BadAnswer => "Источник котировок ответил непонятно, попробуйте позже.",
        }
    }
}

/// Что нужно загрузить: свежие сведения о бумаге или торги дня (дни от 30.12.1899).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum QuoteAsk {
    Latest(String),
    Day(String, i64),
}

pub(super) const LOADING: &str = "Котировка загружается из интернета.";

#[derive(Default)]
struct Book {
    latest: HashMap<String, Result<StockQuote, QuoteFailure>>,
    days: HashMap<(String, i64), Result<StockDay, QuoteFailure>>,
    asked: HashSet<QuoteAsk>,
    /// Уже отданы на загрузку: второй раз не просим.
    loading: HashSet<QuoteAsk>,
}

static BOOK: Mutex<Option<Book>> = Mutex::new(None);
static ASKED: Condvar = Condvar::new();

fn book<T>(f: impl FnOnce(&mut Book) -> T) -> T {
    let mut b = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    f(b.get_or_insert_with(Book::default))
}

/// Биржевой код как ключ: регистр не важен.
fn key(ticker: &str) -> String {
    ticker.trim().to_uppercase()
}

fn ask(b: &mut Book, a: QuoteAsk) {
    if !b.loading.contains(&a) && b.asked.insert(a) {
        ASKED.notify_all();
    }
}

/// Значение для формулы: загруженное в этом запуске (и оно же — в документ); не загружено
/// или не загрузилось — последнее сохранённое в документе; нет и его — почему.
fn pick<T: Clone>(live: Option<Result<T, QuoteFailure>>, saved: impl FnOnce() -> Option<T>, save: impl FnOnce(&T)) -> Result<T, &'static str> {
    match live {
        Some(Ok(q)) => {
            save(&q);
            Ok(q)
        }
        live => saved().ok_or(match live {
            Some(Err(f)) => f.reason(),
            _ => LOADING,
        }),
    }
}

pub(super) fn latest(ticker: &str) -> Result<StockQuote, &'static str> {
    let k = key(ticker);
    let live = book(|b| match b.latest.get(&k) {
        Some(q) => Some(q.clone()),
        None => {
            ask(b, QuoteAsk::Latest(k.clone()));
            None
        }
    });
    // Сводка не ответила или ответила не всё — сохранённые в документе сведения не затираются.
    let live = live.map(|r| {
        r.map(|mut q| {
            if let Some(older) = with_cache(|c| c.latest.get(&k).map(|o| o.figures.clone())) {
                q.figures = q.figures.or(&older);
            }
            q
        })
    });
    pick(live, || with_cache(|c| c.latest.get(&k).cloned()), |q| { with_cache(|c| Some(save(&mut c.latest, k.clone(), q))); })
}

/// Дни торгов, о которых спрашиваем источник: 01.01.1970–01.01.2100 (дни от 30.12.1899).
/// Вне них — ошибка сразу, без сети: торгов там нет, а время запроса не помещается в число.
pub const STOCK_DAYS: std::ops::RangeInclusive<i64> = 25_569..=73_051;

pub(super) fn day(ticker: &str, day: i64) -> Result<StockDay, &'static str> {
    if !STOCK_DAYS.contains(&day) {
        return Err(QuoteFailure::NoTrading.reason());
    }
    let k = (key(ticker), day);
    let live = book(|b| match b.days.get(&k) {
        Some(q) => Some(q.clone()),
        None => {
            ask(b, QuoteAsk::Day(k.0.clone(), k.1));
            None
        }
    });
    let name = format!("{}@{}", k.0, k.1);
    pick(live, || with_cache(|c| c.days.get(&name).cloned()), |q| { with_cache(|c| Some(save(&mut c.days, name.clone(), q))); })
}

fn save<T: Clone + PartialEq>(map: &mut BTreeMap<String, T>, k: String, q: &T) {
    if map.get(&k) != Some(q) {
        map.insert(k, q.clone());
    }
}

/// Последние полученные котировки документа: пишутся в файл, чтобы без сети он показывал
/// их, как Keynote. Не правка: в историю отмены не входит, при сравнении не учитывается.
#[derive(Clone, Debug, Default)]
pub struct StockCache(Arc<Mutex<StockData>>);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct StockData {
    latest: BTreeMap<String, StockQuote>,
    /// Ключ — «КОД@день» (дни от 30.12.1899).
    days: BTreeMap<String, StockDay>,
}

impl PartialEq for StockCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Serialize for StockCache {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).serialize(s)
    }
}

impl<'de> Deserialize<'de> for StockCache {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(StockCache(Arc::new(Mutex::new(StockData::deserialize(d)?))))
    }
}

thread_local! {
    static CACHE: RefCell<Option<StockCache>> = const { RefCell::new(None) };
}

fn with_cache<T>(f: impl FnOnce(&mut StockData) -> Option<T>) -> Option<T> {
    CACHE.with(|c| c.borrow().as_ref().and_then(|c| f(&mut c.0.lock().unwrap_or_else(|e| e.into_inner()))))
}

impl StockCache {
    /// Пусто — в файл не пишется.
    pub fn is_empty(&self) -> bool {
        let d = self.0.lock().unwrap_or_else(|e| e.into_inner());
        d.latest.is_empty() && d.days.is_empty()
    }

    /// `f` считает формулы с котировками этого документа.
    pub fn run<T>(&self, f: impl FnOnce() -> T) -> T {
        let before = CACHE.with(|c| c.replace(Some(self.clone())));
        let out = f();
        CACHE.with(|c| *c.borrow_mut() = before);
        out
    }
}

/// Загруженные сведения о бумаге.
pub fn put_stock_quote(ticker: &str, quote: Result<StockQuote, QuoteFailure>) {
    let k = key(ticker);
    book(|b| {
        b.loading.remove(&QuoteAsk::Latest(k.clone()));
        b.latest.insert(k, quote);
    });
}

/// Сводка, пришедшая позже цены: сведения дописываются к загруженной бумаге поле за полем,
/// цена не меняется. Бумага не загружена — некуда.
pub fn put_stock_figures(ticker: &str, figures: StockFigures) {
    book(|b| {
        if let Some(Ok(q)) = b.latest.get_mut(&key(ticker)) {
            q.figures = figures.or(&q.figures);
        }
    });
}

/// Загруженные торги дня `day` (дни от 30.12.1899).
pub fn put_stock_day(ticker: &str, day: i64, quote: Result<StockDay, QuoteFailure>) {
    let k = key(ticker);
    book(|b| {
        b.loading.remove(&QuoteAsk::Day(k.clone(), day));
        b.days.insert((k, day), quote);
    });
}

impl QuoteFailure {
    /// Неудача может пройти сама (нет сети, источник ответил не так) — стоит спросить позже.
    pub fn is_passing(self) -> bool {
        matches!(self, QuoteFailure::Offline | QuoteFailure::BadAnswer)
    }
}

/// Пора повторить загрузку `ask`: временная неудача забывается, и формула, которой она
/// нужна, при пересчёте попросит снова. Полученное и «нет такой акции» не трогаются.
pub fn forget_quote_failure(ask: &QuoteAsk) {
    book(|b| match ask {
        QuoteAsk::Latest(t) => {
            if b.latest.get(t).is_some_and(|q| q.as_ref().is_err_and(|f| f.is_passing())) {
                b.latest.remove(t);
            }
        }
        QuoteAsk::Day(t, d) => {
            let k = (t.clone(), *d);
            if b.days.get(&k).is_some_and(|q| q.as_ref().is_err_and(|f| f.is_passing())) {
                b.days.remove(&k);
            }
        }
    });
}

/// Что формулы попросили загрузить; пусто — ждать не дольше `timeout`.
pub fn take_quote_asks(timeout: Duration) -> Vec<QuoteAsk> {
    let mut b = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    if b.as_ref().is_none_or(|b| b.asked.is_empty()) {
        b = ASKED.wait_timeout(b, timeout).unwrap_or_else(|e| e.into_inner()).0;
    }
    let b = b.get_or_insert_with(Book::default);
    let asks: Vec<QuoteAsk> = b.asked.drain().collect();
    b.loading.extend(asks.iter().cloned());
    asks
}

/// Документ открыт: свежие сведения и неудачные загрузки берутся заново, как Keynote
/// обновляет котировки при открытии; торги прошедших дней не меняются.
pub fn forget_stock_quotes() {
    book(|b| {
        b.latest.clear();
        b.days.retain(|_, q| q.is_ok());
    });
}
