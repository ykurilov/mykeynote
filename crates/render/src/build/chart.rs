//! Диаграмма объекта: оси, сетка, столбцы, полосы, линии, области, круговая
//! и кольцевая, подписи категорий и легенда. Как в Keynote, область построения —
//! вся рамка объекта; подписи значений и категорий, названия осей и легенда — за рамкой.
//! Вкладка «Оси»: масштаб и формат значений, подписи, сетка, линии и названия осей;
//! вкладка «Серии»: подписи значений у столбцов и точек.
use mk_model::*;

use super::Ctx;
use crate::scene::*;

/// Кегль подписей осей и легенды (замер s37: «Апрель» и цифры оси у Keynote в 1,22 раза шире, чем при 28).
const LABEL_SIZE: f64 = 34.0;
/// Промежуток от области построения до подписей слева (s37).
const SIDE_GAP: f32 = 24.0;
/// Подписи под областью построения ниже на столько (s37).
const BELOW_DROP: f32 = 16.0;
/// Высота строки подписи.
const LABEL_H: f32 = 44.0;
/// Ширина подписей значений слева.
const VALUE_W: f32 = 96.0;
/// Кегль меток значений столбцов: цифры у Keynote в 1,48 раза выше цифр осей (s43).
const VALUE_LABEL_SIZE: f64 = 50.0;
/// Верх цифр метки «Сверху» ниже края столбца на столько (s43); так же отступают «Снизу» от основания.
const VALUE_LABEL_INSET: f32 = 15.0;
/// Метка «Снаружи» отступает от края столбца на столько.
const VALUE_LABEL_OUTSET: f32 = 8.0;
/// Шаг строк метки доли в долях кегля (s48: «Сентябрь» и «7 %» — 59 при кегле 50).
const PIE_LABEL_LINE: f32 = 1.18;
/// Отступ линии выноски от края доли и от метки в долях кегля меток (KP54-out130: ~14 пт при 50 пт).
const LEADER_PAD: f32 = 0.28;
/// Высота цифр в долях кегля.
const DIGIT_HEIGHT: f32 = 0.69;
/// Наименьший промежуток между пунктами легенды (s43: у круговой из шести пунктов).
const LEGEND_GAP: f32 = 105.0;
/// Легенда Keynote стоит на столько левее середины рамки (s42, s43).
const LEGEND_SHIFT: f32 = 41.0;
/// Ширина рамки, на которой замерена легенда (s42).
const LEGEND_FRAME_W: f32 = 1647.0;
/// Середина квадратика — на середине прописных букв имени (над рамкой).
const LEGEND_MID: f32 = -117.7;
/// Шаг строк легенды, когда пункты не входят в одну строку.
const LEGEND_ROW_H: f32 = 56.0;

impl Ctx<'_> {
    pub(super) fn chart(&mut self, c: &ChartObject, w: f32, h: f32) -> Vec<Node> {
        let mut nodes = Vec::new();
        if let Some(bg) = c.look.background {
            nodes.push(solid(PathData::rect(0.0, 0.0, w, h), bg));
        }
        let round = c.kind.round();
        if c.legend {
            let names: Vec<&str> = if round { c.categories.iter().map(String::as_str).collect() } else { c.series.iter().map(|s| s.name.as_str()).collect() };
            nodes.extend(self.legend(c, &names, w));
        }
        if round {
            nodes.extend(self.round_chart(c, w, h));
        } else {
            nodes.extend(self.axis_chart(c, w, h));
        }
        let mut nodes = background_runs(nodes);
        let mut tail = Vec::new();
        if c.look.border {
            tail.push(outline(PathData::rect(0.0, 0.0, w, h), self.theme.palette.text, 1.0));
        }
        if let Some(st) = &c.look.stroke {
            let half = (st.width as f32 / 2.0).min(w.min(h) / 2.0);
            tail.push(outline(PathData::rect(half, half, w - 2.0 * half, h - 2.0 * half), st.color, st.width as f32));
        }
        nodes.extend(background_runs(tail));
        nodes
    }

    fn series_color(&self, c: &ChartObject, i: usize) -> Color {
        c.colors.get(i).copied().unwrap_or_else(|| {
            let colors = self.theme.palette.chart_colors();
            if colors.is_empty() { self.theme.palette.text } else { colors[i % colors.len()] }
        })
    }

    fn label(&mut self, look: &ChartLook, text: &str, align: TextAlign, x: f32, y: f32, w: f32, h: f32) -> Vec<Node> {
        let color = self.theme.palette.text;
        self.styled_label(look, text, align, (x, y, w, h), LABEL_SIZE, color)
    }

    /// Подпись своим кеглем (до «Масштаба шрифта») и цветом.
    fn styled_label(&mut self, look: &ChartLook, text: &str, align: TextAlign, (x, y, w, h): (f32, f32, f32, f32), size: f64, color: Color) -> Vec<Node> {
        let mut content = TextContent::new(TextRole::Body, text);
        content.char_style = CharStyle {
            font_size: Some(size * look.font_scale),
            font_family: look.font_family.clone(),
            bold: look.bold.then_some(true).or_else(|| look.font_weight.map(|w| w >= 600)),
            font_weight: look.font_weight,
            italic: look.italic.then_some(true),
            color: Some(color),
            ..Default::default()
        };
        // Маркер списка из стиля темы подписям не нужен.
        content.paragraph_style = ParagraphStyle { align: Some(align), bullet: Some(Bullet::None), ..Default::default() };
        content.insets = Insets::uniform(0.0);
        content.vertical_align = VerticalAlign::Middle;
        content.autofit = AutoFit::None;
        self.text_wrapping(&content, x, y, w, h, false)
    }

    /// Подпись, повёрнутая на −90° вокруг своей середины (название вертикальной оси).
    fn vertical_label(&mut self, look: &ChartLook, text: &str, cx: f32, cy: f32, len: f32) -> Node {
        let lh = LABEL_H * look.font_scale as f32;
        let children = self.label(look, text, TextAlign::Center, cx - len / 2.0, cy - lh / 2.0, len, lh);
        Node::Group(GroupNode { transform: Transform::rotate_about(-90.0, cx, cy), children, ..Default::default() })
    }

    /// Подпись оси по «Углу метки». Точка (`ax`, `ay`) — у оси: под ней (`below`) или слева.
    /// Горизонтальная подпись — по центру под точкой или справа до точки; повёрнутая
    /// упирается концом в точку и уходит от оси.
    fn axis_label(&mut self, look: &ChartLook, text: &str, angle: LabelAngle, below: bool, ax: f32, ay: f32, len: f32) -> Vec<Node> {
        let k = look.font_scale as f32;
        let lh = LABEL_H * k;
        let deg = angle.degrees();
        if deg == 0.0 {
            return if below {
                self.label(look, text, TextAlign::Center, ax - len / 2.0, ay - 6.0 * k, len, lh)
            } else {
                self.label(look, text, TextAlign::Right, ax - len, ay - lh / 2.0, len, lh)
            };
        }
        let to_right = below && deg > 0.0;
        let (x, align) = if to_right { (ax, TextAlign::Left) } else { (ax - len, TextAlign::Right) };
        let children = self.label(look, text, align, x, ay - lh / 2.0, len, lh);
        vec![Node::Group(GroupNode { transform: Transform::rotate_about(deg, ax, ay), children, ..Default::default() })]
    }

    /// Легенда над рамкой, как у Keynote (замер s42/s43 на рамке 1647 при обычном шрифте): квадратик 32 и 20
    /// до имени (у круговой — кружок 24 и 23), пункты с равными промежутками не меньше 105, строка не уже
    /// половины рамки, середина на 41 левее середины рамки, базовая линия имён на 105 выше рамки.
    /// Размеры идут за кеглем подписей («Масштаб шрифта»), сдвиг — за шириной рамки. Строка не шире рамки:
    /// что не входит, переносится на строки выше.
    fn legend(&mut self, c: &ChartObject, names: &[&str], w: f32) -> Vec<Node> {
        let round = c.kind.round();
        let k = c.look.font_scale as f32;
        let (mark, to_name) = if round { (24.0 * k, 23.0 * k) } else { (32.0 * k, 20.0 * k) };
        let min_gap = LEGEND_GAP * k;
        let shift = LEGEND_SHIFT * w / LEGEND_FRAME_W;
        let row_h = LEGEND_ROW_H * k;
        let widths: Vec<f32> = names.iter().map(|n| text_width(&self.label(&c.look, n, TextAlign::Left, 0.0, 0.0, 10_000.0, LABEL_H))).collect();
        // Пункты по строкам: в строку — сколько входит в рамку при наименьшем промежутке.
        let item = |i: usize| mark + to_name + widths[i];
        let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
        let mut used = 0.0;
        for i in 0..names.len() {
            let row = rows.last_mut().unwrap();
            let need = if row.is_empty() { item(i) } else { used + min_gap + item(i) };
            if !row.is_empty() && need > w {
                rows.push(vec![i]);
                used = item(i);
            } else {
                row.push(i);
                used = need;
            }
        }
        let mut nodes = Vec::new();
        let count = rows.len();
        for (r, row) in rows.iter().enumerate() {
            // Нижняя строка — на месте замера, остальные выше.
            let mid = LEGEND_MID * k - (count - 1 - r) as f32 * row_h;
            let items: f32 = row.iter().map(|&i| item(i)).sum();
            let gaps = row.len().saturating_sub(1) as f32;
            let gap = if gaps > 0.0 { min_gap.max((w / 2.0 - items) / gaps).min(((w - items) / gaps).max(min_gap)) } else { 0.0 };
            let span = items + gap * gaps;
            let mut x = (w / 2.0 - shift - span / 2.0).min(w - span).max(0.0);
            for &i in row {
                let path = if round { crate::geometry::ellipse(x + mark / 2.0, mid, mark / 2.0, mark / 2.0) } else { PathData::rect(x, mid - mark / 2.0, mark, mark) };
                nodes.push(solid(path, self.series_color(c, i)));
                let tx = x + mark + to_name;
                nodes.extend(self.label(&c.look, names[i], TextAlign::Left, tx, mid - LABEL_H * k / 2.0, widths[i] + 4.0, LABEL_H * k));
                x = tx + widths[i] + gap;
            }
        }
        nodes
    }

    /// Столбцы, полосы, линии и области: сетка, подписи и названия осей, ряды, подписи значений.
    fn axis_chart(&mut self, c: &ChartObject, w: f32, h: f32) -> Vec<Node> {
        let horizontal = c.kind.horizontal();
        // Точечная: ось X числовая — масштаб по наибольшему X круглыми числами, как у оси значений.
        let xy = c.kind.xy();
        let (xlo, xhi, xticks) = x_range(c);
        let va = &c.axes.value;
        let ca = &c.axes.category;
        let log = va.scale == AxisScale::Logarithmic;
        let (lo, hi, ticks) = primary_range(c);
        // Значение на доле оси и доля оси у значения: на логарифмической шкале — по степеням.
        let value_at = |f: f64| if log { 10f64.powf(lo.log10() + (hi.log10() - lo.log10()) * f) } else { lo + (hi - lo) * f };
        let n = c.categories.len().max(c.series.iter().map(|s| s.values.len()).max().unwrap_or(0)).max(1);
        // Область построения — вся рамка; слева за ней подписи значений (у полос — категорий), снизу — наоборот.
        let left = if horizontal { VALUE_W * 1.5 } else { VALUE_W };
        // Линии и области Keynote ведёт от края до края рамки: крайние подписи категорий выходят за неё наполовину (замер s42).
        let edge = matches!(c.kind, ChartKind::Line | ChartKind::Area | ChartKind::StackedArea) && n > 1;
        let (px, py, pw, ph) = (0.0, 0.0, w.max(1.0), h.max(1.0));
        let ink = self.theme.palette.text;
        let grid = Color::rgba(ink.r, ink.g, ink.b, 60);
        let mut nodes = Vec::new();
        let k = c.look.font_scale as f32;
        let label_h = LABEL_H * k;
        let below_drop = BELOW_DROP * k;
        let side_gap = SIDE_GAP * k;
        // «Названия серий» под каждым столбцом (у полос — слева): подписи категорий отодвигаются.
        let bars = c.kind.bars();
        let names = ca.series_names && bars;
        let names_room = if !names { 0.0 } else if horizontal { left } else { label_h };
        // «Неосновные линии сетки»: по «Второстепенным» линиям внутри каждого шага.
        if va.minor_gridlines {
            let minor = Color::rgba(ink.r, ink.g, ink.b, 30);
            let mg = &va.minor_grid;
            let m = va.minor_steps.max(1);
            for t in 0..ticks {
                for k in 1..=m {
                    let f = (t as f32 + k as f32 / (m + 1) as f32) / ticks as f32;
                    nodes.extend(if horizontal { grid_line(px + pw * f, py, px + pw * f, py + ph, mg, minor) } else { let y = py + ph - ph * f; grid_line(px, y, px + pw, y, mg, minor) });
                }
            }
        }
        // Сетка и подписи значений.
        for t in 0..=ticks {
            let v = value_at(t as f64 / ticks as f64);
            let text = va.format(v);
            let labeled = va.labels && (t > 0 || va.show_min);
            if horizontal {
                let x = px + pw * t as f32 / ticks as f32;
                if va.gridlines { nodes.extend(grid_line(x, py, x, py + ph, &va.grid, grid)); }
                if labeled { nodes.extend(self.axis_label(&c.look, &text, va.label_angle, true, x, py + ph + 6.0 * k + below_drop, VALUE_W)); }
            } else {
                let y = py + ph - ph * t as f32 / ticks as f32;
                if va.gridlines { nodes.extend(grid_line(px, y, px + pw, y, &va.grid, grid)); }
                if labeled { nodes.extend(self.axis_label(&c.look, &text, va.label_angle, false, -side_gap, y, VALUE_W - 6.0)); }
            }
        }
        // Подписи категорий и сетка между категориями.
        let along = if horizontal { ph } else { pw };
        // Шаг категорий и середина первой: у линий и областей — от края до края.
        let group = if edge { along / (n - 1) as f32 } else { along / n as f32 };
        let first = if edge { 0.0 } else { group / 2.0 };
        if xy {
            // Подписи и сетка X — на делениях числовой оси.
            for t in 0..=xticks {
                let x = px + pw * t as f32 / xticks as f32;
                if ca.gridlines && t > 0 { nodes.extend(grid_line(x, py, x, py + ph, &ca.grid, grid)); }
                if ca.labels && (t > 0 || va.show_min) {
                    let text = va.format(xlo + (xhi - xlo) * t as f64 / xticks as f64);
                    nodes.extend(self.axis_label(&c.look, &text, ca.label_angle, true, x, py + ph + 6.0 * k + below_drop, VALUE_W));
                }
            }
        } else if ca.gridlines {
            for i in 1..n {
                let at = group * i as f32;
                nodes.extend(if horizontal { grid_line(px, py + at, px + pw, py + at, &ca.grid, grid) } else { grid_line(px + at, py, px + at, py + ph, &ca.grid, grid) });
            }
        }
        if ca.labels && !xy {
            let every = category_step(c, ca, horizontal, group);
            let last = c.categories.len().min(n).saturating_sub(1);
            for (i, name) in c.categories.iter().enumerate().take(n) {
                let shown = i % every == 0 || ca.label_mode == CategoryLabels::Last && i == last;
                if !shown { continue; }
                if horizontal {
                    nodes.extend(if ca.label_angle == LabelAngle::Horizontal {
                        self.label(&c.look, name, TextAlign::Right, -left - names_room - side_gap + 6.0 * k, py + group * i as f32, left - 6.0, group)
                    } else {
                        self.axis_label(&c.look, name, ca.label_angle, false, -side_gap - names_room, py + group * (i as f32 + 0.5), left - 6.0)
                    });
                } else if ca.label_angle == LabelAngle::Horizontal {
                    nodes.extend(self.label(&c.look, name, TextAlign::Center, px + first + group * i as f32 - group / 2.0, py + ph + names_room + below_drop, group, label_h));
                } else {
                    nodes.extend(self.axis_label(&c.look, name, ca.label_angle, true, px + first + group * i as f32, py + ph + names_room + 6.0 * k + below_drop, VALUE_W * 1.5));
                }
            }
        }
        // Линии осей: у оси значений — вдоль значений, у оси категорий — основание.
        // Как у Keynote: линия оси тёмно-серая (от цвета текста темы, ~79–96 на белом при 100 %) и пропорциональна масштабу шрифта.
        let axis_color = Color::rgba(ink.r, ink.g, ink.b, 220);
        let axis_w = (1.0 * k).clamp(0.5, 1.5);
        let (value_line, category_line) = if horizontal {
            (line_w(px, py + ph, px + pw, py + ph, axis_color, axis_w), line_w(px, py, px, py + ph, axis_color, axis_w))
        } else {
            (line_w(px, py, px, py + ph, axis_color, axis_w), line_w(px, py + ph, px + pw, py + ph, axis_color, axis_w))
        };
        if va.axis_line { nodes.push(value_line); }
        if ca.axis_line { nodes.push(category_line); }
        // «Деления»: короткие черты у каждого основного деления значений и на границах категорий.
        for t in 0..=ticks {
            let f = t as f32 / ticks as f32;
            nodes.extend(if horizontal { tick(va.ticks, px + pw * f, py + ph, true, axis_color, axis_w) } else { tick(va.ticks, px, py + ph - ph * f, false, axis_color, axis_w) });
        }
        let category_ticks: Vec<f32> = if xy { (0..=xticks).map(|t| pw * t as f32 / xticks as f32).collect() } else { (0..if edge { n } else { n + 1 }).map(|i| group * i as f32).collect() };
        for at in category_ticks {
            nodes.extend(if horizontal { tick(ca.ticks, px, py + at, false, axis_color, axis_w) } else { tick(ca.ticks, px + at, py + ph, true, axis_color, axis_w) });
        }
        // Названия осей: под подписями снизу и повёрнутое слева.
        let below = py + ph + label_h + 4.0 * k + if horizontal { 0.0 } else { names_room };
        let (bottom_title, side_title, side_w) = if horizontal { (&va.title, &ca.title, left + names_room) } else { (&ca.title, &va.title, VALUE_W * k.max(0.5)) };
        if let Some(t) = bottom_title.as_deref().filter(|t| !t.is_empty()) {
            nodes.extend(self.label(&c.look, t, TextAlign::Center, px, below, pw, label_h));
        }
        if let Some(t) = side_title.as_deref().filter(|t| !t.is_empty()) {
            nodes.push(self.vertical_label(&c.look, t, -side_w - label_h / 2.0 - 4.0 * k, py + ph / 2.0, ph));
        }
        let scale = |v: f64| {
            let f = if log { if v <= 0.0 { 0.0 } else { (v.log10() - lo.log10()) / (hi.log10() - lo.log10()) } } else { (v - lo) / (hi - lo) };
            f.clamp(0.0, 1.0) as f32
        };
        // Правая ось Y2 двухосной: свой масштаб по своим сериям, подписи справа от поля.
        // Как у Keynote: от нуля, столько же делений, что у левой оси, — метки ложатся на её сетку.
        let (lo2, hi2, ticks2) = secondary_range(c.max_secondary(), ticks);
        let scale_of = |s: usize, v: f64| if c.on_secondary(s) { ((v - lo2) / (hi2 - lo2).max(1e-9)).clamp(0.0, 1.0) as f32 } else { scale(v) };
        if c.kind == ChartKind::TwoAxis {
            if va.axis_line { nodes.push(line_w(px + pw, py, px + pw, py + ph, axis_color, axis_w)); }
            for t in 0..=ticks2 {
                if !va.labels || (t == 0 && !va.show_min) { continue; }
                let y = py + ph - ph * t as f32 / ticks2 as f32;
                let text = va.format(lo2 + (hi2 - lo2) * t as f64 / ticks2 as f64);
                nodes.extend(self.label(&c.look, &text, TextAlign::Left, px + pw + 6.0 * k, y - label_h / 2.0, VALUE_W, label_h));
            }
        }
        // Подписи значений серий собираются по ходу и кладутся поверх рядов.
        let mut value_labels: Vec<(String, f32, f32, f32, f32, TextAlign, Option<ChartPart>)> = Vec::new();
        // Точки серий для линий тренда и погрешностей: X (у категорий — номер с 1), место вдоль оси X, значение.
        let mut marks: Vec<(usize, Vec<(f64, f32, f64, u32)>)> = Vec::new();
        // Сколько места вдоль оси X на единицу X.
        let unit = if xy { pw / (xhi - xlo).max(1e-9) as f32 } else { group };
        // Метки значений у столбцов: свои кегль и цвет, кладутся поверх рядов.
        let mut bar_value_labels: Vec<Node> = Vec::new();
        let label_w = VALUE_W * 1.5;
        let stacked = c.kind.stacked();
        // Накопление: сумма уже уложенных серий по категории, отдельно над нулём и под ним.
        let (mut up, mut down) = (vec![0.0_f64; n], vec![0.0_f64; n]);
        let mut stack = |i: usize, v: f64| -> (f64, f64) {
            if !stacked { return (lo, v) }
            let base = if v >= 0.0 { &mut up[i] } else { &mut down[i] };
            let from = *base;
            *base += v;
            (from, *base)
        };
        // Столбцы смешанной кладутся над областями и под линиями: сначала рисуются отдельно.
        let bar_series: Vec<usize> = if xy || c.kind.round() { Vec::new() } else { (0..c.series.len()).filter(|&s| c.series_kind(s).bars()).collect() };
        let bars_from = nodes.len();
        if !bar_series.is_empty() {
            // Столбец b: в наборе count·b + (count−1)·зазор·b + зазор наборов·b; с накоплением — один столбец на набор.
            let count = if stacked { 1.0 } else { bar_series.len() as f32 };
            let (bar_gap, set_gap) = (c.look.bar_gap.max(0.0) as f32, c.look.set_gap.max(0.0) as f32);
            let bar = group / (count + (count - 1.0) * bar_gap + set_gap);
            let radius = bar / 2.0 * c.look.corner_radius.clamp(0.0, 1.0) as f32;
            let last = bar_series.last().copied().unwrap_or(0);
            for (slot, &s) in bar_series.iter().enumerate() {
                let series = &c.series[s];
                let scale = |v: f64| scale_of(s, v);
                let color = self.series_color(c, s);
                let mut points = Vec::new();
                // С накоплением скругляется только верхняя серия.
                let radius = if stacked && s != last { 0.0 } else { radius };
                for (i, v) in series.values.iter().enumerate().take(n) {
                    let Some(v) = v else { continue };
                    let slot = if stacked { 0.0 } else { slot as f32 };
                    let at = group * i as f32 + set_gap * bar / 2.0 + (bar + bar_gap * bar) * slot;
                    let (from, to) = stack(i, *v);
                    points.push((i as f64 + 1.0, at + bar / 2.0, to, i as u32));
                    let part = ChartPart::Element(s as u32, i as u32);
                    let (a, b) = (scale(from.min(to)), scale(from.max(to)));
                    let (x, y, bw, bh) = if horizontal {
                        (px + pw * a, py + at, pw * (b - a), bar)
                    } else {
                        (px + at, py + ph - ph * b, bar, ph * (b - a))
                    };
                    nodes.push(tagged(part, vec![solid(bar_path(x, y, bw, bh, radius, horizontal, c.look.outer_corners_only), color)]));
                    if names {
                        nodes.extend(if horizontal {
                            self.label(&c.look, &series.name, TextAlign::Right, -left, py + at, left - 6.0, bar)
                        } else {
                            self.label(&c.look, &series.name, TextAlign::Center, px + at, py + ph, bar, LABEL_H)
                        });
                    }
                    if let Some(pos) = series.labels {
                        let text = series.label_text(*v);
                        let label = self.bar_value_label(&c.look, series, &text, pos, (x, y, bw, bh), horizontal, to < from);
                        bar_value_labels.push(tagged(part, label));
                    }
                }
                marks.push((s, points));
            }
        }
        let bar_nodes: Vec<Node> = nodes.drain(bars_from..).collect();
        let mut areas_end = nodes.len();
        if xy {
            let x_of = |x: f64| px + pw * ((x - xlo) / (xhi - xlo).max(1e-9)).clamp(0.0, 1.0) as f32;
            // Наибольший пузырь — в четверть меньшей стороны поля, площадь — по размеру.
            let (max_size, max_r) = (c.max_size(), pw.min(ph) / 8.0);
            for (s, series) in c.series.iter().enumerate() {
                let color = self.series_color(c, s);
                // «Данные пузырька»: размер площадью или диаметром; отрицательные — только если их показывать.
                let radius = |i: usize| -> Option<f32> {
                    if !c.kind.bubbles() { return Some(series.symbol_diameter() as f32 / 2.0); }
                    let size = series.size_at(i)?;
                    let shown = size > 0.0 || (size < 0.0 && c.look.negative_bubbles);
                    let share = size.abs() / max_size;
                    (shown && max_size > 0.0).then(|| max_r * match c.look.bubble_size { BubbleSize::Area => share.sqrt(), BubbleSize::Diameter => share } as f32)
                };
                let dots: Vec<(f64, f32, f64, f32, u32)> = series.values.iter().enumerate()
                    .filter_map(|(i, v)| Some((series.x_at(i)?, (*v)?, radius(i)?, i as u32)))
                    .map(|(x, v, r, i)| (x, x_of(x), v, r, i))
                    .collect();
                // Размер каждой нарисованной точки: метки пузырей пишут его, а не Y.
                let sizes: Vec<f64> = series.values.iter().enumerate()
                    .filter(|&(i, v)| v.is_some() && series.x_at(i).is_some() && radius(i).is_some())
                    .map(|(i, _)| series.size_at(i).unwrap_or(0.0))
                    .collect();
                // «Соедин. линии»: по порядку данных под точками, прямыми или сглаженной кривой.
                if let (Some(connect), true) = (series.connect, dots.len() > 1) {
                    let pts: Vec<(f32, f32)> = dots.iter().map(|&(_, x, v, _, _)| (x, py + ph - ph * scale(v))).collect();
                    let w = series.line_width.filter(|w| *w > 0.0).map_or(2.0, |w| w as f32);
                    nodes.push(tagged(ChartPart::Series(s as u32), vec![Node::Path(PathNode { path: connect_path(&pts, connect), fill: None, stroke: Some(StrokePaint { color, width: w, dash: Vec::new(), round: false, round_join: false }) })]));
                }
                for (k, &(_, x, v, r, i)) in dots.iter().enumerate() {
                    let y = py + ph - ph * scale(v);
                    let dot = if c.kind.bubbles() && sizes[k] < 0.0 {
                        vec![outline(crate::geometry::ellipse(x, y, r, r), color, 2.0)]
                    } else if c.kind.bubbles() {
                        vec![solid(crate::geometry::ellipse(x, y, r, r), color)]
                    } else {
                        symbol(series.symbol_shape(), x, y, r, color)
                    };
                    nodes.push(tagged(ChartPart::Element(s as u32, i), dot));
                }
                // «Погрешности оси X»: планки вдоль X цветом текста, размер — по X точек серии.
                if let Some(bars) = series.x_error_bars {
                    let xs: Vec<Option<f64>> = (0..series.values.len()).map(|i| series.x_at(i)).collect();
                    for &(xv, _, v, _, i) in &dots {
                        let e = series.x_error_options.size(xv, &xs);
                        let (from, to) = match bars {
                            ErrorBars::Both => (xv - e, xv + e),
                            ErrorBars::Positive => (xv, xv + e),
                            ErrorBars::Negative => (xv - e, xv),
                        };
                        let (x1, x2, y) = (x_of(from), x_of(to), py + ph - ph * scale(v));
                        let mut bar = vec![line(x1, y, x2, y, ink)];
                        if bars != ErrorBars::Positive { bar.push(line(x1, y - 4.0, x1, y + 4.0, ink)); }
                        if bars != ErrorBars::Negative { bar.push(line(x2, y - 4.0, x2, y + 4.0, ink)); }
                        nodes.push(tagged(ChartPart::Element(s as u32, i), bar));
                    }
                }
                let points: Vec<(f64, f32, f64, u32)> = dots.iter().map(|&(x, at, v, _, i)| (x, at, v, i)).collect();
                // «Метки значений» («Метки пузырьков»): имя серии и (или) значение — Y у рассеивания, размер у пузырей.
                if series.labels.is_some() || series.name_labels {
                    let pos = series.labels.unwrap_or(if c.kind.bubbles() { ValueLabelPosition::Center } else { ValueLabelPosition::Outside });
                    for (k, &(_, x, v, i)) in points.iter().enumerate() {
                        let y = py + ph - ph * scale(v);
                        let ly = match pos {
                            ValueLabelPosition::Outside => y - LABEL_H - 4.0,
                            ValueLabelPosition::Inside | ValueLabelPosition::Bottom => y + 4.0,
                            ValueLabelPosition::Center => y - LABEL_H / 2.0,
                        };
                        let value = series.labels.map(|_| series.label_text(if c.kind.bubbles() { sizes[k] } else { v }));
                        let text = match (series.name_labels, value) {
                            (true, Some(value)) => format!("{}, {value}", series.name),
                            (true, None) => series.name.clone(),
                            (false, value) => value.unwrap_or_default(),
                        };
                        value_labels.push((text, x - label_w / 2.0, ly, label_w, LABEL_H, TextAlign::Center, Some(ChartPart::Element(s as u32, i))));
                    }
                }
                // Тренд идёт слева направо: точки по возрастанию X.
                let mut sorted: Vec<(f64, f32, f64, u32)> = points.iter().map(|&(x, at, v, i)| (x, at - px, v, i)).collect();
                sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
                marks.push((s, sorted));
            }
        } else if !c.kind.round() {
            let x_of = |i: usize| px + first + group * i as f32;
            // Сначала области, потом линии: линии смешанной ложатся поверх столбцов.
            let mut order: Vec<usize> = (0..c.series.len()).filter(|&s| !c.series_kind(s).bars()).collect();
            // Области без накопления Keynote кладёт первой серией сверху (замер s42).
            order.sort_by_key(|&s| (!c.series_kind(s).area(), if c.series_kind(s).area() && !stacked { usize::MAX - s } else { s }));
            for s in order {
                let series = &c.series[s];
                let area = c.series_kind(s).area();
                let scale = |v: f64| scale_of(s, v);
                let y_of = |v: f64| py + ph - ph * scale(v);
                let color = self.series_color(c, s);
                // Низ и верх каждой точки: у областей с накоплением — сумма предыдущих серий и она же плюс значение.
                let spans: Vec<(usize, f64, f64, f64)> = series.values.iter().enumerate().take(n)
                    .filter_map(|(i, v)| v.map(|v| { let (from, to) = stack(i, v); (i, from, to, v) }))
                    .collect();
                let points: Vec<(f32, f32, f64, u32)> = spans.iter().map(|&(i, _, to, v)| (x_of(i), y_of(to), v, i as u32)).collect();
                let whole = ChartPart::Series(s as u32);
                if area && points.len() > 1 {
                    let mut path = vec![PathEl::MoveTo(points[0].0, points[0].1)];
                    path.extend(points[1..].iter().map(|&(x, y, _, _)| PathEl::LineTo(x, y)));
                    if stacked {
                        path.extend(spans.iter().rev().map(|&(i, from, _, _)| PathEl::LineTo(x_of(i), y_of(from))));
                    } else {
                        path.push(PathEl::LineTo(points[points.len() - 1].0, py + ph));
                        path.push(PathEl::LineTo(points[0].0, py + ph));
                    }
                    path.push(PathEl::Close);
                    nodes.push(tagged(whole, vec![solid(PathData(path), color)]));
                }

                if points.len() > 1 {
                    // «Соединит. линии» линейной: прямая или кривая; у площадной край всегда прямой.
                    let how = if area { ConnectLine::Straight } else { series.line_connect() };
                    let pts: Vec<(f32, f32)> = points.iter().map(|&(x, y, _, _)| (x, y)).collect();
                    let w = series.line_width.filter(|w| *w > 0.0).map_or(LINE_W, |w| w as f32);
                    nodes.push(tagged(whole, vec![Node::Path(PathNode { path: connect_path(&pts, how), fill: None, stroke: Some(StrokePaint { color, width: w, dash: Vec::new(), round: false, round_join: false }) })]));
                }
                // «Символы данных» (по умолчанию «Нет»): полые, как у Keynote.
                let size = series.symbol_size.filter(|d| *d > 0.0).map_or(LINE_SYMBOL_AUTO, |d| d as f32);
                for &(x, y, _, i) in &points {
                    nodes.push(tagged(ChartPart::Element(s as u32, i), hollow_symbol(series.line_symbol(), x, y, size, color)));
                }
                if area {
                    areas_end = nodes.len();
                }
                if let Some(pos) = series.labels {
                    for &(x, y, v, i) in &points {
                        let ly = match pos {
                            ValueLabelPosition::Outside => y - LABEL_H - 4.0,
                            ValueLabelPosition::Inside | ValueLabelPosition::Bottom => y + 4.0,
                            ValueLabelPosition::Center => y - LABEL_H / 2.0,
                        };
                        value_labels.push((series.label_text(v), x - label_w / 2.0, ly, label_w, LABEL_H, TextAlign::Center, Some(ChartPart::Element(s as u32, i))));
                    }
                }
                marks.push((s, spans.iter().map(|&(i, _, to, _)| (i as f64 + 1.0, x_of(i), to, i as u32)).collect()));
            }
        }
        nodes.splice(areas_end..areas_end, bar_nodes);
        // «Линии тренда» (цвет из файла/настройки или серии) и «Погрешности» цветом текста.
        // Подписи тренда (название, уравнение, R²) — компактным блоком слева вверху у оси, как у Keynote.
        let trend_row_h = ((LABEL_SIZE * c.look.font_scale) as f32 * 1.32).max(12.0);
        let mut trend_label_row: usize = 0;
        for (s, points) in &marks {
            let series = &c.series[*s];
            let scale = |v: f64| scale_of(*s, v);
            let at = |along: f32, v: f64| if horizontal { (px + pw * scale(v), py + along) } else { (px + along, py + ph - ph * scale(v)) };
            let whole = ChartPart::Series(*s as u32);
            if let (Some(kind), Some(&(x0, a0, _, _))) = (series.trend, points.first()) {
                let o = &series.trend_options;
                let fit = trend_curve(kind, o, &points.iter().map(|&(x, at, v, _)| (x, at, v)).collect::<Vec<_>>());
                if fit.curve.len() > 1 {
                    let mut path = Vec::new();
                    for (k, &(t, v)) in fit.curve.iter().enumerate() {
                        let (x, y) = at(a0 + (t - x0) as f32 * unit, v);
                        path.push(if k == 0 { PathEl::MoveTo(x, y) } else { PathEl::LineTo(x, y) });
                    }
                    let t_color = o.color.unwrap_or_else(|| self.series_color(c, *s));
                    let t_width = o.width.filter(|w| *w > 0.0).map_or(2.0, |w| w as f32);
                    nodes.push(tagged(whole, vec![Node::Path(PathNode { path: PathData(path), fill: None, stroke: Some(StrokePaint { color: t_color, width: t_width, dash: Vec::new(), round: false, round_join: false }) })]));
                    let mut lines: Vec<String> = Vec::new();
                    lines.extend(o.name.clone().filter(|n| !n.is_empty()));
                    if o.equation { lines.extend(fit.equation); }
                    if o.r_squared { lines.extend(fit.r_squared.map(|r| format!("R² = {}", number_r2(r)))); }
                    let tw = (pw * 0.6).max(VALUE_W * 2.5);
                    for text in &lines {
                        let ly = py + 4.0 + trend_row_h * trend_label_row as f32;
                        let label = self.label(&c.look, text, TextAlign::Left, px + 8.0, ly, tw, trend_row_h);
                        nodes.push(tagged(whole, label));
                        trend_label_row += 1;
                    }
                }
            }
            if let Some(bars) = series.error_bars {
                for &(_, along, v, i) in points {
                    let e = series.error_options.size(v, &series.values);
                    let (from, to) = match bars {
                        ErrorBars::Both => (v - e, v + e),
                        ErrorBars::Positive => (v, v + e),
                        ErrorBars::Negative => (v - e, v),
                    };
                    let ((x1, y1), (x2, y2)) = (at(along, from), at(along, to));
                    let mut bar = vec![line(x1, y1, x2, y2, ink)];
                    let cap = |(x, y): (f32, f32)| if horizontal { line(x, y - 4.0, x, y + 4.0, ink) } else { line(x - 4.0, y, x + 4.0, y, ink) };
                    if bars != ErrorBars::Positive { bar.push(cap((x1, y1))); }
                    if bars != ErrorBars::Negative { bar.push(cap((x2, y2))); }
                    nodes.push(tagged(ChartPart::Element(*s as u32, i), bar));
                }
            }
        }
        // «Базовые линии»: поперёк области построения (по умолчанию чёрные 1,75 пт, как в Keynote 14.5,
        // либо своим стилем из `.key`); название и значение — на двух строках друг под другом, как у Keynote.
        let ref_w = (VALUE_W * 3.0).max(label_w);
        for r in &va.reference_lines {
            let Some(v) = r.resolve(c) else { continue };
            if v < lo.min(hi) || v > hi.max(lo) { continue; }
            let parts: Vec<String> = [r.show_name.then(|| r.name.clone()), r.show_value.then(|| va.format(v))]
                .into_iter()
                .flatten()
                .filter(|t| !t.is_empty())
                .collect();
            let line_count = parts.len().max(1) as f32;
            let text = parts.join("\n");
            let ref_lh = label_h * line_count;
            let draw_ref = |x1: f32, y1: f32, x2: f32, y2: f32| -> Vec<Node> {
                let effective = r.stroke.clone().unwrap_or(Stroke { color: ink, width: 1.75, dash: DashStyle::Solid });
                let mut out = Vec::new();
                if r.shadow {
                    // Мягкая тень базовой линии по замеру Keynote 14.5 (offset 6 пт, угол 45° вверх-вправо:
                    // dx=+4.24, dy=-4.24, blur 10 пт, 75% → ровная мягкая серая лента rgb(232..254)
                    // с ореолом ±10 пт без разрывов на штрихах). Без SVG-фильтра objectBoundingBox.
                    let (dx, dy) = (4.24_f32, -4.24_f32);
                    let density: f32 = match effective.dash {
                        DashStyle::Solid => 1.0,
                        DashStyle::LongDash => 0.78,
                        DashStyle::Dash => 0.62,
                        DashStyle::Dot | DashStyle::RoundDot => 0.38,
                        _ => 0.75,
                    };
                    for (extra_w, base_a) in [
                        (19.0_f64, 4.0_f32),
                        (15.0_f64, 5.0_f32),
                        (11.0_f64, 6.0_f32),
                        (7.5_f64, 7.0_f32),
                        (4.5_f64, 8.0_f32),
                        (1.5_f64, 8.0_f32),
                    ] {
                        let alpha = (base_a * density).round().max(1.0) as u8;
                        let p = PathData(vec![PathEl::MoveTo(x1 + dx, y1 + dy), PathEl::LineTo(x2 + dx, y2 + dy)]);
                        let sh = Stroke { color: Color::rgba(0, 0, 0, alpha), width: effective.width + extra_w, dash: DashStyle::Solid };
                        out.extend(super::stroke_node(&p, Some(&sh)));
                    }
                }
                let p = PathData(vec![PathEl::MoveTo(x1, y1), PathEl::LineTo(x2, y2)]);
                if effective.dash == DashStyle::Dash {
                    // В Keynote 14.5 «Обводка из средних тире» у базовой линии имеет паттерн [2w, 2w] (замер src_ref_styled.key).
                    let w = effective.width.max(0.25) as f32;
                    out.push(Node::Path(PathNode {
                        path: p,
                        fill: None,
                        stroke: Some(StrokePaint { color: effective.color, width: w, dash: vec![w * 2.0, w * 2.0], round: false, round_join: false }),
                    }));
                } else {
                    out.extend(super::stroke_node(&p, Some(&effective)));
                }
                out
            };
            if horizontal {
                let x = px + pw * scale(v);
                nodes.extend(draw_ref(x, py, x, py + ph));
                if !text.is_empty() {
                    value_labels.push((text, x + 6.0 * k, py, ref_w, ref_lh, TextAlign::Left, None));
                }
            } else {
                let y = py + ph - ph * scale(v);
                nodes.extend(draw_ref(px, y, px + pw, y));
                if !text.is_empty() {
                    value_labels.push((text, px + pw + (9.8 * k).max(9.8), y - ref_lh / 2.0, ref_w, ref_lh, TextAlign::Left, None));
                }
            }
        }
        nodes.extend(bar_value_labels);
        for (text, x, y, lw, lh, align, part) in value_labels {
            let label = self.label(&c.look, &text, align, x, y, lw, lh);
            match part {
                Some(part) => nodes.push(tagged(part, label)),
                None => nodes.extend(label),
            }
        }
        nodes
    }

    /// Метка значения у столбца `bar` (x, y, ширина, высота) по «Месту», как у Keynote (s43): внутри — белыми цифрами
    /// у конца («Сверху»), по середине или у основания («Снизу»), «Снаружи» — за концом цветом текста.
    /// «Автоподбор» уменьшает число шире столбца до его ширины.
    #[allow(clippy::too_many_arguments)]
    fn bar_value_label(&mut self, look: &ChartLook, series: &ChartSeries, text: &str, pos: ValueLabelPosition, (x, y, w, h): (f32, f32, f32, f32), horizontal: bool, negative: bool) -> Vec<Node> {
        let inside = pos != ValueLabelPosition::Outside;
        let color = if inside { Color::rgb(255, 255, 255) } else { self.theme.palette.text };
        let width = text_width(&self.styled_label(look, text, TextAlign::Left, (0.0, 0.0, 10_000.0, LABEL_H * 2.0), VALUE_LABEL_SIZE, color));
        let room = (w - 8.0).max(1.0);
        let size = if inside && series.label_number.autofit && width > room { VALUE_LABEL_SIZE * (room / width) as f64 } else { VALUE_LABEL_SIZE };
        let width = width * (size / VALUE_LABEL_SIZE) as f32;
        let digits = size as f32 * look.font_scale as f32 * DIGIT_HEIGHT;
        let line = digits * 2.0;
        let lw = (width + 8.0).max(VALUE_W * 1.5);
        if horizontal {
            // Конец полосы — справа (у отрицательной — слева); основание — с другой стороны.
            let (end, base, dir) = if negative { (x, x + w, 1.0) } else { (x + w, x, -1.0) };
            let (at, align) = match pos {
                ValueLabelPosition::Inside => (end + dir * VALUE_LABEL_INSET, if negative { TextAlign::Left } else { TextAlign::Right }),
                ValueLabelPosition::Bottom => (base - dir * VALUE_LABEL_INSET, if negative { TextAlign::Right } else { TextAlign::Left }),
                ValueLabelPosition::Outside => (end - dir * VALUE_LABEL_OUTSET, if negative { TextAlign::Right } else { TextAlign::Left }),
                ValueLabelPosition::Center => (x + w / 2.0, TextAlign::Center),
            };
            let lx = match align {
                TextAlign::Right => at - lw,
                TextAlign::Center => at - lw / 2.0,
                _ => at,
            };
            let cy = y + h / 2.0;
            return self.styled_label(look, text, align, (lx, cy - line / 2.0, lw, line), size, color);
        }
        // Конец столбца — сверху (у отрицательного — снизу); `dir` — от конца к основанию.
        let (end, base, dir) = if negative { (y + h, y, -1.0) } else { (y, y + h, 1.0) };
        let cy = match pos {
            ValueLabelPosition::Inside => end + dir * (VALUE_LABEL_INSET + digits / 2.0),
            ValueLabelPosition::Bottom => base - dir * (VALUE_LABEL_INSET + digits / 2.0),
            ValueLabelPosition::Center => y + h / 2.0,
            ValueLabelPosition::Outside => end - dir * (VALUE_LABEL_OUTSET + digits / 2.0),
        };
        self.styled_label(look, text, TextAlign::Center, (x + w / 2.0 - lw / 2.0, cy - line / 2.0, lw, line), size, color)
    }

    /// Круговая и кольцевая: доли по первой серии, по часовой стрелке от 12 часов, с «Сегментами» Keynote (s48):
    /// поворот против часовой, доли отодвинуты от середины на «Позицию сегмента» (круг уменьшается, чтобы войти
    /// в рамку), метки — белым кеглем меток столбцов, их середина на «Расстоянии от центра» по середине доли.
    /// Метка, что налезает на уже поставленную, отходит наружу вдоль своей доли; не уместилась в круге или стоит
    /// дальше края — встаёт за краем цветом текста, с «Линией выноски» от края доли, если между ними зазор.
    fn round_chart(&mut self, c: &ChartObject, w: f32, h: f32) -> Vec<Node> {
        let values: Vec<f64> = c.series.first().map(|s| s.values.iter().map(|v| v.unwrap_or(0.0).max(0.0)).collect()).unwrap_or_default();
        let total: f64 = values.iter().sum();
        if total <= 0.0 {
            return Vec::new();
        }
        let seg = c.pie_segments();
        let explode = (seg.explode.max(0.0) / 100.0) as f32;
        let r = w.min(h) / 2.0 / (1.0 + explode);
        let (cx, cy) = (w / 2.0, h / 2.0);
        let inner = if c.kind == ChartKind::Donut { r * 0.5 } else { 0.0 };
        let mut nodes = Vec::new();
        let mut slices = Vec::new();
        let mut angle = -std::f32::consts::FRAC_PI_2 - (seg.rotation as f32).to_radians();
        for (i, v) in values.iter().enumerate() {
            let sweep = (*v / total) as f32 * std::f32::consts::TAU;
            if sweep > 0.0 {
                let mid = angle + sweep / 2.0;
                let (dx, dy) = (mid.cos(), mid.sin());
                let (ox, oy) = (cx + dx * r * explode, cy + dy * r * explode);
                let part = ChartPart::Element(0, i as u32);
                nodes.push(tagged(part, vec![solid(wedge(ox, oy, r, inner, angle, angle + sweep), self.series_color(c, i))]));
                let lines = seg.label_lines(c.categories.get(i).map_or("", String::as_str), *v, total);
                if !lines.is_empty() {
                    slices.push((lines, (ox, oy), (dx, dy), part));
                }
            }
            angle += sweep;
        }
        // Метки поверх всех долей.
        let seg_scale = seg.label_font_scale.unwrap_or(c.look.font_scale);
        let seg_look = ChartLook { font_scale: seg_scale, ..c.look.clone() };
        let line = VALUE_LABEL_SIZE as f32 * seg_scale as f32 * PIE_LABEL_LINE;
        let white = Color::rgb(255, 255, 255);
        let ink = self.theme.palette.text;
        let lw = w.max(h) * 2.0;
        let sizes: Vec<(f32, f32)> = slices
            .iter()
            .map(|(lines, ..)| {
                let half_w = lines.iter().map(|t| text_width(&self.styled_label(&seg_look, t, TextAlign::Left, (0.0, 0.0, 10_000.0, line), VALUE_LABEL_SIZE, white))).fold(0.0, f32::max) / 2.0;
                (half_w, line * lines.len() as f32 / 2.0)
            })
            .collect();
        let spots: Vec<_> = slices.iter().zip(&sizes).map(|((_, o, dir, _), &size)| (*o, *dir, size)).collect();
        let placed = place_pie_labels(&spots, r, r * (seg.label_distance.max(0.0) / 100.0) as f32);
        for ((lines, o, dir, part), (b, outside)) in slices.iter().zip(placed) {
            let mut label = Vec::new();
            if outside && seg.leader.show {
                label.extend(self.leader_line(&seg.leader, *o, *dir, r, &b, line / PIE_LABEL_LINE * LEADER_PAD));
            }
            let top = b.cy - b.hh;
            let mut text = Vec::new();
            for (k, t) in lines.iter().enumerate() {
                text.extend(self.styled_label(&seg_look, t, TextAlign::Center, (b.cx - lw / 2.0, top + line * k as f32, lw, line), VALUE_LABEL_SIZE, if outside { ink } else { white }));
            }
            if outside {
                label.extend(text);
            } else {
                // Внутри доли Keynote обрезает метку по краю круга.
                label.push(Node::Group(GroupNode { clip: Some(crate::geometry::ellipse(o.0, o.1, r, r)), children: text, ..Default::default() }));
            }
            nodes.push(tagged(*part, label));
        }
        nodes
    }

    /// «Линия выноски» от края доли (`o` — её середина, `dir` — биссектриса) к метке `b` с отступом `pad`
    /// от края и от метки, как у Keynote (KP54-out130); где зазор не больше двух отступов — линии нет.
    fn leader_line(&self, leader: &PieLeaderLines, o: (f32, f32), dir: (f32, f32), r: f32, b: &LabelBox, pad: f32) -> Vec<Node> {
        let rim = (o.0 + dir.0 * r, o.1 + dir.1 * r);
        if b.gap(rim) <= 2.0 * pad {
            return Vec::new();
        }
        let start = (o.0 + dir.0 * (r + pad), o.1 + dir.1 * (r + pad));
        let back = |to: (f32, f32), from: (f32, f32)| {
            let (vx, vy) = (from.0 - to.0, from.1 - to.1);
            let k = pad / vx.hypot(vy).max(1e-6);
            (to.0 + vx * k, to.1 + vy * k)
        };
        let pts = match leader.kind {
            LeaderKind::Straight => vec![start, back(b.edge_toward(start), start)],
            LeaderKind::Angled => {
                // По биссектрисе до высоты середины метки (не ближе начала и не дальше метки), затем вбок к её краю.
                let far = (b.cx - o.0).hypot(b.cy - o.1);
                let t = if dir.1.abs() > 0.05 { ((b.cy - o.1) / dir.1).clamp(r + pad, far.max(r + pad)) } else { r + pad };
                let bend = (o.0 + dir.0 * t, o.1 + dir.1 * t);
                let side = if bend.0 < b.cx { b.cx - b.hw - pad } else { b.cx + b.hw + pad };
                vec![start, bend, (side, bend.1)]
            }
        };
        let path = PathData(pts.iter().enumerate().map(|(k, &(x, y))| if k == 0 { PathEl::MoveTo(x, y) } else { PathEl::LineTo(x, y) }).collect());
        let mut out: Vec<Node> = super::stroke_node(&path, Some(&leader.stroke)).into_iter().collect();
        let n = pts.len();
        let heads = crate::geometry::heads_at([(leader.start, (pts[0], pts[1])), (leader.end, (pts[n - 1], pts[n - 2]))], leader.stroke.width as f32);
        if !heads.filled.0.is_empty() {
            out.push(solid(heads.filled, leader.stroke.color));
        }
        if !heads.outlined.0.is_empty() {
            out.extend(super::stroke_node(&heads.outlined, Some(&Stroke { dash: DashStyle::Solid, ..leader.stroke.clone() })));
        }
        out
    }
}

/// Рамка метки доли: середина и полуразмеры.
#[derive(Clone, Copy, Debug)]
struct LabelBox {
    cx: f32,
    cy: f32,
    hw: f32,
    hh: f32,
}

impl LabelBox {
    fn overlaps(&self, o: &LabelBox) -> bool {
        (self.cx - o.cx).abs() < self.hw + o.hw && (self.cy - o.cy).abs() < self.hh + o.hh
    }
    /// Расстояние от точки до ближайшей точки рамки (0 — внутри).
    fn gap(&self, p: (f32, f32)) -> f32 {
        ((p.0 - self.cx).abs() - self.hw).max(0.0).hypot(((p.1 - self.cy).abs() - self.hh).max(0.0))
    }
    /// Точка края рамки на отрезке от её середины к `p`.
    fn edge_toward(&self, p: (f32, f32)) -> (f32, f32) {
        let (vx, vy) = (p.0 - self.cx, p.1 - self.cy);
        let k = (self.hw / vx.abs().max(1e-6)).min(self.hh / vy.abs().max(1e-6)).min(1.0);
        (self.cx + vx * k, self.cy + vy * k)
    }
}

/// Места меток долей (`spots`: середина доли, биссектриса, значение, полуразмеры метки) на расстоянии `d` от центра
/// круга радиуса `r`, как у Keynote (s48, s54): по порядку долей; метка, налезающая на поставленные, отходит по
/// биссектрисе наружу, пока не освободится, — и остаётся внутри (обрезанной по кругу), пока её середина в круге;
/// дальше — встаёт за краем. При `d` за краем все снаружи. Возвращает рамки и признак «снаружи».
fn place_pie_labels(spots: &[((f32, f32), (f32, f32), (f32, f32))], r: f32, d: f32) -> Vec<(LabelBox, bool)> {
    let step = r * 0.01;
    let mut out: Vec<(LabelBox, bool)> = Vec::with_capacity(spots.len());
    for &(o, dir, (hw, hh)) in spots {
        let at = |t: f32| LabelBox { cx: o.0 + dir.0 * t, cy: o.1 + dir.1 * t, hw, hh };
        let free = |b: &LabelBox| !out.iter().any(|p| p.0.overlaps(b));
        let mut t = d.max(0.0);
        while t < r && !free(&at(t)) {
            t += step;
        }
        if t < r {
            out.push((at(t), false));
            continue;
        }
        // Снаружи: не ближе, чем вплотную к краю, и не на соседях.
        let mut t = d.max(0.0);
        while at(t).gap(o) < r {
            t += step;
        }
        while !free(&at(t)) && t < r * 4.0 {
            t += step;
        }
        out.push((at(t), true));
    }
    out
}

/// Группа части диаграммы: показ и стадии PDF прячут её по ключу `объект$часть`.
fn tagged(part: ChartPart, children: Vec<Node>) -> Node {
    Node::Group(GroupNode { chart_part: Some(part), children, ..Default::default() })
}

/// Всё, что не помечено частью, — фон: подряд идущие узлы — одной группой, порядок рисования тот же.
fn background_runs(nodes: Vec<Node>) -> Vec<Node> {
    let mut out = Vec::new();
    let mut run = Vec::new();
    for node in nodes {
        if matches!(&node, Node::Group(g) if g.chart_part.is_some()) {
            if !run.is_empty() {
                out.push(tagged(ChartPart::Background, std::mem::take(&mut run)));
            }
            out.push(node);
        } else {
            run.push(node);
        }
    }
    if !run.is_empty() {
        out.push(tagged(ChartPart::Background, run));
    }
    out
}

fn solid(path: PathData, color: Color) -> Node {
    Node::Path(PathNode { path, fill: Some(Paint::Solid(color)), stroke: None })
}

fn outline(path: PathData, color: Color, width: f32) -> Node {
    Node::Path(PathNode { path, fill: None, stroke: Some(StrokePaint { color, width, dash: Vec::new(), round: false, round_join: false }) })
}

/// Столбец (полоса) со скруглением `r`: у конца значения всегда, у основания — если не «только внешние углы».
fn bar_path(x: f32, y: f32, w: f32, h: f32, r: f32, horizontal: bool, outer_only: bool) -> PathData {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r <= 0.0 {
        return PathData::rect(x, y, w, h);
    }
    // Радиусы углов: левый верхний, правый верхний, правый нижний, левый нижний.
    let base = if outer_only { 0.0 } else { r };
    let [tl, tr, br, bl] = if horizontal { [base, r, r, base] } else { [r, r, base, base] };
    let k = 0.552_284_8_f32;
    let mut els = vec![PathEl::MoveTo(x + tl, y), PathEl::LineTo(x + w - tr, y)];
    if tr > 0.0 { els.push(PathEl::CubicTo(x + w - tr + tr * k, y, x + w, y + tr - tr * k, x + w, y + tr)); }
    els.push(PathEl::LineTo(x + w, y + h - br));
    if br > 0.0 { els.push(PathEl::CubicTo(x + w, y + h - br + br * k, x + w - br + br * k, y + h, x + w - br, y + h)); }
    els.push(PathEl::LineTo(x + bl, y + h));
    if bl > 0.0 { els.push(PathEl::CubicTo(x + bl - bl * k, y + h, x, y + h - bl + bl * k, x, y + h - bl)); }
    els.push(PathEl::LineTo(x, y + tl));
    if tl > 0.0 { els.push(PathEl::CubicTo(x, y + tl - tl * k, x + tl - tl * k, y, x + tl, y)); }
    els.push(PathEl::Close);
    PathData(els)
}

/// Символ точки рассеивания с центром (`x`, `y`) и полупоперечником `r`, как «Тип символа» Keynote.
fn symbol(shape: DataSymbol, x: f32, y: f32, r: f32, color: Color) -> Vec<Node> {
    let poly = |pts: &[(f32, f32)]| {
        let mut els: Vec<PathEl> = pts.iter().enumerate().map(|(k, &(a, b))| if k == 0 { PathEl::MoveTo(x + a, y + b) } else { PathEl::LineTo(x + a, y + b) }).collect();
        els.push(PathEl::Close);
        solid(PathData(els), color)
    };
    let stroke = |els: Vec<PathEl>| Node::Path(PathNode { path: PathData(els), fill: None, stroke: Some(StrokePaint { color, width: (r / 3.0).max(1.5), dash: Vec::new(), round: false, round_join: false }) });
    match shape {
        DataSymbol::None => Vec::new(),
        DataSymbol::Circle => vec![solid(crate::geometry::ellipse(x, y, r, r), color)],
        DataSymbol::Square => vec![solid(PathData::rect(x - r * 0.85, y - r * 0.85, r * 1.7, r * 1.7), color)],
        DataSymbol::Diamond => vec![poly(&[(0.0, -r), (r, 0.0), (0.0, r), (-r, 0.0)])],
        DataSymbol::Triangle => vec![poly(&[(0.0, -r), (r, r * 0.8), (-r, r * 0.8)])],
        DataSymbol::TriangleDown => vec![poly(&[(0.0, r), (r, -r * 0.8), (-r, -r * 0.8)])],
        DataSymbol::Cross => {
            let d = r * 0.8;
            vec![stroke(vec![PathEl::MoveTo(x - d, y - d), PathEl::LineTo(x + d, y + d), PathEl::MoveTo(x - d, y + d), PathEl::LineTo(x + d, y - d)])]
        }
        DataSymbol::Plus => vec![stroke(vec![PathEl::MoveTo(x - r, y), PathEl::LineTo(x + r, y), PathEl::MoveTo(x, y - r), PathEl::LineTo(x, y + r)])],
    }
}

/// Символ линейной и площадной Keynote (замер s46): белая середина и обводка цветом серии толщиной с линию;
/// `size` — ширина по внешнему краю обводки.
fn hollow_symbol(shape: DataSymbol, x: f32, y: f32, size: f32, color: Color) -> Vec<Node> {
    let h = ((size - LINE_W) / 2.0).max(0.5);
    let poly = |pts: &[(f32, f32)]| {
        let mut els: Vec<PathEl> = pts.iter().enumerate().map(|(k, &(a, b))| if k == 0 { PathEl::MoveTo(x + a, y + b) } else { PathEl::LineTo(x + a, y + b) }).collect();
        els.push(PathEl::Close);
        PathData(els)
    };
    let path = match shape {
        DataSymbol::None | DataSymbol::Cross | DataSymbol::Plus => return Vec::new(),
        DataSymbol::Circle => crate::geometry::ellipse(x, y, h, h),
        DataSymbol::Square => PathData::rect(x - h, y - h, h * 2.0, h * 2.0),
        DataSymbol::Diamond => poly(&[(0.0, -h), (h, 0.0), (0.0, h), (-h, 0.0)]),
        DataSymbol::Triangle => poly(&[(0.0, -h), (h, h * 0.8), (-h, h * 0.8)]),
        DataSymbol::TriangleDown => poly(&[(0.0, h), (h, -h * 0.8), (-h, -h * 0.8)]),
    };
    vec![Node::Path(PathNode { path, fill: Some(Paint::Solid(Color::rgb(255, 255, 255))), stroke: Some(StrokePaint { color, width: LINE_W, dash: Vec::new(), round: false, round_join: false }) })]
}

/// «Соедин. линии» через точки по порядку: ломаная или кривая Катмулла — Рома (проходит через все точки).
fn connect_path(pts: &[(f32, f32)], how: ConnectLine) -> PathData {
    let mut els = vec![PathEl::MoveTo(pts[0].0, pts[0].1)];
    for k in 1..pts.len() {
        let (b, c) = (pts[k - 1], pts[k]);
        if how == ConnectLine::Straight {
            els.push(PathEl::LineTo(c.0, c.1));
            continue;
        }
        let a = if k >= 2 { pts[k - 2] } else { b };
        let d = pts.get(k + 1).copied().unwrap_or(c);
        let c1 = (b.0 + (c.0 - a.0) / 6.0, b.1 + (c.1 - a.1) / 6.0);
        let c2 = (c.0 - (d.0 - b.0) / 6.0, c.1 - (d.1 - b.1) / 6.0);
        els.push(PathEl::CubicTo(c1.0, c1.1, c2.0, c2.1, c.0, c.1));
    }
    PathData(els)
}

fn line(x1: f32, y1: f32, x2: f32, y2: f32, color: Color) -> Node {
    line_w(x1, y1, x2, y2, color, 1.0)
}

fn line_w(x1: f32, y1: f32, x2: f32, y2: f32, color: Color, width: f32) -> Node {
    Node::Path(PathNode { path: PathData(vec![PathEl::MoveTo(x1, y1), PathEl::LineTo(x2, y2)]), fill: None, stroke: Some(StrokePaint { color, width, dash: Vec::new(), round: false, round_join: false }) })
}

/// Линия тренда: точки (дробный номер категории, значение), уравнение и R² подбора.
struct TrendFit {
    curve: Vec<(f64, f64)>,
    equation: Option<String>,
    r_squared: Option<f64>,
}

/// Линия тренда по точкам серии (X, место, значение); у категорий X — номер с 1, как у Keynote.
fn trend_curve(kind: TrendLine, o: &TrendOptions, points: &[(f64, f32, f64)]) -> TrendFit {
    let none = TrendFit { curve: Vec::new(), equation: None, r_squared: None };
    if points.len() < 2 {
        return none;
    }
    let xs: Vec<f64> = points.iter().map(|p| p.0).collect();
    let ys: Vec<f64> = points.iter().map(|p| p.2).collect();
    if kind == TrendLine::MovingAverage {
        let period = (o.period.max(2) as usize).min(points.len());
        let curve = (period - 1..points.len()).map(|k| (xs[k], ys[k + 1 - period..=k].iter().sum::<f64>() / period as f64)).collect();
        return TrendFit { curve, equation: None, r_squared: None };
    }
    let positive = ys.iter().all(|y| *y > 0.0);
    let ln = |v: &[f64]| v.iter().map(|x| x.ln()).collect::<Vec<_>>();
    let (f, equation): (Box<dyn Fn(f64) -> f64>, String) = match kind {
        TrendLine::Linear | TrendLine::MovingAverage => {
            let (a, b) = fit_line(&xs, &ys);
            (Box::new(move |x| a + b * x), polynomial_text(&[a, b]))
        }
        TrendLine::Logarithmic => {
            let (a, b) = fit_line(&ln(&xs), &ys);
            (Box::new(move |x| a + b * x.ln()), terms(&[(b, "ln(x)".into()), (a, String::new())]))
        }
        TrendLine::Power if positive => {
            let (a, b) = fit_line(&ln(&xs), &ln(&ys));
            (Box::new(move |x| (a + b * x.ln()).exp()), format!("y = {}x^{}", number(a.exp()), number(b)))
        }
        TrendLine::Exponential if positive => {
            let (a, b) = fit_line(&xs, &ln(&ys));
            (Box::new(move |x| (a + b * x).exp()), format!("y = {}e^({}x)", number(a.exp()), number(b)))
        }
        TrendLine::Polynomial => {
            let order = (o.order.clamp(2, 6) as usize).min(points.len() - 1);
            let k = fit_polynomial(&xs, &ys, order).unwrap_or_else(|| { let (a, b) = fit_line(&xs, &ys); vec![a, b] });
            let text = polynomial_text(&k);
            (Box::new(move |x| k.iter().rev().fold(0.0, |acc, c| acc * x + c)), text)
        }
        // Степенной и экспоненциальный тренд без положительных значений не строится.
        TrendLine::Power | TrendLine::Exponential => return none,
    };
    let mean = ys.iter().sum::<f64>() / ys.len() as f64;
    let total: f64 = ys.iter().map(|y| (y - mean).powi(2)).sum();
    let residual: f64 = xs.iter().zip(&ys).map(|(x, y)| (y - f(*x)).powi(2)).sum();
    let r_squared = if total < 1e-12 { 1.0 } else { 1.0 - residual / total };
    let (first, last) = (xs[0], xs[xs.len() - 1]);
    let curve = (0..=24).map(|k| { let x = first + (last - first) * k as f64 / 24.0; (x, f(x)) }).collect();
    TrendFit { curve, equation: Some(equation), r_squared: Some(r_squared) }
}

/// Число для уравнения: до двух знаков после запятой, без лишних нулей, запятая — как в русской версии.
fn number(v: f64) -> String {
    let t = format!("{:.2}", v);
    let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t };
    let t = if t == "-0" { "0".to_string() } else { t };
    t.replace('.', ",")
}

/// R² до четырёх знаков, без лишних нулей.
fn number_r2(v: f64) -> String {
    let t = format!("{:.4}", v.clamp(0.0, 1.0));
    t.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

/// «y = …» из слагаемых (коэффициент, множитель); нулевые пропускаются, у множителя единица не пишется.
fn terms(parts: &[(f64, String)]) -> String {
    let mut out = String::from("y =");
    let mut first = true;
    for (c, x) in parts {
        let text = number(c.abs());
        if text == "0" {
            continue;
        }
        let sign = if *c < 0.0 { "−" } else { "+" };
        out.push_str(&match (first, *c < 0.0) {
            (true, false) => " ".to_string(),
            (true, true) => " −".to_string(),
            (false, _) => format!(" {sign} "),
        });
        if !(text == "1" && !x.is_empty()) {
            out.push_str(&text);
        }
        out.push_str(x);
        first = false;
    }
    if first {
        out.push_str(" 0");
    }
    out
}

/// Многочлен по коэффициентам от младшего: старшие степени первыми.
fn polynomial_text(k: &[f64]) -> String {
    const POW: [&str; 7] = ["", "x", "x²", "x³", "x⁴", "x⁵", "x⁶"];
    let parts: Vec<(f64, String)> = k.iter().enumerate().rev().map(|(p, c)| (*c, POW[p].to_string())).collect();
    terms(&parts)
}

/// Прямая наименьших квадратов: y = a + b·x.
fn fit_line(xs: &[f64], ys: &[f64]) -> (f64, f64) {
    let n = xs.len() as f64;
    let (sx, sy) = (xs.iter().sum::<f64>(), ys.iter().sum::<f64>());
    let sxx: f64 = xs.iter().map(|x| x * x).sum();
    let sxy: f64 = xs.iter().zip(ys).map(|(x, y)| x * y).sum();
    let d = n * sxx - sx * sx;
    let b = if d.abs() < 1e-12 { 0.0 } else { (n * sxy - sx * sy) / d };
    ((sy - b * sx) / n, b)
}

/// Многочлен наименьших квадратов степени `order`: коэффициенты от свободного члена; нет — точек мало.
fn fit_polynomial(xs: &[f64], ys: &[f64], order: usize) -> Option<Vec<f64>> {
    let m = order + 1;
    // Нормальные уравнения и метод Гаусса с выбором главного элемента.
    let mut a: Vec<Vec<f64>> = (0..m)
        .map(|r| {
            let mut row: Vec<f64> = (0..m).map(|c| xs.iter().map(|x| x.powi((r + c) as i32)).sum()).collect();
            row.push(xs.iter().zip(ys).map(|(x, y)| x.powi(r as i32) * y).sum());
            row
        })
        .collect();
    for col in 0..m {
        let pivot = (col..m).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, pivot);
        for r in 0..m {
            if r != col {
                let f = a[r][col] / a[col][col];
                for c in col..=m {
                    a[r][c] -= f * a[col][c];
                }
            }
        }
    }
    Some((0..m).map(|r| a[r][m] / a[r][r]).collect())
}

/// Линия сетки по её виду: тип (штрих), цвет (нет — `fallback`), толщина и тень.
fn grid_line(x1: f32, y1: f32, x2: f32, y2: f32, g: &GridLine, fallback: Color) -> Vec<Node> {
    let width = g.width.max(0.25) as f32;
    let dash = match g.style {
        LineStyle::Solid => Vec::new(),
        LineStyle::Dash => vec![4.0 * width, 3.0 * width],
        LineStyle::RoundDash => vec![width, 2.0 * width],
    };
    let seg = |dx: f32, dy: f32, color: Color| Node::Path(PathNode { path: PathData(vec![PathEl::MoveTo(x1 + dx, y1 + dy), PathEl::LineTo(x2 + dx, y2 + dy)]), fill: None, stroke: Some(StrokePaint { color, width, dash: dash.clone(), round: false, round_join: false }) });
    let mut out = Vec::new();
    if g.shadow {
        out.push(seg(1.5, 1.5, Color::rgba(0, 0, 0, 50)));
    }
    out.push(seg(0.0, 0.0, g.color.unwrap_or(fallback)));
    out
}

/// Деление длиной 8 пт поперёк оси в точке (`x`, `y`): у нижней оси (`bottom`) — по вертикали,
/// у левой — по горизонтали; «Внутри» — в область построения, «Снаружи» — от неё.
fn tick(kind: TickMarks, x: f32, y: f32, bottom: bool, color: Color, width: f32) -> Option<Node> {
    const L: f32 = 8.0;
    let (from, to) = match kind {
        TickMarks::None => return None,
        TickMarks::Inside => (-L, 0.0),
        TickMarks::Center => (-L / 2.0, L / 2.0),
        TickMarks::Outside => (0.0, L),
    };
    Some(if bottom { line_w(x, y + from, x, y + to, color, width) } else { line_w(x - to, y, x - from, y, color, width) })
}

/// «Автоподбор меток категорий»: каждая какая подпись помещается без наложения; «Все» — каждая.
fn category_step(c: &ChartObject, ca: &CategoryAxis, horizontal: bool, group: f32) -> usize {
    if ca.label_mode == CategoryLabels::All || group <= 0.0 {
        return 1;
    }
    let size = (LABEL_SIZE * c.look.font_scale) as f32;
    let widest = c.categories.iter().map(|s| s.chars().count()).max().unwrap_or(0) as f32 * size * 0.6;
    let need = match (horizontal, ca.label_angle) {
        (true, _) | (false, LabelAngle::LeftVertical | LabelAngle::RightVertical) => LABEL_H,
        (false, LabelAngle::LeftDiagonal | LabelAngle::RightDiagonal) => LABEL_H * 1.42,
        (false, LabelAngle::Horizontal) => widest + 8.0,
    };
    (need / group).ceil().max(1.0) as usize
}

/// Масштаб оси значений: от, до и число делений — из «Мин.», «Макс.» и «Основных шагов»
/// или, где их нет, по данным круглыми числами.
/// У пузырьковой, как у Keynote, шкалы с запасом: край не ближе наибольшего пузыря (≤ ⅛ поля).
fn room(c: &ChartObject, m: f64) -> f64 {
    if c.kind.bubbles() { m * 8.0 / 7.0 } else { m }
}

/// Шкала оси X точечной и пузырьковой: по наибольшему X круглыми числами — (мин., макс., делений).
fn x_range(c: &ChartObject) -> (f64, f64, u32) {
    value_range(&ValueAxis::default(), room(c, c.max_x()))
}

/// Шкала оси значений (левой): по «Осям» и данным.
fn primary_range(c: &ChartObject) -> (f64, f64, u32) {
    let va = &c.axes.value;
    if va.scale == AxisScale::Logarithmic { log_range(va, c) } else { value_range(va, room(c, c.max_value())) }
}

/// Шкалы, которые рисует диаграмма, а «Оси» не задают: X точечной и пузырьковой и правая Y2 двухосной
/// (мин., макс., делений) — чтобы PowerPoint показал то же.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartScales {
    pub x: (f64, f64, u32),
    pub y2: (f64, f64, u32),
}

pub fn chart_scales(c: &ChartObject) -> ChartScales {
    ChartScales { x: x_range(c), y2: secondary_range(c.max_secondary(), primary_range(c).2) }
}

fn value_range(a: &ValueAxis, data_max: f64) -> (f64, f64, u32) {
    let lo = a.min.unwrap_or(0.0);
    let (hi, ticks) = match a.max {
        Some(hi) if hi > lo => {
            let auto = value_ticks(hi - lo).1;
            (hi, a.steps.unwrap_or(auto))
        }
        _ => {
            let (step, ticks) = value_ticks((data_max - lo).max(0.0));
            (lo + step * ticks as f64, a.steps.unwrap_or(ticks))
        }
    };
    (lo, hi, ticks.clamp(1, 50))
}

/// Логарифмическая шкала: от степени 10 под наименьшим положительным значением до степени над наибольшим,
/// деление на каждую степень; «Мин.» и «Макс.» (положительные) задают края.
fn log_range(a: &ValueAxis, c: &ChartObject) -> (f64, f64, u32) {
    let values = c.series.iter().flat_map(|s| s.values.iter().flatten().copied()).filter(|v| *v > 0.0);
    let (small, big) = values.fold((f64::MAX, 0.0f64), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let lo = a.min.filter(|m| *m > 0.0).unwrap_or(if small == f64::MAX { 1.0 } else { 10f64.powf(small.log10().floor()) });
    let hi = a.max.filter(|m| *m > lo).unwrap_or_else(|| 10f64.powf(big.max(lo * 10.0).log10().ceil()));
    let decades = (hi.log10() - lo.log10()).round().max(1.0) as u32;
    (lo, hi, a.steps.unwrap_or(decades).clamp(1, 50))
}

/// Толщина линии серии у линейной, смешанной и двухосной (замер s42).
const LINE_W: f32 = 5.5;
/// «Авто» у символов линейной и площадной: ширина по внешнему краю (замер s46).
const LINE_SYMBOL_AUTO: f32 = 21.0;

/// Шкала правой оси двухосной: от нуля, `ticks` делений круглым шагом, чтобы вместить `data_max`.
fn secondary_range(data_max: f64, ticks: u32) -> (f64, f64, u32) {
    let ticks = ticks.max(1);
    let step = nice_step(data_max.max(0.0) / ticks as f64);
    (0.0, step * ticks as f64, ticks)
}

/// Наименьшее «круглое» число (1, 2, 2.5, 5 × 10ⁿ) не меньше `raw`.
fn nice_step(raw: f64) -> f64 {
    if raw <= 0.0 {
        return 1.0;
    }
    let pow = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * pow).find(|s| *s >= raw * (1.0 - 1e-9)).unwrap_or(10.0 * pow)
}

/// Шаг сетки «круглым» числом (1, 2, 2.5, 5 × 10ⁿ) и число делений (4–6).
fn value_ticks(max: f64) -> (f64, u32) {
    if max <= 0.0 {
        return (1.0, 4);
    }
    let raw = max / 4.0;
    let pow = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * pow).find(|s| *s >= raw).unwrap_or(10.0 * pow);
    (step, (max / step).ceil().max(1.0) as u32)
}


/// Сектор кольца от угла `a0` до `a1` (радианы, по часовой стрелке в координатах экрана).
fn wedge(cx: f32, cy: f32, r: f32, inner: f32, a0: f32, a1: f32) -> PathData {
    let pt = |rad: f32, a: f32| (cx + rad * a.cos(), cy + rad * a.sin());
    let mut els = Vec::new();
    let (sx, sy) = pt(r, a0);
    if inner > 0.0 {
        els.push(PathEl::MoveTo(sx, sy));
    } else {
        els.push(PathEl::MoveTo(cx, cy));
        els.push(PathEl::LineTo(sx, sy));
    }
    arc(&mut els, cx, cy, r, a0, a1);
    if inner > 0.0 {
        let (ex, ey) = pt(inner, a1);
        els.push(PathEl::LineTo(ex, ey));
        arc(&mut els, cx, cy, inner, a1, a0);
    }
    els.push(PathEl::Close);
    PathData(els)
}

/// Дуга кривыми Безье частями не больше четверти круга; начало — текущая точка.
fn arc(els: &mut Vec<PathEl>, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) {
    let parts = ((a1 - a0).abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = (a1 - a0) / parts as f32;
    let k = 4.0 / 3.0 * (step / 4.0).tan();
    for p in 0..parts {
        let (s, e) = (a0 + step * p as f32, a0 + step * (p + 1) as f32);
        let (c1x, c1y) = (cx + r * (s.cos() - k * s.sin()), cy + r * (s.sin() + k * s.cos()));
        let (c2x, c2y) = (cx + r * (e.cos() + k * e.sin()), cy + r * (e.sin() - k * e.cos()));
        els.push(PathEl::CubicTo(c1x, c1y, c2x, c2y, cx + r * e.cos(), cy + r * e.sin()));
    }
}

/// Ширина набранной строки: от левого края первого глифа до конца последнего.
fn text_width(nodes: &[Node]) -> f32 {
    fn walk(nodes: &[Node], lo: &mut f32, hi: &mut f32) {
        for n in nodes {
            match n {
                Node::Group(g) => walk(&g.children, lo, hi),
                Node::Glyphs(r) => {
                    for g in &r.glyphs {
                        *lo = lo.min(g.x);
                        *hi = hi.max(g.x + g.advance);
                    }
                }
                _ => {}
            }
        }
    }
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    walk(nodes, &mut lo, &mut hi);
    if hi > lo { hi - lo } else { 0.0 }
}
