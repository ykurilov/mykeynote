//! «Волшебный сдвиг» (Magic Move) для покадрового экспорта фильма.
//!
//! Правила сопоставления объектов, слов и символов перенесены из показа (`app/src/show/magicMove.ts`),
//! а кривая ускорения (`ease-in-out`, `cubic-bezier(0.42, 0, 0.58, 1)`) и сроки гашения/проявления
//! несопоставленных объектов (`[0..1/3]` и `[2/3..1]`) откалиброваны по эталонному фильму Keynote 14.5
//! (отличие от кривой показа `app/src/show/stage.ts` зафиксировано в списке отличий от Keynote).
//! Каждый промежуточный кадр собирается как векторная [`Scene`] и растрируется в RGBA без мыльного
//! масштабирования пикселей.
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

use mk_model::{Color, Frame, ObjectContent, ObjectId, Slide, SlideObject, TextUnit};
use mk_render::{Glyph, GlyphRun, GroupNode, Node, Scene, SceneFont, Transform};

/// Порог `from.len() * to.len()` для поиска длинных общих кусков (как `MATCH_SEARCH_LIMIT` в TS).
const MATCH_SEARCH_LIMIT: usize = 250_000;

/// Вычислить Y кривой Безье `cubic-bezier(x1, y1, x2, y2)` при доле времени `t ∈ [0..1]`.
pub(super) fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let sample_x = |u: f32| -> f32 {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * x1 + 3.0 * inv * u * u * x2 + u * u * u
    };
    let sample_dx = |u: f32| -> f32 {
        let inv = 1.0 - u;
        3.0 * inv * inv * x1 + 6.0 * inv * u * (x2 - x1) + 3.0 * u * u * (1.0 - x2)
    };
    let sample_y = |u: f32| -> f32 {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * y1 + 3.0 * inv * u * u * y2 + u * u * u
    };

    let mut u = x;
    for _ in 0..6 {
        let err = sample_x(u) - x;
        if err.abs() < 1e-6 {
            break;
        }
        let dx = sample_dx(u);
        if dx.abs() < 1e-6 {
            break;
        }
        u = (u - err / dx).clamp(0.0, 1.0);
    }
    // Если Ньютон не сошёлся (крутой участок), доводим бисекцией.
    if (sample_x(u) - x).abs() > 1e-4 {
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        u = x;
        for _ in 0..16 {
            let sx = sample_x(u);
            if (sx - x).abs() < 1e-6 {
                break;
            }
            if sx < x {
                lo = u;
            } else {
                hi = u;
            }
            u = 0.5 * (lo + hi);
        }
    }
    sample_y(u)
}

/// Плавность движения объектов «Волшебного сдвига» — `ease-in-out` Keynote 14.5
/// (`kCAMediaTimingFunctionEaseInEaseOut` = `cubic-bezier(0.42, 0, 0.58, 1)`).
#[inline]
pub(super) fn magic_ease(t: f32) -> f32 {
    cubic_bezier(0.42, 0.0, 0.58, 1.0, t)
}

/// Прозрачность уходящего объекта/единицы текста без пары (Keynote 14.5: `1 → 0` за `[0..1/3]`).
#[inline]
pub(super) fn unmatched_vanish_opacity(fade: bool, t: f32) -> f32 {
    const END: f32 = 1.0 / 3.0;
    let x = t.clamp(0.0, 1.0);
    if !fade {
        return if x <= 0.0 { 1.0 } else { 0.0 };
    }
    if x >= END {
        0.0
    } else {
        (1.0 - magic_ease(x / END)).clamp(0.0, 1.0)
    }
}

/// Прозрачность нового объекта/единицы текста без пары (Keynote 14.5: `0 → 1` за `[2/3..1]`).
#[inline]
pub(super) fn unmatched_appear_opacity(fade: bool, t: f32) -> f32 {
    const START: f32 = 2.0 / 3.0;
    const SPAN: f32 = 1.0 / 3.0;
    let x = t.clamp(0.0, 1.0);
    if !fade {
        return if x >= 1.0 { 1.0 } else { 0.0 };
    }
    if x <= START {
        0.0
    } else if x >= 1.0 {
        1.0
    } else {
        magic_ease((x - START) / SPAN).clamp(0.0, 1.0)
    }
}

/// Пара общих объектов двух слайдов (аналог `MagicPair` в `app/src/show/magicMove.ts`).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct MagicObjectPair {
    pub from_id: ObjectId,
    pub to_id: ObjectId,
    /// Вид (содержимое, прозрачность, тень, отражение, зеркало) не меняется — едет только рамка.
    pub same: bool,
    pub from_frame: Frame,
    pub to_frame: Frame,
}

fn same_look(a: &SlideObject, b: &SlideObject) -> bool {
    a.content == b.content
        && (a.opacity - b.opacity).abs() < 1e-6
        && a.shadow == b.shadow
        && a.reflection == b.reflection
        && a.flip_horizontal == b.flip_horizontal
        && a.flip_vertical == b.flip_vertical
}

fn is_text_object(o: &SlideObject) -> bool {
    matches!(o.content, ObjectContent::Text(_))
}

/// Найти пары общих объектов двух слайдов в том же порядке надёжности, что в `app/src/show/magicMove.ts`:
/// 1) тот же `id`; 2) одинаковое `content`; 3) тот же `placeholder`.
/// При сопоставлении по словам или символам текстовые объекты целиком не спариваются.
pub(super) fn match_objects(from: &Slide, to: &Slide, matching: TextUnit) -> Vec<MagicObjectPair> {
    let takes = |o: &SlideObject| matching.is_object() || !is_text_object(o);
    let to_objects: Vec<&SlideObject> = to.objects.iter().filter(|o| takes(o)).collect();
    let mut free: HashSet<&ObjectId> = to_objects.iter().map(|o| &o.id).collect();
    let mut pairs = Vec::new();

    let mut left: Vec<&SlideObject> = Vec::new();
    for a in from.objects.iter().filter(|o| takes(o)) {
        if let Some(&b) = to_objects.iter().find(|o| o.id == a.id && free.contains(&o.id)) {
            free.remove(&b.id);
            pairs.push(MagicObjectPair {
                from_id: a.id.clone(),
                to_id: b.id.clone(),
                same: same_look(a, b),
                from_frame: a.frame,
                to_frame: b.frame,
            });
        } else {
            left.push(a);
        }
    }

    // Проход 2: одинаковое содержимое.
    let mut rest = Vec::new();
    for a in left {
        if let Some(&b) = to_objects.iter().find(|o| free.contains(&o.id) && a.content == o.content) {
            free.remove(&b.id);
            pairs.push(MagicObjectPair {
                from_id: a.id.clone(),
                to_id: b.id.clone(),
                same: same_look(a, b),
                from_frame: a.frame,
                to_frame: b.frame,
            });
        } else {
            rest.push(a);
        }
    }

    // Проход 3: тот же заполнитель макета.
    for a in rest {
        if a.placeholder.is_none() {
            continue;
        }
        if let Some(&b) = to_objects
            .iter()
            .find(|o| free.contains(&o.id) && o.placeholder == a.placeholder)
        {
            free.remove(&b.id);
            pairs.push(MagicObjectPair {
                from_id: a.id.clone(),
                to_id: b.id.clone(),
                same: same_look(a, b),
                from_frame: a.frame,
                to_frame: b.frame,
            });
        }
    }

    pairs
}

/// Прямоугольник единицы текста в координатах слайда.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct UnitBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl UnitBox {
    #[inline]
    fn cx(self) -> f32 {
        self.x + self.width * 0.5
    }
    #[inline]
    fn cy(self) -> f32 {
        self.y + self.height * 0.5
    }
}

/// Описание слова или символа для сопоставления (`TextUnitRef` в `app/src/show/magicMove.ts`).
#[derive(Clone, Debug)]
pub(super) struct TextUnitRef {
    pub key: String,
    pub group: String,
    pub box_: Option<UnitBox>,
}

fn centre_distance(a: &TextUnitRef, b: &TextUnitRef) -> f32 {
    match (a.box_, b.box_) {
        (Some(ba), Some(bb)) => (ba.cx() - bb.cx()).hypot(ba.cy() - bb.cy()),
        _ => 0.0,
    }
}

#[derive(Clone, Copy, Debug)]
struct MatchRun {
    i: usize,
    j: usize,
    length: usize,
    distance: f32,
}

impl PartialEq for MatchRun {
    fn eq(&self, other: &Self) -> bool {
        self.length == other.length
            && self.i == other.i
            && self.j == other.j
            && self.distance.to_bits() == other.distance.to_bits()
    }
}
impl Eq for MatchRun {}

impl Ord for MatchRun {
    fn cmp(&self, other: &Self) -> Ordering {
        // Max-heap: длиннее → выше; при равной длине раньше на старом слайде → выше;
        // затем меньше суммарное расстояние → выше; затем меньше j.
        self.length
            .cmp(&other.length)
            .then_with(|| other.i.cmp(&self.i))
            .then_with(|| other.distance.total_cmp(&self.distance))
            .then_with(|| other.j.cmp(&self.j))
    }
}

impl PartialOrd for MatchRun {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn match_units_in_order(from: &[TextUnitRef], to: &[TextUnitRef]) -> Vec<(usize, usize)> {
    let mut waiting: HashMap<&str, Vec<usize>> = HashMap::new();
    for (j, t) in to.iter().enumerate() {
        waiting.entry(t.key.as_str()).or_default().push(j);
    }
    let mut next: HashMap<&str, usize> = HashMap::new();
    let mut pairs = Vec::new();
    for (i, t) in from.iter().enumerate() {
        let at = *next.get(t.key.as_str()).unwrap_or(&0);
        if let Some(list) = waiting.get(t.key.as_str()) {
            if let Some(&j) = list.get(at) {
                next.insert(t.key.as_str(), at + 1);
                pairs.push((i, j));
            }
        }
    }
    pairs
}

/// Сопоставить слова или символы двух слайдов (порт `matchUnits` из `app/src/show/magicMove.ts`):
/// сначала самые длинные общие куски подряд внутри одной группы (объект для слов, слово для букв),
/// затем оставшиеся одинаковые единицы — ближайшие по расстоянию между центрами.
pub(super) fn match_units(from: &[TextUnitRef], to: &[TextUnitRef]) -> Vec<(usize, usize)> {
    let n = from.len();
    let m = to.len();
    if n == 0 || m == 0 {
        return Vec::new();
    }
    if n.saturating_mul(m) > MATCH_SEARCH_LIMIT {
        return match_units_in_order(from, to);
    }

    let mut used_from = vec![false; n];
    let mut used_to = vec![false; m];
    let mut pairs = Vec::new();

    let mut longest = vec![0u16; n * m];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            if from[i].key != to[j].key {
                continue;
            }
            let goes_on = i + 1 < n
                && j + 1 < m
                && from[i + 1].group == from[i].group
                && to[j + 1].group == to[j].group;
            let len = 1u32 + if goes_on { longest[(i + 1) * m + (j + 1)] as u32 } else { 0 };
            longest[i * m + j] = len.min(u16::MAX as u32) as u16;
        }
    }

    let run_distance = |i: usize, j: usize, length: usize| -> f32 {
        (0..length).map(|k| centre_distance(&from[i + k], &to[j + k])).sum()
    };

    let mut queue = BinaryHeap::new();
    for i in 0..n {
        for j in 0..m {
            let len = longest[i * m + j] as usize;
            if len >= 2 {
                queue.push(MatchRun { i, j, length: len, distance: run_distance(i, j, len) });
            }
        }
    }

    while let Some(run) = queue.pop() {
        let mut k = 0;
        while k < run.length && !used_from[run.i + k] && !used_to[run.j + k] {
            k += 1;
        }
        if k < run.length {
            if k >= 2 {
                queue.push(MatchRun {
                    i: run.i,
                    j: run.j,
                    length: k,
                    distance: run_distance(run.i, run.j, k),
                });
            }
            continue;
        }
        for step in 0..run.length {
            used_from[run.i + step] = true;
            used_to[run.j + step] = true;
            pairs.push((run.i + step, run.j + step));
        }
    }

    let mut singles: Vec<(f32, usize, usize)> = Vec::new();
    for i in 0..n {
        if used_from[i] {
            continue;
        }
        for j in 0..m {
            if longest[i * m + j] > 0 && !used_to[j] {
                singles.push((centre_distance(&from[i], &to[j]), i, j));
            }
        }
    }
    singles.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
    for (_, i, j) in singles {
        if !used_from[i] && !used_to[j] {
            used_from[i] = true;
            used_to[j] = true;
            pairs.push((i, j));
        }
    }

    pairs.sort_by_key(|&(i, _)| i);
    pairs
}

/// Аффинное преобразование, которое переводит объект, нарисованный в рамке `drawn`,
/// в промежуточную рамку `lerp(start, end, p)` (центр, ширина, высота и поворот).
pub(super) fn interpolate_frame_transform(drawn: &Frame, start: &Frame, end: &Frame, p: f32) -> Transform {
    let drawn_cx = (drawn.x + drawn.width * 0.5) as f32;
    let drawn_cy = (drawn.y + drawn.height * 0.5) as f32;
    let drawn_w = drawn.width as f32;
    let drawn_h = drawn.height as f32;
    let drawn_rot = drawn.rotation as f32;

    let start_cx = (start.x + start.width * 0.5) as f32;
    let start_cy = (start.y + start.height * 0.5) as f32;
    let end_cx = (end.x + end.width * 0.5) as f32;
    let end_cy = (end.y + end.height * 0.5) as f32;

    let cx = start_cx + (end_cx - start_cx) * p;
    let cy = start_cy + (end_cy - start_cy) * p;
    let w = start.width as f32 + (end.width - start.width) as f32 * p;
    let h = start.height as f32 + (end.height - start.height) as f32 * p;
    let rot = start.rotation as f32 + (end.rotation - start.rotation) as f32 * p;

    let sx = if drawn_w.abs() > 1e-4 { w / drawn_w } else { 1.0 };
    let sy = if drawn_h.abs() > 1e-4 { h / drawn_h } else { 1.0 };

    Transform::translate(-drawn_cx, -drawn_cy)
        .then(&Transform::rotate_about(-drawn_rot, 0.0, 0.0))
        .then(&Transform { a: sx, d: sy, ..Transform::IDENTITY })
        .then(&Transform::rotate_about(rot, 0.0, 0.0))
        .then(&Transform::translate(cx, cy))
}

fn lerp_color(a: Color, b: Color, p: f32) -> Color {
    let ch = |u: u8, v: u8| -> u8 { ((u as f32) + ((v as f32) - (u as f32)) * p).round().clamp(0.0, 255.0) as u8 };
    Color { r: ch(a.r, b.r), g: ch(a.g, b.g), b: ch(a.b, b.b), a: ch(a.a, b.a) }
}

fn remap_node_fonts(node: &mut Node, offset: usize) {
    if offset == 0 {
        return;
    }
    match node {
        Node::Group(g) => {
            for child in &mut g.children {
                remap_node_fonts(child, offset);
            }
        }
        Node::Glyphs(run) => {
            run.font += offset;
        }
        Node::Path(_) | Node::Image(_) => {}
    }
}

/// Один кусок глифов внутри единицы текста (с собственным накопленным преобразованием и стилем строки).
#[derive(Clone, Debug)]
struct UnitPiece {
    transform: Transform,
    opacity: f32,
    run: GlyphRun,
}

/// Извлечённое слово или символ текстового объекта в координатах слайда.
#[derive(Clone, Debug)]
struct ExtractedTextUnit {
    key: String,
    group: String,
    box_: UnitBox,
    primary_color: Color,
    pieces: Vec<UnitPiece>,
}

/// Извлечь из текстового объекта все единицы текста (слова или символы) и отдельно — неглифовую
/// подложку (заливка/обводка текстового поля), чтобы она не дублировалась и гасла/появлялась чисто.
fn extract_text_units_and_chrome(
    obj_id: &ObjectId,
    root: &Node,
    matching: TextUnit,
) -> (Vec<ExtractedTextUnit>, Option<Node>) {
    let mut unit_order: Vec<(u32, u32)> = Vec::new();
    let mut unit_map: HashMap<(u32, u32), (String, Vec<UnitPiece>, [f32; 4], Color)> = HashMap::new();

    #[allow(clippy::too_many_arguments)]
    fn walk_glyphs(
        node: &Node,
        acc_t: Transform,
        acc_op: f32,
        matching: TextUnit,
        unit_order: &mut Vec<(u32, u32)>,
        unit_map: &mut HashMap<(u32, u32), (String, Vec<UnitPiece>, [f32; 4], Color)>,
    ) {
        match node {
            Node::Group(g) => {
                let next_t = g.transform.then(&acc_t);
                let next_op = acc_op * g.opacity;
                for c in &g.children {
                    walk_glyphs(c, next_t, next_op, matching, unit_order, unit_map);
                }
            }
            Node::Glyphs(run) => {
                // Группируем подряд идущие глифы одного unit_id внутри строки.
                let mut cur_id: Option<(u32, u32)> = None;
                let mut cur_glyphs: Vec<Glyph> = Vec::new();
                let flush = |uid: (u32, u32),
                             glyphs: &mut Vec<Glyph>,
                             unit_order: &mut Vec<(u32, u32)>,
                             unit_map: &mut HashMap<(u32, u32), (String, Vec<UnitPiece>, [f32; 4], Color)>| {
                    if glyphs.is_empty() {
                        return;
                    }
                    let mut text_part = String::new();
                    let mut bounds = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
                    let asc = run.size * 0.80;
                    let desc = run.size * 0.20;
                    for g in glyphs.iter() {
                        if let Some(s) = run.text.get(g.text_range.clone()) {
                            text_part.push_str(s);
                        }
                        let w = g.advance.max(run.size * 0.25);
                        for (lx, ly) in [
                            (g.x, g.y - asc),
                            (g.x + w, g.y - asc),
                            (g.x + w, g.y + desc),
                            (g.x, g.y + desc),
                        ] {
                            let (sx, sy) = acc_t.apply(lx, ly);
                            bounds[0] = bounds[0].min(sx);
                            bounds[1] = bounds[1].min(sy);
                            bounds[2] = bounds[2].max(sx);
                            bounds[3] = bounds[3].max(sy);
                        }
                    }
                    let piece_run = GlyphRun {
                        font: run.font,
                        size: run.size,
                        color: run.color,
                        text: run.text.clone(),
                        glyphs: std::mem::take(glyphs),
                        synthetic_italic: run.synthetic_italic,
                        outline: run.outline.clone(),
                    };
                    let piece = UnitPiece { transform: acc_t, opacity: acc_op, run: piece_run };
                    if let Some(entry) = unit_map.get_mut(&uid) {
                        entry.0.push_str(&text_part);
                        entry.1.push(piece);
                        entry.2[0] = entry.2[0].min(bounds[0]);
                        entry.2[1] = entry.2[1].min(bounds[1]);
                        entry.2[2] = entry.2[2].max(bounds[2]);
                        entry.2[3] = entry.2[3].max(bounds[3]);
                    } else {
                        unit_order.push(uid);
                        unit_map.insert(uid, (text_part, vec![piece], bounds, run.color));
                    }
                };

                for g in &run.glyphs {
                    let Some([word, chr]) = g.unit else { continue };
                    let uid = match matching {
                        TextUnit::Word => (word, 0),
                        TextUnit::Character => (word, chr),
                        TextUnit::Object => continue,
                    };
                    if cur_id != Some(uid) {
                        if let Some(prev) = cur_id {
                            flush(prev, &mut cur_glyphs, unit_order, unit_map);
                        }
                        cur_id = Some(uid);
                    }
                    cur_glyphs.push(g.clone());
                }
                if let Some(prev) = cur_id {
                    flush(prev, &mut cur_glyphs, unit_order, unit_map);
                }
            }
            Node::Path(_) | Node::Image(_) => {}
        }
    }

    fn strip_glyphs(node: &Node) -> Option<Node> {
        match node {
            Node::Glyphs(_) => None,
            Node::Path(_) | Node::Image(_) => Some(node.clone()),
            Node::Group(g) => {
                let children: Vec<Node> = g.children.iter().filter_map(strip_glyphs).collect();
                if children.is_empty() {
                    None
                } else {
                    let mut out = g.clone();
                    out.children = children;
                    Some(Node::Group(out))
                }
            }
        }
    }

    walk_glyphs(root, Transform::IDENTITY, 1.0, matching, &mut unit_order, &mut unit_map);

    let mut units = Vec::with_capacity(unit_order.len());
    for uid in unit_order {
        if let Some((key, pieces, b, primary_color)) = unit_map.remove(&uid) {
            if key.trim().is_empty() || !b[0].is_finite() {
                continue;
            }
            let group = match matching {
                TextUnit::Character => format!("{} {}", obj_id.0, uid.0),
                _ => obj_id.0.clone(),
            };
            units.push(ExtractedTextUnit {
                key,
                group,
                box_: UnitBox {
                    x: b[0],
                    y: b[1],
                    width: (b[2] - b[0]).max(1.0),
                    height: (b[3] - b[1]).max(1.0),
                },
                primary_color,
                pieces,
            });
        }
    }

    (units, strip_glyphs(root))
}

struct PlannedObjectMove {
    same: bool,
    from_frame: Frame,
    to_frame: Frame,
    from_node: Node,
    to_node: Node,
}

struct PlannedTextMove {
    from_box: UnitBox,
    to_box: UnitBox,
    from_color: Color,
    to_pieces: Vec<UnitPiece>,
}

#[derive(Clone, Copy)]
enum DrawSlot {
    UnmatchedFrom(usize),
    UnmatchedTo(usize),
    ObjectMove(usize),
}

/// Подготовленный план перехода «Волшебный сдвиг» между двумя конкретными сценами.
/// Строится один раз на отрезок перехода и переиспользуется на каждом кадре `t ∈ [0..1]`.
pub(super) struct MagicMovePlan {
    size: mk_model::Size,
    fonts: Vec<SceneFont>,
    fade_unmatched: bool,
    from_bg: Vec<Node>,
    to_bg: Vec<Node>,
    unmatched_from: Vec<Node>,
    unmatched_to: Vec<Node>,
    object_moves: Vec<PlannedObjectMove>,
    /// Z-порядок объектов исходного слайда (используется при `t <= 0.5`, пока видны `unmatched_from`).
    from_slots: Vec<DrawSlot>,
    /// Z-порядок объектов целевого слайда (используется при `t > 0.5`, когда появляются `unmatched_to`).
    to_slots: Vec<DrawSlot>,
    text_moves: Vec<PlannedTextMove>,
    unmatched_text_from: Vec<UnitPiece>,
    unmatched_text_to: Vec<UnitPiece>,
}

impl MagicMovePlan {
    pub(super) fn prepare(
        from_slide: &Slide,
        to_slide: &Slide,
        from_scene: &Scene,
        to_scene: &Scene,
        fade_unmatched: bool,
        matching: TextUnit,
    ) -> Self {
        let mut fonts = from_scene.fonts.clone();
        let to_font_offset = fonts.len();
        fonts.extend(to_scene.fonts.iter().cloned());

        let from_slide_ids: HashSet<&ObjectId> = from_slide.objects.iter().map(|o| &o.id).collect();
        let to_slide_ids: HashSet<&ObjectId> = to_slide.objects.iter().map(|o| &o.id).collect();
        let from_text_ids: HashSet<&ObjectId> = from_slide
            .objects
            .iter()
            .filter(|o| is_text_object(o))
            .map(|o| &o.id)
            .collect();
        let to_text_ids: HashSet<&ObjectId> = to_slide
            .objects
            .iter()
            .filter(|o| is_text_object(o))
            .map(|o| &o.id)
            .collect();

        let mut from_bg = Vec::new();
        let mut from_obj_nodes: HashMap<ObjectId, Node> = HashMap::new();
        let mut from_obj_order: Vec<ObjectId> = Vec::new();
        for node in &from_scene.nodes {
            if let Node::Group(g) = node {
                if let Some(id) = &g.object {
                    if from_slide_ids.contains(id) {
                        from_obj_order.push(id.clone());
                        from_obj_nodes.insert(id.clone(), node.clone());
                        continue;
                    }
                }
            }
            from_bg.push(node.clone());
        }

        let mut to_bg = Vec::new();
        let mut to_obj_nodes: HashMap<ObjectId, Node> = HashMap::new();
        let mut to_obj_order: Vec<ObjectId> = Vec::new();
        for node in &to_scene.nodes {
            let mut remapped = node.clone();
            remap_node_fonts(&mut remapped, to_font_offset);
            if let Node::Group(g) = &remapped {
                if let Some(id) = &g.object {
                    if to_slide_ids.contains(id) {
                        to_obj_order.push(id.clone());
                        to_obj_nodes.insert(id.clone(), remapped);
                        continue;
                    }
                }
            }
            to_bg.push(remapped);
        }

        let pairs = match_objects(from_slide, to_slide, matching);
        let mut paired_from: HashSet<ObjectId> = HashSet::new();
        let mut paired_to: HashSet<ObjectId> = HashSet::new();
        let mut pair_by_to: HashMap<ObjectId, MagicObjectPair> = HashMap::new();
        for p in pairs {
            if from_obj_nodes.contains_key(&p.from_id) && to_obj_nodes.contains_key(&p.to_id) {
                paired_from.insert(p.from_id.clone());
                paired_to.insert(p.to_id.clone());
                pair_by_to.insert(p.to_id.clone(), p);
            }
        }

        // Сохраняем Z-порядок нового слайда для общих объектов и индекс для обоих порядков слоёв.
        let mut object_moves = Vec::new();
        let mut move_idx_by_from: HashMap<ObjectId, usize> = HashMap::new();
        let mut move_idx_by_to: HashMap<ObjectId, usize> = HashMap::new();
        for id in &to_obj_order {
            if let Some(p) = pair_by_to.remove(id) {
                if let (Some(from_node), Some(to_node)) =
                    (from_obj_nodes.get(&p.from_id), to_obj_nodes.get(&p.to_id))
                {
                    let mv_idx = object_moves.len();
                    move_idx_by_from.insert(p.from_id.clone(), mv_idx);
                    move_idx_by_to.insert(p.to_id.clone(), mv_idx);
                    object_moves.push(PlannedObjectMove {
                        same: p.same,
                        from_frame: p.from_frame,
                        to_frame: p.to_frame,
                        from_node: from_node.clone(),
                        to_node: to_node.clone(),
                    });
                }
            }
        }

        let mut unmatched_from = Vec::new();
        let mut unmatched_to = Vec::new();
        let mut from_slots = Vec::with_capacity(from_obj_order.len());
        let mut to_slots = Vec::with_capacity(to_obj_order.len());
        let mut text_moves = Vec::new();
        let mut unmatched_text_from = Vec::new();
        let mut unmatched_text_to = Vec::new();

        if matching.is_object() {
            for id in &from_obj_order {
                if let Some(&mv_idx) = move_idx_by_from.get(id) {
                    from_slots.push(DrawSlot::ObjectMove(mv_idx));
                } else if !paired_from.contains(id) {
                    if let Some(node) = from_obj_nodes.get(id) {
                        let u_idx = unmatched_from.len();
                        unmatched_from.push(node.clone());
                        from_slots.push(DrawSlot::UnmatchedFrom(u_idx));
                    }
                }
            }
            for id in &to_obj_order {
                if let Some(&mv_idx) = move_idx_by_to.get(id) {
                    to_slots.push(DrawSlot::ObjectMove(mv_idx));
                } else if !paired_to.contains(id) {
                    if let Some(node) = to_obj_nodes.get(id) {
                        let u_idx = unmatched_to.len();
                        unmatched_to.push(node.clone());
                        to_slots.push(DrawSlot::UnmatchedTo(u_idx));
                    }
                }
            }
        } else {
            let mut from_units = Vec::new();
            for id in &from_obj_order {
                if let Some(&mv_idx) = move_idx_by_from.get(id) {
                    from_slots.push(DrawSlot::ObjectMove(mv_idx));
                    continue;
                }
                if paired_from.contains(id) {
                    continue;
                }
                let Some(node) = from_obj_nodes.get(id) else { continue };
                if from_text_ids.contains(id) {
                    let (units, chrome) = extract_text_units_and_chrome(id, node, matching);
                    from_units.extend(units);
                    if let Some(bg_node) = chrome {
                        let u_idx = unmatched_from.len();
                        unmatched_from.push(bg_node);
                        from_slots.push(DrawSlot::UnmatchedFrom(u_idx));
                    }
                } else {
                    let u_idx = unmatched_from.len();
                    unmatched_from.push(node.clone());
                    from_slots.push(DrawSlot::UnmatchedFrom(u_idx));
                }
            }

            let mut to_units = Vec::new();
            for id in &to_obj_order {
                if let Some(&mv_idx) = move_idx_by_to.get(id) {
                    to_slots.push(DrawSlot::ObjectMove(mv_idx));
                    continue;
                }
                if paired_to.contains(id) {
                    continue;
                }
                let Some(node) = to_obj_nodes.get(id) else { continue };
                if to_text_ids.contains(id) {
                    let (units, chrome) = extract_text_units_and_chrome(id, node, matching);
                    to_units.extend(units);
                    if let Some(bg_node) = chrome {
                        let u_idx = unmatched_to.len();
                        unmatched_to.push(bg_node);
                        to_slots.push(DrawSlot::UnmatchedTo(u_idx));
                    }
                } else {
                    let u_idx = unmatched_to.len();
                    unmatched_to.push(node.clone());
                    to_slots.push(DrawSlot::UnmatchedTo(u_idx));
                }
            }

            let from_refs: Vec<TextUnitRef> = from_units
                .iter()
                .map(|u| TextUnitRef { key: u.key.clone(), group: u.group.clone(), box_: Some(u.box_) })
                .collect();
            let to_refs: Vec<TextUnitRef> = to_units
                .iter()
                .map(|u| TextUnitRef { key: u.key.clone(), group: u.group.clone(), box_: Some(u.box_) })
                .collect();
            let unit_pairs = match_units(&from_refs, &to_refs);

            let mut paired_from_u = vec![false; from_units.len()];
            let mut paired_to_u = vec![false; to_units.len()];
            for (i, j) in unit_pairs {
                paired_from_u[i] = true;
                paired_to_u[j] = true;
                text_moves.push(PlannedTextMove {
                    from_box: from_units[i].box_,
                    to_box: to_units[j].box_,
                    from_color: from_units[i].primary_color,
                    to_pieces: to_units[j].pieces.clone(),
                });
            }
            for (i, u) in from_units.into_iter().enumerate() {
                if !paired_from_u[i] {
                    unmatched_text_from.extend(u.pieces);
                }
            }
            for (j, u) in to_units.into_iter().enumerate() {
                if !paired_to_u[j] {
                    unmatched_text_to.extend(u.pieces);
                }
            }
        }

        Self {
            size: to_scene.size,
            fonts,
            fade_unmatched,
            from_bg,
            to_bg,
            unmatched_from,
            unmatched_to,
            object_moves,
            from_slots,
            to_slots,
            text_moves,
            unmatched_text_from,
            unmatched_text_to,
        }
    }

    /// Собрать векторную сцену для кадра перехода в доле времени `raw_progress ∈ [0..1]`.
    pub(super) fn compose_scene(&self, raw_progress: f32) -> Scene {
        let t = raw_progress.clamp(0.0, 1.0);
        let p = magic_ease(t);
        let vanish_op = unmatched_vanish_opacity(self.fade_unmatched, t);
        let appear_op = unmatched_appear_opacity(self.fade_unmatched, t);

        let mut nodes = Vec::new();

        // 1. Фон: старый лежит снизу, новый наплывает поверх за весь путь (как в show/stage.ts).
        nodes.extend(self.from_bg.iter().cloned());
        if p > 0.001 && !self.to_bg.is_empty() {
            nodes.push(Node::Group(GroupNode {
                opacity: p,
                children: self.to_bg.clone(),
                ..Default::default()
            }));
        }

        // 2. Объекты в Z-порядке активного слайда: при t <= 0.5 видны только `unmatched_from`
        //    (порядок исходного слайда), при t > 0.5 — только `unmatched_to` (порядок целевого).
        //    Окна [0..1/3] и [2/3..1] не пересекаются, поэтому несопоставленные объекты не «выпрыгивают»
        //    наверх в конце перехода и не проваливаются под общие.
        let active_slots = if t <= 0.5 { &self.from_slots } else { &self.to_slots };
        for &slot in active_slots {
            match slot {
                DrawSlot::UnmatchedFrom(idx) => {
                    if vanish_op > 0.001 {
                        nodes.push(Node::Group(GroupNode {
                            opacity: vanish_op,
                            children: vec![self.unmatched_from[idx].clone()],
                            ..Default::default()
                        }));
                    }
                }
                DrawSlot::UnmatchedTo(idx) => {
                    if appear_op > 0.001 {
                        nodes.push(Node::Group(GroupNode {
                            opacity: appear_op,
                            children: vec![self.unmatched_to[idx].clone()],
                            ..Default::default()
                        }));
                    }
                }
                DrawSlot::ObjectMove(idx) => {
                    let mv = &self.object_moves[idx];
                    if mv.same {
                        let tr = interpolate_frame_transform(&mv.to_frame, &mv.from_frame, &mv.to_frame, p);
                        nodes.push(Node::Group(GroupNode {
                            transform: tr,
                            opacity: 1.0,
                            children: vec![mv.to_node.clone()],
                            ..Default::default()
                        }));
                    } else {
                        if 1.0 - p > 0.001 {
                            let tr_from =
                                interpolate_frame_transform(&mv.from_frame, &mv.from_frame, &mv.to_frame, p);
                            nodes.push(Node::Group(GroupNode {
                                transform: tr_from,
                                opacity: 1.0 - p,
                                children: vec![mv.from_node.clone()],
                                ..Default::default()
                            }));
                        }
                        if p > 0.001 {
                            let tr_to =
                                interpolate_frame_transform(&mv.to_frame, &mv.from_frame, &mv.to_frame, p);
                            nodes.push(Node::Group(GroupNode {
                                transform: tr_to,
                                opacity: p,
                                children: vec![mv.to_node.clone()],
                                ..Default::default()
                            }));
                        }
                    }
                }
            }
        }

        // 3. Несопоставленные единицы текста («По словам» / «По символам»).
        if vanish_op > 0.001 && !self.unmatched_text_from.is_empty() {
            let mut children = Vec::with_capacity(self.unmatched_text_from.len());
            for piece in &self.unmatched_text_from {
                children.push(Node::Group(GroupNode {
                    transform: piece.transform,
                    opacity: piece.opacity * vanish_op,
                    children: vec![Node::Glyphs(piece.run.clone())],
                    ..Default::default()
                }));
            }
            nodes.push(Node::Group(GroupNode { children, ..Default::default() }));
        }
        if appear_op > 0.001 && !self.unmatched_text_to.is_empty() {
            let mut children = Vec::with_capacity(self.unmatched_text_to.len());
            for piece in &self.unmatched_text_to {
                children.push(Node::Group(GroupNode {
                    transform: piece.transform,
                    opacity: piece.opacity * appear_op,
                    children: vec![Node::Glyphs(piece.run.clone())],
                    ..Default::default()
                }));
            }
            nodes.push(Node::Group(GroupNode { children, ..Default::default() }));
        }

        // 4. Общие слова или символы: едут, масштабируются по высоте и плавно меняют цвет.
        for tm in &self.text_moves {
            let s_start = if tm.to_box.height > 1e-4 { tm.from_box.height / tm.to_box.height } else { 1.0 };
            let s = s_start + (1.0 - s_start) * p;
            let cx = tm.from_box.cx() + (tm.to_box.cx() - tm.from_box.cx()) * p;
            let cy = tm.from_box.cy() + (tm.to_box.cy() - tm.from_box.cy()) * p;
            let move_tr = Transform::translate(-tm.to_box.cx(), -tm.to_box.cy())
                .then(&Transform { a: s, d: s, ..Transform::IDENTITY })
                .then(&Transform::translate(cx, cy));

            let mut children = Vec::with_capacity(tm.to_pieces.len());
            for piece in &tm.to_pieces {
                let mut run = piece.run.clone();
                if run.color != tm.from_color {
                    run.color = lerp_color(tm.from_color, run.color, p);
                }
                children.push(Node::Group(GroupNode {
                    transform: piece.transform,
                    opacity: piece.opacity,
                    children: vec![Node::Glyphs(run)],
                    ..Default::default()
                }));
            }
            nodes.push(Node::Group(GroupNode {
                transform: move_tr,
                opacity: 1.0,
                children,
                ..Default::default()
            }));
        }

        Scene { size: self.size, fonts: self.fonts.clone(), nodes }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mk_model::{Fill, LayoutId, PlaceholderKind, ShapeGeometry, SlideId};

    fn shape_obj(id: &str, frame: Frame, color: Color, opacity: f64, ph: Option<PlaceholderKind>) -> SlideObject {
        let mut obj = SlideObject::shape(frame, ShapeGeometry::Rectangle, Fill::solid(color));
        obj.id = ObjectId(id.into());
        obj.opacity = opacity;
        obj.placeholder = ph;
        obj
    }

    fn slide_with(id: &str, objects: Vec<SlideObject>) -> Slide {
        let mut s = Slide::new(LayoutId("blank".into()));
        s.id = SlideId(id.into());
        s.objects = objects;
        s
    }

    #[test]
    fn match_objects_follows_id_content_placeholder_priority() {
        let f1 = Frame::new(10.0, 20.0, 100.0, 50.0);
        let f2 = Frame::new(200.0, 300.0, 150.0, 80.0);
        let red = Color::rgb(220, 40, 40);
        let blue = Color::rgb(40, 80, 220);

        let from = slide_with(
            "s1",
            vec![
                shape_obj("same-id", f1, red, 1.0, None),
                shape_obj("dup-a", f1, blue, 1.0, None),
                shape_obj("ph-a", f1, red, 1.0, Some(PlaceholderKind::Title)),
            ],
        );
        let to = slide_with(
            "s2",
            vec![
                shape_obj("same-id", f2, blue, 0.5, None),
                shape_obj("dup-b", f2, blue, 1.0, None),
                shape_obj("ph-b", f2, Color::rgb(10, 200, 10), 1.0, Some(PlaceholderKind::Title)),
            ],
        );

        let pairs = match_objects(&from, &to, TextUnit::Object);
        assert_eq!(pairs.len(), 3);
        assert_eq!(pairs[0].from_id.0, "same-id");
        assert_eq!(pairs[0].to_id.0, "same-id");
        assert!(!pairs[0].same, "opacity and color changed");

        assert_eq!(pairs[1].from_id.0, "dup-a");
        assert_eq!(pairs[1].to_id.0, "dup-b");
        assert!(pairs[1].same, "same content and style");

        assert_eq!(pairs[2].from_id.0, "ph-a");
        assert_eq!(pairs[2].to_id.0, "ph-b");
        assert!(!pairs[2].same, "different color in placeholder");
    }

    #[test]
    fn match_units_prefers_contiguous_runs_and_handles_anagrams() {
        let mk = |chars: &str, group: &str, x0: f32| -> Vec<TextUnitRef> {
            chars
                .chars()
                .enumerate()
                .map(|(i, c)| TextUnitRef {
                    key: c.to_string(),
                    group: group.into(),
                    box_: Some(UnitBox { x: x0 + i as f32 * 40.0, y: 100.0, width: 36.0, height: 60.0 }),
                })
                .collect()
        };
        let from = mk("LISTEN", "w0", 100.0);
        let to = mk("SILENT", "w1", 500.0);
        let pairs = match_units(&from, &to);
        assert_eq!(pairs.len(), 6, "all 6 letters of LISTEN → SILENT must match");
        for &(i, j) in &pairs {
            assert_eq!(from[i].key, to[j].key);
        }

        // Общий кусок подряд внутри слова выигрывает у одиночных совпадений.
        let from2 = mk("ABXY", "g1", 0.0);
        let to2 = mk("XYAB", "g2", 0.0);
        let pairs2 = match_units(&from2, &to2);
        assert_eq!(pairs2, vec![(0, 2), (1, 3), (2, 0), (3, 1)]);
    }

    #[test]
    fn unmatched_timings_and_frame_morph_endpoints_are_exact() {
        // Кривая Keynote 14.5 ease-in-out: симметрична вокруг (0.5, 0.5).
        assert!((magic_ease(0.30) - 0.187).abs() < 0.003);
        assert!((magic_ease(0.50) - 0.500).abs() < 1e-4);
        assert!((magic_ease(0.70) - 0.813).abs() < 0.003);

        // Несопоставленные в Keynote 14.5: уход [0..1/3], приход [2/3..1].
        assert!((unmatched_vanish_opacity(true, 0.0) - 1.0).abs() < 1e-6);
        assert!((unmatched_vanish_opacity(true, 1.0 / 6.0) - 0.5).abs() < 1e-3);
        assert_eq!(unmatched_vanish_opacity(true, 0.35), 0.0);
        assert_eq!(unmatched_vanish_opacity(false, 0.01), 0.0);

        assert_eq!(unmatched_appear_opacity(true, 0.65), 0.0);
        assert!((unmatched_appear_opacity(true, 5.0 / 6.0) - 0.5).abs() < 1e-3);
        assert!((unmatched_appear_opacity(true, 1.0) - 1.0).abs() < 1e-6);
        assert_eq!(unmatched_appear_opacity(false, 0.99), 0.0);
        assert_eq!(unmatched_appear_opacity(false, 1.0), 1.0);

        let a = Frame { x: 100.0, y: 150.0, width: 200.0, height: 100.0, rotation: 0.0 };
        let b = Frame { x: 600.0, y: 400.0, width: 400.0, height: 200.0, rotation: 45.0 };

        // Нарисованный в `to` при p=0 должен попасть в центр `from`, при p=1 — в центр `to`.
        let t0 = interpolate_frame_transform(&b, &a, &b, 0.0);
        let (x0, y0) = t0.apply(800.0, 500.0);
        assert!((x0 - 200.0).abs() < 1e-3 && (y0 - 200.0).abs() < 1e-3);

        let t1 = interpolate_frame_transform(&b, &a, &b, 1.0);
        let (x1, y1) = t1.apply(800.0, 500.0);
        assert!((x1 - 800.0).abs() < 1e-3 && (y1 - 500.0).abs() < 1e-3);
    }

    #[test]
    fn magic_move_curve_matches_transition_curves_fixture() {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct MagicMoveFixture {
            bezier: [f32; 4],
            ease_points: Vec<[f32; 2]>,
            unmatched_vanish_points: Vec<[f32; 2]>,
            unmatched_appear_points: Vec<[f32; 2]>,
        }
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct RootFixture {
            magic_move_keynote145: MagicMoveFixture,
        }

        let raw = include_str!("../../tests/fixtures/transition_curves.json");
        let root: RootFixture = serde_json::from_str(raw).expect("valid transition_curves.json");
        let mm = root.magic_move_keynote145;
        assert_eq!(mm.bezier, [0.42, 0.0, 0.58, 1.0]);
        for [t, expected] in mm.ease_points {
            let got = magic_ease(t);
            assert!((got - expected).abs() < 1e-3, "ease({t}): got={got}, expected={expected}");
        }
        for [t, expected] in mm.unmatched_vanish_points {
            let got = unmatched_vanish_opacity(true, t);
            assert!((got - expected).abs() < 1e-3, "vanish({t}): got={got}, expected={expected}");
        }
        for [t, expected] in mm.unmatched_appear_points {
            let got = unmatched_appear_opacity(true, t);
            assert!((got - expected).abs() < 1e-3, "appear({t}): got={got}, expected={expected}");
        }
    }

    #[test]
    fn compose_scene_preserves_slide_z_order_for_unmatched_and_matched() {
        let mut s1 = Slide::new(LayoutId("blank".into()));
        let mut s2 = Slide::new(LayoutId("blank".into()));
        let f = Frame::new(100.0, 100.0, 200.0, 200.0);
        let shared1 = shape_obj("shared", f, Color::rgb(30, 120, 240), 1.0, None);
        let old_top = shape_obj("old-top", f, Color::rgb(230, 40, 40), 1.0, None);
        let shared2 = shape_obj("shared", f, Color::rgb(30, 120, 240), 1.0, None);
        let new_top = shape_obj("new-top", f, Color::rgb(30, 200, 80), 1.0, None);
        s1.objects = vec![shared1.clone(), old_top.clone()];
        s2.objects = vec![shared2.clone(), new_top.clone()];

        let make_scene = |ids: &[&str]| Scene {
            size: mk_model::Size::new(1920.0, 1080.0),
            fonts: Vec::new(),
            nodes: ids
                .iter()
                .map(|id| {
                    Node::Group(GroupNode {
                        object: Some(ObjectId((*id).into())),
                        ..Default::default()
                    })
                })
                .collect(),
        };
        let from_scene = make_scene(&["shared", "old-top"]);
        let to_scene = make_scene(&["shared", "new-top"]);
        let plan = MagicMovePlan::prepare(&s1, &s2, &from_scene, &to_scene, true, TextUnit::Object);

        let top_ids = |scene: &Scene| -> Vec<String> {
            scene
                .nodes
                .iter()
                .filter_map(|n| match n {
                    Node::Group(g) => g.children.first().and_then(|c| match c {
                        Node::Group(inner) => inner.object.as_ref().map(|id| id.0.clone()),
                        _ => None,
                    }),
                    _ => None,
                })
                .collect()
        };

        // При t=0.15 порядок исходного слайда: `old-top` остаётся ПОВЕРХ `shared`.
        assert_eq!(top_ids(&plan.compose_scene(0.15)), vec!["shared", "old-top"]);
        // При t=0.90 порядок целевого слайда: `new-top` остаётся ПОВЕРХ `shared`.
        assert_eq!(top_ids(&plan.compose_scene(0.90)), vec!["shared", "new-top"]);
    }
}
