//! Номера нумерованных списков, как у Keynote: 15 видов номера, многоуровневая
//! нумерация и «Начать с» / «Продолжать с предыдущей». Тот же счёт в редакторе —
//! app/src/editor/logic/listNumbering.ts, общие случаи — listNumbering.cases.json.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::Bullet;

/// Чем считать: цифры, римские или латинские буквы.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum NumberKind {
    #[default]
    Decimal,
    UpperRoman,
    LowerRoman,
    UpperAlpha,
    LowerAlpha,
}

/// Что вокруг номера: «1.», «(1)» или «1)».
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum NumberWrap {
    #[default]
    Dot,
    Parens,
    Paren,
}

/// Вид номера в списке «Цифры» у Keynote (15 сочетаний).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ListNumberFormat {
    pub kind: NumberKind,
    pub wrap: NumberWrap,
}

impl ListNumberFormat {
    /// Отступ «Число» по умолчанию у Keynote: римские номера широкие и встают на 36 пт, прочие — на 0.
    pub fn default_bullet_indent(&self) -> f64 {
        if matches!(self.kind, NumberKind::UpperRoman | NumberKind::LowerRoman) {
            36.0
        } else {
            0.0
        }
    }

    /// Все виды в порядке меню «Тип пункта» Keynote: 1. (1) 1) I. (I) I) i. … a).
    pub const ALL: [ListNumberFormat; 15] = {
        use NumberKind as K;
        use NumberWrap as W;
        let kinds = [K::Decimal, K::UpperRoman, K::LowerRoman, K::UpperAlpha, K::LowerAlpha];
        let wraps = [W::Dot, W::Parens, W::Paren];
        let mut all = [ListNumberFormat { kind: K::Decimal, wrap: W::Dot }; 15];
        let mut i = 0;
        while i < 15 {
            all[i] = ListNumberFormat { kind: kinds[i / 3], wrap: wraps[i % 3] };
            i += 1;
        }
        all
    };

    /// Вид по образцу первого номера: «1.», «(i)», «A)».
    pub fn from_sample(sample: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.label(1) == sample)
    }

    /// Номер `n` в этом виде: «3.», «(iii)», «C)».
    pub fn label(&self, n: u32) -> String {
        let body = number_text(self.kind, n);
        match self.wrap {
            NumberWrap::Dot => format!("{body}."),
            NumberWrap::Parens => format!("({body})"),
            NumberWrap::Paren => format!("{body})"),
        }
    }
}

fn number_text(kind: NumberKind, n: u32) -> String {
    match kind {
        _ if n == 0 => "0".into(),
        NumberKind::Decimal => n.to_string(),
        NumberKind::UpperRoman => roman(n),
        NumberKind::LowerRoman => roman(n).to_lowercase(),
        NumberKind::UpperAlpha => alpha(n),
        NumberKind::LowerAlpha => alpha(n).to_lowercase(),
    }
}

fn roman(mut n: u32) -> String {
    const DIGITS: [(u32, &str); 13] = [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut out = String::new();
    for (value, digits) in DIGITS {
        while n >= value {
            out.push_str(digits);
            n -= value;
        }
    }
    out
}

/// A…Z, затем AA…ZZ, AAA…: буква повторяется, как в PowerPoint.
fn alpha(n: u32) -> String {
    let letter = char::from(b'A' + ((n - 1) % 26) as u8);
    std::iter::repeat_n(letter, ((n - 1) / 26 + 1) as usize).collect()
}

/// Счёт номеров по абзацам текста сверху вниз.
#[derive(Clone, Debug, Default)]
pub struct ListCounter {
    counters: [u32; 10],
    /// Маркер предыдущего номера на каждом уровне текущего списка.
    last: [Option<Bullet>; 10],
    /// Идёт ли нумерованный список: абзац без нумерации его прерывает.
    in_list: bool,
}

impl ListCounter {
    /// Маркер абзаца уровня `level` (0..9): символ, номер или ничего.
    pub fn label(&mut self, bullet: &Bullet, level: usize) -> Option<String> {
        let level = level.min(self.counters.len() - 1);
        let Bullet::Numbered { start, format, tiered, restart } = bullet else {
            *self = Self::default();
            return match bullet {
                Bullet::Char { char } => Some(char.clone()),
                _ => None,
            };
        };
        // Глубже текущего уровня счёт начинается заново, выше — продолжается.
        for l in level + 1..self.counters.len() {
            self.counters[l] = 0;
            self.last[l] = None;
        }
        // «Начать с:» на несколько абзацев подряд (стиль на весь текст) — один список,
        // как выделение в Keynote: заново считает только первый из одинаковых.
        let same_restart = *restart && self.last[level].as_ref() == Some(bullet);
        let continues = self.in_list && (!restart || same_restart) && self.counters[level] > 0;
        self.counters[level] = if continues { self.counters[level] + 1 } else { *start };
        self.last[level] = Some(bullet.clone());
        self.in_list = true;
        let own = format.label(self.counters[level]);
        if !tiered {
            return Some(own);
        }
        let mut label: String = self.counters[..level].iter().map(|&n| format.label(n.max(1))).collect();
        label.push_str(&own);
        Some(label)
    }
}
