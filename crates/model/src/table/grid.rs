//! Сетка таблицы с объединёнными ячейками. В строке ячейки, закрытые объединённой
//! соседкой, пропущены: ячейки встают в свободные клетки по порядку (`layout`).
//! Объединение, разъединение и правки строк и столбцов идут по сетке.
use super::formula_refs::RefShift;
use super::{CellFormat, TableCell, TableObject, TableRow};
use crate::{AutoFit, Paragraph, TextAlign, TextBody, TextContent, TextRole, TextRun};

mod autofill;
mod move_lines;
mod range_edits;
pub use range_edits::max_edge_rows;

#[derive(Clone)]
enum Slot {
    Cell(TableCell),
    /// Закрыта ячейкой, начинающейся в этой клетке.
    By(usize, usize),
}

/// Пустая ячейка с оформлением `cell`: заливка, рамка, шрифт и формат числа переходят,
/// а флажок, звёзды, ползунок, степпер и меню — нет (как при разъединении в Keynote).
fn empty_like(cell: &TableCell) -> TableCell {
    let mut c = cell.clone();
    if c.format.as_ref().is_some_and(CellFormat::is_control) {
        c.format = None;
    }
    let first = cell.text.body.paragraphs.first();
    let style = first.and_then(|p| p.runs.first()).map(|r| r.style.clone()).unwrap_or_default();
    let mut p = Paragraph::plain("");
    if let Some(f) = first {
        p.style = f.style.clone();
    }
    if let Some(run) = p.runs.first_mut() {
        run.style = style;
    }
    c.text.body = TextBody { paragraphs: vec![p] };
    c.col_span = 1;
    c.row_span = 1;
    c
}

fn has_text(c: &TableCell) -> bool {
    c.text.body.paragraphs.iter().any(|p| p.runs.iter().any(|r| !r.text.is_empty()))
}

/// Как в Keynote: ячейки одной строки — один абзац через табуляцию, строки — абзацами,
/// выравнивание влево. Абзацы внутри ячейки остаются, следующая ячейка продолжает последний.
fn joined_like_keynote(filled: &[&(usize, TableCell)]) -> TextBody {
    let mut paragraphs: Vec<Paragraph> = Vec::new();
    let mut row = usize::MAX;
    for (r, cell) in filled.iter().map(|x| (x.0, &x.1)) {
        let new_row = r != row;
        row = r;
        for (j, p) in cell.text.body.paragraphs.iter().enumerate() {
            if new_row || j > 0 {
                let mut next = p.clone();
                next.style.align = Some(TextAlign::Left);
                paragraphs.push(next);
                continue;
            }
            let para = paragraphs.last_mut().expect("абзац строки уже есть");
            let style = para.runs.last().map(|x| x.style.clone()).unwrap_or_default();
            para.runs.push(TextRun { text: "\t".into(), style, char_style_name: None });
            para.runs.extend(p.runs.iter().cloned());
        }
    }
    TextBody { paragraphs }
}

impl TableObject {
    fn grid(&self) -> Vec<Vec<Slot>> {
        let layout = self.layout();
        let mut g: Vec<Vec<Option<Slot>>> = vec![vec![None; self.columns.len()]; self.rows.len()];
        for p in &layout.places {
            for (r, row) in g.iter_mut().enumerate().take(p.r_end).skip(p.r) {
                for (c, slot) in row.iter_mut().enumerate().take(p.c_end).skip(p.c) {
                    *slot = Some(if (r, c) == (p.r, p.c) {
                        let mut cell = self.rows[p.r].cells[p.index].clone();
                        cell.col_span = (p.c_end - p.c) as u32;
                        cell.row_span = (p.r_end - p.r) as u32;
                        Slot::Cell(cell)
                    } else {
                        Slot::By(p.r, p.c)
                    });
                }
            }
        }
        // Пустая клетка — пустая ячейка с полями соседней в строке (или первой в таблице), как в старой таблице.
        let first = self.rows.iter().find_map(|r| r.cells.first()).map(|c| c.text.insets);
        g.into_iter()
            .enumerate()
            .map(|(r, row)| {
                let insets = self.rows[r].cells.first().map(|c| c.text.insets).or(first);
                row.into_iter()
                    .map(|s| {
                        s.unwrap_or_else(|| {
                            let mut cell = TableCell::like_keynote("");
                            if let Some(i) = insets {
                                cell.text.insets = i;
                            }
                            Slot::Cell(cell)
                        })
                    })
                    .collect()
            })
            .collect()
    }

    fn set_grid(&mut self, g: Vec<Vec<Slot>>, heights: Vec<f64>) {
        self.rows = g
            .into_iter()
            .zip(heights)
            .map(|(row, height)| TableRow { height, cells: row.into_iter().filter_map(|s| if let Slot::Cell(c) = s { Some(c) } else { None }).collect() })
            .collect();
    }

    fn heights(&self) -> Vec<f64> {
        self.rows.iter().map(|r| r.height).collect()
    }

    /// Номер в массиве строки `row` ячейки, начинающейся в клетке (`row`, `col`); закрытая клетка — нет.
    pub fn cell_index_at(&self, row: usize, col: usize) -> Option<usize> {
        let layout = self.layout();
        let p = layout.places[(*layout.owner.get(row)?.get(col)?)?];
        ((p.r, p.c) == (row, col)).then_some(p.index)
    }

    /// Ячейка, которой принадлежит клетка (`row`, `col`), и её начало.
    pub fn cell_owner(&self, row: usize, col: usize) -> Option<(usize, usize)> {
        let layout = self.layout();
        let p = layout.places[(*layout.owner.get(row)?.get(col)?)?];
        Some((p.r, p.c))
    }

    /// Ячейка в клетке (`row`, `col`) — та, которой клетка принадлежит.
    pub fn cell_at_mut(&mut self, row: usize, col: usize) -> Option<&mut TableCell> {
        let (r, c) = self.cell_owner(row, col)?;
        let index = self.cell_index_at(r, c)?;
        self.rows.get_mut(r)?.cells.get_mut(index)
    }

    /// Прямоугольник, расширенный так, чтобы объединённые ячейки входили целиком (концы включительно).
    fn widened(&self, mut r0: usize, mut c0: usize, mut r1: usize, mut c1: usize) -> (usize, usize, usize, usize) {
        let layout = self.layout();
        loop {
            let before = (r0, c0, r1, c1);
            for p in &layout.places {
                if p.r <= r1 && p.r_end > r0 && p.c <= c1 && p.c_end > c0 {
                    r0 = r0.min(p.r);
                    c0 = c0.min(p.c);
                    r1 = r1.max(p.r_end - 1);
                    c1 = c1.max(p.c_end - 1);
                }
            }
            if before == (r0, c0, r1, c1) {
                return before;
            }
        }
    }

    /// «Объединить ячейки»: прямоугольник (концы включительно) становится одной ячейкой
    /// на месте левой верхней; текст ячеек одной строки — через табуляцию, строки — абзацами, влево.
    /// Задетые объединённые ячейки входят целиком; возвращает итоговую область (концы включительно).
    pub fn merge_cells(&mut self, r0: usize, c0: usize, r1: usize, c1: usize) -> Option<(usize, usize, usize, usize)> {
        let (rows, cols) = (self.rows.len(), self.columns.len());
        if rows == 0 || cols == 0 {
            return None;
        }
        let (r0, c0, r1, c1) = self.widened(r0.min(rows - 1), c0.min(cols - 1), r1.min(rows - 1), c1.min(cols - 1));
        if (r0, c0) == (r1, c1) {
            return None;
        }
        let mut g = self.grid();
        let cells: Vec<(usize, TableCell)> = (r0..=r1).flat_map(|r| (c0..=c1).map(move |c| (r, c))).filter_map(|(r, c)| if let Slot::Cell(cell) = &g[r][c] { Some((r, cell.clone())) } else { None }).collect();
        let Slot::Cell(mut first) = g[r0][c0].clone() else { return None };
        let filled: Vec<&(usize, TableCell)> = cells.iter().filter(|(_, c)| has_text(c)).collect();
        match filled.as_slice() {
            [] => {}
            [(_, only)] => first.text.body = only.text.body.clone(),
            _ => first.text.body = joined_like_keynote(&filled),
        }
        first.col_span = (c1 - c0 + 1) as u32;
        first.row_span = (r1 - r0 + 1) as u32;
        for row in g.iter_mut().take(r1 + 1).skip(r0) {
            for slot in row.iter_mut().take(c1 + 1).skip(c0) {
                *slot = Slot::By(r0, c0);
            }
        }
        g[r0][c0] = Slot::Cell(first);
        let h = self.heights();
        self.set_grid(g, h);
        Some((r0, c0, r1, c1))
    }

    /// «Разъединить ячейки»: все объединённые ячейки, задетые прямоугольником; текст остаётся в левой верхней.
    pub fn unmerge_cells(&mut self, r0: usize, c0: usize, r1: usize, c1: usize) {
        if self.rows.is_empty() || self.columns.is_empty() {
            return;
        }
        let (last_r, last_c) = (self.rows.len() - 1, self.columns.len() - 1);
        if r0 > r1.min(last_r) || c0 > c1.min(last_c) {
            return;
        }
        let (r0, c0, r1, c1) = self.widened(r0, c0, r1.min(last_r), c1.min(last_c));
        let mut g = self.grid();
        for r in r0..=r1 {
            for c in c0..=c1 {
                let Slot::Cell(cell) = g[r][c].clone() else { continue };
                if cell.col_span < 2 && cell.row_span < 2 {
                    continue;
                }
                let empty = empty_like(&cell);
                for row in g.iter_mut().skip(r).take(cell.row_span as usize) {
                    for slot in row.iter_mut().skip(c).take(cell.col_span as usize) {
                        *slot = Slot::Cell(empty.clone());
                    }
                }
                g[r][c] = Slot::Cell(TableCell { col_span: 1, row_span: 1, ..cell });
            }
        }
        let h = self.heights();
        self.set_grid(g, h);
    }

    /// Новая строка перед `index` (`index` = число строк — в конец): вид — как у соседней,
    /// объединённая ячейка, через которую она проходит, становится выше.
    pub fn insert_row(&mut self, index: usize) {
        let index = index.min(self.rows.len());
        let like = index.min(self.rows.len().saturating_sub(1));
        let mut g = self.grid();
        for (r, row) in g.iter_mut().enumerate() {
            for slot in row.iter_mut() {
                if let Slot::Cell(c) = slot {
                    if r < index && index < r + c.row_span as usize {
                        c.row_span += 1;
                    }
                }
            }
        }
        let added: Vec<Slot> = (0..self.columns.len())
            .map(|c| match g.get(index).map(|row| &row[c]) {
                Some(Slot::By(r0, c0)) if *r0 < index => Slot::By(*r0, *c0),
                _ => Slot::Cell(self.owner_cell(&g, like, c).map(empty_like).unwrap_or_else(|| TableCell::like_keynote(""))),
            })
            .collect();
        g.insert(index, added);
        let mut h = self.heights();
        h.insert(index, self.rows.get(like).map(|r| r.height).unwrap_or(60.0));
        self.set_grid(g, h);
        self.shift_formula_references(&RefShift::InsertRow { at: index });
    }

    /// Удалить строку: объединённая ячейка, через которую она проходит, становится ниже.
    pub fn delete_row(&mut self, index: usize) {
        if index >= self.rows.len() || self.rows.len() == 1 {
            return;
        }
        let footer_start = self.rows.len() - self.footer_rows as usize;
        let mut g = self.grid();
        for r in 0..g.len() {
            for c in 0..self.columns.len() {
                let Slot::Cell(cell) = &g[r][c] else { continue };
                if cell.row_span < 2 || index < r || index >= r + cell.row_span as usize {
                    continue;
                }
                let cell = TableCell { row_span: cell.row_span - 1, ..cell.clone() };
                // Удаляют первую строку объединённой — ячейка встаёт на строку ниже.
                g[if r == index { r + 1 } else { r }][c] = Slot::Cell(cell);
            }
        }
        g.remove(index);
        let mut h = self.heights();
        h.remove(index);
        self.set_grid(g, h);
        if index < self.header_rows as usize {
            self.header_rows -= 1;
        } else if index >= footer_start && self.footer_rows > 0 {
            self.footer_rows -= 1;
        }
        // Удалили последнюю строку тела — как Keynote (замер 02.12), строк заголовков становится
        // меньше и тело снова есть; итоги — если заголовков уже нет (у Keynote не замерено).
        let rows = self.rows.len() as u32;
        while self.header_rows + self.footer_rows >= rows && self.header_rows + self.footer_rows > 0 {
            if self.header_rows > 0 { self.header_rows -= 1 } else { self.footer_rows -= 1 }
        }
        self.shift_formula_references(&RefShift::DeleteRow { at: index });
    }

    /// Новый столбец перед `index`: ширина и вид — как у соседнего.
    pub fn insert_column(&mut self, index: usize) {
        let index = index.min(self.columns.len());
        let like = index.min(self.columns.len().saturating_sub(1));
        let g0 = self.grid();
        let mut g = g0.clone();
        for (r, row) in g.iter_mut().enumerate() {
            for (c, slot) in row.iter_mut().enumerate() {
                if let Slot::Cell(cell) = slot {
                    if c < index && index < c + cell.col_span as usize {
                        cell.col_span += 1;
                    }
                }
            }
            let added = match row.get(index) {
                Some(Slot::By(r0, c0)) if *c0 < index => Slot::By(*r0, *c0),
                _ => Slot::Cell(self.owner_cell(&g0, r, like).map(empty_like).unwrap_or_else(|| TableCell::like_keynote(""))),
            };
            row.insert(index, added);
        }
        self.columns.insert(index, self.columns.get(like).copied().unwrap_or(200.0));
        let h = self.heights();
        self.set_grid(g, h);
        self.shift_formula_references(&RefShift::InsertColumn { at: index });
    }

    /// Удалить столбец: объединённая ячейка, через которую он проходит, становится уже.
    pub fn delete_column(&mut self, index: usize) {
        if index >= self.columns.len() || self.columns.len() == 1 {
            return;
        }
        let mut g = self.grid();
        for row in g.iter_mut() {
            for c in 0..row.len() {
                let Slot::Cell(cell) = &row[c] else { continue };
                if cell.col_span < 2 || index < c || index >= c + cell.col_span as usize {
                    continue;
                }
                let cell = TableCell { col_span: cell.col_span - 1, ..cell.clone() };
                row[if c == index { c + 1 } else { c }] = Slot::Cell(cell);
            }
            row.remove(index);
        }
        self.columns.remove(index);
        let h = self.heights();
        self.set_grid(g, h);
        self.shift_formula_references(&RefShift::DeleteColumn { at: index });
        if index < self.header_columns as usize {
            self.header_columns -= 1;
        }
    }

    fn owner_cell<'a>(&self, g: &'a [Vec<Slot>], row: usize, col: usize) -> Option<&'a TableCell> {
        match g.get(row)?.get(col)? {
            Slot::Cell(c) => Some(c),
            Slot::By(r, c) => match &g[*r][*c] {
                Slot::Cell(cell) => Some(cell),
                Slot::By(..) => None,
            },
        }
    }
    /// Строки тела (без заголовков и итогов), которые можно переставлять; нет —
    /// если там есть ячейки, объединённые по вертикали.
    fn sortable_body(&self) -> Option<std::ops::Range<usize>> {
        let start = (self.header_rows as usize).min(self.rows.len());
        let end = self.rows.len().saturating_sub(self.footer_rows as usize).max(start);
        let layout = self.layout();
        let tall = layout.places.iter().any(|p| p.r_end - p.r > 1 && p.r < end && p.r_end > start);
        (!tall).then_some(start..end)
    }

    /// «Преобразовать в текст»: ячейки строки через табуляцию, строка — абзац
    /// (переводы строки внутри ячейки — пробелы); вид — как у первой ячейки тела.
    pub fn as_text(&self) -> TextContent {
        let sample = self.rows.get((self.header_rows as usize).min(self.rows.len().saturating_sub(1))).and_then(|r| r.cells.first());
        let first = sample.and_then(|c| c.text.body.paragraphs.first());
        let lines = self.grid().into_iter().map(|row| {
            row.iter()
                .map(|slot| match slot {
                    Slot::Cell(c) => c.raw_text().split('\n').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "),
                    Slot::By(..) => String::new(),
                })
                .collect::<Vec<_>>()
                .join("\t")
        });
        let paragraphs = lines
            .map(|line| {
                let mut p = Paragraph::plain(&line);
                if let Some(f) = first {
                    p.style = f.style.clone();
                    if let (Some(run), Some(src)) = (p.runs.first_mut(), f.runs.first()) {
                        run.style = src.style.clone();
                    }
                }
                p
            })
            .collect();
        TextContent { body: TextBody { paragraphs }, role: TextRole::TextBox, autofit: AutoFit::GrowHeight, ..Default::default() }
    }

    /// Как в Keynote, текст не вылезает из ячеек: строка дорастает до самого высокого
    /// показанного текста (`measure` — высота текста при ширине), ниже заданной не сжимается;
    /// объединённой по высоте ячейке недостающее добавляется последней закрытой строке.
    /// `only` — мерить только ячейки, закрывающие эти клетки (`None` — все); ячейки с формулой
    /// мерятся всегда: правка любой клетки может поменять их результат. Ответ — менялась ли высота.
    /// Формулы видят только эту таблицу; с таблицами слайда — `grow_rows_to_shown_text`.
    pub fn grow_rows_to_text(&mut self, only: Option<&[(usize, usize)]>, measure: impl FnMut(&TextContent, f64) -> f64) -> bool {
        let values = self.values();
        self.grow_rows_to_shown_text(&values, only, measure)
    }

    /// То же по готовым значениям таблицы: ячейка с формулой мерится по своему результату.
    pub fn grow_rows_to_shown_text(&mut self, values: &super::TableValues, only: Option<&[(usize, usize)]>, measure: impl FnMut(&TextContent, f64) -> f64) -> bool {
        let covers = |p: &super::CellPlace| only.is_none_or(|cells| cells.iter().any(|&(r, c)| (p.r..p.r_end).contains(&r) && (p.c..p.c_end).contains(&c)));
        self.grow_rows_where(values, |cell, p| cell.is_formula() || covers(p), measure)
    }

    /// То же только для ячеек, начинающихся в `cells`: остальные строки сохраняют высоту.
    pub fn grow_rows_at(&mut self, values: &super::TableValues, cells: &[(usize, usize)], measure: impl FnMut(&TextContent, f64) -> f64) -> bool {
        self.grow_rows_where(values, |_, p| cells.contains(&(p.r, p.c)), measure)
    }

    fn grow_rows_where(&mut self, values: &super::TableValues, pick: impl Fn(&TableCell, &super::CellPlace) -> bool, mut measure: impl FnMut(&TextContent, f64) -> f64) -> bool {
        let mut places: Vec<_> = self.layout().places.into_iter().filter(|p| {
            let cell = &self.rows[p.r].cells[p.index];
            has_text(cell) && pick(cell, p)
        }).collect();
        places.sort_by_key(|p| (p.r_end - p.r, p.r_end));
        // Ширины не меняются: сколько нужно каждой ячейке, считаем до правки высот.
        let needs: Vec<f64> = places.iter().map(|p| {
            let text = self.effective_text(values, p.r, p.c, &self.rows[p.r].cells[p.index]);
            let width: f64 = self.columns[p.c..p.c_end].iter().sum();
            let height = if text.body.is_empty() { 0.0 } else { measure(&text, (width - text.insets.left - text.insets.right).max(1.0)) };
            (height + text.insets.top + text.insets.bottom).ceil()
        }).collect();
        let mut changed = false;
        for (p, need) in places.into_iter().zip(needs) {
            let have: f64 = self.rows[p.r..p.r_end].iter().map(|r| r.height).sum();
            if need > have + 1e-6 {
                self.rows[p.r_end - 1].height += need - have;
                changed = true;
            }
        }
        changed
    }

    /// Можно ли сортировать строки (как в Keynote, мешают объединённые по вертикали ячейки тела).
    pub fn can_sort_rows(&self) -> bool {
        self.sortable_body().is_some()
    }

    /// «Сортировать по возрастанию / убыванию» по столбцу `col`: строки тела едут
    /// целиком; числа раньше текста, текст без учёта регистра, пустые всегда в конце.
    /// Формулы — по результату, как в Keynote (видна только эта таблица; с таблицами
    /// слайда — `sort_rows_by`). Нельзя сортировать — таблица не меняется, ответ `false`.
    pub fn sort_rows(&mut self, col: usize, descending: bool) -> bool {
        let values = self.values();
        self.sort_rows_by(col, descending, &values)
    }

    /// То же по готовым значениям таблицы (`values` — посчитаны до сортировки).
    pub fn sort_rows_by(&mut self, col: usize, descending: bool, values: &super::TableValues) -> bool {
        self.sort_rows_moving(col, descending, values).is_some()
    }

    /// То же, что `sort_rows_by`; ответ — куда уехала каждая строка (`moved[старая] = новая`),
    /// чтобы сдвинуть ссылки на таблицу из других таблиц слайда.
    pub fn sort_rows_moving(&mut self, col: usize, descending: bool, values: &super::TableValues) -> Option<Vec<usize>> {
        let body = self.sortable_body()?;
        if col >= self.columns.len() {
            return None;
        }
        let key = |r: usize| -> SortKey {
            let text = self.cell_in_row(&self.rows[r], col).map(|(start, cell)| values.cell(r, start, cell)).unwrap_or_default();
            let t = text.trim();
            if t.is_empty() {
                SortKey::Blank
            } else if let Some(v) = super::cell_amount(t) {
                SortKey::Number(v)
            } else {
                SortKey::Text(t.to_string())
            }
        };
        let mut rows: Vec<(SortKey, usize, TableRow)> = self.rows[body.clone()].iter().enumerate().map(|(i, r)| (key(body.start + i), body.start + i, r.clone())).collect();
        rows.sort_by(|(a, _, _), (b, _, _)| a.order(b, descending));
        let mut moved: Vec<usize> = (0..self.rows.len()).collect();
        for (i, (_, from, r)) in rows.into_iter().enumerate() {
            moved[from] = body.start + i;
            self.rows[body.start + i] = r;
        }
        self.shift_formula_references(&RefShift::Rows { moved: moved.clone() });
        Some(moved)
    }

    /// Ячейка строки, стоящая в столбце `col` (в строке без вертикальных объединений),
    /// и столбец, с которого она начинается.
    fn cell_in_row<'a>(&self, row: &'a TableRow, col: usize) -> Option<(usize, &'a TableCell)> {
        let mut c = 0;
        for cell in &row.cells {
            let end = c + cell.col_span.max(1) as usize;
            if col < end {
                return Some((c, cell));
            }
            c = end;
        }
        None
    }
}

/// Ключ сортировки ячейки: пустые всегда в конце, числа раньше текста.
/// Текст сравнивается по правилам языка документа (по-русски — как Keynote и
/// `Intl.Collator("ru")` интерфейса): «ё» рядом с «е», регистр не важен (второй уровень —
/// буквы с точками и знаками).
fn compare_text(a: &str, b: &str) -> std::cmp::Ordering {
    thread_local! {
        static COLLATORS: std::cell::RefCell<std::collections::HashMap<String, std::rc::Rc<icu_collator::CollatorBorrowed<'static>>>> = Default::default();
    }
    let locale = crate::locale::collation_locale();
    let collator = COLLATORS.with(|c| {
        c.borrow_mut()
            .entry(locale.to_string())
            .or_insert_with(|| {
                let mut options = icu_collator::options::CollatorOptions::default();
                options.strength = Some(icu_collator::options::Strength::Secondary);
                let make = |l: &icu_locale_core::Locale| icu_collator::Collator::try_new(l.into(), options).ok();
                std::rc::Rc::new(make(&locale).or_else(|| make(&icu_locale_core::locale!("ru"))).expect("русские правила ICU вшиты в сборку"))
            })
            .clone()
    });
    collator.compare(a, b)
}

enum SortKey {
    Number(f64),
    Text(String),
    Blank,
}

impl SortKey {
    fn order(&self, other: &SortKey, descending: bool) -> std::cmp::Ordering {
        use std::cmp::Ordering::*;
        let rank = |k: &SortKey| match k {
            SortKey::Number(_) => 0,
            SortKey::Text(_) => 1,
            SortKey::Blank => 2,
        };
        match (self, other) {
            (SortKey::Blank, SortKey::Blank) => Equal,
            (SortKey::Blank, _) => Greater,
            (_, SortKey::Blank) => Less,
            _ => {
                let o = match (self, other) {
                    (SortKey::Number(a), SortKey::Number(b)) => a.partial_cmp(b).unwrap_or(Equal),
                    (SortKey::Text(a), SortKey::Text(b)) => compare_text(a, b),
                    _ => rank(self).cmp(&rank(other)),
                };
                if descending { o.reverse() } else { o }
            }
        }
    }
}
