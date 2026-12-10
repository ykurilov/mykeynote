//! Заливки, линии и тени DrawingML → наша модель.
use mk_model::*;

use super::super::common::{brush_from_name, dash_from_name, fit_from_name, line_end_from_name, MK_BRUSH_URI, MK_FIT_URI};
use super::super::units::{from_angle, Units};
use super::super::xml::El;
use super::color::{first_color, first_srgb, ColorCx};
use super::{Importer, Part};

const FILL_TAGS: [&str; 6] = ["noFill", "solidFill", "gradFill", "blipFill", "pattFill", "grpFill"];

/// Элемент заливки среди детей (`p:spPr`, `a:tcPr`, `p:bgPr`...).
pub(crate) fn fill_el(container: &El) -> Option<&El> {
    container.children.iter().find(|c| FILL_TAGS.contains(&c.name.as_str()))
}

/// Заливка из элемента заливки. `None` — заливка не поддержана.
pub(crate) fn fill_from(el: &El, imp: &mut Importer, part: &Part, cx: &ColorCx) -> Option<Fill> {
    match el.name.as_str() {
        "noFill" => Some(Fill::None),
        "solidFill" => Some(first_color(el, cx).map(Fill::solid).unwrap_or(Fill::None)),
        "gradFill" => {
            let mut stops: Vec<GradientStop> = el
                .child("gsLst")
                .map(|l| {
                    l.children_named("gs")
                        .filter_map(|g| Some(GradientStop { midpoint: None, offset: g.attr_f64("pos").unwrap_or(0.0) / 100_000.0, color: first_color(g, cx)? }))
                        .collect()
                })
                .unwrap_or_default();
            stops.sort_by(|a, b| a.offset.total_cmp(&b.offset));
            if stops.is_empty() {
                return Some(Fill::None);
            }
            let angle = match el.child("lin") {
                Some(lin) => from_angle(lin.attr_i64("ang").unwrap_or(0)),
                None => match el.child("path").and_then(|p| p.attr("path")) {
                    Some("circle") => return Some(Fill::RadialGradient { stops }),
                    Some(_) => {
                        imp.skip("градиент по форме заменён радиальным");
                        return Some(Fill::RadialGradient { stops });
                    }
                    None => 90.0,
                },
            };
            Some(Fill::LinearGradient { angle, stops })
        }
        "blipFill" => {
            let media = imp.blip_media(el.child("blip")?, part)?;
            let marker_el = el
                .path(&["blip", "extLst"])
                .and_then(|l| l.children_named("ext").find(|e| e.attr("uri") == Some(MK_FIT_URI)))
                .and_then(|e| e.child("fit"));
            let marker = marker_el.and_then(|f| f.attr("val")).and_then(fit_from_name);
            let tint = marker_el.and_then(|f| f.attr("tint")).and_then(Color::parse);
            let marker_scale = marker_el.and_then(|f| f.attr("scale")).and_then(|v| v.parse::<f64>().ok()).filter(|k| k.is_finite() && *k > 0.0);
            // Плитка DrawingML — наша «Мозаика»; масштаб из sx (тысячные доли процента).
            if let Some(tile) = el.child("tile").filter(|_| marker.is_none() || marker == Some(ImageFit::Tile)) {
                let sx = tile.attr_i64("sx").filter(|v| *v > 0).map(|v| v as f64 / 100_000.0);
                let scale = marker_scale.or(sx).filter(|k| (k - 1.0).abs() > 1e-9);
                return Some(Fill::Image { media, fit: ImageFit::Tile, scale, tint });
            }
            let nonzero = |r: Option<&El>| r.is_some_and(|r| ["l", "t", "r", "b"].iter().any(|k| r.attr_i64(k).unwrap_or(0) != 0));
            let fit = marker.unwrap_or(if nonzero(el.child("srcRect")) {
                ImageFit::Cover
            } else if nonzero(el.path(&["stretch", "fillRect"])) {
                ImageFit::Contain
            } else {
                ImageFit::Stretch
            });
            let scale = marker_scale.filter(|_| fit == ImageFit::Original);
            Some(Fill::Image { media, fit, scale, tint })
        }
        "pattFill" => {
            imp.skip("узорная заливка заменена сплошной");
            Some(el.child("fgClr").and_then(|c| first_color(c, cx)).map(Fill::solid).unwrap_or(Fill::None))
        }
        // Заливка группы: у нас групп нет, берём «без заливки».
        "grpFill" => Some(Fill::None),
        _ => None,
    }
}

/// Стиль из темы по ссылке (`fillRef idx`, `bgRef idx`) с подстановкой phClr.
pub(crate) fn style_fill(r: &El, imp: &mut Importer, part: &Part, cx: &ColorCx) -> Option<Fill> {
    let idx = r.attr_i64("idx")?;
    let ph = first_srgb(r, cx);
    let cx = cx.with_ph(ph);
    let el = if idx >= 1001 {
        imp.scheme.bg_fill_styles.get((idx - 1001) as usize).cloned()
    } else if idx >= 1 {
        imp.scheme.fill_styles.get((idx - 1) as usize).cloned()
    } else {
        return Some(Fill::None);
    };
    match el {
        Some(el) => fill_from(&el, imp, part, &cx),
        None => ph.map(|c| Fill::solid(crate::pptx::file_colors::from_file(c))),
    }
}

/// Линия: обводка и стрелки (начало, конец). `style_ln` — линия из p:style lnRef.
pub(crate) fn stroke_from(ln: Option<&El>, style_ln: Option<(El, ColorCx)>, u: Units, cx: &ColorCx) -> (Option<Stroke>, LineEnd, LineEnd) {
    // Свойства по слоям: стиль темы, затем своя a:ln.
    let mut width: Option<i64> = None;
    let mut color: Option<Option<Color>> = None;
    let mut dash = DashStyle::Solid;
    let mut round = false;
    let mut head = LineEnd::None;
    let mut tail = LineEnd::None;
    let mut layer = |l: &El, cx: &ColorCx| {
        if let Some(w) = l.attr_i64("w") {
            width = Some(w);
        }
        if l.child("noFill").is_some() {
            color = Some(None);
        } else if let Some(f) = l.child("solidFill") {
            color = Some(first_color(f, cx));
        } else if let Some(g) = l.child("gradFill") {
            color = Some(g.child("gsLst").and_then(|s| s.child("gs")).and_then(|gs| first_color(gs, cx)));
        }
        if let Some(d) = l.child("prstDash").and_then(|d| d.attr("val")) {
            dash = dash_from_name(d);
        }
        let brush = l.path(&["extLst"]).and_then(|e| e.children_named("ext").find(|e| e.attr("uri") == Some(MK_BRUSH_URI))).and_then(|e| e.child("brush"));
        if let Some(b) = brush.and_then(|b| b.attr("val")).and_then(brush_from_name) {
            dash = b;
        }
        if let Some(cap) = l.attr("cap") {
            round = cap == "rnd";
        }
        if let Some(h) = l.child("headEnd") {
            head = h.attr("type").map_or(LineEnd::None, line_end_from_name);
        }
        if let Some(t) = l.child("tailEnd") {
            tail = t.attr("type").map_or(LineEnd::None, line_end_from_name);
        }
    };
    if let Some((el, scx)) = &style_ln {
        layer(el, scx);
    }
    if let Some(l) = ln {
        layer(l, cx);
    }
    // Точки с круглыми концами — круглые точки Keynote.
    let dash = if round && dash == DashStyle::Dot { DashStyle::RoundDot } else { dash };
    let stroke = match color {
        Some(Some(c)) => Some(Stroke { color: c, width: u.from_emu(width.unwrap_or(9_525)), dash }),
        _ => None,
    };
    (stroke, head, tail)
}

/// Тень из `a:effectLst/a:outerShdw`.
pub(crate) fn shadow_from(effects: Option<&El>, u: Units, cx: &ColorCx) -> Option<Shadow> {
    let s = effects?.child("outerShdw")?;
    let dist = u.from_emu(s.attr_i64("dist").unwrap_or(0));
    let dir = from_angle(s.attr_i64("dir").unwrap_or(0)).to_radians();
    Some(Shadow::drop(
        first_color(s, cx).unwrap_or(Color::rgba(0, 0, 0, 128)),
        dist * dir.cos(),
        dist * dir.sin(),
        u.from_emu(s.attr_i64("blurRad").unwrap_or(0)),
    ))
}

/// Отражение: `a:effectLst/a:reflection`. Непрозрачность у края — `stA`.
pub(crate) fn reflection_from(effects: Option<&El>) -> Option<Reflection> {
    let r = effects?.child("reflection")?;
    Some(Reflection { opacity: (r.attr_f64("stA").unwrap_or(100_000.0) / 100_000.0).clamp(0.0, 1.0) })
}
