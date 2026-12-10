//! Сцена → SVG. Текст рисуется контурами глифов: картинка одинакова в любом
//! браузере и в resvg, независимо от установленных шрифтов.
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;

use base64::Engine;
use cosmic_text::fontdb;
use mk_model::{Color, ImageFit, ImagePlacement, MediaLibrary};

use crate::fonts::{n, FontLibrary};
use crate::scene::*;

/// Хвост SVG-фильтра падающей тени, накладывающий сам объект поверх тени
/// (`mk_interop::pdf::shadow_only` вырезает его, чтобы оставить только тень).
pub const SHADOW_FILTER_MERGE: &str = r#"<feMerge><feMergeNode in="s"/><feMergeNode in="SourceGraphic"/></feMerge>"#;

/// Как ссылаться на картинки.
#[derive(Clone, Debug, Default)]
pub enum MediaHref {
    /// Встроить данные в SVG (самодостаточный файл, PNG-снимок).
    #[default]
    DataUri,
    /// Ссылка `<префикс><id>` — например, `mkmedia://localhost/<doc>/` в окне приложения.
    UrlPrefix(String),
}

#[derive(Clone, Debug)]
pub struct SvgOptions {
    pub media: MediaHref,
    /// Префикс id внутри SVG: несколько слайдов на одной странице не конфликтуют.
    pub id_prefix: String,
    /// Как писать цвета документа (числа Display P3, как у Keynote).
    pub colors: SvgColors,
    /// Для окна приложения: буквы получают обводку своим цветом (класс `mk-smooth`, кегль в `--mk-em`).
    /// Толщину ей задаёт стиль окна — утолщение букв, как у сглаживания шрифтов macOS у Keynote и
    /// у поля ввода; без стиля `stroke-width="0"`, и обводки нет.
    pub screen_font_smoothing: bool,
}

/// Цвета документа в SVG.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SvgColors {
    /// Те же числа как hex — для растра, который потом помечается профилем P3.
    #[default]
    Numbers,
    /// `color(display-p3 …)` — окно приложения (WebKit) показывает их как Keynote.
    DisplayP3,
    /// Пересчёт в sRGB — для PDF, как пишет Keynote.
    Srgb,
}

impl Default for SvgOptions {
    fn default() -> Self {
        Self { media: MediaHref::DataUri, id_prefix: "mk".into(), colors: SvgColors::Numbers, screen_font_smoothing: false }
    }
}

pub fn scene_to_svg(scene: &Scene, media: &MediaLibrary, fonts: &FontLibrary, options: &SvgOptions) -> String {
    scene_to_svg_inner(scene, media, fonts, options, None).0
}

/// Как [`scene_to_svg`], но переводит встроенные растровые картинки не-P3 в Display P3 для `rasterize_png`,
/// заранее уменьшая их до размера вывода по масштабу `raster_scale`, и отдаёт PNG-буферы напрямую в `usvg` без base64.
pub(crate) fn scene_to_svg_p3_images(scene: &Scene, media: &MediaLibrary, fonts: &FontLibrary, options: &SvgOptions, raster_scale: f32) -> (String, Vec<Arc<Vec<u8>>>) {
    scene_to_svg_inner(scene, media, fonts, options, Some(raster_scale))
}

fn scene_to_svg_inner(scene: &Scene, media: &MediaLibrary, fonts: &FontLibrary, options: &SvgOptions, raster_scale: Option<f32>) -> (String, Vec<Arc<Vec<u8>>>) {
    let (w, h) = (scene.size.width as f32, scene.size.height as f32);
    let mut wr = Writer {
        media,
        fonts,
        options,
        raster_scale,
        group_scale: (1.0, 1.0),
        p3_images: Vec::new(),
        defs: String::new(),
        body: String::new(),
        next_id: 0,
        glyphs: HashMap::new(),
        scene,
        text_units: 0,
        turned: 0,
    };
    for node in &scene.nodes {
        wr.node(node);
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}"><defs>{defs}</defs>{body}</svg>"#,
        w = n(w),
        h = n(h),
        defs = wr.defs,
        body = wr.body
    );
    (svg, wr.p3_images)
}

struct Writer<'a> {
    scene: &'a Scene,
    media: &'a MediaLibrary,
    fonts: &'a FontLibrary,
    options: &'a SvgOptions,
    raster_scale: Option<f32>,
    /// Накопленный масштаб родительских групп для расчёта размера растра в `rasterize_png`.
    group_scale: (f32, f32),
    /// Подготовленные PNG в Display P3 для прямой подстановки через `usvg::ImageHrefResolver` (`mkp3://<idx>`).
    p3_images: Vec<Arc<Vec<u8>>>,
    defs: String,
    body: String,
    next_id: u32,
    /// (шрифт, глиф, кегль, наклон) → id контура в defs; пустой контур — None.
    glyphs: HashMap<(usize, u16, u32, bool), Option<String>>,
    /// Внутри объекта с показом по словам или буквам (глифам — `data-w`, `data-c`).
    text_units: u32,
    /// Внутри повёрнутой или наклонённой группы: края без сглаживания не включаются.
    turned: u32,
}

impl Writer<'_> {
    fn id(&mut self) -> String {
        self.next_id += 1;
        format!("{}{}", self.options.id_prefix, self.next_id)
    }

    fn node(&mut self, node: &Node) {
        match node {
            Node::Group(g) => self.group(g),
            Node::Path(p) => self.path(p),
            Node::Image(i) => self.image(i),
            Node::Glyphs(r) => self.glyphs(r),
        }
    }

    fn group(&mut self, g: &GroupNode) {
        let mut attrs = String::new();
        if let Some(id) = &g.object {
            let _ = write!(attrs, r#" data-object-id="{}""#, esc(id.as_str()));
        }
        if let Some(p) = g.paragraph {
            let _ = write!(attrs, r#" data-paragraph="{p}""#);
        }
        if let Some([r, c]) = g.cell {
            let _ = write!(attrs, r#" data-cell="{r},{c}""#);
        }
        if let Some(part) = g.chart_part {
            let _ = write!(attrs, r#" data-chart-part="{}""#, part.key());
        }
        if let Some(ld) = g.line_draw_part {
            match ld {
                LineDrawPart::Fill => attrs.push_str(r#" data-ld-part="fill""#),
                LineDrawPart::Stroke => attrs.push_str(r#" data-ld-part="stroke""#),
                LineDrawPart::HeadStart { tip_x, tip_y, angle_deg } => {
                    let _ = write!(attrs, r#" data-ld-part="head-start" data-ld-tip="{},{},{}""#, n(tip_x), n(tip_y), f(angle_deg));
                }
                LineDrawPart::HeadEnd { tip_x, tip_y, angle_deg } => {
                    let _ = write!(attrs, r#" data-ld-part="head-end" data-ld-tip="{},{},{}""#, n(tip_x), n(tip_y), f(angle_deg));
                }
                LineDrawPart::Text => attrs.push_str(r#" data-ld-part="text""#),
            }
        }
        if g.prompt {
            attrs.push_str(r#" data-prompt="""#);
        }
        if g.text_clipped {
            attrs.push_str(r#" data-text-clipped="""#);
        }
        let turns = g.transform.b != 0.0 || g.transform.c != 0.0;
        if g.crisp && self.turned == 0 && !turns {
            attrs.push_str(r#" shape-rendering="crispEdges""#);
        }
        if !g.transform.is_identity() {
            let t = g.transform;
            let _ = write!(attrs, r#" transform="matrix({} {} {} {} {} {})""#, f(t.a), f(t.b), f(t.c), f(t.d), n(t.e), n(t.f));
        }
        if g.opacity < 1.0 {
            let _ = write!(attrs, r#" opacity="{}""#, f(g.opacity.max(0.0)));
        }
        if let Some(clip) = &g.clip {
            let id = self.id();
            let _ = write!(self.defs, r#"<clipPath id="{id}"><path d="{}"/></clipPath>"#, path_d(clip));
            let _ = write!(attrs, r#" clip-path="url(#{id})""#);
        }
        if let Some(fd) = &g.fade {
            let (gradient, mask) = (self.id(), self.id());
            let (top, height) = (fd.y_from.min(fd.y_to), (fd.y_from - fd.y_to).abs());
            let op = fd.opacity.clamp(0.0, 1.0);
            // Вогнутый профиль затухания Keynote 14.5: `(1 - s)^1.75` (замерено по PNG Keynote 14.5, ошибка ≤ 2/255).
            let _ = write!(
                self.defs,
                r##"<linearGradient id="{gradient}" gradientUnits="userSpaceOnUse" x1="0" y1="{}" x2="0" y2="{}"><stop offset="0" stop-color="#fff" stop-opacity="{}"/><stop offset="0.25" stop-color="#fff" stop-opacity="{}"/><stop offset="0.5" stop-color="#fff" stop-opacity="{}"/><stop offset="0.75" stop-color="#fff" stop-opacity="{}"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient><mask id="{mask}" maskUnits="userSpaceOnUse" x="{x}" y="{top}" width="{w}" height="{height}"><rect x="{x}" y="{top}" width="{w}" height="{height}" fill="url(#{gradient})"/></mask>"##,
                n(fd.y_from),
                n(fd.y_to),
                f(op),
                f(op * 0.604),
                f(op * 0.297),
                f(op * 0.088),
                x = n(fd.x),
                top = n(top),
                w = n(fd.width),
                height = n(height)
            );
            let _ = write!(attrs, r#" mask="url(#{mask})""#);
        }
        if g.blur > 0.0 {
            let id = self.id();
            let _ = write!(
                self.defs,
                r#"<filter id="{id}" x="-50%" y="-50%" width="200%" height="200%" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="{}"/></filter>"#,
                n(g.blur / 2.0)
            );
            let _ = write!(attrs, r#" filter="url(#{id})""#);
        }
        if let Some(s) = &g.shadow {
            let id = self.id();
            // Не возвращать <feDropShadow>: в resvg 0.50.0 (apply_drop_shadow) при sRGB
            // применяется двойная гамма к flood-color и цветные тени искажаются.
            let _ = write!(
                self.defs,
                r#"<filter id="{id}" x="-50%" y="-50%" width="200%" height="200%" color-interpolation-filters="sRGB"><feGaussianBlur in="SourceAlpha" stdDeviation="{}" result="g"/><feOffset in="g" dx="{}" dy="{}" result="b"/><feFlood flood-color="{}" flood-opacity="{}" result="f"/><feComposite in="f" in2="b" operator="in" result="s"/>{SHADOW_FILTER_MERGE}</filter>"#,
                n((s.blur / 2.0) as f32),
                n(s.offset_x as f32),
                n(s.offset_y as f32),
                rgb(s.color, self.options.colors),
                f(alpha(s.color))
            );
            let _ = write!(attrs, r#" filter="url(#{id})""#);
        }
        let _ = write!(self.body, "<g{attrs}>");
        // Движение — внутренней группой: её CSS-сдвиг не спорит с transform внешней.
        let drift = g.drift.filter(|d| d.seconds.is_finite() && d.seconds > 0.0);
        if let Some(d) = drift {
            let id = self.id();
            let _ = write!(self.defs, "<style>@keyframes {id}{{to{{transform:translate({}px,{}px)}}}}</style>", n(d.dx), n(d.dy));
            let _ = write!(self.body, r#"<g class="mk-motion" style="animation:{id} {}s linear infinite">"#, n(d.seconds));
        }
        let prev_scale = self.group_scale;
        if !g.transform.is_identity() {
            let t = g.transform;
            self.group_scale = (prev_scale.0 * t.a.hypot(t.b).max(1e-4), prev_scale.1 * t.c.hypot(t.d).max(1e-4));
        }
        self.text_units += g.text_units as u32;
        self.turned += turns as u32;
        for c in &g.children {
            self.node(c);
        }
        self.turned -= turns as u32;
        self.text_units -= g.text_units as u32;
        self.group_scale = prev_scale;
        if drift.is_some() {
            self.body.push_str("</g>");
        }
        self.body.push_str("</g>");
    }

    fn path(&mut self, p: &PathNode) {
        let mut attrs = String::new();
        match &p.fill {
            None => attrs.push_str(r#" fill="none""#),
            Some(paint) => {
                let fill = self.paint(paint);
                attrs.push_str(&fill);
            }
        }
        if let Some(s) = &p.stroke {
            attrs.push_str(&self.stroke_attrs(s));
        }
        let _ = write!(self.body, r#"<path d="{}"{attrs}/>"#, path_d(&p.path));
    }

    fn stroke_attrs(&self, s: &StrokePaint) -> String {
        let mut attrs = String::new();
        let _ = write!(attrs, r#" stroke="{}" stroke-width="{}""#, rgb(s.color, self.options.colors), n(s.width));
        if s.color.a < 255 {
            let _ = write!(attrs, r#" stroke-opacity="{}""#, f(alpha(s.color)));
        }
        if !s.dash.is_empty() {
            let dash: Vec<String> = s.dash.iter().map(|d| n(*d)).collect();
            let _ = write!(attrs, r#" stroke-dasharray="{}""#, dash.join(" "));
        }
        if s.round {
            attrs.push_str(r#" stroke-linecap="round""#);
        }
        if s.round_join {
            attrs.push_str(r#" stroke-linejoin="round""#);
        }
        attrs
    }

    /// Атрибуты заливки.
    fn paint(&mut self, paint: &Paint) -> String {
        match paint {
            Paint::Solid(c) => color_attr("fill", *c, self.options.colors),
            Paint::LinearGradient { x1, y1, x2, y2, stops } => {
                let id = self.id();
                let _ = write!(
                    self.defs,
                    r#"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}">"#,
                    n(*x1),
                    n(*y1),
                    n(*x2),
                    n(*y2)
                );
                self.stops(stops);
                self.defs.push_str("</linearGradient>");
                format!(r#" fill="url(#{id})""#)
            }
            Paint::RadialGradient { cx, cy, r, stops } => {
                let id = self.id();
                let _ = write!(self.defs, r#"<radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{}">"#, n(*cx), n(*cy), n(*r));
                self.stops(stops);
                self.defs.push_str("</radialGradient>");
                format!(r#" fill="url(#{id})""#)
            }
        }
    }

    fn stops(&mut self, stops: &[(f32, Color)]) {
        for (offset, c) in stops {
            let _ = write!(self.defs, r#"<stop offset="{}" stop-color="{}""#, f(offset.clamp(0.0, 1.0)), rgb(*c, self.options.colors));
            if c.a < 255 {
                let _ = write!(self.defs, r#" stop-opacity="{}""#, f(alpha(*c)));
            }
            self.defs.push_str("/>");
        }
    }

    fn image(&mut self, i: &ImageNode) {
        let entry = self.media.get(&i.media);
        let placement = i.placement(entry.and_then(|e| e.info.pixel_size));
        let href = match (&self.options.media, entry) {
            (MediaHref::UrlPrefix(prefix), _) => match &i.edit {
                // Окно берёт обработанные пиксели по тому же адресу с ключом обработки.
                Some(edit) => format!("{prefix}{}?edit={}", i.media.as_str(), edit.key()),
                None => format!("{prefix}{}", i.media.as_str()),
            },
            (MediaHref::DataUri, Some(entry)) => {
                if let Some(raster_scale) = self.raster_scale {
                    let (disp_w, disp_h, contain) = match placement {
                        ImagePlacement::Frame => (i.width.abs(), i.height.abs(), i.fit == ImageFit::Contain),
                        ImagePlacement::Single { width, height, .. } => (width.abs() as f32, height.abs() as f32, false),
                        ImagePlacement::Tile { width, height } => (width.abs() as f32, height.abs() as f32, false),
                    };
                    let out_w = (disp_w * self.group_scale.0 * raster_scale).ceil().max(1.0) as u32;
                    let out_h = (disp_h * self.group_scale.1 * raster_scale).ceil().max(1.0) as u32;
                    match crate::raster::raster_image_to_display_p3_png(entry, i.edit.as_ref(), out_w, out_h, contain) {
                        Some(png) => {
                            let idx = self.p3_images.len();
                            self.p3_images.push(png);
                            format!("mkp3://{idx}")
                        }
                        None => format!("data:{};base64,{}", entry.info.mime, base64::engine::general_purpose::STANDARD.encode(&entry.bytes)),
                    }
                } else if let Some(edit) = i.edit.as_ref() {
                    match crate::processed_image(entry, edit, None) {
                        Some(p) => format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&p.png)),
                        None => format!("data:{};base64,{}", entry.info.mime, base64::engine::general_purpose::STANDARD.encode(&entry.bytes)),
                    }
                } else {
                    format!("data:{};base64,{}", entry.info.mime, base64::engine::general_purpose::STANDARD.encode(&entry.bytes))
                }
            }
            (MediaHref::DataUri, None) => {
                // Файла нет — серый прямоугольник на его месте.
                let _ = write!(self.body, r##"<rect x="{}" y="{}" width="{}" height="{}" fill="#c8c8c8"/>"##, n(i.x), n(i.y), n(i.width), n(i.height));
                return;
            }
        };
        let href = esc(&href);
        match placement {
            ImagePlacement::Frame => {
                let aspect = match i.fit {
                    ImageFit::Stretch => "none",
                    ImageFit::Contain => "xMidYMid meet",
                    _ => "xMidYMid slice",
                };
                let _ = write!(
                    self.body,
                    r#"<image href="{href}" x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="{aspect}"/>"#,
                    n(i.x),
                    n(i.y),
                    n(i.width),
                    n(i.height)
                );
            }
            ImagePlacement::Single { x, y, width, height } => {
                let _ = write!(
                    self.body,
                    r#"<image href="{href}" x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none"/>"#,
                    n(i.x + x as f32),
                    n(i.y + y as f32),
                    n(width as f32),
                    n(height as f32)
                );
            }
            ImagePlacement::Tile { width, height } => {
                let id = self.id();
                let (tw, th) = (n(width as f32), n(height as f32));
                let _ = write!(
                    self.defs,
                    r#"<pattern id="{id}" patternUnits="userSpaceOnUse" x="{}" y="{}" width="{tw}" height="{th}"><image href="{href}" width="{tw}" height="{th}" preserveAspectRatio="none"/></pattern>"#,
                    n(i.x),
                    n(i.y)
                );
                let _ = write!(self.body, r#"<rect x="{}" y="{}" width="{}" height="{}" fill="url(#{id})"/>"#, n(i.x), n(i.y), n(i.width), n(i.height));
            }
        }
    }

    fn glyphs(&mut self, r: &GlyphRun) {
        let Some(font) = self.scene.fonts.get(r.font) else { return };
        let (font_id, weight) = (font.id, fontdb::Weight(font.weight));
        let mut uses = String::new();
        for g in &r.glyphs {
            let key = (r.font, g.id, r.size.to_bits(), r.synthetic_italic);
            let def = match self.glyphs.get(&key) {
                Some(d) => d.clone(),
                None => {
                    let outline = self.fonts.state.lock().glyph_outline(font_id, g.id, r.size, weight, r.synthetic_italic);
                    let d = if outline.is_empty() {
                        None
                    } else {
                        let id = self.id();
                        let _ = write!(self.defs, r#"<path id="{id}" d="{outline}"/>"#);
                        Some(id)
                    };
                    self.glyphs.insert(key, d.clone());
                    d
                }
            };
            if let Some(id) = def {
                match g.unit.filter(|_| self.text_units > 0) {
                    Some([w, c]) => {
                        let t = esc(r.text.get(g.text_range.clone()).unwrap_or(""));
                        let _ = write!(uses, r##"<use href="#{id}" x="{}" y="{}" data-w="{w}" data-c="{c}" data-t="{t}"/>"##, n(g.x), n(g.y));
                    }
                    None => {
                        let _ = write!(uses, r##"<use href="#{id}" x="{}" y="{}"/>"##, n(g.x), n(g.y));
                    }
                }
            }
        }
        if uses.is_empty() {
            return;
        }
        if self.options.screen_font_smoothing && r.outline.is_none() {
            // Обводка поверх заливки того же цвета; прозрачность — у группы, иначе край, где они
            // перекрываются, вышел бы темнее.
            let c = rgb(r.color, self.options.colors);
            let opacity = if r.color.a == 255 { String::new() } else { format!(r#" opacity="{}""#, f(alpha(r.color))) };
            let _ = write!(self.body, r#"<g fill="{c}" stroke="{c}" stroke-width="0"{opacity} class="mk-smooth" style="--mk-em:{}">{uses}</g>"#, n(r.size));
            return;
        }
        let stroke = r.outline.as_ref().map(|o| self.stroke_attrs(o)).unwrap_or_default();
        let _ = write!(self.body, "<g{}{stroke}>{uses}</g>", color_attr("fill", r.color, self.options.colors));
    }
}

fn path_d(p: &PathData) -> String {
    let mut s = String::new();
    for el in &p.0 {
        let _ = match *el {
            PathEl::MoveTo(x, y) => write!(s, "M{} {}", n(x), n(y)),
            PathEl::LineTo(x, y) => write!(s, "L{} {}", n(x), n(y)),
            PathEl::QuadTo(a, b, x, y) => write!(s, "Q{} {} {} {}", n(a), n(b), n(x), n(y)),
            PathEl::CubicTo(a, b, c, d, x, y) => write!(s, "C{} {} {} {} {} {}", n(a), n(b), n(c), n(d), n(x), n(y)),
            PathEl::Close => write!(s, "Z"),
        };
    }
    s
}

/// Цвет документа: hex (sRGB) или те же числа в пространстве Display P3 — так Keynote показывает цвета темы.
fn rgb(c: Color, colors: SvgColors) -> String {
    match colors {
        SvgColors::DisplayP3 => {
            let k = |v: u8| f(v as f32 / 255.0);
            format!("color(display-p3 {} {} {})", k(c.r), k(c.g), k(c.b))
        }
        SvgColors::Srgb => {
            let s = crate::color::p3_to_srgb(c);
            format!("#{:02x}{:02x}{:02x}", s.r, s.g, s.b)
        }
        SvgColors::Numbers => format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b),
    }
}

fn alpha(c: Color) -> f32 {
    c.a as f32 / 255.0
}

fn color_attr(name: &str, c: Color, colors: SvgColors) -> String {
    if c.a == 255 {
        format!(r#" {name}="{}""#, rgb(c, colors))
    } else {
        format!(r#" {name}="{}" {name}-opacity="{}""#, rgb(c, colors), f(alpha(c)))
    }
}

/// Число с 4 знаками (матрицы, доли).
fn f(v: f32) -> String {
    let r = (v * 10000.0).round() / 10000.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        format!("{r}")
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;")
}
