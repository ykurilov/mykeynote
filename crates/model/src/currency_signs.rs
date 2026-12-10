//! Знак валюты → код ISO по языку и региону документа, как Keynote узнаёт валюту в значении:
//! знак каждой валюты — тот, что даёт macOS для этой пары «язык + регион»
//! (`locale_currency_signs.rs`). Код словом — валюта, только если знак валюты и есть её код
//! («RUB5» в китайском — рубль, в русском — нет: там у рубля знак «₽»).
use std::collections::HashMap;
use std::rc::Rc;

use crate::locale_currency_signs as T;

/// Знаки валют одной пары «язык + регион» (знак двух валют сразу — ничей) и место знака у числа.
pub(crate) struct CurrencySigns {
    by_sign: HashMap<String, Option<&'static str>>,
    /// Знак каждой валюты по коду ISO.
    by_code: HashMap<&'static str, &'static str>,
    /// Вид из `PLACEMENT`: p — до числа вплотную, P — до числа через пробел, s — после через пробел, S — после вплотную.
    placement: char,
    /// Первые буквы знаков и длина самого длинного знака — чтобы «Версия 2» отсеять без разбора.
    starts: std::collections::HashSet<char>,
    longest: usize,
}

impl CurrencySigns {
    /// Код валюты со знаком `sign`; пробелы и метки направления письма не в счёт.
    pub(crate) fn code_of(&self, sign: &str) -> Option<&'static str> {
        self.by_sign.get(&sign_key(sign)).copied().flatten()
    }

    /// Знак валюты с кодом `code` в этой паре («USD» в русском — «$»); неизвестный код — `None`.
    pub(crate) fn sign_of(&self, code: &str) -> Option<(&'static str, &'static str)> {
        self.by_code.get_key_value(code).map(|(c, s)| (*c, *s))
    }

    /// Быстрая проверка без выделения памяти: у цифр с одной стороны что-то, похожее на знак этой пары
    /// (начинается с буквы какого-то знака и не длиннее самого длинного) — «Версия 2» и «2 шт» отпадают сразу.
    fn may_be_money(&self, text: &str) -> bool {
        let (Some(first), Some(last)) = (text.find(|c: char| c.is_ascii_digit()), text.rfind(|c: char| c.is_ascii_digit())) else { return false };
        let skip = |c: char| c.is_whitespace() || matches!(c, '-' | '−' | '+') || is_bidi_mark(c);
        let before = text[..first].trim_matches(skip);
        let after = text[last + 1..].trim_matches(skip);
        let side = match (before.is_empty(), after.is_empty()) {
            (false, true) => before,
            (true, false) => after,
            _ => return false,
        };
        side.chars().next().is_some_and(|c| self.starts.contains(&c)) && sign_len(side) <= self.longest
    }

    /// Деньги, как их пишет macOS в этой паре: «5 $» в русском, «US$5» и «RUB 5» в китайском
    /// (знак вплотную, но буква у цифры отделяется неразрывным пробелом), «€ 5» в нидерландском.
    /// `number` — уже записанное число, минус у него встаёт перед знаком, стоящим до числа.
    pub(crate) fn write(&self, number: &str, sign: &str) -> String {
        const NBSP: char = '\u{a0}';
        let letter = |c: Option<char>| c.is_some_and(char::is_alphabetic);
        let (minus, digits) = match number.strip_prefix('-') {
            Some(rest) => ("-", rest),
            None => ("", number),
        };
        match self.placement {
            'p' if letter(sign.chars().last()) => format!("{minus}{sign}{NBSP}{digits}"),
            'p' => format!("{minus}{sign}{digits}"),
            'P' => format!("{minus}{sign}{NBSP}{digits}"),
            'S' if !letter(sign.chars().next()) => format!("{number}{sign}"),
            _ => format!("{number}{NBSP}{sign}"),
        }
    }
}

/// Длина знака без пробелов и меток направления письма — так «F  CFA» не длиннее «F CFA».
fn sign_len(sign: &str) -> usize {
    sign.chars().filter(|c| !c.is_whitespace() && !is_bidi_mark(*c)).count()
}

fn is_bidi_mark(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{061c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Знак для сравнения: любой пробел (в том числе узкий неразрывный в «F CFA») — обычный,
/// без невидимых меток направления письма (арабские «د.إ.‏»), без пробелов по краям.
pub(crate) fn sign_key(sign: &str) -> String {
    sign.chars().filter(|c| !is_bidi_mark(*c)).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Деньги в тексте: знак до числа или после него и само число («kr.5» — «kr.» и «5»,
/// «5 F CFA» — «F CFA» и «5», «-$5» — «$» и «-5»). Точки и пробелы знака остаются в нём.
pub(crate) fn split_money(text: &str) -> Option<(String, String)> {
    let first = text.find(|c: char| c.is_ascii_digit())?;
    let last = text.rfind(|c: char| c.is_ascii_digit())?;
    let number = &text[first..=last];
    if !number.chars().all(|c| c.is_ascii_digit() || c.is_whitespace() || matches!(c, '.' | ',' | '\'' | '’')) {
        return None;
    }
    let (before, after) = (sign_key(&text[..first]), sign_key(&text[last + 1..]));
    // Знак числа «-» или «+» — до знака валюты или после него («-$5», «$+5»).
    let (before, negative) = match before.strip_prefix(['-', '−', '+']).or_else(|| before.strip_suffix(['-', '−', '+'])) {
        Some(rest) => (sign_key(rest), !before.starts_with('+') && !before.ends_with('+')),
        None => (before.clone(), false),
    };
    let sign = match (before.is_empty(), after.is_empty()) {
        (false, true) => before,
        (true, false) => after,
        _ => return None,
    };
    Some((sign, format!("{}{number}", if negative { "-" } else { "" })))
}

thread_local! {
    static CACHE: std::cell::RefCell<HashMap<(String, String), Rc<CurrencySigns>>> = std::cell::RefCell::new(HashMap::new());
}

/// Знаки валют для языка `language` («zh-Hans», «ru») и региона `region` («CN»); язык не из листа — русский.
pub(crate) fn signs_for(language: &str, region: &str) -> Rc<CurrencySigns> {
    let language = T::BY_LANGUAGE.iter().find(|(l, _)| *l == language).map_or("ru", |(l, _)| *l);
    let key = (language.to_string(), region.to_ascii_uppercase());
    if let Some(found) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return found;
    }
    let signs = Rc::new(build(language, &key.1));
    CACHE.with(|c| c.borrow_mut().insert(key, signs.clone()));
    signs
}

fn build(language: &str, region: &str) -> CurrencySigns {
    let by_language = T::BY_LANGUAGE.iter().find(|(l, _)| *l == language).map_or("", |(_, p)| *p);
    let region_set = T::REGIONS
        .iter()
        .find(|(l, _)| *l == language)
        .and_then(|(_, regions)| regions.split('|').find_map(|e| e.strip_prefix(region)?.strip_prefix(':')))
        .and_then(|i| T::REGION_SETS.get(i.parse::<usize>().ok()?))
        .copied()
        .unwrap_or("");
    let pairs = |packed: &'static str| packed.split('|').filter_map(|e| e.split_once('='));
    let mut symbol: HashMap<&'static str, &'static str> = T::CODES.split('|').map(|c| (c, c)).collect();
    symbol.extend(pairs(by_language));
    symbol.extend(pairs(region_set));
    let mut by_sign: HashMap<String, Option<&'static str>> = HashMap::new();
    for (&code, &sign) in &symbol {
        by_sign.entry(sign_key(sign)).and_modify(|c| *c = None).or_insert(Some(code));
    }
    let placement = T::PLACEMENT
        .iter()
        .find(|(l, _)| *l == language)
        .map(|(_, p)| {
            let mut parts = p.split('|');
            let main = parts.next().unwrap_or("s");
            parts.find_map(|e| e.strip_prefix(region)?.strip_prefix(':')).unwrap_or(main)
        })
        .and_then(|k| k.chars().next())
        .unwrap_or('s');
    let starts = by_sign.keys().filter_map(|k| k.chars().next()).collect();
    let longest = by_sign.keys().map(|k| sign_len(k)).max().unwrap_or(0);
    CurrencySigns { by_sign, by_code: symbol, placement, starts, longest }
}

/// Число по разделителям документа: в регионе Индонезия «4.568» — 4568 (точка делит тысячи),
/// в Китае «1,234.5» — 1234,5; где тысячи делит пробел — точка и запятая обе дробные.
fn local_number(text: &str) -> Option<f64> {
    let sample: Vec<char> = crate::locale::number_text("1234.5", true).unwrap_or_default().chars().collect();
    let group = sample.get(1).copied().filter(|c| matches!(c, '.' | ','));
    let decimal = sample.iter().rev().nth(1).copied().filter(|c| matches!(c, '.' | ','));
    // Знак тысяч — только между тройками цифр, как у Keynote: в Гватемале («1,234.56») «3,5» — не число.
    if let Some(g) = group.filter(|g| text.contains(*g)) {
        let whole = decimal.and_then(|d| text.split(d).next()).unwrap_or(text);
        let mut parts = whole.split(g).map(|p| p.trim().trim_start_matches(['-', '+']));
        let first_ok = parts.next().is_some_and(|p| (1..=3).contains(&p.len()));
        if !first_ok || !parts.all(|p| p.len() == 3 && p.bytes().all(|b| b.is_ascii_digit())) {
            return None;
        }
    }
    let plain: String = text.chars().filter(|c| !c.is_whitespace() && !matches!(c, '\'' | '’') && Some(*c) != group).collect();
    let plain = match (group, decimal) {
        (Some(_), Some(d)) => plain.replace(d, "."),
        _ => plain.replace(',', "."),
    };
    plain.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Деньги, как Keynote читает введённое в ячейку: число, код валюты, её знак и число,
/// как его ввели («$5» в России — 5, USD, «$»; «RUB5» в Китае — 5, RUB, «RUB»; «EUR5» в России — не деньги).
pub(crate) struct TypedMoney {
    pub value: f64,
    pub code: &'static str,
    pub sign: String,
    pub number: String,
}

pub(crate) fn money(text: &str) -> Option<TypedMoney> {
    let signs = crate::locale::current_currency_signs();
    if !signs.may_be_money(text) {
        return None;
    }
    let (sign, number) = split_money(text)?;
    let code = signs.code_of(&sign)?;
    let value = local_number(&number)?;
    Some(TypedMoney { value, code, sign, number })
}

#[cfg(test)]
mod tests {
    use super::{signs_for, split_money};

    /// Быстрый отказ `may_be_money` не теряет деньги: где он говорит «нет», полный разбор тоже не находит валюту.
    #[test]
    fn quick_rejection_agrees_with_full_parse() {
        let texts = [
            "د.إ.\u{200f} 5", "5 د.إ.\u{200f}", "\u{200f}د.إ.\u{200f}5", "5\u{202f}F\u{202f}CFA", "F\u{202f}CFA 5", "5 F  CFA",
            "kr.5", "5 kr.", "kr 5", "-$5", "$+5", "+$5", "$-5", "US$5", "5 US$", "\u{200f}$5", "$5\u{200e}", "\u{2067}5 ₽\u{2069}",
            "5  $", "$  5", "5  ₽", "RUB5", "5 RUB", "¥5", "Q3", "Q 3", "3 Q", "Rp 4.568", "Версия 2", "Q3,5", "5", "$", "$5$",
        ];
        let regions = [("ru", "RU"), ("ar", "AE"), ("fr", "SN"), ("da", "DK"), ("zh-Hans", "CN"), ("ru", "ID"), ("ru", "GT"), ("en", "US")];
        let mut wrong = Vec::new();
        for (language, region) in regions {
            let signs = signs_for(language, region);
            for text in texts {
                let full = split_money(text).and_then(|(sign, _)| signs.code_of(&sign));
                if !signs.may_be_money(text) && full.is_some() {
                    wrong.push(format!("{language}_{region} «{text}»: быстрый отказ, а разбор даёт {full:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn signs_follow_macos_for_language_and_region() {
        let ru = signs_for("ru", "RU");
        assert_eq!(ru.code_of("₽"), Some("RUB"));
        assert_eq!(ru.code_of("$"), Some("USD"), "в ru_RU у доллара знак «$»");
        assert_eq!(ru.code_of("RUB"), None, "в русском у рубля знак, а не код");
        assert_eq!(ru.code_of("IDR"), Some("IDR"), "знак рупии — её код");
        let zh = signs_for("zh-Hans", "CN");
        assert_eq!(zh.code_of("RUB"), Some("RUB"), "в китайском у рубля знак — «RUB»");
        assert_eq!(zh.code_of("¥"), Some("CNY"));
        assert_eq!(zh.code_of("US$"), Some("USD"));
        assert_eq!(zh.code_of("$"), None);
        assert_eq!(zh.code_of("JPY"), None);
        assert_eq!(signs_for("xx", "RU").code_of("₽"), Some("RUB"), "язык не из листа — русский");
        assert_eq!(signs_for("da", "DK").code_of("kr."), Some("DKK"), "точка — часть знака");
        assert_eq!(signs_for("en", "SN").code_of("F CFA"), Some("XOF"), "обычный пробел вместо узкого");
        assert_eq!(signs_for("ar", "AE").code_of("د.إ."), Some("AED"), "без метки направления письма");
    }

    #[test]
    fn sign_stands_where_macos_puts_it() {
        let w = |l: &str, r: &str, n: &str, s: &str| signs_for(l, r).write(n, s).replace('\u{a0}', " ");
        assert_eq!(w("ru", "RU", "5", "$"), "5 $");
        assert_eq!(w("ru", "RU", "-5", "$"), "-5 $");
        assert_eq!(w("zh-Hans", "CN", "5", "US$"), "US$5");
        assert_eq!(w("zh-Hans", "CN", "5", "RUB"), "RUB 5", "буква у цифры — через пробел");
        assert_eq!(w("zh-Hans", "CN", "-5", "€"), "-€5");
        assert_eq!(w("da", "DK", "5", "kr."), "5 kr.");
    }

    #[test]
    fn money_splits_into_sign_and_number() {
        use super::split_money;
        let s = split_money;
        assert_eq!(s("kr.5"), Some(("kr.".into(), "5".into())));
        assert_eq!(s("5\u{a0}F\u{202f}CFA"), Some(("F CFA".into(), "5".into())));
        assert_eq!(s("-$5"), Some(("$".into(), "-5".into())));
        assert_eq!(s("+$5"), Some(("$".into(), "5".into())));
        assert_eq!(s("$+5"), Some(("$".into(), "5".into())));
        assert_eq!(s("$-5"), Some(("$".into(), "-5".into())));
        assert_eq!(s("Rp 4.568"), Some(("Rp".into(), "4.568".into())));
        assert_eq!(s("1 234,5 ₽"), Some(("₽".into(), "1 234,5".into())));
        assert_eq!(s("$5 ₽"), None, "знак и до, и после");
        assert_eq!(s("5 a 5"), None);
        assert_eq!(s("55"), None, "без знака");
    }
}
