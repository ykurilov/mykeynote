//! Объекты слайда → p:sp, p:pic, p:graphicFrame.
use std::collections::HashMap;

use mk_model::*;

use super::super::common::*;
use super::super::package::{rel, Rels};
use super::super::units::{to_angle, to_pct, Units};
use super::super::xml::Xml;
use super::media::MediaStore;
use super::labels::write_labels;
use super::table::write_table;
use super::text::{write_slide_number_body, write_text_body};

/// Всё, что нужно для записи одной части (слайда, макета, мастера).
pub(crate) struct PartCtx<'a> {
    pub doc: &'a Document,
    pub theme: &'a Theme,
    pub u: Units,
    pub rels: Rels,
    pub media: &'a mut MediaStore,
    next_id: u32,
    /// Номера объектов в части (cNvPr id) — нужны анимациям.
    pub spids: HashMap<ObjectId, u32>,
    /// Заполнители, которые есть в макете: только их пишем как p:ph (тип, idx).
    pub placeholders: Vec<(PlaceholderKind, u32)>,
    /// Сколько заполнителей-картинок уже записано: n-й объект берёт n-й idx макета.
    media_written: usize,
}

impl<'a> PartCtx<'a> {
    pub fn new(doc: &'a Document, media: &'a mut MediaStore) -> Self {
        Self {
            doc,
            theme: &doc.presentation.theme,
            u: Units::export(),
            rels: Rels::default(),
            media,
            next_id: 2,
            spids: HashMap::new(),
            placeholders: Vec::new(),
            media_written: 0,
        }
    }

    pub fn next_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Связь с картинкой: (rId растра, rId SVG, размер в пикселях).
    pub fn image_rel(&mut self, media: &MediaId) -> Option<(String, Option<String>, Option<(u32, u32)>)> {
        self.image_rel_edited(media, None)
    }

    /// То же для картинки после регулировок и Мгновенной альфы.
    pub fn image_rel_edited(&mut self, media: &MediaId, edit: Option<&mk_render::ImageEdit>) -> Option<(String, Option<String>, Option<(u32, u32)>)> {
        let m = self.media.get_edited(self.doc, media, edit)?;
        let rel_target = |p: &str| format!("../{}", p.trim_start_matches("ppt/"));
        let raster = self.rels.add(&rel::ty("image"), &rel_target(&m.raster));
        let svg = m.svg.as_ref().map(|s| self.rels.add(&rel::ty("image"), &rel_target(s)));
        Some((raster, svg, m.pixel_size))
    }

    /// Связи видео или аудио: `(rId video/audio, rId media p14)`.
    pub fn av_rels(&mut self, media: &MediaId, is_video: bool) -> Option<(String, String)> {
        let path = self.media.get_av(self.doc, media)?;
        let target = format!("../{}", path.trim_start_matches("ppt/"));
        let legacy = self.rels.add(&rel::ty(if is_video { "video" } else { "audio" }), &target);
        let p14 = self.rels.add(MEDIA_REL, &target);
        Some((legacy, p14))
    }

    /// PNG-заглушка для видео без постера.
    pub fn video_placeholder_rel(&mut self, w: f64, h: f64) -> Option<String> {
        let (rw, rh) = (w.round().max(1.0) as u32, h.round().max(1.0) as u32);
        let key = format!("video-ph:{rw}x{rh}");
        let px = (w * 2.0).clamp(320.0, 1280.0) as u32;
        let m = self.media.drawn(key, || {
            let png = mk_render::video_placeholder_png(w, h, px).ok()?;
            let ph = (h.max(1.0) / w.max(1.0) * px as f64).round().max(1.0) as u32;
            Some((png, (px, ph)))
        })?;
        Some(self.rels.add(&rel::ty("image"), &format!("../{}", m.raster.trim_start_matches("ppt/"))))
    }

    /// PNG-значок аудио-объекта (наш значок динамика).
    pub fn audio_badge_rel(&mut self) -> Option<String> {
        const PX: u32 = 256;
        let m = self.media.drawn("audio-badge".into(), || Some((mk_render::audio_badge_png(PX).ok()?, (PX, PX))))?;
        Some(self.rels.add(&rel::ty("image"), &format!("../{}", m.raster.trim_start_matches("ppt/"))))
    }
}

impl PartCtx<'_> {
    /// Связь с картинкой заливки, нарисованной нашим рендером (рамка w×h пт).
    pub fn drawn_rel(&mut self, fill: &Fill, w: f64, h: f64) -> Option<String> {
        if !(w > 0.0 && h > 0.0) {
            return None;
        }
        let key = format!("{fill:?}@{w}x{h}");
        let px = (w * 2.0).clamp(960.0, 2560.0) as u32;
        let m = self.media.drawn(key, || {
            let png = mk_render::fill_png(fill, w, h, px).ok()?;
            let size = (px, (h / w * px as f64).round() as u32);
            Some((png, size))
        })?;
        Some(self.rels.add(&rel::ty("image"), &format!("../{}", m.raster.trim_start_matches("ppt/"))))
    }
}

/// Картинка пункта: своя — из медиатеки, картинка галереи — нарисованная нашим рендером.
impl super::text::BulletBlips for PartCtx<'_> {
    fn bullet_blip(&mut self, picture: &BulletPicture) -> Option<String> {
        if let BulletPicture::Custom { media } = picture {
            return self.image_rel(media).map(|(raster, _, _)| raster);
        }
        const PX: u32 = 128;
        let m = self.media.drawn(format!("bullet:{}", picture.name()), || Some((mk_render::bullet_picture_png(picture, PX).ok()?, (PX, PX))))?;
        Some(self.rels.add(&rel::ty("image"), &format!("../{}", m.raster.trim_start_matches("ppt/"))))
    }
}

pub(crate) fn color_xml(x: &mut Xml, c: Color, opacity: f64) {
    let c = crate::pptx::file_colors::to_file(c);
    let hex = format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b);
    let alpha = c.alpha_f() * opacity.clamp(0.0, 1.0);
    if alpha >= 0.9999 {
        x.empty("a:srgbClr", &[("val", hex)]);
    } else {
        x.el("a:srgbClr", &[("val", hex)], |x| x.empty("a:alpha", &[("val", to_pct(alpha).to_string())]));
    }
}

pub(crate) fn solid_fill(x: &mut Xml, c: Color, opacity: f64) {
    x.el("a:solidFill", &[], |x| color_xml(x, c, opacity));
}

/// Заливка в рамке w×h точек (размер нужен, чтобы вписать картинку).
pub(crate) fn fill_xml(x: &mut Xml, ctx: &mut PartCtx, fill: &Fill, opacity: f64, w: f64, h: f64) {
    match fill {
        Fill::None => x.empty("a:noFill", &[]),
        Fill::Solid { color } => solid_fill(x, *color, opacity),
        // В PowerPoint движения нет: запасная картинка — первый кадр нашего рендера;
        // не нарисовалась — неподвижный градиент из тех же цветов.
        Fill::Dynamic { style, stops, angle, .. } => {
            if let Some(rid) = ctx.drawn_rel(fill, w, h) {
                x.el("a:blipFill", &[("dpi", "0".into()), ("rotWithShape", "1".into())], |x| {
                    blip(x, &rid, None, opacity, None);
                    x.el("a:stretch", &[], |x| x.empty("a:fillRect", &[]));
                });
                return;
            }
            let angle = match style {
                DynamicStyle::Blur => (-angle).rem_euclid(360.0),
                _ => 90.0,
            };
            fill_xml(x, ctx, &Fill::LinearGradient { angle, stops: stops.clone() }, opacity, w, h)
        }
        Fill::LinearGradient { .. } | Fill::RadialGradient { .. } => {
            let (angle, stops) = match fill {
                Fill::LinearGradient { angle, stops } => (Some(*angle), stops),
                Fill::RadialGradient { stops } => (None, stops),
                _ => unreachable!(),
            };
            let mut stops = mk_model::resolved_gradient_stops(stops);
            if stops.is_empty() {
                stops.push(GradientStop { midpoint: None, offset: 0.0, color: Color::WHITE });
            }
            if stops.len() == 1 {
                let mut s = stops[0].clone();
                s.offset = 1.0;
                stops.push(s);
            }
            x.el("a:gradFill", &[("rotWithShape", "1".into())], |x| {
                x.el("a:gsLst", &[], |x| {
                    for s in &stops {
                        x.el("a:gs", &[("pos", to_pct(s.offset.clamp(0.0, 1.0)).to_string())], |x| color_xml(x, s.color, opacity));
                    }
                });
                match angle {
                    Some(angle) => x.empty("a:lin", &[("ang", to_angle(angle).to_string()), ("scaled", "0".into())]),
                    // Круг от центра рамки: fillToRect по 50% со всех сторон.
                    None => x.el("a:path", &[("path", "circle".into())], |x| {
                        x.empty("a:fillToRect", &[("l", "50000".into()), ("t", "50000".into()), ("r", "50000".into()), ("b", "50000".into())])
                    }),
                }
            });
        }
        Fill::Image { media, fit, scale, tint } => {
            let Some((rid, svg, size)) = ctx.image_rel(media) else {
                x.empty("a:noFill", &[]);
                return;
            };
            x.el("a:blipFill", &[("dpi", "0".into()), ("rotWithShape", "1".into())], |x| {
                blip(x, &rid, svg.as_deref(), opacity, Some((*fit, *scale, *tint)));
                match size.map(|px| image_placement(*fit, *scale, px, w, h)) {
                    // «Мозаика» — родная плитка DrawingML; масштаб в тысячных долях процента.
                    Some(ImagePlacement::Tile { .. }) | None if *fit == ImageFit::Tile => {
                        let k = to_pct(scale.unwrap_or(1.0)).to_string();
                        x.empty("a:tile", &[("tx", "0".into()), ("ty", "0".into()), ("sx", k.clone()), ("sy", k), ("flip", "none".into()), ("algn", "tl".into())]);
                    }
                    // «Исходный размер» — растяжение в прямоугольник картинки (может выходить за рамку).
                    Some(ImagePlacement::Single { x: ix, y: iy, width: iw, height: ih }) if w > 0.0 && h > 0.0 => {
                        x.el("a:stretch", &[], |x| x.empty("a:fillRect", &rect_attrs(ix / w, iy / h, (w - ix - iw) / w, (h - iy - ih) / h)));
                    }
                    _ => {
                        let (src, dst) = fit_rects(*fit, size, w, h);
                        if let Some([l, t, r, b]) = src {
                            x.empty("a:srcRect", &rect_attrs(l, t, r, b));
                        }
                        x.el("a:stretch", &[], |x| match dst {
                            Some([l, t, r, b]) => x.empty("a:fillRect", &rect_attrs(l, t, r, b)),
                            None => x.empty("a:fillRect", &[]),
                        });
                    }
                }
            });
        }
    }
}

fn rect_attrs(l: f64, t: f64, r: f64, b: f64) -> Vec<(&'static str, String)> {
    [("l", l), ("t", t), ("r", r), ("b", b)].into_iter().filter(|(_, v)| v.abs() > 1e-9).map(|(k, v)| (k, to_pct(v).to_string())).collect()
}

/// Как вписать картинку: (обрезка источника, отступы внутри рамки), доли 0..1.
pub(crate) fn fit_rects(fit: ImageFit, size: Option<(u32, u32)>, w: f64, h: f64) -> (Option<[f64; 4]>, Option<[f64; 4]>) {
    let Some((pw, ph)) = size.filter(|(a, b)| *a > 0 && *b > 0) else { return (None, None) };
    if w <= 0.0 || h <= 0.0 {
        return (None, None);
    }
    let ia = pw as f64 / ph as f64;
    let ba = w / h;
    if (ia - ba).abs() < 1e-6 {
        return (None, None);
    }
    match fit {
        ImageFit::Stretch | ImageFit::Original | ImageFit::Tile => (None, None),
        ImageFit::Cover => {
            if ia > ba {
                let cut = (1.0 - ba / ia) / 2.0;
                (Some([cut, 0.0, cut, 0.0]), None)
            } else {
                let cut = (1.0 - ia / ba) / 2.0;
                (Some([0.0, cut, 0.0, cut]), None)
            }
        }
        ImageFit::Contain => {
            if ia > ba {
                let pad = (1.0 - ba / ia) / 2.0;
                (None, Some([0.0, pad, 0.0, pad]))
            } else {
                let pad = (1.0 - ia / ba) / 2.0;
                (None, Some([pad, 0.0, pad, 0.0]))
            }
        }
    }
}

/// `fit` — как картинка-заливка вписана в рамку: пишется нашим расширением,
/// потому что по srcRect/fillRect его не всегда восстановить (одинаковые пропорции).
pub(crate) fn blip(x: &mut Xml, rid: &str, svg: Option<&str>, opacity: f64, fit: Option<(ImageFit, Option<f64>, Option<Color>)>) {
    x.el("a:blip", &[("r:embed", rid.into())], |x| {
        if opacity < 0.9999 {
            x.empty("a:alphaModFix", &[("amt", to_pct(opacity.clamp(0.0, 1.0)).to_string())]);
        }
        if svg.is_some() || fit.is_some() {
            x.el("a:extLst", &[], |x| {
                if let Some(svg) = svg {
                    x.el("a:ext", &[("uri", SVG_BLIP_URI.into())], |x| {
                        x.empty("asvg:svgBlip", &[("xmlns:asvg", NS_ASVG.into()), ("r:embed", svg.into())]);
                    });
                }
                if let Some((fit, scale, tint)) = fit {
                    x.el("a:ext", &[("uri", MK_FIT_URI.into())], |x| {
                        let mut attrs = vec![("xmlns:mk", NS_MK.to_string()), ("val", fit_name(fit).to_string())];
                        if let Some(k) = scale {
                            attrs.push(("scale", k.to_string()));
                        }
                        if let Some(c) = tint {
                            attrs.push(("tint", c.to_hex()));
                        }
                        x.empty("mk:fit", &attrs);
                    });
                }
            });
        }
    });
}

/// Толщина обводки и круглые концы — у круглых точек.
pub(crate) fn ln_attrs(u: Units, s: &Stroke) -> Vec<(&'static str, String)> {
    let mut attrs = vec![("w", u.to_emu(s.width).to_string())];
    if s.dash == DashStyle::RoundDot {
        attrs.push(("cap", "rnd".into()));
    }
    attrs
}

pub(crate) fn line_xml(x: &mut Xml, u: Units, stroke: Option<&Stroke>, opacity: f64, ends: (LineEnd, LineEnd)) {
    line_xml_with_join(x, u, stroke, opacity, ends, false);
}

pub(crate) fn line_xml_with_join(x: &mut Xml, u: Units, stroke: Option<&Stroke>, opacity: f64, ends: (LineEnd, LineEnd), round_join: bool) {
    match stroke {
        Some(s) if s.width > 0.0 => x.el("a:ln", &ln_attrs(u, s), |x| {
            solid_fill(x, s.color, opacity);
            if let Some(d) = dash_name(s.dash) {
                x.empty("a:prstDash", &[("val", d.into())]);
            }
            if round_join {
                x.empty("a:round", &[]);
            }
            for (tag, end) in [("a:headEnd", ends.0), ("a:tailEnd", ends.1)] {
                let (name, _) = line_end_name(end);
                if name != "none" {
                    x.empty(tag, &[("type", name.into())]);
                }
            }
            if let Some(brush) = brush_name(s.dash) {
                x.el("a:extLst", &[], |x| {
                    x.el("a:ext", &[("uri", MK_BRUSH_URI.into())], |x| x.empty("mk:brush", &[("xmlns:mk", NS_MK.into()), ("val", brush.into())]));
                });
            }
        }),
        _ => x.el("a:ln", &[], |x| x.empty("a:noFill", &[])),
    }
}

/// Эффекты объекта: тень и отражение (порядок элементов задан схемой: тень, потом отражение).
pub(crate) fn effects_xml(x: &mut Xml, u: Units, shadow: Option<&Shadow>, reflection: Option<&Reflection>) {
    if shadow.is_none() && reflection.is_none() {
        return;
    }
    x.el("a:effectLst", &[], |x| {
        if let Some(s) = shadow {
            let dist = s.offset_x.hypot(s.offset_y);
            let dir = s.offset_y.atan2(s.offset_x).to_degrees();
            let mut attrs = vec![
                ("blurRad", u.to_emu(s.blur.max(0.0)).to_string()),
                ("dist", u.to_emu(dist).to_string()),
                ("dir", to_angle(dir).to_string()),
                ("algn", "ctr".to_string()),
                ("rotWithShape", "0".to_string()),
            ];
            match s.kind {
                None => {}
                // Контактная — тень, сжатая к нижнему краю (как «перспективные» тени PowerPoint).
                Some(ShadowKind::Contact { perspective }) => {
                    let sy = ((perspective.clamp(0.0, 89.0).to_radians().tan() * 100_000.0).round() as i64).max(1000);
                    attrs = vec![
                        ("blurRad", u.to_emu(s.blur.max(0.0)).to_string()),
                        ("dist", u.to_emu(s.offset_y.max(0.0)).to_string()),
                        ("dir", "5400000".to_string()),
                        ("sy", sy.to_string()),
                        ("algn", "b".to_string()),
                        ("rotWithShape", "0".to_string()),
                    ];
                }
                // Искривлённая — мягкая тень вниз чуть глубже сдвига, светлее: изгиба края PPTX не знает.
                // Кадр PowerPoint (s55): при размытии 4 — жёсткая тёмная черта; по замеру Keynote у края около половины черноты.
                Some(ShadowKind::Curved { .. }) => {
                    attrs[0].1 = u.to_emu(8.0).to_string();
                    attrs[1].1 = u.to_emu(dist + 3.0).to_string();
                }
            }
            let opacity = if matches!(s.kind, Some(ShadowKind::Curved { .. })) { 0.6 } else { 1.0 };
            x.el("a:outerShdw", &attrs, |x| color_xml(x, s.color, opacity));
        }
        if let Some(r) = reflection {
            x.empty(
                "a:reflection",
                &[
                    ("blurRad", "0".into()),
                    ("stA", ((r.opacity.clamp(0.0, 1.0) * 100_000.0).round() as i64).to_string()),
                    ("endA", "0".into()),
                    ("endPos", "50000".into()),
                    ("dir", "5400000".into()),
                    ("fadeDir", "5400000".into()),
                    ("sy", "-100000".into()),
                    ("algn", "bl".into()),
                    ("rotWithShape", "0".into()),
                ],
            );
        }
    });
}

pub(crate) fn xfrm(x: &mut Xml, tag: &str, u: Units, f: &Frame) {
    xfrm_flipped(x, tag, u, f, (false, false), false);
}

/// Положение с зеркальностью; у группы дополнительно записывается система координат детей
/// (совпадает с рамкой группы: дети лежат в координатах слайда).
pub(crate) fn xfrm_flipped(x: &mut Xml, tag: &str, u: Units, f: &Frame, flips: (bool, bool), group: bool) {
    let mut attrs = Vec::new();
    let rot = to_angle(f.rotation);
    if rot != 0 {
        attrs.push(("rot", rot.to_string()));
    }
    if flips.0 {
        attrs.push(("flipH", "1".into()));
    }
    if flips.1 {
        attrs.push(("flipV", "1".into()));
    }
    let (px, py) = (u.to_emu(f.x).to_string(), u.to_emu(f.y).to_string());
    let (cx, cy) = (u.to_emu(f.width.max(0.0)).to_string(), u.to_emu(f.height.max(0.0)).to_string());
    x.el(tag, &attrs, |x| {
        x.empty("a:off", &[("x", px.clone()), ("y", py.clone())]);
        x.empty("a:ext", &[("cx", cx.clone()), ("cy", cy.clone())]);
        if group {
            x.empty("a:chOff", &[("x", px), ("y", py)]);
            x.empty("a:chExt", &[("cx", cx), ("cy", cy)]);
        }
    });
}

/// Рамка линии в PowerPoint: отрезок по середине нашей рамки, высота 0.
pub(crate) fn line_frame(f: &Frame) -> Frame {
    let (_, cy) = f.center();
    Frame { x: f.x, y: cy, width: f.width, height: 0.0, rotation: f.rotation }
}

/// Рамка кривой для PowerPoint: от хорды до выгнутой середины, с тем же поворотом.
pub(crate) fn curve_box(f: &Frame, bend: f64) -> Frame {
    let (cx, cy) = f.center();
    let (s, c) = f.rotation.to_radians().sin_cos();
    // Середина рамки сдвинута от хорды на полизгиба вверх (в осях линии).
    let (dx, dy) = (bend / 2.0 * s, -bend / 2.0 * c);
    let h = bend.abs();
    Frame { x: cx + dx - f.width / 2.0, y: cy + dy - h / 2.0, width: f.width, height: h, rotation: f.rotation }
}

/// Кривая в долях своей рамки: концы на хорде, опора — вдвое дальше середины.
fn curve_segs(bend: f64) -> Vec<Seg> {
    let (chord, control) = if bend > 0.0 { (1.0, -1.0) } else { (0.0, 2.0) };
    vec![Seg::Move(0.0, chord), Seg::Quad(0.5, control, 1.0, chord)]
}

fn prst(x: &mut Xml, name: &str, adj: &[(&str, i64)]) {
    x.el("a:prstGeom", &[("prst", name.into())], |x| {
        if adj.is_empty() {
            x.empty("a:avLst", &[]);
        } else {
            x.el("a:avLst", &[], |x| {
                for (n, v) in adj {
                    x.empty("a:gd", &[("name", (*n).into()), ("fmla", format!("val {v}"))]);
                }
            });
        }
    });
}

/// Сегмент контура в долях рамки.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Seg {
    Move(f64, f64),
    Line(f64, f64),
    Quad(f64, f64, f64, f64),
    Cubic(f64, f64, f64, f64, f64, f64),
    Close,
}

/// SVG path (0..1) → сегменты. Дуги превращаются в кривые.
pub(crate) fn parse_svg_path(d: &str) -> Option<Vec<Seg>> {
    use svgtypes::SimplePathSegment as S;
    let mut out = Vec::new();
    for seg in svgtypes::SimplifyingPathParser::from(d) {
        out.push(match seg.ok()? {
            S::MoveTo { x, y } => Seg::Move(x, y),
            S::LineTo { x, y } => Seg::Line(x, y),
            S::Quadratic { x1, y1, x, y } => Seg::Quad(x1, y1, x, y),
            S::CurveTo { x1, y1, x2, y2, x, y } => Seg::Cubic(x1, y1, x2, y2, x, y),
            S::ClosePath => Seg::Close,
        });
    }
    Some(out)
}

const PATH_UNITS: f64 = 100_000.0;

pub(crate) fn cust_geom(x: &mut Xml, segs: &[Seg]) {
    let pt = |x: &mut Xml, px: f64, py: f64| {
        x.empty("a:pt", &[("x", ((px * PATH_UNITS).round() as i64).to_string()), ("y", ((py * PATH_UNITS).round() as i64).to_string())]);
    };
    x.el("a:custGeom", &[], |x| {
        x.empty("a:avLst", &[]);
        x.empty("a:gdLst", &[]);
        x.empty("a:ahLst", &[]);
        x.empty("a:cxnLst", &[]);
        x.empty("a:rect", &[("l", "l".into()), ("t", "t".into()), ("r", "r".into()), ("b", "b".into())]);
        x.el("a:pathLst", &[], |x| {
            x.el("a:path", &[("w", (PATH_UNITS as i64).to_string()), ("h", (PATH_UNITS as i64).to_string())], |x| {
                for s in segs {
                    match *s {
                        Seg::Move(a, b) => x.el("a:moveTo", &[], |x| pt(x, a, b)),
                        Seg::Line(a, b) => x.el("a:lnTo", &[], |x| pt(x, a, b)),
                        Seg::Quad(a, b, c, d) => x.el("a:quadBezTo", &[], |x| {
                            pt(x, a, b);
                            pt(x, c, d);
                        }),
                        Seg::Cubic(a, b, c, d, e, f) => x.el("a:cubicBezTo", &[], |x| {
                            pt(x, a, b);
                            pt(x, c, d);
                            pt(x, e, f);
                        }),
                        Seg::Close => x.empty("a:close", &[]),
                    }
                }
            });
        });
    });
}

fn polygon_segs(points: &[(f64, f64)]) -> Vec<Seg> {
    let mut segs: Vec<Seg> = points.iter().enumerate().map(|(i, &(a, b))| if i == 0 { Seg::Move(a, b) } else { Seg::Line(a, b) }).collect();
    segs.push(Seg::Close);
    segs
}

/// Геометрия фигуры (prstGeom или custGeom) для рамки w×h.
pub(crate) fn geometry_xml(x: &mut Xml, g: &ShapeGeometry, w: f64, h: f64) {
    let ss = w.min(h);
    match g {
        ShapeGeometry::Rectangle => prst(x, "rect", &[]),
        ShapeGeometry::RoundedRectangle { corner_radius } => {
            let adj = if ss > 0.0 { (corner_radius / ss * 100_000.0).round().clamp(0.0, 50_000.0) as i64 } else { 0 };
            prst(x, "roundRect", &[("adj", adj)]);
        }
        ShapeGeometry::Ellipse => prst(x, "ellipse", &[]),
        ShapeGeometry::Triangle => prst(x, "triangle", &[]),
        ShapeGeometry::Diamond => prst(x, "diamond", &[]),
        ShapeGeometry::Arrow => {
            let head = (h * 0.8).min(w * 0.5);
            let adj2 = if ss > 0.0 { (head / ss * 100_000.0).round() as i64 } else { 50_000 };
            prst(x, "rightArrow", &[("adj1", 50_000), ("adj2", adj2)]);
        }
        // Обход через точку прохода — ломаная по вершинам пути (у PowerPoint нет такой заготовки).
        ShapeGeometry::Line { elbow: Some(e), .. } if e.route.len() >= 2 => {
            cust_geom(x, &e.route.iter().enumerate().map(|(i, &(a, b))| if i == 0 { Seg::Move(a, b) } else { Seg::Line(a, b) }).collect::<Vec<_>>())
        }
        ShapeGeometry::Line { elbow: Some(e), .. } => prst(x, "bentConnector3", &[("adj1", (e.middle * 100_000.0).round() as i64)]),
        ShapeGeometry::Line { bend: Some(b), .. } => cust_geom(x, &curve_segs(*b)),
        ShapeGeometry::Line { .. } => prst(x, "line", &[]),
        ShapeGeometry::Polygon { sides } => cust_geom(x, &polygon_segs(&star_points(&polygon_radii(*sides)))),
        ShapeGeometry::Star { points, inner_ratio } => cust_geom(x, &polygon_segs(&star_points(&star_radii(*points, *inner_ratio)))),
        ShapeGeometry::RightTriangle => prst(x, "rtTriangle", &[]),
        ShapeGeometry::DoubleArrow => {
            let head = (h * 0.8).min(w * 0.4);
            let adj2 = if ss > 0.0 { (head / ss * 100_000.0).round() as i64 } else { 50_000 };
            // Древко — треть высоты, как у Keynote.
            prst(x, "leftRightArrow", &[("adj1", 32_000), ("adj2", adj2)]);
        }
        // Облачко и комментарий — своим контуром (хвостики заготовок PowerPoint другие) с пометкой вида.
        ShapeGeometry::QuoteBubble | ShapeGeometry::Callout => match g.preset_outline(w, h).as_deref().and_then(parse_svg_path) {
            Some(segs) => cust_geom(x, &segs),
            None => prst(x, "rect", &[]),
        },
        ShapeGeometry::Path { d, .. } => match parse_svg_path(d) {
            Some(segs) if !segs.is_empty() => cust_geom(x, &segs),
            _ => prst(x, "rect", &[]),
        },
    }
}

/// Наша геометрия, которую custGeom не передаёт: пишется расширением в cNvPr.
fn geometry_marker(g: &ShapeGeometry, f: &Frame, offsets: [f64; 2]) -> Option<Vec<(&'static str, String)>> {
    match g {
        ShapeGeometry::Polygon { sides } => Some(vec![("type", "polygon".into()), ("sides", sides.to_string())]),
        ShapeGeometry::Star { points, inner_ratio } => Some(vec![("type", "star".into()), ("points", points.to_string()), ("innerRatio", num(*inner_ratio))]),
        ShapeGeometry::QuoteBubble => Some(vec![("type", "quoteBubble".into())]),
        ShapeGeometry::Callout => Some(vec![("type", "callout".into())]),
        ShapeGeometry::Line { bend, connector, .. } => {
            // Концы, которых в PPTX нет, — точным видом рядом с ближайшим.
            let mut heads = Vec::new();
            // Соединительная (ручка посередине) и её «Сдвиг» — в PowerPoint их нет.
            if *connector {
                heads.push(("connector", "1".to_string()));
            }
            if offsets != [0.0, 0.0] {
                heads.push(("offsets", format!("{},{}", num(offsets[0]), num(offsets[1]))));
            }
            let (start, end) = g.line_ends().unwrap_or_default();
            for (key, e) in [("startHead", start), ("endHead", end)] {
                if !line_end_name(e).1 {
                    heads.push((key, e.key().to_string()));
                }
            }
            let elbow = match g {
                ShapeGeometry::Line { elbow: Some(e), .. } if e.route.len() >= 2 => Some(e),
                _ => None,
            };
            let mut attrs = match (bend, elbow) {
                // Путь и точка прохода — в долях рамки, чтобы пережить смену единиц.
                (_, Some(e)) => {
                    let share = |v: f64, lo: f64, len: f64| if len > 1e-9 { (v - lo) / len } else { 0.0 };
                    let mut a = vec![("type", "elbow".into()), ("route", e.route.iter().map(|p| format!("{},{}", num(p.0), num(p.1))).collect::<Vec<_>>().join(" "))];
                    if let Some(v) = e.via {
                        a.push(("via", format!("{},{}", num(share(v.0, f.x, f.width)), num(share(v.1, f.y, f.height)))));
                    }
                    a
                }
                (Some(b), None) => vec![("type", "curve".into()), ("bend", num(*b))],
                (None, None) if heads.is_empty() => return None,
                (None, None) => vec![("type", "line".into())],
            };
            attrs.extend(heads);
            Some(attrs)
        }
        _ => None,
    }
}

/// `frame_shadow`: у таблицы и диаграммы (p:graphicFrame) в PPTX нет места для тени — вся тень, с цветом, только в нашей пометке.
fn c_nv_pr(x: &mut Xml, id: u32, name: &str, descr: Option<&str>, marker: Option<Vec<(&'static str, String)>>, shadow: Option<&Shadow>, frame_shadow: bool) {
    let mut attrs = vec![("id", id.to_string()), ("name", name.to_string())];
    if let Some(d) = descr.filter(|d| !d.is_empty()) {
        attrs.push(("descr", d.to_string()));
    }
    let kind = shadow.and_then(|s| s.kind);
    let mark = if frame_shadow { shadow } else { shadow.filter(|s| s.kind.is_some()) };
    if marker.is_none() && mark.is_none() {
        x.empty("p:cNvPr", &attrs);
        return;
    }
    x.el("p:cNvPr", &attrs, |x| {
        x.el("a:extLst", &[], |x| {
            if let Some(m) = marker {
                x.el("a:ext", &[("uri", MK_GEOM_URI.into())], |x| {
                    let mut attrs = vec![("xmlns:mk", NS_MK.to_string())];
                    attrs.extend(m);
                    x.empty("mk:geom", &attrs);
                });
            }
            // Вид тени Keynote: в PPTX его нет, там — обычная тень; MyKeynote читает вид отсюда.
            if let Some(s) = mark {
                x.el("a:ext", &[("uri", MK_SHADOW_URI.into())], |x| {
                    let mut attrs = vec![("xmlns:mk", NS_MK.to_string()), ("x", s.offset_x.to_string()), ("y", s.offset_y.to_string()), ("blur", s.blur.to_string()), ("color", s.color.to_hex())];
                    match kind {
                        None => attrs.push(("kind", "drop".to_string())),
                        Some(ShadowKind::Contact { perspective }) => attrs.extend([("kind", "contact".to_string()), ("perspective", perspective.to_string())]),
                        Some(ShadowKind::Curved { curve }) => attrs.extend([("kind", "curved".to_string()), ("curve", curve.to_string())]),
                    }
                    x.empty("mk:shadow", &attrs);
                });
            }
        });
    });
}

fn nv_pr(x: &mut Xml, ph: Option<(PlaceholderKind, u32)>) {
    match ph {
        None => x.empty("p:nvPr", &[]),
        Some((kind, idx)) => x.el("p:nvPr", &[], |x| {
            let mut attrs = vec![("type", ph_type(kind).to_string())];
            if kind != PlaceholderKind::Title {
                attrs.push(("idx", idx.to_string()));
            }
            x.empty("p:ph", &attrs);
        }),
    }
}

/// Видео или аудио как `p:pic` с `a:videoFile`/`a:audioFile`, `p14:media` (и `p14:trim`) и постером/значком.
#[allow(clippy::too_many_arguments)]
fn write_media_pic(
    x: &mut Xml,
    u: Units,
    obj: &SlideObject,
    id: u32,
    name: &str,
    description: &str,
    ph: Option<(PlaceholderKind, u32)>,
    is_video: bool,
    (legacy_rid, media_rid): (&str, &str),
    poster: Option<(&str, Option<&str>)>,
    (trim_start_ms, trim_end_ms): (u64, Option<u64>),
    stroke: Option<&Stroke>,
    op: f64,
) {
    x.el("p:pic", &[], |x| {
        x.el("p:nvPicPr", &[], |x| {
            c_nv_pr(x, id, name, Some(description), None, obj.shadow.as_ref(), false);
            if obj.lock_aspect {
                x.el("p:cNvPicPr", &[], |x| x.empty("a:picLocks", &[("noChangeAspect", "1".into())]));
            } else {
                x.empty("p:cNvPicPr", &[]);
            }
            x.el("p:nvPr", &[], |x| {
                if let Some((kind, idx)) = ph {
                    let mut attrs = vec![("type", ph_type(kind).to_string())];
                    if kind != PlaceholderKind::Title {
                        attrs.push(("idx", idx.to_string()));
                    }
                    x.empty("p:ph", &attrs);
                }
                x.empty(if is_video { "a:videoFile" } else { "a:audioFile" }, &[("r:link", legacy_rid.into())]);
                x.el("p:extLst", &[], |x| {
                    x.el("p:ext", &[("uri", P14_MEDIA_URI.into())], |x| {
                        let attrs = [("xmlns:p14", NS_P14.to_string()), ("r:embed", media_rid.to_string())];
                        if trim_start_ms > 0 || trim_end_ms.is_some() {
                            x.el("p14:media", &attrs, |x| {
                                let mut t = Vec::new();
                                if trim_start_ms > 0 {
                                    t.push(("st", trim_start_ms.to_string()));
                                }
                                if let Some(end) = trim_end_ms {
                                    t.push(("end", end.to_string()));
                                }
                                x.empty("p14:trim", &t);
                            });
                        } else {
                            x.empty("p14:media", &attrs);
                        }
                    });
                });
            });
        });
        x.el("p:blipFill", &[], |x| {
            if let Some((rid, svg)) = poster {
                blip(x, rid, svg, op, None);
            }
            x.el("a:stretch", &[], |x| x.empty("a:fillRect", &[]));
        });
        x.el("p:spPr", &[], |x| {
            xfrm_flipped(x, "a:xfrm", u, &obj.frame, (obj.flip_horizontal, obj.flip_vertical), false);
            prst(x, "rect", &[]);
            x.empty("a:noFill", &[]);
            line_xml(x, u, stroke, 1.0, (LineEnd::None, LineEnd::None));
            effects_xml(x, u, obj.shadow.as_ref(), obj.reflection.as_ref());
        });
    });
}

fn object_name(obj: &SlideObject, id: u32) -> String {
    obj.name.clone().unwrap_or_else(|| {
        let kind = match &obj.content {
            ObjectContent::Text(_) => "Текст",
            ObjectContent::Shape(_) => "Фигура",
            ObjectContent::Image(_) => "Картинка",
            ObjectContent::Video(_) => "Фильм",
            ObjectContent::WebVideo(_) => "Видео из интернета",
            ObjectContent::LiveVideo(_) => "Видеотрансляция",
            ObjectContent::Gallery(_) => "Галерея",
            ObjectContent::Audio(_) => "Аудио",
            ObjectContent::Table(_) => "Таблица",
            ObjectContent::Chart(_) => "Диаграмма",
            ObjectContent::Group(_) => "Группа",
        };
        format!("{kind} {id}")
    })
}

/// Записать объект. `placeholder_text` — для макетов: пустой текст заполнителя
/// не пропускать (это подсказка «Заголовок»).
pub(crate) fn write_object(x: &mut Xml, ctx: &mut PartCtx, obj: &SlideObject) {
    // Галереи в PowerPoint нет: видимый кадр идёт картинкой с подписью, пустая галерея не пишется.
    if let ObjectContent::Gallery(g) = &obj.content {
        let pixel_size = g.current_image().and_then(|i| ctx.doc.media.get(&i.media)).and_then(|e| e.info.pixel_size);
        if let Some(picture) = obj.gallery_as_picture(pixel_size) {
            write_object(x, ctx, &picture);
        }
        return;
    }
    let id = ctx.next_id();
    ctx.spids.insert(obj.id.clone(), id);
    let name = object_name(obj, id);
    let ph = match obj.placeholder {
        Some(PlaceholderKind::Media) => {
            let n = ctx.media_written;
            ctx.media_written += 1;
            ctx.placeholders.iter().filter(|(pk, _)| *pk == PlaceholderKind::Media).nth(n).copied()
        }
        // Заполнитель, которого у макета нет (заголовок на «Пустом»), — всё равно
        // заполнитель: со своей рамкой и новым idx, чтобы роль не терялась.
        k => k.and_then(|k| {
            ctx.placeholders.iter().find(|(pk, _)| *pk == k).copied().or(match k {
                PlaceholderKind::Title => Some((k, 0)),
                PlaceholderKind::Subtitle => Some((k, 91)),
                PlaceholderKind::Body => Some((k, 92)),
                _ => None,
            })
        }),
    };
    let u = ctx.u;
    let op = obj.opacity;
    match &obj.content {
        ObjectContent::Group(g) => {
            x.el("p:grpSp", &[], |x| {
                x.el("p:nvGrpSpPr", &[], |x| {
                    c_nv_pr(x, id, &name, None, None, obj.shadow.as_ref(), false);
                    if obj.lock_aspect {
                        x.el("p:cNvGrpSpPr", &[], |x| x.empty("a:grpSpLocks", &[("noChangeAspect", "1".into())]));
                    } else {
                        x.empty("p:cNvGrpSpPr", &[]);
                    }
                    x.empty("p:nvPr", &[]);
                });
                x.el("p:grpSpPr", &[], |x| {
                    xfrm_flipped(x, "a:xfrm", u, &obj.frame, (obj.flip_horizontal, obj.flip_vertical), true);
                    effects_xml(x, u, obj.shadow.as_ref(), obj.reflection.as_ref());
                });
                for member in &g.objects {
                    if op < 1.0 {
                        let mut faded = member.clone();
                        faded.opacity *= op;
                        write_object(x, ctx, &faded);
                    } else {
                        write_object(x, ctx, member);
                    }
                }
            });
        }
        ObjectContent::Text(t) => {
            x.el("p:sp", &[], |x| {
                x.el("p:nvSpPr", &[], |x| {
                    c_nv_pr(x, id, &name, None, None, obj.shadow.as_ref(), false);
                    let mut locks = Vec::new();
                    if ph.is_some() {
                        locks.push(("noGrp", "1".to_string()));
                    }
                    if obj.lock_aspect {
                        locks.push(("noChangeAspect", "1".to_string()));
                    }
                    let attrs: &[(&str, String)] = if ph.is_some() { &[] } else { &[("txBox", "1".to_string())] };
                    if locks.is_empty() {
                        x.empty("p:cNvSpPr", attrs);
                    } else {
                        x.el("p:cNvSpPr", attrs, |x| x.empty("a:spLocks", &locks));
                    }
                    nv_pr(x, ph);
                });
                x.el("p:spPr", &[], |x| {
                    xfrm_flipped(x, "a:xfrm", u, &obj.frame, (obj.flip_horizontal, obj.flip_vertical), false);
                    prst(x, "rect", &[]);
                    fill_xml(x, ctx, &t.fill, op, obj.frame.width, obj.frame.height);
                    line_xml(x, u, t.stroke.as_ref(), op, (LineEnd::None, LineEnd::None));
                    effects_xml(x, u, obj.shadow.as_ref(), obj.reflection.as_ref());
                });
                if obj.placeholder == Some(PlaceholderKind::SlideNumber) {
                    write_slide_number_body(x, ctx.theme, u, &t.text, op, ctx);
                } else {
                    write_text_body(x, "p:txBody", ctx.theme, u, &t.text, op, None, ctx);
                }
            });
        }
        ObjectContent::Shape(s) => {
            let is_line = matches!(s.geometry, ShapeGeometry::Line { .. });
            let bend = match s.geometry {
                ShapeGeometry::Line { bend: Some(b), .. } => Some(b),
                _ => None,
            };
            let elbow = match &s.geometry {
                ShapeGeometry::Line { elbow: Some(e), .. } => Some(e),
                _ => None,
            };
            let (frame, flips) = match (elbow, bend) {
                (Some(e), _) if e.route.len() >= 2 => (obj.frame, (false, false)),
                (Some(e), _) => crate::pptx::elbow::to_pptx(&obj.frame, e),
                (None, Some(b)) => (curve_box(&obj.frame, b), (obj.flip_horizontal, obj.flip_vertical)),
                (None, None) if is_line => (line_frame(&obj.frame), (obj.flip_horizontal, obj.flip_vertical)),
                (None, None) => (obj.frame, (obj.flip_horizontal, obj.flip_vertical)),
            };
            let arrows = s.geometry.line_ends().unwrap_or_default();
            // Линия без обводки в mk-render рисуется цветом текста темы.
            let stroke = s.stroke.clone().or_else(|| is_line.then(|| Stroke { color: ctx.theme.palette.text, width: 2.0, dash: DashStyle::Solid }));
            x.el(if is_line { "p:cxnSp" } else { "p:sp" }, &[], |x| {
                x.el(if is_line { "p:nvCxnSpPr" } else { "p:nvSpPr" }, &[], |x| {
                    c_nv_pr(x, id, &name, None, geometry_marker(&s.geometry, &obj.frame, s.line_offsets()), obj.shadow.as_ref(), false);
                    let lock = [("noChangeAspect", "1".to_string())];
                    match (is_line, obj.lock_aspect) {
                        (true, _) => x.el("p:cNvCxnSpPr", &[], |x| {
                            if obj.lock_aspect {
                                x.empty("a:cxnSpLocks", &lock);
                            }
                            // Номера соединённых фигур известны только после всего слайда:
                            // здесь метки, slide_xml заменит их на a:stCxn/a:endCxn.
                            if let Some(c) = &s.connection {
                                x.raw(&connection_mark("st", &c.start, &c.end));
                                x.raw(&connection_mark("end", &c.end, &c.start));
                            }
                        }),
                        (false, false) => x.empty("p:cNvSpPr", &[]),
                        (false, true) => x.el("p:cNvSpPr", &[], |x| x.empty("a:spLocks", &lock)),
                    }
                    nv_pr(x, if is_line { None } else { ph });
                });
                x.el("p:spPr", &[], |x| {
                    xfrm_flipped(x, "a:xfrm", u, &frame, flips, false);
                    geometry_xml(x, &s.geometry, frame.width, frame.height);
                    if is_line {
                        x.empty("a:noFill", &[]);
                    } else {
                        fill_xml(x, ctx, &s.fill, op, obj.frame.width, obj.frame.height);
                    }
                    line_xml_with_join(x, u, stroke.as_ref(), op, arrows, s.geometry.uses_round_stroke_join(stroke.as_ref()));
                    effects_xml(x, u, obj.shadow.as_ref(), obj.reflection.as_ref());
                });
                if !is_line {
                    match &s.text {
                        Some(t) => write_text_body(x, "p:txBody", ctx.theme, u, t, op, None, ctx),
                        // Пустой текст по центру, как у фигур PowerPoint.
                        None => {
                            let mut t = TextContent::new(TextRole::Label, "");
                            t.vertical_align = VerticalAlign::Middle;
                            t.body.paragraphs.clear();
                            write_text_body(x, "p:txBody", ctx.theme, u, &t, op, Some(TextAlign::Center), ctx);
                        }
                    }
                }
            });
        }
        ObjectContent::Image(i) => {
            let Some((rid, svg, _)) = ctx.image_rel_edited(&i.media, mk_render::ImageEdit::of(i).as_ref()) else { return };
            x.el("p:pic", &[], |x| {
                x.el("p:nvPicPr", &[], |x| {
                    c_nv_pr(x, id, &name, Some(&i.description), None, obj.shadow.as_ref(), false);
                    if obj.lock_aspect {
                        x.el("p:cNvPicPr", &[], |x| x.empty("a:picLocks", &[("noChangeAspect", "1".into())]));
                    } else {
                        x.empty("p:cNvPicPr", &[]);
                    }
                    nv_pr(x, ph);
                });
                x.el("p:blipFill", &[], |x| {
                    blip(x, &rid, svg.as_deref(), op, None);
                    if let Some(c) = i.crop {
                        x.empty("a:srcRect", &rect_attrs(c.left, c.top, c.right, c.bottom));
                    }
                    x.el("a:stretch", &[], |x| x.empty("a:fillRect", &[]));
                });
                x.el("p:spPr", &[], |x| {
                    xfrm_flipped(x, "a:xfrm", u, &obj.frame, (obj.flip_horizontal, obj.flip_vertical), false);
                    match &i.mask_shape {
                        Some(g) => geometry_xml(x, g, obj.frame.width, obj.frame.height),
                        None => prst(x, "rect", &[]),
                    }
                    x.empty("a:noFill", &[]);
                    line_xml(x, u, i.stroke.as_ref(), 1.0, (LineEnd::None, LineEnd::None));
                    effects_xml(x, u, obj.shadow.as_ref(), obj.reflection.as_ref());
                });
            });
        }
        ObjectContent::Video(v) => {
            let Some((video_rid, media_rid)) = ctx.av_rels(&v.media, true) else {
                ctx.spids.remove(&obj.id);
                return;
            };
            let poster = v.poster.as_ref().and_then(|p| ctx.image_rel(p).map(|(r, s, _)| (r, s)))
                .or_else(|| ctx.video_placeholder_rel(obj.frame.width, obj.frame.height).map(|r| (r, None)));
            let pic_name = obj.name.as_deref().or(v.file_name.as_deref()).unwrap_or(&name);
            write_media_pic(
                x, u, obj, id, pic_name, &v.description, ph, true,
                (&video_rid, &media_rid),
                poster.as_ref().map(|(r, s)| (r.as_str(), s.as_deref())),
                (v.trim_start_ms, v.trim_end_ms),
                v.stroke.as_ref(),
                op,
            );
        }
        ObjectContent::WebVideo(wv) => {
            let has_poster = wv.poster.as_ref().and_then(|p| ctx.image_rel(p)).is_some();
            let poster = wv.poster.as_ref().and_then(|p| ctx.image_rel(p).map(|(r, s, _)| (r, s)))
                .or_else(|| ctx.video_placeholder_rel(obj.frame.width, obj.frame.height).map(|r| (r, None)));
            let Some((rid, svg)) = poster else {
                ctx.spids.remove(&obj.id);
                return;
            };
            let hlink_rid = parse_web_video_url(&wv.url).ok().map(|p| ctx.rels.add_external(HYPERLINK_REL, &p.canonical_url));
            let pic_name = obj.name.as_deref().or(wv.title.as_deref()).unwrap_or(&name);
            x.el("p:pic", &[], |x| {
                x.el("p:nvPicPr", &[], |x| {
                    let mut attrs = vec![("id", id.to_string()), ("name", pic_name.to_string())];
                    if !wv.description.is_empty() {
                        attrs.push(("descr", wv.description.clone()));
                    }
                    x.el("p:cNvPr", &attrs, |x| {
                        if let Some(hl) = &hlink_rid {
                            x.empty("a:hlinkClick", &[("r:id", hl.clone())]);
                        }
                        x.el("a:extLst", &[], |x| {
                            x.el("a:ext", &[("uri", MK_WEB_VIDEO_URI.into())], |x| {
                                let mut wa = vec![
                                    ("xmlns:mk", NS_MK.to_string()),
                                    ("url", wv.url.clone()),
                                    ("hasPoster", if has_poster { "1" } else { "0" }.to_string()),
                                    ("loadOnClick", if wv.load_on_click { "1" } else { "0" }.to_string()),
                                ];
                                if let Some(t) = &wv.title {
                                    wa.push(("title", t.clone()));
                                }
                                if let Some(a) = &wv.author {
                                    wa.push(("author", a.clone()));
                                }
                                x.empty("mk:webVideo", &wa);
                            });
                            if let Some(s) = obj.shadow.as_ref().filter(|s| s.kind.is_some()) {
                                x.el("a:ext", &[("uri", MK_SHADOW_URI.into())], |x| {
                                    let mut sa = vec![
                                        ("xmlns:mk", NS_MK.to_string()),
                                        ("x", s.offset_x.to_string()),
                                        ("y", s.offset_y.to_string()),
                                        ("blur", s.blur.to_string()),
                                        ("color", s.color.to_hex()),
                                    ];
                                    match s.kind {
                                        Some(ShadowKind::Contact { perspective }) => {
                                            sa.push(("kind", "contact".to_string()));
                                            sa.push(("perspective", perspective.to_string()));
                                        }
                                        Some(ShadowKind::Curved { curve }) => {
                                            sa.push(("kind", "curved".to_string()));
                                            sa.push(("curve", curve.to_string()));
                                        }
                                        None => {}
                                    }
                                    x.empty("mk:shadow", &sa);
                                });
                            }
                        });
                    });
                    if obj.lock_aspect {
                        x.el("p:cNvPicPr", &[], |x| x.empty("a:picLocks", &[("noChangeAspect", "1".into())]));
                    } else {
                        x.empty("p:cNvPicPr", &[]);
                    }
                    nv_pr(x, ph);
                });
                x.el("p:blipFill", &[], |x| {
                    blip(x, &rid, svg.as_deref(), op, None);
                    x.el("a:stretch", &[], |x| x.empty("a:fillRect", &[]));
                });
                x.el("p:spPr", &[], |x| {
                    xfrm_flipped(x, "a:xfrm", u, &obj.frame, (obj.flip_horizontal, obj.flip_vertical), false);
                    prst(x, "rect", &[]);
                    x.empty("a:noFill", &[]);
                    line_xml(x, u, wv.stroke.as_ref(), 1.0, (LineEnd::None, LineEnd::None));
                    effects_xml(x, u, obj.shadow.as_ref(), obj.reflection.as_ref());
                });
            });
        }
        // Записана выше видимым кадром.
        ObjectContent::Gallery(_) => {}
        ObjectContent::LiveVideo(lv) => {
            let Some(rid) = ctx.video_placeholder_rel(obj.frame.width, obj.frame.height) else {
                ctx.spids.remove(&obj.id);
                return;
            };
            let pic_name = obj.name.as_deref().or(lv.source_name.as_deref()).unwrap_or(&name);
            x.el("p:pic", &[], |x| {
                x.el("p:nvPicPr", &[], |x| {
                    let mut attrs = vec![("id", id.to_string()), ("name", pic_name.to_string())];
                    if !lv.description.is_empty() {
                        attrs.push(("descr", lv.description.clone()));
                    }
                    x.empty("p:cNvPr", &attrs);
                    x.el("p:cNvPicPr", &[], |x| x.empty("a:picLocks", &[("noChangeAspect", "1".into())]));
                    x.empty("p:nvPr", &[]);
                });
                x.el("p:blipFill", &[], |x| {
                    x.empty("a:blip", &[("r:embed", rid)]);
                    x.el("a:stretch", &[], |x| x.empty("a:fillRect", &[]));
                });
                x.el("p:spPr", &[], |x| {
                    xfrm_flipped(x, "a:xfrm", u, &obj.frame, (obj.flip_horizontal, obj.flip_vertical), false);
                    prst(x, if lv.mask == LiveVideoMask::Circle { "ellipse" } else { "rect" }, &[]);
                    x.empty("a:noFill", &[]);
                    line_xml(x, u, lv.stroke.as_ref(), 1.0, (LineEnd::None, LineEnd::None));
                    effects_xml(x, u, obj.shadow.as_ref(), obj.reflection.as_ref());
                });
            });
        }
        ObjectContent::Audio(a) => {
            let Some((audio_rid, media_rid)) = ctx.av_rels(&a.media, false) else {
                ctx.spids.remove(&obj.id);
                return;
            };
            let badge = ctx.audio_badge_rel();
            let pic_name = obj.name.as_deref().or(a.file_name.as_deref()).unwrap_or(&name);
            write_media_pic(
                x, u, obj, id, pic_name, &a.description, ph, false,
                (&audio_rid, &media_rid),
                badge.as_deref().map(|r| (r, None)),
                (a.trim_start_ms, a.trim_end_ms),
                None,
                op,
            );
        }
        ObjectContent::Table(t) => {
            let mut frame = obj.frame;
            frame.width = t.columns.iter().sum();
            frame.height = t.rows.iter().map(|r| r.height).sum();
            frame.rotation = 0.0;
            x.el("p:graphicFrame", &[], |x| {
                x.el("p:nvGraphicFramePr", &[], |x| {
                    c_nv_pr(x, id, &name, None, None, obj.shadow.as_ref(), true);
                    x.el("p:cNvGraphicFramePr", &[], |x| x.empty("a:graphicFrameLocks", &[("noGrp", "1".into())]));
                    x.empty("p:nvPr", &[]);
                });
                xfrm(x, "p:xfrm", u, &frame);
                x.el("a:graphic", &[], |x| {
                    x.el("a:graphicData", &[("uri", TABLE_URI.into())], |x| write_table(x, ctx, &obj.id, t, op));
                });
            });
        }
        ObjectContent::Chart(c) => {
            let target = ctx.media.add_chart(c, &ctx.theme.palette);
            let rid = ctx.rels.add(crate::pptx::chart::CHART_REL, &target);
            x.el("p:graphicFrame", &[], |x| {
                x.el("p:nvGraphicFramePr", &[], |x| {
                    c_nv_pr(x, id, &name, None, None, obj.shadow.as_ref(), true);
                    x.el("p:cNvGraphicFramePr", &[], |x| x.empty("a:graphicFrameLocks", &[("noGrp", "1".into())]));
                    x.empty("p:nvPr", &[]);
                });
                xfrm(x, "p:xfrm", u, &Frame { rotation: 0.0, ..obj.frame });
                x.el("a:graphic", &[], |x| {
                    x.el("a:graphicData", &[("uri", crate::pptx::chart::NS_C.into())], |x| {
                        x.empty("c:chart", &[("xmlns:c", crate::pptx::chart::NS_C.into()), ("xmlns:r", crate::pptx::common::NS_R.into()), ("r:id", rid)]);
                    });
                });
            });
        }
    }
    write_labels(x, ctx, obj, id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_crops_the_long_side() {
        // Картинка 2:1 в квадрате — срезать по четверти слева и справа.
        let (src, dst) = fit_rects(ImageFit::Cover, Some((200, 100)), 100.0, 100.0);
        assert_eq!(src, Some([0.25, 0.0, 0.25, 0.0]));
        assert_eq!(dst, None);
    }

    #[test]
    fn contain_pads_inside_frame() {
        let (src, dst) = fit_rects(ImageFit::Contain, Some((200, 100)), 100.0, 100.0);
        assert_eq!(src, None);
        assert_eq!(dst, Some([0.0, 0.25, 0.0, 0.25]));
        assert_eq!(fit_rects(ImageFit::Stretch, Some((200, 100)), 100.0, 100.0), (None, None));
    }

    #[test]
    fn rounded_rect_adj_is_radius_share_of_short_side() {
        let mut x = Xml::fragment();
        geometry_xml(&mut x, &ShapeGeometry::RoundedRectangle { corner_radius: 40.0 }, 300.0, 200.0);
        assert!(x.finish().contains("fmla=\"val 20000\""));
    }

    #[test]
    fn keynote_basic_shapes_have_presets_or_outline() {
        let geo = |g: ShapeGeometry| {
            let mut x = Xml::fragment();
            geometry_xml(&mut x, &g, 121.0, 110.0);
            x.finish()
        };
        assert!(geo(ShapeGeometry::RightTriangle).contains("prst=\"rtTriangle\""));
        let s = geo(ShapeGeometry::DoubleArrow);
        assert!(s.contains("prst=\"leftRightArrow\"") && s.contains("val 32000") && s.contains("val 44000"), "{s}");
        // Хвостик за рамкой — свой контур.
        assert!(geo(ShapeGeometry::QuoteBubble).contains("custGeom"));
        assert!(geo(ShapeGeometry::Callout).contains("custGeom"));
        let f = Frame::new(0.0, 0.0, 110.0, 110.0);
        assert_eq!(geometry_marker(&ShapeGeometry::Callout, &f, [0.0, 0.0]), Some(vec![("type", "callout".to_string())]));
    }

    #[test]
    fn arrow_head_matches_renderer() {
        let mut x = Xml::fragment();
        // h=120, w=300: голова = min(96, 150) = 96 = 0.8 от короткой стороны.
        geometry_xml(&mut x, &ShapeGeometry::Arrow, 300.0, 120.0);
        let s = x.finish();
        assert!(s.contains("prst=\"rightArrow\"") && s.contains("val 80000"), "{s}");
    }

    #[test]
    fn line_frame_is_centered_segment() {
        let f = line_frame(&Frame { x: 10.0, y: 20.0, width: 100.0, height: 40.0, rotation: 15.0 });
        assert_eq!((f.x, f.y, f.width, f.height, f.rotation), (10.0, 40.0, 100.0, 0.0, 15.0));
    }

    #[test]
    fn svg_path_to_segments() {
        let segs = parse_svg_path("M0 0 L1 0 L 1 1 Z").unwrap();
        assert_eq!(segs, vec![Seg::Move(0.0, 0.0), Seg::Line(1.0, 0.0), Seg::Line(1.0, 1.0), Seg::Close]);
        let mut x = Xml::fragment();
        cust_geom(&mut x, &segs);
        assert!(x.finish().contains("<a:lnTo><a:pt x=\"100000\" y=\"0\"/></a:lnTo>"));
    }

    #[test]
    fn translucent_color_has_alpha() {
        let mut x = Xml::fragment();
        color_xml(&mut x, Color::rgba(0x4E, 0xAD, 0x5B, 128), 0.5);
        assert_eq!(x.finish(), "<a:srgbClr val=\"00B050\"><a:alpha val=\"25098\"/></a:srgbClr>");
    }

    #[test]
    fn round_join_emits_a_round_only_for_thick_closed_shapes() {
        let thick = Stroke { color: Color::rgb(139, 92, 246), width: 12.0, dash: DashStyle::Dash };
        let thin = Stroke { color: Color::rgb(208, 48, 48), width: 6.0, dash: DashStyle::Solid };
        assert!(ShapeGeometry::Rectangle.uses_round_stroke_join(Some(&thick)));
        assert!(ShapeGeometry::path("M0 0L1 0L1 1Z").uses_round_stroke_join(Some(&thick)));
        assert!(!ShapeGeometry::path("M0 0L0.5 1L1 0").uses_round_stroke_join(Some(&thick)));
        assert!(!ShapeGeometry::line(LineEnd::None, LineEnd::Arrow, None).uses_round_stroke_join(Some(&thick)));
        assert!(!ShapeGeometry::Rectangle.uses_round_stroke_join(Some(&thin)));

        let mut x = Xml::fragment();
        line_xml_with_join(&mut x, Units::export(), Some(&thick), 1.0, (LineEnd::Arrow, LineEnd::None), true);
        let round_xml = x.finish();
        let dash_at = round_xml.find("<a:prstDash").unwrap();
        let round_at = round_xml.find("<a:round/>").unwrap();
        let head_at = round_xml.find("<a:headEnd").unwrap();
        assert!(dash_at < round_at && round_at < head_at, "порядок OOXML в a:ln нарушен: {round_xml}");

        let mut x2 = Xml::fragment();
        line_xml_with_join(&mut x2, Units::export(), Some(&thick), 1.0, (LineEnd::None, LineEnd::None), false);
        assert!(!x2.finish().contains("<a:round/>"));
    }
}

/// Метка конца соединительной линии: `<!--mk-cxn:st|end:цель:другая-->`,
/// id — в шестнадцатеричном виде, чтобы любые знаки не ломали метку.
fn connection_mark(end: &str, target: &ObjectId, other: &ObjectId) -> String {
    format!("<!--mk-cxn:{end}:{}:{}-->", to_hex(&target.0), to_hex(&other.0))
}

fn to_hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(s: &str) -> ObjectId {
    let bytes: Vec<u8> = (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()).collect();
    ObjectId(String::from_utf8_lossy(&bytes).into_owned())
}

/// Метки концов соединительных линий → `a:stCxn`/`a:endCxn` с номерами фигур.
/// Точка соединения — сторона прямоугольника цели к другому объекту
/// (0 — верх, 1 — лево, 2 — низ, 3 — право). Цели нет в файле — конец свободный.
pub(crate) fn resolve_connection_marks(xml: String, slide: &Slide, spids: &HashMap<ObjectId, u32>) -> String {
    if !xml.contains("<!--mk-cxn:") {
        return xml;
    }
    let mut centers = HashMap::new();
    collect_centers(&slide.objects, &mut centers);
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml.as_str();
    while let Some(at) = rest.find("<!--mk-cxn:") {
        out.push_str(&rest[..at]);
        let tail = &rest[at + "<!--mk-cxn:".len()..];
        let Some(close) = tail.find("-->") else {
            rest = &rest[at..];
            break;
        };
        let mut parts = tail[..close].splitn(3, ':');
        let (end, target, other) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let target = from_hex(target);
        if let (Some(id), Some(a)) = (spids.get(&target), centers.get(&target)) {
            let b = centers.get(&from_hex(other)).copied().unwrap_or(*a);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let idx = if dx.abs() >= dy.abs() { if dx < 0.0 { 1 } else { 3 } } else if dy < 0.0 { 0 } else { 2 };
            let tag = if end == "st" { "a:stCxn" } else { "a:endCxn" };
            out.push_str(&format!("<{tag} id=\"{id}\" idx=\"{idx}\"/>"));
        }
        rest = &tail[close + 3..];
    }
    out.push_str(rest);
    out
}

fn collect_centers(objects: &[SlideObject], out: &mut HashMap<ObjectId, (f64, f64)>) {
    for o in objects {
        out.insert(o.id.clone(), o.frame.center());
        if let ObjectContent::Group(g) = &o.content {
            collect_centers(&g.objects, out);
        }
    }
}
