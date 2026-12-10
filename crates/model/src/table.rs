//! Таблица, как в Keynote: строки и столбцы, заголовки и итоги, линии сетки,
//! контур, чередование строк, оформление по стилю таблицы темы; у ячейки —
//! заливка, формат данных, рамка и выделение по условию.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Color, Fill, ObjectContent, ObjectId, SlideObject, Stroke, TextAlign, TextContent, TextRole, VerticalAlign};

mod datetime;
mod duration;
mod formula;
mod formula_refs;

pub use formula_refs::{rename_slide_references, shift_slide_references, slide_table_names, RefShift};

/// Таблица слайда с именем, по которому её ячейки видны в формулах других таблиц.
#[derive(Clone, Debug)]
pub struct SlideTable<'a> {
    pub id: ObjectId,
    pub name: String,
    pub table: &'a TableObject,
}

/// Таблицы слайда (и в группах) по порядку, с именами, как в Keynote: заголовок таблицы,
/// а без заголовка — «Таблица N» по месту среди таблиц слайда. Имена всегда разные (без учёта
/// регистра): имя, уже взятое таблицей выше по порядку, получает номер « 2», « 3»… мимо имён
/// других таблиц — так ссылки «Имя::B2» на неё не сливаются с чужими и едут за ней.
pub fn slide_tables(objects: &[SlideObject]) -> Vec<SlideTable<'_>> {
    fn walk<'a>(objects: &'a [SlideObject], out: &mut Vec<SlideTable<'a>>) {
        for o in objects {
            match &o.content {
                ObjectContent::Table(t) => {
                    let title = o.title.as_ref().map(|t| t.text.body.text().trim().to_string()).filter(|s| !s.is_empty());
                    let name = title.unwrap_or_else(|| format!("Таблица {}", out.len() + 1));
                    out.push(SlideTable { id: o.id.clone(), name, table: t });
                }
                ObjectContent::Group(g) => walk(&g.objects, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(objects, &mut out);
    let own: Vec<String> = out.iter().map(|t| t.name.to_lowercase()).collect();
    let mut used: Vec<String> = Vec::with_capacity(out.len());
    for t in &mut out {
        if used.contains(&t.name.to_lowercase()) {
            let base = std::mem::take(&mut t.name);
            // Всегда находит: номеров сколько угодно, а занятых имён — не больше числа таблиц.
            t.name = (2..).map(|n| format!("{base} {n}")).find(|c| !used.contains(&c.to_lowercase()) && !own.contains(&c.to_lowercase())).unwrap();
        }
        used.push(t.name.to_lowercase());
    }
    out
}

/// Таблицы слайда (и в группах), чьи строки с формулами пришлось дорастить под показанный
/// результат (`measure` — высота текста при ширине): копии с новыми высотами и рамкой.
pub fn grow_formula_rows(objects: &[SlideObject], measure: impl FnMut(&TextContent, f64) -> f64) -> Vec<SlideObject> {
    grow_formula_rows_since(None, objects, measure)
}

/// Что показывала ячейка с формулой: её значение и отпечаток того в ячейке, что меняет
/// размер текста (таблица, строка, столбец). Заливка, рамки, цвета и подсветка в отпечаток
/// не входят: Keynote от них строку не растит.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ShownFormula {
    pub table: ObjectId,
    pub row: usize,
    pub col: usize,
    size: u64,
    pub shown: CellValue,
}

/// Хеш того, от чего зависит размер текста ячейки: текст и шрифт прогонов, стиль абзацев,
/// поля, формат, объединение, перенос. Числа — побитно, поэтому NaN равен себе.
fn text_size_print(cell: &TableCell) -> u64 {
    use std::hash::{Hash, Hasher};
    struct Feed<'a, H>(&'a mut H);
    impl<H: Hasher> std::fmt::Write for Feed<'_, H> {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            self.0.write(s.as_bytes());
            Ok(())
        }
    }
    fn debug<H: Hasher>(h: &mut H, v: &impl std::fmt::Debug) {
        let _ = std::fmt::Write::write_fmt(&mut Feed(h), format_args!("{v:?}"));
        h.write_u8(0);
    }
    fn num<H: Hasher>(h: &mut H, v: Option<f64>) {
        v.map(f64::to_bits).hash(h);
    }
    fn chars<H: Hasher>(h: &mut H, c: &crate::CharStyle) {
        c.font_family.hash(h);
        num(h, c.font_size);
        (c.bold, c.italic, c.font_weight).hash(h);
        num(h, c.letter_spacing);
        num(h, c.baseline_shift);
        debug(h, &c.capitalization);
    }
    fn paragraph<H: Hasher>(h: &mut H, p: &crate::ParagraphStyle) {
        for v in [p.line_spacing, p.space_before, p.space_after, p.indent_per_level, p.first_line_indent, p.left_indent, p.right_indent, p.bullet_indent] {
            num(h, v);
        }
        debug(h, &p.bullet);
        debug(h, &p.line_spacing_rule);
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let text = &cell.text;
    chars(&mut h, &text.char_style);
    paragraph(&mut h, &text.paragraph_style);
    for p in &text.body.paragraphs {
        paragraph(&mut h, &p.style);
        p.level.hash(&mut h);
        for r in &p.runs {
            r.text.hash(&mut h);
            chars(&mut h, &r.style);
            r.char_style_name.hash(&mut h);
        }
    }
    for v in [text.insets.top, text.insets.right, text.insets.bottom, text.insets.left] {
        num(&mut h, Some(v));
    }
    debug(&mut h, &cell.format);
    (cell.col_span, cell.row_span, cell.no_wrap).hash(&mut h);
    h.finish()
}

/// Ячейки с формулами слайда и что они показывают сейчас (считать в `in_document`).
pub fn shown_formulas(objects: &[SlideObject]) -> Vec<ShownFormula> {
    let tables = slide_tables(objects);
    let mut out = Vec::new();
    for st in &tables {
        if !st.table.rows.iter().any(|r| r.cells.iter().any(TableCell::is_formula)) {
            continue;
        }
        let values = st.table.values_on_slide(&st.id, &tables);
        for p in st.table.layout().places {
            let cell = &st.table.rows[p.r].cells[p.index];
            if cell.is_formula() {
                out.push(ShownFormula { table: st.id.clone(), row: p.r, col: p.c, size: text_size_print(cell), shown: st.table.cell_display(&values, p.r, p.c, cell) });
            }
        }
    }
    out
}

/// То же после правки или прихода котировок (`seen` — что формулы показывали до них):
/// растут только формулы, чья ячейка или показанное значение изменились. Высоту, заданную
/// вручную ниже текста, несвязанная правка не трогает — Keynote такой текст обрезает.
/// Без `seen` — все формулы.
pub fn grow_formula_rows_since(seen: Option<&[ShownFormula]>, objects: &[SlideObject], measure: impl FnMut(&TextContent, f64) -> f64) -> Vec<SlideObject> {
    let mut changed: Vec<ShownFormula> = shown_formulas(objects);
    if let Some(seen) = seen {
        let seen: std::collections::HashSet<&ShownFormula> = seen.iter().collect();
        changed.retain(|f| !seen.contains(f));
    }
    let tables = slide_tables(objects);
    let mut grown = Vec::new();
    let mut measure = measure;
    for st in &tables {
        let cells: Vec<(usize, usize)> = changed.iter().filter(|f| f.table == st.id).map(|f| (f.row, f.col)).collect();
        if cells.is_empty() {
            continue;
        }
        let values = st.table.values_on_slide(&st.id, &tables);
        let mut t = st.table.clone();
        if !t.grow_rows_at(&values, &cells, &mut measure) {
            continue;
        }
        let mut o = find_member(objects, &st.id).expect("таблица слайда найдена по своему id").clone();
        o.frame.height = t.rows.iter().map(|r| r.height).sum();
        o.content = ObjectContent::Table(t);
        grown.push(o);
    }
    grown
}

fn find_member<'a>(objects: &'a [SlideObject], id: &ObjectId) -> Option<&'a SlideObject> {
    objects.iter().find_map(|o| match &o.content {
        _ if &o.id == id => Some(o),
        ObjectContent::Group(g) => find_member(&g.objects, id),
        _ => None,
    })
}

/// Посчитанные значения формул одной таблицы (`TableObject::values`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableValues {
    formulas: Vec<Vec<Option<Result<String, &'static str>>>>,
}

impl TableValues {
    /// Значение ячейки `cell`, начинающейся в (`row`, `col`): результат формулы или её текст;
    /// формула не посчиталась — «Ошибка».
    pub fn cell(&self, row: usize, col: usize, cell: &TableCell) -> String {
        match self.formulas.get(row).and_then(|r| r.get(col)) {
            Some(Some(Ok(v))) => v.clone(),
            Some(Some(Err(_))) => FORMULA_ERROR.to_string(),
            _ => cell.raw_text(),
        }
    }

    /// Правило «Выделения по условию» по значению ячейки; у ошибки формулы значения нет —
    /// правила её не ловят (текст «Ошибка» — не значение).
    pub fn highlight<'c>(&self, row: usize, col: usize, cell: &'c TableCell) -> Option<&'c HighlightRule> {
        match self.error(row, col) {
            Some(_) => None,
            None => cell.highlight_for(&self.cell(row, col, cell)),
        }
    }

    /// Почему формула клетки (`row`, `col`) не посчиталась; в ячейке вместо текста — значок.
    pub fn error(&self, row: usize, col: usize) -> Option<&'static str> {
        match self.formulas.get(row)?.get(col)? {
            Some(Err(why)) => Some(why),
            _ => None,
        }
    }

    /// Значение клетки (`row`, `col`) таблицы `t`; закрытая объединением клетка — пустая.
    pub fn text(&self, t: &TableObject, row: usize, col: usize) -> String {
        t.cell_index_at(row, col)
            .and_then(|i| t.rows.get(row)?.cells.get(i))
            .map(|cell| self.cell(row, col, cell))
            .unwrap_or_default()
    }
}
mod grid;
pub use grid::max_edge_rows;

pub use formula::{forget_quote_failure, forget_stock_quotes, put_stock_day, put_stock_figures, STOCK_DAYS, put_stock_quote, take_quote_asks, QuoteAsk, QuoteFailure, StockCache, StockDay, StockFigures, StockQuote};
pub use formula::{local_offset, today, refresh_formula_moment, with_formula_moment, DocumentMoment, FormulaMoment, FORMULA_ERROR};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TableCell {
    pub text: TextContent,
    #[serde(default)]
    pub fill: Fill,
    /// Объединение ячеек: сколько колонок и строк занимает (1 — обычная).
    #[serde(default = "one")]
    pub col_span: u32,
    #[serde(default = "one")]
    pub row_span: u32,
    /// «Формат данных»; нет — «Авто».
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub format: Option<CellFormat>,
    /// «Рамка» ячейки: свои линии по краям поверх линий сетки.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub borders: Option<CellBorders>,
    /// «Выделение по условию»: первое подошедшее правило меняет вид ячейки.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<HighlightRule>>")]
    pub highlights: Vec<HighlightRule>,
    /// Снят флажок «Перенос текста в ячейке»: текст в одну строку на абзац.
    /// Как в Keynote, по умолчанию перенос включён (старые файлы читаются с переносом).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub no_wrap: bool,
}

fn one() -> u32 {
    1
}

impl TableCell {
    pub fn new(text: &str) -> Self {
        let mut text = TextContent::new(TextRole::Label, text);
        // Абзацы в ячейке Keynote идут вплотную; у темы после абзаца 12 пт.
        text.paragraph_style.space_before = Some(0.0);
        text.paragraph_style.space_after = Some(0.0);
        Self {
            text,
            fill: Fill::None,
            col_span: 1,
            row_span: 1,
            format: None,
            borders: None,
            highlights: Vec::new(),
            no_wrap: false,
        }
    }

    /// Ячейка новой таблицы, как её вставляет Keynote: текст по центру и посередине, поля 4 пт.
    pub fn like_keynote(text: &str) -> Self {
        let mut cell = Self::new(text);
        // Поле текста ячейки новой таблицы Keynote — 4 пт.
        cell.text.insets = crate::Insets::uniform(4.0);
        cell.text.paragraph_style.align = Some(TextAlign::Center);
        cell.text.vertical_align = VerticalAlign::Middle;
        cell
    }

    /// Текст ячейки как его ввели (абзацы через перевод строки).
    pub fn raw_text(&self) -> String {
        self.text.body.text()
    }

    /// Что показать в ячейке: текст по формату данных, флажок или звёзды.
    pub fn display(&self) -> CellValue {
        self.display_value(&self.raw_text())
    }

    /// Что показать для значения `value` (текста или результата формулы) по формату данных.
    pub fn display_value(&self, value: &str) -> CellValue {
        match &self.format {
            None => CellValue::Text(value.to_string()),
            Some(f) => f.display(value),
        }
    }

    /// Формула: текст ячейки начинается с «=».
    pub fn is_formula(&self) -> bool {
        self.raw_text().starts_with('=')
    }

    /// «Вставить стиль» ячейки, как в Keynote: заливка, начертание и выравнивание — как у `from`
    /// (по его первому абзацу), свои начертания кусков текста снимаются, текст остаётся свой.
    pub fn paste_style_from(&mut self, from: &TableCell) {
        let src = &from.text;
        let first = src.body.paragraphs.first();
        let run_style = first.and_then(|p| p.runs.first()).map(|r| r.style.clone()).unwrap_or_default();
        let para_style = first.map(|p| p.style.clone()).unwrap_or_default();
        self.fill = from.fill.clone();
        self.text.char_style = src.char_style.merged(&run_style);
        self.text.paragraph_style = src.paragraph_style.merged(&para_style);
        self.text.vertical_align = src.vertical_align.clone();
        for p in &mut self.text.body.paragraphs {
            p.style = Default::default();
            for r in &mut p.runs {
                r.style = Default::default();
                r.char_style_name = None;
            }
        }
    }

    /// Первое правило «Выделения по условию» по тексту ячейки как он записан.
    /// Не для отрисовки: у формулы значение — результат, а его знает только
    /// [`TableValues::highlight`].
    pub fn highlight(&self) -> Option<&HighlightRule> {
        self.highlight_for(&self.raw_text())
    }

    /// Первое правило, которому отвечает значение `value`.
    pub fn highlight_for(&self, value: &str) -> Option<&HighlightRule> {
        self.highlights.iter().find(|r| r.condition.matches(value))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TableRow {
    pub height: f64,
    pub cells: Vec<TableCell>,
}

/// Таблица. Ширины колонок и высоты строк — в точках слайда; рамка
/// объекта — их сумма (поддерживает редактор).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TableObject {
    pub columns: Vec<f64>,
    pub rows: Vec<TableRow>,
    /// Линии сетки (и внешние края ячеек).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub border: Option<Stroke>,
    /// Сколько первых строк — заголовок.
    #[serde(default)]
    pub header_rows: u32,
    /// Сколько первых столбцов — заголовок.
    #[serde(default)]
    pub header_columns: u32,
    /// Сколько последних строк — итоги.
    #[serde(default)]
    pub footer_rows: u32,
    /// Какие линии сетки видны; нет — все.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gridlines: Option<TableGridlines>,
    /// «Контур таблицы»: линия вокруг всей таблицы.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub outline: Option<Stroke>,
    /// «Заголовок таблицы в контуре»: контур охватывает и заголовок над таблицей.
    #[serde(default)]
    pub title_in_outline: bool,
    /// «Чередующиеся цвета строк»: цвет каждой второй строки тела.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub alternating_rows: Option<Color>,
    /// Оформление частей таблицы из стиля таблицы.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub look: Option<TableLook>,
}

/// Видимость линий сетки — пять переключателей «Линий сетки» Keynote.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TableGridlines {
    /// Горизонтальные линии между строками тела.
    pub body_horizontal: bool,
    /// Вертикальные линии между столбцами тела.
    pub body_vertical: bool,
    /// Линии в строках заголовка и под ними.
    pub header_rows: bool,
    /// Линии в столбцах заголовка и справа от них.
    pub header_columns: bool,
    /// Линии в строках итогов и над ними.
    pub footer_rows: bool,
}

impl Default for TableGridlines {
    fn default() -> Self {
        Self { body_horizontal: true, body_vertical: true, header_rows: true, header_columns: true, footer_rows: true }
    }
}

/// Оформление частей таблицы (из стиля таблицы).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TableLook {
    #[serde(default)]
    pub body_fill: Fill,
    #[serde(default)]
    pub header_row_fill: Fill,
    #[serde(default)]
    pub header_column_fill: Fill,
    #[serde(default)]
    pub footer_fill: Fill,
    /// Цвет текста заголовков и итогов.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub header_text_color: Option<Color>,
    /// Цвет текста тела.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub body_text_color: Option<Color>,
    /// Линия, отделяющая заголовки и итоги от тела.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub separator: Option<Stroke>,
}

/// Готовый стиль таблицы темы (сетка «Стили таблицы» на вкладке «Таблица»).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TableStyle {
    pub look: TableLook,
    /// Линии сетки.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub grid: Option<Stroke>,
    #[serde(default)]
    pub gridlines: TableGridlines,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub outline: Option<Stroke>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub alternating_rows: Option<Color>,
}

/// Часть таблицы, в которой стоит ячейка.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableRegion {
    HeaderRow,
    HeaderColumn,
    Footer,
    Body,
}

impl TableObject {
    pub fn new(columns: Vec<f64>, rows: Vec<TableRow>) -> Self {
        Self {
            columns,
            rows,
            border: None,
            header_rows: 0,
            header_columns: 0,
            footer_rows: 0,
            gridlines: None,
            outline: None,
            title_in_outline: false,
            alternating_rows: None,
            look: None,
        }
    }

    pub fn gridlines(&self) -> TableGridlines {
        self.gridlines.unwrap_or_default()
    }

    /// Часть таблицы для клетки сетки: заголовок строк важнее итогов, итоги — столбцов-заголовков.
    pub fn region(&self, row: usize, col: usize) -> TableRegion {
        let rows = self.rows.len();
        if row < self.header_rows as usize {
            TableRegion::HeaderRow
        } else if self.footer_rows > 0 && row + self.footer_rows as usize >= rows {
            TableRegion::Footer
        } else if col < self.header_columns as usize {
            TableRegion::HeaderColumn
        } else {
            TableRegion::Body
        }
    }

    /// Заливка клетки по оформлению таблицы (без своей заливки ячейки).
    pub fn look_fill(&self, row: usize, col: usize) -> Fill {
        let look = self.look.clone().unwrap_or_default();
        match self.region(row, col) {
            TableRegion::HeaderRow => look.header_row_fill,
            TableRegion::HeaderColumn => look.header_column_fill,
            TableRegion::Footer => look.footer_fill,
            TableRegion::Body => {
                // Чередование считается от первой строки тела.
                let body_index = row - self.header_rows as usize;
                match self.alternating_rows {
                    Some(c) if body_index % 2 == 1 => Fill::solid(c),
                    _ => look.body_fill,
                }
            }
        }
    }

    /// Результаты всех формул таблицы за один проход — для отрисовки и выгрузки всех ячеек.
    pub fn values(&self) -> TableValues {
        TableValues { formulas: formula::formula_values(&[self], &[String::new()]) }
    }

    /// Значения таблицы `id` в презентации: формулы видят таблицы её слайда.
    /// Таблицы нет на слайдах (макет, черновик) — только своя таблица.
    pub fn values_in(&self, id: &ObjectId, presentation: &crate::Presentation) -> TableValues {
        presentation.in_document(|| self.values_in_moment(id, presentation))
    }

    fn values_in_moment(&self, id: &ObjectId, presentation: &crate::Presentation) -> TableValues {
        for s in &presentation.slides {
            let tables = slide_tables(&s.objects);
            if tables.iter().any(|t| &t.id == id) {
                return self.values_on_slide(id, &tables);
            }
        }
        self.values()
    }

    /// То же на слайде: формулы видят другие таблицы слайда по имени («Таблица 2::B1»).
    /// `id` — эта таблица в `tables` (её имя тоже годится в ссылке); нет её там — только другие.
    pub fn values_on_slide(&self, id: &ObjectId, tables: &[SlideTable]) -> TableValues {
        let own = tables.iter().find(|t| &t.id == id).map_or(String::new(), |t| t.name.clone());
        let others = tables.iter().filter(|t| &t.id != id);
        let list: Vec<&TableObject> = std::iter::once(self).chain(others.clone().map(|t| t.table)).collect();
        let names: Vec<String> = std::iter::once(own).chain(others.map(|t| t.name.clone())).collect();
        TableValues { formulas: formula::formula_values(&list, &names) }
    }

    /// Текст значения одной клетки (`row`, `col`): введённый текст или результат формулы.
    pub fn value_text(&self, row: usize, col: usize) -> String {
        self.values().text(self, row, col)
    }

    /// Что показать в ячейке: значение (результат формулы) по формату данных.
    pub fn cell_display(&self, values: &TableValues, row: usize, col: usize, cell: &TableCell) -> CellValue {
        match values.error(row, col) {
            Some(why) => CellValue::Error(why.to_string()),
            // Введённые деньги Keynote показывает валютой по языку: «$5» в русском — «5 $»,
            // «RUB5» в китайском — «RUB 5»; число — как ввели. Формат «Число» деньгам не мешает,
            // а «Валюта» берёт валюту из ввода и свои знаки после запятой: «$5» в ячейке «₽» — «5,00 $».
            None if !cell.is_formula() && matches!(cell.format, None | Some(CellFormat::Number { .. } | CellFormat::Currency { .. })) => {
                match crate::currency_signs::money(&cell.raw_text()) {
                    Some(m) => {
                        let number = match &cell.format {
                            Some(CellFormat::Currency { decimals, thousands, .. }) => format_cell_number(m.value, Some(*decimals), *thousands),
                            _ => m.number,
                        };
                        CellValue::Text(crate::locale::current_currency_signs().write(&number, &m.sign))
                    }
                    None => cell.display_value(&cell.raw_text()),
                }
            }
            None => cell.display_value(&values.cell(row, col, cell)),
        }
    }

    /// Итоговая заливка ячейки: правило по условию → своя заливка → оформление таблицы.
    pub fn effective_fill(&self, values: &TableValues, row: usize, col: usize, cell: &TableCell) -> Fill {
        if let Some(c) = values.highlight(row, col, cell).and_then(|h| h.fill) {
            return Fill::solid(c);
        }
        if cell.fill != Fill::None {
            return cell.fill.clone();
        }
        self.look_fill(row, col)
    }

    /// Текст ячейки, как его рисовать: значение по формату, жирные заголовки и итоги,
    /// цвета оформления и правила по условию. Флажок, звёзды и значок ошибки — пустой текст.
    pub fn effective_text(&self, values: &TableValues, row: usize, col: usize, cell: &TableCell) -> TextContent {
        let mut content = cell.text.clone();
        let value = values.cell(row, col, cell);
        match self.cell_display(values, row, col, cell) {
            CellValue::Text(t) => {
                if t != cell.raw_text() {
                    content.body = replaced_body(&content, &t);
                }
            }
            CellValue::Checkbox(_) | CellValue::Stars(_) | CellValue::Error(_) => content.body = replaced_body(&content, ""),
        }
        let region = self.region(row, col);
        if region != TableRegion::Body && content.char_style.bold.is_none() {
            content.char_style.bold = Some(true);
        }
        if content.char_style.color.is_none() {
            let look = self.look.as_ref();
            let color = match region {
                TableRegion::Body => look.and_then(|l| l.body_text_color),
                _ => look.and_then(|l| l.header_text_color),
            };
            content.char_style.color = color;
        }
        if let Some(rule) = values.highlight(row, col, cell) {
            if let Some(c) = rule.text_color {
                content.char_style.color = Some(c);
                for run in content.body.paragraphs.iter_mut().flat_map(|p| p.runs.iter_mut()) {
                    run.style.color = None;
                }
            }
            if rule.bold {
                content.char_style.bold = Some(true);
            }
            if rule.italic {
                content.char_style.italic = Some(true);
            }
        }
        content
    }

    /// Применить стиль таблицы: оформление частей, сетку, контур и чередование.
    /// Свои заливки и рамки ячеек снимаются, как в Keynote.
    pub fn apply_style(&mut self, style: &TableStyle) {
        self.look = Some(style.look.clone());
        self.border = style.grid.clone();
        self.gridlines = Some(style.gridlines);
        self.outline = style.outline.clone();
        self.alternating_rows = style.alternating_rows;
        for cell in self.rows.iter_mut().flat_map(|r| r.cells.iter_mut()) {
            cell.fill = Fill::None;
            cell.borders = None;
        }
    }
}

/// Тот же текст, но с другим содержимым первого куска (оформление сохраняется).
fn replaced_body(content: &TextContent, text: &str) -> crate::TextBody {
    let mut body = content.body.clone();
    let style = body.paragraphs.first().and_then(|p| p.runs.first()).map(|r| r.style.clone()).unwrap_or_default();
    let para_style = body.paragraphs.first().map(|p| p.style.clone()).unwrap_or_default();
    let level = body.paragraphs.first().map(|p| p.level).unwrap_or(0);
    body.paragraphs = vec![crate::Paragraph { runs: vec![crate::TextRun { text: text.to_string(), style, char_style_name: None }], style: para_style, level }];
    body
}

// ---------- Сетка и линии

/// Ячейка на сетке таблицы: строка, номер в строке и занятые клетки `r..r_end`, `c..c_end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellPlace {
    pub r: usize,
    pub index: usize,
    pub c: usize,
    pub r_end: usize,
    pub c_end: usize,
}

/// Раскладка ячеек по сетке с учётом объединений.
#[derive(Clone, Debug, PartialEq)]
pub struct TableLayout {
    pub places: Vec<CellPlace>,
    /// Чья клетка сетки: номер места в `places` (нет — в строке не хватило ячеек).
    pub owner: Vec<Vec<Option<usize>>>,
}

/// Отрезок линии таблицы между клетками сетки.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableEdge {
    /// Над строкой `row` (0..=строк), в столбце `col`.
    Horizontal { row: usize, col: usize },
    /// Слева от столбца `col` (0..=столбцов), в строке `row`.
    Vertical { col: usize, row: usize },
}

impl TableObject {
    /// Ячейки строки встают в свободные клетки по порядку, объединённые занимают несколько.
    pub fn layout(&self) -> TableLayout {
        let (rows, cols) = (self.rows.len(), self.columns.len());
        let mut owner = vec![vec![None; cols]; rows];
        let mut places = Vec::new();
        for (r, row) in self.rows.iter().enumerate() {
            let mut c = 0;
            for (index, cell) in row.cells.iter().enumerate() {
                while c < cols && owner[r][c].is_some() {
                    c += 1;
                }
                if c >= cols {
                    break;
                }
                let c_end = (c + cell.col_span.max(1) as usize).min(cols);
                let r_end = (r + cell.row_span.max(1) as usize).min(rows);
                for slots in owner.iter_mut().take(r_end).skip(r) {
                    for slot in slots.iter_mut().take(c_end).skip(c) {
                        *slot = Some(places.len());
                    }
                }
                places.push(CellPlace { r, index, c, r_end, c_end });
                c = c_end;
            }
        }
        TableLayout { places, owner }
    }

    /// Левые верхние углы ячеек (строка, столбец) по порядку чтения: место под
    /// объединённой ячейкой занято, следующая ячейка строки встаёт правее.
    pub fn cell_origins(&self) -> Vec<[u32; 2]> {
        self.layout().places.iter().map(|p| [p.r as u32, p.c as u32]).collect()
    }

    /// Линия на отрезке: своя рамка ячейки (нижняя/правая ячейка важнее) →
    /// разделитель оформления на границе частей → линия сетки, если её часть включена.
    /// Внутри объединённой ячейки линии нет. Толщина 0 — «без линии».
    pub fn edge_stroke(&self, layout: &TableLayout, edge: TableEdge) -> Option<Stroke> {
        let (rows, cols) = (self.rows.len(), self.columns.len());
        let g = self.gridlines();
        let borders = |slot: Option<usize>| -> Option<&CellBorders> {
            let p = layout.places.get(slot?)?;
            self.rows[p.r].cells[p.index].borders.as_ref()
        };
        let header_row = |r: usize| r < self.header_rows as usize;
        let footer = |r: usize| self.footer_rows > 0 && r + self.footer_rows as usize >= rows && !header_row(r);
        let header_col = |c: usize| c < self.header_columns as usize;
        let separator = || self.look.as_ref().and_then(|l| l.separator.clone());
        let grid = |visible: bool| if visible { self.border.clone() } else { None };
        match edge {
            TableEdge::Horizontal { row: i, col: c } => {
                let above = (i > 0).then(|| layout.owner[i - 1][c]).flatten();
                let below = (i < rows).then(|| layout.owner[i][c]).flatten();
                if above.is_some() && above == below {
                    return None;
                }
                let own = borders(below).and_then(|b| b.top.clone()).or_else(|| borders(above).and_then(|a| a.bottom.clone()));
                own.or_else(|| {
                    let (ra, rb) = (i.checked_sub(1), (i < rows).then_some(i));
                    let part_change = matches!((ra, rb), (Some(a), Some(b)) if (header_row(a) && !header_row(b)) || (!footer(a) && footer(b)));
                    part_change.then(separator).flatten().or_else(|| {
                        let any = |f: &dyn Fn(usize) -> bool| ra.is_some_and(f) || rb.is_some_and(f);
                        grid(if any(&header_row) {
                            g.header_rows
                        } else if any(&footer) {
                            g.footer_rows
                        } else if header_col(c) {
                            g.header_columns
                        } else {
                            g.body_horizontal
                        })
                    })
                })
            }
            TableEdge::Vertical { col: j, row: r } => {
                let left = (j > 0).then(|| layout.owner[r][j - 1]).flatten();
                let right = (j < cols).then(|| layout.owner[r][j]).flatten();
                if left.is_some() && left == right {
                    return None;
                }
                let own = borders(right).and_then(|b| b.left.clone()).or_else(|| borders(left).and_then(|a| a.right.clone()));
                own.or_else(|| {
                    let body_row = !header_row(r) && !footer(r);
                    let part_change = body_row && j > 0 && j < cols && header_col(j - 1) && !header_col(j);
                    part_change.then(separator).flatten().or_else(|| {
                        grid(if header_row(r) {
                            g.header_rows
                        } else if footer(r) {
                            g.footer_rows
                        } else if (j > 0 && header_col(j - 1)) || (j < cols && header_col(j)) {
                            g.header_columns
                        } else {
                            g.body_vertical
                        })
                    })
                })
            }
        }
    }
}

// ---------- Рамка ячейки

/// Свои линии по краям ячейки. Нет — линия сетки; толщина 0 — края без линии.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CellBorders {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub top: Option<Stroke>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub right: Option<Stroke>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bottom: Option<Stroke>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub left: Option<Stroke>,
}

impl CellBorders {
    pub fn is_empty(&self) -> bool {
        self.top.is_none() && self.right.is_none() && self.bottom.is_none() && self.left.is_none()
    }
}

// ---------- Формат данных

/// «Формат данных» ячейки, как в Keynote.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum CellFormat {
    /// Число; `decimals` нет — как ввели.
    Number {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        decimals: Option<u8>,
        #[serde(default)]
        thousands: bool,
    },
    /// Валюта: знак после числа, как в русской записи.
    Currency {
        symbol: String,
        #[serde(default = "two")]
        decimals: u8,
        #[serde(default = "yes")]
        thousands: bool,
    },
    /// Процент: число со знаком «%».
    Percent {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        decimals: Option<u8>,
    },
    /// Дробь: 9, 99, 999 — «до одной, двух, трёх цифр»; иначе знаменатель (половины, четверти…).
    Fraction { denominator: u32 },
    /// Научный: 1,23E+04.
    Scientific {
        #[serde(default = "two")]
        decimals: u8,
    },
    /// Текст: показывается как введён, даже число.
    Text,
    /// Флажок: «да», «1», «true» — отмечен.
    Checkbox,
    /// Звёздный рейтинг 0..5.
    StarRating,
    /// Ползунок: число в пределах, шаг для ползунка на холсте.
    Slider {
        min: f64,
        max: f64,
        step: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        decimals: Option<u8>,
    },
    /// Степпер: число в пределах, кнопки «больше/меньше» на шаг.
    Stepper {
        min: f64,
        max: f64,
        step: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        decimals: Option<u8>,
    },
    /// Всплывающее меню: значение — один из пунктов.
    PopupMenu {
        items: Vec<String>,
        /// Пустая ячейка остаётся пустой; иначе показывает первый пункт.
        #[serde(default)]
        start_blank: bool,
    },
    /// Дата и время по-русски.
    DateTime {
        #[serde(default = "long_date")]
        date: DateStyle,
        #[serde(default)]
        time: TimeStyle,
    },
    /// Длительность; единицы без диапазона — по значению.
    Duration {
        #[serde(default)]
        style: DurationStyle,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        largest: Option<DurationUnit>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        smallest: Option<DurationUnit>,
    },
    /// «Пользовательский формат»: имя, тип и плашки по порядку, как в окне Keynote.
    Custom {
        name: String,
        #[serde(default)]
        kind: CustomKind,
        tokens: Vec<CustomToken>,
    },
}

/// Тип пользовательского формата: число или текст.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CustomKind {
    #[default]
    Number,
    Text,
}

/// Плашка пользовательского формата.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum CustomToken {
    /// «Целое»: целая часть, с разделителем тысяч и не короче `digits` цифр (ведущие нули).
    Integer {
        #[serde(default = "yes")]
        thousands: bool,
        #[serde(default = "one_digit")]
        digits: u8,
    },
    /// «Десятичные знаки»: `places` знаков; `zeros: false` — без нулей на конце.
    Decimals {
        #[serde(default = "two")]
        places: u8,
        #[serde(default)]
        zeros: bool,
    },
    /// «Разряд»: число делится на тысячу, миллион…, здесь пишется буква разряда.
    Scale { unit: ScaleUnit },
    /// «Валюта»: знак валюты.
    Currency { symbol: String },
    /// «Пробел» (неразрывный).
    Space,
    /// Текст ячейки, как введён (тип «Текст»).
    CellText,
    /// Свой текст.
    Literal { text: String },
}

/// Разряд числа: тысячи, миллионы, миллиарды, триллионы.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ScaleUnit {
    Thousands,
    Millions,
    Billions,
    Trillions,
}

impl ScaleUnit {
    pub fn divisor(self) -> f64 {
        match self {
            ScaleUnit::Thousands => 1e3,
            ScaleUnit::Millions => 1e6,
            ScaleUnit::Billions => 1e9,
            ScaleUnit::Trillions => 1e12,
        }
    }
    pub fn letter(self) -> &'static str {
        match self {
            ScaleUnit::Thousands => "K",
            ScaleUnit::Millions => "M",
            ScaleUnit::Billions => "B",
            ScaleUnit::Trillions => "T",
        }
    }
}

fn one_digit() -> u8 {
    1
}

/// Предел знаков после запятой и цифр целого — как в окне «Пользовательский формат».
pub const CUSTOM_MAX_PLACES: u8 = 10;
pub const CUSTOM_MAX_DIGITS: u8 = 9;

/// Число по плашкам пользовательского формата.
fn custom_number(v: f64, tokens: &[CustomToken]) -> String {
    let scaled = tokens.iter().fold(v, |v, t| match t {
        CustomToken::Scale { unit } => v / unit.divisor(),
        _ => v,
    });
    let (places, zeros) = tokens
        .iter()
        .find_map(|t| match t {
            CustomToken::Decimals { places, zeros } => Some(((*places).min(CUSTOM_MAX_PLACES), *zeros)),
            _ => None,
        })
        .unwrap_or((0, false));
    // Половина — от нуля, как у Keynote (12500,5 → 12501, 2,675 → 2,68), через общий помощник.
    let plain = format_fixed_half_away(scaled.abs(), places as usize);
    let (int, frac) = plain.split_once('.').unwrap_or((plain.as_str(), ""));
    let frac = if zeros { frac } else { frac.trim_end_matches('0') };
    let negative = scaled < 0.0 && (int.bytes().any(|b| b != b'0') || frac.bytes().any(|b| b != b'0'));
    let decimal_mark = crate::locale::number_text("0.5", false).and_then(|s| s.chars().nth(1)).unwrap_or(',');
    let mut out = String::new();
    let mut sign_done = !negative;
    for t in tokens {
        // Минус — перед первой числовой плашкой, даже если «Целого» нет.
        if !sign_done && matches!(t, CustomToken::Integer { .. } | CustomToken::Decimals { .. }) {
            out.push('-');
            sign_done = true;
        }
        match t {
            CustomToken::Integer { thousands, digits } => {
                let padded = format!("{int:0>width$}", width = (*digits).clamp(1, CUSTOM_MAX_DIGITS) as usize);
                out += &if *thousands { group_digits(&padded, &group_mark()) } else { padded };
            }
            CustomToken::Decimals { .. } => {
                if !frac.is_empty() {
                    out.push(decimal_mark);
                    out += frac;
                }
            }
            CustomToken::Scale { unit } => out += unit.letter(),
            CustomToken::Currency { symbol } => out += symbol,
            CustomToken::Space => out.push(NBSP),
            CustomToken::CellText => {}
            CustomToken::Literal { text } => out += text,
        }
    }
    out
}

/// Разделитель тысяч по языку документа (у «1 000» — то, что между «1» и «000»).
fn group_mark() -> String {
    crate::locale::number_text("1000", true)
        .and_then(|s| s.strip_prefix('1').and_then(|r| r.strip_suffix("000")).map(str::to_string))
        .unwrap_or_else(|| NBSP.to_string())
}

/// Цифры строкой по три, без перевода в число: ведущие нули и длинные числа сохраняются.
fn group_digits(digits: &str, mark: &str) -> String {
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out += mark;
        }
        out.push(ch);
    }
    out
}

impl CellFormat {
    /// Элемент управления в ячейке (флажок, звёзды, ползунок, степпер, меню), а не вид числа.
    pub fn is_control(&self) -> bool {
        matches!(self, CellFormat::Checkbox | CellFormat::StarRating | CellFormat::Slider { .. } | CellFormat::Stepper { .. } | CellFormat::PopupMenu { .. })
    }
}

fn long_date() -> DateStyle {
    DateStyle::Long
}

/// Как показать дату: 28.11.26, 28.11.2026, 28 нояб. 2026 г., 28 ноября 2026 г., суббота, 28 ноября 2026 г.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DateStyle {
    None,
    Short,
    Numeric,
    Medium,
    #[default]
    Long,
    Full,
}

/// Как показать время: 14:30 или 14:30:15.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TimeStyle {
    #[default]
    None,
    Short,
    Medium,
}

/// Вид длительности: 1:30:00, 1ч 30м, 1 час 30 минут.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DurationStyle {
    Compact,
    #[default]
    Short,
    Full,
}

/// Единица длительности, от крупной к мелкой.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DurationUnit {
    Weeks,
    Days,
    Hours,
    Minutes,
    Seconds,
}

fn two() -> u8 {
    2
}
fn yes() -> bool {
    true
}

/// Что показывает ячейка.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CellValue {
    Text(String),
    Checkbox(bool),
    Stars(u8),
    /// Формула не посчиталась: красный треугольник посреди ячейки, причина — в подсказке.
    Error(String),
}

/// Дата и время из текста ячейки в виде `date` и `time` по языку документа; не дата — `None`.
pub fn show_date_time(raw: &str, date: DateStyle, time: TimeStyle) -> Option<String> {
    datetime::show(raw, date, time)
}

/// Сегодняшняя дата полностью на языке документа: «30 ноября 2026 г.», как в подписи
/// «Включить имя и дату» при печати Keynote.
pub fn today_long_date(locale: &crate::DocumentLocale) -> String {
    let (y, m, d) = today();
    locale.run(|| show_date_time(&format!("{y:04}-{m:02}-{d:02}"), DateStyle::Long, TimeStyle::None)).unwrap_or_default()
}

/// Подпись «Имя и дата» при печати: «Имя - 30 ноября 2026 г.»; если дату показать
/// не удалось — только имя, без висящего дефиса.
pub fn print_name_date(name: &str, locale: &crate::DocumentLocale) -> String {
    name_with_date(name, &today_long_date(locale))
}

fn name_with_date(name: &str, date: &str) -> String {
    if date.trim().is_empty() { name.to_string() } else { format!("{name} - {date}") }
}

#[cfg(test)]
mod print_name_date_tests {
    #[test]
    fn name_without_date_has_no_dangling_dash() {
        assert_eq!(super::name_with_date("Доклад", ""), "Доклад");
        assert_eq!(super::name_with_date("Доклад", "30 ноября 2026 г."), "Доклад - 30 ноября 2026 г.");
    }

    #[test]
    fn half_away_from_zero_rounding_matches_keynote() {
        assert_eq!(super::format_fixed_half_away(12500.5, 0), "12501");
        assert_eq!(super::format_fixed_half_away(12150.5, 0), "12151");
        assert_eq!(super::format_fixed_half_away(-12500.5, 0), "-12501");
        assert_eq!(super::format_fixed_half_away(-2.5, 0), "-3");
        assert_eq!(super::format_fixed_half_away(1.005, 2), "1.01");
        assert_eq!(super::format_fixed_half_away(0.145 * 100.0, 0), "15");
        assert_eq!(super::format_fixed_half_away(99.95, 1), "100.0");
        assert_eq!(super::format_fixed_half_away(0.0005, 3), "0.001");
        assert_eq!(super::format_fixed_half_away(2.4999999999999, 0), "2");
        assert_eq!(super::format_fixed_half_away(-0.004, 2), "0.00");
        assert_eq!(super::format_fixed_half_away(2.675, 2), "2.68");
        // Пользовательский формат числа тоже округляет половину от нуля (2.675 → 2,68; 12500.5 → 12501).
        let fmt_2 = super::CellFormat::Custom {
            name: "2 знака".into(),
            kind: super::CustomKind::Number,
            tokens: vec![
                super::CustomToken::Integer { thousands: false, digits: 1 },
                super::CustomToken::Decimals { places: 2, zeros: true },
            ],
        };
        assert_eq!(fmt_2.display("2.675"), super::CellValue::Text("2,68".into()));
        let fmt_0 = super::CellFormat::Custom {
            name: "целое".into(),
            kind: super::CustomKind::Number,
            tokens: vec![super::CustomToken::Integer { thousands: false, digits: 1 }],
        };
        assert_eq!(fmt_0.display("12500.5"), super::CellValue::Text("12501".into()));
    }
}

/// Неразрывный пробел: разделитель тысяч и перед знаками «%» и валюты.
const NBSP: char = '\u{a0}';

/// Число из текста ячейки: «1 234,5», «1234.5», «-3».
pub fn parse_cell_number(raw: &str) -> Option<f64> {
    let s: String = raw.trim().chars().filter(|c| !c.is_whitespace() && *c != NBSP && *c != '\u{202f}').collect();
    let s = s.trim_end_matches('%').replace('−', "-").replace(',', ".");
    if s.is_empty() {
        return None;
    }
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Число в ячейке для сортировки, условий и выравнивания: число или деньги («$5» — 5).
pub fn cell_amount(raw: &str) -> Option<f64> {
    parse_cell_number(raw).or_else(|| crate::currency_signs::money(raw.trim()).map(|m| m.value))
}

fn group_thousands(int: &str) -> String {
    let (sign, digits) = int.strip_prefix('-').map(|d| ("-", d)).unwrap_or(("", int));
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(NBSP);
        }
        out.push(ch);
    }
    format!("{sign}{out}")
}

/// Округлить число до `decimals` знаков после запятой с округлением половины от нуля
/// (`12500.5` → `12501`, `-12500.5` → `-12501`, `1.005` → `1.01`), как в Keynote.
pub(crate) fn format_fixed_half_away(v: f64, decimals: usize) -> String {
    if !v.is_finite() {
        return format!("{v:.decimals$}");
    }
    if v == 0.0 {
        return format!("{:.decimals$}", 0.0);
    }
    let neg = v.is_sign_negative();
    let abs = v.abs();
    // Большие целые числа (abs >= 2^52) не имеют дробной части в f64 — не обрезаем их до 15 значащих цифр.
    if abs >= (1u64 << 52) as f64 {
        return format!("{v:.decimals$}");
    }
    // 15 значащих цифр, как у Keynote: убирает двоичный хвост вроде 0.145*100 = 14.499999999999998.
    let sci = format!("{abs:.14e}");
    let Some((mant, exp_s)) = sci.split_once('e') else {
        return format!("{v:.decimals$}");
    };
    let Ok(exp) = exp_s.parse::<i32>() else {
        return format!("{v:.decimals$}");
    };
    if exp.abs() > 250 {
        return format!("{v:.decimals$}");
    }
    let mut digits: Vec<u8> = mant.bytes().filter(|b| b.is_ascii_digit()).collect();
    // Десятичная точка стоит после `exp + 1` цифр (при exp < 0 перед первой цифрой `-exp - 1` нулей).
    let keep = exp + 1 + decimals as i32;
    let mut int_len: i32;
    let mut kept: Vec<u8>;
    if keep < 0 {
        int_len = 1;
        kept = vec![b'0'; 1 + decimals];
    } else if keep == 0 {
        let round_up = digits.first().copied().unwrap_or(b'0') >= b'5';
        int_len = 1;
        kept = vec![b'0'; 1 + decimals];
        if round_up {
            if let Some(last) = kept.last_mut() {
                *last = b'1';
            }
        }
    } else {
        let k = keep as usize;
        let round_up = digits.get(k).copied().unwrap_or(b'0') >= b'5';
        if digits.len() < k {
            digits.resize(k, b'0');
        }
        kept = digits[..k].to_vec();
        int_len = exp + 1;
        if round_up {
            let mut carry = true;
            for d in kept.iter_mut().rev() {
                if *d < b'9' {
                    *d += 1;
                    carry = false;
                    break;
                }
                *d = b'0';
            }
            if carry {
                kept.insert(0, b'1');
                int_len += 1;
            }
        }
        // Если число < 1 (int_len <= 0), дописываем ведущие нули до вида `0.<decimals цифр>`.
        if int_len <= 0 {
            let pad = (1 - int_len) as usize;
            let mut full = vec![b'0'; pad];
            full.extend_from_slice(&kept);
            kept = full;
            int_len = 1;
        }
    }
    let all_zero = kept.iter().all(|&b| b == b'0');
    let mut out = String::with_capacity(kept.len() + 2);
    if neg && !all_zero {
        out.push('-');
    }
    let split = int_len as usize;
    for &b in &kept[..split] {
        out.push(b as char);
    }
    if decimals > 0 {
        out.push('.');
        for &b in &kept[split..] {
            out.push(b as char);
        }
    }
    out
}

/// Число по языку документа; по-русски — запятая, по желанию пробелы между тысячами.
pub fn format_cell_number(v: f64, decimals: Option<u8>, thousands: bool) -> String {
    let s = match decimals {
        Some(d) => format_fixed_half_away(v, d as usize),
        None => {
            // Как Keynote: 15 значащих цифр («5/7» — 0,714285714285714), без хвоста ошибок округления.
            // Малые числа — целиком («1,6E-19» — 0,00000000000000000016); остаток сложения гасит само сложение.
            let r: f64 = format!("{v:.14e}").parse().unwrap_or(v);
            format!("{r}")
        }
    };
    let (int, frac) = match s.split_once('.') {
        Some((i, f)) => (i.to_string(), Some(f.to_string())),
        None => (s.clone(), None),
    };
    // «−0» без дроби — просто ноль; у −0,5 минус остаётся.
    let zero = frac.as_deref().is_none_or(|f| f.bytes().all(|b| b == b'0'));
    let int = if int == "-0" && zero { "0".to_string() } else { int };
    let plain = match &frac {
        Some(f) => format!("{int}.{f}"),
        None => int.clone(),
    };
    if let Some(s) = crate::locale::number_text(&plain, thousands) {
        return s;
    }
    let int = if thousands { group_thousands(&int) } else { int };
    match frac {
        Some(f) => format!("{int},{f}"),
        None => int,
    }
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// Дробная часть 0..1 как p/q: ближайшая дробь со знаменателем не больше `max` или кратная 1/`fixed`.
fn fraction_parts(frac: f64, denominator: u32) -> (u64, u64) {
    let best_up_to = matches!(denominator, 9 | 99 | 999);
    if best_up_to {
        let mut best = (0u64, 1u64, f64::MAX);
        for q in 1..=denominator as u64 {
            let p = (frac * q as f64).round() as u64;
            let err = (frac - p as f64 / q as f64).abs();
            if err < best.2 - 1e-12 {
                best = (p, q, err);
            }
        }
        (best.0, best.1)
    } else {
        let q = denominator.max(1) as u64;
        let p = (frac * q as f64).round() as u64;
        let g = gcd(p, q).max(1);
        (p / g, q / g)
    }
}

impl CellFormat {
    pub fn display(&self, raw: &str) -> CellValue {
        let number = || parse_cell_number(raw);
        let text = |s: Option<String>| CellValue::Text(s.unwrap_or_else(|| raw.to_string()));
        match self {
            CellFormat::Text => CellValue::Text(raw.to_string()),
            CellFormat::Number { decimals, thousands } => text(number().map(|v| format_cell_number(v, *decimals, *thousands))),
            CellFormat::Currency { symbol, decimals, thousands } => {
                text(number().map(|v| crate::locale::current_currency_signs().write(&format_cell_number(v, Some(*decimals), *thousands), symbol)))
            }
            // «0,25» — 25 %, как в Keynote; введённое со знаком «25%» — как есть.
            CellFormat::Percent { decimals } => {
                let scale = if raw.trim_end().ends_with('%') { 1.0 } else { 100.0 };
                text(number().map(|v| format!("{}{NBSP}%", format_cell_number(v * scale, *decimals, false))))
            }
            CellFormat::Scientific { decimals } => text(number().map(|v| {
                if v == 0.0 || !v.is_finite() {
                    let z = format_fixed_half_away(0.0, *decimals as usize);
                    let m = crate::locale::number_text(&z, false).unwrap_or_else(|| z.replace('.', ","));
                    return format!("{m}E+00");
                }
                let mut exp = v.abs().log10().floor() as i32;
                let mut m_val = v / 10_f64.powi(exp);
                let mut m_str = format_fixed_half_away(m_val, *decimals as usize);
                if m_str.trim_start_matches('-').starts_with("10") {
                    exp += 1;
                    m_val /= 10.0;
                    m_str = format_fixed_half_away(m_val, *decimals as usize);
                }
                let m = crate::locale::number_text(&m_str, false).unwrap_or_else(|| m_str.replace('.', ","));
                format!("{m}E{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs())
            })),
            CellFormat::Fraction { denominator } => text(number().map(|v| {
                let sign = if v < 0.0 { "-" } else { "" };
                let a = v.abs();
                let mut whole = a.trunc() as u64;
                let (mut p, q) = fraction_parts(a.fract(), *denominator);
                if p == q {
                    whole += 1;
                    p = 0;
                }
                match (whole, p) {
                    (w, 0) => format!("{sign}{w}"),
                    (0, p) => format!("{sign}{p}/{q}"),
                    (w, p) => format!("{sign}{w} {p}/{q}"),
                }
            })),
            CellFormat::Checkbox => {
                let t = raw.trim().to_lowercase();
                CellValue::Checkbox(matches!(t.as_str(), "1" | "true" | "да" | "yes" | "истина" | "✓" | "☑" | "x" | "х"))
            }
            CellFormat::StarRating => CellValue::Stars(number().map(|v| v.round().clamp(0.0, 5.0) as u8).unwrap_or(0)),
            CellFormat::Slider { min, max, decimals, .. } | CellFormat::Stepper { min, max, decimals, .. } => {
                text(number().map(|v| format_cell_number(v.clamp(min.min(*max), max.max(*min)), *decimals, false)))
            }
            CellFormat::PopupMenu { items, start_blank } => match (raw.trim().is_empty(), items.first()) {
                (true, Some(first)) if !start_blank => CellValue::Text(first.clone()),
                _ => CellValue::Text(raw.to_string()),
            },
            CellFormat::DateTime { date, time } => text(datetime::show(raw, *date, *time)),
            CellFormat::Duration { style, largest, smallest } => text(duration::show(raw, *style, *largest, *smallest)),
            CellFormat::Custom { kind: CustomKind::Number, tokens, .. } => text(number().map(|v| custom_number(v, tokens))),
            CellFormat::Custom { kind: CustomKind::Text, tokens, .. } => CellValue::Text(
                tokens
                    .iter()
                    .map(|t| match t {
                        CustomToken::CellText => raw.to_string(),
                        CustomToken::Literal { text } => text.clone(),
                        CustomToken::Space => NBSP.to_string(),
                        _ => String::new(),
                    })
                    .collect(),
            ),
        }
    }
}

// ---------- Выделение по условию

/// Правило «Выделения по условию»: условие и вид ячейки, когда оно выполнено.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HighlightRule {
    pub condition: HighlightCondition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fill: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text_color: Option<Color>,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
}

/// Условия правил, как в Keynote: числа, текст, пустая ячейка.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum HighlightCondition {
    Equal { value: f64 },
    NotEqual { value: f64 },
    GreaterThan { value: f64 },
    GreaterOrEqual { value: f64 },
    LessThan { value: f64 },
    LessOrEqual { value: f64 },
    Between { from: f64, to: f64 },
    NotBetween { from: f64, to: f64 },
    TextIs { text: String },
    TextIsNot { text: String },
    TextStartsWith { text: String },
    TextEndsWith { text: String },
    TextContains { text: String },
    TextNotContains { text: String },
    Blank,
    NotBlank,
}

impl HighlightCondition {
    /// Выполнено ли условие для текста ячейки. Числовые — только для чисел; текст — без учёта регистра.
    pub fn matches(&self, raw: &str) -> bool {
        use HighlightCondition::*;
        let n = cell_amount(raw);
        let num = |f: &dyn Fn(f64) -> bool| n.is_some_and(f);
        let low = raw.trim().to_lowercase();
        let t = |s: &String| s.trim().to_lowercase();
        let range = |a: f64, b: f64, v: f64| v >= a.min(b) && v <= a.max(b);
        match self {
            Equal { value } => num(&|v| v == *value),
            NotEqual { value } => num(&|v| v != *value),
            GreaterThan { value } => num(&|v| v > *value),
            GreaterOrEqual { value } => num(&|v| v >= *value),
            LessThan { value } => num(&|v| v < *value),
            LessOrEqual { value } => num(&|v| v <= *value),
            Between { from, to } => num(&|v| range(*from, *to, v)),
            NotBetween { from, to } => num(&|v| !range(*from, *to, v)),
            TextIs { text } => low == t(text),
            TextIsNot { text } => low != t(text),
            TextStartsWith { text } => low.starts_with(&t(text)),
            TextEndsWith { text } => low.ends_with(&t(text)),
            TextContains { text } => low.contains(&t(text)),
            TextNotContains { text } => !low.contains(&t(text)),
            Blank => low.is_empty(),
            NotBlank => !low.is_empty(),
        }
    }
}
