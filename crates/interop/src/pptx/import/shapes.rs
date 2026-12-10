//! Дерево фигур (p:spTree) → объекты слайда. Группы остаются группами: дети лежат
//! в координатах слайда, поворот и зеркальность группы применяются при рисовании.
//! Заполнители наследуют положение и стили.
use mk_model::*;

use super::super::common::{ph_kind, MK_GEOM_URI, MK_LABEL_URI, MK_SHADOW_URI, MK_WEB_VIDEO_URI, P14_MEDIA_URI};
use super::super::xml::El;
use super::fill::{fill_el, fill_from, reflection_from, shadow_from, stroke_from, style_fill};
use super::geometry::{custom_path, preset, Geo};
use super::table::read_table;
use super::text::{parse_list, text_content, BodyProps, ListStyle, TextCx};
use super::{Importer, Part};

/// Ссылка на заполнитель: тип и номер.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PhRef {
    pub ty: String,
    pub idx: Option<i64>,
}

impl PhRef {
    fn from_nv(nv: Option<&El>) -> Option<Self> {
        let ph = nv?.path(&["nvPr", "ph"])?;
        Some(Self { ty: ph.attr("type").unwrap_or("body").to_string(), idx: ph.attr_i64("idx") })
    }

    /// Тип, по которому заполнитель ищется в мастере.
    fn family(&self) -> &str {
        match self.ty.as_str() {
            "title" | "ctrTitle" => "title",
            "subTitle" | "body" | "obj" | "tbl" | "chart" | "clipArt" | "dgm" | "media" | "pic" => "body",
            t => t,
        }
    }
}

/// Заполнитель мастера или макета: что от него наследуют фигуры слайда.
#[derive(Clone, Debug)]
pub(crate) struct PhShape {
    pub ph: PhRef,
    pub xfrm: Option<El>,
    pub list: ListStyle,
    pub body: Option<El>,
}

/// Заполнители части (мастера или макета).
pub(crate) fn collect_placeholders(tree: &El, imp: &Importer, part: &Part) -> Vec<PhShape> {
    let scheme = imp.scheme.clone();
    let cx = TextCx { u: imp.u, scheme: &scheme, colors: &part.colors, part: &part.path };
    let mut out = Vec::new();
    for sp in tree.children.iter().filter(|c| c.name == "sp" || c.name == "pic") {
        let nv = sp.children.iter().find(|c| c.name.starts_with("nv"));
        let Some(ph) = PhRef::from_nv(nv) else { continue };
        out.push(PhShape {
            ph,
            xfrm: sp.path(&["spPr", "xfrm"]).cloned(),
            list: parse_list(sp.path(&["txBody", "lstStyle"]), &cx),
            body: sp.path(&["txBody", "bodyPr"]).cloned(),
        });
    }
    out
}

/// Цепочка наследования для фигур части.
pub(crate) struct Chain<'a> {
    pub title: &'a ListStyle,
    pub body: &'a ListStyle,
    pub other: &'a ListStyle,
    /// p:defaultTextStyle презентации — для текста вне заполнителей.
    pub default: &'a ListStyle,
    pub master: &'a [PhShape],
    pub layout: &'a [PhShape],
}

pub(crate) struct Inherited {
    pub xfrm: Option<El>,
    pub list: ListStyle,
    pub body: BodyProps,
}

impl Chain<'_> {
    pub fn inherit(&self, ph: Option<&PhRef>) -> Inherited {
        let Some(ph) = ph else {
            return Inherited { xfrm: None, list: self.default.clone(), body: BodyProps::default() };
        };
        let base = match ph.family() {
            "title" => self.title,
            "body" => self.body,
            _ => self.other,
        };
        let master = self.master.iter().find(|m| m.ph.family() == ph.family());
        let layout = ph
            .idx
            .filter(|i| *i > 0)
            .and_then(|i| self.layout.iter().find(|l| l.ph.idx == Some(i)))
            .or_else(|| self.layout.iter().find(|l| l.ph.ty == ph.ty))
            .or_else(|| self.layout.iter().find(|l| l.ph.family() == ph.family() && ph.family() != "body"));
        let mut list = base.clone();
        let mut body = BodyProps::default();
        for p in [master, layout].into_iter().flatten() {
            list = list.over(&p.list);
            if let Some(b) = &p.body {
                body.apply(b);
            }
        }
        let xfrm = layout.and_then(|l| l.xfrm.clone()).or_else(|| master.and_then(|m| m.xfrm.clone()));
        Inherited { xfrm, list, body }
    }
}

/// Прочитанный объект и его номер в части (для анимаций).
pub(crate) struct Imported {
    pub obj: SlideObject,
    pub spid: Option<i64>,
    /// Фигура — заполнитель (любого типа, в том числе дата и колонтитул).
    pub is_ph: bool,
    /// Номера фигур внутри группы: анимация члена относится ко всей группе.
    pub inner_spids: Vec<i64>,
}

/// Положение в EMU до перевода в точки.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Raw {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    rot: f64,
    flip_h: bool,
    flip_v: bool,
}

impl Raw {
    fn from_xfrm(x: &El) -> Self {
        let off = x.child("off");
        let ext = x.child("ext");
        let g = |e: Option<&El>, n: &str| e.and_then(|e| e.attr_f64(n)).unwrap_or(0.0);
        Self {
            x: g(off, "x"),
            y: g(off, "y"),
            w: g(ext, "cx"),
            h: g(ext, "cy"),
            rot: x.attr_f64("rot").unwrap_or(0.0) / 60_000.0,
            flip_h: x.attr_bool("flipH").unwrap_or(false),
            flip_v: x.attr_bool("flipV").unwrap_or(false),
        }
    }
}

/// Преобразование группы: координаты детей → координаты родителя.
#[derive(Clone, Copy, Debug)]
struct GroupXf {
    frame: Raw,
    ch_off: (f64, f64),
    ch_ext: (f64, f64),
}

impl GroupXf {
    fn from_xfrm(x: &El) -> Self {
        let frame = Raw::from_xfrm(x);
        let g = |n: &str, a: &str, d: f64| x.child(n).and_then(|e| e.attr_f64(a)).unwrap_or(d);
        Self { frame, ch_off: (g("chOff", "x", frame.x), g("chOff", "y", frame.y)), ch_ext: (g("chExt", "cx", frame.w), g("chExt", "cy", frame.h)) }
    }

    /// Только перенос и масштаб: поворот и зеркальность группы применяются при рисовании.
    fn scale_only(&self) -> Self {
        Self { frame: Raw { rot: 0.0, flip_h: false, flip_v: false, ..self.frame }, ..*self }
    }

    fn apply(&self, r: Raw) -> Raw {
        let g = self.frame;
        let sx = if self.ch_ext.0 > 0.0 { g.w / self.ch_ext.0 } else { 1.0 };
        let sy = if self.ch_ext.1 > 0.0 { g.h / self.ch_ext.1 } else { 1.0 };
        let (w, h) = (r.w * sx, r.h * sy);
        let mut cx = g.x + (r.x + r.w / 2.0 - self.ch_off.0) * sx;
        let mut cy = g.y + (r.y + r.h / 2.0 - self.ch_off.1) * sy;
        let (gcx, gcy) = (g.x + g.w / 2.0, g.y + g.h / 2.0);
        let mut out = Raw { rot: r.rot, flip_h: r.flip_h, flip_v: r.flip_v, ..Default::default() };
        if g.flip_h {
            cx = 2.0 * gcx - cx;
            out.flip_h = !out.flip_h;
            out.rot = -out.rot;
        }
        if g.flip_v {
            cy = 2.0 * gcy - cy;
            out.flip_v = !out.flip_v;
            out.rot = -out.rot;
        }
        if g.rot != 0.0 {
            let (s, c) = g.rot.to_radians().sin_cos();
            let (dx, dy) = (cx - gcx, cy - gcy);
            cx = gcx + dx * c - dy * s;
            cy = gcy + dx * s + dy * c;
            out.rot += g.rot;
        }
        out.x = cx - w / 2.0;
        out.y = cy - h / 2.0;
        out.w = w;
        out.h = h;
        out
    }
}

/// Все объекты дерева фигур по порядку.
pub(crate) fn read_tree(imp: &mut Importer, part: &Part, chain: &Chain, tree: &El) -> Vec<Imported> {
    let mut out = Vec::new();
    read_children(imp, part, chain, &tree.children, &[], &mut out);
    out
}

fn read_children(imp: &mut Importer, part: &Part, chain: &Chain, children: &[El], groups: &[GroupXf], out: &mut Vec<Imported>) {
    for c in children {
        match c.name.as_str() {
            "sp" | "cxnSp" => read_shape(imp, part, chain, c, groups, out),
            "pic" => read_picture(imp, part, chain, c, groups, out),
            "graphicFrame" => read_frame(imp, part, chain, c, groups, out),
            "grpSp" => read_group(imp, part, chain, c, groups, out),
            "AlternateContent" => {
                let pick = c.child("Fallback").or_else(|| c.child("Choice"));
                if let Some(p) = pick {
                    read_children(imp, part, chain, &p.children, groups, out);
                }
            }
            "contentPart" => imp.skip("рукописные пометки не перенесены"),
            _ => {}
        }
    }
}

/// Группа: один объект с детьми в координатах слайда. Дети читаются со сдвигом и
/// масштабом групп, но без их поворота и зеркальности.
fn read_group(imp: &mut Importer, part: &Part, chain: &Chain, grp: &El, groups: &[GroupXf], out: &mut Vec<Imported>) {
    let nv = grp.child("nvGrpSpPr");
    let c_nv_pr = nv.and_then(|n| n.child("cNvPr"));
    let xfrm = grp.path(&["grpSpPr", "xfrm"]);
    let own = xfrm.map(GroupXf::from_xfrm);
    let mut inner = groups.to_vec();
    if let Some(g) = &own {
        inner.push(g.scale_only());
    }
    let mut members = Vec::new();
    read_children(imp, part, chain, &grp.children, &inner, &mut members);
    if members.is_empty() {
        return;
    }
    let (mut frame, flips) = match xfrm {
        Some(x) => {
            let raw = to_points(imp, groups, Raw::from_xfrm(x));
            (frame_of(&raw), (raw.flip_h, raw.flip_v))
        }
        None => {
            let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for m in &members {
                let f = m.obj.frame;
                x0 = x0.min(f.x);
                y0 = y0.min(f.y);
                x1 = x1.max(f.x + f.width);
                y1 = y1.max(f.y + f.height);
            }
            (Frame::new(x0, y0, x1 - x0, y1 - y0), (false, false))
        }
    };
    frame.rotation = frame.rotation.rem_euclid(360.0);
    let inner_spids: Vec<i64> = members.iter().flat_map(|m| m.spid.into_iter().chain(m.inner_spids.iter().copied())).collect();
    let objects = members.into_iter().map(|m| m.obj).collect();
    let mut obj = SlideObject::new(frame, ObjectContent::Group(GroupObject { objects }));
    obj.name = c_nv_pr.and_then(|c| c.attr("name")).filter(|n| !n.is_empty()).map(String::from);
    obj.flip_horizontal = flips.0;
    obj.flip_vertical = flips.1;
    obj.lock_aspect = lock_aspect(nv);
    let effects = grp.path(&["grpSpPr", "effectLst"]);
    obj.shadow = keynote_shadow(c_nv_pr, shadow_from(effects, imp.u, &part.colors));
    obj.reflection = reflection_from(effects);
    out.push(Imported { obj, spid: c_nv_pr.and_then(|c| c.attr_i64("id")), is_ph: false, inner_spids });
}

/// «Сохранять пропорции»: `noChangeAspect` в замках фигуры, картинки или группы.
fn lock_aspect(nv: Option<&El>) -> bool {
    let Some(nv) = nv else { return false };
    nv.children.iter().filter(|c| c.name.starts_with("cNv") && c.name != "cNvPr").any(|c| c.children.iter().any(|l| l.attr_bool("noChangeAspect").unwrap_or(false)))
}

fn to_points(imp: &Importer, groups: &[GroupXf], raw: Raw) -> Raw {
    let mut r = raw;
    for g in groups.iter().rev() {
        r = g.apply(r);
    }
    let u = imp.u;
    let p = |v: f64| u.from_emu(v.round() as i64);
    Raw { x: p(r.x), y: p(r.y), w: p(r.w), h: p(r.h), ..r }
}

fn frame_of(r: &Raw) -> Frame {
    Frame { x: r.x, y: r.y, width: r.w.max(0.0), height: r.h.max(0.0), rotation: r.rot.rem_euclid(360.0) }
}

/// Отрезок линии по рамке PowerPoint → наша рамка (середина, длина, угол).
fn line_frame(r: &Raw) -> Frame {
    let (mut x0, mut y0, mut x1, mut y1) = (r.x, r.y, r.x + r.w, r.y + r.h);
    if r.flip_h {
        std::mem::swap(&mut x0, &mut x1);
    }
    if r.flip_v {
        std::mem::swap(&mut y0, &mut y1);
    }
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let (s, c) = r.rot.to_radians().sin_cos();
    let rot = |x: f64, y: f64| (cx + (x - cx) * c - (y - cy) * s, cy + (x - cx) * s + (y - cy) * c);
    let (a, b) = (rot(x0, y0), rot(x1, y1));
    let len = (b.0 - a.0).hypot(b.1 - a.1);
    let angle = (b.1 - a.1).atan2(b.0 - a.0).to_degrees();
    let (mx, my) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    Frame { x: mx - len / 2.0, y: my, width: len, height: 0.0, rotation: angle.rem_euclid(360.0) }
}

/// Рамка кривой из PowerPoint (от хорды до выгнутой середины) → наша линия по хорде.
fn chord_of_curve_box(b: &Frame, bend: f64) -> Frame {
    let (cx, cy) = b.center();
    let (s, c) = b.rotation.to_radians().sin_cos();
    let (mx, my) = (cx - bend / 2.0 * s, cy + bend / 2.0 * c);
    Frame { x: mx - b.width / 2.0, y: my, width: b.width, height: 0.0, rotation: b.rotation }
}

fn has_media(nv: Option<&El>) -> bool {
    let Some(nv_pr) = nv.and_then(|n| n.child("nvPr")) else { return false };
    nv_pr.children.iter().any(|c| matches!(c.name.as_str(), "videoFile" | "audioFile" | "quickTimeFile" | "wavAudioFile" | "audioCd"))
        || nv_pr
            .child("extLst")
            .and_then(|l| l.children_named("ext").find(|e| e.attr("uri") == Some(P14_MEDIA_URI)))
            .and_then(|e| e.child("media"))
            .is_some()
}

enum PicMediaKind {
    Video,
    Audio,
    Unsupported(&'static str),
}

struct PicMediaSpec<'a> {
    kind: PicMediaKind,
    rids: Vec<&'a str>,
    trim_start_ms: u64,
    trim_end_ms: Option<u64>,
}

fn pic_media_spec(nv: Option<&El>) -> Option<PicMediaSpec<'_>> {
    let nv_pr = nv?.child("nvPr")?;
    let mut kind = None;
    let mut legacy_rids: Vec<&str> = Vec::new();
    for c in &nv_pr.children {
        match c.name.as_str() {
            "videoFile" | "quickTimeFile" => {
                kind = Some(PicMediaKind::Video);
                if let Some(r) = c.attr("r:embed") {
                    legacy_rids.push(r);
                }
                if let Some(r) = c.attr("r:link") {
                    legacy_rids.push(r);
                }
                break;
            }
            "audioFile" | "wavAudioFile" => {
                kind = Some(PicMediaKind::Audio);
                if let Some(r) = c.attr("r:embed") {
                    legacy_rids.push(r);
                }
                if let Some(r) = c.attr("r:link") {
                    legacy_rids.push(r);
                }
                break;
            }
            "audioCd" => {
                kind = Some(PicMediaKind::Unsupported("аудио с CD не перенесено"));
                break;
            }
            _ => {}
        }
    }
    let p14_media = nv_pr
        .child("extLst")
        .and_then(|l| l.children_named("ext").find(|e| e.attr("uri") == Some(P14_MEDIA_URI)))
        .and_then(|e| e.child("media"));
    let mut rids: Vec<&str> = Vec::new();
    if let Some(m) = p14_media {
        if let Some(r) = m.attr("r:embed") {
            rids.push(r);
        }
        if let Some(r) = m.attr("r:link") {
            rids.push(r);
        }
    }
    rids.extend(legacy_rids);
    let (trim_start_ms, trim_end_ms) = p14_media
        .and_then(|m| m.child("trim"))
        .map(|t| {
            let st = t.attr_i64("st").map(|v| v.max(0) as u64).unwrap_or(0);
            let end = t.attr_i64("end").filter(|v| *v > 0).map(|v| v as u64);
            (st, end)
        })
        .unwrap_or((0, None));
    let kind = kind.or_else(|| p14_media.map(|_| PicMediaKind::Video))?;
    Some(PicMediaSpec { kind, rids, trim_start_ms, trim_end_ms })
}

/// Угловая линия PowerPoint: наша правка с местом поворота или готовый путь в долях рамки.
enum Bent {
    Simple(f64),
    Routed(Vec<(f64, f64)>),
}

/// Доля из `<a:gd name=".." fmla="val N"/>` (N в стотысячных).
fn adj_value(prst: &El, name: &str) -> Option<f64> {
    let gd = prst.child("avLst")?.children_named("gd").find(|g| g.attr("name") == Some(name))?;
    let v: f64 = gd.attr("fmla")?.strip_prefix("val ")?.trim().parse().ok()?;
    Some(v / 100_000.0)
}

/// Вид тени Keynote из нашей пометки `mk:shadow`: точные числа вместо приближения PPTX.
/// У таблицы и диаграммы обычной тени в PPTX нет — тогда вся тень, с цветом, берётся из пометки.
fn keynote_shadow(c_nv_pr: Option<&El>, shadow: Option<Shadow>) -> Option<Shadow> {
    let mark = c_nv_pr.and_then(|c| c.child("extLst")).and_then(|l| l.children_named("ext").find(|e| e.attr("uri") == Some(MK_SHADOW_URI))).and_then(|e| e.child("shadow"));
    let Some(m) = mark else { return shadow };
    let mut s = match shadow {
        Some(s) => s,
        None => Shadow::drop(m.attr("color").and_then(Color::parse)?, 0.0, 0.0, 0.0),
    };
    s.kind = match m.attr("kind") {
        Some("contact") => Some(ShadowKind::Contact { perspective: m.attr_f64("perspective").unwrap_or(10.0) }),
        Some("curved") => Some(ShadowKind::Curved { curve: m.attr_f64("curve").unwrap_or(0.0) }),
        _ => None,
    };
    // Цвет — из пометки: PowerPoint получает искривленную тень светлее.
    s.color = m.attr("color").and_then(Color::parse).unwrap_or(s.color);
    s.offset_x = m.attr_f64("x").unwrap_or(s.offset_x);
    s.offset_y = m.attr_f64("y").unwrap_or(s.offset_y);
    s.blur = m.attr_f64("blur").unwrap_or(s.blur);
    Some(s)
}

fn marker_el(c_nv_pr: Option<&El>) -> Option<&El> {
    c_nv_pr?.child("extLst")?.children_named("ext").find(|e| e.attr("uri") == Some(MK_GEOM_URI))?.child("geom")
}

/// Точные концы линии из нашей пометки (там, где PPTX их не передаёт).
fn marker_heads(c_nv_pr: Option<&El>) -> (Option<LineEnd>, Option<LineEnd>) {
    let Some(g) = marker_el(c_nv_pr) else { return (None, None) };
    let head = |k: &str| g.attr(k).and_then(LineEnd::from_key);
    (head("startHead"), head("endHead"))
}

/// Соединительная линия и её «Сдвиг» из нашей пометки: `(connector, [начало, конец])`.
fn marker_connector(c_nv_pr: Option<&El>) -> (bool, [f64; 2]) {
    let Some(g) = marker_el(c_nv_pr) else { return (false, [0.0, 0.0]) };
    let offsets = g
        .attr("offsets")
        .and_then(|v| v.split_once(','))
        .and_then(|(a, b)| Some([a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?]))
        .filter(|o| o.iter().all(|v| v.is_finite() && *v >= 0.0))
        .unwrap_or([0.0, 0.0]);
    (g.attr("connector") == Some("1"), offsets)
}

fn marker_geometry(c_nv_pr: Option<&El>) -> Option<ShapeGeometry> {
    let g = marker_el(c_nv_pr)?;
    match g.attr("type")? {
        "quoteBubble" => Some(ShapeGeometry::QuoteBubble),
        "callout" => Some(ShapeGeometry::Callout),
        "polygon" => Some(ShapeGeometry::Polygon { sides: g.attr_i64("sides")?.clamp(3, 64) as u32 }),
        "star" => Some(ShapeGeometry::Star { points: g.attr_i64("points")?.clamp(3, 64) as u32, inner_ratio: g.attr_f64("innerRatio")? }),
        "curve" => Some(ShapeGeometry::Line { arrow_start: false, arrow_end: false, bend: Some(g.attr_f64("bend")?).filter(|b| b.is_finite() && *b != 0.0), start_head: None, end_head: None, elbow: None, connector: false, offsets: [0.0, 0.0] }),
        // Обход через точку прохода: вершины и точка — в долях рамки (точку в слайд ставит read_shape).
        "elbow" => {
            let pair = |s: &str| -> Option<(f64, f64)> {
                let (a, b) = s.split_once(',')?;
                Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
            };
            let route: Vec<(f64, f64)> = g.attr("route")?.split_whitespace().map(pair).collect::<Option<_>>()?;
            let (s, e) = (*route.first()?, *route.last()?);
            if route.len() < 2 {
                return None;
            }
            let mut elbow = Elbow::new(s.0 > e.0, s.1 > e.1, (route[1].0 - s.0).abs() < 1e-9, 0.5).with_via(g.attr("via").and_then(pair));
            elbow.route = route;
            Some(ShapeGeometry::line(LineEnd::None, LineEnd::None, None).with_elbow(Some(elbow)))
        }
        _ => None,
    }
}

fn role_for(ph: Option<&PhRef>, text_box: bool) -> TextRole {
    match ph.map(|p| p.ty.as_str()) {
        Some("title" | "ctrTitle") => TextRole::Title,
        Some("subTitle") => TextRole::Subtitle,
        Some(_) => TextRole::Body,
        None if text_box => TextRole::TextBox,
        None => TextRole::Label,
    }
}

fn read_shape(imp: &mut Importer, part: &Part, chain: &Chain, sp: &El, groups: &[GroupXf], out: &mut Vec<Imported>) {
    let nv = sp.children.iter().find(|c| c.name == "nvSpPr" || c.name == "nvCxnSpPr");
    let c_nv_pr = nv.and_then(|n| n.child("cNvPr"));
    if has_media(nv) {
        imp.skip("видео или звук не перенесены");
        return;
    }
    let ph = PhRef::from_nv(nv);
    let inherit = chain.inherit(ph.as_ref());
    let sp_pr = sp.child("spPr");
    let Some(xfrm) = sp_pr.and_then(|s| s.child("xfrm")).or(inherit.xfrm.as_ref()) else { return };
    let raw = to_points(imp, groups, Raw::from_xfrm(xfrm));
    let style = sp.child("style");
    let colors = &part.colors;

    // Геометрия
    let mut geo = Geo { geometry: ShapeGeometry::Rectangle, extra_rotation: 0.0, swap: false, is_line: false };
    if let Some(g) = marker_geometry(c_nv_pr) {
        geo.is_line = matches!(g, ShapeGeometry::Line { .. });
        geo.geometry = g;
    } else if let Some(p) = sp_pr.and_then(|s| s.child("prstGeom")) {
        match preset(p, raw.w, raw.h, false, false) {
            Some(g) => geo = g,
            None => imp.skip(&format!("фигура «{}» заменена прямоугольником", p.attr("prst").unwrap_or("?"))),
        }
    } else if let Some(c) = sp_pr.and_then(|s| s.child("custGeom")) {
        match custom_path(c, raw.w, raw.h, false, false) {
            Some(d) => geo.geometry = ShapeGeometry::path(d),
            None => imp.skip("фигура со сложным контуром заменена прямоугольником"),
        }
    }

    // Заливка, линия, тень
    let fill = match sp_pr.and_then(fill_el) {
        Some(f) => fill_from(f, imp, part, colors).unwrap_or(Fill::None),
        None => style.and_then(|s| s.child("fillRef")).and_then(|r| style_fill(r, imp, part, colors)).unwrap_or(Fill::None),
    };
    let style_ln = style.and_then(|s| s.child("lnRef")).and_then(|r| {
        let idx = r.attr_i64("idx")?;
        let el = imp.scheme.line_styles.get((idx - 1).max(0) as usize).filter(|_| idx >= 1)?.clone();
        Some((el, colors.with_ph(super::color::first_srgb(r, colors))))
    });
    let (stroke, head, tail) = stroke_from(sp_pr.and_then(|s| s.child("ln")), style_ln, imp.u, colors);
    let effects = sp_pr.and_then(|s| s.child("effectLst"));
    let shadow = keynote_shadow(c_nv_pr, shadow_from(effects, imp.u, colors));
    let reflection = reflection_from(effects);
    let font_color = style.and_then(|s| s.child("fontRef")).and_then(|r| super::color::first_color(r, colors));

    // Текст
    // Прямоугольник без заливки и линии с текстом Keynote открывает как текстовый блок.
    let plain_text = imp.foreign
        && ph.is_none()
        && !geo.is_line
        && geo.geometry == ShapeGeometry::Rectangle
        && fill == Fill::None
        && stroke.is_none()
        && sp.child("txBody").is_some_and(has_text);
    let text_box = plain_text || nv.and_then(|n| n.child("cNvSpPr")).and_then(|c| c.attr_bool("txBox")).unwrap_or(false);
    let role = role_for(ph.as_ref(), text_box);
    let mut base = inherit.list.clone();
    if let (None, Some(c)) = (&ph, font_color) {
        // Цвет из стиля фигуры (fontRef) перекрывает текст по умолчанию презентации.
        for level in &mut base.0 {
            level.run.color = Some(c);
        }
    }
    let text = sp.child("txBody").map(|tx| {
        let scheme = imp.scheme.clone();
        let cx = TextCx { u: imp.u, scheme: &scheme, colors, part: &part.path };
        text_content(tx, &base, inherit.body.clone(), role, font_color, &cx)
    });
    if text.as_ref().is_some_and(|(_, warp)| *warp) {
        imp.skip("эффект фигурного текста (WordArt) не перенесён");
    }
    let text = text.map(|(mut t, _)| {
        imp.resolve_bullet_blips(&mut t);
        t
    });

    let kind = ph.as_ref().and_then(|p| ph_kind(&p.ty));
    let is_text = !geo.is_line && geo.geometry == ShapeGeometry::Rectangle && (text_box || kind.is_some_and(|k| !matches!(k, PlaceholderKind::Media | PlaceholderKind::LiveVideo)));
    // Угловые соединительные линии PowerPoint. bentConnector2/3 с поворотом на четверть оборота
    // и изломом внутри рамки — наша правка «Углом»; остальное (4 и 5 отрезков, косой поворот,
    // излом вне рамки) — ломаная по настоящему пути.
    let bent = sp_pr.and_then(|s| s.child("prstGeom")).filter(|_| geo.is_line && matches!(geo.geometry, ShapeGeometry::Line { bend: None, .. })).and_then(|p| {
        let prst = p.attr("prst")?;
        let adj = [adj_value(p, "adj1"), adj_value(p, "adj2"), adj_value(p, "adj3")];
        let points = crate::pptx::elbow::bent_points(prst, adj)?;
        let r = frame_of(&raw).rotation.rem_euclid(90.0);
        let quarter = r < 1e-6 || 90.0 - r < 1e-6;
        let middle = match prst {
            "bentConnector2" => Some(1.0),
            "bentConnector3" => Some(adj[0].unwrap_or(0.5)).filter(|m| (0.0..=1.0).contains(m)),
            _ => None,
        };
        Some(match middle.filter(|_| quarter) {
            Some(m) => Bent::Simple(m),
            None => Bent::Routed(points),
        })
    });
    let mut elbow = None;
    let mut frame = match geo.geometry {
        ShapeGeometry::Line { elbow: Some(ref e), .. } => {
            let f = frame_of(&raw);
            let mut e = e.clone();
            e.via = e.via.map(|(u, v)| (f.x + u * f.width, f.y + v * f.height));
            elbow = Some(e);
            f
        }
        _ if bent.is_some() => {
            let (f, e) = match bent.as_ref().unwrap() {
                Bent::Simple(m) => crate::pptx::elbow::from_pptx(&frame_of(&raw), raw.flip_h, raw.flip_v, *m),
                Bent::Routed(points) => crate::pptx::elbow::routed_from_pptx(&frame_of(&raw), raw.flip_h, raw.flip_v, points),
            };
            elbow = Some(e);
            f
        }
        ShapeGeometry::Line { bend: Some(b), .. } => chord_of_curve_box(&frame_of(&raw), b),
        _ if geo.is_line => line_frame(&raw),
        _ => frame_of(&raw),
    };
    if geo.swap {
        let (cx, cy) = frame.center();
        frame = Frame { x: cx - frame.height / 2.0, y: cy - frame.width / 2.0, width: frame.height, height: frame.width, rotation: frame.rotation };
    }
    frame.rotation = (frame.rotation + geo.extra_rotation).rem_euclid(360.0);

    let content = if is_text {
        let text = text.unwrap_or_else(|| TextContent { role, ..TextContent::new(role, "") });
        ObjectContent::Text(TextObject { text, fill, stroke })
    } else {
        let geometry = match geo.geometry {
            ShapeGeometry::Line { bend, .. } => {
                let (exact_head, exact_tail) = marker_heads(c_nv_pr);
                let mut g = ShapeGeometry::line(exact_head.unwrap_or(head), exact_tail.unwrap_or(tail), bend).with_elbow(elbow);
                // «Сдвиг» лежит в линии, пока connect_line не перенесёт его в соединение.
                if let ShapeGeometry::Line { connector, offsets, .. } = &mut g {
                    (*connector, *offsets) = marker_connector(c_nv_pr);
                }
                g
            }
            // У открытого контура концы — те же headEnd/tailEnd.
            mut g @ ShapeGeometry::Path { .. } => {
                g.set_line_ends(head, tail);
                g
            }
            g => g,
        };
        let text = text.filter(|t| !t.body.is_empty() && !geo.is_line);
        ObjectContent::Shape(ShapeObject { geometry, fill: if geo.is_line { Fill::None } else { fill }, stroke, text, connection: None })
    };
    let mut obj = SlideObject::new(frame, content);
    if geo.is_line {
        let site = |tag: &str| nv.and_then(|n| n.child("cNvCxnSpPr")).and_then(|c| c.child(tag)).and_then(|c| c.attr_i64("id"));
        if let (Some(start), Some(end)) = (site("stCxn"), site("endCxn")) {
            imp.connections.push((obj.id.clone(), start, end));
        }
    }
    obj.name = c_nv_pr.and_then(|c| c.attr("name")).filter(|n| !n.is_empty()).map(String::from);
    obj.shadow = shadow;
    obj.reflection = reflection;
    obj.lock_aspect = lock_aspect(nv);
    if !geo.is_line {
        // Для фигур, повёрнутых на четверть оборота, оси PowerPoint и наши меняются местами.
        let (fh, fv) = (raw.flip_h, raw.flip_v);
        (obj.flip_horizontal, obj.flip_vertical) = if geo.swap { (fv, fh) } else { (fh, fv) };
    }
    // Пустой заполнитель-картинка — фигура, а не текст: роль тоже сохраняется.
    obj.placeholder = kind.filter(|k| is_text || matches!(k, PlaceholderKind::Media | PlaceholderKind::LiveVideo));
    if let Some(obj) = attach_label(c_nv_pr, obj, out) {
        out.push(Imported { obj, spid: c_nv_pr.and_then(|c| c.attr_i64("id")), is_ph: ph.is_some(), inner_spids: Vec::new() });
    }
}

/// Текстовый блок с нашей меткой «Заголовок»/«Подпись» снова становится полем
/// своего объекта (он записан сразу после него). Без метки или без владельца —
/// остаётся обычным текстом: `Some(obj)`.
fn attach_label(c_nv_pr: Option<&El>, obj: SlideObject, out: &mut [Imported]) -> Option<SlideObject> {
    let Some(mark) = c_nv_pr.and_then(|c| c.child("extLst")).and_then(|l| l.children_named("ext").find(|e| e.attr("uri") == Some(MK_LABEL_URI))).and_then(|e| e.child("label")) else {
        return Some(obj);
    };
    let (Some(of), ObjectContent::Text(t)) = (mark.attr_i64("of"), &obj.content) else { return Some(obj) };
    let Some(owner) = out.iter_mut().rev().find(|m| m.spid == Some(of)) else { return Some(obj) };
    let mut text = t.text.clone();
    text.role = TextRole::Caption;
    text.vertical_align = VerticalAlign::default();
    match mark.attr("kind") {
        Some("title") => {
            let position = if mark.attr("position") == Some("bottom") { TitlePosition::Bottom } else { TitlePosition::Top };
            owner.obj.title = Some(ObjectTitle { text, position });
        }
        Some("caption") => owner.obj.caption = Some(text),
        _ => return Some(obj),
    }
    None
}

fn read_picture(imp: &mut Importer, part: &Part, chain: &Chain, pic: &El, groups: &[GroupXf], out: &mut Vec<Imported>) {
    let nv = pic.child("nvPicPr");
    let c_nv_pr = nv.and_then(|n| n.child("cNvPr"));
    if let Some(spec) = pic_media_spec(nv) {
        read_media_picture(imp, part, chain, pic, nv, c_nv_pr, spec, groups, out);
        return;
    }
    let ph = PhRef::from_nv(nv);
    let inherit = chain.inherit(ph.as_ref());
    let sp_pr = pic.child("spPr");
    let Some(xfrm) = sp_pr.and_then(|s| s.child("xfrm")).or(inherit.xfrm.as_ref()) else { return };
    let raw = to_points(imp, groups, Raw::from_xfrm(xfrm));
    let Some(blip_fill) = pic.child("blipFill") else { return };
    let Some(blip) = blip_fill.child("blip") else { return };
    let Some(media) = imp.blip_media(blip, part) else { return };
    let crop = blip_fill.child("srcRect").and_then(|r| {
        // Отрицательные доли — пустые поля (картинка меньше рамки): сохраняем, как пишет экспорт.
        let v = |k: &str| r.attr_f64(k).unwrap_or(0.0) / 100_000.0;
        let c = Crop { left: v("l"), top: v("t"), right: v("r"), bottom: v("b") };
        let sane = c.left + c.right < 1.0 && c.top + c.bottom < 1.0 && c.left + c.right > -1.0 && c.top + c.bottom > -1.0;
        ([c.left, c.top, c.right, c.bottom].iter().any(|v| v.abs() > 1e-9) && sane).then_some(c)
    });
    let opacity = blip.child("alphaModFix").and_then(|a| a.attr_f64("amt")).map(|v| (v / 100_000.0).clamp(0.0, 1.0)).unwrap_or(1.0);
    let colors = &part.colors;
    let (stroke, _, _) = stroke_from(sp_pr.and_then(|s| s.child("ln")), None, imp.u, colors);
    let effects = sp_pr.and_then(|s| s.child("effectLst"));
    let shadow = keynote_shadow(c_nv_pr, shadow_from(effects, imp.u, colors));
    // Фигура картинки — «Маска с фигурой»; прямоугольник — обычная маска.
    let mask_shape = sp_pr
        .and_then(|s| {
            if let Some(p) = s.child("prstGeom") {
                preset(p, raw.w, raw.h, false, false).filter(|g| !g.is_line && !g.swap && g.extra_rotation == 0.0).map(|g| g.geometry)
            } else {
                s.child("custGeom").and_then(|c| custom_path(c, raw.w, raw.h, false, false)).map(ShapeGeometry::path)
            }
        })
        .filter(|g| *g != ShapeGeometry::Rectangle);
    let description = c_nv_pr.and_then(|c| c.attr("descr")).unwrap_or("").to_string();
    let web_video = c_nv_pr
        .and_then(|c| c.child("extLst"))
        .and_then(|el| el.children_named("ext").find(|e| e.attr("uri") == Some(MK_WEB_VIDEO_URI)))
        .and_then(|ext| ext.child("webVideo"))
        .and_then(|wv| {
            let parsed = parse_web_video_url(wv.attr("url")?).ok()?;
            let mut obj = WebVideoObject::from_parsed(parsed);
            obj.title = wv.attr("title").and_then(clamp_web_video_meta);
            obj.author = wv.attr("author").and_then(clamp_web_video_meta);
            obj.load_on_click = wv.attr("loadOnClick") != Some("0");
            obj.poster = (wv.attr("hasPoster") != Some("0")).then_some(media.clone());
            obj.stroke = stroke.clone();
            obj.description = description.clone();
            Some(obj)
        });
    let content = match web_video {
        Some(wv) => ObjectContent::WebVideo(wv),
        None => ObjectContent::Image(ImageObject { crop, mask_shape, stroke, description, ..ImageObject::new(media) }),
    };
    let mut obj = SlideObject::new(frame_of(&raw), content);
    obj.name = c_nv_pr.and_then(|c| c.attr("name")).filter(|n| !n.is_empty()).map(String::from);
    obj.opacity = opacity;
    obj.shadow = shadow;
    obj.reflection = reflection_from(effects);
    obj.lock_aspect = lock_aspect(nv);
    obj.flip_horizontal = raw.flip_h;
    obj.flip_vertical = raw.flip_v;
    obj.placeholder = ph.as_ref().and_then(|p| ph_kind(&p.ty)).filter(|k| *k == PlaceholderKind::Media);
    out.push(Imported { obj, spid: c_nv_pr.and_then(|c| c.attr_i64("id")), is_ph: ph.is_some(), inner_spids: Vec::new() });
}

#[allow(clippy::too_many_arguments)]
fn read_media_picture(
    imp: &mut Importer,
    part: &Part,
    chain: &Chain,
    pic: &El,
    nv: Option<&El>,
    c_nv_pr: Option<&El>,
    spec: PicMediaSpec<'_>,
    groups: &[GroupXf],
    out: &mut Vec<Imported>,
) {
    let is_video = match spec.kind {
        PicMediaKind::Video => true,
        PicMediaKind::Audio => false,
        PicMediaKind::Unsupported(msg) => {
            imp.skip(msg);
            return;
        }
    };
    let mut embedded_target: Option<String> = None;
    let mut saw_external = false;
    for rid in &spec.rids {
        let Some(rel) = part.rels.get(*rid) else { continue };
        if rel.external {
            saw_external = true;
            continue;
        }
        embedded_target = Some(rel.target.clone());
        break;
    }
    let Some(target) = embedded_target else {
        if saw_external {
            imp.skip(if is_video { "видео по внешней ссылке не перенесено" } else { "аудио по внешней ссылке не перенесено" });
        } else {
            imp.skip(if is_video { "файл видео не найден в презентации" } else { "файл аудио не найден в презентации" });
        }
        return;
    };
    let Some((media_id, duration_ms)) = imp.av_media_at(&target, is_video) else { return };

    let ph = PhRef::from_nv(nv);
    let inherit = chain.inherit(ph.as_ref());
    let sp_pr = pic.child("spPr");
    let Some(xfrm) = sp_pr.and_then(|s| s.child("xfrm")).or(inherit.xfrm.as_ref()) else { return };
    let raw = to_points(imp, groups, Raw::from_xfrm(xfrm));

    let blip = pic.child("blipFill").and_then(|bf| bf.child("blip"));
    let opacity = blip
        .and_then(|b| b.child("alphaModFix"))
        .and_then(|a| a.attr_f64("amt"))
        .map(|v| (v / 100_000.0).clamp(0.0, 1.0))
        .unwrap_or(1.0);
    let colors = &part.colors;
    let (stroke, _, _) = stroke_from(sp_pr.and_then(|s| s.child("ln")), None, imp.u, colors);
    let effects = sp_pr.and_then(|s| s.child("effectLst"));
    let shadow = keynote_shadow(c_nv_pr, shadow_from(effects, imp.u, colors));
    let reflection = reflection_from(effects);
    let name = c_nv_pr.and_then(|c| c.attr("name")).filter(|n| !n.is_empty()).map(String::from);
    let description = c_nv_pr.and_then(|c| c.attr("descr")).unwrap_or("").to_string();
    let file_name = name
        .as_deref()
        .filter(|n| n.contains('.'))
        .map(String::from)
        .or_else(|| target.rsplit('/').next().filter(|s| !s.is_empty()).map(String::from));

    let content = if is_video {
        let poster = blip.and_then(|b| imp.blip_media(b, part));
        let mut video = VideoObject::new(media_id);
        video.poster = poster;
        video.duration_ms = duration_ms;
        video.trim_start_ms = spec.trim_start_ms;
        video.trim_end_ms = spec.trim_end_ms;
        video.stroke = stroke;
        video.file_name = file_name;
        video.description = description;
        ObjectContent::Video(video)
    } else {
        let mut audio = AudioObject::new(media_id);
        audio.duration_ms = duration_ms;
        audio.trim_start_ms = spec.trim_start_ms;
        audio.trim_end_ms = spec.trim_end_ms;
        audio.file_name = file_name;
        audio.description = description;
        ObjectContent::Audio(audio)
    };
    // Значок аудио в Keynote 14 не масштабируется (на вкладке «Расстановка» нет поля размера)
    // и при импорте PPTX всегда приводится к фиксированному размеру (~6,6% ширины слайда:
    // 127 пт на 1920 пт) — проверено на Keynote 14 с PPTX, где задан размер 300×300 пт.
    let mut frame = frame_of(&raw);
    if !is_video {
        let side = (imp.slide_width * 0.066).round().max(36.0);
        let (cx, cy) = frame.center();
        frame = Frame::new(cx - side / 2.0, cy - side / 2.0, side, side);
    }
    let mut obj = SlideObject::new(frame, content);
    obj.name = name;
    obj.opacity = opacity;
    obj.shadow = shadow;
    obj.reflection = reflection;
    obj.lock_aspect = lock_aspect(nv);
    obj.flip_horizontal = raw.flip_h;
    obj.flip_vertical = raw.flip_v;
    obj.placeholder = ph.as_ref().and_then(|p| ph_kind(&p.ty)).filter(|k| matches!(k, PlaceholderKind::Media | PlaceholderKind::LiveVideo));
    out.push(Imported { obj, spid: c_nv_pr.and_then(|c| c.attr_i64("id")), is_ph: ph.is_some(), inner_spids: Vec::new() });
}

fn read_frame(imp: &mut Importer, part: &Part, chain: &Chain, gf: &El, groups: &[GroupXf], out: &mut Vec<Imported>) {
    let c_nv_pr = gf.path(&["nvGraphicFramePr", "cNvPr"]);
    let Some(data) = gf.path(&["graphic", "graphicData"]) else { return };
    let uri = data.attr("uri").unwrap_or("");
    if uri.ends_with("/table") {
        let Some(tbl) = data.child("tbl") else { return };
        let Some(xfrm) = gf.child("xfrm") else { return };
        let raw = to_points(imp, groups, Raw::from_xfrm(xfrm));
        let table = read_table(imp, part, chain.default, tbl);
        let mut obj = SlideObject::new(Frame { rotation: 0.0, ..frame_of(&raw) }, ObjectContent::Table(table));
        obj.name = c_nv_pr.and_then(|c| c.attr("name")).filter(|n| !n.is_empty()).map(String::from);
        obj.shadow = keynote_shadow(c_nv_pr, None);
        out.push(Imported { obj, spid: c_nv_pr.and_then(|c| c.attr_i64("id")), is_ph: false, inner_spids: Vec::new() });
    } else if uri.contains("/chart") {
        let chart = data.child("chart").and_then(|c| c.attr("r:id")).and_then(|rid| part.rels.get(rid)).and_then(|rel| imp.part_xml(&rel.target)).and_then(|root| crate::pptx::chart::read_chart(&root));
        let (Some(chart), Some(xfrm)) = (chart, gf.child("xfrm")) else {
            imp.skip("диаграмма не перенесена");
            return;
        };
        let raw = to_points(imp, groups, Raw::from_xfrm(xfrm));
        let mut obj = SlideObject::new(Frame { rotation: 0.0, ..frame_of(&raw) }, ObjectContent::Chart(chart));
        obj.name = c_nv_pr.and_then(|c| c.attr("name")).filter(|n| !n.is_empty()).map(String::from);
        obj.shadow = keynote_shadow(c_nv_pr, None);
        out.push(Imported { obj, spid: c_nv_pr.and_then(|c| c.attr_i64("id")), is_ph: false, inner_spids: Vec::new() });
    } else if uri.contains("/diagram") {
        imp.skip("рисунок SmartArt не перенесён");
    } else if uri.contains("/ole") {
        imp.skip("встроенный объект не перенесён");
    } else {
        imp.skip("неизвестный объект не перенесён");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_scales_children() {
        // Группа 0..100 в детских координатах растянута на 1000..1200.
        let g = GroupXf { frame: Raw { x: 1000.0, y: 0.0, w: 200.0, h: 200.0, ..Default::default() }, ch_off: (0.0, 0.0), ch_ext: (100.0, 100.0) };
        let r = g.apply(Raw { x: 50.0, y: 0.0, w: 50.0, h: 50.0, ..Default::default() });
        assert_eq!((r.x, r.y, r.w, r.h), (1100.0, 0.0, 100.0, 100.0));
    }

    #[test]
    fn rotated_group_moves_children_around_its_center() {
        let g = GroupXf { frame: Raw { x: 0.0, y: 0.0, w: 200.0, h: 200.0, rot: 90.0, ..Default::default() }, ch_off: (0.0, 0.0), ch_ext: (200.0, 200.0) };
        let r = g.apply(Raw { x: 0.0, y: 0.0, w: 20.0, h: 20.0, ..Default::default() });
        // Левый верхний угол уходит в правый верхний.
        assert!((r.x - 180.0).abs() < 1e-9 && r.y.abs() < 1e-9, "{r:?}");
        assert_eq!(r.rot, 90.0);
    }

    #[test]
    fn flipped_line_keeps_direction() {
        let f = line_frame(&Raw { x: 0.0, y: 0.0, w: 100.0, h: 100.0, flip_v: true, ..Default::default() });
        // Из левого нижнего угла в правый верхний: угол −45°.
        assert!((f.rotation - 315.0).abs() < 1e-9, "{f:?}");
        assert!((f.width - 100.0 * 2f64.sqrt()).abs() < 1e-9);
    }
}

/// Соединить линию `line` (на любом уровне групп) с двумя объектами.
pub(crate) fn connect_line(objects: &mut [SlideObject], line: &ObjectId, connection: LineConnection) {
    for o in objects.iter_mut() {
        if o.id == *line {
            if let ObjectContent::Shape(s) = &mut o.content {
                let mut connection = connection;
                if let ShapeGeometry::Line { offsets, .. } = &mut s.geometry {
                    (connection.start_offset, connection.end_offset) = (offsets[0], offsets[1]);
                    *offsets = [0.0, 0.0];
                }
                s.connection = Some(connection);
            }
            return;
        }
        if let ObjectContent::Group(g) = &mut o.content {
            connect_line(&mut g.objects, line, connection.clone());
        }
    }
}

/// Видимый текст в `txBody`: хоть один непустой `a:t`.
fn has_text(el: &El) -> bool {
    (el.name == "t" && !el.text.trim().is_empty()) || el.children.iter().any(has_text)
}

/// Текстовые блоки чужого PPTX (`txBox`), как их открывает Keynote 14.5: рамка облегает текст
/// по высоте и дальше растёт с ним; на месте остаётся край по вертикальной выключке, с учётом поворота.
/// Блок без переноса строк (`wrap="none"`) сужается по тексту от края по выключке абзаца.
/// «Уменьшать текст» (`normAutofit`) рамку не трогает. Рамка группы снова охватывает своих.
/// Возвращает, поменялась ли хоть одна рамка.
pub(super) fn fit_text_boxes(objects: &mut [SlideObject], theme: &Theme, slide_width: f64) -> bool {
    let mut changed = false;
    for o in objects {
        match &mut o.content {
            ObjectContent::Group(g) => {
                if fit_text_boxes(&mut g.objects, theme, slide_width) {
                    changed = true;
                    if o.frame.rotation == 0.0 {
                        o.frame = members_bounds(&g.objects, o.frame);
                    }
                }
            }
            ObjectContent::Text(t) if t.text.role == TextRole::TextBox && t.text.autofit != AutoFit::ShrinkText => {
                let before = o.frame;
                let text = &mut t.text;
                text.autofit = AutoFit::GrowHeight;
                let fonts = mk_render::FontLibrary::shared();
                if text.auto_width == Some(true) {
                    let pad = text.insets.left + text.insets.right;
                    let align = text.body.paragraphs.first().and_then(|p| p.style.align).or(text.paragraph_style.align);
                    let (anchor, room) = match align {
                        Some(TextAlign::Center) => {
                            let a = o.frame.x + o.frame.width / 2.0;
                            (a, 2.0 * a.min(slide_width - a))
                        }
                        Some(TextAlign::Right) => (o.frame.x + o.frame.width, o.frame.x + o.frame.width),
                        _ => (o.frame.x, slide_width - o.frame.x),
                    };
                    let room = room.max(pad + 1.0);
                    let width = mk_render::measure_text_box_size(theme, text, room, fonts).width.clamp(pad + 1.0, room);
                    o.frame.x = match align {
                        Some(TextAlign::Center) => anchor - width / 2.0,
                        Some(TextAlign::Right) => anchor - width,
                        _ => anchor,
                    };
                    o.frame.width = width;
                }
                let inner = (o.frame.width - text.insets.left - text.insets.right).max(1.0);
                let height = mk_render::measure_text(theme, text, inner, fonts).height + text.insets.top + text.insets.bottom;
                let grow = height - o.frame.height;
                // Сдвиг середины вдоль своей вертикали: верх на месте — вниз на половину, низ на месте — вверх.
                let along = match text.vertical_align {
                    VerticalAlign::Middle => 0.0,
                    VerticalAlign::Bottom => -grow / 2.0,
                    _ => grow / 2.0,
                };
                let (sin, cos) = o.frame.rotation.to_radians().sin_cos();
                let (cx, cy) = (o.frame.x + o.frame.width / 2.0 - along * sin, o.frame.y + o.frame.height / 2.0 + along * cos);
                o.frame.height = height;
                o.frame.x = cx - o.frame.width / 2.0;
                o.frame.y = cy - height / 2.0;
                changed |= o.frame != before;
            }
            _ => {}
        }
    }
    changed
}

/// Прямоугольник, охватывающий рамки членов группы (без поворота); пустая группа — как была.
fn members_bounds(members: &[SlideObject], fallback: Frame) -> Frame {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for f in members.iter().map(|m| &m.frame) {
        x0 = x0.min(f.x);
        y0 = y0.min(f.y);
        x1 = x1.max(f.x + f.width);
        y1 = y1.max(f.y + f.height);
    }
    if members.is_empty() { fallback } else { Frame { x: x0, y: y0, width: x1 - x0, height: y1 - y0, ..fallback } }
}
