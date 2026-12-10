//! Вёрстка текста объекта: абзацы, перенос строк, маркеры списков, автоподбор кегля.
use std::collections::HashMap;

use cosmic_text::{fontdb, Align, Attrs, Buffer, CacheKeyFlags, Family, FeatureTag, FontFeatures, Metrics, Shaping, Style, Weight, Wrap};

use mk_model::*;

use crate::fonts::{FontLibrary, FontState};
use crate::line_box::{FontLineMetrics, LineBox, LinePlace};
use crate::scene::*;

/// Размер текста при заданной ширине (для автоподбора высоты рамки в редакторе).
#[derive(Clone, Debug, PartialEq)]
pub struct TextMeasure {
    pub height: f64,
    pub line_count: u32,
}

/// Высота текста при ширине области текста `width` (без внутренних отступов).
pub fn measure_text(theme: &Theme, content: &TextContent, width: f64, fonts: &FontLibrary) -> TextMeasure {
    let mut st = fonts.state.lock();
    let mut collector = FontCollector::default();
    let laid = layout_text(&mut st, theme, content, width as f32, f32::INFINITY, 1.0, &mut collector);
    TextMeasure { height: laid.height as f64, line_count: laid.line_count }
}

/// Естественный размер текстового блока с учётом внутренних отступов (не шире `max_width`):
/// та же вёрстка `layout_text` / `line_box`, что рисует слайд. Используется при импорте
/// авто-подбираемых текстовых блоков Keynote (`size = (0, 0)`).
pub fn measure_text_box_size(theme: &Theme, content: &TextContent, max_width: f64, fonts: &FontLibrary) -> Size {
    fn max_glyph_right(nodes: &[Node], hi: &mut f32) {
        for n in nodes {
            match n {
                Node::Group(g) => max_glyph_right(&g.children, hi),
                Node::Glyphs(r) => {
                    for g in &r.glyphs {
                        let edge = g.x + g.advance;
                        if edge.is_finite() {
                            *hi = hi.max(edge);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let fin = |v: f64| if v.is_finite() { v.max(0.0) } else { 0.0 };
    let ins = &content.insets;
    let insets_h = fin(ins.left) + fin(ins.right);
    let insets_v = fin(ins.top) + fin(ins.bottom);
    let max_w = if max_width.is_finite() { max_width.max(32.0) } else { 1920.0 };
    let inner_max = (max_w - insets_h).max(32.0) as f32;
    let mut st = fonts.state.lock();
    let mut collector = FontCollector::default();
    let laid = layout_text(&mut st, theme, content, inner_max, f32::INFINITY, 1.0, &mut collector);
    let mut max_right = 0.0_f32;
    for p in &laid.paragraphs {
        max_glyph_right(p, &mut max_right);
    }
    let w_raw = (if max_right.is_finite() { max_right as f64 } else { 0.0 }) + 4.0 + insets_h;
    let h_raw = (if laid.height.is_finite() { laid.height as f64 } else { 0.0 }) + insets_v;
    let w = w_raw.clamp(32.0, max_w);
    let h = h_raw.max(24.0);
    Size::new(w.ceil(), h.ceil())
}

/// Высота текста ячейки таблицы при ширине `width`, как её считает Keynote при подгонке строки:
/// без межстрочного зазора под последней строкой (одна строка — подъём и спуск шрифта).
pub fn measure_cell_text(theme: &Theme, content: &TextContent, width: f64, fonts: &FontLibrary) -> f64 {
    let mut st = fonts.state.lock();
    let mut collector = FontCollector::default();
    let laid = layout_text(&mut st, theme, content, width as f32, f32::INFINITY, 1.0, &mut collector);
    (laid.height - laid.last_gap).max(0.0) as f64
}

/// Одинарная строка стиля `style` по его шрифту (как у Keynote): «Не менее» при экспорте в PPTX.
pub fn style_natural_line_height(style: &ResolvedCharStyle, fonts: &FontLibrary) -> f64 {
    let mut st = fonts.state.lock();
    let single = LineRule { rule: LineSpacingRule::Multiple, value: 1.0 };
    style_line_box(&mut st, style, single, LinePlace::ColumnTop).height as f64
}

/// Строки абзаца для поля ввода — по той же формуле и тому же шрифту, что вёрстка слайда.
pub fn paragraph_line_boxes(query: &crate::LineBoxQuery, fonts: &FontLibrary) -> crate::ParagraphLineBoxes {
    let mut style = ResolvedCharStyle::from_partial(&query.style);
    let mut st = fonts.state.lock();
    style.font_family = st.resolve_family(&style.font_family).to_string();
    let rule = LineRule { rule: query.rule, value: query.value as f32 };
    let single = LineRule { rule: LineSpacingRule::Multiple, value: 1.0 };
    let next = style_line_box(&mut st, &style, rule, LinePlace::Next);
    let metrics = style_face(&mut st, &style).map(|(id, weight)| st.line_metrics(id, weight)).unwrap_or(FontLineMetrics::FALLBACK);
    crate::ParagraphLineBoxes {
        column_top: style_line_box(&mut st, &style, rule, LinePlace::ColumnTop),
        next,
        natural: style_line_box(&mut st, &style, single, LinePlace::ColumnTop).height,
        multiple: crate::line_box::line_multiple_for_height(metrics, line_size(&style), next.height),
    }
}

/// Где текст лёг в рамке `width × height` (вместе с отступами) — так же, как
/// на слайде: с автоподбором кегля и вертикальным выравниванием.
#[derive(Clone, Debug, PartialEq)]
pub struct TextPlacement {
    pub line_count: u32,
    /// Высота строк текста.
    pub height: f64,
    /// Верх первой и низ последней строки от верхнего края рамки.
    pub top: f64,
    pub bottom: f64,
    /// Масштаб кегля автоподбора, 1 — не уменьшен.
    pub scale: f64,
    /// На сколько текст не помещается в область текста (0 — помещается).
    pub overflow: f64,
    /// Часть текста не поместилась в последнюю колонку и не видна (у Keynote — значок под рамкой).
    pub clipped: bool,
}

pub fn place_text(theme: &Theme, content: &TextContent, width: f64, height: f64, fonts: &FontLibrary) -> TextPlacement {
    place(theme, content, width, height, fonts, false)
}

/// То же для текста фигуры: как у Keynote 14.5, строки, что не влезли, скрыты
/// (`clipped`), видимые стоят по выравниванию; `overflow` — на сколько не влез весь текст.
pub fn place_shape_text(theme: &Theme, content: &TextContent, width: f64, height: f64, fonts: &FontLibrary) -> TextPlacement {
    place(theme, content, width, height, fonts, true)
}

fn place(theme: &Theme, content: &TextContent, width: f64, height: f64, fonts: &FontLibrary, hide_overflow: bool) -> TextPlacement {
    let ins = &content.insets;
    let area_w = (width - ins.left - ins.right).max(1.0) as f32;
    let area_h = (height - ins.top - ins.bottom).max(0.0) as f32;
    let mut st = fonts.state.lock();
    let scale = fit_scale(&mut st, theme, content, area_w, area_h);
    let mut collector = FontCollector::default();
    let laid = layout_text_in(&mut st, theme, content, TextArea { width: area_w, height: area_h, scale, wrap: true, hide_overflow }, &mut collector);
    let whole = if laid.clipped && content.columns <= 1 { layout_text(&mut st, theme, content, area_w, area_h, scale, &mut collector).height } else { laid.height };
    let free = area_h - laid.height;
    let dy = match content.vertical_align {
        VerticalAlign::Top => 0.0,
        VerticalAlign::Middle => free / 2.0,
        VerticalAlign::Bottom => free,
    };
    let top = ins.top + dy as f64;
    TextPlacement {
        line_count: laid.line_count,
        height: laid.height as f64,
        top,
        bottom: top + laid.height as f64,
        scale: scale as f64,
        overflow: (whole - area_h).max(0.0) as f64,
        clipped: laid.clipped,
    }
}

/// Во сколько раз уменьшен кегль текста в области `width × height`
/// (без внутренних отступов): автоподбор «Уменьшать текст». 1 — не уменьшен.
/// Поле ввода показывает текст тем же кеглем, что и слайд.
pub fn text_fit_scale(theme: &Theme, content: &TextContent, width: f64, height: f64, fonts: &FontLibrary) -> f64 {
    let mut st = fonts.state.lock();
    fit_scale(&mut st, theme, content, width as f32, height as f32) as f64
}

/// Самый крупный масштаб кегля, при котором текст помещается (только для `ShrinkText`).
pub(crate) fn fit_scale(st: &mut FontState, theme: &Theme, content: &TextContent, width: f32, height: f32) -> f32 {
    if content.autofit != AutoFit::ShrinkText {
        return 1.0;
    }
    let mut probe = FontCollector::default();
    let fits = |laid: LaidOutText| !laid.clipped && laid.height <= height;
    if fits(layout_text(st, theme, content, width, height, 1.0, &mut probe)) {
        return 1.0;
    }
    let (mut lo, mut hi) = (0.05f32, 1.0f32);
    for _ in 0..10 {
        let mid = (lo + hi) / 2.0;
        let mut probe = FontCollector::default();
        if fits(layout_text(st, theme, content, width, height, mid, &mut probe)) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Шрифты, попавшие в сцену.
#[derive(Default)]
pub(crate) struct FontCollector {
    pub fonts: Vec<SceneFont>,
    index: HashMap<fontdb::ID, usize>,
}

impl FontCollector {
    fn index_of(&mut self, st: &mut FontState, id: fontdb::ID, weight: Weight) -> usize {
        if let Some(i) = self.index.get(&id) {
            return *i;
        }
        let (data, index, family) = st.face_data(id).unwrap_or_else(|| (std::sync::Arc::from(&[][..]), 0, String::new()));
        self.fonts.push(SceneFont { family, data, index, weight: weight.0, id });
        let i = self.fonts.len() - 1;
        self.index.insert(id, i);
        i
    }
}

pub(crate) struct LaidOutText {
    /// Узлы каждого абзаца, координаты от левого верхнего угла области текста.
    pub paragraphs: Vec<Vec<Node>>,
    pub height: f32,
    pub line_count: u32,
    /// Часть текста не поместилась в последнюю колонку и не видна.
    pub clipped: bool,
    /// Зазор под последней строкой: высота строки минус подъём и спуск шрифта.
    pub last_gap: f32,
}

/// Правило высоты строки: множитель, «ровно» или «не менее».
#[derive(Clone, Copy)]
struct LineRule {
    rule: LineSpacingRule,
    value: f32,
}

impl LineRule {
    /// Строка шрифта `metrics` кеглем `size` по этому правилу — общая формула [`crate::line_box`].
    fn line(&self, metrics: FontLineMetrics, size: f32, place: LinePlace) -> LineBox {
        crate::line_box(metrics, size, self.rule, self.value, place)
    }
}

/// Метрики для cosmic-text. Высоту строки и место базовой линии ставим сами ([`LineRule::line`]),
/// а на перенос строк высота строки cosmic-text не влияет — даём ей кегль.
fn cosmic_metrics(size: f32) -> Metrics {
    Metrics::new(size, size)
}

/// Строка по шрифтам её глифов (у индексов — исходный кегль, как у Keynote); пустая — по стилю `first`.
fn glyphs_line_box(st: &mut FontState, glyphs: &[cosmic_text::LayoutGlyph], styles: &[ResolvedCharStyle], first: &ResolvedCharStyle, rule: LineRule, place: LinePlace) -> LineBox {
    let mut line: Option<LineBox> = None;
    for g in glyphs {
        let style = &styles[g.metadata.min(styles.len() - 1)];
        let b = rule.line(st.line_metrics(g.font_id, g.font_weight), line_size(style), place);
        line = Some(line.map_or(b, |l| l.union(b)));
    }
    line.unwrap_or_else(|| style_line_box(st, first, rule, place))
}

/// Строка одного стиля (по шрифту, которым он набирается).
fn style_line_box(st: &mut FontState, style: &ResolvedCharStyle, rule: LineRule, place: LinePlace) -> LineBox {
    let metrics = style_face(st, style).map(|(id, weight)| st.line_metrics(id, weight)).unwrap_or(FontLineMetrics::FALLBACK);
    rule.line(metrics, line_size(style), place)
}

/// Начертание, которым набирается стиль (по букве «H»).
fn style_face(st: &mut FontState, style: &ResolvedCharStyle) -> Option<(fontdb::ID, Weight)> {
    let size = style.font_size as f32;
    let mut buffer = Buffer::new(&mut st.system, cosmic_metrics(size));
    buffer.set_wrap(Wrap::None);
    let a = attrs_for(st, style).metadata(0);
    buffer.set_rich_text([("H", a.clone())], &a, Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut st.system, false);
    buffer.layout_runs().next().and_then(|r| r.glyphs.first().map(|g| (g.font_id, g.font_weight)))
}

/// Кусок текста абзаца с номером стиля (после смены регистра).
#[derive(Clone)]
struct Piece {
    text: String,
    style: usize,
}

/// Одна визуальная строка из вёрстки.
struct Line {
    text: String,
    /// Строка верхней в колонке и строка под другой строкой (высота и база от верха).
    column_top: LineBox,
    next: LineBox,
    glyphs: Vec<cosmic_text::LayoutGlyph>,
}

/// Колонки области текста: строки идут сверху вниз, переполнение — в следующую колонку.
struct Flow {
    columns: usize,
    col_width: f32,
    gap: f32,
    col_height: f32,
    col: usize,
    y: f32,
    max_y: f32,
    /// Низ строк каждой колонки — для выравнивания по вертикали каждой колонки отдельно.
    col_bottom: Vec<f32>,
    /// Текст не поместился в последнюю колонку: как у Keynote (замер Q40), эта строка
    /// и всё после неё не видны.
    clipped: bool,
    /// Прятать строки, что не влезли, и в одной колонке (текст фигуры, замер 05.12).
    hide_overflow: bool,
}

impl Flow {
    /// Место для строки высотой `h`: (сдвиг колонки по x, верх строки).
    fn place(&mut self, h: f32) -> (f32, f32) {
        if self.col + 1 < self.columns && self.y > 0.0 && self.y + h > self.col_height + 0.01 {
            self.col += 1;
            self.y = 0.0;
        }
        if (self.columns > 1 || self.hide_overflow) && self.y > 0.0 && self.y + h > self.col_height + 0.01 {
            self.clipped = true;
        }
        let top = self.y;
        if self.clipped {
            return (self.col_x(), top);
        }
        self.y += h;
        self.max_y = self.max_y.max(self.y);
        self.col_bottom[self.col] = self.col_bottom[self.col].max(self.y);
        (self.col as f32 * (self.col_width + self.gap), top)
    }

    /// Строка высотой `h` встанет в начало колонки: первая в тексте или переносится в следующую колонку.
    fn starts_column(&self, h: f32) -> bool {
        self.y <= 0.0 || (self.col + 1 < self.columns && self.y + h > self.col_height + 0.01)
    }

    fn col_x(&self) -> f32 {
        self.col as f32 * (self.col_width + self.gap)
    }
}

/// Доля кегля у строчных букв капители.
const SMALL_CAPS_SCALE: f64 = 0.8;

/// Разложить текст в области шириной `width` и высотой `height` (для колонок);
/// `scale` уменьшает кегль (автоподбор).
pub(crate) fn layout_text(st: &mut FontState, theme: &Theme, content: &TextContent, width: f32, height: f32, scale: f32, fonts: &mut FontCollector) -> LaidOutText {
    layout_text_in(st, theme, content, TextArea { width, height, scale, wrap: true, hide_overflow: false }, fonts)
}

/// Область раскладки: размер, масштаб кегля, перенос строк и прятать ли то, что не влезло.
#[derive(Clone, Copy)]
pub(crate) struct TextArea {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub wrap: bool,
    /// Как у Keynote 14.5 (замер 05.12): в фигуре видны только целые строки, что влезли.
    pub hide_overflow: bool,
}

/// Разложить текст в области `area`.
pub(crate) fn layout_text_in(st: &mut FontState, theme: &Theme, content: &TextContent, area: TextArea, fonts: &mut FontCollector) -> LaidOutText {
    let TextArea { width, height, scale, wrap, hide_overflow } = area;
    let cascade = TextStyleCascade::new(theme, content);
    let columns = content.columns.clamp(1, 16) as usize;
    let gap = if columns > 1 { content.column_gap as f32 } else { 0.0 };
    let col_width = ((width - gap * (columns - 1) as f32) / columns as f32).max(1.0);
    let mut flow = Flow { columns, col_width, gap, col_height: height, col: 0, y: 0.0, max_y: 0.0, col_bottom: vec![0.0; columns], clipped: false, hide_overflow };
    let mut node_cols: Vec<Vec<usize>> = Vec::new();
    let mut line_count = 0;
    let mut paragraphs: Vec<Vec<Node>> = Vec::new();
    let mut list_counter = ListCounter::default();
    let mut units = UnitCounter::default();
    let mut last_gap = 0.0;
    // Рамка из нескольких абзацев: её граница и верх.
    let mut group_border: Option<ParagraphBorder> = None;
    let mut group_top = 0.0f32;

    for (index, para) in content.body.paragraphs.iter().enumerate() {
        let ps = cascade.paragraph_of(para);
        let level = (para.level as usize).min(9);
        let (styles, mut pieces) = paragraph_pieces(para, &cascade, st, scale);
        let first = styles[pieces[0].style].clone();
        let base_size = line_size(&first);
        let rule = LineRule { rule: ps.line_spacing_rule, value: ps.line_spacing as f32 * if ps.line_spacing_rule == LineSpacingRule::Multiple { 1.0 } else { scale } };
        let line_height = style_line_box(st, &first, rule, LinePlace::Next).height;
        // Направление письма: своё у абзаца или по первой букве текста, как у Keynote. Справа
        // налево строки, маркер, буквица и отступы зеркальны: «слева» — от начала строки.
        let text: String = pieces.iter().map(|p| p.text.as_str()).collect();
        let rtl = ps.direction.unwrap_or_else(|| TextDirection::of_text(&text)) == TextDirection::RightToLeft;
        let mark = ps.direction.map(direction_mark);
        let mirror = |x: f32, w: f32| if rtl { col_width - x - w } else { x };

        // Маркер списка: символ или номер (вид номера, «Начать с», многоуровневый), как у Keynote.
        let bullet_text = list_counter.label(&ps.bullet, level);

        // Как у Keynote: «Перед абзацем» у первого абзаца объекта не ставится — текст начинается от вставки.
        if index > 0 {
            flow.y += ps.space_before as f32 * scale;
        }
        // «Границы абзаца» (замеры B4, B6): линия над абзацем отодвигает текст на «Сдвиг границы»
        // и толщину, под абзацем — так же. С боковой линией соседние абзацы с той же границей
        // сливаются в одну рамку: линия над первым, сбоку — сплошь, места под рамкой Keynote не оставляет.
        let border = ps.border.as_ref().filter(|b| b.stroke.width > 0.0 && (b.top || b.bottom || b.left || b.right));
        let sided = border.is_some_and(|b| b.left || b.right);
        let joins_prev = sided && border.is_some() && border == group_border.as_ref();
        let joins_next = sided
            && content.body.paragraphs.get(index + 1).is_some_and(|next| cascade.paragraph_of(next).border.as_ref() == border);
        let border_gap = border.map(|b| (b.offset + b.stroke.width) as f32 * scale).unwrap_or(0.0);
        let (para_col, para_top) = (flow.col, flow.y);
        if !joins_prev {
            group_top = para_top;
        }
        if border.is_some_and(|b| b.top) && !joins_prev {
            flow.y += border_gap;
        }
        let level_indent = level as f32 * ps.indent_per_level as f32;
        let left = level_indent + ps.left_indent as f32;
        // Где маркер и где текст.
        // «Пункт › Размер» — доля кегля первого куска. Маркер растёт вокруг своей середины,
        // а первая строка начинается не раньше, чем кончается маркер; следующие — на отступе,
        // как у Keynote.
        let bullet = bullet_text.map(|b| {
            let color = ps.bullet_color.unwrap_or(first.color);
            let font_size = first.font_size * ps.bullet_size;
            let style = ResolvedCharStyle { underline: false, strikethrough: false, color, font_size, ..first.clone() };
            let (advance, middle) = bullet_metrics(st, &b, &style);
            let grow = ps.bullet_size as f32;
            let drop = if grow > 0.0 { middle * (1.0 - 1.0 / grow) } else { 0.0 };
            (b, style, advance, drop)
        });
        // «Пункты‑картинки»: квадрат со стороной «Размер» × высота шрифта, середина — на середине шрифта.
        let picture = match &ps.bullet {
            Bullet::Image { picture } => {
                let (em, middle) = font_box(st, &first);
                Some((picture.clone(), first.font_size as f32 * ps.bullet_size as f32 * em, first.font_size as f32 * middle))
            }
            _ => None,
        };
        let marker_advance = bullet.as_ref().map(|b| b.2).or(picture.as_ref().map(|p| p.1));
        let mut bullet_push = 0.0;
        let (bullet_x, text_x) = if let Some(advance) = marker_advance {
            let bx = left + ps.bullet_indent.unwrap_or(0.0) as f32;
            let indent = ps.text_indent.map(|v| v as f32).unwrap_or(mk_model::default_text_indent(first.font_size) as f32);
            bullet_push = (advance - indent).max(0.0);
            (bx, bx + indent)
        } else {
            (left, left)
        };
        let avail = (col_width - text_x - ps.right_indent as f32).max(1.0);

        // Буквица: первая буква крупно, первые строки сдвинуты вправо.
        let drop_lines = if marker_advance.is_none() { ps.drop_cap_lines as usize } else { 0 };
        let mut drop_cap = None;
        if drop_lines > 0 {
            if let Some(cap) = take_first_char(&mut pieces) {
                let cap_size = ((drop_lines as f32 - 1.0) * line_height / 0.72 + base_size).max(base_size);
                let cap_style = ResolvedCharStyle { font_size: cap_size as f64, underline: false, strikethrough: false, ..styles[cap.1].clone() };
                let cap_w = shape_width(st, &cap.0, &cap_style);
                drop_cap = Some((cap.0, cap_style, cap_w + cap_size * 0.08, cap_w));
            }
        }

        // Первые строки со своей шириной и сдвигом, остальные — как обычно.
        let mut lead: Vec<(f32, f32)> = Vec::new();
        if let Some((_, _, cap_w, _)) = &drop_cap {
            lead = vec![(text_x + cap_w, (avail - cap_w).max(1.0)); drop_lines];
        } else if bullet_push > 0.0 {
            lead.push((text_x + bullet_push, (avail - bullet_push).max(1.0)));
        } else if marker_advance.is_none() && ps.first_line_indent != 0.0 {
            let first_x = (text_x + ps.first_line_indent as f32).max(0.0);
            lead.push((first_x, (col_width - first_x - ps.right_indent as f32).max(1.0)));
        }

        let align = match ps.align {
            // «Авто» уже решено по тексту абзаца (paragraph_of).
            TextAlign::Left | TextAlign::Auto => Align::Left,
            TextAlign::Center => Align::Center,
            TextAlign::Right => Align::Right,
            TextAlign::Justify => Align::Justified,
        };
        let mut nodes = Vec::new();
        // Маркер и буквица появляются вместе с первым словом и первой буквой абзаца.
        units.end_word();
        let first_unit = [units.word, units.chr];
        if drop_cap.is_some() {
            units.chr += 1;
            units.in_word = true;
        }
        let mut first_line: Option<(f32, f32, f32)> = None; // (сдвиг колонки, верх, базовая линия)
        let mut first_col = flow.col;
        let mut cols: Vec<usize> = Vec::new();
        let mut lines: Vec<(Line, f32)> = Vec::new();
        let mut remaining = Some(pieces);
        for (x, w) in lead {
            let Some(p) = remaining.take() else { break };
            let mut shaped = shape(st, &p, &styles, rule, base_size, w, align, wrap, mark);
            let line = shaped.remove(0);
            remaining = cut_after(&line, &p);
            lines.push((line, mirror(x, w)));
        }
        if let Some(p) = remaining {
            for line in shape(st, &p, &styles, rule, base_size, avail, align, wrap, mark) {
                lines.push((line, mirror(text_x, avail)));
            }
        }
        let last_ink = lines.last().map(|(last, _)| {
            // Подъём и спуск — по самому крупному шрифту последней строки.
            let mut ink = 0.0f32;
            for g in &last.glyphs {
                let style = &styles[g.metadata.min(styles.len() - 1)];
                ink = ink.max(font_box(st, style).0 * style.font_size as f32);
            }
            if last.glyphs.is_empty() {
                ink = font_box(st, &first).0 * base_size;
            }
            ink
        });
        let line_total = lines.len();
        for (i, (line, x)) in lines.into_iter().enumerate() {
            // Как у Keynote (замеры Q30, Q38, T4): верхняя строка колонки — одинарной высоты,
            // интервал абзаца меняет место над следующими строками.
            let b = if line_count == 0 || flow.starts_column(line.next.height) { line.column_top } else { line.next };
            if i + 1 == line_total {
                last_gap = (b.height - last_ink.unwrap_or(0.0)).max(0.0);
            }
            let (col_x, top) = flow.place(b.height);
            if flow.clipped {
                break;
            }
            line_count += 1;
            let baseline = top + b.baseline;
            if first_line.is_none() {
                first_col = flow.col;
            }
            first_line.get_or_insert((col_x, top, baseline));
            let start = nodes.len();
            emit_line(st, fonts, &mut nodes, &line.text, &line.glyphs, col_x + x, baseline, &styles);
            cols.resize(nodes.len(), flow.col);
            units.end_word();
            units.tag(&mut nodes[start..]);
        }
        if first_line.is_none() && flow.clipped {
            // Абзац целиком за последней колонкой: ни маркера, ни буквицы.
            break;
        }
        let (first_col_x, first_top, first_baseline) = first_line.unwrap_or((flow.col_x(), flow.y, flow.y + base_size));

        if let Some((cap_text, cap_style, _, glyph_w)) = drop_cap {
            let baseline = first_baseline + (drop_lines as f32 - 1.0) * line_height;
            let mut cap_nodes = Vec::new();
            emit_text(st, fonts, &mut cap_nodes, &cap_text, &cap_style, first_col_x + mirror(text_x, glyph_w), baseline);
            tag_all(&mut cap_nodes, first_unit);
            cols.splice(0..0, std::iter::repeat_n(first_col, cap_nodes.len()));
            cap_nodes.extend(nodes);
            nodes = cap_nodes;
            // Абзац не ниже буквицы.
            let bottom = first_top + drop_lines as f32 * line_height;
            if flow.y < bottom && flow.col_x() == first_col_x {
                flow.y = bottom;
                flow.max_y = flow.max_y.max(bottom);
                flow.col_bottom[flow.col] = flow.col_bottom[flow.col].max(bottom);
            }
        }

        if let Some((b, bullet_style, advance, drop)) = bullet {
            // «Выровнять» — подъём над базовой линией.
            let mut bullet_nodes = Vec::new();
            let baseline = first_baseline + drop - ps.bullet_shift as f32 * scale;
            emit_text(st, fonts, &mut bullet_nodes, &b, &bullet_style, first_col_x + mirror(bullet_x, advance), baseline);
            tag_all(&mut bullet_nodes, first_unit);
            cols.splice(0..0, std::iter::repeat_n(first_col, bullet_nodes.len()));
            bullet_nodes.extend(nodes);
            nodes = bullet_nodes;
        }

        if let Some((picture, side, middle)) = picture {
            let centre = first_baseline - middle - ps.bullet_shift as f32 * scale;
            let mut picture_nodes = bullet_picture_nodes(&picture, first_col_x + mirror(bullet_x, side), centre - side / 2.0, side);
            tag_all(&mut picture_nodes, first_unit);
            cols.splice(0..0, std::iter::repeat_n(first_col, picture_nodes.len()));
            picture_nodes.extend(nodes);
            nodes = picture_nodes;
        }

        let background = ps.background.filter(|c| c.a > 0);
        if border.is_some() || background.is_some() {
            let text_bottom = flow.y;
            let x = para_col as f32 * (col_width + gap);
            let clip = (x - content.insets.left as f32, x + col_width + content.insets.right as f32);
            let mut deco = Vec::new();
            // «Фон абзаца»: высота строк абзаца; с боковой линией — шире на «Сдвиг границы».
            if let Some(color) = background {
                let pad = |on: bool| if on { border.map(|b| b.offset as f32 * scale).unwrap_or(0.0) } else { 0.0 };
                let x0 = (x - pad(border.is_some_and(|b| b.left))).max(clip.0);
                let x1 = (x + col_width + pad(border.is_some_and(|b| b.right))).min(clip.1);
                // Как у Keynote, фон соседних абзацев сплошной: два сглаженных края в одной строке
                // пикселей дали бы светлую щель, поэтому края фона без сглаживания.
                let rect = line_rect(x0, para_top, x1 - x0, text_bottom - para_top, color);
                deco.push(Node::Group(GroupNode { crisp: true, children: vec![rect], ..GroupNode::default() }));
            }
            if let Some(b) = border {
                if b.bottom && !sided {
                    flow.y += border_gap;
                    flow.max_y = flow.max_y.max(flow.y);
                    flow.col_bottom[flow.col] = flow.col_bottom[flow.col].max(flow.y);
                }
                if !joins_next {
                    let limit = if height.is_finite() { height.max(flow.max_y) } else { flow.max_y } + content.insets.bottom as f32;
                    let place = BorderPlace { scale, x, width: col_width, top: group_top, text_bottom, clip, limit };
                    deco.extend(paragraph_border_nodes(b, &place));
                }
            }
            group_border = if joins_next { border.cloned() } else { None };
            cols.splice(0..0, std::iter::repeat_n(para_col, deco.len()));
            deco.extend(nodes);
            nodes = deco;
        } else {
            group_border = None;
        }

        flow.y += ps.space_after as f32 * scale;
        cols.resize(nodes.len(), first_col);
        node_cols.push(cols);
        paragraphs.push(nodes);
    }
    // Как у Keynote (замер Q39): по вертикали выравнивается каждая колонка отдельно. Область сдвигает
    // весь текст по самой высокой колонке, колонки пониже — ещё на свою долю разницы.
    let k = match content.vertical_align {
        VerticalAlign::Top => 0.0,
        VerticalAlign::Middle => 0.5,
        VerticalAlign::Bottom => 1.0,
    };
    if columns > 1 && k > 0.0 {
        for (nodes, cols) in paragraphs.iter_mut().zip(&node_cols) {
            for (node, &c) in nodes.iter_mut().zip(cols) {
                let dy = k * (flow.max_y - flow.col_bottom[c]);
                if dy > 0.0 {
                    crate::build::shift_node(node, 0.0, dy);
                }
            }
        }
    }
    LaidOutText { paragraphs, height: flow.max_y.max(0.0), line_count, clipped: flow.clipped, last_gap }
}

/// Номера слов и букв текста по порядку (для показа по словам и буквам):
/// слово кончается на пробеле, в конце строки и в конце абзаца.
#[derive(Default)]
struct UnitCounter {
    word: u32,
    chr: u32,
    in_word: bool,
}

impl UnitCounter {
    fn end_word(&mut self) {
        if self.in_word {
            self.word += 1;
            self.in_word = false;
        }
    }

    fn tag(&mut self, nodes: &mut [Node]) {
        for node in nodes {
            if let Node::Group(g) = node {
                self.tag(&mut g.children);
                continue;
            }
            let Node::Glyphs(run) = node else { continue };
            for g in &mut run.glyphs {
                if run.text.get(g.text_range.clone()).unwrap_or("").chars().all(char::is_whitespace) {
                    self.end_word();
                    continue;
                }
                self.in_word = true;
                g.unit = Some([self.word, self.chr]);
                self.chr += 1;
            }
        }
    }
}

fn tag_all(nodes: &mut [Node], unit: [u32; 2]) {
    for node in nodes {
        if let Node::Group(g) = node {
            tag_all(&mut g.children, unit);
        }
        if let Node::Glyphs(run) = node {
            for g in &mut run.glyphs {
                g.unit = Some(unit);
            }
        }
    }
}

/// Куски абзаца со стилями: регистр букв раскрыт, шрифт найден, кегль умножен на `scale`.
fn paragraph_pieces(para: &Paragraph, cascade: &TextStyleCascade, st: &FontState, scale: f32) -> (Vec<ResolvedCharStyle>, Vec<Piece>) {
    let prepare = |mut s: ResolvedCharStyle| {
        s.font_family = st.resolve_family(&s.font_family).to_string();
        let k = scale as f64;
        s.font_size *= k;
        s.baseline_shift *= k;
        // Надстрочные и подстрочные: меньший кегль и сдвиг от исходного кегля.
        let (part, rise) = s.script.metrics();
        s.baseline_shift += rise * s.font_size;
        s.font_size *= part;
        if let Some(o) = &mut s.outline {
            o.width *= k;
        }
        if let Some(t) = &mut s.text_shadow {
            t.offset_x *= k;
            t.offset_y *= k;
            t.blur *= k;
        }
        s
    };
    let mut styles = Vec::new();
    let mut pieces = Vec::new();
    let mut caps = mk_model::WordCaps::default();
    for run in &para.runs {
        let style = prepare(cascade.text_run_in(&para.style, run));
        let index = styles.len();
        styles.push(style.clone());
        match style.capitalization {
            Capitalization::None => pieces.push(Piece { text: run.text.clone(), style: index }),
            Capitalization::AllCaps => pieces.push(Piece { text: run.text.to_uppercase(), style: index }),
            Capitalization::TitleCase | Capitalization::StartCase => pieces.push(Piece { text: caps.apply(&run.text, style.capitalization), style: index }),
            Capitalization::SmallCaps => {
                let small = styles.len();
                styles.push(ResolvedCharStyle { font_size: style.font_size * SMALL_CAPS_SCALE, ..style.clone() });
                let mut group = String::new();
                let mut group_small = false;
                for ch in run.text.chars() {
                    let is_small = ch.is_lowercase();
                    if is_small != group_small && !group.is_empty() {
                        pieces.push(Piece { text: std::mem::take(&mut group), style: if group_small { small } else { index } });
                    }
                    group_small = is_small;
                    group.extend(ch.to_uppercase());
                }
                if !group.is_empty() {
                    pieces.push(Piece { text: group, style: if group_small { small } else { index } });
                }
            }
        }
        if !matches!(style.capitalization, Capitalization::TitleCase | Capitalization::StartCase) {
            caps.apply(&run.text, style.capitalization);
        }
    }
    if pieces.is_empty() {
        styles.push(prepare(cascade.text_run_in(&para.style, &TextRun::default())));
        pieces.push(Piece { text: String::new(), style: styles.len() - 1 });
    }
    (styles, pieces)
}

/// Убрать первую букву абзаца: (буква, номер её стиля).
fn take_first_char(pieces: &mut [Piece]) -> Option<(String, usize)> {
    let piece = pieces.iter_mut().find(|p| !p.text.is_empty())?;
    let ch = piece.text.chars().next()?;
    piece.text.drain(..ch.len_utf8());
    Some((ch.to_string(), piece.style))
}

/// Ширина одного слова/знака, набранного стилем `style`.
fn shape_width(st: &mut FontState, text: &str, style: &ResolvedCharStyle) -> f32 {
    let mut buffer = Buffer::new(&mut st.system, cosmic_metrics(style.font_size as f32));
    buffer.set_wrap(Wrap::None);
    let a = attrs_for(st, style);
    buffer.set_rich_text([(text, a.clone())], &a, Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut st.system, false);
    buffer.layout_runs().map(|r| r.line_w).fold(0.0, f32::max)
}

/// Невидимая метка направления: cosmic-text берёт направление строки по первой букве,
/// метка в начале задаёт его явно.
fn direction_mark(d: TextDirection) -> char {
    match d {
        TextDirection::LeftToRight => '\u{200e}',
        TextDirection::RightToLeft => '\u{200f}',
    }
}

/// Вёрстка кусков в ширину `width`: все строки. `mark` — метка своего направления абзаца:
/// ставится перед текстом и снимается со строк (глифы и смещения — как без неё).
#[allow(clippy::too_many_arguments)]
fn shape(st: &mut FontState, pieces: &[Piece], styles: &[ResolvedCharStyle], rule: LineRule, base_size: f32, width: f32, align: Align, wrap: bool, mark: Option<char>) -> Vec<Line> {
    let mut buffer = Buffer::new(&mut st.system, cosmic_metrics(base_size));
    buffer.set_wrap(if wrap { Wrap::WordOrGlyph } else { Wrap::None });
    buffer.set_size(Some(width), None);
    let attrs: Vec<Attrs> = pieces.iter().map(|p| attrs_for(st, &styles[p.style]).metadata(p.style)).collect();
    let mark_text = mark.map(String::from).unwrap_or_default();
    let skip = mark_text.len();
    let spans: Vec<(&str, Attrs)> = std::iter::once((mark_text.as_str(), attrs[0].clone()))
        .filter(|_| skip > 0)
        .chain(pieces.iter().zip(attrs.iter()).map(|(p, a)| (p.text.as_str(), a.clone())))
        .collect();
    let default_attrs = attrs[0].clone();
    buffer.set_rich_text(spans, &default_attrs, Shaping::Advanced, Some(align));
    buffer.shape_until_scroll(&mut st.system, false);
    let runs: Vec<(String, Vec<cosmic_text::LayoutGlyph>)> = buffer
        .layout_runs()
        .map(|run| {
            let glyphs = run
                .glyphs
                .iter()
                .filter(|g| g.start >= skip)
                .map(|g| cosmic_text::LayoutGlyph { start: g.start - skip, end: g.end - skip, ..g.clone() })
                .collect();
            (run.text.get(skip..).unwrap_or_default().to_string(), glyphs)
        })
        .collect();
    let first = &styles[pieces[0].style];
    let mut lines: Vec<Line> = runs
        .into_iter()
        .map(|(text, glyphs)| {
            let column_top = glyphs_line_box(st, &glyphs, styles, first, rule, LinePlace::ColumnTop);
            let next = glyphs_line_box(st, &glyphs, styles, first, rule, LinePlace::Next);
            Line { text, column_top, next, glyphs }
        })
        .collect();
    if lines.is_empty() {
        let (column_top, next) = (style_line_box(st, first, rule, LinePlace::ColumnTop), style_line_box(st, first, rule, LinePlace::Next));
        lines.push(Line { text: String::new(), column_top, next, glyphs: Vec::new() });
    }
    lines
}

/// Остаток текста после первой строки `line` (`None` — строка была последней).
fn cut_after(line: &Line, pieces: &[Piece]) -> Option<Vec<Piece>> {
    let end = line.glyphs.iter().map(|g| g.end).max().unwrap_or(0);
    let total: usize = pieces.iter().map(|p| p.text.len()).sum();
    if end >= total {
        return None;
    }
    let mut rest = Vec::new();
    let mut offset = 0;
    for p in pieces {
        let len = p.text.len();
        if offset + len <= end {
            offset += len;
            continue;
        }
        let from = end.saturating_sub(offset);
        rest.push(Piece { text: p.text[from..].to_string(), style: p.style });
        offset += len;
    }
    // Перенос строки и пробелы на стыке остаются у предыдущей строки.
    if let Some(first) = rest.first_mut() {
        if let Some(stripped) = first.text.strip_prefix('\n') {
            first.text = stripped.to_string();
        } else {
            first.text = first.text.trim_start_matches(' ').to_string();
        }
    }
    if rest.is_empty() {
        None
    } else {
        Some(rest)
    }
}

/// Кегль, по которому считается высота строки: у надстрочных и подстрочных — исходный,
/// как у Keynote (строка из одних индексов не становится ниже).
fn line_size(s: &ResolvedCharStyle) -> f32 {
    (s.font_size / s.script.metrics().0) as f32
}

fn attrs_for<'a>(st: &mut FontState, s: &'a ResolvedCharStyle) -> Attrs<'a> {
    let size = s.font_size as f32;
    let weight = st.available_weight(&s.font_family, s.font_weight, s.italic);
    let mut a = Attrs::new()
        .family(Family::Name(&s.font_family))
        .weight(Weight(weight))
        .style(if s.italic { Style::Italic } else { Style::Normal })
        .metrics(cosmic_metrics(size));
    if s.letter_spacing != 0.0 && size > 0.0 {
        a = a.letter_spacing(s.letter_spacing as f32 / size);
    }
    match s.ligatures {
        Ligatures::Default => {}
        Ligatures::None => {
            let mut f = FontFeatures::new();
            f.disable(FeatureTag::STANDARD_LIGATURES).disable(FeatureTag::CONTEXTUAL_LIGATURES);
            a = a.font_features(f);
        }
        Ligatures::All => {
            let mut f = FontFeatures::new();
            f.enable(FeatureTag::STANDARD_LIGATURES).enable(FeatureTag::CONTEXTUAL_LIGATURES).enable(FeatureTag::DISCRETIONARY_LIGATURES);
            a = a.font_features(f);
        }
    }
    a
}

/// Одна строка текста одним стилем (маркер, буквица) в точке (x, baseline).
#[allow(clippy::too_many_arguments)]
/// Ширина маркера и высота середины его строки над базовой линией.
fn bullet_metrics(st: &mut FontState, text: &str, style: &ResolvedCharStyle) -> (f32, f32) {
    let size = style.font_size as f32;
    let mut buffer = Buffer::new(&mut st.system, cosmic_metrics(size));
    buffer.set_wrap(Wrap::None);
    let a = attrs_for(st, style).metadata(0);
    buffer.set_rich_text([(text, a.clone())], &a, Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut st.system, false);
    buffer.layout_runs().next().map(|r| (r.line_w, r.line_y - r.line_top - r.line_height / 2.0)).unwrap_or((0.0, 0.0))
}

/// Высота шрифта (подъём + спуск) и середина между ними над базовой линией — в долях кегля.
fn font_box(st: &mut FontState, style: &ResolvedCharStyle) -> (f32, f32) {
    match style_face(st, style) {
        Some((id, weight)) => {
            let m = st.line_metrics(id, weight);
            (m.ascent + m.descent, (m.ascent - m.descent) / 2.0)
        }
        // Без шрифта — замер Keynote (Helvetica Neue).
        None => (BULLET_PICTURE_EM as f32, 0.37),
    }
}

/// Рисунок маркера в квадрате (x, y, сторона): рисунки галереи — вектором, своя картинка — вписана целиком.
pub(crate) fn bullet_picture_nodes(picture: &BulletPicture, x: f32, y: f32, side: f32) -> Vec<Node> {
    let black = Color::rgb(0, 0, 0);
    let white = Color::rgb(255, 255, 255);
    let fill = |path: PathData, color: Color| Node::Path(PathNode { path, fill: Some(Paint::Solid(color)), stroke: None });
    let (cx, cy, r) = (x + side / 2.0, y + side / 2.0, side / 2.0);
    // Кольцо Keynote: толщина 0,15 стороны (замер «bullet circle blk»).
    let ring = |color: Color| {
        let width = side * 0.15;
        Node::Path(PathNode { path: crate::geometry::ellipse(cx, cy, r - width / 2.0, r - width / 2.0), fill: None, stroke: Some(StrokePaint { color, width, dash: Vec::new(), round: false, round_join: false }) })
    };
    match picture {
        BulletPicture::Square => vec![fill(PathData::rect(x, y, side, side), black)],
        BulletPicture::SquareWhite => vec![Node::Path(PathNode {
            path: PathData::rect(x, y, side, side),
            fill: Some(Paint::Solid(white)),
            stroke: Some(StrokePaint { color: Color::rgb(200, 200, 200), width: (side * 0.04).max(0.5), dash: Vec::new(), round: false, round_join: false }),
        })],
        BulletPicture::SquareGray => vec![fill(PathData::rect(x, y, side, side), Color::rgb(178, 178, 178))],
        BulletPicture::Ring => vec![ring(black)],
        BulletPicture::RingWhite => vec![ring(white)],
        BulletPicture::Diamond => vec![fill(
            PathData(vec![PathEl::MoveTo(cx, y), PathEl::LineTo(x + side, cy), PathEl::LineTo(cx, y + side), PathEl::LineTo(x, cy), PathEl::Close]),
            black,
        )],
        BulletPicture::Custom { media } => {
            vec![Node::Image(ImageNode { media: media.clone(), x, y, width: side, height: side, fit: ImageFit::Contain, scale: None, edit: None })]
        }
    }
}

fn emit_text(st: &mut FontState, fonts: &mut FontCollector, out: &mut Vec<Node>, text: &str, style: &ResolvedCharStyle, x: f32, baseline: f32) {
    let size = style.font_size as f32;
    let mut buffer = Buffer::new(&mut st.system, cosmic_metrics(size));
    buffer.set_wrap(Wrap::None);
    let a = attrs_for(st, style).metadata(0);
    buffer.set_rich_text([(text, a.clone())], &a, Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut st.system, false);
    let runs: Vec<_> = buffer.layout_runs().map(|r| (r.text.to_string(), r.glyphs.to_vec())).collect();
    let styles = [style.clone()];
    for (t, glyphs) in runs {
        emit_line(st, fonts, out, &t, &glyphs, x, baseline, &styles);
    }
}

/// Глифы строки → прогоны (по шрифту, кеглю и куску текста) и линии подчёркивания.
#[allow(clippy::too_many_arguments)]
fn emit_line(st: &mut FontState, fonts: &mut FontCollector, out: &mut Vec<Node>, line_text: &str, glyphs: &[cosmic_text::LayoutGlyph], dx: f32, baseline: f32, styles: &[ResolvedCharStyle]) {
    let mut i = 0;
    while i < glyphs.len() {
        let g0 = &glyphs[i];
        let key = |g: &cosmic_text::LayoutGlyph| (g.font_id, g.font_size.to_bits(), g.metadata, g.cache_key_flags.contains(CacheKeyFlags::FAKE_ITALIC));
        let k0 = key(g0);
        let mut j = i;
        while j < glyphs.len() && key(&glyphs[j]) == k0 {
            j += 1;
        }
        let group = &glyphs[i..j];
        let lo = group.iter().map(|g| g.start).min().unwrap_or(0);
        let hi = group.iter().map(|g| g.end).max().unwrap_or(0);
        let style = &styles[g0.metadata.min(styles.len() - 1)];
        let font = fonts.index_of(st, g0.font_id, g0.font_weight);
        let baseline = baseline - style.baseline_shift as f32;
        let outline = style.outline.as_ref().filter(|o| !o.dash.is_brush()).map(|o| {
            let w = o.width as f32;
            let dash = match o.dash {
                DashStyle::Dash => vec![w * 3.0, w * 2.0],
                DashStyle::Dot => vec![w, w],
                DashStyle::LongDash => vec![w * 8.0, w * 3.0],
                DashStyle::RoundDot => vec![0.0, w * 2.0],
                _ => Vec::new(),
            };
            StrokePaint { color: o.color, width: w, dash, round: o.dash == DashStyle::RoundDot, round_join: false }
        });
        let run = GlyphRun {
            font,
            size: g0.font_size,
            color: style.color,
            text: line_text.get(lo..hi).unwrap_or("").to_string(),
            glyphs: group
                .iter()
                .map(|g| Glyph {
                    id: g.glyph_id,
                    x: dx + g.x + g.font_size * g.x_offset,
                    y: baseline + g.y - g.font_size * g.y_offset,
                    advance: g.w,
                    text_range: (g.start - lo)..(g.end - lo),
                    unit: None,
                })
                .collect(),
            synthetic_italic: k0.3,
            outline,
        };
        let x0 = run.glyphs.first().map(|g| g.x).unwrap_or(dx);
        let x1 = run.glyphs.last().map(|g| g.x + g.advance).unwrap_or(dx);
        let size = g0.font_size;
        let thickness = (size * 0.06).max(1.0);
        let visible = !run.text.trim().is_empty();
        // «Фон текста»: полоса высотой шрифта (подъём + спуск) под буквами и пробелами.
        if let Some(bg) = style.highlight {
            let (ascent, descent) = st
                .system
                .get_font(g0.font_id, g0.font_weight)
                .map(|f| {
                    let m = f.metrics();
                    let em = m.units_per_em.max(1) as f32;
                    (m.ascent / em, -m.descent / em)
                })
                .unwrap_or((0.95, 0.25));
            out.push(line_rect(x0, baseline - ascent * size, x1 - x0, (ascent + descent) * size, bg));
        }
        let mut parts = Vec::new();
        // Контур кистью: мазок по контуру каждой буквы.
        let brush = style.outline.as_ref().filter(|o| o.dash.is_brush()).map(|o| (o.dash, o.color, o.width as f32));
        let glyph_paths: Vec<PathData> = match brush {
            Some(_) => run.glyphs.iter().map(|g| st.glyph_path(g0.font_id, g.id, size, g0.font_weight, k0.3, g.x, g.y)).collect(),
            None => Vec::new(),
        };
        parts.push(Node::Glyphs(run));
        if let Some((dash, color, width)) = brush {
            parts.extend(glyph_paths.iter().filter(|p| !p.0.is_empty()).filter_map(|p| crate::build::brush::brush_node(p, dash, color, width, [false; 2])));
        }
        if visible && style.underline {
            parts.push(line_rect(x0, baseline + size * 0.1, x1 - x0, thickness, style.color));
        }
        if visible && style.strikethrough {
            parts.push(line_rect(x0, baseline - size * 0.3, x1 - x0, thickness, style.color));
        }
        match &style.text_shadow {
            Some(t) => out.push(Node::Group(GroupNode {
                shadow: Some(Shadow::drop(t.color, t.offset_x, t.offset_y, t.blur)),
                children: parts,
                ..GroupNode::default()
            })),
            None => out.extend(parts),
        }
        i = j;
    }
}

/// Где рисовать «Границы абзаца»: колонка `x`..`x + width`, верх рамки `top`, низ строк
/// `text_bottom`. Как у Keynote (замер B6), всё за рамкой объекта (`clip` по x, `limit` по y) обрезано.
struct BorderPlace {
    scale: f32,
    x: f32,
    width: f32,
    top: f32,
    text_bottom: f32,
    clip: (f32, f32),
    limit: f32,
}

/// Линии «Границ абзаца» (замеры B4, B6): верх верхней линии — верх абзаца, нижняя — на
/// «Сдвиг границы» ниже строк; боковые — на «Сдвиг границы» за краем колонки, и тогда
/// верхняя и нижняя тянутся до них. «Закругленные углы» — рамкой со скруглением на «Сдвиг границы» (B9).
fn paragraph_border_nodes(b: &ParagraphBorder, p: &BorderPlace) -> Vec<Node> {
    let w = b.stroke.width as f32 * p.scale;
    let off = b.offset as f32 * p.scale;
    let stroke = Stroke { width: w as f64, ..b.stroke.clone() };
    let left = p.x - off - w / 2.0;
    let right = p.x + p.width + off + w / 2.0;
    let (x0, x1) = (if b.left { left } else { p.x }, if b.right { right } else { p.x + p.width });
    let top = p.top + w / 2.0;
    let bottom = p.text_bottom + off + w / 2.0;
    let (y0, y1) = (if b.top { top } else { p.top }, if b.bottom { bottom } else { p.text_bottom });
    let mut out = Vec::new();
    let mut push = |path: PathData| out.extend(crate::build::stroke_node(&path, Some(&stroke)));
    let visible_y = |y: f32| y - w / 2.0 < p.limit;
    let visible_x = |x: f32| x + w / 2.0 > p.clip.0 && x - w / 2.0 < p.clip.1;
    let hline = |y: f32| PathData(vec![PathEl::MoveTo(x0.max(p.clip.0), y), PathEl::LineTo(x1.min(p.clip.1), y)]);
    let vline = |x: f32| PathData(vec![PathEl::MoveTo(x, y0), PathEl::LineTo(x, y1.min(p.limit))]);
    if b.rounded && b.is_box() {
        // Замер B9: радиус по середине линии — «Сдвиг границы», толщина на него не влияет.
        let r = off;
        let mut path = crate::geometry::rounded_rect(x1 - x0, y1 - y0, r);
        crate::build::shift_path(&mut path, x0, y0);
        out.push(Node::Group(GroupNode {
            clip: Some(PathData::rect(p.clip.0, y0 - off - w, p.clip.1 - p.clip.0, p.limit - (y0 - off - w))),
            children: crate::build::stroke_node(&path, Some(&stroke)).into_iter().collect(),
            ..GroupNode::default()
        }));
        return out;
    }
    if b.top && visible_y(top) {
        push(hline(top));
    }
    if b.bottom && visible_y(bottom) {
        push(hline(bottom));
    }
    if b.left && visible_x(left) {
        push(vline(left));
    }
    if b.right && visible_x(right) {
        push(vline(right));
    }
    out
}

fn line_rect(x: f32, y: f32, w: f32, h: f32, color: Color) -> Node {
    Node::Path(PathNode { path: PathData::rect(x, y, w, h), fill: Some(Paint::Solid(color)), stroke: None })
}
