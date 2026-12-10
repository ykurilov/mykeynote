//! «Язык и регион» документа, как в Keynote («Файл › Дополнения › Язык и регион…»): по ним
//! числа, даты и время в таблицах и диаграммах и порядок сортировки текста. Не задано —
//! язык системы. Русский язык показывается по своим правилам (замерены по Keynote), остальные
//! языки — по данным Unicode (CLDR) через ICU4X.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::RwLock;

use icu_datetime::fieldsets::{T, YMD, YMDE};
use icu_datetime::input::{Date, DateTime, Time};
use icu_datetime::options::YearStyle;
use icu_datetime::DateTimeFormatter;
use icu_decimal::input::Decimal;
use icu_decimal::options::GroupingStrategy;
use icu_decimal::DecimalFormatter;
use icu_locale_core::Locale;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::locale_formats as F;
use crate::{DateStyle, TimeStyle};

/// Язык и регион презентации. `language` нет — язык и регион системы (регион тогда не
/// учитывается, как в Keynote, где выбор региона при «Системе» недоступен).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DocumentLocale {
    /// Язык по BCP 47: «en», «zh-Hans», «nb».
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub language: Option<String>,
    /// Регион, двухбуквенный код страны: «US», «DE».
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub region: Option<String>,
}

impl DocumentLocale {
    /// Язык системы.
    pub fn is_system(&self) -> bool {
        self.language.is_none()
    }

    /// Ярлык языка для ICU: «en-US»; «Система» — язык и регион компьютера.
    pub fn tag(&self) -> String {
        match &self.language {
            None => system_tag(),
            Some(l) => match &self.region {
                Some(r) => format!("{l}-{r}"),
                None => l.clone(),
            },
        }
    }

    /// `f` показывает числа и даты по языку и региону этого документа (только в этом потоке).
    pub fn run<R>(&self, f: impl FnOnce() -> R) -> R {
        let rules = rules_for(&self.tag());
        let currency = document_currency(self);
        let signs = crate::currency_signs::signs_for(&self.sign_language(), &currency_region(self));
        let _restore = Restore(CURRENT.with(|c| c.replace(Some(rules))), CURRENCY.with(|c| c.replace(Some(currency))), SIGNS.with(|c| c.replace(Some(signs))));
        f()
    }

    /// Язык для знаков валют: «zh-Hans», «ru»; «Система» — язык компьютера.
    fn sign_language(&self) -> String {
        if let Some(l) = &self.language {
            return l.clone();
        }
        let tag = system_tag();
        let mut parts = tag.split(['-', '_']);
        let language = parts.next().unwrap_or("ru").to_string();
        match parts.next() {
            Some(script) if script.len() == 4 => format!("{language}-{script}"),
            _ => language,
        }
    }
}

/// Знаки валют документа, в котором идёт показ (язык и регион); вне документа — русский, Россия.
pub(crate) fn current_currency_signs() -> Rc<crate::currency_signs::CurrencySigns> {
    SIGNS.with(|c| c.borrow().clone()).unwrap_or_else(|| crate::currency_signs::signs_for("ru", "RU"))
}

/// Валюта региона документа: знак, код ISO и знаков после запятой.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Currency {
    pub symbol: &'static str,
    pub code: &'static str,
    pub digits: u8,
}

/// Рубль: валюта, когда регион неизвестен (русский по умолчанию).
const RUBLE: Currency = Currency { symbol: "₽", code: "RUB", digits: 2 };

/// Валюта по региону документа, как у Keynote: «Система» — регион компьютера; язык без
/// региона — регион компьютера, если он есть в листе, иначе главный регион языка.
/// Регион без своей валюты — рубль.
pub fn document_currency(locale: &DocumentLocale) -> Currency {
    region_currency_info(&currency_region(locale)).unwrap_or(RUBLE)
}

/// Валюта документа, в котором идёт показ (`DocumentLocale::run`); вне документа — рубль.
pub fn current_currency() -> Currency {
    CURRENCY.with(|c| c.get()).unwrap_or(RUBLE)
}

/// Знаков после запятой у валюты с кодом `code` (USD — 2, JPY — 0), как у региона с этой валютой.
pub(crate) fn currency_digits(code: &str) -> u8 {
    crate::locale_formats::CURRENCY_CODES
        .iter()
        .find(|(_, c)| *c == code)
        .and_then(|(r, _)| F::CURRENCY_DIGITS.iter().find(|(d, _)| d.eq_ignore_ascii_case(r)))
        .map_or(2, |(_, d)| *d)
}

fn region_currency_info(region: &str) -> Option<Currency> {
    let code = crate::locale_formats::CURRENCY_CODES.iter().find(|(r, _)| r.eq_ignore_ascii_case(region))?.1;
    let digits = F::CURRENCY_DIGITS.iter().find(|(r, _)| r.eq_ignore_ascii_case(region)).map_or(2, |(_, d)| *d);
    let symbol = crate::locale_regions::CURRENCIES.iter().find(|(r, _)| r.eq_ignore_ascii_case(region)).map_or(code, |(_, s)| *s);
    Some(Currency { symbol, code, digits })
}

/// Регион компьютера из системного ярлыка («ru-ID» → «ID»), пусто — неизвестен.
fn system_region() -> String {
    system_tag().split(['-', '_']).skip(1).find(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_alphabetic())).unwrap_or("").to_uppercase()
}

/// Регион, по которому документ показывает валюту.
fn currency_region(locale: &DocumentLocale) -> String {
    match &locale.language {
        None => system_region(),
        Some(l) => {
            let system = system_region();
            let known = |r: &str| crate::locale_regions::REGION_NAMES.iter().any(|(c, _)| *c == r);
            locale.region.clone().or_else(|| Some(system).filter(|r| known(r))).or_else(|| language_home(l).map(str::to_string)).unwrap_or_default()
        }
    }
}

/// `f` без языка документа: текст внутри формул одинаков при любом языке (число → текст → число
/// через VALUE), язык — только при показе ячейки.
pub(crate) fn without_document<R>(f: impl FnOnce() -> R) -> R {
    // Валюта и её знаки остаются документа: ВАЛЮТАКОД() и РУБЛЬ — по его языку и региону, как у Keynote.
    let _restore = Restore(CURRENT.with(|c| c.replace(None)), CURRENCY.with(|c| c.get()), SIGNS.with(|c| c.borrow().clone()));
    f()
}

/// Возвращает прежний язык потока и при панике внутри `run`.
struct Restore(Option<Rc<Rules>>, Option<Currency>, Option<Rc<crate::currency_signs::CurrencySigns>>);

impl Drop for Restore {
    fn drop(&mut self) {
        let before = self.0.take();
        CURRENT.with(|c| *c.borrow_mut() = before);
        CURRENCY.with(|c| c.set(self.1));
        let signs = self.2.take();
        SIGNS.with(|c| *c.borrow_mut() = signs);
    }
}

/// Языки листа «Язык и регион» Keynote: код BCP 47 и название по-русски, по алфавиту названий.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("en", "английский"),
    ("ar", "арабский"),
    ("hu", "венгерский"),
    ("vi", "вьетнамский"),
    ("el", "греческий"),
    ("da", "датский"),
    ("he", "иврит"),
    ("id", "индонезийский"),
    ("es", "испанский"),
    ("it", "итальянский"),
    ("ca", "каталанский"),
    ("zh-Hant", "китайский (традиционный)"),
    ("zh-Hans", "китайский (упрощённый)"),
    ("ko", "корейский"),
    ("ms", "малайский"),
    ("de", "немецкий"),
    ("nl", "нидерландский"),
    ("nb", "норвежский букмол"),
    ("pl", "польский"),
    ("pt", "португальский"),
    ("ro", "румынский"),
    ("ru", "русский"),
    ("sk", "словацкий"),
    ("th", "тайский"),
    ("tr", "турецкий"),
    ("uk", "украинский"),
    ("fi", "финский"),
    ("fr", "французский"),
    ("hi", "хинди"),
    ("hr", "хорватский"),
    ("cs", "чешский"),
    ("sv", "шведский"),
    ("ja", "японский"),
];

static SYSTEM: RwLock<Option<String>> = RwLock::new(None);

/// Язык и регион компьютера («ru-ID»); приложение задаёт их при запуске. Не заданы — русский.
pub fn set_system_locale(tag: &str) {
    *SYSTEM.write().unwrap_or_else(|e| e.into_inner()) = Some(tag.to_string());
}

/// Ярлык системного языка; не задан — «ru».
pub fn system_tag() -> String {
    SYSTEM.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| "ru".to_string())
}

/// Правила показа для одного ярлыка языка: собираются один раз на поток.
pub(crate) struct Rules {
    locale: Locale,
    russian: bool,
    /// Короткая дата, время и знаки чисел региона, как у Keynote; без региона — по языку.
    region: Option<RegionFormats>,
    grouped: Option<DecimalFormatter>,
    plain: Option<DecimalFormatter>,
}

thread_local! {
    static CURRENT: RefCell<Option<Rc<Rules>>> = const { RefCell::new(None) };
    static CACHE: RefCell<HashMap<String, Rc<Rules>>> = RefCell::new(HashMap::new());
    static CURRENCY: std::cell::Cell<Option<Currency>> = const { std::cell::Cell::new(None) };
    static SIGNS: RefCell<Option<Rc<crate::currency_signs::CurrencySigns>>> = const { RefCell::new(None) };
}

fn rules_for(tag: &str) -> Rc<Rules> {
    CACHE.with(|c| {
        if let Some(r) = c.borrow().get(tag) {
            return r.clone();
        }
        let locale = Locale::try_from_str(tag).or_else(|_| Locale::try_from_str(tag.split(['-', '_']).next().unwrap_or("ru"))).unwrap_or_else(|_| icu_locale_core::locale!("ru"));
        let russian = locale.id.language.as_str() == "ru";
        let formatter = |g: GroupingStrategy| DecimalFormatter::try_new((&locale).into(), g.into()).ok();
        let rules = Rc::new(Rules { grouped: formatter(GroupingStrategy::Auto), plain: formatter(GroupingStrategy::Never), region: RegionFormats::for_tag(tag), locale, russian });
        c.borrow_mut().insert(tag.to_string(), rules.clone());
        rules
    })
}

/// Правила документа, в котором идёт показ; вне документа — русский.
fn current() -> Option<Rc<Rules>> {
    CURRENT.with(|c| c.borrow().clone()).filter(|r| !r.russian)
}

/// Язык сортировки текста.
pub(crate) fn collation_locale() -> Locale {
    current().map_or(icu_locale_core::locale!("ru"), |r| r.locale.clone())
}

/// Форматы региона документа, если регион задан (у «Системы» — регион компьютера).
fn region() -> Option<RegionFormats> {
    CURRENT.with(|c| c.borrow().as_ref().and_then(|r| r.region))
}

/// Число «-1234.50» (точка, без разрядов) по региону и языку документа; `None` — русский без
/// региона, показывает вызывающий.
pub(crate) fn number_text(plain: &str, thousands: bool) -> Option<String> {
    if let Some(f) = region() {
        return Some(f.number(plain, thousands));
    }
    let rules = current()?;
    let decimal = Decimal::try_from_str(plain).ok()?;
    let f = if thousands { rules.grouped.as_ref() } else { rules.plain.as_ref() }?;
    Some(f.format(&decimal).to_string())
}

/// Дата и время по языку документа; `None` — русский, показывает вызывающий.
pub(crate) fn date_time_text(date: Option<(i32, u8, u8)>, time: Option<(u8, u8, u8)>, date_style: DateStyle, time_style: TimeStyle) -> Option<String> {
    let date = date.filter(|_| date_style != DateStyle::None);
    let time = time.filter(|_| time_style != TimeStyle::None);
    // Цифровые дата и время — по региону, как у Keynote («05/01/14 07:08:09» в Индонезии).
    if let Some(f) = region().filter(|_| date.is_none() || matches!(date_style, DateStyle::Short | DateStyle::Numeric)) {
        if date.is_some() || time.is_some() {
            return Some(f.date_time(date, time, date_style, time_style));
        }
    }
    let rules = current()?;
    let (y, mo, d) = date.unwrap_or((2000, 1, 1));
    let (h, mi, s) = time.unwrap_or((0, 0, 0));
    let input = DateTime { date: Date::try_new_iso(y, mo, d).ok()?, time: Time::try_new(h, mi, s, 0).ok()? };
    macro_rules! show {
        ($fs:expr) => {
            DateTimeFormatter::try_new((&rules.locale).into(), $fs).ok().map(|f| f.format(&input).to_string())
        };
    }
    macro_rules! with_time {
        ($fs:expr) => {
            match (time, time_style) {
                (None, _) | (_, TimeStyle::None) => show!($fs),
                (_, TimeStyle::Short) => show!($fs.with_time_hm()),
                (_, TimeStyle::Medium) => show!($fs.with_time_hms()),
            }
        };
    }
    match (date, date_style) {
        (None, _) | (_, DateStyle::None) => match (time, time_style) {
            (None, _) | (_, TimeStyle::None) => None,
            (_, TimeStyle::Short) => show!(T::hm()),
            (_, TimeStyle::Medium) => show!(T::hms()),
        },
        (_, DateStyle::Short) => with_time!(YMD::short()),
        (_, DateStyle::Numeric) => with_time!(YMD::short().with_year_style(YearStyle::Full)),
        (_, DateStyle::Medium) => with_time!(YMD::medium()),
        (_, DateStyle::Long) => with_time!(YMD::long()),
        (_, DateStyle::Full) => with_time!(YMDE::long()),
    }
}

/// Форматы пары «язык + регион» по замеру macOS (таблицы `locale_formats`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RegionFormats {
    short_date: &'static str,
    medium_time: &'static str,
    short_time: &'static str,
    decimal: &'static str,
    group: &'static str,
    group_four: bool,
    am: &'static str,
    pm: &'static str,
}

impl RegionFormats {
    /// По ярлыку «de-AT», «zh-Hans-TW», «ru_ID»; без региона или неизвестный язык — `None`.
    fn for_tag(tag: &str) -> Option<Self> {
        let parts: Vec<&str> = tag.split(['-', '_']).collect();
        let region = parts.iter().skip(1).rev().find(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_alphabetic()))?.to_ascii_uppercase();
        let script = parts.get(1).filter(|p| p.len() == 4).map(|s| format!("{}-{s}", parts[0]));
        let known = |l: &str| F::TIME.iter().any(|(t, ..)| *t == l);
        let language = script.filter(|l| known(l)).or_else(|| Some(parts[0].to_string()).filter(|l| known(l)))?;
        Self::new(&language, &region)
    }

    pub(crate) fn new(language: &str, region: &str) -> Option<Self> {
        let short_date = F::SHORT_DATE_BY_LANGUAGE.iter().find(|(l, r, _)| *l == language && *r == region).map(|t| t.2).or_else(|| F::SHORT_DATE.iter().find(|(r, _)| *r == region).map(|t| t.1))?;
        let h12 = F::HOURS_12_BY_LANGUAGE.iter().find(|(l, r, _)| *l == language && *r == region).map(|t| t.2).or_else(|| F::HOURS_12.iter().find(|(r, _)| *r == region).map(|t| t.1))?;
        let (medium_time, short_time) = F::TIME_BY_REGION.iter().find(|(l, r, ..)| *l == language && *r == region).map(|t| (t.2, t.3)).or_else(|| F::TIME.iter().find(|(l, c, ..)| *l == language && *c == h12).map(|t| (t.2, t.3)))?;
        let (decimal, group, group_four) = F::NUMBERS_BY_LANGUAGE.iter().find(|(l, r, ..)| *l == language && *r == region).map(|t| (t.2, t.3, t.4)).or_else(|| F::NUMBERS.iter().find(|(r, ..)| *r == region).map(|t| (t.1, t.2, t.3)))?;
        let (am, pm) = F::DAY_PERIODS_BY_REGION.iter().find(|(l, r, ..)| *l == language && *r == region).map(|t| (t.2, t.3)).or_else(|| F::DAY_PERIODS.iter().find(|(l, ..)| *l == language).map(|t| (t.1, t.2))).unwrap_or(("AM", "PM"));
        Some(Self { short_date, medium_time, short_time, decimal, group, group_four, am, pm })
    }

    /// «-1234.50» знаками региона: «-1.234,50».
    fn number(&self, plain: &str, thousands: bool) -> String {
        let (sign, digits) = plain.strip_prefix('-').map_or(("", plain), |d| ("-", d));
        let (int, frac) = digits.split_once('.').map_or((digits, None), |(i, f)| (i, Some(f)));
        let int = if thousands && (int.len() > 4 || (int.len() == 4 && self.group_four)) {
            let mut out = String::new();
            for (i, ch) in int.chars().enumerate() {
                if i > 0 && (int.len() - i) % 3 == 0 {
                    out.push_str(self.group);
                }
                out.push(ch);
            }
            out
        } else {
            int.to_string()
        };
        match frac {
            Some(f) => format!("{sign}{int}{}{f}", self.decimal),
            None => format!("{sign}{int}"),
        }
    }

    /// Короткая дата региона («Numeric» — год четырьмя цифрами) и время через пробел, как в
    /// образце Keynote: «05/01/14 07:08:09» в Индонезии, «05.01.2014 07:08:09» в России.
    fn date_time(&self, date: Option<(i32, u8, u8)>, time: Option<(u8, u8, u8)>, date_style: DateStyle, time_style: TimeStyle) -> String {
        let mut parts = Vec::new();
        if let Some((y, m, d)) = date {
            parts.push(self.render(self.short_date, (y, m, d, 0, 0, 0), (date_style == DateStyle::Numeric).then_some(true)));
        }
        if let Some((h, mi, s)) = time {
            let pattern = if time_style == TimeStyle::Short { self.short_time } else { self.medium_time };
            parts.push(self.render(pattern, (0, 0, 0, h, mi, s), None));
        }
        parts.join(" ")
    }

    /// Шаблон Unicode (d, M, y, H, h, m, s, a, текст в кавычках); `full_year`: год четырьмя
    /// цифрами или двумя.
    fn render(&self, pattern: &str, (y, mo, d, h, mi, s): (i32, u8, u8, u8, u8, u8), full_year: Option<bool>) -> String {
        let mut out = String::new();
        let chars: Vec<char> = pattern.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '\'' {
                let end = chars[i + 1..].iter().position(|&x| x == '\'').map_or(chars.len(), |p| i + 1 + p);
                out.extend(&chars[i + 1..end]);
                i = end + 1;
                continue;
            }
            let mut n = 1;
            while c.is_ascii_alphabetic() && i + n < chars.len() && chars[i + n] == c {
                n += 1;
            }
            let pad = |v: u32| if n >= 2 { format!("{v:02}") } else { v.to_string() };
            match c {
                'd' => out.push_str(&pad(d as u32)),
                'M' | 'L' => out.push_str(&pad(mo as u32)),
                'y' => match full_year {
                    Some(true) => out.push_str(&y.to_string()),
                    Some(false) => out.push_str(&format!("{:02}", y.rem_euclid(100))),
                    None => out.push_str(&if n == 2 { format!("{:02}", y.rem_euclid(100)) } else { y.to_string() }),
                },
                'H' => out.push_str(&pad(h as u32)),
                'h' => out.push_str(&pad(match h % 12 { 0 => 12, v => v } as u32)),
                'K' => out.push_str(&pad((h % 12) as u32)),
                'k' => out.push_str(&pad(if h == 0 { 24 } else { h } as u32)),
                'm' => out.push_str(&pad(mi as u32)),
                's' => out.push_str(&pad(s as u32)),
                'a' | 'B' => out.push_str(if h < 12 { self.am } else { self.pm }),
                _ => out.extend(&chars[i..i + n]),
            }
            i += n;
        }
        out
    }
}

/// Пункт списка листа: код и название по-русски.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct LocaleOption {
    pub code: String,
    pub name: String,
}

/// Что показывает лист «Язык и регион» для выбора `locale`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LocaleSheetInfo {
    /// Язык и регион компьютера по-русски: «русский», «Индонезия».
    pub system_language: String,
    pub system_region: String,
    pub languages: Vec<LocaleOption>,
    /// Главные регионы выбранного языка; при «Системе» пусто.
    pub regions: Vec<LocaleOption>,
    /// Все регионы по частям света, как в подменю Keynote.
    pub world: Vec<RegionGroup>,
    /// Регион, выбранный в листе: заданный, иначе регион компьютера, иначе первый регион языка.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub region: Option<String>,
    /// Образец: полная дата; короткие дата и время, число и сумма.
    pub sample: [String; 2],
}

/// Часть света и её регионы в списке регионов листа.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct RegionGroup {
    pub name: String,
    pub regions: Vec<LocaleOption>,
}

/// Название региона по-русски; неизвестный — его код.
pub fn region_name(code: &str) -> String {
    crate::locale_regions::REGION_NAMES.iter().find(|(c, _)| c.eq_ignore_ascii_case(code)).map_or_else(|| code.to_string(), |(_, n)| n.to_string())
}

/// Знак валюты региона для образца; неизвестный регион — «¤».
pub fn region_currency(code: &str) -> &'static str {
    crate::locale_regions::CURRENCIES.iter().find(|(c, _)| c.eq_ignore_ascii_case(code)).map_or("¤", |(_, s)| s)
}

/// Главные регионы языка в листе, по алфавиту.
pub fn language_regions(language: &str) -> &'static [&'static str] {
    crate::locale_regions::LANGUAGE_REGIONS.iter().find(|(l, _, _)| *l == language).map_or(&[], |(_, _, r)| r)
}

/// Регион языка по умолчанию, когда регион компьютера неизвестен.
fn language_home(language: &str) -> Option<&'static str> {
    crate::locale_regions::LANGUAGE_REGIONS.iter().find(|(l, _, _)| *l == language).map(|(_, h, _)| *h)
}

fn option(code: &str) -> LocaleOption {
    LocaleOption { code: code.to_string(), name: region_name(code) }
}

/// Данные листа «Язык и регион» для выбора `locale`.
pub fn sheet_info(locale: &DocumentLocale) -> LocaleSheetInfo {
    let system = system_tag();
    let mut parts = system.split(['-', '_']);
    let system_lang = parts.next().unwrap_or("ru").to_string();
    let system_region = parts.find(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_alphabetic())).unwrap_or("").to_string();
    let language_name = |code: &str| LANGUAGES.iter().find(|(c, _)| *c == code || c.split('-').next() == Some(code)).map_or_else(|| code.to_string(), |(_, n)| n.to_string());
    let (regions, region) = match &locale.language {
        None => (Vec::new(), None),
        Some(l) => {
            // Как у Keynote: при смене языка регион остаётся прежним, с «Системы» — регион компьютера.
            let list = language_regions(l);
            let known = |r: &str| crate::locale_regions::REGION_NAMES.iter().any(|(c, _)| *c == r);
            let region = locale.region.clone().or_else(|| Some(system_region.clone()).filter(|r| known(r))).or_else(|| language_home(l).map(str::to_string));
            (list.iter().map(|c| option(c)).collect(), region)
        }
    };
    let shown = DocumentLocale { language: locale.language.clone(), region: region.clone() };
    let currency_region = if locale.is_system() { system_region.clone() } else { region.clone().unwrap_or_default() };
    LocaleSheetInfo {
        system_language: language_name(&system_lang),
        system_region: region_name(&system_region),
        languages: LANGUAGES.iter().map(|(c, n)| LocaleOption { code: c.to_string(), name: n.to_string() }).collect(),
        regions,
        world: crate::locale_regions::WORLD.iter().map(|(name, list)| RegionGroup { name: name.to_string(), regions: list.iter().map(|c| option(c)).collect() }).collect(),
        region,
        sample: sample(&shown, &currency_region),
    }
}

/// Образец листа «Язык и регион»: полная дата и короткие дата и время, число и сумма —
/// 5 января 2014 г. 7:08:09, 1234,56 и 4567,89 в валюте региона `currency_region` (знаков —
/// сколько у валюты: «4 567,89 ₽», «4.568 Rp»), как у Keynote.
pub fn sample(locale: &DocumentLocale, currency_region: &str) -> [String; 2] {
    let currency = region_currency(currency_region);
    let digits = F::CURRENCY_DIGITS.iter().find(|(r, _)| r.eq_ignore_ascii_case(currency_region)).map_or(2, |(_, d)| *d);
    locale.run(|| {
        let full = crate::table::show_date_time("2014-01-05", DateStyle::Full, TimeStyle::None).unwrap_or_default();
        let short = crate::table::show_date_time("2014-01-05 07:08:09", DateStyle::Short, TimeStyle::Medium).unwrap_or_default();
        let number = crate::table::format_cell_number(1234.56, Some(2), true);
        let money = crate::table::format_cell_number(4567.89, Some(digits), true);
        [full, format!("{short}   {number}   {money}\u{a0}{currency}")]
    })
}
