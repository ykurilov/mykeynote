//! Загрузка котировок для АКЦИЯ и АКЦИЯП — запрос и источник в одном месте: формулы просят —
//! отдельная нить берёт открытые данные графиков Yahoo Finance (без ключей и платных услуг)
//! через системный curl и кладёт ответ в книгу котировок модели. Без просьб в сеть не ходит.
//! Нет сети — в ячейке ошибка с понятной причиной.
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mk_model::{forget_quote_failure, put_stock_day, put_stock_figures, put_stock_quote, take_quote_asks, QuoteAsk, QuoteFailure, StockDay, StockFigures, StockQuote, STOCK_DAYS};
use serde_json::Value;

const DAY_SECONDS: i64 = 86_400;
/// 25569 — 01.01.1970 в днях от 30.12.1899.
const UNIX_DAY0: i64 = 25_569;
/// Пауза между запросами к источнику.
const PAUSE: Duration = Duration::from_millis(300);
/// Не больше стольких запросов в минуту: длинная таблица котировок не заваливает источник.
const PER_MINUTE: usize = 30;
/// Нет сети или источник ответил не так (в том числе «слишком часто») — спросить снова не раньше чем через столько.
const RETRY: Duration = Duration::from_secs(180);
/// Столько повторов подряд без удачи — и больше не спрашиваем до нового открытия документа.
const MAX_RETRIES: u32 = 10;
/// Ответ больше — не котировки: читать дальше не станем.
const MAX_ANSWER: usize = 2 << 20;
/// Биржевой код длиннее — такой бумаги нет, в сеть не идём.
const MAX_TICKER: usize = 32;

/// Запускает загрузку котировок; `arrived` зовётся после каждого ответа источника (перерисовать таблицы).
/// Повторный вызов ничего не делает.
pub fn start_quote_loading(arrived: impl Fn() + Send + 'static) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| start(Box::new(arrived)));
}

/// Дело нити загрузки: то, что попросили формулы, или повтор одной сводки (цена уже есть).
#[derive(Clone, Debug, PartialEq)]
enum Job {
    Ask(QuoteAsk),
    Summary(String),
}

fn start(arrived: Box<dyn Fn() + Send>) {
    let _ = std::thread::Builder::new().name("котировки".into()).spawn(move || {
        let mut source = Source::new(Curl);
        let mut queue: VecDeque<Job> = VecDeque::new();
        let mut retries = Retries::default();
        loop {
            let now = Instant::now();
            let mut forgot = false;
            for job in retries.due(now) {
                match job {
                    // Формула, которой нужна бумага, при пересчёте попросит снова.
                    Job::Ask(a) => {
                        forget_quote_failure(&a);
                        forgot = true;
                    }
                    summary => queue.push_back(summary),
                }
            }
            if forgot {
                arrived();
            }
            let next_retry = retries.next(now).unwrap_or(Duration::from_secs(60));
            let wait = if queue.is_empty() { next_retry.min(Duration::from_secs(60)) } else { Duration::ZERO };
            for a in take_quote_asks(wait) {
                let job = Job::Ask(a);
                if !queue.contains(&job) {
                    queue.push_back(job);
                }
            }
            let Some(job) = queue.pop_front() else { continue };
            match source.load(&job) {
                Some(again) => {
                    if again != job {
                        // Цена пришла, не ответила только сводка.
                        retries.succeeded(&job);
                    }
                    retries.failed(again, Instant::now());
                }
                None => retries.succeeded(&job),
            }
            arrived();
        }
    });
}

/// Повторы после временных неудач: одна запись на дело, срок — RETRY от последней неудачи,
/// не больше MAX_RETRIES подряд.
#[derive(Default)]
struct Retries {
    waiting: Vec<(Job, Instant)>,
    tries: Vec<(Job, u32)>,
}

impl Retries {
    /// Неудача в `now`: повторить через RETRY; ответ — будет ли повтор.
    fn failed(&mut self, job: Job, now: Instant) -> bool {
        self.waiting.retain(|(j, _)| *j != job);
        let n = match self.tries.iter_mut().find(|(j, _)| *j == job) {
            Some((_, n)) => n,
            None => {
                self.tries.push((job.clone(), 0));
                &mut self.tries.last_mut().expect("только что добавлен").1
            }
        };
        if *n >= MAX_RETRIES {
            return false;
        }
        *n += 1;
        self.waiting.push((job, now + RETRY));
        true
    }

    fn succeeded(&mut self, job: &Job) {
        self.tries.retain(|(j, _)| j != job);
    }

    /// Дела, которым пора повториться; они уходят из ожидания.
    fn due(&mut self, now: Instant) -> Vec<Job> {
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.waiting).into_iter().partition(|(_, at)| *at <= now);
        self.waiting = later;
        due.into_iter().map(|(j, _)| j).collect()
    }

    /// Через сколько ближайший повтор; ждать нечего — `None`.
    fn next(&self, now: Instant) -> Option<Duration> {
        self.waiting.iter().map(|(_, at)| at.saturating_duration_since(now)).min()
    }
}

/// Запрос торгов дня `day` (дни от 30.12.1899) с запасом на выходные; день вне 1970–2100 — `None`.
fn day_query(day: i64) -> Option<String> {
    if !STOCK_DAYS.contains(&day) {
        return None;
    }
    let at = |shift: i64| day.checked_sub(UNIX_DAY0)?.checked_add(shift)?.checked_mul(DAY_SECONDS);
    Some(format!("period1={}&period2={}&interval=1d", at(-10)?.max(0), at(2)?))
}

/// Когда можно спросить источник снова: пауза между запросами и предел в минуту.
#[derive(Default)]
struct Pacer {
    sent: VecDeque<Instant>,
}

impl Pacer {
    fn sent(&mut self, at: Instant) {
        self.sent.push_back(at);
        while self.sent.len() > PER_MINUTE {
            self.sent.pop_front();
        }
    }

    /// Сколько ждать до следующего запроса; ноль — можно сейчас.
    fn wait(&self, now: Instant) -> Duration {
        let pause = self.sent.back().map_or(Duration::ZERO, |last| (*last + PAUSE).saturating_duration_since(now));
        let minute = match self.sent.front() {
            Some(first) if self.sent.len() >= PER_MINUTE => (*first + Duration::from_secs(60)).saturating_duration_since(now),
            _ => Duration::ZERO,
        };
        pause.max(minute)
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Биржевой код, который можно вставить в адрес; иначе — такой бумаги нет.
fn safe_ticker(ticker: &str) -> Result<&str, QuoteFailure> {
    let ok = !ticker.is_empty() && ticker.len() <= MAX_TICKER && ticker.chars().all(|c| c.is_ascii_alphanumeric() || ".-=^".contains(c));
    if ok { Ok(ticker) } else { Err(QuoteFailure::UnknownTicker) }
}

/// Связь с источником: запрос, часы и ожидание (в тестах — подставные).
trait Net {
    /// Ответ по адресу `url`; `extra` — свои ключи curl перед адресом, `input` — что подать на вход.
    fn get(&mut self, extra: &[&str], input: Option<&str>, url: &str) -> Result<Vec<u8>, QuoteFailure>;
    fn now(&self) -> Instant;
    fn sleep(&mut self, d: Duration);
}

/// Системный curl.
struct Curl;

impl Net for Curl {
    fn get(&mut self, extra: &[&str], input: Option<&str>, url: &str) -> Result<Vec<u8>, QuoteFailure> {
        curl(extra, input, url)
    }
    fn now(&self) -> Instant {
        Instant::now()
    }
    fn sleep(&mut self, d: Duration) {
        std::thread::sleep(d)
    }
}

/// Ответ по адресу `url`; `extra` — свои ключи curl перед адресом, `input` — на вход (заголовки через `-H @-`).
fn curl(extra: &[&str], input: Option<&str>, url: &str) -> Result<Vec<u8>, QuoteFailure> {
    // -q первым: без чужих настроек curl; только https; ответ не больше MAX_ANSWER.
    let mut child = Command::new("/usr/bin/curl")
        .args(["-q", "-s", "--proto", "=https", "--max-filesize", &MAX_ANSWER.to_string(), "-m", "15", "-A", "Mozilla/5.0"])
        .args(extra)
        .arg(url)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| QuoteFailure::Offline)?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        // Закрытие входа после записи — curl дочитывает заголовки до конца.
        let _ = stdin.write_all(text.as_bytes());
    }
    let mut body = Vec::new();
    let read = child.stdout.take().map(|o| o.take(MAX_ANSWER as u64 + 1).read_to_end(&mut body));
    if body.len() > MAX_ANSWER {
        let _ = child.kill();
        let _ = child.wait();
        return Err(QuoteFailure::BadAnswer);
    }
    let status = child.wait().map_err(|_| QuoteFailure::Offline)?;
    if read.is_none_or(|r| r.is_err()) || !status.success() {
        return Err(QuoteFailure::Offline);
    }
    Ok(body)
}

/// Пропуск к сводке источника: cookie первого захода и «крошка» к нему. Ключей и учётной записи
/// не нужно; живёт до перезапуска или до отказа источника.
#[derive(Clone)]
struct Session {
    cookie: String,
    crumb: String,
}

/// Источник котировок: каждый запрос (цена, пропуск, «крошка», сводка) — через паузу и предел в минуту.
struct Source<N: Net> {
    net: N,
    pacer: Pacer,
    session: Option<Session>,
    /// Пропуск не дали: до этого срока не просим снова, сводка — с той же неудачей.
    refused: Option<(Instant, QuoteFailure)>,
}

impl<N: Net> Source<N> {
    fn new(net: N) -> Self {
        Source { net, pacer: Pacer::default(), session: None, refused: None }
    }

    fn request(&mut self, extra: &[&str], input: Option<&str>, url: &str) -> Result<Vec<u8>, QuoteFailure> {
        let wait = self.pacer.wait(self.net.now());
        if !wait.is_zero() {
            self.net.sleep(wait);
        }
        self.pacer.sent(self.net.now());
        self.net.get(extra, input, url)
    }

    /// Загружает дело и кладёт ответ в книгу котировок; ответ — что повторить позже (временная неудача).
    fn load(&mut self, job: &Job) -> Option<Job> {
        match job {
            Job::Ask(QuoteAsk::Latest(t)) => {
                let q = self.fetch(t, "range=1mo&interval=1d").and_then(|v| latest_from_chart(&v, now()));
                let mut again = q.as_ref().err().filter(|f| f.is_passing()).map(|_| job.clone());
                let q = q.map(|mut q| {
                    // Сводка не ответила — цены остаются, повторяется только сводка.
                    match self.summary(t) {
                        Ok(v) => q.figures = figures_from_summary(&v),
                        Err(f) if f.is_passing() => again = Some(Job::Summary(t.clone())),
                        Err(_) => {}
                    }
                    q
                });
                put_stock_quote(t, q);
                again
            }
            Job::Ask(QuoteAsk::Day(t, day)) => {
                let q = day_query(*day).ok_or(QuoteFailure::NoTrading).and_then(|query| self.fetch(t, &query)).and_then(|v| day_from_chart(&v, *day));
                let again = q.as_ref().err().filter(|f| f.is_passing()).map(|_| job.clone());
                put_stock_day(t, *day, q);
                again
            }
            Job::Summary(t) => match self.summary(t) {
                Ok(v) => {
                    put_stock_figures(t, figures_from_summary(&v));
                    None
                }
                Err(f) => f.is_passing().then(|| job.clone()),
            },
        }
    }

    /// Ответ источника по бумаге `ticker`; связи нет — `Offline`.
    fn fetch(&mut self, ticker: &str, query: &str) -> Result<Value, QuoteFailure> {
        let url = format!("https://query1.finance.yahoo.com/v8/finance/chart/{}?{query}", safe_ticker(ticker)?);
        serde_json::from_slice(&self.request(&[], None, &url)?).map_err(|_| QuoteFailure::BadAnswer)
    }

    /// Пропуск: прежний или новый (`fresh`). Отказ запоминается на RETRY — источник не дёргаем на каждую бумагу.
    fn session(&mut self, fresh: bool) -> Result<Session, QuoteFailure> {
        if let Some((until, f)) = self.refused {
            if self.net.now() < until {
                return Err(f);
            }
            self.refused = None;
        }
        if fresh || self.session.is_none() {
            self.session = None;
            match self.new_session() {
                Ok(s) => self.session = Some(s),
                Err(f) => {
                    self.refused = Some((self.net.now() + RETRY, f));
                    return Err(f);
                }
            }
        }
        Ok(self.session.clone().expect("пропуск есть"))
    }

    fn new_session(&mut self) -> Result<Session, QuoteFailure> {
        let head = self.request(&["-D", "-", "-o", "/dev/null"], None, "https://fc.yahoo.com")?;
        let cookie = cookie_from_headers(&String::from_utf8_lossy(&head)).ok_or(QuoteFailure::BadAnswer)?;
        let crumb = self.request(&["-H", "@-"], Some(&format!("Cookie: {cookie}\n")), "https://query1.finance.yahoo.com/v1/test/getcrumb")?;
        let crumb = String::from_utf8(crumb).map_err(|_| QuoteFailure::BadAnswer)?;
        let ok = !crumb.is_empty() && crumb.len() <= 64 && crumb.chars().all(|c| c.is_ascii_graphic() && c != '<' && c != '{');
        if ok { Ok(Session { cookie, crumb }) } else { Err(QuoteFailure::BadAnswer) }
    }

    /// Сводка источника по бумаге: капитализация, доходность, бета и др. Отказ «нет пропуска» —
    /// пропуск берётся заново один раз; снова отказ — запоминается, как неудача пропуска.
    fn summary(&mut self, ticker: &str) -> Result<Value, QuoteFailure> {
        let ticker = safe_ticker(ticker)?;
        for fresh in [false, true] {
            let session = self.session(fresh)?;
            let url = format!("https://query2.finance.yahoo.com/v10/finance/quoteSummary/{ticker}?modules=summaryDetail,defaultKeyStatistics&crumb={}", url_part(&session.crumb));
            let v: Value = serde_json::from_slice(&self.request(&["-H", "@-"], Some(&format!("Cookie: {}\n", session.cookie)), &url)?).map_err(|_| QuoteFailure::BadAnswer)?;
            if v["finance"]["error"]["code"].as_str() != Some("Unauthorized") {
                return Ok(v);
            }
        }
        self.session = None;
        self.refused = Some((self.net.now() + RETRY, QuoteFailure::BadAnswer));
        Err(QuoteFailure::BadAnswer)
    }
}

/// Первая cookie из заголовков ответа: «имя=значение» до «;».
fn cookie_from_headers(headers: &str) -> Option<String> {
    let line = headers.lines().find_map(|l| l.get(..11).filter(|h| h.eq_ignore_ascii_case("set-cookie:")).map(|_| l[11..].trim()))?;
    let pair = line.split(';').next()?.trim();
    let ok = pair.contains('=') && pair.chars().all(|c| c.is_ascii_graphic());
    ok.then(|| pair.to_string())
}

/// Знаки «крошки» вне букв и цифр — кодами для адреса.
fn url_part(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Номера 7, 9, 10, 15, 16, 20, 21, 23 из сводки; чего нет — пусто.
pub fn figures_from_summary(v: &Value) -> StockFigures {
    let r = &v["quoteSummary"]["result"][0];
    let raw = |part: &str, k: &str| r[part][k]["raw"].as_f64().filter(|x| x.is_finite());
    let detail = |k: &str| raw("summaryDetail", k);
    StockFigures {
        market_cap: detail("marketCap"),
        dividend_yield: detail("dividendYield"),
        average_price: detail("fiftyDayAverage"),
        average_volume: detail("averageVolume"),
        beta: detail("beta").or_else(|| raw("defaultKeyStatistics", "beta")),
        dividend: detail("trailingAnnualDividendRate"),
        earnings: raw("defaultKeyStatistics", "trailingEps"),
        price_earnings: detail("trailingPE"),
    }
}

/// Один день торгов из ответа: дата биржи (дни от 30.12.1899) и цены.
struct Bar {
    day: i64,
    time: i64,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
}

fn chart(v: &Value) -> Result<&Value, QuoteFailure> {
    let c = &v["chart"];
    match c["result"].get(0) {
        Some(r) => Ok(r),
        None if c["error"]["code"].as_str() == Some("Not Found") => Err(QuoteFailure::UnknownTicker),
        None => Err(QuoteFailure::BadAnswer),
    }
}

fn bars(r: &Value) -> Vec<Bar> {
    let offset = r["meta"]["gmtoffset"].as_i64().unwrap_or(0);
    let q = &r["indicators"]["quote"][0];
    let at = |k: &str, i: usize| q[k][i].as_f64();
    r["timestamp"]
        .as_array()
        .map(|ts| {
            ts.iter()
                .enumerate()
                .filter_map(|(i, t)| {
                    let time = t.as_i64()?;
                    Some(Bar { day: time.saturating_add(offset).div_euclid(DAY_SECONDS) + UNIX_DAY0, time, open: at("open", i)?, high: at("high", i)?, low: at("low", i)?, close: at("close", i)?, volume: at("volume", i).unwrap_or(0.0) })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn text(m: &Value, keys: &[&str]) -> String {
    keys.iter().find_map(|k| m[*k].as_str()).unwrap_or_default().to_string()
}

/// Биржа, как её называет Keynote: «NASDAQ», а не «NasdaqGS» источника.
fn exchange(m: &Value) -> String {
    let full = text(m, &["fullExchangeName", "exchangeName"]);
    if full.starts_with("Nasdaq") { "NASDAQ".into() } else { full }
}

/// Сведения за последний завершённый день торгов: идущие сейчас торги не в счёт.
pub fn latest_from_chart(v: &Value, now: i64) -> Result<StockQuote, QuoteFailure> {
    let r = chart(v)?;
    let m = &r["meta"];
    let mut bars = bars(r);
    let session = &m["currentTradingPeriod"]["regular"];
    if let (Some(start), Some(end), Some(last)) = (session["start"].as_i64(), session["end"].as_i64(), bars.last()) {
        if now < end && last.time >= start {
            bars.pop();
        }
    }
    let [.., before, last] = bars.as_slice() else {
        return Err(if bars.is_empty() { QuoteFailure::NoTrading } else { QuoteFailure::BadAnswer });
    };
    Ok(StockQuote {
        symbol: text(m, &["symbol"]),
        name: text(m, &["longName", "shortName", "symbol"]),
        exchange: exchange(m),
        currency: text(m, &["currency"]),
        close: last.close,
        previous_close: before.close,
        open: last.open,
        high: last.high,
        low: last.low,
        volume: last.volume,
        year_high: m["fiftyTwoWeekHigh"].as_f64().unwrap_or(f64::NAN),
        year_low: m["fiftyTwoWeekLow"].as_f64().unwrap_or(f64::NAN),
        figures: StockFigures::default(),
    })
}

/// Торги дня `day`; торгов в этот день не было (выходной, будущее) — ошибка, как у Keynote.
pub fn day_from_chart(v: &Value, day: i64) -> Result<StockDay, QuoteFailure> {
    let r = chart(v)?;
    let b = bars(r).into_iter().find(|b| b.day == day).ok_or(QuoteFailure::NoTrading)?;
    Ok(StockDay { currency: text(&r["meta"], &["currency"]), close: b.close, open: b.open, high: b.high, low: b.low, volume: b.volume })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Три дня торгов AAPL: 25, 26 и 27 ноября 2026 (биржа Нью-Йорка, UTC−5).
    fn sample(session: (i64, i64)) -> Value {
        let day = |d: i64| (d - UNIX_DAY0) * DAY_SECONDS + 14 * 3600 + 30 * 60;
        let (d25, d26, d27) = (46351, 46352, 46353);
        json!({ "chart": { "result": [{
            "meta": { "symbol": "AAPL", "longName": "Apple Inc.", "fullExchangeName": "NasdaqGS", "currency": "USD", "gmtoffset": -18000,
                      "fiftyTwoWeekHigh": 360.83, "fiftyTwoWeekLow": 243.42,
                      "currentTradingPeriod": { "regular": { "start": session.0, "end": session.1 } } },
            "timestamp": [day(d25), day(d26), day(d27)],
            "indicators": { "quote": [{ "open": [1.0, 2.0, 3.0], "high": [1.5, 2.5, 3.5], "low": [0.5, 1.5, 2.5], "close": [1.2, 2.2, 3.2], "volume": [10, 20, 30] }] }
        }], "error": null } })
    }

    /// Подставная сеть: ответ по адресу, запись запросов, свои часы.
    struct Fake {
        answer: Box<dyn Fn(&str) -> Result<Vec<u8>, QuoteFailure>>,
        clock: Instant,
        calls: Vec<(String, Vec<String>, Option<String>, Instant)>,
    }

    impl Fake {
        fn new(answer: impl Fn(&str) -> Result<Vec<u8>, QuoteFailure> + 'static) -> Self {
            Fake { answer: Box::new(answer), clock: Instant::now(), calls: Vec::new() }
        }
        fn hits(&self, part: &str) -> usize {
            self.calls.iter().filter(|c| c.0.contains(part)).count()
        }
    }

    impl Net for Fake {
        fn get(&mut self, extra: &[&str], input: Option<&str>, url: &str) -> Result<Vec<u8>, QuoteFailure> {
            self.calls.push((url.to_string(), extra.iter().map(|s| s.to_string()).collect(), input.map(str::to_string), self.clock));
            (self.answer)(url)
        }
        fn now(&self) -> Instant {
            self.clock
        }
        fn sleep(&mut self, d: Duration) {
            self.clock += d;
        }
    }

    const FIGURES: &str = r#"{"quoteSummary":{"result":[{"summaryDetail":{"beta":{"raw":1.09}}}],"error":null}}"#;

    /// Источник, который отвечает на всё; `summary` — ответ сводки.
    fn answering(summary: &'static str) -> impl Fn(&str) -> Result<Vec<u8>, QuoteFailure> {
        move |url: &str| {
            Ok(if url.contains("/chart/") {
                serde_json::to_vec(&sample((0, 1))).unwrap()
            } else if url.contains("fc.yahoo.com") {
                b"HTTP/2 404\r\nset-cookie: A3=d=AQAB; Domain=.yahoo.com\r\n\r\n".to_vec()
            } else if url.contains("getcrumb") {
                b"Vh5o/eBh".to_vec()
            } else {
                summary.as_bytes().to_vec()
            })
        }
    }

    #[test]
    fn every_request_of_a_batch_keeps_the_pause_and_the_limit_per_minute() {
        let mut src = Source::new(Fake::new(answering(FIGURES)));
        for i in 0..20 {
            assert_eq!(src.load(&Job::Ask(QuoteAsk::Latest(format!("ZZB{i}")))), None);
        }
        let n = &src.net;
        assert_eq!((n.hits("/chart/"), n.hits("fc.yahoo.com"), n.hits("getcrumb"), n.hits("quoteSummary")), (20, 1, 1, 20), "пропуск — один на все бумаги");
        let at: Vec<Instant> = n.calls.iter().map(|c| c.3).collect();
        assert!(at.windows(2).all(|w| w[1] - w[0] >= PAUSE), "пауза между любыми запросами, и пропуском тоже");
        assert!(at.windows(PER_MINUTE + 1).all(|w| w[PER_MINUTE] - w[0] >= Duration::from_secs(60)), "не больше {PER_MINUTE} любых запросов в минуту");
    }

    #[test]
    fn cookie_goes_through_the_input_not_the_command_line() {
        let mut src = Source::new(Fake::new(answering(FIGURES)));
        src.load(&Job::Ask(QuoteAsk::Latest("ZZC1".into())));
        for (url, extra, input, _) in src.net.calls.iter().filter(|c| c.0.contains("getcrumb") || c.0.contains("quoteSummary")) {
            assert!(!extra.iter().any(|a| a.contains("A3=")), "{url}: {extra:?}");
            assert_eq!((extra.as_slice(), input.as_deref()), (["-H".to_string(), "@-".to_string()].as_slice(), Some("Cookie: A3=d=AQAB\n")), "{url}");
        }
    }

    #[test]
    fn a_failed_summary_is_retried_alone_without_asking_the_price_again() {
        let mut src = Source::new(Fake::new(answering("Too Many Requests")));
        let again = src.load(&Job::Ask(QuoteAsk::Latest("ZZS1".into())));
        assert_eq!(again, Some(Job::Summary("ZZS1".into())), "цена есть — повторяется только сводка");
        let mut src = Source::new(Fake::new(answering(FIGURES)));
        assert_eq!(src.load(&Job::Summary("ZZS1".into())), None);
        assert_eq!(src.net.hits("/chart/"), 0, "цену не перезапрашиваем");
        assert_eq!(src.net.hits("quoteSummary"), 1);
        let mut src = Source::new(Fake::new(answering("Too Many Requests")));
        assert_eq!(src.load(&Job::Summary("ZZS1".into())), Some(Job::Summary("ZZS1".into())), "снова не ответила — снова позже");
    }

    #[test]
    fn a_refused_pass_is_not_asked_again_for_three_minutes() {
        let refusing = |url: &str| if url.contains("fc.yahoo.com") { Ok(b"HTTP/2 404\r\n\r\n".to_vec()) } else { answering(FIGURES)(url) };
        let mut src = Source::new(Fake::new(refusing));
        for i in 0..5 {
            assert_eq!(src.load(&Job::Ask(QuoteAsk::Latest(format!("ZZR{i}")))), Some(Job::Summary(format!("ZZR{i}"))));
        }
        assert_eq!(src.net.hits("fc.yahoo.com"), 1, "отказ запомнен: на каждую бумагу пропуск не просим");
        assert_eq!(src.net.hits("quoteSummary"), 0);
        src.net.clock += RETRY;
        src.load(&Job::Summary("ZZR0".into()));
        assert_eq!(src.net.hits("fc.yahoo.com"), 2, "через RETRY — снова");
    }

    #[test]
    fn latest_is_the_last_finished_trading_day() {
        let closed = sample((0, 1));
        let q = latest_from_chart(&closed, 2).unwrap();
        assert_eq!(q.exchange, "NASDAQ");
        assert_eq!((q.name.as_str(), q.currency.as_str(), q.close, q.previous_close, q.open, q.volume), ("Apple Inc.", "USD", 3.2, 2.2, 3.0, 30.0));
        // Торги 27-го ещё идут: последний завершённый день — 26-е.
        let start = (46353 - UNIX_DAY0) * DAY_SECONDS + 14 * 3600;
        let open = sample((start, start + 7 * 3600));
        let q = latest_from_chart(&open, start + 3600).unwrap();
        assert_eq!((q.close, q.previous_close), (2.2, 1.2));
    }

    #[test]
    fn day_is_only_the_trading_day_of_the_date() {
        let v = sample((0, 1));
        assert_eq!(day_from_chart(&v, 46352).unwrap().close, 2.2);
        assert_eq!(day_from_chart(&v, 46354).err(), Some(QuoteFailure::NoTrading), "в субботу торгов нет — ошибка, как у Keynote");
        assert_eq!(day_from_chart(&v, 46300).err(), Some(QuoteFailure::NoTrading));
    }

    #[test]
    fn unknown_ticker_and_strange_answers_are_named() {
        let missing = json!({ "chart": { "result": null, "error": { "code": "Not Found", "description": "No data found, symbol may be delisted" } } });
        assert_eq!(latest_from_chart(&missing, 0).err(), Some(QuoteFailure::UnknownTicker));
        assert_eq!(latest_from_chart(&json!({}), 0).err(), Some(QuoteFailure::BadAnswer));
        let mut src = Source::new(Fake::new(|_| unreachable!("без сети")));
        assert_eq!(src.fetch("AA PL; rm", "range=1d").err(), Some(QuoteFailure::UnknownTicker), "в адрес идёт только биржевой код");
        assert_eq!(src.fetch(&"A".repeat(33), "range=1d").err(), Some(QuoteFailure::UnknownTicker), "код длиннее 32 — без сети");
        assert!(safe_ticker(&"A".repeat(32)).is_ok() && safe_ticker("BRK-B").is_ok() && safe_ticker("^GSPC").is_ok());
    }

    #[test]
    fn day_outside_1970_2100_goes_nowhere_and_does_not_overflow() {
        assert_eq!(day_query(1_000_000_000_000_000), None);
        assert_eq!(day_query(-5), None);
        assert_eq!(day_query(i64::MIN), None);
        assert_eq!(day_query(i64::MAX), None);
        let mut src = Source::new(Fake::new(|_| unreachable!("без сети")));
        assert_eq!(src.load(&Job::Ask(QuoteAsk::Day("ZZQX".into(), 1_000_000_000_000_000))), None, "сразу, без сети и без повтора");
        let q = day_query(46353).unwrap();
        assert!(q.starts_with("period1=") && q.contains("&period2="), "{q}");
        assert!(day_query(*STOCK_DAYS.start()).is_some() && day_query(*STOCK_DAYS.end()).is_some());
    }

    #[test]
    fn requests_keep_a_pause_and_a_limit_per_minute() {
        let t0 = Instant::now();
        let mut p = Pacer::default();
        assert_eq!(p.wait(t0), Duration::ZERO, "первый запрос — сразу");
        p.sent(t0);
        assert_eq!(p.wait(t0), PAUSE);
        assert_eq!(p.wait(t0 + PAUSE), Duration::ZERO);
        for i in 1..PER_MINUTE as u32 {
            p.sent(t0 + PAUSE * i);
        }
        let after = t0 + PAUSE * PER_MINUTE as u32;
        assert_eq!(p.wait(after), Duration::from_secs(60) - PAUSE * PER_MINUTE as u32, "предел в минуту: ждём, пока выйдет первый");
        assert_eq!(p.wait(t0 + Duration::from_secs(60)), Duration::ZERO);
    }

    #[test]
    fn key_figures_come_from_the_summary() {
        let v = json!({ "quoteSummary": { "result": [{
            "summaryDetail": { "marketCap": { "raw": 5103557279744i64, "fmt": "5.1T" }, "dividendYield": { "raw": 0.0031 }, "fiftyDayAverage": { "raw": 343.8334 },
                               "averageVolume": { "raw": 44019817 }, "beta": { "raw": 1.089 }, "trailingAnnualDividendRate": { "raw": 1.06 }, "trailingPE": { "raw": 39.10802 } },
            "defaultKeyStatistics": { "trailingEps": { "raw": 8.98 } } }], "error": null } });
        let f = figures_from_summary(&v);
        assert_eq!(f, StockFigures { market_cap: Some(5103557279744.0), dividend_yield: Some(0.0031), average_price: Some(343.8334), average_volume: Some(44019817.0), beta: Some(1.089), dividend: Some(1.06), earnings: Some(8.98), price_earnings: Some(39.10802) });
        let only_stats = json!({ "quoteSummary": { "result": [{ "summaryDetail": {}, "defaultKeyStatistics": { "beta": { "raw": 0.5 } } }] } });
        assert_eq!(figures_from_summary(&only_stats), StockFigures { beta: Some(0.5), ..Default::default() }, "бета — и из статистики, остального нет");
        assert!(figures_from_summary(&json!({})).is_empty());
    }

    #[test]
    fn session_cookie_and_crumb_are_read_safely() {
        let h = "HTTP/2 404\r\ndate: x\r\nSet-Cookie: A3=d=AQAB&S=AQ; Expires=Thu, 02 Dec 2027; Domain=.yahoo.com\r\n\r\n";
        assert_eq!(cookie_from_headers(h).as_deref(), Some("A3=d=AQAB&S=AQ"));
        assert_eq!(cookie_from_headers("HTTP/2 200\r\n\r\n"), None);
        assert_eq!(cookie_from_headers("set-cookie: bad value; x\r\n"), None, "пробел в cookie — не берём");
        assert_eq!(url_part("Vh5o/eB.h"), "Vh5o%2FeB%2Eh");
    }

    #[test]
    fn a_ticker_failing_again_keeps_one_retry() {
        let t0 = Instant::now();
        let a = Job::Ask(QuoteAsk::Latest("ZZQR".into()));
        let mut r = Retries::default();
        r.failed(a.clone(), t0);
        r.failed(Job::Ask(QuoteAsk::Day("ZZQR".into(), 46353)), t0);
        r.failed(a.clone(), t0 + RETRY);
        assert_eq!(r.due(t0 + RETRY), [Job::Ask(QuoteAsk::Day("ZZQR".into(), 46353))], "одна запись на бумагу, повторы не множатся");
        assert_eq!(r.due(t0 + RETRY * 2), [a], "срок — от последней неудачи");
        assert_eq!(r.next(t0 + RETRY * 2), None);
    }

    #[test]
    fn retries_stop_after_ten_failures_in_a_row_and_start_over_after_success() {
        let t0 = Instant::now();
        let s = Job::Summary("ZZT1".into());
        let mut r = Retries::default();
        for i in 0..MAX_RETRIES {
            assert!(r.failed(s.clone(), t0), "попытка {i}");
            assert_eq!(r.due(t0 + RETRY), [s.clone()]);
        }
        assert_eq!(MAX_RETRIES, 10);
        assert!(!r.failed(s.clone(), t0), "после 10 повторов подряд — больше не спрашиваем");
        assert!(r.due(t0 + RETRY * 100).is_empty());
        let p = Job::Ask(QuoteAsk::Latest("ZZT2".into()));
        for _ in 0..MAX_RETRIES - 1 {
            r.failed(p.clone(), t0);
        }
        r.succeeded(&p);
        assert!(r.failed(p.clone(), t0), "удача сбрасывает счёт");
    }

    #[test]
    fn passing_failures_are_asked_again_lasting_ones_are_not() {
        assert!(QuoteFailure::Offline.is_passing() && QuoteFailure::BadAnswer.is_passing());
        assert!(!QuoteFailure::UnknownTicker.is_passing() && !QuoteFailure::NoTrading.is_passing());
        assert!(RETRY >= Duration::from_secs(120) && RETRY <= Duration::from_secs(300));
    }
}
