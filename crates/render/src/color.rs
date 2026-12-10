//! Цвета документа — числа Display P3 (как у Keynote). Пересчёт в sRGB — для PDF, как его пишет Keynote.
use mk_model::Color;

/// Линейный P3 (D65) → линейный sRGB (D65): матрица из основных цветов обоих пространств.
const P3_TO_SRGB: [[f64; 3]; 3] = [
    [1.224_940_2, -0.224_940_2, 0.0],
    [-0.042_056_9, 1.042_056_9, 0.0],
    [-0.019_637_6, -0.078_636_1, 1.098_273_7],
];

/// Кривая sRGB (у Display P3 та же).
/// Обратная к `P3_TO_SRGB`.
const SRGB_TO_P3: [[f64; 3]; 3] = [
    [0.822_461_9, 0.177_538_1, 0.0],
    [0.033_194_2, 0.966_805_8, 0.0],
    [0.017_082_7, 0.072_397_5, 0.910_519_8],
];

fn decode(v: u8) -> f64 {
    let v = v as f64 / 255.0;
    if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn encode(v: f64) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0).round() as u8
}

/// Тот же цвет в sRGB; вне охвата sRGB — до края. Прозрачность как есть.
pub fn p3_to_srgb(c: Color) -> Color {
    let l = [decode(c.r), decode(c.g), decode(c.b)];
    let m = |row: [f64; 3]| encode(row[0] * l[0] + row[1] * l[1] + row[2] * l[2]);
    Color::rgba(m(P3_TO_SRGB[0]), m(P3_TO_SRGB[1]), m(P3_TO_SRGB[2]), c.a)
}

/// Как `p3_to_srgb`, но цвет заметно вне охвата sRGB не обрезается по каналам (это сдвигает оттенок):
/// яркость и оттенок в OKLCh те же, насыщенность — до края охвата (как отображение охвата в CSS Color 4).
/// Второе — был ли он заметно вне охвата.
pub fn p3_to_srgb_keep_hue(c: Color) -> (Color, bool) {
    let l = [decode(c.r), decode(c.g), decode(c.b)];
    let v = P3_TO_SRGB.map(|row| row[0] * l[0] + row[1] * l[1] + row[2] * l[2]);
    // Перелёт за край в единицах 0–255. Цвета, пришедшие из sRGB, после 8 бит P3 перелетают до 5,5 — это не «вне охвата».
    let overshoot = |x: f64| if x < 0.0 { -x * 12.92 * 255.0 } else if x > 1.0 { (1.055 * x.powf(1.0 / 2.4) - 0.055 - 1.0) * 255.0 } else { 0.0 };
    if v.iter().all(|&x| overshoot(x) <= 6.0) {
        return (p3_to_srgb(c), false);
    }
    let [ll, a, b] = oklab(v);
    let ll = ll.clamp(0.0, 1.0);
    let inside = |k: f64| linear_from_oklab([ll, a * k, b * k]).iter().all(|x| (-1e-6..=1.0 + 1e-6).contains(x));
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..32 {
        let mid = (lo + hi) / 2.0;
        if inside(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let m = linear_from_oklab([ll, a * lo, b * lo]).map(encode);
    (Color::rgba(m[0], m[1], m[2], c.a), true)
}

/// Линейный sRGB → OKLab (Björn Ottosson, 2020); работает и за краем охвата.
fn oklab(c: [f64; 3]) -> [f64; 3] {
    let l = (0.412_221_470_8 * c[0] + 0.536_332_536_3 * c[1] + 0.051_445_992_9 * c[2]).cbrt();
    let m = (0.211_903_498_2 * c[0] + 0.680_699_545_1 * c[1] + 0.107_396_956_6 * c[2]).cbrt();
    let s = (0.088_302_461_9 * c[0] + 0.281_718_837_6 * c[1] + 0.629_978_700_5 * c[2]).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s,
    ]
}

fn linear_from_oklab(c: [f64; 3]) -> [f64; 3] {
    let l = (c[0] + 0.396_337_777_4 * c[1] + 0.215_803_757_3 * c[2]).powi(3);
    let m = (c[0] - 0.105_561_345_8 * c[1] - 0.063_854_172_8 * c[2]).powi(3);
    let s = (c[0] - 0.089_484_177_5 * c[1] - 1.291_485_548 * c[2]).powi(3);
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701 * s,
    ]
}

/// Цвет sRGB в числах P3: так Keynote читает цвета PPTX. Прозрачность как есть.
pub fn srgb_to_p3(c: Color) -> Color {
    let l = [decode(c.r), decode(c.g), decode(c.b)];
    let m = |row: [f64; 3]| encode(row[0] * l[0] + row[1] * l[1] + row[2] * l[2]);
    Color::rgba(m(SRGB_TO_P3[0]), m(SRGB_TO_P3[1]), m(SRGB_TO_P3[2]), c.a)
}

/// Перевод буфера RGBA8 в Display P3 на месте по матрице и кривым TRC исходного ICC-профиля;
/// таблица кодирования без `powf` в цикле по пикселям.
pub(crate) fn srgb_decode_lut() -> &'static [f32; 256] {
    static LUT: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    LUT.get_or_init(|| std::array::from_fn(|i| decode(i as u8) as f32))
}

fn p3_encode_lut() -> &'static [u8; 16384] {
    static LUT: std::sync::OnceLock<[u8; 16384]> = std::sync::OnceLock::new();
    LUT.get_or_init(|| {
        std::array::from_fn(|i| {
            let v = i as f64 / 16383.0;
            encode(v)
        })
    })
}

pub(crate) fn rgba_to_p3(rgba: &mut [u8], matrix: &[[f32; 3]; 3], trc: &[[f32; 256]; 3], skip_gray: bool) {
    let enc = p3_encode_lut();
    let [tr, tg, tb] = trc;
    let [m0, m1, m2] = *matrix;
    const SCALE: f32 = 16383.0;
    for px in rgba.chunks_exact_mut(4) {
        if px[3] == 0 || (skip_gray && px[0] == px[1] && px[1] == px[2]) {
            continue;
        }
        let r = tr[px[0] as usize];
        let g = tg[px[1] as usize];
        let b = tb[px[2] as usize];
        let pr = (m0[0] * r + m0[1] * g + m0[2] * b).clamp(0.0, 1.0);
        let pg = (m1[0] * r + m1[1] * g + m1[2] * b).clamp(0.0, 1.0);
        let pb = (m2[0] * r + m2[1] * g + m2[2] * b).clamp(0.0, 1.0);
        px[0] = enc[(pr * SCALE + 0.5) as usize];
        px[1] = enc[(pg * SCALE + 0.5) as usize];
        px[2] = enc[(pb * SCALE + 0.5) as usize];
    }
}

/// Перевод буфера RGBA8 из sRGB / Rec.709 в Display P3 на месте; нейтральные серые и альфа не меняются.
pub(crate) fn srgb_rgba_to_p3(rgba: &mut [u8]) {
    let lut = *srgb_decode_lut();
    let m = [0, 1, 2].map(|i| [0, 1, 2].map(|j| SRGB_TO_P3[i][j] as f32));
    rgba_to_p3(rgba, &m, &[lut, lut, lut], true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn out_of_srgb_keeps_hue() {
        // Оттенок и яркость в OKLCh: P3 исходника против sRGB результата.
        let lch = |lin: [f64; 3]| {
            let [l, a, b] = oklab(lin);
            (l, b.atan2(a).to_degrees())
        };
        let p3_lin = |c: Color| {
            let l = [decode(c.r), decode(c.g), decode(c.b)];
            P3_TO_SRGB.map(|row| row[0] * l[0] + row[1] * l[1] + row[2] * l[2])
        };
        for p3 in [Color::rgb(200, 30, 30), Color::rgb(255, 0, 0), Color::rgb(0, 200, 120), Color::rgb(10, 120, 200), Color::rgb(0x0A, 0x84, 0xFF), Color::rgb(0x30, 0xD1, 0x58)] {
            let (s, out) = p3_to_srgb_keep_hue(p3);
            assert!(out, "{p3:?} вне sRGB");
            let (l0, h0) = lch(p3_lin(p3));
            let (l1, h1) = lch([decode(s.r), decode(s.g), decode(s.b)]);
            let d = (h1 - h0).abs();
            assert!(d.min(360.0 - d) < 2.0 && (l1 - l0).abs() < 0.01, "{p3:?} → {s:?}: оттенок {h1:.1}° против {h0:.1}°, яркость {l1:.3} против {l0:.3}");
        }
        // Цвета из sRGB и почти у края — как обычно, без «вне охвата».
        for p3 in [Color::rgb(0x4E, 0xAD, 0x5B), Color::rgb(97, 212, 63), Color::rgb(0xCC, 0xDD, 0xFF), Color::rgb(71, 159, 248)] {
            assert_eq!(p3_to_srgb_keep_hue(p3), (p3_to_srgb(p3), false), "{p3:?}");
        }
    }

    #[test]
    fn srgb_reads_as_keynote_p3() {
        // Замер 30.11: srgbClr 00B050 в Keynote на экране — 4EAD5B (P3).
        assert_eq!(srgb_to_p3(Color::rgb(0x00, 0xB0, 0x50)), Color::rgb(0x4E, 0xAD, 0x5B));
        assert_eq!(srgb_to_p3(Color::rgb(0x3B, 0x82, 0xF6)), Color::rgb(0x4E, 0x80, 0xEE));
        assert_eq!(srgb_to_p3(Color::rgba(255, 255, 255, 7)), Color::rgba(255, 255, 255, 7));
        assert_eq!(srgb_to_p3(Color::BLACK), Color::BLACK);
        for c in [Color::rgb(0, 176, 80), Color::rgb(12, 200, 250), Color::rgb(255, 0, 0), Color::rgb(90, 90, 90)] {
            // Круг документа: P3 внутри охвата sRGB → файл → P3. Обратный круг теряет до 4 единиц: шаг P3 крупнее.
            let p3 = srgb_to_p3(c);
            let back = srgb_to_p3(p3_to_srgb(p3));
            assert!(back.r.abs_diff(p3.r) <= 1 && back.g.abs_diff(p3.g) <= 1 && back.b.abs_diff(p3.b) <= 1, "{p3:?} → {back:?}");
        }
    }

    #[test]
    fn theme_colors_match_keynote_pdf_numbers() {
        // Keynote пишет в PDF синий темы 71,159,248 (P3) как sRGB 0.0006 0.6336 1, зелёный 129,214,84 — 0.3784 0.8483 0.2121.
        // Пересчёт Keynote (ColorSync) у краёв охвата расходится с формулой на 1–2 единицы.
        let near = |c: Color, want: [u8; 3]| [c.r, c.g, c.b].iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 2);
        assert!(near(p3_to_srgb(Color::rgb(71, 159, 248)), [0, 162, 255]));
        assert!(near(p3_to_srgb(Color::rgb(129, 214, 84)), [96, 216, 54]));
        assert_eq!(p3_to_srgb(Color::rgb(184, 184, 184)), Color::rgb(184, 184, 184));
        assert_eq!(p3_to_srgb(Color::rgba(255, 255, 255, 7)), Color::rgba(255, 255, 255, 7));
    }
}
