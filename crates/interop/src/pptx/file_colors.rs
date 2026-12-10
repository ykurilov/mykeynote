//! Цвета файла PPTX — sRGB, цвета документа — Display P3, как у Keynote.
//!
//! Keynote, открывая PPTX, переводит `srgbClr` в P3 (замер 30.11: 00B050 → 4EAD5B),
//! а при записи — обратно. Насыщенный P3 вне охвата sRGB при записи теряет насыщенность
//! до края охвата с тем же оттенком (об этом — предупреждение экспорта).
//! Чтобы свой файл читался без сдвига, экспорт кладёт в `presentation.xml` таблицу
//! «sRGB файла → точный P3» только для таких цветов; чужие программы её не видят.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use mk_model::Color;

/// Наша таблица точных цветов в `p:presentation/p:extLst`.
pub(crate) const MK_P3_URI: &str = "{656BCD1E-1106-440C-A86C-8A5E4BBC8497}";

type Rgb = [u8; 3];

thread_local! {
    /// Пока идёт экспорт: какой P3 записан каждым sRGB файла (`None` — разные P3 дали один sRGB).
    static WRITTEN: RefCell<Option<BTreeMap<Rgb, Option<Rgb>>>> = const { RefCell::new(None) };
    /// Пока идёт импорт своего файла: таблица из него.
    static READ: RefCell<BTreeMap<Rgb, Rgb>> = const { RefCell::new(BTreeMap::new()) };
    /// Пока идёт экспорт: был ли на слайдах цвет вне охвата sRGB (`None` — части до слайдов: тема, мастер).
    static CLIPPED: Cell<Option<bool>> = const { Cell::new(None) };
}

fn rgb(c: Color) -> Rgb {
    [c.r, c.g, c.b]
}

fn with_rgb(c: Color, v: Rgb) -> Color {
    Color { r: v[0], g: v[1], b: v[2], ..c }
}

/// Цвет документа (P3) → число для `srgbClr`.
pub(crate) fn to_file(c: Color) -> Color {
    let (s, out) = mk_render::p3_to_srgb_keep_hue(c);
    WRITTEN.with_borrow_mut(|w| {
        if let Some(w) = w {
            if out && c.a > 0 && CLIPPED.get().is_some() {
                CLIPPED.set(Some(true));
            }
            let e = w.entry(rgb(s)).or_insert(Some(rgb(c)));
            if *e != Some(rgb(c)) {
                *e = None;
            }
        }
    });
    s
}

/// Число sRGB из файла (уже с модификаторами) → цвет документа (P3).
pub(crate) fn from_file(c: Color) -> Color {
    match READ.with_borrow(|r| r.get(&rgb(c)).copied()) {
        Some(p3) => with_rgb(c, p3),
        None => mk_render::srgb_to_p3(c),
    }
}

/// Экспорт: с этой минуты запоминать записанные цвета; конец — при `drop`.
pub(crate) fn record_export() -> ExportGuard {
    WRITTEN.set(Some(BTreeMap::new()));
    CLIPPED.set(None);
    ExportGuard
}

pub(crate) struct ExportGuard;

impl ExportGuard {
    /// Был ли на слайдах цвет вне охвата sRGB: чужие программы покажут его бледнее.
    /// Палитра темы не в счёт: системные цвета тем Keynote сами за краем sRGB.
    pub(crate) fn clipped(&self) -> bool {
        CLIPPED.get() == Some(true)
    }
}

/// Дальше идут слайды: их цвета вне sRGB попадают в предупреждение.
pub(crate) fn count_slides_from_here() {
    CLIPPED.set(Some(CLIPPED.get().unwrap_or(false)));
}

impl Drop for ExportGuard {
    fn drop(&mut self) {
        WRITTEN.set(None);
    }
}

/// Таблица для `mk:p3 colors`: «sRGB:P3» через пробел, только цвета, которые без неё сдвинутся.
pub(crate) fn exact_table() -> Option<String> {
    let pairs: Vec<String> = WRITTEN.with_borrow(|w| {
        w.iter()
            .flatten()
            .filter_map(|(s, p)| {
                let p = (*p)?;
                let back = mk_render::srgb_to_p3(Color::rgb(s[0], s[1], s[2]));
                (rgb(back) != p).then(|| format!("{:02X}{:02X}{:02X}:{:02X}{:02X}{:02X}", s[0], s[1], s[2], p[0], p[1], p[2]))
            })
            .collect()
    });
    (!pairs.is_empty()).then(|| pairs.join(" "))
}

/// Импорт: таблица из своего файла (или пусто для чужого); сброс — при `drop`.
pub(crate) fn read_import(table: Option<&str>) -> ImportGuard {
    let parse = |h: &str| -> Option<Rgb> {
        let b = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
        (h.len() == 6).then_some(())?;
        Some([b(0)?, b(2)?, b(4)?])
    };
    let map = table
        .unwrap_or("")
        .split_whitespace()
        .filter_map(|pair| {
            let (s, p) = pair.split_once(':')?;
            Some((parse(s)?, parse(p)?))
        })
        .collect();
    READ.set(map);
    ImportGuard
}

pub(crate) struct ImportGuard;

impl Drop for ImportGuard {
    fn drop(&mut self) {
        READ.set(BTreeMap::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_table_keeps_only_colors_that_would_shift() {
        let g = record_export();
        count_slides_from_here();
        let wide = Color::rgb(200, 30, 30); // вне sRGB: обрезается
        let plain = Color::rgb(0x4E, 0xAD, 0x5B); // внутри: читается обратно сам
        let s_wide = to_file(wide);
        to_file(plain);
        assert!(g.clipped());
        let table = exact_table().expect("таблица");
        assert!(!table.contains("4EAD5B"), "{table}");
        let _r = read_import(Some(&table));
        assert_eq!(from_file(s_wide), wide);
        assert_eq!(from_file(Color { a: 9, ..s_wide }), Color { a: 9, ..wide });
        assert_eq!(from_file(Color::rgb(0x00, 0xB0, 0x50)), plain);
    }

    #[test]
    fn two_colors_on_one_srgb_fall_back_to_conversion() {
        // Два разных P3 вне охвата, которые в файле дают один sRGB.
        let mut seen = BTreeMap::new();
        let (a, b) = (0..=255u8)
            .flat_map(|g| (0..=40u8).map(move |r| Color::rgb(r, g, 255)))
            .find_map(|c| {
                let (s, out) = mk_render::p3_to_srgb_keep_hue(c);
                let other = *seen.entry(rgb(s)).or_insert(c);
                (out && other != c).then_some((other, c))
            })
            .expect("есть пара");
        let _g = record_export();
        let s = to_file(a);
        assert_eq!(s, to_file(b));
        let key = format!("{:02X}{:02X}{:02X}:", s.r, s.g, s.b);
        assert!(exact_table().is_none_or(|t| !t.contains(&key)));
    }
}
