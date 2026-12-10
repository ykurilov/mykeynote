//! Где на слайде лёг текст объектов: контуры глифов той же сцены, что рисует слайд.
//!
//! Проверка раскладки агента (зазор маркера, середина текста в плашке, выход за край)
//! меряет то, что видно на картинке, а не поля стиля.
use cosmic_text::Weight;

use mk_model::{ObjectId, Presentation, Slide};

use crate::build::{path_transformed_bounds, slide_scene, SceneOptions};
use crate::fonts::{FontLibrary, FontState};
use crate::scene::*;

/// Прямоугольник в точках.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InkRect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl InkRect {
    pub fn union(self, o: InkRect) -> InkRect {
        InkRect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }

    pub fn width(&self) -> f64 {
        self.x1 - self.x0
    }

    pub fn height(&self) -> f64 {
        self.y1 - self.y0
    }

    fn of((x0, y0, x1, y1): (f32, f32, f32, f32)) -> InkRect {
        InkRect { x0: x0 as f64, y0: y0 as f64, x1: x1 as f64, y1: y1 as f64 }
    }
}

/// Видимая часть абзаца в порядке отрисовки: сначала оформление абзаца (фон, границы),
/// потом маркер (символ, номер или картинка), потом строки текста.
#[derive(Clone, Debug, PartialEq)]
pub enum InkPiece {
    /// Прогон глифов: маркер-символ, номер или кусок строки текста.
    Glyphs {
        text: String,
        /// Кегль прогона (с автоподбором).
        size: f64,
        baseline: f64,
        /// Контуры букв; у одних пробелов нет.
        ink: Option<InkRect>,
        /// Высота прописных шрифта прогона в точках.
        cap_height: f64,
    },
    /// Фигура или картинка: маркер-картинка либо граница абзаца.
    Graphic { bounds: InkRect },
    /// Фон абзаца.
    Background { bounds: InkRect },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParagraphInk {
    pub index: u32,
    pub pieces: Vec<InkPiece>,
}

/// Текст объекта слайда (без подписей и названия объекта) в точках его рамки до поворота.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectTextInk {
    pub object: ObjectId,
    pub paragraphs: Vec<ParagraphInk>,
    /// Точки рамки → точки слайда (сдвиг и поворот объекта и его групп).
    pub to_slide: Transform,
}

/// Текст всех объектов слайда, как он нарисован на показе (без подсказок пустых заполнителей).
pub fn slide_text_ink(presentation: &Presentation, slide: &Slide, fonts: &FontLibrary) -> Vec<ObjectTextInk> {
    let scene = slide_scene(presentation, slide, fonts, &SceneOptions::default());
    let mut st = fonts.state.lock();
    let mut walk = Walk { st: &mut st, fonts: &scene.fonts, out: Vec::new(), labels: Vec::new() };
    walk.nodes(&scene.nodes, Transform::IDENTITY, Transform::IDENTITY, None);
    walk.out
}

struct Walk<'a> {
    st: &'a mut FontState,
    fonts: &'a [SceneFont],
    out: Vec<ObjectTextInk>,
    /// У объекта начались подписи (номера абзацев пошли заново): их текст не берётся.
    labels: Vec<bool>,
}

impl Walk<'_> {
    fn nodes(&mut self, nodes: &[Node], local: Transform, world: Transform, object: Option<usize>) {
        for node in nodes {
            let Node::Group(g) = node else { continue };
            // Подсказки, отражения, ячейки таблиц и части диаграмм — не текст объекта.
            if g.prompt || g.fade.is_some() || g.cell.is_some() || g.chart_part.is_some() {
                continue;
            }
            if let Some(id) = &g.object {
                let to_slide = g.transform.then(&world);
                self.out.push(ObjectTextInk { object: id.clone(), paragraphs: Vec::new(), to_slide });
                self.labels.push(false);
                self.nodes(&g.children, Transform::IDENTITY, to_slide, Some(self.out.len() - 1));
                continue;
            }
            let (local, world) = (g.transform.then(&local), g.transform.then(&world));
            match (g.paragraph, object) {
                (Some(index), Some(o)) => {
                    // Подписи объекта рисуются после его текста и снова с абзаца 0.
                    if self.labels[o] || self.out[o].paragraphs.last().is_some_and(|p| p.index >= index) {
                        self.labels[o] = true;
                        continue;
                    }
                    let mut pieces = Vec::new();
                    self.pieces(&g.children, local, &mut pieces);
                    self.out[o].paragraphs.push(ParagraphInk { index, pieces });
                }
                _ => self.nodes(&g.children, local, world, object),
            }
        }
    }

    fn pieces(&mut self, nodes: &[Node], tf: Transform, out: &mut Vec<InkPiece>) {
        for node in nodes {
            match node {
                Node::Glyphs(run) => out.push(self.glyphs(run, &tf)),
                Node::Path(p) => {
                    if p.fill.is_none() && p.stroke.is_none() {
                        continue;
                    }
                    let pad = p.stroke.as_ref().map_or(0.0, |s| s.width * 0.5);
                    if let Some(b) = path_transformed_bounds(&p.path, &tf, pad) {
                        out.push(InkPiece::Graphic { bounds: InkRect::of(b) });
                    }
                }
                Node::Image(i) => {
                    if let Some(b) = path_transformed_bounds(&PathData::rect(i.x, i.y, i.width, i.height), &tf, 0.0) {
                        out.push(InkPiece::Graphic { bounds: InkRect::of(b) });
                    }
                }
                Node::Group(g) => {
                    let inner = g.transform.then(&tf);
                    if g.crisp {
                        // Фон абзаца — сплошной прямоугольник без сглаживания.
                        let mut parts = Vec::new();
                        self.pieces(&g.children, inner, &mut parts);
                        let bounds = parts.iter().filter_map(|p| match p {
                            InkPiece::Graphic { bounds } => Some(*bounds),
                            _ => None,
                        });
                        if let Some(b) = bounds.reduce(InkRect::union) {
                            out.push(InkPiece::Background { bounds: b });
                        }
                    } else {
                        self.pieces(&g.children, inner, out);
                    }
                }
            }
        }
    }

    fn glyphs(&mut self, run: &GlyphRun, tf: &Transform) -> InkPiece {
        let font = self.fonts.get(run.font);
        let mut ink: Option<InkRect> = None;
        if let Some(f) = font {
            for g in &run.glyphs {
                let path = self.st.glyph_path(f.id, g.id, run.size, Weight(f.weight), run.synthetic_italic, g.x, g.y);
                if let Some(b) = path_transformed_bounds(&path, tf, 0.0) {
                    let b = InkRect::of(b);
                    ink = Some(ink.map_or(b, |i| i.union(b)));
                }
            }
        }
        let cap = font.map_or(0.7, |f| self.st.cap_height(f.id, Weight(f.weight)));
        let baseline = run.glyphs.first().map_or(0.0, |g| tf.apply(g.x, g.y).1 as f64);
        InkPiece::Glyphs { text: run.text.clone(), size: run.size as f64, baseline, ink, cap_height: (cap * run.size) as f64 }
    }
}
