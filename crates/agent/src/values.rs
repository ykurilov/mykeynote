//! Короткая запись значений для агента → типы модели: цвета, заливки,
//! обводки, стили текста, фигуры, переходы, появления.
use serde_json::{Map, Value};

use mk_model::*;

use crate::output::{AResult, AgentError};
use crate::shape_library;

/// Поля объекта JSON с проверкой лишних ключей (опечатки агента видны сразу).
pub(crate) struct Fields<'a> {
    pub map: &'a Map<String, Value>,
}

impl<'a> Fields<'a> {
    pub fn of(v: &'a Value, what: &str) -> AResult<Self> {
        match v {
            Value::Object(map) => Ok(Self { map }),
            Value::Null => {
                static EMPTY: std::sync::OnceLock<Map<String, Value>> = std::sync::OnceLock::new();
                Ok(Self { map: EMPTY.get_or_init(Map::new) })
            }
            _ => Err(AgentError::new(format!("{what} must be an object"))),
        }
    }

    pub fn allow(&self, allowed: &[&str]) -> AResult<()> {
        for k in self.map.keys() {
            if !allowed.contains(&k.as_str()) {
                return Err(AgentError::new(format!("unknown field '{k}'; allowed: {}", allowed.join(", "))));
            }
        }
        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<&'a Value> {
        self.map.get(key).filter(|v| !v.is_null())
    }

    /// Поле есть, даже если там null (null = «убрать»).
    pub fn has(&self, key: &str) -> bool {
        self.map.contains_key(key)
    }

    pub fn str(&self, key: &str) -> AResult<Option<&'a str>> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::String(s)) => Ok(Some(s)),
            Some(_) => Err(AgentError::new(format!("'{key}' must be a string"))),
        }
    }

    pub fn req_str(&self, key: &str) -> AResult<&'a str> {
        self.str(key)?.ok_or_else(|| AgentError::new(format!("'{key}' is required")))
    }

    pub fn num(&self, key: &str) -> AResult<Option<f64>> {
        match self.get(key) {
            None => Ok(None),
            Some(v) => v.as_f64().filter(|n| n.is_finite()).map(Some).ok_or_else(|| AgentError::new(format!("'{key}' must be a number"))),
        }
    }

    /// Число в разумных пределах: слишком большое значение — ошибка, а не сбой отрисовки.
    pub fn num_in(&self, key: &str, min: f64, max: f64) -> AResult<Option<f64>> {
        match self.num(key)? {
            Some(v) if v < min || v > max => Err(AgentError::new(format!("'{key}' must be {min}..{max}"))),
            v => Ok(v),
        }
    }

    pub fn uint(&self, key: &str) -> AResult<Option<u32>> {
        match self.num(key)? {
            None => Ok(None),
            Some(n) if n >= 0.0 && n.fract() == 0.0 && n <= u32::MAX as f64 => Ok(Some(n as u32)),
            Some(_) => Err(AgentError::new(format!("'{key}' must be a non-negative integer"))),
        }
    }

    pub fn bool(&self, key: &str) -> AResult<Option<bool>> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Bool(b)) => Ok(Some(*b)),
            Some(_) => Err(AgentError::new(format!("'{key}' must be true or false"))),
        }
    }

    pub fn array(&self, key: &str) -> AResult<Option<&'a Vec<Value>>> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Array(a)) => Ok(Some(a)),
            Some(_) => Err(AgentError::new(format!("'{key}' must be an array"))),
        }
    }
}

// ---------- Цвета, заливки, обводки

pub(crate) fn parse_color(v: &Value, theme: &Theme) -> AResult<Color> {
    let s = v.as_str().ok_or_else(|| AgentError::new("color must be a string"))?;
    let p = &theme.palette;
    let named = match s {
        "text" => Some(p.text),
        "background" => Some(p.background),
        "white" => Some(Color::WHITE),
        "black" => Some(Color::BLACK),
        "transparent" => Some(Color::TRANSPARENT),
        _ => s
            .strip_prefix("accent")
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| n.checked_sub(1))
            .and_then(|i| p.accents.get(i).copied())
            .or_else(|| p.named.iter().find(|c| c.name.eq_ignore_ascii_case(s)).map(|c| c.color)),
    };
    named.or_else(|| Color::parse(s)).ok_or_else(|| {
        let doc = if p.named.is_empty() { String::new() } else { format!(", {}", p.named.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ")) };
        AgentError::new(format!("bad color '{s}': use #rrggbb, #rrggbbaa, accent1..accent{}, text, background, white, black{doc}", p.accents.len()))
    })
}

/// Имя для `setColors`: латиница, цифры, `-` и `_`, с буквы; не занято и не похоже на цвет.
pub(crate) fn color_name_ok(name: &str) -> bool {
    let reserved = ["text", "background", "white", "black", "transparent"].contains(&name.to_ascii_lowercase().as_str())
        || name.to_ascii_lowercase().strip_prefix("accent").is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()));
    name.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && name.len() <= 40
        && !reserved
        && Color::parse(name).is_none()
}

/// Добавляет картинку из файла в документ и возвращает её id.
pub(crate) trait MediaSink {
    fn add_image(&mut self, path: &str) -> AResult<MediaInfo>;
}

/// Фон слайда или макета: всё, что `parse_fill`, и динамический фон
/// `{dynamic: образец, angle?, scale?, speed?, colors?}`.
pub(crate) fn parse_background(v: &Value, theme: &Theme, media: &mut dyn MediaSink) -> AResult<Fill> {
    match v {
        Value::Object(m) if m.contains_key("dynamic") => parse_dynamic(v, theme),
        Value::Object(m) if m.get("type").and_then(Value::as_str) == Some("dynamic") => serde_json::from_value(v.clone()).map_err(|e| AgentError::new(format!("bad fill: {e}"))),
        _ => parse_fill(v, theme, media),
    }
}

fn parse_dynamic(v: &Value, theme: &Theme) -> AResult<Fill> {
    let f = Fields::of(v, "dynamic background")?;
    f.allow(&["dynamic", "angle", "scale", "speed", "colors", "motion", "height", "peaks", "amplitude", "wavelength", "complexity", "frequency", "pattern", "background"])?;
    let id = f.str("dynamic")?.unwrap_or_default();
    let presets = mk_themes::dynamic_backgrounds();
    let Some(preset) = presets.iter().find(|p| p.id == id) else {
        let known: Vec<&str> = presets.iter().map(|p| p.id).collect();
        return Err(AgentError::new(format!("unknown dynamic background '{id}': use {}", known.join(", "))));
    };
    let mut fill = preset.fill.clone();
    let Fill::Dynamic { style, stops, angle, scale, speed, motion, height, peaks, amplitude, wavelength, complexity, frequency, pattern, background } = &mut fill else { unreachable!("образец — динамическая заливка") };
    // Ручки только своего вида, как в панели Keynote.
    let kind = dynamic_kind_name(*style);
    let own: &[&str] = match style {
        DynamicStyle::Blur => &["angle", "scale"],
        DynamicStyle::Mountains => &["motion", "height", "peaks"],
        DynamicStyle::Waves => &["amplitude", "wavelength", "background"],
        DynamicStyle::Flow => &["complexity", "frequency"],
        DynamicStyle::Drops => &["complexity", "pattern"],
    };
    for key in ["angle", "scale", "motion", "height", "peaks", "amplitude", "wavelength", "complexity", "frequency", "pattern", "background"] {
        if f.get(key).is_some() && !own.contains(&key) {
            return Err(AgentError::new(format!("'{key}' does not apply to '{id}' ({kind}: {})", own.join(", "))));
        }
    }
    if let Some(a) = f.num("angle")? {
        *angle = a.rem_euclid(360.0);
    }
    if let Some(k) = f.num_in("scale", 0.1, 10.0)? {
        *scale = k;
    }
    if let Some(sp) = f.num_in("speed", 0.0, 100.0)? {
        *speed = sp;
        if let Some(m) = motion {
            *m = sp.copysign(*m);
        }
    }
    if let Some(m) = f.num_in("motion", -100.0, 100.0)? {
        *motion = Some(m);
        *speed = m.abs();
    }
    for (key, slot) in [("height", height), ("peaks", peaks), ("amplitude", amplitude), ("wavelength", wavelength), ("complexity", complexity), ("frequency", frequency), ("pattern", pattern)] {
        if let Some(n) = f.num_in(key, 0.0, 10.0)? {
            *slot = Some(n);
        }
    }
    if let Some(c) = f.get("background") {
        *background = Some(parse_color(c, theme)?);
    }
    if let Some(colors) = f.array("colors")? {
        if colors.len() < 2 {
            return Err(AgentError::new("dynamic background needs at least 2 colors"));
        }
        let last = (colors.len() - 1) as f64;
        *stops = colors.iter().enumerate().map(|(i, c)| Ok(GradientStop { midpoint: None, offset: i as f64 / last, color: parse_color(c, theme)? })).collect::<AResult<_>>()?;
    }
    Ok(fill)
}

/// Имя вида динамического фона для агента.
pub(crate) fn dynamic_kind_name(style: DynamicStyle) -> &'static str {
    match style {
        DynamicStyle::Blur => "blur",
        DynamicStyle::Mountains => "mountains",
        DynamicStyle::Waves => "waves",
        DynamicStyle::Flow => "flow",
        DynamicStyle::Drops => "drops",
    }
}

pub(crate) fn parse_fill(v: &Value, theme: &Theme, media: &mut dyn MediaSink) -> AResult<Fill> {
    let only_background = || AgentError::new("dynamic fill applies only to slide and layout backgrounds (setSlide background)");
    match v {
        Value::Object(m) if m.contains_key("dynamic") || m.get("type").and_then(Value::as_str) == Some("dynamic") => return Err(only_background()),
        _ => {}
    }
    match v {
        Value::Null => Ok(Fill::None),
        Value::String(s) if s == "none" => Ok(Fill::None),
        Value::String(_) => Ok(Fill::Solid { color: parse_color(v, theme)? }),
        Value::Object(m) if m.contains_key("type") => serde_json::from_value(v.clone()).map_err(|e| AgentError::new(format!("bad fill: {e}"))),
        Value::Object(_) => {
            let f = Fields::of(v, "fill")?;
            if let Some(stops) = f.array("gradient")? {
                f.allow(&["gradient", "angle", "radial"])?;
                let radial = f.bool("radial")?.unwrap_or(false);
                if radial && f.has("angle") {
                    return Err(AgentError::new("'angle' does not apply to a radial gradient"));
                }
                if stops.len() < 2 {
                    return Err(AgentError::new("gradient needs at least 2 colors"));
                }
                let last = (stops.len() - 1) as f64;
                let stops = stops
                    .iter()
                    .enumerate()
                    .map(|(i, c)| match c {
                        Value::Object(_) => {
                            let sf = Fields::of(c, "gradient stop")?;
                            sf.allow(&["color", "offset", "midpoint"])?;
                            let color = parse_color(sf.get("color").ok_or_else(|| AgentError::new("gradient stop needs color"))?, theme)?;
                            Ok(GradientStop { midpoint: sf.num_in("midpoint", 0.0, 1.0)?, offset: sf.num_in("offset", 0.0, 1.0)?.unwrap_or(i as f64 / last), color })
                        }
                        c => Ok(GradientStop { midpoint: None, offset: i as f64 / last, color: parse_color(c, theme)? }),
                    })
                    .collect::<AResult<Vec<_>>>()?;
                if radial {
                    return Ok(Fill::RadialGradient { stops });
                }
                Ok(Fill::LinearGradient { angle: f.num("angle")?.unwrap_or(90.0), stops })
            } else if let Some(path) = f.str("image")? {
                f.allow(&["image", "fit", "scale", "tint"])?;
                let fit = parse_fit(f.str("fit")?)?;
                let scale = match f.num("scale")? {
                    None => None,
                    Some(_) if !matches!(fit, ImageFit::Original | ImageFit::Tile) => return Err(AgentError::new("'scale' goes only with fit original or tile")),
                    Some(p) if !(1.0..=1000.0).contains(&p) => return Err(AgentError::new("'scale' must be 1..1000 (percent)")),
                    Some(p) if p == 100.0 => None,
                    Some(p) => Some(p / 100.0),
                };
                let tint = f.get("tint").map(|v| parse_color(v, theme)).transpose()?;
                let info = media.add_image(path)?;
                Ok(Fill::Image { media: info.id, fit, scale, tint })
            } else {
                Err(AgentError::new("fill object needs gradient or image"))
            }
        }
        _ => Err(AgentError::new("fill must be a color, \"none\" or an object")),
    }
}

fn parse_fit(s: Option<&str>) -> AResult<ImageFit> {
    Ok(match s {
        None | Some("cover") => ImageFit::Cover,
        Some("contain") => ImageFit::Contain,
        Some("stretch") => ImageFit::Stretch,
        Some("original") => ImageFit::Original,
        Some("tile") => ImageFit::Tile,
        Some(o) => return Err(AgentError::new(format!("bad fit '{o}': cover, contain, stretch, original or tile"))),
    })
}

/// Имя стиля линии: сплошная, пунктиры, кисти.
pub(crate) fn parse_dash(name: Option<&str>) -> AResult<DashStyle> {
    Ok(match name {
        None | Some("solid") => DashStyle::Solid,
        Some("dash") => DashStyle::Dash,
        Some("dot") => DashStyle::Dot,
        Some("longDash") => DashStyle::LongDash,
        Some("roundDot") => DashStyle::RoundDot,
        Some("chalk") => DashStyle::Chalk,
        Some("brush") => DashStyle::Brush,
        Some("calligraphy") => DashStyle::Calligraphy,
        Some("dryBrush") => DashStyle::DryBrush,
        Some("pen") => DashStyle::Pen,
        Some(o) => return Err(AgentError::new(format!("bad dash '{o}': solid, dash, dot, longDash, roundDot or a brush: chalk, brush, calligraphy, dryBrush, pen"))),
    })
}

pub(crate) fn parse_stroke(v: &Value, theme: &Theme) -> AResult<Option<Stroke>> {
    match v {
        Value::Null => Ok(None),
        Value::String(s) if s == "none" => Ok(None),
        Value::String(_) => Ok(Some(Stroke { color: parse_color(v, theme)?, width: 2.0, dash: DashStyle::Solid })),
        Value::Object(_) => {
            let f = Fields::of(v, "stroke")?;
            f.allow(&["color", "width", "dash"])?;
            let color = match f.get("color") {
                Some(c) => parse_color(c, theme)?,
                None => theme.palette.text,
            };
            let dash = parse_dash(f.str("dash")?)?;
            Ok(Some(Stroke { color, width: f.num_in("width", 0.0, 1000.0)?.unwrap_or(2.0), dash }))
        }
        _ => Err(AgentError::new("stroke must be a color, \"none\" or {color,width,dash}")),
    }
}

// ---------- Рамка

/// `[x,y,w,h]`; при `allow_missing_height` — ещё `[x,y,w]` (высота = None).
pub(crate) fn parse_frame(v: &Value, allow_missing_height: bool) -> AResult<(f64, f64, f64, Option<f64>)> {
    let hint = "frame must be [x, y, w, h] in slide points";
    let a = v.as_array().ok_or_else(|| AgentError::new(hint))?;
    let nums = a.iter().map(|n| n.as_f64().filter(|n| n.is_finite())).collect::<Option<Vec<_>>>().ok_or_else(|| AgentError::new(hint))?;
    let out = match nums.as_slice() {
        [x, y, w, h] => (*x, *y, *w, Some(*h)),
        [x, y, w] if allow_missing_height => (*x, *y, *w, None),
        _ => return Err(AgentError::new(hint)),
    };
    check_frame(out.0, out.1, out.2, out.3.unwrap_or(1.0))?;
    Ok(out)
}

/// Предел координат и размеров рамки, точки слайда (слайд обычно 1920×1080).
pub(crate) const MAX_COORD: f64 = 100_000.0;

fn check_frame(x: f64, y: f64, w: f64, h: f64) -> AResult<()> {
    if w <= 0.0 || h <= 0.0 {
        return Err(AgentError::new("frame width and height must be > 0"));
    }
    if x.abs() > MAX_COORD || y.abs() > MAX_COORD || w > MAX_COORD || h > MAX_COORD {
        return Err(AgentError::new(format!("frame values must be within ±{MAX_COORD} slide points")));
    }
    Ok(())
}

/// Частичная правка рамки: `[x,y,w,h]` или `{x?,y?,w?,h?}`.
pub(crate) fn apply_frame(frame: &mut Frame, v: &Value) -> AResult<()> {
    if v.is_array() {
        let (x, y, w, h) = parse_frame(v, true)?;
        *frame = Frame { x, y, width: w, height: h.unwrap_or(frame.height), rotation: frame.rotation };
        return Ok(());
    }
    let f = Fields::of(v, "frame")?;
    f.allow(&["x", "y", "w", "h"])?;
    if let Some(x) = f.num("x")? {
        frame.x = x;
    }
    if let Some(y) = f.num("y")? {
        frame.y = y;
    }
    if let Some(w) = f.num("w")? {
        frame.width = w;
    }
    if let Some(h) = f.num("h")? {
        frame.height = h;
    }
    check_frame(frame.x, frame.y, frame.width, frame.height)
}

// ---------- Текст

const CHAR_KEYS: [&str; 17] = [
    "font", "size", "bold", "italic", "underline", "strike", "color", "spacing", "weight", "baseline", "caps", "script", "ligatures", "outline", "textShadow", "highlight", "charStyle",
];
const PARA_KEYS: [&str; 25] = [
    "paragraphStyle", "listStyle", "align", "direction", "lineSpacing", "spaceBefore", "spaceAfter", "bullet", "indent", "lineRule", "firstIndent", "leftIndent", "rightIndent", "bulletIndent", "textIndent", "dropCap", "bulletColor", "bulletSize", "bulletShift",
    "numberFormat", "startAt", "tieredNumbers", "restartNumbering", "paragraphBorder", "paragraphBackground",
];
const BOX_KEYS: [&str; 6] = ["valign", "autofit", "autoWidth", "columns", "columnGap", "insets"];

/// Имя стиля символов темы: `None` — ключа нет, `Some(None)` — сбросить ("none").
fn char_style_name(f: &Fields, theme: &Theme) -> AResult<Option<Option<String>>> {
    let Some(name) = f.str("charStyle")? else { return Ok(None) };
    if name.eq_ignore_ascii_case("none") {
        return Ok(Some(None));
    }
    if theme.char_style(name).is_none() {
        let names: Vec<&str> = theme.char_styles.iter().map(|c| c.name.as_str()).collect();
        return Err(AgentError::new(format!("no character style '{name}': {} or none", names.join(", "))));
    }
    Ok(Some(Some(name.to_string())))
}

fn char_style_into(f: &Fields, theme: &Theme, cs: &mut CharStyle) -> AResult<()> {
    if let Some(v) = f.str("font")? {
        cs.font_family = Some(v.to_string());
    }
    if let Some(v) = f.num_in("size", 0.0, 2000.0)? {
        if v <= 0.0 {
            return Err(AgentError::new("size must be > 0"));
        }
        cs.font_size = Some(v);
    }
    if let Some(v) = f.bool("bold")? {
        cs.bold = Some(v);
    }
    if let Some(v) = f.bool("italic")? {
        cs.italic = Some(v);
    }
    if let Some(v) = f.bool("underline")? {
        cs.underline = Some(v);
    }
    if let Some(v) = f.bool("strike")? {
        cs.strikethrough = Some(v);
    }
    if let Some(v) = f.get("color") {
        cs.color = Some(parse_color(v, theme)?);
    }
    if let Some(v) = f.num_in("spacing", -1000.0, 1000.0)? {
        cs.letter_spacing = Some(v);
    }
    if let Some(v) = f.num_in("weight", 100.0, 900.0)? {
        cs.font_weight = Some(v.round() as u16);
    }
    if let Some(v) = f.num_in("baseline", -1000.0, 1000.0)? {
        cs.baseline_shift = Some(v);
    }
    if let Some(v) = f.str("caps")? {
        cs.capitalization = Some(match v {
            "none" => Capitalization::None,
            "all" => Capitalization::AllCaps,
            "small" => Capitalization::SmallCaps,
            "title" => Capitalization::TitleCase,
            "start" => Capitalization::StartCase,
            o => return Err(AgentError::new(format!("bad caps '{o}': none, all, small, title or start"))),
        });
    }
    if let Some(v) = f.str("script")? {
        cs.script = Some(match v {
            "none" => TextScript::None,
            "super" => TextScript::Superscript,
            "sub" => TextScript::Subscript,
            o => return Err(AgentError::new(format!("bad script '{o}': none, super or sub"))),
        });
    }
    if let Some(v) = f.str("ligatures")? {
        cs.ligatures = Some(match v {
            "default" => Ligatures::Default,
            "none" => Ligatures::None,
            "all" => Ligatures::All,
            o => return Err(AgentError::new(format!("bad ligatures '{o}': default, none or all"))),
        });
    }
    if let Some(v) = f.get("outline") {
        cs.outline = Some(parse_text_outline(v, cs.outline.as_ref(), theme)?);
    }
    if let Some(v) = f.get("textShadow") {
        cs.text_shadow = Some(parse_text_shadow(v, cs.text_shadow.as_ref(), theme)?);
    }
    if let Some(v) = f.get("highlight") {
        cs.highlight = Some(match v {
            Value::String(s) if s == "none" => Color::TRANSPARENT,
            _ => parse_color(v, theme)?,
        });
    }
    Ok(())
}

/// «Контурный»: `true`/`false` или `{color, width, dash}` (включает контур).
fn parse_text_outline(v: &Value, current: Option<&TextOutline>, theme: &Theme) -> AResult<TextOutline> {
    let mut o = current.cloned().unwrap_or_default();
    match v {
        Value::Bool(on) => o.on = *on,
        Value::Object(_) => {
            let f = Fields::of(v, "outline")?;
            f.allow(&["color", "width", "dash"])?;
            o.on = true;
            if let Some(c) = f.get("color") {
                o.color = parse_color(c, theme)?;
            }
            if let Some(w) = f.num_in("width", 0.0, 100.0)? {
                o.width = w;
            }
            if f.has("dash") {
                o.dash = parse_dash(f.str("dash")?)?;
            }
        }
        _ => return Err(AgentError::new("outline must be true, false or {color, width, dash}")),
    }
    Ok(o)
}

/// «С тенью»: `true`/`false` или `{color, opacity, blur, distance, angle}` (включает тень).
fn parse_text_shadow(v: &Value, current: Option<&TextShadow>, theme: &Theme) -> AResult<TextShadow> {
    let mut s = current.cloned().unwrap_or_default();
    match v {
        Value::Bool(on) => s.on = *on,
        Value::Object(_) => {
            let f = Fields::of(v, "textShadow")?;
            f.allow(&["color", "opacity", "blur", "distance", "angle"])?;
            s.on = true;
            if let Some(c) = f.get("color") {
                s.color = parse_color(c, theme)?;
            }
            if let Some(a) = f.num_in("opacity", 0.0, 1.0)? {
                s.color.a = (a * 255.0).round() as u8;
            }
            if let Some(b) = f.num_in("blur", 0.0, 100.0)? {
                s.blur = b;
            }
            let angle = f.num_in("angle", -3600.0, 3600.0)?;
            let distance = f.num_in("distance", 0.0, 1000.0)?;
            if angle.is_some() || distance.is_some() {
                let (a, d) = (angle.unwrap_or(s.angle()), distance.unwrap_or(s.distance()));
                s.set_polar(a, d);
            }
        }
        _ => return Err(AgentError::new("textShadow must be true, false or {color, opacity, blur, distance, angle}")),
    }
    Ok(s)
}

/// «Стили абзацев» темы: `None` — ключа нет, `Some(None)` — "none" (стиль роли текста).
pub(crate) fn paragraph_style_name(f: &Fields, theme: &Theme) -> AResult<Option<Option<String>>> {
    let Some(name) = f.str("paragraphStyle")? else { return Ok(None) };
    if name.eq_ignore_ascii_case("none") {
        return Ok(Some(None));
    }
    if theme.paragraph_style(name).is_none() {
        let names: Vec<&str> = theme.paragraph_styles.iter().map(|s| s.name.as_str()).collect();
        return Err(AgentError::new(format!("no paragraph style '{name}': {} or none", names.join(", "))));
    }
    Ok(Some(Some(name.to_string())))
}

/// Стиль абзаца, как щелчок по строке окна Keynote: свои поля шрифта и абзаца снимаются (поля списка остаются).
pub(crate) fn use_paragraph_style(content: &mut TextContent, name: Option<String>) {
    content.char_style = CharStyle::default();
    content.paragraph_style = ParagraphStyle { style_name: name, ..content.paragraph_style.list_only() };
    for p in &mut content.body.paragraphs {
        p.style = ParagraphStyle { style_name: None, ..p.style.list_only() };
        p.runs.iter_mut().for_each(|r| r.style = CharStyle::default());
    }
}

/// «Стили списков» темы: имя стиля — поля списка абзаца из него, свои поля списка снимаются.
fn list_style_into(f: &Fields, ps: &mut ParagraphStyle, theme: &Theme) -> AResult<bool> {
    let Some(name) = f.str("listStyle")? else { return Ok(false) };
    if theme.list_style(name).is_none() {
        let names: Vec<&str> = theme.list_styles.iter().map(|s| s.name.as_str()).collect();
        return Err(AgentError::new(format!("no list style '{name}': {}", names.join(", "))));
    }
    ps.clear_list_part();
    ps.list_style = Some(name.to_string());
    Ok(true)
}

/// `bullet: "image:media:<id>"` — своя картинка пункта (так становится `bulletImage` с путём к файлу).
pub(crate) const BULLET_IMAGE_MEDIA: &str = "image:media:";

/// `"image"` — первая картинка галереи, `"image:<имя>"` — картинка галереи по имени.
fn bullet_picture(v: &str) -> AResult<Option<BulletPicture>> {
    if let Some(id) = v.strip_prefix(BULLET_IMAGE_MEDIA) {
        return Ok(Some(BulletPicture::Custom { media: MediaId(id.to_string()) }));
    }
    let name = match v.strip_prefix("image") {
        Some("") => return Ok(Some(BulletPicture::default())),
        Some(rest) => match rest.strip_prefix(':') {
            Some(n) => n,
            None => return Ok(None),
        },
        None => return Ok(None),
    };
    BulletPicture::from_name(name).map(Some).ok_or_else(|| {
        let all: Vec<&str> = BulletPicture::GALLERY.iter().map(|p| p.name()).collect();
        AgentError::new(format!("bad bullet image '{name}': image:{} or bulletImage with a file path", all.join(", image:")))
    })
}

fn para_style_into(f: &Fields, ps: &mut ParagraphStyle, theme: &Theme) -> AResult<()> {
    // Сначала стиль списка: ключи списка рядом с ним ложатся поверх («*»).
    list_style_into(f, ps, theme)?;
    if let Some(v) = f.str("align")? {
        ps.align = Some(match v {
            "left" => TextAlign::Left,
            "center" => TextAlign::Center,
            "right" => TextAlign::Right,
            "justify" => TextAlign::Justify,
            "auto" => TextAlign::Auto,
            o => return Err(AgentError::new(format!("bad align '{o}': left, center, right, justify or auto"))),
        });
    }
    // «Изменить направление текста» Keynote: своё направление письма, auto — по первой букве.
    if let Some(v) = f.str("direction")? {
        ps.direction = match v {
            "ltr" => Some(TextDirection::LeftToRight),
            "rtl" => Some(TextDirection::RightToLeft),
            "auto" => None,
            o => return Err(AgentError::new(format!("bad direction '{o}': ltr, rtl or auto"))),
        };
    }
    if let Some(v) = f.num_in("lineSpacing", 0.0, 2000.0)? {
        ps.line_spacing = Some(v);
    }
    if let Some(v) = f.str("lineRule")? {
        ps.line_spacing_rule = Some(match v {
            "multiple" => LineSpacingRule::Multiple,
            "exactly" => LineSpacingRule::Exactly,
            "atLeast" => LineSpacingRule::AtLeast,
            o => return Err(AgentError::new(format!("bad lineRule '{o}': multiple, exactly or atLeast (lineSpacing is a multiplier or points)"))),
        });
    }
    if let Some(v) = f.num_in("firstIndent", -10000.0, 10000.0)? {
        ps.first_line_indent = Some(v);
    }
    if let Some(v) = f.num_in("leftIndent", 0.0, 10000.0)? {
        ps.left_indent = Some(v);
    }
    if let Some(v) = f.num_in("rightIndent", 0.0, 10000.0)? {
        ps.right_indent = Some(v);
    }
    if let Some(v) = f.num_in("bulletIndent", 0.0, 10000.0)? {
        ps.bullet_indent = Some(v);
    }
    if let Some(v) = f.num_in("textIndent", 0.0, 10000.0)? {
        ps.text_indent = Some(v);
    }
    if let Some(v) = f.num_in("dropCap", 0.0, 10.0)? {
        ps.drop_cap_lines = Some(v.round() as u8);
    }
    if let Some(v) = f.num_in("spaceBefore", 0.0, 10000.0)? {
        ps.space_before = Some(v);
    }
    if let Some(v) = f.num_in("spaceAfter", 0.0, 10000.0)? {
        ps.space_after = Some(v);
    }
    if let Some(v) = f.num_in("indent", 0.0, 10000.0)? {
        ps.indent_per_level = Some(v);
    }
    if let Some(v) = f.str("bullet")? {
        let was_picture = matches!(ps.bullet, Some(Bullet::Image { .. }));
        ps.bullet = Some(match v {
            "none" => Bullet::None,
            "numbered" => Bullet::numbered(),
            c => match bullet_picture(c)? {
                Some(picture) => Bullet::Image { picture },
                None => Bullet::Char { char: c.to_string() },
            },
        });
        // Как у Keynote: тип «Пункты‑картинки» сразу с размером 80 %, если размер не назван.
        if matches!(ps.bullet, Some(Bullet::Image { .. })) && !was_picture && !f.has("bulletSize") {
            ps.bullet_size = Some(BULLET_PICTURE_DEFAULT_SIZE);
        }
    }
    // «Цифры» Keynote: вид номера, «Начать с», «Многоуровневая нумерация», «Начать с:» вместо «Продолжать».
    // Любой из ключей делает маркер номером; чего не назвали — как было у номера или по умолчанию.
    if ["numberFormat", "startAt", "tieredNumbers", "restartNumbering"].iter().any(|k| f.has(k)) {
        let (mut start, mut format, mut tiered, mut restart) = match &ps.bullet {
            Some(Bullet::Numbered { start, format, tiered, restart }) => (*start, *format, *tiered, *restart),
            _ => (1, ListNumberFormat::default(), false, false),
        };
        if let Some(v) = f.str("numberFormat")? {
            format = ListNumberFormat::from_sample(v).ok_or_else(|| {
                let all: Vec<String> = ListNumberFormat::ALL.iter().map(|f| f.label(1)).collect();
                AgentError::new(format!("bad numberFormat '{v}': one of {}", all.join(" ")))
            })?;
        }
        if let Some(v) = f.num_in("startAt", 0.0, 9999.0)? {
            start = v.round() as u32;
        }
        if let Some(v) = f.bool("tieredNumbers")? {
            tiered = v;
        }
        if let Some(v) = f.bool("restartNumbering")? {
            restart = v;
        }
        // Как у Keynote: смена вида номера переносит отступ «Число» по умолчанию (римские — 36 пт), если свой не задан.
        let old_default = match &ps.bullet {
            Some(Bullet::Numbered { format, .. }) => format.default_bullet_indent(),
            _ => 0.0,
        };
        if !f.has("bulletIndent") && ps.bullet_indent.is_none_or(|v| v == old_default) && format.default_bullet_indent() != old_default {
            ps.bullet_indent = Some(format.default_bullet_indent());
        }
        ps.bullet = Some(Bullet::Numbered { start, format, tiered, restart });
    }
    if let Some(v) = f.get("bulletColor") {
        ps.bullet_color = match v.as_str() {
            Some("none") => None,
            _ => Some(parse_color(v, theme).map_err(|e| e.context("bulletColor (\"none\" = as the text)"))?),
        };
    }
    // «Пункт › Размер» Keynote: проценты от кегля текста.
    if let Some(v) = f.num_in("bulletSize", 10.0, 400.0)? {
        ps.bullet_size = Some(v / 100.0);
    }
    // «Пункт › Выровнять» Keynote: точки вверх, минус — вниз.
    if let Some(v) = f.num_in("bulletShift", -1000.0, 1000.0)? {
        ps.bullet_shift = Some(v);
    }
    if let Some(v) = f.get("paragraphBorder") {
        ps.border = parse_paragraph_border(v, ps.border.clone(), theme)?;
    }
    // «Фон абзаца» Keynote.
    if let Some(v) = f.get("paragraphBackground") {
        ps.background = match v.as_str() {
            Some("none") => None,
            _ => Some(parse_color(v, theme).map_err(|e| e.context("paragraphBackground (\"none\" = off)"))?),
        };
    }
    Ok(())
}

/// «Границы абзаца» Keynote: `"none"` или `{sides, color, width, dash, offset, rounded}`;
/// неназванное — как было или как у Keynote при выборе линии (чёрная 1 пт над текстом, сдвиг 6).
fn parse_paragraph_border(v: &Value, was: Option<ParagraphBorder>, theme: &Theme) -> AResult<Option<ParagraphBorder>> {
    let hint = "paragraphBorder must be \"none\" or {sides: \"top bottom left right\" | \"all\", color, width, dash, offset, rounded}";
    if v.as_str() == Some("none") || v.is_null() {
        return Ok(None);
    }
    if !v.is_object() {
        return Err(AgentError::new(hint));
    }
    let f = Fields::of(v, "paragraphBorder")?;
    f.allow(&["sides", "color", "width", "dash", "offset", "rounded"])?;
    let mut b = was.unwrap_or_default();
    if let Some(sides) = f.str("sides")? {
        let words: Vec<&str> = sides.split([' ', ',']).filter(|w| !w.is_empty()).collect();
        let all = words == ["all"];
        for w in &words {
            if !matches!(*w, "top" | "bottom" | "left" | "right" | "all") || (*w == "all" && words.len() > 1) {
                return Err(AgentError::new(format!("bad sides '{sides}': any of top bottom left right, or all")));
            }
        }
        let on = |name: &str| all || words.contains(&name);
        (b.top, b.bottom, b.left, b.right) = (on("top"), on("bottom"), on("left"), on("right"));
        if !(b.top || b.bottom || b.left || b.right) {
            return Ok(None);
        }
    }
    if let Some(c) = f.get("color") {
        b.stroke.color = parse_color(c, theme)?;
    }
    if let Some(w) = f.num_in("width", 0.0, 100.0)? {
        b.stroke.width = w;
    }
    if f.has("dash") {
        b.stroke.dash = parse_dash(f.str("dash")?)?;
    }
    if let Some(o) = f.num_in("offset", 0.0, 100.0)? {
        b.offset = o;
    }
    if let Some(r) = f.bool("rounded")? {
        b.rounded = r;
    }
    // Как у Keynote: «Закругленные углы» — только при всех четырёх линиях.
    if !b.is_box() {
        b.rounded = false;
    }
    Ok(Some(b))
}

/// Ключи агента, которые меняют поля списка.
const LIST_KEYS: [&str; 11] =
    ["bullet", "indent", "bulletIndent", "textIndent", "bulletColor", "bulletSize", "bulletShift", "numberFormat", "startAt", "tieredNumbers", "restartNumbering"];

/// Как у Keynote: правка списка у текста без своего стиля оставляет показанный стиль, и тот получает «*»
/// («Цифры» в «Нет» дают «Нет*», римские — тоже «Нет*», а не похожий по виду стиль).
fn keep_shown_list_style(content: &mut TextContent, theme: &Theme) {
    let cascade = TextStyleCascade::new(theme, content);
    let first = content.body.paragraphs.first().map(|p| p.style.clone()).unwrap_or_default();
    if cascade.paragraph_partial(&first).list_style.is_some() {
        return;
    }
    if let Some(shown) = theme.list_style_shown(None, &cascade.paragraph(&first)) {
        content.paragraph_style.list_style = Some(shown.name);
    }
}

/// Ключи, которыми агент включает маркер списка (символ, картинку или номер).
fn names_marker(f: &Fields) -> AResult<bool> {
    let bullet_on = f.str("bullet")?.is_some_and(|b| b != "none");
    Ok(!f.has("listStyle") && (bullet_on || ["numberFormat", "startAt", "tieredNumbers", "restartNumbering"].iter().any(|k| f.has(k))))
}

/// Стиль списка темы того же вида, что маркер: символ — «Пункт», картинка — «Изображение», номер — свой вид номера.
pub(crate) fn theme_list_look<'t>(theme: &'t Theme, bullet: &Bullet) -> Option<&'t ParagraphStyle> {
    let styles = || theme.list_styles.iter().map(|s| &s.style);
    match bullet {
        Bullet::Char { .. } => styles().find(|s| matches!(s.bullet, Some(Bullet::Char { .. }))),
        Bullet::Image { .. } => styles().find(|s| matches!(s.bullet, Some(Bullet::Image { .. }))),
        Bullet::Numbered { format, .. } => styles()
            .find(|s| matches!(&s.bullet, Some(Bullet::Numbered { format: f, .. }) if f.kind == format.kind))
            .or_else(|| styles().find(|s| matches!(s.bullet, Some(Bullet::Numbered { .. })))),
        _ => None,
    }
}

/// Как у Keynote: маркер, который агент включил там, где маркера не было, встаёт с отступами и размером
/// стиля списка темы; смена маркера на другой того же вида оставляет прежние отступы и размер (`was`).
/// Названные агентом числа и значения, уже поставленные по правилам Keynote, не трогаются.
fn adopt_theme_list_look(ps: &mut ParagraphStyle, before: &ParagraphStyle, f: &Fields, theme: &Theme, was: Option<&ResolvedParagraphStyle>) {
    let Some(bullet) = ps.bullet.clone() else { return };
    let kept;
    // Прежние отступы держит только маркер того же вида: картинка шире символа, номер — свой отступ.
    let kind_changed = was.is_some_and(|r| std::mem::discriminant(&r.bullet) != std::mem::discriminant(&bullet));
    let was = was.filter(|_| !kind_changed);
    let look = match was {
        Some(r) => {
            kept = ParagraphStyle {
                indent_per_level: Some(r.indent_per_level),
                bullet_indent: r.bullet_indent,
                text_indent: r.text_indent,
                bullet_size: Some(r.bullet_size),
                bullet_shift: Some(r.bullet_shift),
                ..Default::default()
            };
            &kept
        }
        None => match theme_list_look(theme, &bullet) {
            Some(look) => look,
            None => return,
        },
    };
    let free = |key: &str, now: Option<f64>, was: Option<f64>| !f.has(key) && now == was;
    if free("indent", ps.indent_per_level, before.indent_per_level) && ps.indent_per_level.is_none() {
        ps.indent_per_level = look.indent_per_level;
    }
    if free("bulletIndent", ps.bullet_indent, before.bullet_indent) && ps.bullet_indent.is_none() {
        ps.bullet_indent = look.bullet_indent;
    }
    // Текстовый блок держит отступ 0 «на случай пунктов» — это не число агента.
    if free("textIndent", ps.text_indent, before.text_indent) && (was.is_some() || ps.text_indent.is_none_or(|v| v == TEXT_BOX_TEXT_INDENT)) {
        ps.text_indent = look.text_indent;
    }
    // Размер и подъём у каждого вида маркера свои: при смене вида они берутся у нового, отступы остаются.
    if free("bulletSize", ps.bullet_size, before.bullet_size) && (kind_changed || ps.bullet_size.is_none()) {
        ps.bullet_size = look.bullet_size;
    }
    if free("bulletShift", ps.bullet_shift, before.bullet_shift) && (kind_changed || ps.bullet_shift.is_none()) {
        ps.bullet_shift = look.bullet_shift;
    }
}

/// Список у основы текста (без своих полей абзацев), если там есть маркер.
fn base_marker(content: &TextContent, theme: &Theme) -> Option<ResolvedParagraphStyle> {
    let cascade = TextStyleCascade::new(theme, content);
    let mut resolved = cascade.paragraph(&ParagraphStyle::default());
    // Пустой отступ текста рисуется как 1,1 кегля; стиль «Нет» дал бы 0 — держим видимое число.
    let size = cascade.run(&CharStyle::default()).font_size;
    resolved.text_indent = Some(resolved.text_indent.unwrap_or(mk_model::default_text_indent(size)));
    (!matches!(resolved.bullet, Bullet::None)).then_some(resolved)
}

/// Абзацы `text[i].style`, где агент включил маркер у текста без маркера, берут вид стиля списка темы.
pub(crate) fn adopt_paragraph_list_looks(content: &mut TextContent, text: &Value, theme: &Theme) -> AResult<()> {
    let Value::Array(items) = text else { return Ok(()) };
    if base_marker(content, theme).is_some() {
        return Ok(());
    }
    for (item, p) in items.iter().zip(content.body.paragraphs.iter_mut()) {
        let Some(sv) = item.get("style") else { continue };
        let f = Fields::of(sv, "style")?;
        if names_marker(&f)? {
            adopt_theme_list_look(&mut p.style, &ParagraphStyle::default(), &f, theme, None);
        }
    }
    Ok(())
}

/// Стиль всего текста объекта.
/// Абзацы текста при стиле на весь объект.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum OwnParagraphValues {
    /// Текст был раньше: свои значения абзацев в полях стиля снимаются, как у Keynote.
    Clear,
    /// Текст пришёл в том же вызове: значения, заданные абзацам, остаются.
    Keep,
}

pub(crate) fn apply_text_style(content: &mut TextContent, v: &Value, theme: &Theme, own: OwnParagraphValues) -> AResult<()> {
    let f = Fields::of(v, "style")?;
    let allowed: Vec<&str> = CHAR_KEYS.iter().chain(PARA_KEYS.iter()).chain(BOX_KEYS.iter()).copied().collect();
    f.allow(&allowed)?;
    if let Some(name) = paragraph_style_name(&f, theme)? {
        use_paragraph_style(content, name);
    }
    let mut given = CharStyle::default();
    // «true/false» у контура и тени только включают и выключают — настройки берутся у текста.
    if f.has("outline") {
        given.outline = content.char_style.outline.clone();
    }
    if f.has("textShadow") {
        given.text_shadow = content.char_style.text_shadow.clone();
    }
    char_style_into(&f, theme, &mut given)?;
    restyle_main_runs(content, &given, theme);
    content.char_style = content.char_style.merged(&given);
    // До «показанного стиля»: тот может сменить стиль списка под текстом (тема → «Нет»).
    let was = base_marker(content, theme);
    if !f.has("listStyle") && LIST_KEYS.iter().any(|k| f.has(k)) {
        keep_shown_list_style(content, theme);
    }
    let before = content.paragraph_style.clone();
    para_style_into(&f, &mut content.paragraph_style, theme)?;
    if names_marker(&f)? {
        adopt_theme_list_look(&mut content.paragraph_style, &before, &f, theme, was.as_ref());
    }
    if own == OwnParagraphValues::Clear {
        // Как в Keynote: формат на весь объект действует на все абзацы — их свои значения тех же полей снимаются.
        let mut given_paragraph = ParagraphStyle::default();
        para_style_into(&f, &mut given_paragraph, theme)?;
        for p in content.body.paragraphs.iter_mut() {
            p.style = p.style.without(&given_paragraph);
            if f.has("listStyle") {
                // Стиль списка снимает и поля списка абзаца (маркер, отступы, нумерацию).
                p.style.clear_list_part();
                p.style.list_style = None;
            }
            if f.has("bulletColor") {
                // «none» (как у текста) в стиле не остаётся полем — снимается отдельно.
                p.style.bullet_color = None;
            }
        }
    }
    if let Some(v) = f.str("valign")? {
        content.vertical_align = match v {
            "top" => VerticalAlign::Top,
            "middle" => VerticalAlign::Middle,
            "bottom" => VerticalAlign::Bottom,
            o => return Err(AgentError::new(format!("bad valign '{o}': top, middle or bottom"))),
        };
    }
    if let Some(v) = f.num_in("columns", 1.0, 16.0)? {
        content.columns = v.round() as u32;
    }
    if let Some(v) = f.num_in("columnGap", 0.0, 1000.0)? {
        content.column_gap = v;
    }
    if let Some(v) = f.get("insets") {
        let bad = || AgentError::new("insets must be points: one number for all sides or [top, right, bottom, left]");
        let n = |v: &Value| v.as_f64().filter(|n| (0.0..=1000.0).contains(n)).ok_or_else(bad);
        content.insets = match v {
            Value::Array(a) if a.len() == 4 => Insets { top: n(&a[0])?, right: n(&a[1])?, bottom: n(&a[2])?, left: n(&a[3])? },
            Value::Number(_) => {
                let x = n(v)?;
                Insets { top: x, right: x, bottom: x, left: x }
            }
            _ => return Err(bad()),
        };
    }
    if let Some(name) = char_style_name(&f, theme)? {
        for r in content.body.paragraphs.iter_mut().flat_map(|p| p.runs.iter_mut()) {
            r.char_style_name = name.clone();
        }
    }
    if let Some(v) = f.str("autofit")? {
        content.autofit = match v {
            "none" => AutoFit::None,
            "shrink" => AutoFit::ShrinkText,
            "grow" => AutoFit::GrowHeight,
            o => return Err(AgentError::new(format!("bad autofit '{o}': none, shrink or grow"))),
        };
    }
    // Ширина по тексту, как у нового блока Keynote.
    if let Some(on) = f.bool("autoWidth")? {
        content.auto_width = on.then_some(true);
    }
    Ok(())
}

/// Стиль объекта меняет основной текст: куски, у которых поле совпадает с
/// видом первого куска, начинают следовать объекту. Куски другого вида
/// (сноска мельче, акцент жирным) остаются как были. Цвет — как в Keynote
/// «выделил всё и покрасил»: весь текст, даже куски своего цвета.
fn restyle_main_runs(content: &mut TextContent, given: &CharStyle, theme: &Theme) {
    if let Some(color) = given.color {
        for r in content.body.paragraphs.iter_mut().flat_map(|p| p.runs.iter_mut()) {
            // Цвет стиля символов перекрыл бы цвет объекта — тогда цвет у куска.
            let named = r.char_style_name.as_deref().and_then(|n| theme.char_style(n)).is_some_and(|s| s.color.is_some());
            r.style.color = named.then_some(color);
        }
    }
    let base = content.char_style.clone();
    let runs: Vec<&mut TextRun> = content.body.paragraphs.iter_mut().flat_map(|p| p.runs.iter_mut()).collect();
    macro_rules! follow {
        ($($field:ident),*) => {{
            let mut runs = runs;
            $(
                if given.$field.is_some() {
                    let main = runs.first().map(|r| r.style.$field.clone().or_else(|| base.$field.clone())).flatten();
                    for r in runs.iter_mut() {
                        if r.style.$field.is_some() && r.style.$field == main {
                            r.style.$field = None;
                        }
                    }
                }
            )*
        }};
    }
    follow!(font_family, font_size, bold, italic, underline, strikethrough, letter_spacing, font_weight, baseline_shift, capitalization, script, ligatures, outline, text_shadow, highlight);
}

/// Новый текст объекта выглядит как прежний: каждый абзац берёт стиль
/// абзаца с тем же номером (лишние — последнего), его куски — вид первого
/// куска того абзаца. Заданное в новом тексте явно — главнее.
pub(crate) fn keep_text_look(old: &TextBody, new: &mut TextBody) {
    let Some(last) = old.paragraphs.last() else { return };
    for (i, p) in new.paragraphs.iter_mut().enumerate() {
        let was = old.paragraphs.get(i).unwrap_or(last);
        p.style = was.style.merged(&p.style);
        let Some(first) = was.runs.first() else { continue };
        for r in &mut p.runs {
            r.style = first.style.merged(&r.style);
            if r.char_style_name.is_none() {
                r.char_style_name = first.char_style_name.clone();
            }
        }
    }
}

/// Текст: строка (абзац на строку, табы в начале — уровень списка) или
/// список абзацев `{text|runs, level, style}`.
pub(crate) fn parse_text(v: &Value, theme: &Theme) -> AResult<TextBody> {
    match v {
        Value::String(s) => Ok(TextBody {
            paragraphs: s
                .split('\n')
                .map(|line| {
                    let level = line.chars().take_while(|c| *c == '\t').count();
                    let mut p = Paragraph::plain(&line[level..]);
                    p.level = level.min(8) as u8;
                    p
                })
                .collect(),
        }),
        Value::Array(items) => {
            let paragraphs = items.iter().enumerate().map(|(i, item)| parse_paragraph(item, theme).map_err(|e| e.context(format!("text[{i}]")))).collect::<AResult<Vec<_>>>()?;
            Ok(TextBody { paragraphs })
        }
        _ => Err(AgentError::new("text must be a string or an array of paragraphs")),
    }
}

fn parse_paragraph(v: &Value, theme: &Theme) -> AResult<Paragraph> {
    if let Value::String(s) = v {
        return Ok(Paragraph::plain(s.as_str()));
    }
    let f = Fields::of(v, "paragraph")?;
    f.allow(&["text", "runs", "level", "style"])?;
    let mut p = Paragraph::default();
    if let Some(runs) = f.array("runs")? {
        for (i, r) in runs.iter().enumerate() {
            let rf = Fields::of(r, "run")?;
            rf.allow(&["text", "style"]).map_err(|e| e.context(format!("runs[{i}]")))?;
            let mut style = CharStyle::default();
            if let Some(sv) = rf.get("style") {
                let sf = Fields::of(sv, "style")?;
                sf.allow(&CHAR_KEYS).map_err(|e| e.context(format!("runs[{i}].style")))?;
                char_style_into(&sf, theme, &mut style)?;
            }
            let name = match rf.get("style") {
                Some(sv) => char_style_name(&Fields::of(sv, "style")?, theme)?.flatten(),
                None => None,
            };
            p.runs.push(TextRun { text: rf.req_str("text")?.to_string(), style, char_style_name: name });
        }
    } else {
        p.runs.push(TextRun { text: f.req_str("text")?.to_string(), ..Default::default() });
    }
    p.level = f.uint("level")?.unwrap_or(0).min(8) as u8;
    if let Some(sv) = f.get("style") {
        let sf = Fields::of(sv, "style")?;
        let allowed: Vec<&str> = CHAR_KEYS.iter().chain(PARA_KEYS.iter()).copied().collect();
        sf.allow(&allowed)?;
        if let Some(name) = paragraph_style_name(&sf, theme)? {
            p.style = ParagraphStyle { style_name: name, ..p.style.list_only() };
        }
        para_style_into(&sf, &mut p.style, theme)?;
        // Стиль символов абзаца — на все его куски, поверх их собственного.
        let mut cs = CharStyle::default();
        char_style_into(&sf, theme, &mut cs)?;
        let name = char_style_name(&sf, theme)?;
        for r in &mut p.runs {
            r.style = cs.merged(&r.style);
            if let Some(n) = &name {
                r.char_style_name = n.clone();
            }
        }
    }
    Ok(p)
}

pub(crate) fn parse_role(s: Option<&str>, default: TextRole) -> AResult<TextRole> {
    Ok(match s {
        None => default,
        Some("title") => TextRole::Title,
        Some("subtitle") => TextRole::Subtitle,
        Some("body") => TextRole::Body,
        Some("caption") => TextRole::Caption,
        Some("label") => TextRole::Label,
        Some("textBox" | "text_box") => TextRole::TextBox,
        Some(o) => return Err(AgentError::new(format!("bad role '{o}': title, subtitle, body, caption, label or textBox"))),
    })
}

// ---------- Фигуры

/// Изгиб новой «Кривой», пункты.
pub(crate) const CURVE_BEND: f64 = 60.0;

pub(crate) fn parse_shape(v: &Value) -> AResult<ShapeGeometry> {
    parse_shape_in(v, 1.0, 1.0)
}

/// Фигура в рамке `w × h` пт: ручки округлых вершин пути по точкам считаются в пунктах.
pub(crate) fn parse_shape_in(v: &Value, w: f64, h: f64) -> AResult<ShapeGeometry> {
    let (kind, f) = match v {
        Value::String(s) => (s.as_str(), None),
        Value::Object(m) => {
            let f = Fields { map: m };
            f.allow(&["type", "cornerRadius", "sides", "points", "innerRatio", "arrowStart", "arrowEnd", "startHead", "endHead", "bend", "d", "nodes", "closed", "startRight", "startBottom", "vertical", "middle", "via", "name", "category", "connector"])?;
            (f.req_str("type")?, Some(f))
        }
        _ => return Err(AgentError::new("shape must be a name or {type,…}")),
    };
    let num = |k: &str, d: f64| -> AResult<f64> { Ok(match &f { Some(f) => f.num(k)?.unwrap_or(d), None => d }) };
    let int = |k: &str, d: u32| -> AResult<u32> { Ok(match &f { Some(f) => f.uint(k)?.unwrap_or(d), None => d }) };
    let flag = |k: &str, d: bool| -> AResult<bool> { Ok(match &f { Some(f) => f.bool(k)?.unwrap_or(d), None => d }) };
    // Изгиб кривой в пунктах; 0 — прямая линия.
    let bend_or = |d: Option<f64>| -> AResult<Option<f64>> {
        Ok(match &f { Some(f) => f.num("bend")?.or(d), None => d }.filter(|b| b.abs() > 1e-9))
    };
    let bend = || bend_or(None);
    // Концы линии: вид (startHead/endHead) главнее флажка стрелки.
    let head = |k: &str, arrow: &str, d: bool| -> AResult<LineEnd> {
        match f.as_ref().map(|f| f.str(k)).transpose()?.flatten() {
            Some(name) => parse_line_end(name),
            None => Ok(if flag(arrow, d)? { LineEnd::Arrow } else { LineEnd::None }),
        }
    };
    let line = |end_arrow: bool, bend: Option<f64>| -> AResult<ShapeGeometry> {
        Ok(ShapeGeometry::line(head("startHead", "arrowStart", false)?, head("endHead", "arrowEnd", end_arrow)?, bend))
    };
    let mut g = match kind {
        "rectangle" | "rect" => ShapeGeometry::Rectangle,
        "roundedRectangle" | "rounded" => ShapeGeometry::RoundedRectangle { corner_radius: num("cornerRadius", 15.0)? },
        "ellipse" | "circle" | "oval" => ShapeGeometry::Ellipse,
        "triangle" => ShapeGeometry::Triangle,
        "diamond" => ShapeGeometry::Diamond,
        "polygon" => ShapeGeometry::Polygon { sides: int("sides", 5)?.max(3) },
        "star" => ShapeGeometry::Star { points: int("points", 5)?.max(3), inner_ratio: num("innerRatio", 0.38)? },
        "arrow" => ShapeGeometry::Arrow,
        "rightTriangle" => ShapeGeometry::RightTriangle,
        "doubleArrow" => ShapeGeometry::DoubleArrow,
        "quoteBubble" => ShapeGeometry::QuoteBubble,
        "callout" => ShapeGeometry::Callout,
        "line" => line(false, bend()?)?,
        "arrowLine" => line(true, bend()?)?,
        // «Кривая» из раздела линий Keynote: линия, выгнутая вверх.
        "curve" => line(false, bend_or(Some(CURVE_BEND))?)?,
        // «Углом» у Keynote: от левого верхнего угла рамки вниз и вправо; соединительная — между сторонами объектов.
        "elbow" => line(false, None)?.with_elbow(Some(Elbow::new(
            flag("startRight", false)?,
            flag("startBottom", false)?,
            flag("vertical", true)?,
            num("middle", 1.0)?.clamp(0.0, 1.0),
        )
        .with_via(match f.as_ref().map(|f| f.array("via")).transpose()?.flatten() {
            Some(v) => match v.as_slice() {
                [x, y] => Some((x.as_f64().ok_or_else(|| AgentError::new("via: [x, y] in pt"))?, y.as_f64().ok_or_else(|| AgentError::new("via: [x, y] in pt"))?)),
                _ => return Err(AgentError::new("via: [x, y] in pt")),
            },
            None => None,
        }))),
        "path" => {
            let f = f.as_ref().ok_or_else(|| AgentError::new("path shape needs d (SVG path in 0..1 units) or nodes"))?;
            let mut g = match (f.get("d"), f.array("nodes")?) {
                (Some(_), Some(_)) => return Err(AgentError::new("path takes d or nodes, not both")),
                (_, Some(nodes)) => ShapeGeometry::path(pen_path_d(&parse_pen_nodes(&nodes)?, f.bool("closed")?.unwrap_or(false), w, h)),
                _ => ShapeGeometry::path(f.req_str("d").map_err(|_| AgentError::new("path shape needs d (SVG path in 0..1 units) or nodes"))?),
            };
            let (start, end) = (head("startHead", "arrowStart", false)?, head("endHead", "arrowEnd", false)?);
            if (start, end) != (LineEnd::None, LineEnd::None) && !g.is_open_path() {
                return Err(AgentError::new("line ends need an open path (no Z)"));
            }
            g.set_line_ends(start, end);
            g
        }
        // Фигура из окна «Фигура» Keynote по названию (список — инструмент shapes).
        "library" => {
            let f = f.as_ref().ok_or_else(|| AgentError::new("library shape needs name"))?;
            let name = f.req_str("name")?;
            let category = match f.str("category")? {
                Some(c) => Some(shape_library::category(c).ok_or_else(|| AgentError::new(format!("no shape category '{c}'; call shapes for the list")))?.id.as_str()),
                None => None,
            };
            shape_library::find(name, category).ok_or_else(|| AgentError::new(format!("no library shape '{name}'; call shapes to search")))?.geometry.clone()
        }
        o => match shape_library::find(o, None) {
            Some(s) if f.is_none() => s.geometry.clone(),
            _ => {
                return Err(AgentError::new(format!(
                    "unknown shape '{o}': rectangle, roundedRectangle, ellipse, triangle, rightTriangle, diamond, polygon, star, arrow, doubleArrow, quoteBubble, callout, line, arrowLine, curve, path, library, or a shape name from the shapes tool"
                )))
            }
        },
    };
    // Соединительная линия Keynote без объектов на концах: зелёная ручка и «Сдвиг».
    if flag("connector", false)? {
        let ShapeGeometry::Line { connector, .. } = &mut g else { return Err(AgentError::new("connector: true is for lines")) };
        *connector = true;
    }
    Ok(g)
}

/// Точки пути: [x, y] или [x, y, "round"] в долях рамки; хотя бы две.
fn parse_pen_nodes(nodes: &[Value]) -> AResult<Vec<PenNode>> {
    let bad = || AgentError::new("nodes: [[x, y], [x, y, \"round\"], …] in 0..1 units of the frame");
    if nodes.len() < 2 {
        return Err(AgentError::new("nodes: at least two points"));
    }
    nodes
        .iter()
        .map(|n| {
            let a = n.as_array().ok_or_else(bad)?;
            let (x, y) = (a.first().and_then(Value::as_f64).ok_or_else(bad)?, a.get(1).and_then(Value::as_f64).ok_or_else(bad)?);
            let round = match a.get(2) {
                None => false,
                Some(Value::String(k)) if k == "round" => true,
                Some(Value::String(k)) if k == "sharp" => false,
                _ => return Err(bad()),
            };
            // Доли рамки; точка далеко за рамкой — почти наверняка пункты вместо долей.
            if !(-10.0..=10.0).contains(&x) || !(-10.0..=10.0).contains(&y) {
                return Err(AgentError::new(format!("nodes: point [{x}, {y}] is out of -10..10 — use 0..1 units of the frame, not pt")));
            }
            Ok(PenNode { x, y, round })
        })
        .collect()
}

/// Названия концов линии для агента — как в модели.
pub(crate) const LINE_END_NAMES: &str = "none, arrow, circle, diamond, openArrow, barbedArrow, square, openSquare, openCircle, invertedArrow, bar";

pub(crate) fn parse_line_end(name: &str) -> AResult<LineEnd> {
    LineEnd::from_key(name).ok_or_else(|| AgentError::new(format!("bad line end '{name}': {LINE_END_NAMES}")))
}

pub(crate) fn shape_name(g: &ShapeGeometry) -> String {
    match g {
        ShapeGeometry::Rectangle => "rectangle".into(),
        ShapeGeometry::RoundedRectangle { .. } => "roundedRectangle".into(),
        ShapeGeometry::Ellipse => "ellipse".into(),
        ShapeGeometry::Triangle => "triangle".into(),
        ShapeGeometry::Diamond => "diamond".into(),
        ShapeGeometry::Polygon { sides } => format!("polygon{sides}"),
        ShapeGeometry::Star { points, .. } => format!("star{points}"),
        ShapeGeometry::Arrow => "arrow".into(),
        ShapeGeometry::RightTriangle => "rightTriangle".into(),
        ShapeGeometry::DoubleArrow => "doubleArrow".into(),
        ShapeGeometry::QuoteBubble => "quoteBubble".into(),
        ShapeGeometry::Callout => "callout".into(),
        ShapeGeometry::Line { bend, elbow, .. } => {
            let (start, end) = g.line_ends().unwrap_or_default();
            let base = match bend {
                _ if elbow.is_some() => match elbow.as_ref().and_then(|e| e.via) {
                    Some((x, y)) => format!("elbow(via {} {})", (x * 10.0).round() / 10.0, (y * 10.0).round() / 10.0),
                    None => "elbow".into(),
                },
                Some(b) => format!("curve(bend {})", (b * 10.0).round() / 10.0),
                None if start == LineEnd::None && end == LineEnd::Arrow => "arrowLine".into(),
                None => "line".into(),
            };
            // Концы, кроме простой стрелки в конце, называем явно.
            if (start, end) == (LineEnd::None, LineEnd::None) || (bend.is_none() && elbow.is_none() && (start, end) == (LineEnd::None, LineEnd::Arrow)) {
                base
            } else {
                format!("{base} ends {}→{}", start.key(), end.key())
            }
        }
        ShapeGeometry::Path { .. } => match g.line_ends() {
            Some((start, end)) if (start, end) != (LineEnd::None, LineEnd::None) => format!("path ends {}→{}", start.key(), end.key()),
            _ => "path".into(),
        },
    }
}

// ---------- Переходы и появления

fn parse_direction(s: Option<&str>) -> AResult<Direction> {
    Ok(match s {
        None | Some("left") => Direction::Left,
        Some("right") => Direction::Right,
        Some("up") => Direction::Up,
        Some("down") => Direction::Down,
        Some(o) => return Err(AgentError::new(format!("bad direction '{o}': left, right, up or down"))),
    })
}

pub(crate) fn parse_transition(v: &Value, theme: &Theme) -> AResult<Option<Transition>> {
    let (effect, f) = match v {
        Value::Null => return Ok(None),
        Value::String(s) if s == "none" => return Ok(None),
        Value::String(s) => (s.as_str(), None),
        Value::Object(m) => {
            let f = Fields { map: m };
            f.allow(&["effect", "direction", "color", "duration", "delay", "fadeUnmatched", "matching", "bounce", "inward", "motion", "gravity", "tilt"])?;
            (f.req_str("effect")?, Some(f))
        }
        _ => return Err(AgentError::new("transition must be an effect name, an object or null")),
    };
    let direction_word = f.as_ref().map(|f| f.str("direction")).transpose()?.flatten();
    // У «Вращения» направление — угол с петлёй; старые слова сторон читаются как ближайший угол.
    let corner = if effect == "revolve" {
        match direction_word {
            None | Some("topLeft") | Some("left") => RevolveCorner::TopLeft,
            Some("topRight") | Some("right") => RevolveCorner::TopRight,
            Some("bottomLeft") | Some("up") => RevolveCorner::BottomLeft,
            Some("bottomRight") | Some("down") => RevolveCorner::BottomRight,
            Some(o) => return Err(AgentError::new(format!("bad revolve direction '{o}': topLeft, topRight, bottomLeft, bottomRight"))),
        }
    } else {
        RevolveCorner::TopLeft
    };
    let direction = match effect {
        "revolve" | "swoosh" => Direction::Left,
        // У «Зеркального отображения» четыре стороны; слово «center» (оно есть у «Со свистом») — понятный отказ.
        "flop" => match parse_direction(direction_word) {
            Ok(d) => d,
            Err(_) => return Err(AgentError::new(format!("bad flop direction '{}': down, up, left, right", direction_word.unwrap_or_default()))),
        },
        _ => parse_direction(direction_word)?,
    };
    // «Отскок» у Keynote 14 включён по умолчанию.
    let bounce = f.as_ref().map(|f| f.bool("bounce")).transpose()?.flatten();
    let inward = f.as_ref().map(|f| f.bool("inward")).transpose()?.flatten();
    if bounce.is_some() && !matches!(effect, "cube" | "flip" | "zoom" | "revolvingDoor") {
        return Err(AgentError::new("bounce applies only to cube, flip, zoom and revolvingDoor transitions"));
    }
    let motion = f.as_ref().map(|f| f.str("motion")).transpose()?.flatten();
    if motion.is_some() && effect != "zoom" {
        return Err(AgentError::new("motion applies only to the zoom transition"));
    }
    let tilt = f.as_ref().map(|f| f.num_in("tilt", mk_model::TWIST_TILT_RANGE.0, mk_model::TWIST_TILT_RANGE.1)).transpose()?.flatten();
    if tilt.is_some() && effect != "twist" {
        return Err(AgentError::new("tilt applies only to the twist transition"));
    }
    let tilt = tilt.unwrap_or(mk_model::TWIST_TILT_DEFAULT);
    if inward.is_some() && effect != "iris" {
        return Err(AgentError::new("inward applies only to the iris transition"));
    }
    // У «Куба» и «Зеркально» «Отскок» включён по умолчанию, у «Масштаба» — выключен (Keynote 14).
    let zoom_bounce = bounce.unwrap_or(false);
    let bounce = bounce.unwrap_or(true);
    let effect = match effect {
        "dissolve" => TransitionEffect::Dissolve,
        "push" => TransitionEffect::Push { direction },
        "moveIn" => TransitionEffect::MoveIn { direction },
        "reveal" => TransitionEffect::Reveal { direction },
        "wipe" => TransitionEffect::Wipe { direction },
        "zoom" => TransitionEffect::Zoom {
            motion: match motion {
                None | Some("up") => ZoomMotion::Up,
                Some("down") => ZoomMotion::Down,
                Some("in") => ZoomMotion::In,
                Some("out") => ZoomMotion::Out,
                Some(o) => return Err(AgentError::new(format!("bad zoom motion '{o}': up, down, in, out"))),
            },
            bounce: zoom_bounce,
        },
        "cube" => TransitionEffect::Cube { direction, bounce },
        "flip" => TransitionEffect::Flip { direction, bounce },
        "iris" => TransitionEffect::Iris { inward: inward.unwrap_or(false) },
        "swing" => TransitionEffect::Swing,
        "revolve" => TransitionEffect::Revolve { direction: corner },
        "fall" => TransitionEffect::Fall,
        "drop" => TransitionEffect::Drop,
        "twirl" => TransitionEffect::Twirl,
        "switch" => TransitionEffect::Switch,
        "swap" => TransitionEffect::Swap,
        "clothesline" => match direction {
            Direction::Left | Direction::Right => TransitionEffect::Clothesline { direction },
            _ => return Err(AgentError::new("bad clothesline direction: left or right".to_string())),
        },
        "droplet" => TransitionEffect::Droplet,
        "confetti" => TransitionEffect::Confetti { gravity: f.as_ref().map(|f| f.bool("gravity")).transpose()?.flatten().unwrap_or(false) },
        "grid" => TransitionEffect::Grid { direction: if direction_word.is_none() { Direction::Right } else { direction } },
        "blinds" => TransitionEffect::Blinds { direction: if direction_word.is_none() { Direction::Left } else { direction } },
        "twist" => match (direction_word.is_none(), direction) {
            (true, _) => TransitionEffect::Twist { direction: Direction::Right, tilt },
            (false, Direction::Left | Direction::Right) => TransitionEffect::Twist { direction, tilt },
            _ => return Err(AgentError::new("bad twist direction: left or right".to_string())),
        },
        "doors" => TransitionEffect::Doors,
        "pageFlip" => TransitionEffect::PageFlip { direction: if direction_word.is_none() { Direction::Left } else { direction } },
        "revolvingDoor" | "reflection" => match (direction_word.is_none(), direction) {
            (true, _) => side_transition(effect, Direction::Left, bounce),
            (false, Direction::Left | Direction::Right) => side_transition(effect, direction, bounce),
            _ => return Err(AgentError::new(format!("bad {effect} direction: left or right"))),
        },
        "flop" => TransitionEffect::Flop { direction: if direction_word.is_none() { Direction::Down } else { direction } },
        "swoosh" => TransitionEffect::Swoosh {
            direction: match direction_word {
                None | Some("left") => SwooshFrom::Left,
                Some("center") => SwooshFrom::Center,
                Some("right") => SwooshFrom::Right,
                Some(o) => return Err(AgentError::new(format!("bad swoosh direction '{o}': left, center, right"))),
            },
        },
        "mosaic" => TransitionEffect::Mosaic { direction: if direction_word.is_none() { Direction::Left } else { direction } },
        "colorPlanes" => TransitionEffect::ColorPlanes { direction: if direction_word.is_none() { Direction::Right } else { direction } },
        "fadeAndMove" => TransitionEffect::FadeAndMove { direction },
        "magicMove" => TransitionEffect::MagicMove {
            fade_unmatched: f.as_ref().map(|f| f.bool("fadeUnmatched")).transpose()?.flatten().unwrap_or(true),
            matching: match f.as_ref().and_then(|f| f.get("matching")).and_then(|v| v.as_str()) {
                None | Some("object") => TextUnit::Object,
                Some("word") => TextUnit::Word,
                Some("character") => TextUnit::Character,
                Some(o) => return Err(AgentError::new(format!("bad magicMove matching '{o}': object, word, character"))),
            },
        },
        "fadeThroughColor" | "fade" => TransitionEffect::FadeThroughColor {
            color: match f.as_ref().and_then(|f| f.get("color")) {
                Some(c) => parse_color(c, theme)?,
                None => Color::BLACK,
            },
        },
        o => return Err(AgentError::new(format!("bad transition '{o}': dissolve, push, moveIn, reveal, wipe, zoom, cube, flip, iris, swing, revolve, fall, drop, twirl, switch, swap, clothesline, droplet, confetti, grid, blinds, twist, doors, pageFlip, revolvingDoor, flop, reflection, swoosh, mosaic, colorPlanes, fadeAndMove, magicMove, fadeThroughColor"))),
    };
    let duration_ms = f.as_ref().map(|f| f.uint("duration")).transpose()?.flatten().unwrap_or_else(|| effect.keynote_default_ms());
    let trigger = match f.as_ref().map(|f| f.uint("delay")).transpose()?.flatten() {
        Some(delay_ms) => TransitionTrigger::Automatic { delay_ms },
        None => TransitionTrigger::OnClick,
    };
    Ok(Some(Transition { effect, duration_ms, trigger }))
}

fn corner_word(c: &RevolveCorner) -> &'static str {
    match c {
        RevolveCorner::TopLeft => "topLeft",
        RevolveCorner::TopRight => "topRight",
        RevolveCorner::BottomLeft => "bottomLeft",
        RevolveCorner::BottomRight => "bottomRight",
    }
}

pub(crate) fn transition_summary(t: &Transition) -> String {
    let dir = |d: &Direction| format!("{d:?}").to_lowercase();
    let effect = match &t.effect {
        TransitionEffect::Dissolve => "dissolve".to_string(),
        TransitionEffect::Push { direction } => format!("push {}", dir(direction)),
        TransitionEffect::MoveIn { direction } => format!("moveIn {}", dir(direction)),
        TransitionEffect::Reveal { direction } => format!("reveal {}", dir(direction)),
        TransitionEffect::Wipe { direction } => format!("wipe {}", dir(direction)),
        TransitionEffect::FadeThroughColor { color } => format!("fadeThroughColor {}", color.to_hex()),
        TransitionEffect::Zoom { motion, bounce } => format!("zoom {}{}", format!("{motion:?}").to_lowercase(), if *bounce { " bounce" } else { "" }),
        TransitionEffect::Cube { direction, bounce } => format!("cube {}{}", dir(direction), if *bounce { "" } else { " noBounce" }),
        TransitionEffect::Flip { direction, bounce } => format!("flip {}{}", dir(direction), if *bounce { "" } else { " noBounce" }),
        TransitionEffect::Iris { inward } => (if *inward { "iris inward" } else { "iris" }).to_string(),
        TransitionEffect::Swing => "swing".to_string(),
        TransitionEffect::Revolve { direction } => format!("revolve {}", corner_word(direction)),
        TransitionEffect::Fall => "fall".to_string(),
        TransitionEffect::Drop => "drop".to_string(),
        TransitionEffect::Twirl => "twirl".to_string(),
        TransitionEffect::Switch => "switch".to_string(),
        TransitionEffect::Swap => "swap".to_string(),
        TransitionEffect::Clothesline { direction } => format!("clothesline {}", dir(direction)),
        TransitionEffect::Droplet => "droplet".to_string(),
        TransitionEffect::Confetti { gravity } => (if *gravity { "confetti gravity" } else { "confetti" }).to_string(),
        TransitionEffect::Grid { direction } => format!("grid {}", dir(direction)),
        TransitionEffect::Blinds { direction } => format!("blinds {}", dir(direction)),
        TransitionEffect::Twist { direction, tilt } => {
            if (tilt - mk_model::TWIST_TILT_DEFAULT).abs() < 1e-9 { format!("twist {}", dir(direction)) } else { format!("twist {} tilt {}", dir(direction), tilt) }
        }
        TransitionEffect::Doors => "doors".to_string(),
        TransitionEffect::PageFlip { direction } => format!("pageFlip {}", dir(direction)),
        TransitionEffect::RevolvingDoor { direction, bounce } => format!("revolvingDoor {}{}", dir(direction), if *bounce { "" } else { " noBounce" }),
        TransitionEffect::Flop { direction } => format!("flop {}", dir(direction)),
        TransitionEffect::Reflection { direction } => format!("reflection {}", dir(direction)),
        TransitionEffect::Swoosh { direction } => format!("swoosh {}", match direction { SwooshFrom::Left => "left", SwooshFrom::Center => "center", SwooshFrom::Right => "right" }),
        TransitionEffect::Mosaic { direction } => format!("mosaic {}", dir(direction)),
        TransitionEffect::ColorPlanes { direction } => format!("colorPlanes {}", dir(direction)),
        TransitionEffect::FadeAndMove { direction } => format!("fadeAndMove {}", dir(direction)),
        TransitionEffect::MagicMove { fade_unmatched, matching } => {
            let mut s = "magicMove".to_string();
            if !fade_unmatched {
                s.push_str(" noFade");
            }
            match matching {
                TextUnit::Object => {}
                TextUnit::Word => s.push_str(" byWord"),
                TextUnit::Character => s.push_str(" byCharacter"),
            }
            s
        }
    };
    match t.trigger {
        TransitionTrigger::OnClick => format!("{effect} {}ms", t.duration_ms),
        TransitionTrigger::Automatic { delay_ms } => format!("{effect} {}ms auto after {delay_ms}ms", t.duration_ms),
    }
}

/// Одно появление, исчезновение или действие; объект уже найден вызывающим.
pub(crate) fn parse_build(f: &Fields, object: ObjectId) -> AResult<Build> {
    f.allow(&["object", "effect", "direction", "phase", "trigger", "delay", "duration", "byParagraph", "byTable", "byChart", "range", "text", "textDelay", "order", "cursor", "bounce", "clockwise", "includeEndpoints", "path", "curved", "alignToPath", "degrees", "percent", "opacity", "ease"])?;
    let effect_name = f.str("effect")?.unwrap_or("dissolve");
    let direction = if effect_name == "lineDraw" {
        Direction::Left
    } else {
        parse_direction(f.str("direction")?)?
    };
    let ease = || -> AResult<Acceleration> {
        Ok(match f.str("ease")? {
            None | Some("inOut") => Acceleration::EaseInOut,
            Some("none") => Acceleration::None,
            Some("in") => Acceleration::EaseIn,
            Some("out") => Acceleration::EaseOut,
            Some(o) => return Err(AgentError::new(format!("bad ease '{o}': none, in, out or inOut"))),
        })
    };
    let effect = match effect_name {
        "appear" => BuildEffect::Appear,
        "dissolve" => BuildEffect::Dissolve,
        "moveIn" => BuildEffect::MoveIn { direction, bounce: f.bool("bounce")?.unwrap_or(true) },
        "wipe" => BuildEffect::Wipe { direction },
        "scale" => BuildEffect::Scale,
        "expand" => BuildEffect::Expand,
        "drop" => BuildEffect::Drop,
        "twirl" => BuildEffect::Twirl,
        "fadeAndScale" => BuildEffect::FadeAndScale,
        "iris" => BuildEffect::Iris,
        "pivot" => BuildEffect::Pivot,
        "blur" => BuildEffect::Blur,
        "bounceIn" => BuildEffect::BounceIn,
        "fadeAndMove" => BuildEffect::FadeAndMove { direction },
        "spin" => BuildEffect::Spin,
        "skid" => BuildEffect::Skid { direction },
        "compress" => BuildEffect::Compress,
        "squish" => BuildEffect::Squish,
        "flash" => BuildEffect::Flash,
        "driftAndScale" => BuildEffect::DriftAndScale { direction },
        "flyIn" => BuildEffect::FlyIn { direction: if f.str("direction")?.is_some() { direction } else { Direction::Right } },
        "scaleBig" => BuildEffect::ScaleBig,
        "orbital" => BuildEffect::Orbital,
        "drift" => BuildEffect::Drift { direction: if f.str("direction")?.is_some() { direction } else { Direction::Right } },
        "swoosh" => BuildEffect::Swoosh { direction: if f.str("direction")?.is_some() { direction } else { Direction::Right } },
        "keyboard" => BuildEffect::Keyboard {
            order: match f.str("order")? {
                None | Some("forward") => TextOrder::Forward,
                Some("backward") => TextOrder::Backward,
                Some(o) => return Err(AgentError::new(format!("bad order '{o}': forward or backward"))),
            },
            cursor: f.bool("cursor")?.unwrap_or(true),
        },
        "shimmer" => BuildEffect::Shimmer,
        "blinds" => BuildEffect::Blinds { direction: if f.str("direction")?.is_some() { direction } else { Direction::Left } },
        "mirror" => BuildEffect::Mirror {
            direction: if f.str("direction")?.is_some() { direction } else { Direction::Right },
            bounce: f.bool("bounce")?.unwrap_or(true),
        },
        "cube" => BuildEffect::Cube {
            direction: if f.str("direction")?.is_some() { direction } else { Direction::Right },
            bounce: f.bool("bounce")?.unwrap_or(true),
        },
        "spinAndScale" => BuildEffect::SpinAndScale { clockwise: f.bool("clockwise")?.unwrap_or(true) },
        "lineDraw" => BuildEffect::LineDraw {
            direction: match f.str("direction")? {
                None | Some("startToEnd") => LineDrawDirection::StartToEnd,
                Some("endToStart") => LineDrawDirection::EndToStart,
                Some("fromCenter") => LineDrawDirection::FromCenter,
                Some("clockwise") => LineDrawDirection::Clockwise,
                Some("counterClockwise") => LineDrawDirection::CounterClockwise,
                Some(o) => {
                    return Err(AgentError::new(format!(
                        "bad lineDraw direction '{o}': startToEnd, endToStart, fromCenter, clockwise or counterClockwise"
                    )))
                }
            },
            include_endpoints: f.bool("includeEndpoints")?.unwrap_or(true),
            acceleration: ease()?,
        },
        "sparkle" => BuildEffect::Sparkle { direction: if f.str("direction")?.is_some() { direction } else { Direction::Right } },
        "move" => BuildEffect::Move {
            points: parse_path(f)?,
            curved: f.bool("curved")?.unwrap_or(false),
            align_to_path: f.bool("alignToPath")?.unwrap_or(false),
            acceleration: ease()?,
        },
        "rotate" => BuildEffect::Rotate { degrees: f.num_in("degrees", -36000.0, 36000.0)?.unwrap_or(-45.0), acceleration: ease()? },
        "resize" => BuildEffect::Resize { percent: f.num_in("percent", 1.0, 1000.0)?.unwrap_or(150.0), acceleration: ease()? },
        "opacity" => BuildEffect::Opacity { opacity: f.num_in("opacity", 0.0, 1.0)?.unwrap_or(0.5), acceleration: ease()? },
        "pulse" => BuildEffect::Emphasis { kind: Emphasis::Pulse },
        "blink" => BuildEffect::Emphasis { kind: Emphasis::Blink },
        "bounce" => BuildEffect::Emphasis { kind: Emphasis::Bounce },
        "flip" => BuildEffect::Emphasis { kind: Emphasis::Flip },
        "jiggle" => BuildEffect::Emphasis { kind: Emphasis::Jiggle },
        "pop" => BuildEffect::Emphasis { kind: Emphasis::Pop },
        "startMovie" => BuildEffect::StartMovie,
        "stopMovie" => BuildEffect::StopMovie,
        "startAudio" => BuildEffect::StartAudio,
        "stopAudio" => BuildEffect::StopAudio,
        o => {
            return Err(AgentError::new(format!(
                "bad build effect '{o}': appear, dissolve, moveIn, wipe, scale, expand, drop, twirl, fadeAndScale, iris, pivot, blur, bounceIn, fadeAndMove, spin, skid, compress, squish, flash, driftAndScale, flyIn, scaleBig, swoosh, drift, orbital, blinds (direction), mirror (direction, bounce), cube (direction, bounce), spinAndScale (clockwise), lineDraw (direction, includeEndpoints, ease); text (by letters): keyboard, shimmer, sparkle; actions: move, rotate, resize, opacity, pulse, blink, bounce, flip, jiggle, pop; media: startMovie, stopMovie, startAudio, stopAudio"
            )))
        }
    };
    // «Отскок» есть только у «Смещения внутрь», «Зеркально» и «Куба», направление вращения — у «Кручения и масштабирования»,
    // «Включить концы» — только у «Прорисовки линии».
    if f.bool("bounce")?.is_some() && !matches!(effect, BuildEffect::MoveIn { .. } | BuildEffect::Mirror { .. } | BuildEffect::Cube { .. }) {
        return Err(AgentError::new("bounce applies only to moveIn, mirror and cube"));
    }
    if f.bool("clockwise")?.is_some() && !matches!(effect, BuildEffect::SpinAndScale { .. }) {
        return Err(AgentError::new("clockwise applies only to spinAndScale"));
    }
    if f.bool("includeEndpoints")?.is_some() && !matches!(effect, BuildEffect::LineDraw { .. }) {
        return Err(AgentError::new("includeEndpoints applies only to lineDraw"));
    }
    let phase = match f.str("phase")? {
        None if effect.is_action() => BuildPhase::Action,
        None => effect.media_phase().unwrap_or(BuildPhase::In),
        Some("in") => BuildPhase::In,
        Some("out") => BuildPhase::Out,
        Some("action") => BuildPhase::Action,
        Some(o) => return Err(AgentError::new(format!("bad phase '{o}': in, out or action"))),
    };
    if effect.is_action() != (phase == BuildPhase::Action) {
        return Err(AgentError::new("move, rotate, resize, opacity and emphasis go with phase action; other effects with in or out"));
    }
    if let Some(expected) = effect.media_phase() {
        if phase != expected {
            return Err(AgentError::new("startMovie/startAudio go with phase in; stopMovie/stopAudio go with phase out"));
        }
    }
    let trigger = match f.str("trigger")? {
        None | Some("click") => BuildTrigger::OnClick,
        Some("withPrevious") => BuildTrigger::WithPrevious,
        Some("afterPrevious") => BuildTrigger::AfterPrevious { delay_ms: f.uint("delay")?.unwrap_or(0) },
        Some(o) => return Err(AgentError::new(format!("bad trigger '{o}': click, withPrevious or afterPrevious"))),
    };
    let delivery = match f.get("byParagraph") {
        None | Some(Value::Bool(false)) => BuildDelivery::AllAtOnce,
        Some(Value::Bool(true)) => BuildDelivery::ByParagraph,
        Some(Value::String(s)) if s == "groups" => BuildDelivery::ByParagraphGroup,
        Some(Value::String(s)) if s == "highlighted" => BuildDelivery::ByHighlightedParagraph,
        Some(_) => return Err(AgentError::new("'byParagraph' must be true, false, \"groups\" or \"highlighted\"")),
    };
    let delivery = match f.str("byTable")? {
        None => delivery,
        Some(_) if delivery != BuildDelivery::AllAtOnce => return Err(AgentError::new("use either byParagraph (text) or byTable (table), not both")),
        Some("rows") => BuildDelivery::ByRow,
        Some("columns") => BuildDelivery::ByColumn,
        Some("cells") => BuildDelivery::ByCell,
        Some(o) => return Err(AgentError::new(format!("bad byTable '{o}': rows, columns or cells"))),
    };
    let delivery = match f.str("byChart")? {
        None => delivery,
        Some(_) if delivery != BuildDelivery::AllAtOnce => return Err(AgentError::new("use one of byParagraph (text), byTable (table) or byChart (chart)")),
        Some("background") => BuildDelivery::BackgroundFirst,
        Some("series") => BuildDelivery::BySeries,
        Some("sets") => BuildDelivery::ByCategory,
        Some("seriesElements") => BuildDelivery::BySeriesElement,
        Some("setElements") => BuildDelivery::ByCategoryElement,
        Some("segments") => BuildDelivery::BySegment,
        Some(o) => return Err(AgentError::new(format!("bad byChart '{o}': background, series, sets, seriesElements, setElements (axis charts) or segments (pie, donut)"))),
    };
    let range = match f.array("range")? {
        None => None,
        Some(_) if delivery == BuildDelivery::AllAtOnce => return Err(AgentError::new("'range' needs byParagraph, byTable or byChart")),
        Some(a) => match a.as_slice() {
            [first, last] => match (first.as_u64(), last.as_u64()) {
                (Some(first), Some(last)) if 1 <= first && first <= last && last <= u32::MAX as u64 => Some(ParagraphRange { first: first as u32, last: last as u32 }),
                _ => return Err(AgentError::new("'range' must be [first, last] with 1 <= first <= last")),
            },
            _ => return Err(AgentError::new("'range' must be [first, last] with 1 <= first <= last")),
        },
    };
    let unit = match f.str("text")? {
        None | Some("object") => TextUnit::Object,
        Some("word") => TextUnit::Word,
        Some("character") => TextUnit::Character,
        Some(o) => return Err(AgentError::new(format!("bad text '{o}': object, word or character"))),
    };
    let delay_ms = f.uint("textDelay")?;
    if (unit != TextUnit::Object || delay_ms.is_some()) && phase == BuildPhase::Action {
        return Err(AgentError::new("'text' and 'textDelay' go with phase in or out, not with actions"));
    }
    if delay_ms.is_some() && unit == TextUnit::Object {
        return Err(AgentError::new("'textDelay' needs text: \"word\" or \"character\""));
    }
    let text_animation = (unit != TextUnit::Object).then_some(TextAnimation { unit, delay_ms });
    let default_ms = if effect.is_media_playback() {
        0
    } else {
        effect.keynote_default_ms().unwrap_or(if phase == BuildPhase::Action { 1000 } else { 500 })
    };
    Ok(Build { id: BuildId::random(), object, phase, effect, trigger, duration_ms: f.uint("duration")?.unwrap_or(default_ms), delivery, range, text_animation })
}

/// Путь перемещения: [[dx,dy], ...] от места объекта в начале действия; последняя точка — конец.
fn parse_path(f: &Fields) -> AResult<Vec<PathPoint>> {
    let bad = || AgentError::new("move needs path: [[dx,dy], ...] in points from where the object starts; the last point is the end");
    let arr = f.array("path")?.ok_or_else(bad)?;
    let points = arr
        .iter()
        .map(|p| match p.as_array().map(|a| a.as_slice()) {
            Some([x, y]) => match (x.as_f64(), y.as_f64()) {
                (Some(x), Some(y)) if x.is_finite() && y.is_finite() => Ok(PathPoint { x, y }),
                _ => Err(bad()),
            },
            _ => Err(bad()),
        })
        .collect::<AResult<Vec<_>>>()?;
    if points.is_empty() {
        return Err(bad());
    }
    Ok(points)
}

pub(crate) fn build_summary(b: &Build) -> String {
    let n = |v: f64| format!("{}", (v * 100.0).round() / 100.0);
    let ease = |a: &Acceleration| match a {
        Acceleration::EaseInOut => String::new(),
        Acceleration::None => " ease:none".into(),
        Acceleration::EaseIn => " ease:in".into(),
        Acceleration::EaseOut => " ease:out".into(),
    };
    let effect = match &b.effect {
        BuildEffect::Appear => "appear".to_string(),
        BuildEffect::Dissolve => "dissolve".into(),
        BuildEffect::MoveIn { bounce, .. } => (if *bounce { "moveIn" } else { "moveIn noBounce" }).into(),
        BuildEffect::Wipe { .. } => "wipe".into(),
        BuildEffect::Scale => "scale".into(),
        BuildEffect::Expand => "expand".into(),
        BuildEffect::Drop => "drop".into(),
        BuildEffect::Twirl => "twirl".into(),
        BuildEffect::FadeAndScale => "fadeAndScale".into(),
        BuildEffect::Iris => "iris".into(),
        BuildEffect::Pivot => "pivot".into(),
        BuildEffect::Blur => "blur".into(),
        BuildEffect::BounceIn => "bounceIn".into(),
        BuildEffect::FadeAndMove { .. } => "fadeAndMove".into(),
        BuildEffect::Spin => "spin".into(),
        BuildEffect::Skid { .. } => "skid".into(),
        BuildEffect::Compress => "compress".into(),
        BuildEffect::Squish => "squish".into(),
        BuildEffect::Flash => "flash".into(),
        BuildEffect::DriftAndScale { .. } => "driftAndScale".into(),
        BuildEffect::FlyIn { direction } => format!("flyIn {}", format!("{direction:?}").to_lowercase()),
        BuildEffect::ScaleBig => "scaleBig".into(),
        BuildEffect::Orbital => "orbital".into(),
        BuildEffect::Drift { direction } => format!("drift {}", format!("{direction:?}").to_lowercase()),
        BuildEffect::Swoosh { direction } => format!("swoosh {}", format!("{direction:?}").to_lowercase()),
        BuildEffect::Keyboard { order, cursor } => format!(
            "keyboard{}{}",
            if *order == TextOrder::Backward { " backward" } else { "" },
            if *cursor { "" } else { " noCursor" }
        ),
        BuildEffect::Shimmer => "shimmer".into(),
        BuildEffect::Blinds { direction } => format!("blinds {}", format!("{direction:?}").to_lowercase()),
        BuildEffect::Mirror { direction, bounce } => format!("mirror {}{}", format!("{direction:?}").to_lowercase(), if *bounce { "" } else { " noBounce" }),
        BuildEffect::Cube { direction, bounce } => format!("cube {}{}", format!("{direction:?}").to_lowercase(), if *bounce { "" } else { " noBounce" }),
        BuildEffect::SpinAndScale { clockwise } => format!("spinAndScale{}", if *clockwise { "" } else { " counterclockwise" }),
        BuildEffect::LineDraw { direction, include_endpoints, acceleration } => {
            let dir_s = match direction {
                LineDrawDirection::StartToEnd => "startToEnd",
                LineDrawDirection::EndToStart => "endToStart",
                LineDrawDirection::FromCenter => "fromCenter",
                LineDrawDirection::Clockwise => "clockwise",
                LineDrawDirection::CounterClockwise => "counterClockwise",
            };
            format!(
                "lineDraw {dir_s}{}{}",
                if *include_endpoints { "" } else { " noEndpoints" },
                ease(acceleration)
            )
        }
        BuildEffect::Sparkle { direction } => format!("sparkle {}", format!("{direction:?}").to_lowercase()),
        BuildEffect::Move { points, curved, align_to_path, acceleration } => format!(
            "move path({}){}{}{}",
            points.iter().map(|p| format!("{},{}", n(p.x), n(p.y))).collect::<Vec<_>>().join(" "),
            if *curved { " curved" } else { "" },
            if *align_to_path { " alignToPath" } else { "" },
            ease(acceleration)
        ),
        BuildEffect::Rotate { degrees, acceleration } => format!("rotate {}°{}", n(*degrees), ease(acceleration)),
        BuildEffect::Resize { percent, acceleration } => format!("resize {}%{}", n(*percent), ease(acceleration)),
        BuildEffect::Opacity { opacity, acceleration } => format!("opacity {}%{}", n(opacity * 100.0), ease(acceleration)),
        BuildEffect::Emphasis { kind } => format!("{kind:?}").to_lowercase(),
        BuildEffect::StartMovie => "startMovie".into(),
        BuildEffect::StopMovie => "stopMovie".into(),
        BuildEffect::StartAudio => "startAudio".into(),
        BuildEffect::StopAudio => "stopAudio".into(),
    };
    let phase = match b.phase {
        BuildPhase::In => "in",
        BuildPhase::Out => "out",
        BuildPhase::Action => "action",
    };
    let trigger = match b.trigger {
        BuildTrigger::OnClick => "click".to_string(),
        BuildTrigger::WithPrevious => "withPrevious".to_string(),
        BuildTrigger::AfterPrevious { delay_ms } => format!("afterPrevious+{delay_ms}ms"),
    };
    let by = match b.delivery {
        BuildDelivery::AllAtOnce => "",
        BuildDelivery::ByParagraph => " byParagraph",
        BuildDelivery::ByParagraphGroup => " byParagraph:groups",
        BuildDelivery::ByHighlightedParagraph => " byParagraph:highlighted",
        BuildDelivery::ByRow => " byTable:rows",
        BuildDelivery::ByColumn => " byTable:columns",
        BuildDelivery::ByCell => " byTable:cells",
        BuildDelivery::BackgroundFirst => " byChart:background",
        BuildDelivery::BySeries => " byChart:series",
        BuildDelivery::ByCategory => " byChart:sets",
        BuildDelivery::BySeriesElement => " byChart:seriesElements",
        BuildDelivery::ByCategoryElement => " byChart:setElements",
        BuildDelivery::BySegment => " byChart:segments",
    };
    let range = b.range.map(|r| format!(" range {}-{}", r.first, r.last)).unwrap_or_default();
    let text = match b.text_animation {
        None => String::new(),
        Some(t) => {
            let unit = match t.unit {
                TextUnit::Object => "object",
                TextUnit::Word => "word",
                TextUnit::Character => "character",
            };
            let delay = t.delay_ms.map(|d| format!("+{d}ms")).unwrap_or_default();
            format!(" text:{unit}{delay}")
        }
    };
    format!("{} {phase} {effect} {trigger}{by}{range}{text}", b.object)
}

/// «Дверь-вертушка» и «Отражение» — только в стороны; «Отскок» двери у Keynote 14 включён.
fn side_transition(effect: &str, direction: Direction, bounce: bool) -> TransitionEffect {
    if effect == "reflection" { TransitionEffect::Reflection { direction } } else { TransitionEffect::RevolvingDoor { direction, bounce } }
}
