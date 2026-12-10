//! Разбор цветов, заливок, обводок, теней, отражений и цепочек наследования стилей
//! (`TSS.StyleArchive.parent`) в файлах Keynote (.key).

use std::collections::HashSet;

use mk_model::{
    Bullet, BulletPicture, Capitalization, CharStyle, Color, DashStyle, Fill, GradientStop,
    ImageFit, Insets, Ligatures, LineEnd, ListNumberFormat, MediaId, ParagraphStyle, Reflection,
    Shadow, ShadowKind, Stroke, TextAlign, TextOutline, TextScript, TextShadow, VerticalAlign,
};

use super::package::KeynoteArchive;
use super::types::*;
use super::wire::ProtoMsg;

/// Максимальная глубина цепочки `TSS.StyleArchive.parent`.
const MAX_STYLE_DEPTH: usize = 32;

/// Разобрать `TSP.Color`: RGB (`1`), CMYK (`2`) или White (`3`) с альфой (`6`, по умолчанию 1.0).
/// Модель MyKeynote хранит цвета в Display P3 (как Keynote): для `srgb` (`rgbspace != 2`) и CMYK
/// переводим общим `mk_render::srgb_to_p3`, для `p3` (`rgbspace == 2`) оставляем как есть.
pub(crate) fn parse_color(msg: &ProtoMsg) -> Option<Color> {
    let model = msg.u32(1).unwrap_or(1);
    let a = clamp_byte(msg.f32(6).unwrap_or(1.0));
    match model {
        1 => {
            let r = clamp_byte(msg.f32(3).unwrap_or(0.0));
            let g = clamp_byte(msg.f32(4).unwrap_or(0.0));
            let b = clamp_byte(msg.f32(5).unwrap_or(0.0));
            let raw = Color::rgba(r, g, b, a);
            // TSP.Color.RGBColorSpace (поле 12): 1 = srgb (по умолчанию), 2 = p3.
            let rgbspace = msg.u32(12).unwrap_or(1);
            if rgbspace == 2 {
                Some(raw)
            } else {
                Some(mk_render::srgb_to_p3(raw))
            }
        }
        2 => {
            let c = msg.f32(7).unwrap_or(0.0).clamp(0.0, 1.0);
            let m = msg.f32(8).unwrap_or(0.0).clamp(0.0, 1.0);
            let y = msg.f32(9).unwrap_or(0.0).clamp(0.0, 1.0);
            let k = msg.f32(10).unwrap_or(0.0).clamp(0.0, 1.0);
            let r = clamp_byte((1.0 - c) * (1.0 - k));
            let g = clamp_byte((1.0 - m) * (1.0 - k));
            let b = clamp_byte((1.0 - y) * (1.0 - k));
            Some(mk_render::srgb_to_p3(Color::rgba(r, g, b, a)))
        }
        3 => {
            let w = clamp_byte(msg.f32(11).unwrap_or(0.0));
            Some(Color::rgba(w, w, w, a))
        }
        _ => None,
    }
}

fn clamp_byte(v: f32) -> u8 {
    if !v.is_finite() {
        return 0;
    }
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Разобрать `TSD.FillArchive` (цвет, градиент, картинка).
pub(crate) fn parse_fill<F>(msg: &ProtoMsg, mut resolve_media: F) -> Fill
where
    F: FnMut(u64) -> Option<MediaId>,
{
    if let Some(c) = msg.msg(1).and_then(|m| parse_color(&m)) {
        return Fill::Solid { color: c };
    }
    if let Some(grad) = msg.msg(2) {
        let gtype = grad.u32(1).unwrap_or(0);
        let grad_opacity = grad.f32(3).unwrap_or(1.0).clamp(0.0, 1.0);
        let mut stops: Vec<GradientStop> = grad
            .repeated_msg(2)
            .into_iter()
            .take(256)
            .filter_map(|st| {
                let mut color = st.msg(1).and_then(|c| parse_color(&c))?;
                if grad_opacity < 0.999 {
                    color.a = ((color.a as f32) * grad_opacity).round() as u8;
                }
                let offset = st.f32(2).unwrap_or(0.0).clamp(0.0, 1.0) as f64;
                let midpoint = st.f32(3).filter(|m| m.is_finite() && *m > 0.0 && *m < 1.0 && (*m - 0.5).abs() > 1e-3).map(|m| m as f64);
                Some(GradientStop { offset, color, midpoint })
            })
            .collect();
        if stops.len() >= 2 {
            stops.sort_by(|a, b| a.offset.total_cmp(&b.offset));
            if gtype == 1 {
                return Fill::RadialGradient { stops };
            }
            // Угол в Keynote: 0° — слева направо, 90° — снизу вверх (против часовой);
            // у нас 0° — слева направо, 90° — сверху вниз (по часовой).
            let raw_angle = grad
                .msg(5)
                .and_then(|ag| ag.f32(2))
                .map(|a| a as f64)
                .or_else(|| {
                    let tg = grad.msg(6)?;
                    let s = tg.msg(1)?;
                    let e = tg.msg(2)?;
                    let dx = (e.f32(1)? - s.f32(1)?) as f64;
                    let dy = (e.f32(2)? - s.f32(2)?) as f64;
                    Some(dy.atan2(dx).to_degrees())
                })
                .unwrap_or(90.0);
            let angle = if grad.msg(5).is_some() {
                (-raw_angle).rem_euclid(360.0)
            } else {
                raw_angle.rem_euclid(360.0)
            };
            return Fill::LinearGradient { angle, stops };
        }
    }
    if let Some(img) = msg.msg(3) {
        if let Some(data_id) = img.data_ref_id(6).or_else(|| img.data_ref_id(7)) {
            if let Some(media) = resolve_media(data_id) {
                let fit = match img.u32(2).unwrap_or(0) {
                    0 => ImageFit::Original,
                    1 => ImageFit::Stretch,
                    2 => ImageFit::Tile,
                    3 => ImageFit::Cover,
                    4 => ImageFit::Contain,
                    _ => ImageFit::Cover,
                };
                let tint = img.msg(3).and_then(|c| parse_color(&c)).filter(|c| c.a > 0);
                return Fill::Image { media, fit, scale: None, tint };
            }
            // Если картинка не перенесена (например, фон-картинка темы) — оставляем её цвет-подложку или Fill::None.
            if let Some(tint) = img.msg(3).and_then(|c| parse_color(&c)).filter(|c| c.a > 0) {
                return Fill::Solid { color: tint };
            }
        }
    }
    Fill::None
}

/// Разобрать `TSD.StrokeArchive` (учитывает пустое сообщение и `TSDEmptyPattern` как отсутствие обводки).
pub(crate) fn parse_stroke(msg: &ProtoMsg) -> Option<Stroke> {
    if msg.fields.is_empty() {
        return None;
    }
    let pattern = msg.msg(6);
    let pat_type = pattern.as_ref().and_then(|p| p.u32(1)).unwrap_or(1);
    if pat_type == 2 {
        // TSDEmptyPattern — обводка выключена.
        return None;
    }
    let raw_width = msg.f32(2).unwrap_or(1.0) as f64;
    if !raw_width.is_finite() || raw_width <= 0.0 {
        return None;
    }
    let width = raw_width.clamp(0.1, 200.0);
    let color = msg.msg(1).and_then(|c| parse_color(&c)).unwrap_or(Color::BLACK);
    if color.a == 0 {
        return None;
    }

    let brush_name = stroke_brush_name(msg);
    let dash = if let Some(name) = brush_name.as_deref() {
        match name {
            s if s.contains("Chalk") || s.contains("Crayon") || s.contains("Pencil") => DashStyle::Chalk,
            s if s.contains("Dry") => DashStyle::DryBrush,
            s if s.contains("Calligraphy") => DashStyle::Calligraphy,
            s if s.contains("Brush") => DashStyle::Brush,
            s if s.contains("Pen") => DashStyle::Pen,
            _ => DashStyle::Solid,
        }
    } else if pat_type == 0 {
        let cap = msg.u32(3).unwrap_or(0);
        let first_len = pattern
            .as_ref()
            .and_then(|p| p.fields.iter().find_map(|(f, v)| match v {
                super::wire::WireValue::Fixed32(b) if *f == 4 => Some(f32::from_bits(*b)),
                _ => None,
            }))
            .unwrap_or(4.0);
        // В `TSD.StrokePatternArchive` длины `f4` задаются в кратных толщине линии
        // (сверено живым Keynote 14.5: средние тире = `[2.0, 2.0]`, круглые точки = `cap=1, [0.001, 2.0]`).
        if cap == 1 && first_len <= 1.5 {
            DashStyle::RoundDot
        } else if first_len <= 1.2 {
            DashStyle::Dot
        } else if first_len >= 6.0 {
            DashStyle::LongDash
        } else {
            DashStyle::Dash
        }
    } else {
        DashStyle::Solid
    };

    Some(Stroke { color, width, dash })
}

/// Имя кисти `TSD.SmartStrokeArchive` (f7) или `TSD.PatternedStrokeArchive` (f9).
pub(crate) fn stroke_brush_name(msg: &ProtoMsg) -> Option<String> {
    msg.msg(7)
        .and_then(|s| s.str(2).map(str::to_string))
        .or_else(|| msg.msg(9).and_then(|p| p.str(2).map(str::to_string)))
}

/// Разобрать `TSD.ShadowArchive`. Пустое сообщение (`b""`) в Keynote означает «тень выключена».
pub(crate) fn parse_shadow(msg: &ProtoMsg) -> Option<Shadow> {
    if msg.fields.is_empty() || msg.bool(6) == Some(false) {
        return None;
    }
    let mut color = msg.msg(1).and_then(|c| parse_color(&c)).unwrap_or(Color::BLACK);
    let opacity = msg.f32(5).unwrap_or(1.0).clamp(0.0, 1.0);
    color.a = ((color.a as f32) * opacity).round() as u8;
    if color.a == 0 {
        return None;
    }
    let angle = msg.f32(2).unwrap_or(315.0) as f64;
    let offset = msg.f32(3).unwrap_or(5.0) as f64;
    let blur = msg.i32(4).unwrap_or(1).max(0) as f64;
    let kind = match msg.u32(7).unwrap_or(0) {
        1 => {
            let h = msg.msg(9).and_then(|c| c.f32(2)).unwrap_or(0.2) as f64;
            Some(ShadowKind::Contact { perspective: (h * 50.0).clamp(0.0, 60.0) })
        }
        2 => {
            let curve = msg.msg(10).and_then(|c| c.f32(1)).unwrap_or(0.6) as f64;
            Some(ShadowKind::Curved { curve: curve.clamp(-1.0, 1.0) })
        }
        _ => None,
    };
    if kind.is_none() && blur == 0.0 && offset.abs() < 1e-3 {
        return None;
    }
    let mut sh = Shadow { color, offset_x: 0.0, offset_y: 0.0, blur, kind };
    sh.set_polar(angle, offset);
    Some(sh)
}

/// Разобрать `TSD.ReflectionArchive`. Пустое сообщение (`b""`, без поля `opacity`) — отражение выключено.
pub(crate) fn parse_reflection(msg: &ProtoMsg) -> Option<Reflection> {
    let opacity = msg.f32(1)?.clamp(0.0, 1.0) as f64;
    (opacity > 0.001).then_some(Reflection { opacity })
}

/// Разобрать наконечник линии `TSD.LineEndArchive`.
pub(crate) fn parse_line_end(msg: &ProtoMsg) -> LineEnd {
    let id = msg.str(5).unwrap_or("");
    let filled = msg.bool(4).unwrap_or(true);
    let lower = id.to_ascii_lowercase();
    if lower.contains("none") {
        return LineEnd::None;
    }
    if lower.is_empty() {
        let has_path = msg.msg(1).is_some_and(|p| !p.repeated_msg(1).is_empty());
        if has_path {
            return if filled { LineEnd::Arrow } else { LineEnd::OpenArrow };
        }
        return LineEnd::None;
    }
    if lower.contains("inverted") {
        LineEnd::InvertedArrow
    } else if lower.contains("open arrow") || lower.contains("open_arrow") {
        LineEnd::OpenArrow
    } else if lower.contains("barbed") || lower.contains("triangle") {
        LineEnd::BarbedArrow
    } else if lower.contains("arrow") {
        if filled { LineEnd::Arrow } else { LineEnd::OpenArrow }
    } else if lower.contains("circle") || lower.contains("dot") {
        if filled { LineEnd::Circle } else { LineEnd::OpenCircle }
    } else if lower.contains("square") || lower.contains("box") {
        if filled { LineEnd::Square } else { LineEnd::OpenSquare }
    } else if lower.contains("diamond") {
        LineEnd::Diamond
    } else if lower.contains("line") || lower.contains("bar") || lower.contains("slash") {
        LineEnd::Bar
    } else if filled {
        LineEnd::Arrow
    } else {
        LineEnd::OpenArrow
    }
}

/// Разобрать тень текста (`TSWP.CharacterStylePropertiesArchive` поле 21 → `TSD.ShadowArchive`).
/// В живом Keynote 14.5 угол тени текста (поле 2) задан по часовой стрелке от +X (вниз — плюс Y),
/// пустое сообщение или `enabled (6) == false` означает выключенную тень.
pub(crate) fn parse_text_shadow(msg: &ProtoMsg) -> Option<TextShadow> {
    if msg.fields.is_empty() || msg.bool(6) == Some(false) {
        return None;
    }
    let mut color = msg.msg(1).and_then(|c| parse_color(&c)).unwrap_or(Color::BLACK);
    let opacity = msg.f32(5).unwrap_or(1.0).clamp(0.0, 1.0);
    color.a = ((color.a as f32) * opacity).round() as u8;
    if color.a == 0 {
        return None;
    }
    let angle = msg.f32(2).filter(|v| v.is_finite()).unwrap_or(45.0) as f64;
    let offset = msg.f32(3).filter(|v| v.is_finite()).unwrap_or(5.0).max(0.0) as f64;
    let blur = msg.i32(4).unwrap_or(1).max(0) as f64;
    let rad = angle.to_radians();
    let round = |v: f64| (v * 1e6).round() / 1e6;
    Some(TextShadow {
        on: true,
        color,
        offset_x: round(offset * rad.cos()),
        offset_y: round(offset * rad.sin()),
        blur,
    })
}

/// Нормализация PostScript-имени шрифта Keynote (`HelveticaNeue-Bold`) в семейство,
/// флаги bold/italic и точную насыщенность `font_weight` (100..900).
pub(crate) fn normalize_font_name(raw: &str) -> (String, Option<bool>, Option<bool>, Option<u16>) {
    let raw = raw.trim();
    let (base, suffix) = match raw.split_once('-') {
        Some((b, s)) => (b, s),
        None => (raw, ""),
    };
    let s_low = suffix.to_ascii_lowercase();
    let font_weight = if s_low.contains("thin") || s_low.contains("hairline") {
        Some(100)
    } else if s_low.contains("ultralight") || s_low.contains("extralight") {
        Some(200)
    } else if s_low.contains("light") {
        Some(300)
    } else if s_low.contains("medium") {
        Some(500)
    } else if s_low.contains("semibold") || s_low.contains("demibold") || s_low.contains("demi") {
        Some(600)
    } else if s_low.contains("extrabold") || s_low.contains("ultrabold") || s_low.contains("heavy") {
        Some(800)
    } else if s_low.contains("black") || s_low.contains("ultra") {
        Some(900)
    } else if s_low.contains("bold") {
        Some(700)
    } else if s_low == "regular" || s_low == "roman" || s_low == "book" {
        Some(400)
    } else {
        None
    };
    let bold = font_weight.map(|w| w >= 600);
    let italic = if s_low.contains("italic") || s_low.contains("oblique") {
        Some(true)
    } else {
        None
    };

    let family = match base {
        "HelveticaNeue" => "Helvetica Neue".to_string(),
        "ArialMT" | "Arial" => "Arial".to_string(),
        "TimesNewRomanPSMT" | "TimesNewRomanPS" => "Times New Roman".to_string(),
        "CourierNewPSMT" | "CourierNewPS" => "Courier New".to_string(),
        "AvenirNext" => "Avenir Next".to_string(),
        "GillSans" => "Gill Sans".to_string(),
        "SFProDisplay" | "SFProText" | "SFPro" | ".AppleSystemUIFont" => "SF Pro".to_string(),
        "TrebuchetMS" => "Trebuchet MS".to_string(),
        "ComicSansMS" => "Comic Sans MS".to_string(),
        other => other.trim_end_matches("MT").trim_end_matches("PS").to_string(),
    };
    (family, bold, italic, font_weight)
}

/// Вытащить `CharStyle` из `TSWP.CharacterStylePropertiesArchive`.
pub(crate) fn parse_char_props(msg: &ProtoMsg) -> CharStyle {
    let mut cs = CharStyle::default();
    if let Some(raw_font) = msg.str(5).filter(|s| !s.is_empty()) {
        let (family, inferred_bold, inferred_italic, inferred_weight) = normalize_font_name(raw_font);
        if !family.is_empty() {
            cs.font_family = Some(family);
        }
        cs.bold = inferred_bold;
        cs.italic = inferred_italic;
        cs.font_weight = inferred_weight;
    }
    if let Some(b) = msg.bool(1) {
        cs.bold = Some(b);
        // `font_weight` главнее `bold` в `mk_model`: согласуем их при явном флаге bold.
        if b && cs.font_weight.is_none_or(|w| w < 600) {
            cs.font_weight = Some(700);
        } else if !b && cs.font_weight.is_none_or(|w| w >= 600) {
            cs.font_weight = Some(400);
        }
    }
    if let Some(i) = msg.bool(2) {
        cs.italic = Some(i);
    }
    if let Some(sz) = msg.f32(3).filter(|v| v.is_finite() && *v > 0.0) {
        cs.font_size = Some(sz as f64);
    }
    if let Some(c) = msg.msg(7).and_then(|m| parse_color(&m)) {
        cs.color = Some(c);
    }
    if let Some(sc) = msg.u32(10) {
        cs.script = Some(match sc {
            1 => TextScript::Superscript,
            2 => TextScript::Subscript,
            _ => TextScript::None,
        });
    }
    if let Some(u) = msg.u32(11) {
        cs.underline = Some(u != 0);
    }
    if let Some(st) = msg.u32(12) {
        cs.strikethrough = Some(st != 0);
    }
    if let Some(cap) = msg.u32(13) {
        cs.capitalization = Some(match cap {
            1 => Capitalization::AllCaps,
            2 => Capitalization::SmallCaps,
            3 => Capitalization::TitleCase,
            _ => Capitalization::None,
        });
    }
    if let Some(bs) = msg.f32(14).filter(|v| v.is_finite() && v.abs() > 0.01) {
        cs.baseline_shift = Some(bs as f64);
    }
    if let Some(lig) = msg.u32(16) {
        cs.ligatures = Some(match lig {
            1 => Ligatures::None,
            2 => Ligatures::All,
            _ => Ligatures::Default,
        });
    }
    if let Some(sh_msg) = msg.msg(21) {
        cs.text_shadow = Some(
            parse_text_shadow(&sh_msg)
                .unwrap_or(TextShadow { on: false, ..TextShadow::default() }),
        );
    }
    // Фон текста (`TSWP.CharacterStylePropertiesArchive.text_background`, поле 23 → `TSP.Color`).
    if let Some(bg_msg) = msg.msg(23) {
        cs.highlight = Some(parse_color(&bg_msg).unwrap_or(Color::TRANSPARENT));
    }
    if let Some(tr) = msg.f32(27).filter(|v| v.is_finite() && v.abs() > 1e-4) {
        // В Keynote tracking — доля от кегля, в модели — пункты.
        let base_sz = cs.font_size.unwrap_or(24.0);
        cs.letter_spacing = Some(tr as f64 * base_sz);
    }
    if let Some(ol_msg) = msg.msg(44) {
        cs.outline = Some(match parse_stroke(&ol_msg) {
            Some(s) => TextOutline { on: true, color: s.color, width: s.width, dash: s.dash },
            None => TextOutline { on: false, ..TextOutline::default() },
        });
    }
    cs
}

/// Вытащить `ParagraphStyle` и ссылку `list_style` из `TSWP.ParagraphStylePropertiesArchive`.
fn parse_para_props(msg: &ProtoMsg) -> (ParagraphStyle, Option<u64>) {
    let mut ps = ParagraphStyle::default();
    if let Some(al) = msg.u32(1) {
        ps.align = Some(match al {
            0 => TextAlign::Left,
            1 => TextAlign::Right,
            2 => TextAlign::Center,
            3 => TextAlign::Justify,
            4 => TextAlign::Auto,
            _ => TextAlign::Left,
        });
    }
    if let Some(ls) = msg.msg(13) {
        let mode = ls.u32(1).unwrap_or(0);
        if let Some(amount) = ls.f32(2).filter(|v| v.is_finite() && *v > 0.0) {
            match mode {
                0 => ps.line_spacing = Some(amount as f64),
                1 | 2 => {
                    ps.line_spacing = Some(amount as f64);
                    ps.line_spacing_rule = Some(if mode == 2 {
                        mk_model::LineSpacingRule::Exactly
                    } else {
                        mk_model::LineSpacingRule::AtLeast
                    });
                }
                _ => {}
            }
        }
    }
    if let Some(sb) = msg.f32(21).filter(|v| v.is_finite() && *v >= 0.0) {
        ps.space_before = Some(sb as f64);
    }
    if let Some(sa) = msg.f32(20).filter(|v| v.is_finite() && *v >= 0.0) {
        ps.space_after = Some(sa as f64);
    }
    if let Some(fi) = msg.f32(7).filter(|v| v.is_finite() && *v >= 0.0) {
        ps.first_line_indent = Some(fi as f64);
    }
    if let Some(li) = msg.f32(11).filter(|v| v.is_finite() && *v >= 0.0) {
        ps.left_indent = Some(li as f64);
    }
    if let Some(ri) = msg.f32(19).filter(|v| v.is_finite() && *v >= 0.0) {
        ps.right_indent = Some(ri as f64);
    }
    let list_style_id = if msg.bool(39) == Some(true) { None } else { msg.ref_id(40) };
    (ps, list_style_id)
}

/// Накопитель фона и границы абзаца вдоль цепочки `parent` → дочерний стиль
/// (в Keynote `stroke` может быть в родителе, а `border_positions` — в дочернем, либо сброшен через `*_null`).
#[derive(Default)]
struct ParaBorderAccum {
    background: Option<Color>,
    stroke: Option<Stroke>,
    sides: Option<(bool, bool, bool, bool)>,
    offset: Option<f64>,
    rounded: Option<bool>,
}

impl ParaBorderAccum {
    fn apply(&mut self, msg: &ProtoMsg) {
        if msg.bool(5) == Some(true) {
            self.background = None;
        } else if let Some(bg) = msg.msg(6).and_then(|c| parse_color(&c)) {
            self.background = Some(bg);
        }
        if msg.bool(31) == Some(true) {
            self.stroke = None;
        } else if let Some(st) = msg.msg(32).and_then(|s| parse_stroke(&s)) {
            self.stroke = Some(st);
        }
        if let Some(pos) = msg.i32(45) {
            self.sides = Some(parse_border_positions_f45(pos));
        } else if let Some(dep) = msg.i32(15) {
            self.sides = Some(parse_deprecated_borders_f15(dep));
        }
        if msg.bool(16) == Some(true) {
            self.offset = None;
        } else if let Some(pt) = msg.msg(17) {
            // Сверено живым Keynote 14.5: `f17` (`rule_offset`, `TSP.Point`) хранит сдвиг
            // относительно базовых 6 пт Keynote (`(0, 0)` → 6 пт, `(4, 4)` → 10 пт).
            let dx = pt.f32(1).filter(|v| v.is_finite()).unwrap_or(0.0) as f64;
            let dy = pt.f32(2).filter(|v| v.is_finite()).unwrap_or(0.0) as f64;
            let delta = if dy.abs() >= dx.abs() { dy } else { dx };
            self.offset = Some((6.0 + delta).clamp(0.0, 200.0));
        }
        if let Some(r) = msg.bool(46) {
            self.rounded = Some(r);
        }
    }

    fn finish(self, ps: &mut ParagraphStyle) {
        if let Some(bg) = self.background {
            ps.background = Some(bg);
        }
        if let (Some(stroke), Some((top, bottom, left, right))) = (self.stroke, self.sides) {
            if top || bottom || left || right {
                let all_four = top && bottom && left && right;
                ps.border = Some(mk_model::ParagraphBorder {
                    stroke,
                    top,
                    bottom,
                    left,
                    right,
                    offset: self.offset.unwrap_or(6.0),
                    rounded: all_four && self.rounded.unwrap_or(false),
                });
            }
        }
    }
}

/// Битовая маска сторон границы абзаца Keynote (`border_positions`, поле 45 — сверено живым Keynote 14.5):
/// 1 = сверху, 2 = снизу, 4 = слева, 8 = справа (все 4 стороны = 15).
fn parse_border_positions_f45(bits: i32) -> (bool, bool, bool, bool) {
    if bits <= 0 {
        return (false, false, false, false);
    }
    ((bits & 1) != 0, (bits & 2) != 0, (bits & 4) != 0, (bits & 8) != 0)
}

/// Устаревшее поле сторон границы абзаца (`deprecated_borders`, поле 15):
/// 1 = сверху, 2 = снизу, 3 = сверху и снизу, 4 = все четыре стороны.
fn parse_deprecated_borders_f15(v: i32) -> (bool, bool, bool, bool) {
    match v {
        1 => (true, false, false, false),
        2 => (false, true, false, false),
        3 => (true, true, false, false),
        4 => (true, true, true, true),
        _ => (false, false, false, false),
    }
}

/// Собрать цепочку стилей от корня (самого старого родителя) к листу `style_id`.
pub(crate) fn style_chain<'a>(archive: &'a KeynoteArchive, style_id: u64) -> Vec<&'a super::iwa::ArchivedObject> {
    let mut chain = Vec::new();
    let mut seen = HashSet::new();
    let mut cur = Some(style_id);
    while let Some(id) = cur {
        if chain.len() >= MAX_STYLE_DEPTH || !seen.insert(id) {
            break;
        }
        let Some(obj) = archive.get(id) else { break };
        chain.push(obj);
        // У TSWP.ShapeStyleArchive (2025) super = TSD.ShapeStyleArchive (поле 1) -> super = TSS.StyleArchive (поле 1).
        let tss_super = if obj.msg_type == TSWP_SHAPE_STYLE {
            obj.msg.msg(1).and_then(|s| s.msg(1))
        } else {
            obj.msg.msg(1)
        };
        cur = tss_super.and_then(|s| s.ref_id(3));
    }
    chain.reverse();
    chain
}

/// Разрешённый стиль абзаца (со всей цепочкой `parent`).
#[derive(Clone, Debug, Default)]
pub(crate) struct ResolvedParaStyle {
    pub char_style: CharStyle,
    pub para_style: ParagraphStyle,
    pub list_style_id: Option<u64>,
    pub name: Option<String>,
}

pub(crate) fn resolve_paragraph_style(archive: &KeynoteArchive, style_id: u64) -> ResolvedParaStyle {
    let mut out = ResolvedParaStyle::default();
    let mut borders = ParaBorderAccum::default();
    for obj in style_chain(archive, style_id) {
        if let Some(name) = obj.msg.msg(1).and_then(|s| s.str(1).map(str::to_string)).filter(|n| !n.is_empty()) {
            out.name = Some(name);
        }
        if let Some(cp) = obj.msg.msg(11) {
            out.char_style = out.char_style.merged(&parse_char_props(&cp));
        }
        if let Some(pp) = obj.msg.msg(12) {
            let (ps, ls) = parse_para_props(&pp);
            out.para_style = out.para_style.merged(&ps);
            borders.apply(&pp);
            if ls.is_some() {
                out.list_style_id = ls;
            }
        }
    }
    borders.finish(&mut out.para_style);
    out
}

pub(crate) fn resolve_char_style(archive: &KeynoteArchive, style_id: u64) -> CharStyle {
    let mut out = CharStyle::default();
    for obj in style_chain(archive, style_id) {
        if let Some(cp) = obj.msg.msg(11) {
            out = out.merged(&parse_char_props(&cp));
        }
    }
    out
}

/// Разрешённый стиль списка по уровням `0..9`.
#[derive(Clone, Debug, Default)]
pub(crate) struct ResolvedListStyle {
    pub label_types: Vec<u32>,
    pub strings: Vec<String>,
    pub number_types: Vec<u32>,
    pub indents: Vec<f32>,
    pub text_indents: Vec<f32>,
    pub scales: Vec<f32>,
    pub baseline_offsets: Vec<f32>,
    pub tiered: Vec<bool>,
    pub font_color: Option<Color>,
    pub image_data_ids: Vec<Option<u64>>,
}

impl ResolvedListStyle {
    pub fn bullet_for_level<F>(&self, level: usize, start_override: Option<u32>, mut resolve_media: F) -> Option<Bullet>
    where
        F: FnMut(u64) -> Option<MediaId>,
    {
        let lt = *self.label_types.get(level).or_else(|| self.label_types.last())?;
        match lt {
            0 => None, // kNone
            1 => {
                // kImage
                let media = self
                    .image_data_ids
                    .get(level)
                    .copied()
                    .flatten()
                    .and_then(&mut resolve_media);
                let picture = match media {
                    Some(media) => BulletPicture::Custom { media },
                    None => BulletPicture::Square,
                };
                Some(Bullet::Image { picture })
            }
            2 => {
                // kString
                let ch = self
                    .strings
                    .get(level)
                    .or_else(|| self.strings.last())
                    .cloned()
                    .unwrap_or_else(|| "•".into());
                if ch.is_empty() {
                    None
                } else {
                    Some(Bullet::Char { char: ch })
                }
            }
            3 => {
                // kNumber: порядок ListNumberFormat::ALL совпадает с NumberType Keynote (0..14).
                let nt = self.number_types.get(level).copied().unwrap_or(0) as usize;
                let format = ListNumberFormat::ALL.get(nt).copied().unwrap_or_default();
                let tiered = self.tiered.get(level).copied().unwrap_or(false);
                Some(Bullet::Numbered {
                    start: start_override.unwrap_or(1).max(1),
                    format,
                    tiered,
                    restart: start_override.is_some(),
                })
            }
            _ => None,
        }
    }
}

pub(crate) fn resolve_list_style(archive: &KeynoteArchive, style_id: u64) -> ResolvedListStyle {
    let mut out = ResolvedListStyle::default();
    for obj in style_chain(archive, style_id) {
        let m = &obj.msg;
        let ltypes = m.repeated_u32(11);
        if !ltypes.is_empty() {
            out.label_types = ltypes;
        }
        let strs = m.repeated_str(16);
        if !strs.is_empty() {
            out.strings = strs.into_iter().map(str::to_string).collect();
        }
        let ntypes = m.repeated_u32(15);
        if !ntypes.is_empty() {
            out.number_types = ntypes;
        }
        let text_indents: Vec<f32> = m.fields.iter().filter_map(|(f, v)| match v {
            super::wire::WireValue::Fixed32(b) if *f == 12 => Some(f32::from_bits(*b)),
            _ => None,
        }).collect();
        if !text_indents.is_empty() {
            out.text_indents = text_indents;
        }
        let indents: Vec<f32> = m.fields.iter().filter_map(|(f, v)| match v {
            super::wire::WireValue::Fixed32(b) if *f == 13 => Some(f32::from_bits(*b)),
            _ => None,
        }).collect();
        if !indents.is_empty() {
            out.indents = indents;
        }
        let geoms = m.repeated_msg(14);
        if !geoms.is_empty() {
            out.scales = geoms.iter().map(|g| g.f32(1).unwrap_or(1.0)).collect();
            out.baseline_offsets = geoms.iter().map(|g| g.f32(2).unwrap_or(0.0)).collect();
        }
        let tiered: Vec<bool> = m.repeated_u32(25).into_iter().map(|v| v != 0).collect();
        if !tiered.is_empty() {
            out.tiered = tiered;
        }
        if let Some(c) = m.msg(21).and_then(|c| parse_color(&c)) {
            out.font_color = Some(c);
        }
        let imgs = m.repeated_msg(17);
        if !imgs.is_empty() {
            out.image_data_ids = imgs.into_iter().map(|im| im.data_ref_id(3)).collect();
        }
    }
    out
}

/// Текстовые свойства контейнера из `TSWP.ShapeStylePropertiesArchive`.
#[derive(Clone, Debug, Default)]
pub(crate) struct ShapeTextProps {
    pub valign: Option<VerticalAlign>,
    pub insets: Option<Insets>,
    pub shrink_to_fit: Option<bool>,
    pub columns: Option<u32>,
    pub column_gap: Option<f64>,
}

/// Разрешённый стиль фигуры (`TSD.ShapeStyleArchive` / `TSWP.ShapeStyleArchive`).
#[derive(Clone, Debug)]
pub(crate) struct ResolvedShapeStyle {
    pub fill: Fill,
    pub stroke: Option<Stroke>,
    pub stroke_brush_name: Option<String>,
    pub opacity: f64,
    pub shadow: Option<Shadow>,
    pub reflection: Option<Reflection>,
    pub head_end: Option<LineEnd>,
    pub tail_end: Option<LineEnd>,
    pub text_props: ShapeTextProps,
}

impl Default for ResolvedShapeStyle {
    fn default() -> Self {
        Self {
            fill: Fill::None,
            stroke: None,
            stroke_brush_name: None,
            opacity: 1.0,
            shadow: None,
            reflection: None,
            head_end: None,
            tail_end: None,
            text_props: ShapeTextProps::default(),
        }
    }
}

pub(crate) fn resolve_shape_style<F>(
    archive: &KeynoteArchive,
    style_id: u64,
    mut resolve_media: F,
) -> ResolvedShapeStyle
where
    F: FnMut(u64) -> Option<MediaId>,
{
    let mut out = ResolvedShapeStyle::default();
    for obj in style_chain(archive, style_id) {
        let tsd_props = if obj.msg_type == TSWP_SHAPE_STYLE {
            obj.msg.msg(1).and_then(|s| s.msg(11))
        } else {
            obj.msg.msg(11)
        };
        if let Some(sp) = tsd_props {
            if let Some(fill) = sp.msg(1) {
                out.fill = parse_fill(&fill, &mut resolve_media);
            }
            if let Some(stroke) = sp.msg(2) {
                out.stroke = parse_stroke(&stroke);
                out.stroke_brush_name = stroke_brush_name(&stroke);
            }
            if let Some(op) = sp.f32(3).filter(|v| v.is_finite()) {
                out.opacity = (op as f64).clamp(0.0, 1.0);
            }
            if let Some(sh) = sp.msg(4) {
                out.shadow = parse_shadow(&sh);
            }
            if let Some(rf) = sp.msg(5) {
                out.reflection = parse_reflection(&rf);
            }
            if let Some(he) = sp.msg(6) {
                out.head_end = Some(parse_line_end(&he));
            }
            if let Some(te) = sp.msg(7) {
                out.tail_end = Some(parse_line_end(&te));
            }
        }
        // Текстовые свойства контейнера (TSWP.ShapeStyleArchive, поле 11).
        if obj.msg_type == TSWP_SHAPE_STYLE {
            if let Some(tp) = obj.msg.msg(11) {
                if let Some(sf) = tp.bool(1) {
                    out.text_props.shrink_to_fit = Some(sf);
                }
                if let Some(va) = tp.u32(2) {
                    out.text_props.valign = Some(match va {
                        1 => VerticalAlign::Middle,
                        2 => VerticalAlign::Bottom,
                        _ => VerticalAlign::Top,
                    });
                }
                if tp.bool(5) != Some(true) {
                    if let Some(pad) = tp.msg(6) {
                        out.text_props.insets = Some(Insets {
                            left: pad.f32(1).unwrap_or(0.0) as f64,
                            top: pad.f32(2).unwrap_or(0.0) as f64,
                            right: pad.f32(3).unwrap_or(0.0) as f64,
                            bottom: pad.f32(4).unwrap_or(0.0) as f64,
                        });
                    }
                }
                if tp.bool(3) != Some(true) {
                    if let Some(eq) = tp.msg(4).and_then(|c| c.msg(1)) {
                        if let Some(cnt) = eq.u32(1).filter(|&n| (1..=16).contains(&n)) {
                            out.text_props.columns = Some(cnt);
                        }
                        if let Some(gap) = eq.f32(2).filter(|g| g.is_finite() && *g >= 0.0) {
                            out.text_props.column_gap = Some(gap as f64);
                        }
                    }
                }
            }
        }
    }
    out
}

/// Разрешённый стиль медиа-объекта (`TSD.MediaStyleArchive`).
#[derive(Clone, Debug)]
pub(crate) struct ResolvedMediaStyle {
    pub stroke: Option<Stroke>,
    pub opacity: f64,
    pub shadow: Option<Shadow>,
    pub reflection: Option<Reflection>,
}

impl Default for ResolvedMediaStyle {
    fn default() -> Self {
        Self { stroke: None, opacity: 1.0, shadow: None, reflection: None }
    }
}

pub(crate) fn resolve_media_style(archive: &KeynoteArchive, style_id: u64) -> ResolvedMediaStyle {
    let mut out = ResolvedMediaStyle::default();
    for obj in style_chain(archive, style_id) {
        if let Some(mp) = obj.msg.msg(11) {
            if let Some(stroke) = mp.msg(1) {
                out.stroke = parse_stroke(&stroke);
            }
            if let Some(op) = mp.f32(2).filter(|v| v.is_finite()) {
                out.opacity = (op as f64).clamp(0.0, 1.0);
            }
            if let Some(sh) = mp.msg(3) {
                out.shadow = parse_shadow(&sh);
            }
            if let Some(rf) = mp.msg(4) {
                out.reflection = parse_reflection(&rf);
            }
        }
    }
    out
}

/// Число строк буквицы из `TSWP.DropCapStyleArchive` (таблица `table_drop_cap_style`, поле 28
/// `TSWP.StorageArchive`): `drop_cap_properties (12)` → `drop_cap (1)` → `number_of_lines (2)`
/// (по умолчанию в proto — 3 строки; `0` — буквица выключена).
pub(crate) fn resolve_drop_cap_lines(archive: &KeynoteArchive, style_id: u64) -> Option<u8> {
    let mut lines: Option<u32> = None;
    for obj in style_chain(archive, style_id) {
        if let Some(dc) = obj.msg.msg(12).and_then(|p| p.msg(1)) {
            if let Some(n) = dc.u32(2) {
                lines = Some(n);
            } else if lines.is_none() {
                // По умолчанию в `TSWP.DropCapArchive.number_of_lines` задано 3.
                lines = Some(3);
            }
        }
    }
    lines.filter(|&n| n > 0).map(|n| n.min(10) as u8)
}
