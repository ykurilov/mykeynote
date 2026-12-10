//! Формулы в ячейках, как в Keynote: текст ячейки «=…» — выражение над числами,
//! ссылками на ячейки (A1, $B$2, A1:C3) и функциями. Имена функций — английские
//! (как в Keynote) или русские, как в таблицах по-русски; аргументы через «;» или «,».
//! Ячейка другой таблицы слайда — через её имя: «Таблица 2::B1», «Цены::A1:B3».
use std::collections::{HashMap, HashSet};

use super::{format_cell_number, parse_cell_number, TableObject};

// Функции по разделам, как в обзоре Keynote.
mod arrays;
mod bonds;
mod dates;
mod distributions;
mod engineering;
mod finance;
mod logic;
mod lookup;
mod moment;
mod numbers;
mod quotes;
mod sets;
mod stats;
mod text;
mod trig;
mod units;

pub use moment::{local_offset, today, refresh_formula_moment, with_formula_moment, DocumentMoment, FormulaMoment};
pub use quotes::{forget_quote_failure, forget_stock_quotes, put_stock_day, put_stock_figures, STOCK_DAYS, put_stock_quote, take_quote_asks, QuoteAsk, QuoteFailure, StockCache, StockDay, StockFigures, StockQuote};

/// Что показывает ячейка, у которой формула не считается.
pub const FORMULA_ERROR: &str = "Ошибка";

/// Вложенность скобок, знаков и функций в одной формуле; глубже — «Ошибка».
const MAX_NESTING: usize = 64;
/// Сколько формул считается вложенно за один заход; дальше цепочка досчитывается
/// следующим заходом с конца, поэтому цепочка любой длины считается, а стек не растёт.
const STEP: usize = 32;
/// Общая вложенность разбора за один заход (формулы внутри формул).
const MAX_LEVEL: usize = 128;

#[derive(Clone, Debug, PartialEq)]
enum Val {
    Number(f64),
    Text(String),
    Bool(bool),
    Empty,
    /// Дата: дни от 30.12.1899, дробная часть — время суток.
    Date(f64),
    /// Длительность в секундах.
    Duration(f64),
    /// Регулярное выражение из РЕГВЫРАЖЕН: образец и учёт регистра.
    Regex(String, bool),
    /// Деньги: число со знаком валюты, как введённое в ячейку «$5» или «RUB5».
    Money(f64, Money),
    /// Число с видом показа, который дала функция: АКЦИЯ показывает изменение процентом, объём — с тысячами.
    Shown(f64, Look),
}

/// Вид показа числа из функции.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    /// «-1,27 %»: два знака после запятой.
    Percent,
    /// «62 214 900»: разделитель тысяч.
    Grouped,
    /// «1,09»: два знака после запятой.
    TwoPlaces,
}

/// Валюта денег: код ISO и знак, как его ввели.
#[derive(Clone, Debug, PartialEq)]
struct Money {
    code: &'static str,
    sign: String,
    /// Число с копейками валюты: так Keynote пишет итог СУММЕСЛИ по диапазону разных валют («12,00 $»).
    fixed: bool,
}

impl Money {
    fn with_cents(self) -> Money {
        Money { fixed: true, ..self }
    }
}

impl Val {
    /// Валюта значения, если это деньги.
    fn money(&self) -> Option<&Money> {
        match self {
            Val::Money(_, m) => Some(m),
            _ => None,
        }
    }

    /// Деньги с копейками валюты; не деньги — как есть.
    fn with_cents(self) -> Val {
        match self {
            Val::Money(n, m) => Val::Money(n, m.with_cents()),
            v => v,
        }
    }

    /// Число, если значение — число или деньги («$5» — 5): так его видят СЧЁТ, СУММЕСЛИ и подобные.
    fn numeric(&self) -> Option<f64> {
        match self {
            Val::Number(n) | Val::Money(n, _) | Val::Shown(n, _) => Some(*n),
            _ => None,
        }
    }
}

/// Итог над аргументами `args`: деньги одной валюты — деньги (СУММ, СРЗНАЧ, МИН, МАКС).
fn money_of(args: &[Arg], v: Res<Val>) -> Res<Val> {
    let money = common_money(args)?;
    Ok(keep_money(v?, money.as_ref()))
}

fn common_money(args: &[Arg]) -> Res<Option<Money>> {
    money_among(flatten(args).into_iter().map(|(v, _)| v))
}

/// Валюта значений, как у Keynote: только деньги одной валюты — она; деньги вместе с простыми
/// числами — не деньги (СУММ(€3; 4) — 7); разные валюты — ошибка (СУММ($5; €3)).
fn money_among(values: impl IntoIterator<Item = Val>) -> Res<Option<Money>> {
    let (mut found, mut plain): (Option<Money>, bool) = (None, false);
    for v in values {
        match v {
            Val::Money(_, m) => match &found {
                Some(f) if f.code != m.code => return Err(MIXED_CURRENCIES),
                Some(_) => {}
                None => found = Some(m),
            },
            Val::Number(_) => plain = true,
            _ => {}
        }
    }
    Ok(found.filter(|_| !plain))
}

/// Сумма, как у Keynote: остаток, малый рядом со слагаемыми, — ноль («0,1+0,2-0,3» — 0),
/// а честное малое число остаётся («1E-14+0» — 0,00000000000001).
pub(super) fn sum_without_residue(terms: impl IntoIterator<Item = f64>) -> f64 {
    let (sum, largest) = terms.into_iter().fold((0.0, 0.0_f64), |(s, m), t| (s + t, m.max(t.abs())));
    if sum.abs() < largest * 1e-15 { 0.0 } else { sum }
}

/// Результат действия над деньгами — деньги той же валюты, как у Keynote («$5» × 2 — «10 $»).
fn keep_money(v: Val, money: Option<&Money>) -> Val {
    match (v, money) {
        (Val::Number(n), Some(m)) => Val::Money(n, m.clone()),
        (v, _) => v,
    }
}

/// Почему значение не получилось: ошибка в формуле (с причиной для подсказки у значка)
/// или цепочка ушла глубже одного захода.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fail {
    Error(&'static str),
    Later,
}
/// Формулу не прочитать: лишний или недостающий знак, скобка, кавычка.
const ERR: Fail = Fail::Error("В формуле синтаксическая ошибка.");
/// Как в Keynote.
const DIV_ZERO: Fail = Fail::Error("Невозможно делить числа на ноль.");
const CIRCULAR: Fail = Fail::Error("Формула ссылается на собственную ячейку.");
const UNKNOWN_FUNCTION: Fail = Fail::Error("Такой функции нет.");
const NOT_NUMBER: Fail = Fail::Error("Нужно число, а в ячейке текст.");
const BROKEN_REF: Fail = Fail::Error("Формула ссылается на удалённую ячейку.");
const NEGATIVE_ROOT: Fail = Fail::Error("Корень из отрицательного числа не извлекается.");
const ARGUMENTS: Fail = Fail::Error("У функции неверное число значений.");
const RANGE_AS_VALUE: Fail = Fail::Error("Здесь нужна одна ячейка, а не диапазон.");
/// Предел шагов для функций, которые идут по одному: дни, периоды, слагаемые ряда.
const MAX_STEPS: f64 = 1e6;
const TOO_BIG: Fail = Fail::Error("Результат слишком большой.");
const NO_NUMBERS: Fail = Fail::Error("Нет чисел для расчёта.");
const TOO_DEEP: Fail = Fail::Error("Формула слишком сложная.");
const NO_TABLE: Fail = Fail::Error("Такой таблицы нет.");
const NOT_DATE: Fail = Fail::Error("Нужна дата.");
const NOT_DURATION: Fail = Fail::Error("Нужна длительность.");
const BAD_VALUE: Fail = Fail::Error("Значение аргумента вне допустимых пределов.");
const NOT_FOUND: Fail = Fail::Error("Искомое значение не найдено.");
const NO_CONVERGENCE: Fail = Fail::Error("Расчёт не сошёлся.");
const SIZES_DIFFER: Fail = Fail::Error("Диапазоны разного размера.");
const MIXED_CURRENCIES: Fail = Fail::Error("Значения в разных валютах.");
const NO_MATCH: Fail = Fail::Error("Ни одно условие не выполнено.");
const ERR_TEXT: &str = match ERR { Fail::Error(why) => why, Fail::Later => "" };

type Res<T> = Result<T, Fail>;

impl Val {
    fn number(&self) -> Res<f64> {
        match self {
            // Бесконечность (например, «1e999» в ячейке) — ошибка сразу, а не вход для циклов.
            Val::Number(n) => if n.is_finite() { Ok(*n) } else { Err(TOO_BIG) },
            Val::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
            Val::Empty => Ok(0.0),
            Val::Text(t) => parse_cell_number(t).ok_or(NOT_NUMBER).and_then(|n| if n.is_finite() { Ok(n) } else { Err(TOO_BIG) }),
            Val::Date(d) => Ok(*d),
            Val::Duration(s) => Ok(*s / dates::DAY),
            Val::Regex(..) => Err(NOT_NUMBER),
            Val::Money(n, _) | Val::Shown(n, _) => if n.is_finite() { Ok(*n) } else { Err(TOO_BIG) },
        }
    }

    fn text(&self) -> String {
        match self {
            Val::Number(n) => crate::locale::without_document(|| format_cell_number(*n, None, false)),
            Val::Text(t) => t.clone(),
            Val::Bool(b) => (if *b { "ИСТИНА" } else { "ЛОЖЬ" }).to_string(),
            Val::Empty => String::new(),
            Val::Date(d) => dates::format_date(*d),
            Val::Duration(s) => dates::format_duration(*s),
            Val::Regex(p, _) => p.clone(),
            Val::Money(n, m) => {
                let digits = m.fixed.then(|| crate::locale::currency_digits(m.code));
                crate::locale::current_currency_signs().write(&crate::locale::without_document(|| format_cell_number(*n, digits, false)), &m.sign)
            }
            Val::Shown(n, Look::Percent) => format!("{}\u{a0}%", crate::locale::without_document(|| format_cell_number(n * 100.0, Some(2), false))),
            // Разряды — по региону документа, как у Keynote («62.214.900» в «русский, Индонезия»).
            Val::Shown(n, Look::TwoPlaces) => crate::locale::without_document(|| format_cell_number(*n, Some(2), false)),
            Val::Shown(n, Look::Grouped) => format_cell_number(*n, None, true),
        }
    }

    fn truthy(&self) -> Res<bool> {
        match self {
            Val::Bool(b) => Ok(*b),
            v => Ok(v.number()? != 0.0),
        }
    }
}

/// Значение из текста ячейки без формулы: число, если читается числом.
fn literal(raw: &str) -> Val {
    if raw.trim().is_empty() {
        Val::Empty
    } else if let Some(n) = parse_cell_number(raw) {
        // «25%» в ячейке — это 0,25.
        Val::Number(if raw.trim_end().ends_with('%') { n / 100.0 } else { n })
    } else if let Some(m) = crate::currency_signs::money(raw) {
        Val::Money(m.value, Money { code: m.code, sign: m.sign, fixed: false })
    } else if let Some(d) = dates::parse_date(raw) {
        Val::Date(d)
    } else if let Some(s) = dates::parse_duration(raw) {
        Val::Duration(s)
    } else {
        Val::Text(raw.to_string())
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    /// Клетка (строка, столбец); у ссылки «Имя::B1» — номер той таблицы.
    Ref(Option<usize>, usize, usize),
    Name(String),
    Op(&'static str),
    Open,
    Close,
    Sep,
    Colon,
}

/// Номер столбца по буквам: A — 0, Z — 25, AA — 26.
fn column_index(letters: &str) -> usize {
    letters.chars().fold(0, |n, c| n * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1)) - 1
}

/// Имя таблицы с «::» в начале `s[i..]`: номер таблицы и длина вместе с «::».
/// Длинное имя — первым: «Таблица 12» не спутать с «Таблица 1».
pub(super) fn table_prefix(s: &[char], i: usize, names: &[String]) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    for (k, name) in names.iter().enumerate() {
        let n: Vec<char> = name.chars().collect();
        let end = i + n.len();
        let fits = !n.is_empty()
            && s.len() >= end + 2
            && s[end] == ':'
            && s[end + 1] == ':'
            && s[i..end].iter().zip(&n).all(|(a, b)| a.to_lowercase().eq(b.to_lowercase()));
        if fits && best.is_none_or(|(_, len)| n.len() + 2 > len) {
            best = Some((k, n.len() + 2));
        }
    }
    best
}

fn lex(src: &str, names: &[String]) -> Res<Vec<Tok>> {
    let s: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    // Номер таблицы из «Имя::» перед ссылкой.
    let mut table: Option<usize> = None;
    while i < s.len() {
        let c = s[i];
        if let Some((k, len)) = table_prefix(&s, i, names) {
            table = Some(k);
            i += len;
            continue;
        }
        // После «Имя::» — только ссылка.
        if table.is_some() && !(c.is_ascii_alphabetic() || c == '$') {
            return Err(ERR);
        }
        match c {
            ' ' | '\u{a0}' | '\t' | '\n' => i += 1,
            '0'..='9' | '.' => {
                let start = i;
                while i < s.len() && s[i].is_ascii_digit() {
                    i += 1;
                }
                // Запятая — дробная часть, только если за ней цифра.
                if i + 1 < s.len() && (s[i] == '.' || s[i] == ',') && s[i + 1].is_ascii_digit() {
                    i += 1;
                    while i < s.len() && s[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                // Порядок, как у Keynote: «1E-14», «1,6E-19», «1E+20».
                if i < s.len() && matches!(s[i], 'E' | 'e') {
                    let sign = usize::from(s.get(i + 1).is_some_and(|c| matches!(c, '+' | '-')));
                    if s.get(i + 1 + sign).is_some_and(|c| c.is_ascii_digit()) {
                        i += 1 + sign;
                        while i < s.len() && s[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                }
                let text: String = s[start..i].iter().collect::<String>().replace(',', ".");
                out.push(Tok::Num(text.parse().map_err(|_| ERR)?));
            }
            '"' | '«' => {
                let close = if c == '"' { '"' } else { '»' };
                let start = i + 1;
                i = start;
                while i < s.len() && s[i] != close {
                    i += 1;
                }
                if i == s.len() {
                    return Err(ERR);
                }
                out.push(Tok::Str(s[start..i].iter().collect()));
                i += 1;
            }
            '(' => (out.push(Tok::Open), i += 1).1,
            ')' => (out.push(Tok::Close), i += 1).1,
            ';' | ',' => (out.push(Tok::Sep), i += 1).1,
            ':' if s.get(i + 1) == Some(&':') => return Err(NO_TABLE),
            ':' => (out.push(Tok::Colon), i += 1).1,
            '<' | '>' => {
                let two: String = s[i..(i + 2).min(s.len())].iter().collect();
                let op = match two.as_str() {
                    "<=" => "<=",
                    ">=" => ">=",
                    "<>" => "<>",
                    _ => "",
                };
                if op.is_empty() {
                    out.push(Tok::Op(if c == '<' { "<" } else { ">" }));
                    i += 1;
                } else {
                    out.push(Tok::Op(op));
                    i += 2;
                }
            }
            '≤' => (out.push(Tok::Op("<=")), i += 1).1,
            '≥' => (out.push(Tok::Op(">=")), i += 1).1,
            '≠' => (out.push(Tok::Op("<>")), i += 1).1,
            '=' => (out.push(Tok::Op("=")), i += 1).1,
            '+' => (out.push(Tok::Op("+")), i += 1).1,
            '-' | '−' => (out.push(Tok::Op("-")), i += 1).1,
            '*' | '×' => (out.push(Tok::Op("*")), i += 1).1,
            '/' | '÷' => (out.push(Tok::Op("/")), i += 1).1,
            '^' => (out.push(Tok::Op("^")), i += 1).1,
            '&' => (out.push(Tok::Op("&")), i += 1).1,
            '%' => (out.push(Tok::Op("%")), i += 1).1,
            '$' => i += 1,
            c if c.is_alphabetic() || c == '_' => {
                let start = i;
                while i < s.len() && (s[i].is_alphanumeric() || s[i] == '_' || s[i] == '.' || s[i] == '$') {
                    i += 1;
                }
                let mut word: String = s[start..i].iter().filter(|c| **c != '$').collect();
                // «ПРОСТОЙ ТЕКСТ(» — имя функции с пробелом.
                if word.to_uppercase() == "ПРОСТОЙ" {
                    let mut j = i;
                    while j < s.len() && s[j] == ' ' {
                        j += 1;
                    }
                    let next: String = s[j..].iter().take(6).collect();
                    if j > i && next.to_uppercase() == "ТЕКСТ(" {
                        word = "ПРОСТОЙ ТЕКСТ".into();
                        i = j + 5;
                    }
                }
                let letters: String = word.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
                let digits = &word[letters.len()..];
                let call_follows = s.get(i) == Some(&'(');
                let is_ref = !call_follows && !letters.is_empty() && letters.len() <= 3 && !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit());
                let row: usize = if is_ref { digits.parse().unwrap_or(0) } else { 0 };
                if is_ref && row > 0 {
                    out.push(Tok::Ref(table.take(), row - 1, column_index(&letters)));
                } else if table.is_some() {
                    return Err(ERR);
                } else {
                    out.push(Tok::Name(word.to_uppercase()));
                }
            }
            '#' if s[i..].starts_with(&['#', 'R', 'E', 'F', '!']) => return Err(BROKEN_REF),
            _ => return Err(ERR),
        }
    }
    Ok(out)
}

/// Аргумент функции: одно значение, значения диапазона по строкам (с числом столбцов)
/// или ошибка — её получают только ЕСЛИОШИБКА и ЕОШИБКА.
#[derive(Clone)]
enum Arg {
    One(Val),
    Range(Vec<Val>, usize),
    Failed(Fail),
}

impl Arg {
    fn one(&self) -> Res<Val> {
        match self {
            Arg::One(v) => Ok(v.clone()),
            Arg::Range(vs, _) if vs.len() == 1 => Ok(vs[0].clone()),
            Arg::Range(..) => Err(RANGE_AS_VALUE),
            Arg::Failed(f) => Err(*f),
        }
    }

    /// Значения по строкам и число столбцов; одно значение — таблица 1×1.
    fn grid(&self) -> (Vec<Val>, usize) {
        match self {
            Arg::One(v) => (vec![v.clone()], 1),
            Arg::Range(vs, cols) => (vs.clone(), *cols),
            Arg::Failed(_) => (Vec::new(), 0),
        }
    }

    /// Все значения подряд.
    fn values(&self) -> Vec<Val> {
        self.grid().0
    }
}

/// Клетка: (таблица, строка, столбец).
type Key = (usize, usize, usize);

struct Eval<'a> {
    /// Сетки таблиц слайда; ссылка без имени — на таблицу самой формулы.
    grids: &'a [Vec<Vec<String>>],
    /// Имена тех же таблиц для «Имя::B1»; пустое — таблица без имени.
    names: &'a [String],
    /// Строк и столбцов заголовков у тех же таблиц — для ИМЯССЫЛКИ.
    heads: Vec<(usize, usize)>,
    /// Где стоят таблицы («Слайд 1») — для ИМЯССЫЛКИ с подробностью 2.
    place: String,
    done: HashMap<Key, Res<Val>>,
    busy: HashSet<Key>,
    /// Вложенность разбора за текущий заход.
    level: usize,
    /// Клетка, до которой текущий заход не дотянулся.
    later: Option<Key>,
    /// Клетки с форматом «Валюта»: введённые в них деньги — с копейками («$5» × 2 — «10,00 $»).
    cents: HashSet<Key>,
}

impl<'a> Eval<'a> {
    fn new(grids: &'a [Vec<Vec<String>>], names: &'a [String]) -> Self {
        Eval { grids, names, heads: Vec::new(), place: String::new(), done: HashMap::new(), busy: HashSet::new(), level: 0, later: None, cents: HashSet::new() }
    }

    /// Значение клетки: цепочки длиннее одного захода досчитываются с конца, заход за заходом.
    fn value(&mut self, key: Key) -> Res<Val> {
        let mut path = vec![key];
        while let Some(&key) = path.last() {
            match self.cell(key) {
                Err(Fail::Later) => {
                    let Some(next) = self.later.take() else { return Err(ERR) };
                    // Клетка уже ждёт в цепочке — значит, круг.
                    if path.contains(&next) {
                        self.done.insert(next, Err(CIRCULAR));
                    } else {
                        path.push(next);
                    }
                }
                v => {
                    path.pop();
                    if path.is_empty() {
                        return v;
                    }
                }
            }
        }
        Err(ERR)
    }

    fn cell(&mut self, key: Key) -> Res<Val> {
        if let Some(v) = self.done.get(&key) {
            return v.clone();
        }
        let (t, r, c) = key;
        let Some(raw) = self.grids.get(t).and_then(|g| g.get(r)).and_then(|row| row.get(c)) else { return Ok(Val::Empty) };
        let Some(src) = raw.strip_prefix('=') else {
            let v = literal(raw);
            return Ok(if self.cents.contains(&key) { v.with_cents() } else { v });
        };
        if self.busy.contains(&key) {
            return Err(CIRCULAR);
        }
        if self.busy.len() >= STEP || self.level >= MAX_LEVEL {
            self.later = Some(key);
            return Err(Fail::Later);
        }
        self.busy.insert(key);
        let v = lex(src, self.names).and_then(|toks| {
            let mut p = Parser { toks: &toks, at: 0, depth: 0, table: t, here: (r, c), draws: 0, eval: self };
            let v = p.expr()?;
            if p.at == toks.len() { Ok(v) } else { Err(ERR) }
        });
        self.busy.remove(&key);
        if v != Err(Fail::Later) {
            self.done.insert(key, v.clone());
        }
        v
    }
}

struct Parser<'t, 'e, 'g> {
    toks: &'t [Tok],
    at: usize,
    /// Вложенность в этой формуле.
    depth: usize,
    /// Таблица, в которой стоит формула: ссылки без имени — в неё.
    table: usize,
    /// Клетка формулы (строка, столбец) — для СТРОКА() и СТОЛБЕЦ() без ссылки.
    here: (usize, usize),
    /// Сколько случайных чисел формула уже взяла: у каждого СЛЧИС в ней своё.
    draws: u64,
    eval: &'e mut Eval<'g>,
}

impl Parser<'_, '_, '_> {
    /// Шаг вглубь (скобки, знак, степень, аргумент функции) с пределом вложенности.
    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        if self.depth >= MAX_NESTING {
            return Err(TOO_DEEP);
        }
        self.depth += 1;
        self.eval.level += 1;
        let v = f(self);
        self.depth -= 1;
        self.eval.level -= 1;
        v
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }

    fn op(&mut self, ops: &[&str]) -> Option<&'static str> {
        match self.peek() {
            Some(Tok::Op(o)) if ops.contains(o) => {
                let o = *o;
                self.at += 1;
                Some(o)
            }
            _ => None,
        }
    }

    fn expr(&mut self) -> Res<Val> {
        let mut a = self.concat()?;
        while let Some(o) = self.op(&["=", "<>", "<", ">", "<=", ">="]) {
            let b = self.concat()?;
            // Оба читаются числами — сравнение чисел, иначе текста без учёта регистра.
            let ord = match (a.number(), b.number()) {
                (Ok(x), Ok(y)) => x.partial_cmp(&y).ok_or(ERR)?,
                _ => a.text().to_lowercase().cmp(&b.text().to_lowercase()),
            };
            use std::cmp::Ordering::*;
            a = Val::Bool(match o {
                "=" => ord == Equal,
                "<>" => ord != Equal,
                "<" => ord == Less,
                ">" => ord == Greater,
                "<=" => ord != Greater,
                _ => ord != Less,
            });
        }
        Ok(a)
    }

    fn concat(&mut self) -> Res<Val> {
        let mut a = self.add()?;
        while self.op(&["&"]).is_some() {
            let b = self.add()?;
            a = Val::Text(a.text() + &b.text());
        }
        Ok(a)
    }

    fn add(&mut self) -> Res<Val> {
        let mut a = self.mul()?;
        while let Some(o) = self.op(&["+", "-"]) {
            let b = self.mul()?;
            // Как у Keynote: «$5» + «$7» — деньги, «$5» − 4 — число 1, «$5» + «€3» — ошибка.
            let money = match (a.money(), b.money()) {
                (Some(x), Some(y)) if x.code != y.code => return Err(MIXED_CURRENCIES),
                (Some(m), _) if !matches!(b, Val::Number(_)) => Some(m.clone()),
                (_, Some(m)) if !matches!(a, Val::Number(_)) => Some(m.clone()),
                _ => None,
            };
            a = keep_money(dates::add(a, b, o == "-")?, money.as_ref());
        }
        Ok(a)
    }

    fn mul(&mut self) -> Res<Val> {
        let mut a = self.pow()?;
        while let Some(o) = self.op(&["*", "/"]) {
            let b = self.pow()?;
            // Деньги на число — деньги; деньги на деньги (доля) — число.
            let money = match (a.money(), b.money()) {
                (Some(m), None) => Some(m.clone()),
                (None, Some(m)) if o == "*" => Some(m.clone()),
                _ => None,
            };
            a = keep_money(dates::mul(a, b, o == "/")?, money.as_ref());
        }
        Ok(a)
    }

    fn pow(&mut self) -> Res<Val> {
        let a = self.unary()?;
        if self.op(&["^"]).is_some() {
            let v = a.number()?.powf(self.nested(Self::pow)?.number()?);
            return if v.is_finite() { Ok(Val::Number(v)) } else { Err(TOO_BIG) };
        }
        Ok(a)
    }

    fn unary(&mut self) -> Res<Val> {
        match self.op(&["-", "+"]) {
            Some(o) => {
                let v = self.nested(Self::unary)?;
                let k = if o == "-" { -1.0 } else { 1.0 };
                Ok(keep_money(Val::Number(k * v.number()?), v.money()))
            }
            None => {
                let v = self.primary()?.one()?;
                if self.op(&["%"]).is_some() {
                    return Ok(Val::Number(v.number()? / 100.0));
                }
                Ok(v)
            }
        }
    }

    fn primary(&mut self) -> Res<Arg> {
        let tok = self.peek().cloned().ok_or(ERR)?;
        self.at += 1;
        match tok {
            Tok::Num(n) => Ok(Arg::One(Val::Number(n))),
            Tok::Str(s) => Ok(Arg::One(Val::Text(s))),
            Tok::Ref(table, r, c) => {
                let t = table.unwrap_or(self.table);
                if self.peek() == Some(&Tok::Colon) {
                    self.at += 1;
                    // Второй край — в той же таблице: «Цены::A1:B3».
                    let Some(Tok::Ref(None, r2, c2)) = self.peek().cloned() else { return Err(ERR) };
                    self.at += 1;
                    return self.range(t, (r.min(r2), c.min(c2)), (r.max(r2), c.max(c2)));
                }
                Ok(Arg::One(self.eval.cell((t, r, c))?))
            }
            Tok::Open => {
                let v = self.nested(Self::expr)?;
                (self.peek() == Some(&Tok::Close)).then_some(()).ok_or(ERR)?;
                self.at += 1;
                Ok(Arg::One(v))
            }
            Tok::Name(name) => {
                if self.peek() != Some(&Tok::Open) {
                    return match name.as_str() {
                        "TRUE" | "ИСТИНА" => Ok(Arg::One(Val::Bool(true))),
                        "FALSE" | "ЛОЖЬ" => Ok(Arg::One(Val::Bool(false))),
                        _ => Err(ERR),
                    };
                }
                self.at += 1;
                if let Some(v) = self.position_of(&name) {
                    return v.map(Arg::One);
                }
                if matches!(name.as_str(), "OFFSET" | "СМЕЩ") {
                    return self.offset();
                }
                if let Some(v) = self.by_reference(&name) {
                    return v;
                }
                // ЕСЛИОШИБКА и ЕОШИБКА получают ошибку аргумента как значение.
                let catching = matches!(name.as_str(), "IFERROR" | "ЕСЛИОШИБКА" | "ISERROR" | "ЕОШИБКА");
                let mut args = Vec::new();
                if self.peek() != Some(&Tok::Close) {
                    loop {
                        let start = self.at;
                        match self.nested(Self::arg) {
                            Ok(a) => args.push(a),
                            Err(f @ Fail::Error(_)) if catching && f != ERR => {
                                self.at = start;
                                self.skip_arg();
                                args.push(Arg::Failed(f));
                            }
                            Err(f) => return Err(f),
                        }
                        match self.peek() {
                            Some(Tok::Sep) => self.at += 1,
                            Some(Tok::Close) => break,
                            _ => return Err(ERR),
                        }
                    }
                }
                self.at += 1;
                if let Some(v) = self.of_the_moment(&name, &args) {
                    return v.map(Arg::One);
                }
                match name.as_str() {
                    "INDIRECT" | "ДВССЫЛ" => return self.indirect(&args),
                    "TRANSPOSE" | "ТРАНСП" => return transpose(&args),
                    "LINEST" | "ЛИНЕЙН" => return arrays::linest(&args),
                    "FREQUENCY" | "ЧАСТОТА" => return arrays::frequency(&args),
                    _ => {}
                }
                call(&name, &args).map(Arg::One)
            }
            _ => Err(ERR),
        }
    }

    /// Пропускает аргумент до «;» или «)» своего уровня.
    fn skip_arg(&mut self) {
        let mut depth = 0;
        while let Some(t) = self.peek() {
            match t {
                Tok::Open => depth += 1,
                Tok::Close if depth == 0 => return,
                Tok::Close => depth -= 1,
                Tok::Sep if depth == 0 => return,
                _ => {}
            }
            self.at += 1;
        }
    }

    /// СТРОКА, СТОЛБЕЦ и ТЕКСТФОРМУЛЫ смотрят на место ячейки, а не на её значение.
    /// Курсор — сразу после «(»; `None` — это другая функция.
    fn position_of(&mut self, name: &str) -> Option<Res<Val>> {
        let what = match name {
            "ROW" | "СТРОКА" => 0,
            "COLUMN" | "СТОЛБЕЦ" => 1,
            "FORMULATEXT" | "ТЕКСТФОРМУЛЫ" => 2,
            _ => return None,
        };
        let (t, r, c) = match self.peek().cloned() {
            Some(Tok::Close) if what < 2 => (self.table, self.here.0, self.here.1),
            Some(Tok::Ref(table, r, c)) => {
                self.at += 1;
                // Диапазон: берётся его первая ячейка.
                if self.peek() == Some(&Tok::Colon) {
                    self.at += 2;
                }
                (table.unwrap_or(self.table), r, c)
            }
            _ => return Some(Err(ERR)),
        };
        if self.peek() != Some(&Tok::Close) {
            return Some(Err(ERR));
        }
        self.at += 1;
        Some(Ok(match what {
            0 => Val::Number(r as f64 + 1.0),
            1 => Val::Number(c as f64 + 1.0),
            _ => match self.eval.grids.get(t).and_then(|g| g.get(r)).and_then(|row| row.get(c)) {
                Some(raw) if raw.starts_with('=') => Val::Text(raw.clone()),
                _ => return Some(Err(NOT_FOUND)),
            },
        }))
    }

    /// СЕГОДНЯ, ТДАТА, СЛЧИС и СЛУЧМЕЖДУ — по мигу открытия документа; случайное число
    /// зависит от зерна, ячейки и номера СЛЧИС в формуле. `None` — это другая функция.
    fn of_the_moment(&mut self, name: &str, args: &[Arg]) -> Option<Res<Val>> {
        let m = moment::moment();
        let mut draw = || {
            let place = self.eval.names.get(self.table).map_or(0, |n| n.chars().fold(0xcbf2_9ce4_8422_2325u64, |h, c| (h ^ c as u64).wrapping_mul(0x100_0000_01b3)));
            let bits = moment::mix(m.seed ^ moment::mix(place ^ moment::mix(((self.here.0 as u64) << 32 | self.here.1 as u64) ^ moment::mix(self.draws))));
            self.draws += 1;
            (bits >> 11) as f64 / (1u64 << 53) as f64
        };
        Some(match name {
            "TODAY" | "СЕГОДНЯ" => fixed(args, 0).map(|_| Val::Date(m.now.floor())),
            "NOW" | "ТДАТА" => fixed(args, 0).map(|_| Val::Date(m.now)),
            "RAND" | "СЛЧИС" => fixed(args, 0).map(|_| Val::Number(draw())),
            "RANDBETWEEN" | "СЛУЧМЕЖДУ" => fixed(args, 2).and_then(|a| {
                let (lo, hi) = (a[0].number()?.ceil(), a[1].number()?.floor());
                if lo > hi {
                    return Err(BAD_VALUE);
                }
                Ok(Val::Number(lo + (draw() * (hi - lo + 1.0)).floor()))
            }),
            _ => return None,
        })
    }

    /// Клетки таблицы `t` от угла `from` до `to` по строкам. Клетки за таблицей пустые:
    /// диапазон обрезается по её размеру.
    fn range(&mut self, t: usize, from: (usize, usize), to: (usize, usize)) -> Res<Arg> {
        let grid = &self.eval.grids[t];
        let rows = grid.len();
        let cols = grid.first().map_or(0, Vec::len);
        let mut vs = Vec::new();
        let col_span = from.1..=to.1.min(cols.saturating_sub(1));
        for rr in from.0..=to.0.min(rows.saturating_sub(1)) {
            for cc in col_span.clone() {
                vs.push(self.eval.cell((t, rr, cc))?);
            }
        }
        Ok(Arg::Range(vs, col_span.count()))
    }

    /// Ссылка «A1» или «A1:B3» (с таблицей или без) с места курсора: таблица и два угла.
    fn reference(&mut self) -> Option<(usize, (usize, usize), (usize, usize))> {
        let Some(Tok::Ref(table, r, c)) = self.peek().cloned() else { return None };
        self.at += 1;
        let t = table.unwrap_or(self.table);
        if self.peek() != Some(&Tok::Colon) {
            return Some((t, (r, c), (r, c)));
        }
        let Some(Tok::Ref(None, r2, c2)) = self.toks.get(self.at + 1).cloned() else { return None };
        self.at += 2;
        Some((t, (r.min(r2), c.min(c2)), (r.max(r2), c.max(c2))))
    }

    /// СМЕЩ(ссылка; строки; столбцы; [высота]; [ширина]) — диапазон, сдвинутый от ссылки.
    /// Курсор — сразу после «(»; сдвиг за край таблицы — ошибка.
    fn offset(&mut self) -> Res<Arg> {
        let (t, from, to) = self.reference().ok_or(BROKEN_REF)?;
        let mut a = Vec::new();
        while self.peek() == Some(&Tok::Sep) {
            self.at += 1;
            a.push(self.nested(Self::expr)?.number()?.trunc());
        }
        (self.peek() == Some(&Tok::Close)).then_some(()).ok_or(ERR)?;
        self.at += 1;
        if !(2..=4).contains(&a.len()) {
            return Err(ARGUMENTS);
        }
        let height = a.get(2).copied().unwrap_or((to.0 - from.0 + 1) as f64);
        let width = a.get(3).copied().unwrap_or((to.1 - from.1 + 1) as f64);
        let (r, c) = (from.0 as f64 + a[0], from.1 as f64 + a[1]);
        let grid = &self.eval.grids[t];
        let (rows, cols) = (grid.len() as f64, grid.first().map_or(0, Vec::len) as f64);
        if r < 0.0 || c < 0.0 || height < 1.0 || width < 1.0 || r + height > rows || c + width > cols {
            return Err(BROKEN_REF);
        }
        let (r, c) = (r as usize, c as usize);
        self.range(t, (r, c), (r + height as usize - 1, c + width as usize - 1))
    }

    /// ДВССЫЛ(текст; [вид A1]) — ячейка или диапазон по тексту ссылки, в том числе
    /// на другую таблицу слайда: «Цены::B1».
    fn indirect(&mut self, args: &[Arg]) -> Res<Arg> {
        let a = between(args, 1, 2)?;
        if !a.get(1).map_or(Ok(true), Val::truthy)? {
            return Err(BAD_VALUE);
        }
        let toks = lex(a[0].text().trim(), self.eval.names).map_err(|_| BROKEN_REF)?;
        let mut p = Parser { toks: &toks, at: 0, depth: self.depth, table: self.table, here: self.here, draws: 0, eval: &mut *self.eval };
        let (t, from, to) = p.reference().ok_or(BROKEN_REF)?;
        if p.at != toks.len() {
            return Err(BROKEN_REF);
        }
        p.range(t, from, to)
    }

    /// Аргумент функции: диапазон целиком, функция, дающая диапазон, или выражение.
    fn arg(&mut self) -> Res<Arg> {
        let range = matches!((self.toks.get(self.at), self.toks.get(self.at + 1), self.toks.get(self.at + 3)), (Some(Tok::Ref(..)), Some(Tok::Colon), next) if matches!(next, None | Some(Tok::Sep) | Some(Tok::Close)));
        if range || self.whole_call() {
            return self.primary();
        }
        Ok(Arg::One(self.expr()?))
    }

    /// С курсора — вызов функции, после которого аргумент кончается: его итог
    /// (и диапазон тоже) идёт в аргумент как есть.
    fn whole_call(&self) -> bool {
        if !matches!((self.toks.get(self.at), self.toks.get(self.at + 1)), (Some(Tok::Name(_)), Some(Tok::Open))) {
            return false;
        }
        let mut depth = 0;
        for (i, t) in self.toks.iter().enumerate().skip(self.at + 1) {
            match t {
                Tok::Open => depth += 1,
                Tok::Close => {
                    depth -= 1;
                    if depth == 0 {
                        return matches!(self.toks.get(i + 1), None | Some(Tok::Sep) | Some(Tok::Close));
                    }
                }
                _ => {}
            }
        }
        false
    }
}

/// ТРАНСП(диапазон) — строки становятся столбцами.
fn transpose(args: &[Arg]) -> Res<Arg> {
    if args.len() != 1 {
        return Err(ARGUMENTS);
    }
    if let Arg::Failed(f) = &args[0] {
        return Err(*f);
    }
    let (vs, cols) = args[0].grid();
    let cols = cols.max(1);
    let rows = vs.len().div_ceil(cols);
    let out = (0..cols).flat_map(|c| (0..rows).map(move |r| (r, c))).map(|(r, c)| vs.get(r * cols + c).cloned().unwrap_or(Val::Empty)).collect();
    Ok(Arg::Range(out, rows))
}

/// Все значения аргументов подряд; `true` — значение из диапазона (текст и пустые там
/// пропускаются, как в Keynote).
fn flatten(args: &[Arg]) -> Vec<(Val, bool)> {
    args.iter()
        .flat_map(|a| match a {
            Arg::One(v) => vec![(v.clone(), false)],
            Arg::Range(vs, _) => vs.iter().map(|v| (v.clone(), true)).collect(),
            Arg::Failed(_) => Vec::new(),
        })
        .collect()
}

/// Числа аргументов: из диапазонов — только числа, прямые аргументы обязаны быть числами.
fn numbers(args: &[Arg]) -> Res<Vec<f64>> {
    let mut out = Vec::new();
    for (v, from_range) in flatten(args) {
        match (&v, from_range) {
            (Val::Number(n), _) => out.push(*n),
            (Val::Text(_) | Val::Empty | Val::Bool(_), true) => {}
            _ => out.push(v.number()?),
        }
    }
    Ok(out)
}

/// Конечное число — значение, иначе «слишком большой».
fn n(v: f64) -> Res<Val> {
    if v.is_finite() { Ok(Val::Number(v)) } else { Err(TOO_BIG) }
}

/// Ровно `count` одиночных аргументов.
fn fixed(args: &[Arg], count: usize) -> Res<Vec<Val>> {
    between(args, count, count)
}

/// От `min` до `max` одиночных аргументов.
fn between(args: &[Arg], min: usize, max: usize) -> Res<Vec<Val>> {
    if !(min..=max).contains(&args.len()) {
        return Err(ARGUMENTS);
    }
    args.iter().map(Arg::one).collect()
}

/// Число из необязательного аргумента `i` или `default`.
fn opt_number(a: &[Val], i: usize, default: f64) -> Res<f64> {
    a.get(i).map_or(Ok(default), Val::number)
}

/// Функция по имени: каждый раздел знает свои, неизвестное имя — ошибка.
fn call(name: &str, args: &[Arg]) -> Res<Val> {
    if !matches!(name, "IFERROR" | "ЕСЛИОШИБКА" | "ISERROR" | "ЕОШИБКА") {
        if let Some(Arg::Failed(f)) = args.iter().find(|a| matches!(a, Arg::Failed(_))) {
            return Err(*f);
        }
    }
    let sections: [fn(&str, &[Arg]) -> Res<Val>; 12] =
        [numbers::call, stats::call, distributions::call, logic::call, text::call, dates::call, trig::call, engineering::call, finance::call, bonds::call, units::call, lookup::call];
    for section in sections {
        match section(name, args) {
            Err(f) if f == UNKNOWN_FUNCTION => continue,
            v => return v,
        }
    }
    Err(UNKNOWN_FUNCTION)
}

/// Тексты клеток сетки: у начала ячейки — её текст, закрытые объединением — пусто.
fn currency_cells(tables: &[&TableObject]) -> HashSet<Key> {
    let mut cells = HashSet::new();
    for (n, t) in tables.iter().enumerate() {
        let currency = |c: &super::TableCell| matches!(c.format, Some(super::CellFormat::Currency { .. }));
        if !t.rows.iter().any(|row| row.cells.iter().any(currency)) {
            continue;
        }
        for p in t.layout().places {
            if let Some(cell) = t.rows.get(p.r).and_then(|row| row.cells.get(p.index)) {
                if currency(cell) {
                    cells.insert((n, p.r, p.c));
                }
            }
        }
    }
    cells
}

fn raw_grid(t: &TableObject) -> Vec<Vec<String>> {
    let cols = t.columns.len();
    let mut grid = vec![vec![String::new(); cols]; t.rows.len()];
    for p in t.layout().places {
        if let Some(cell) = t.rows.get(p.r).and_then(|row| row.cells.get(p.index)) {
            if let Some(slot) = grid.get_mut(p.r).and_then(|row| row.get_mut(p.c)) {
                *slot = cell.raw_text();
            }
        }
    }
    grid
}

/// Результаты всех формул таблицы `tables[0]`, посчитанные за один проход: `[строка][столбец]`,
/// у клеток без формулы — `None`; не посчиталась — `Err(причина)`. Остальные таблицы —
/// другие таблицы слайда, `names` — их имена для «Имя::B1» (у первой — её собственное).
pub(super) fn formula_values(tables: &[&TableObject], names: &[String]) -> Vec<Vec<Option<Result<String, &'static str>>>> {
    // Без формул нечего считать: другие таблицы, раскладка и форматы не нужны.
    let own = raw_grid(tables[0]);
    if !own.iter().flatten().any(|raw| raw.starts_with('=')) {
        return vec![vec![None; tables[0].columns.len()]; own.len()];
    }
    let grids: Vec<Vec<Vec<String>>> = std::iter::once(own).chain(tables[1..].iter().map(|t| raw_grid(t))).collect();
    let mut eval = Eval::new(&grids, names);
    eval.heads = tables.iter().map(|t| (t.header_rows as usize, t.header_columns as usize)).collect();
    eval.cents = currency_cells(tables);
    let grid = &grids[0];
    let mut out = vec![vec![None; tables[0].columns.len()]; grid.len()];
    for (r, row) in grid.iter().enumerate() {
        for (c, raw) in row.iter().enumerate() {
            if raw.starts_with('=') {
                out[r][c] = Some(match eval.value((0, r, c)) {
                    Ok(v) => Ok(v.text()),
                    Err(Fail::Error(why)) => Err(why),
                    Err(Fail::Later) => Err(ERR_TEXT),
                });
            }
        }
    }
    out
}
