//! Динамический фон: рисунок по цветам и ручкам образца и его движение.
//! Первый кадр — обычные узлы сцены (их рисуют окно, PNG, PDF); движение —
//! `Drift` групп, его исполняет только SVG (своя CSS-анимация). Каждый
//! движущийся рисунок повторяется с периодом сдвига, поэтому цикл идёт без шва.
use std::f32::consts::TAU;

use mk_model::{Color, DynamicStyle, Fill, GradientStop};

use crate::scene::*;

/// Длительность цикла при скорости `speed` (0..=100), секунды; `None` — стоит.
fn cycle_seconds(speed: f64, factor: f32) -> Option<f32> {
    (speed.is_finite() && speed > 0.0).then(|| (1200.0 / speed.min(100.0)) as f32 / factor)
}

/// Ручка вида: заданное значение или значение вида по умолчанию.
fn knob(v: Option<f64>, default: f64) -> f32 {
    v.filter(|v| v.is_finite()).unwrap_or(default) as f32
}

pub(crate) fn dynamic_nodes(fill: &Fill, path: &PathData, w: f32, h: f32) -> Vec<Node> {
    let Fill::Dynamic { style, stops, angle, scale, speed, motion, height, peaks, amplitude, wavelength, complexity, frequency, pattern, background } = fill else {
        return Vec::new();
    };
    if stops.is_empty() {
        return Vec::new();
    }
    let mut stops = stops.clone();
    stops.sort_by(|a, b| a.offset.total_cmp(&b.offset));
    let scale = if scale.is_finite() && *scale > 0.05 { *scale as f32 } else { 1.0 };
    let children = match style {
        DynamicStyle::Blur => blur(&stops, *angle as f32, scale, *speed, w, h),
        DynamicStyle::Mountains => {
            // «Движение» задаёт и скорость (модуль), и направление (знак); без него — «Скорость» влево.
            let (pace, dir) = match motion {
                Some(m) if m.is_finite() => (m.abs(), if *m < 0.0 { -1.0 } else { 1.0 }),
                _ => (*speed, -1.0),
            };
            let shape = Ridge { height: knob(*height, 3.0), peaks: knob(*peaks, 1.5), sharp: motion.is_some() };
            mountains(&stops, shape, pace, dir, w, h)
        }
        DynamicStyle::Waves => waves(&stops, background.unwrap_or(stops[0].color), knob(*amplitude, 2.0), knob(*wavelength, 4.0), *speed, w, h),
        DynamicStyle::Flow => flow(&stops, knob(*complexity, 3.0), knob(*frequency, 2.0), *speed, w, h),
        DynamicStyle::Drops => drops(&stops, knob(*complexity, 4.0), knob(*pattern, 5.0), *speed, w, h),
    };
    vec![Node::Group(GroupNode { clip: Some(path.clone()), children, ..Default::default() })]
}

fn solid(path: PathData, color: Color) -> Node {
    Node::Path(PathNode { path, fill: Some(Paint::Solid(color)), stroke: None })
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color::rgba(l(a.r, b.r), l(a.g, b.g), l(a.b, b.b), l(a.a, b.a))
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color::rgba(c.r, c.g, c.b, (a.clamp(0.0, 1.0) * c.a as f32).round() as u8)
}

/// Цвет образца в точке `t` (0..=1) — как у градиента.
fn color_at(stops: &[GradientStop], t: f64) -> Color {
    let first = &stops[0];
    if t <= first.offset {
        return first.color;
    }
    for pair in stops.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if t <= b.offset {
            let span = (b.offset - a.offset).max(1e-9);
            return mix(a.color, b.color, ((t - a.offset) / span) as f32);
        }
    }
    stops[stops.len() - 1].color
}

/// Детерминированный «случайный» ряд 0..1 — одинаковый кадр при каждом рисовании.
fn noise(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.0
}

/// Группа, плывущая на `dx, dy` за цикл.
fn drifting(children: Vec<Node>, dx: f32, dy: f32, seconds: Option<f32>) -> Node {
    Node::Group(GroupNode { drift: seconds.map(|seconds| Drift { dx, dy, seconds }), children, ..Default::default() })
}

/// Переливы: полосы цветов туда и обратно (цикл без шва) вдоль угла Keynote
/// (против часовой стрелки), плывут вдоль него на один цикл.
fn blur(stops: &[GradientStop], angle: f32, scale: f32, speed: f64, w: f32, h: f32) -> Vec<Node> {
    let diag = (w * w + h * h).sqrt();
    let span = diag * scale; // от первого цвета до последнего
    let period = 2.0 * span;
    let (cx, cy) = (w / 2.0, h / 2.0);
    let (x0, x1) = (cx - diag / 2.0 - period, cx + diag / 2.0);
    let width = x1 - x0;
    // Абсолютные точки цикла: вперёд по образцу, затем назад.
    let cycle: Vec<(f32, Color)> = stops
        .iter()
        .map(|s| (s.offset as f32 * span, s.color))
        .chain(stops.iter().rev().skip(1).map(|s| (period - s.offset as f32 * span, s.color)))
        .collect();
    // Первый кадр как у Keynote: в середине слайда — переход между 4-м и 5-м цветом радуги (0,7 пути).
    let phase = 0.7 * span - (cx - x0);
    let mut abs = Vec::new();
    let mut base = -2.0 * period;
    while base - period < width {
        for (o, c) in &cycle {
            let x = base + o - phase;
            if (-period..=width + period).contains(&x) {
                abs.push((x, *c));
            }
        }
        base += period;
    }
    let grad: Vec<(f32, Color)> = abs.iter().map(|(x, c)| (x / width, *c)).collect();
    let band = Node::Path(PathNode {
        path: PathData::rect(x0, cy - diag / 2.0, width, diag),
        fill: Some(Paint::LinearGradient { x1: x0, y1: cy, x2: x1, y2: cy, stops: grad }),
        stroke: None,
    });
    let moving = drifting(vec![band], period, 0.0, cycle_seconds(speed, 1.0));
    vec![Node::Group(GroupNode { transform: Transform::rotate_about(-angle, cx, cy), children: vec![moving], ..Default::default() })]
}

/// Форма гребней: «Высота» и «Пики» (0..=10 у Keynote); `sharp` — чёткие слои («Движение»), иначе мягкие.
#[derive(Clone, Copy)]
struct Ridge {
    height: f32,
    peaks: f32,
    sharp: bool,
}

/// Горы: небо первого цвета, слои гор остальных цветов (дальние выше и
/// медленнее). Слой залит сверху вниз от своего цвета к более тёмному —
/// так горы выглядят объёмными; мягкие горы растворяются кверху.
fn mountains(stops: &[GradientStop], ridge: Ridge, pace: f64, dir: f32, w: f32, h: f32) -> Vec<Node> {
    let sky = stops[0].color;
    let mut out = vec![solid(PathData::rect(0.0, 0.0, w, h), sky)];
    let layers = &stops[1..];
    let n = layers.len().max(1) as f32;
    let rough = (ridge.peaks / 10.0).clamp(0.0, 1.0);
    let lift = ridge.height.clamp(0.0, 10.0);
    for (i, stop) in layers.iter().enumerate() {
        let k = i as f32 / n; // 0 — самый дальний
        let period = w * (1.6 - 0.35 * k);
        let base = h * (0.84 + 0.12 * k) - h * 0.065 * lift * (1.0 - 0.35 * k);
        let amp = h * (0.04 + 0.022 * lift) * (1.0 - 0.3 * k);
        let phase = 1.7 * i as f32 + 0.4;
        let top_of = |x: f32| {
            let t = TAU * x / period;
            let smooth = 0.55 * (t + phase).sin() + 0.3 * (2.0 * t + 2.3 * phase).sin() + 0.15 * (3.0 * t + phase).sin();
            let jag = 0.35 * (5.0 * t + 3.1 * phase).sin() + 0.22 * (8.0 * t + phase).sin() + 0.12 * (13.0 * t + 0.7 * phase).sin();
            base - amp * (smooth + 0.5 * rough * jag)
        };
        let step = 6.0;
        let mut els = vec![PathEl::MoveTo(0.0, h)];
        let mut x = 0.0;
        let end = w + period + step;
        let mut peak = f32::MAX;
        while x <= end {
            let y = top_of(x);
            peak = peak.min(y);
            els.push(PathEl::LineTo(x, y));
            x += step;
        }
        els.push(PathEl::LineTo(x - step, h));
        els.push(PathEl::Close);
        let color = stop.color;
        let shade = mix(color, Color::BLACK, 0.28);
        let stops = if ridge.sharp {
            vec![(0.0, mix(color, Color::WHITE, 0.08)), (0.45, color), (1.0, shade)]
        } else {
            vec![(0.0, with_alpha(color, 0.0)), (0.22, with_alpha(color, 0.85)), (0.5, color), (1.0, shade)]
        };
        let hill = Node::Path(PathNode { path: PathData(els), fill: Some(Paint::LinearGradient { x1: 0.0, y1: peak, x2: 0.0, y2: h, stops }), stroke: None });
        // Слой плывёт на свой период (без шва): начало рисунка — на `-period` при движении вправо.
        let shift = if dir > 0.0 { -period } else { 0.0 };
        let placed = Node::Group(GroupNode { transform: Transform::translate(shift, 0.0), children: vec![hill], ..Default::default() });
        out.push(drifting(vec![placed], dir * period, 0.0, cycle_seconds(pace, 1.0 + k)));
    }
    out
}

/// Волны: цвет фона, поверх — полупрозрачные полосы волн цветов образца
/// (ближние ниже и быстрее); «Амплитуда» — высота волн, «Длина волны» — их ширина.
fn waves(stops: &[GradientStop], background: Color, amplitude: f32, wavelength: f32, speed: f64, w: f32, h: f32) -> Vec<Node> {
    let mut out = vec![solid(PathData::rect(0.0, 0.0, w, h), background)];
    let amp = h * 0.034 * amplitude.clamp(0.0, 10.0);
    let lambda = w * (wavelength.clamp(0.3, 10.0) / 4.0);
    let n = stops.len();
    for (i, stop) in stops.iter().enumerate() {
        let k = i as f32 / n.max(1) as f32;
        let base = h * (0.6 + 0.3 * k);
        let phase = 2.1 * i as f32;
        let crest = |x: f32| {
            let t = TAU * x / lambda;
            base - amp * (0.75 * (t + phase).sin() + 0.25 * (2.0 * t + 1.3 * phase).sin())
        };
        // Края мягкие, как у Keynote: дальние полосы размыты сильнее ближних.
        let soft = h * (0.03 * (1.0 - k).powf(1.5) + 0.002);
        let bottom = h + 3.0 * soft; // низ полосы за краем слайда: размытие его не высветляет
        let step = 6.0;
        let mut els = vec![PathEl::MoveTo(-lambda, bottom)];
        let mut x = -lambda;
        let mut top = f32::MAX;
        while x <= w + lambda + step {
            let y = crest(x);
            top = top.min(y);
            els.push(PathEl::LineTo(x, y));
            x += step;
        }
        els.push(PathEl::LineTo(x - step, bottom));
        els.push(PathEl::Close);
        let c = stop.color;
        let paint = Paint::LinearGradient { x1: 0.0, y1: top, x2: 0.0, y2: h, stops: vec![(0.0, with_alpha(mix(c, Color::WHITE, 0.1), 0.7)), (1.0, with_alpha(mix(c, Color::BLACK, 0.15), 0.85))] };
        let band = Node::Path(PathNode { path: PathData(els), fill: Some(paint), stroke: None });
        let band = Node::Group(GroupNode { blur: 2.0 * soft, children: vec![band], ..Default::default() });
        out.push(drifting(vec![band], lambda, 0.0, cycle_seconds(speed, 1.0 + 0.35 * k)));
    }
    out
}

/// Круглое пятно с мягким краем: цвет в середине уходит в прозрачность.
fn glow(cx: f32, cy: f32, r: f32, color: Color) -> Node {
    let mut els = vec![PathEl::MoveTo(cx - r, cy - r)];
    els.extend([PathEl::LineTo(cx + r, cy - r), PathEl::LineTo(cx + r, cy + r), PathEl::LineTo(cx - r, cy + r), PathEl::Close]);
    let stops = vec![(0.0, color), (0.45, with_alpha(color, 0.7)), (1.0, with_alpha(color, 0.0))];
    Node::Path(PathNode { path: PathData(els), fill: Some(Paint::RadialGradient { cx, cy, r, stops }), stroke: None })
}

/// Переливы («Сложность», «Частота»): основа — градиент цветов образца по
/// диагонали, поверх — размытые пятна тех же цветов, плывущие вбок.
/// «Сложность» — сколько пятен, «Частота» — насколько они мелкие.
fn flow(stops: &[GradientStop], complexity: f32, frequency: f32, speed: f64, w: f32, h: f32) -> Vec<Node> {
    let grad: Vec<(f32, Color)> = stops.iter().map(|s| (s.offset as f32, s.color)).collect();
    let mut out = vec![Node::Path(PathNode { path: PathData::rect(0.0, 0.0, w, h), fill: Some(Paint::LinearGradient { x1: 0.0, y1: h, x2: w, y2: 0.0, stops: grad }), stroke: None })];
    let count = (complexity.clamp(1.0, 10.0).round() as u32) + 2;
    let radius = h * (0.9 / frequency.clamp(0.5, 10.0).sqrt());
    let tile = w * 1.5;
    let mut blobs = Vec::new();
    for i in 0..count {
        let x = tile * noise(i, 11);
        let y = h * (0.1 + 0.8 * noise(i, 23));
        let r = radius * (0.6 + 0.6 * noise(i, 37));
        let c = with_alpha(color_at(stops, noise(i, 41) as f64), 0.75);
        // Пятно и его копии через период — рисунок без шва.
        for copy in [-1.0, 0.0, 1.0] {
            blobs.push(glow(x + copy * tile, y, r, c));
        }
    }
    out.push(drifting(blobs, -tile, 0.0, cycle_seconds(speed, 0.6)));
    out
}

/// Капля: круг с волнистым краем.
fn blob(cx: f32, cy: f32, r: f32, wobble: f32, seed: u32) -> PathData {
    let (p1, p2) = (TAU * noise(seed, 3), TAU * noise(seed, 5));
    let n = 48;
    let mut els = Vec::with_capacity(n + 2);
    for i in 0..n {
        let a = TAU * i as f32 / n as f32;
        let rr = r * (1.0 + wobble * (0.6 * (3.0 * a + p1).sin() + 0.4 * (5.0 * a + p2).sin()));
        let (x, y) = (cx + rr * a.cos(), cy + rr * a.sin());
        els.push(if i == 0 { PathEl::MoveTo(x, y) } else { PathEl::LineTo(x, y) });
    }
    els.push(PathEl::Close);
    PathData(els)
}

/// Капли («Сложность», «Узор»): фон первого цвета, поверх — крупные капли
/// остальных цветов со светлой серединой и тёмным краем (объём), всплывающие
/// вверх. «Сложность» — сколько капель, «Узор» — насколько волнист их край и мелки они.
fn drops(stops: &[GradientStop], complexity: f32, pattern: f32, speed: f64, w: f32, h: f32) -> Vec<Node> {
    let mut out = vec![solid(PathData::rect(0.0, 0.0, w, h), stops[0].color)];
    let palette: Vec<Color> = if stops.len() > 1 { stops[1..].iter().map(|s| s.color).collect() } else { vec![stops[0].color] };
    let count = 3 + (complexity.clamp(0.0, 10.0) * 1.6).round() as u32;
    let pattern = pattern.clamp(0.0, 10.0);
    let base_r = h * (0.36 - 0.018 * pattern);
    let wobble = 0.08 + 0.022 * pattern;
    let tile = h * 1.2;
    let mut shapes = Vec::new();
    for i in 0..count {
        let c = palette[i as usize % palette.len()];
        let x = w * (-0.1 + 1.2 * noise(i, 7));
        let y = tile * noise(i, 13);
        let r = base_r * (0.6 + 0.8 * noise(i, 17));
        let paint = Paint::RadialGradient {
            cx: x - r * 0.25,
            cy: y - r * 0.25,
            r: r * 1.35,
            stops: vec![(0.0, mix(c, Color::WHITE, 0.06)), (0.55, c), (0.85, c), (1.0, mix(c, Color::BLACK, 0.12))],
        };
        for copy in [-1.0, 0.0, 1.0] {
            let dy = copy * tile;
            let mut p = paint.clone();
            if let Paint::RadialGradient { cy, .. } = &mut p {
                *cy += dy;
            }
            shapes.push(Node::Path(PathNode { path: blob(x, y + dy, r, wobble, i), fill: Some(p), stroke: None }));
        }
    }
    out.push(drifting(shapes, 0.0, -tile, cycle_seconds(speed, 0.5)));
    out
}
