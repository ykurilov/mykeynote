//! Цвета DrawingML: схема темы, clrMap, модификаторы (lumMod, tint, alpha...).
use std::collections::HashMap;

use mk_model::Color;

use super::super::xml::El;

/// Что взято из темы файла: цвета, шрифты, стили заливок и линий.
#[derive(Clone, Debug, Default)]
pub(crate) struct Scheme {
    /// dk1, lt1, dk2, lt2, accent1..6, hlink, folHlink.
    pub colors: HashMap<String, Color>,
    pub major_font: Option<String>,
    pub minor_font: Option<String>,
    pub fill_styles: Vec<El>,
    pub line_styles: Vec<El>,
    pub bg_fill_styles: Vec<El>,
}

impl Scheme {
    pub fn parse(theme: &El) -> Self {
        let mut s = Scheme::default();
        let Some(elements) = theme.child("themeElements") else { return s };
        if let Some(cs) = elements.child("clrScheme") {
            for c in &cs.children {
                let probe = ColorCx { colors: HashMap::new(), ph: None };
                if let Some(color) = first_srgb(c, &probe) {
                    s.colors.insert(c.name.clone(), color);
                }
            }
        }
        if let Some(fs) = elements.child("fontScheme") {
            let face = |n: &str| fs.path(&[n, "latin"]).and_then(|l| l.attr("typeface")).filter(|t| !t.is_empty()).map(String::from);
            s.major_font = face("majorFont");
            s.minor_font = face("minorFont");
        }
        if let Some(fmt) = elements.child("fmtScheme") {
            let list = |n: &str| fmt.child(n).map(|l| l.children.clone()).unwrap_or_default();
            s.fill_styles = list("fillStyleLst");
            s.line_styles = list("lnStyleLst");
            s.bg_fill_styles = list("bgFillStyleLst");
        }
        s
    }

    /// Шрифт с учётом ссылок на тему (`+mn-lt`, `+mj-lt`...).
    pub fn font(&self, face: &str) -> Option<String> {
        if let Some(rest) = face.strip_prefix('+') {
            return if rest.starts_with("mj") { self.major_font.clone() } else { self.minor_font.clone() };
        }
        (!face.is_empty()).then(|| face.to_string())
    }
}

/// Цвета, доступные в части: схема темы плюс имена через clrMap (tx1, bg1...).
#[derive(Clone, Debug, Default)]
pub(crate) struct ColorCx {
    pub colors: HashMap<String, Color>,
    /// Цвет-заполнитель `phClr` в стилях темы.
    pub ph: Option<Color>,
}

pub(crate) const DEFAULT_CLR_MAP: [(&str, &str); 12] = [
    ("bg1", "lt1"),
    ("tx1", "dk1"),
    ("bg2", "lt2"),
    ("tx2", "dk2"),
    ("accent1", "accent1"),
    ("accent2", "accent2"),
    ("accent3", "accent3"),
    ("accent4", "accent4"),
    ("accent5", "accent5"),
    ("accent6", "accent6"),
    ("hlink", "hlink"),
    ("folHlink", "folHlink"),
];

impl ColorCx {
    /// `clr_map` — атрибуты p:clrMap (или overrideClrMapping).
    pub fn new(scheme: &Scheme, clr_map: Option<&El>) -> Self {
        let mut colors = scheme.colors.clone();
        for (alias, dflt) in DEFAULT_CLR_MAP {
            let target = clr_map.and_then(|m| m.attr(alias)).unwrap_or(dflt);
            if let Some(c) = scheme.colors.get(target) {
                colors.insert(alias.to_string(), *c);
            }
        }
        // Синонимы, которые иногда встречаются в файлах.
        for (alias, target) in [("dk1", "tx1"), ("lt1", "bg1"), ("dk2", "tx2"), ("lt2", "bg2")] {
            if !colors.contains_key(alias) {
                if let Some(c) = colors.get(target).copied() {
                    colors.insert(alias.to_string(), c);
                }
            }
        }
        Self { colors, ph: None }
    }

    pub fn with_ph(&self, ph: Option<Color>) -> Self {
        Self { colors: self.colors.clone(), ph }
    }

    pub fn text(&self) -> Color {
        self.colors.get("tx1").copied().map_or(Color::BLACK, crate::pptx::file_colors::from_file)
    }
}

const COLOR_TAGS: [&str; 6] = ["srgbClr", "schemeClr", "sysClr", "prstClr", "scrgbClr", "hslClr"];

/// Первый цвет среди детей элемента (`a:solidFill`, `a:gs`, `a:outerShdw`...)
/// в числах P3 документа: файл пишет sRGB, Keynote при открытии пересчитывает так же.
pub(crate) fn first_color(container: &El, cx: &ColorCx) -> Option<Color> {
    first_srgb(container, cx).map(crate::pptx::file_colors::from_file)
}

/// То же в sRGB файла — для цветов темы и `phClr`, к которым ещё применят модификаторы.
pub(crate) fn first_srgb(container: &El, cx: &ColorCx) -> Option<Color> {
    container.children.iter().find(|c| COLOR_TAGS.contains(&c.name.as_str())).and_then(|c| srgb_el(c, cx))
}

fn hex(s: &str) -> Option<Color> {
    Color::parse(&format!("#{}", s.trim()))
}

fn preset_color(name: &str) -> Option<Color> {
    Some(match name {
        "black" => Color::BLACK,
        "white" => Color::WHITE,
        "red" => Color::rgb(255, 0, 0),
        "green" => Color::rgb(0, 128, 0),
        "lime" => Color::rgb(0, 255, 0),
        "blue" => Color::rgb(0, 0, 255),
        "yellow" => Color::rgb(255, 255, 0),
        "gray" | "grey" => Color::rgb(128, 128, 128),
        "silver" => Color::rgb(192, 192, 192),
        "orange" => Color::rgb(255, 165, 0),
        "navy" => Color::rgb(0, 0, 128),
        _ => return None,
    })
}

/// Цвет одного элемента вместе с модификаторами (в sRGB файла: модификаторы PowerPoint считаются в sRGB).
fn srgb_el(el: &El, cx: &ColorCx) -> Option<Color> {
    let base = match el.name.as_str() {
        "srgbClr" => hex(el.attr("val")?)?,
        "schemeClr" => {
            let v = el.attr("val")?;
            if v == "phClr" {
                cx.ph.unwrap_or(Color::BLACK)
            } else {
                cx.colors.get(v).copied()?
            }
        }
        "sysClr" => el.attr("lastClr").and_then(hex).unwrap_or(if el.attr("val") == Some("window") { Color::WHITE } else { Color::BLACK }),
        "prstClr" => preset_color(el.attr("val")?)?,
        "scrgbClr" => {
            let c = |n: &str| (linear_to_srgb(el.attr_f64(n).unwrap_or(0.0) / 100_000.0) * 255.0).round().clamp(0.0, 255.0) as u8;
            Color::rgb(c("r"), c("g"), c("b"))
        }
        "hslClr" => {
            let h = el.attr_f64("hue").unwrap_or(0.0) / 60_000.0;
            let s = el.attr_f64("sat").unwrap_or(0.0) / 100_000.0;
            let l = el.attr_f64("lum").unwrap_or(0.0) / 100_000.0;
            let (r, g, b) = hsl_to_rgb(h, s, l);
            Color::rgb(r, g, b)
        }
        _ => return None,
    };
    Some(apply_mods(base, &el.children))
}

fn linear_to_srgb(v: f64) -> f64 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

fn srgb_to_linear(v: u8) -> f64 {
    let v = v as f64 / 255.0;
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn rgb_to_hsl(c: Color) -> (f64, f64, f64) {
    let (r, g, b) = (c.r as f64 / 255.0, c.g as f64 / 255.0, c.b as f64 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-12 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } * 60.0;
    (h, s, l)
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (to(r), to(g), to(b))
}

fn apply_mods(mut c: Color, mods: &[El]) -> Color {
    let pct = |m: &El| m.attr_f64("val").unwrap_or(100_000.0) / 100_000.0;
    let to8 = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    for m in mods {
        match m.name.as_str() {
            "alpha" => c.a = to8(pct(m) * 255.0),
            "alphaMod" => c.a = to8(c.a as f64 * pct(m)),
            "alphaOff" => c.a = to8(c.a as f64 + pct(m) * 255.0),
            "lumMod" | "lumOff" | "satMod" | "satOff" | "hueOff" | "hueMod" => {
                let (mut h, mut s, mut l) = rgb_to_hsl(c);
                let v = pct(m);
                match m.name.as_str() {
                    "lumMod" => l *= v,
                    "lumOff" => l += v,
                    "satMod" => s *= v,
                    "satOff" => s += v,
                    "hueOff" => h += m.attr_f64("val").unwrap_or(0.0) / 60_000.0,
                    _ => h *= v,
                }
                let (r, g, b) = hsl_to_rgb(h, s, l);
                c = Color { r, g, b, a: c.a };
            }
            "tint" => {
                let t = pct(m);
                // Как в PowerPoint: в линейной шкале яркости.
                let f = |v: u8| to8(linear_to_srgb(1.0 - (1.0 - srgb_to_linear(v)) * t) * 255.0);
                c = Color { r: f(c.r), g: f(c.g), b: f(c.b), a: c.a };
            }
            "shade" => {
                let s = pct(m);
                let f = |v: u8| to8(linear_to_srgb(srgb_to_linear(v) * s) * 255.0);
                c = Color { r: f(c.r), g: f(c.g), b: f(c.b), a: c.a };
            }
            "inv" => c = Color { r: 255 - c.r, g: 255 - c.g, b: 255 - c.b, a: c.a },
            "gray" => {
                let y = to8(0.299 * c.r as f64 + 0.587 * c.g as f64 + 0.114 * c.b as f64);
                c = Color { r: y, g: y, b: y, a: c.a };
            }
            _ => {}
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::super::super::xml::parse;
    use super::*;

    fn cx() -> ColorCx {
        let theme = parse(
            br#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:themeElements><a:clrScheme name="x">
            <a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1>
            <a:accent1><a:srgbClr val="4472C4"/></a:accent1></a:clrScheme>
            <a:fontScheme name="f"><a:majorFont><a:latin typeface="Calibri Light"/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/></a:minorFont></a:fontScheme>
            </a:themeElements></a:theme>"#,
        )
        .unwrap();
        let s = Scheme::parse(&theme);
        assert_eq!(s.font("+mj-lt").as_deref(), Some("Calibri Light"));
        assert_eq!(s.font("+mn-lt").as_deref(), Some("Calibri"));
        ColorCx::new(&s, None)
    }

    #[test]
    fn scheme_colors_go_through_clr_map() {
        let cx = cx();
        let el = parse(br#"<a:schemeClr xmlns:a="x" val="tx1"/>"#).unwrap();
        assert_eq!(srgb_el(&el, &cx), Some(Color::BLACK));
        let el = parse(br#"<a:schemeClr xmlns:a="x" val="bg1"><a:lumMod val="50000"/></a:schemeClr>"#).unwrap();
        assert_eq!(srgb_el(&el, &cx), Some(Color::rgb(128, 128, 128)));
    }

    #[test]
    fn alpha_and_tint() {
        let cx = cx();
        let el = parse(br#"<a:srgbClr xmlns:a="x" val="FF0000"><a:alpha val="50000"/></a:srgbClr>"#).unwrap();
        assert_eq!(srgb_el(&el, &cx), Some(Color::rgba(255, 0, 0, 128)));
        let el = parse(br#"<a:srgbClr xmlns:a="x" val="000000"><a:tint val="50000"/></a:srgbClr>"#).unwrap();
        // Оттенок считается в линейной шкале, как в PowerPoint.
        assert_eq!(srgb_el(&el, &cx).map(|c| c.r), Some(188));
    }

    #[test]
    fn ph_color_is_substituted() {
        let cx = cx().with_ph(Some(Color::rgb(1, 2, 3)));
        let el = parse(br#"<a:schemeClr xmlns:a="x" val="phClr"/>"#).unwrap();
        assert_eq!(srgb_el(&el, &cx), Some(Color::rgb(1, 2, 3)));
        let white = ColorCx::default().with_ph(Some(Color::WHITE));
        let el = parse(br#"<a:schemeClr xmlns:a="x" val="phClr"><a:shade val="50000"/></a:schemeClr>"#).unwrap();
        assert_eq!(srgb_el(&el, &white).map(|c| c.r), Some(188));
    }
}
