//! Правки прямоугольника ячеек из меню Keynote: «Очистить все», «Переносить по словам»,
//! «Вырезать / Скопировать / Вставить (в текущем стиле)», «Подогнать ширину / высоту
//! под размер содержимого». Прямоугольник — концы включительно.
use super::{has_text, Slot};
use crate::{TableCell, TableObject, TextContent};

const MIN_FIT: f64 = 20.0;
const MAX_WIDTH: f64 = 2000.0;

impl TableObject {
    /// Начала ячеек, лежащих в прямоугольнике целиком или начинающихся в нём.
    fn owners_in(&self, r0: usize, c0: usize, r1: usize, c1: usize) -> Vec<(usize, usize)> {
        let layout = self.layout();
        layout.places.iter().filter(|p| p.r >= r0 && p.r <= r1 && p.c >= c0 && p.c <= c1).map(|p| (p.r, p.c)).collect()
    }

    /// В прямоугольнике есть текст («Очистить все» не серое).
    pub fn has_content(&self, r0: usize, c0: usize, r1: usize, c1: usize) -> bool {
        self.owners_in(r0, c0, r1, c1).into_iter().any(|(r, c)| self.cell_index_at(r, c).is_some_and(|i| has_text(&self.rows[r].cells[i])))
    }

    /// «Очистить все»: текст и оформление ячеек — как у новой ячейки; объединения остаются.
    pub fn clear_cells(&mut self, r0: usize, c0: usize, r1: usize, c1: usize) {
        for (r, c) in self.owners_in(r0, c0, r1, c1) {
            if let Some(cell) = self.cell_at_mut(r, c) {
                *cell = TableCell { col_span: cell.col_span, row_span: cell.row_span, ..TableCell::like_keynote("") };
            }
        }
    }

    /// «Переносить по словам» у ячеек прямоугольника.
    pub fn set_wrap(&mut self, r0: usize, c0: usize, r1: usize, c1: usize, wrap: bool) {
        for (r, c) in self.owners_in(r0, c0, r1, c1) {
            if let Some(cell) = self.cell_at_mut(r, c) {
                cell.no_wrap = !wrap;
            }
        }
    }

    /// Скопировать ячейки `from` в клетку `to`, как «Скопировать» и «Вставить» Keynote:
    /// таблица дорастает строками (над итогами) и столбцами, объединения под вставкой
    /// разъединяются, объединённая ячейка ложится одной обычной. `cut` — «Вырезать»:
    /// откуда взяли, ячейки очищаются. `match_style` — «Вставить в текущем стиле»:
    /// переносится только текст, вид остаётся у ячеек, куда вставили.
    pub fn copy_cells(&mut self, from: (usize, usize, usize, usize), to: (usize, usize), cut: bool, match_style: bool) {
        let (r0, c0, r1, c1) = from;
        if r0 > r1 || c0 > c1 || r1 >= self.rows.len() || c1 >= self.columns.len() {
            return;
        }
        let g = self.grid();
        let clip: Vec<Vec<Option<TableCell>>> = (r0..=r1)
            .map(|r| {
                (c0..=c1)
                    .map(|c| match &g[r][c] {
                        Slot::Cell(cell) => Some(cell.clone()),
                        Slot::By(br, bc) if (r0..=r1).contains(br) && (c0..=c1).contains(bc) => None,
                        Slot::By(br, bc) => match &g[*br][*bc] {
                            Slot::Cell(owner) => Some(super::empty_like(owner)),
                            Slot::By(..) => None,
                        },
                    })
                    .collect()
            })
            .collect();
        if cut {
            self.clear_cells(r0, c0, r1, c1);
        }
        let (rows, cols) = (r1 - r0 + 1, c1 - c0 + 1);
        while self.rows.len() < to.0 + rows {
            self.insert_row(self.rows.len() - self.footer_rows as usize);
        }
        while self.columns.len() < to.1 + cols {
            self.insert_column(self.columns.len());
        }
        self.unmerge_cells(to.0, to.1, to.0 + rows - 1, to.1 + cols - 1);
        for (dr, line) in clip.into_iter().enumerate() {
            for (dc, cell) in line.into_iter().enumerate() {
                let Some(cell) = cell else { continue };
                let Some(target) = self.cell_at_mut(to.0 + dr, to.1 + dc) else { continue };
                if match_style {
                    let mut body = cell.text.body.clone();
                    keep_look(&target.text, &mut body);
                    target.text.body = body;
                } else {
                    *target = TableCell { col_span: 1, row_span: 1, ..cell };
                }
            }
        }
    }

    /// «Подогнать высоту под размер содержимого»: строка — по самой высокой ячейке
    /// (пустая — по одной строке её шрифта); объединённые по высоте не считаются.
    pub fn fit_rows(&mut self, rows: &[usize], mut measure: impl FnMut(&TextContent, f64) -> f64) {
        let places = self.layout().places;
        for &r in rows {
            let mut h = MIN_FIT;
            for p in places.iter().filter(|p| p.r == r && p.r_end - p.r == 1) {
                let cell = &self.rows[p.r].cells[p.index];
                let ins = &cell.text.insets;
                let width: f64 = self.columns[p.c..p.c_end].iter().sum();
                let mut text = cell.text.clone();
                if !has_text(cell) {
                    text.body = crate::TextBody { paragraphs: vec![first_line_like(&cell.text)] };
                }
                h = h.max((measure(&text, (width - ins.left - ins.right).max(1.0)) + ins.top + ins.bottom).ceil());
            }
            if let Some(row) = self.rows.get_mut(r) {
                row.height = h;
            }
        }
    }

    /// «Подогнать ширину под размер содержимого»: столбец — по самому широкому тексту
    /// без лишних переносов; объединённые по ширине не считаются.
    pub fn fit_columns(&mut self, cols: &[usize], mut measure: impl FnMut(&TextContent, f64) -> f64) {
        let places = self.layout().places;
        for &c in cols {
            let mut w = MIN_FIT;
            for p in places.iter().filter(|p| p.c == c && p.c_end - p.c == 1) {
                let cell = &self.rows[p.r].cells[p.index];
                if !has_text(cell) {
                    continue;
                }
                let target = measure(&cell.text, MAX_WIDTH);
                let (mut lo, mut hi) = (1.0_f64, MAX_WIDTH);
                while hi - lo > 1.0 {
                    let mid = ((lo + hi) / 2.0).floor();
                    if measure(&cell.text, mid) <= target + 0.5 {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                w = w.max((hi + cell.text.insets.left + cell.text.insets.right).ceil());
            }
            if let Some(col) = self.columns.get_mut(c) {
                *col = w;
            }
        }
    }
}

/// Строка «X» с видом первого абзаца: высота одной строки шрифта ячейки.
fn first_line_like(text: &TextContent) -> crate::Paragraph {
    let first = text.body.paragraphs.first();
    let mut p = crate::Paragraph::plain("X");
    if let Some(f) = first {
        p.style = f.style.clone();
        if let (Some(run), Some(src)) = (p.runs.first_mut(), f.runs.first()) {
            run.style = src.style.clone();
        }
    }
    p
}

/// Текст встаёт с видом первого куска ячейки, куда вставили.
fn keep_look(target: &TextContent, body: &mut crate::TextBody) {
    let first = target.body.paragraphs.first();
    let para = first.map(|p| p.style.clone()).unwrap_or_default();
    let run = first.and_then(|p| p.runs.first()).map(|r| r.style.clone()).unwrap_or_default();
    for p in &mut body.paragraphs {
        p.style = para.clone();
        for r in &mut p.runs {
            r.style = run.clone();
            r.char_style_name = None;
        }
    }
}

/// Не больше пяти строк заголовков и пяти строк итогов, как в Keynote.
const MAX_HEADER_ROWS: u32 = 5;

/// Сколько строк заголовков (или итогов) можно в таблице из `rows` строк, когда
/// с другого края `other` строк: до пяти, и хотя бы одна строка остаётся телом —
/// так Keynote 14.5 даёт выбрать в меню (замер 02.12).
pub fn max_edge_rows(rows: usize, other: u32) -> u32 {
    (rows as u32).saturating_sub(other + 1).min(MAX_HEADER_ROWS)
}

impl TableObject {
    /// Сколько строк заголовков можно при нынешних итогах.
    pub fn max_header_rows(&self) -> u32 {
        max_edge_rows(self.rows.len(), self.footer_rows)
    }

    /// Сколько строк итогов можно при нынешних заголовках.
    pub fn max_footer_rows(&self) -> u32 {
        max_edge_rows(self.rows.len(), self.header_rows)
    }

    fn has_room_for_header(&self) -> bool {
        self.header_rows < MAX_HEADER_ROWS
    }

    /// Первая строка тела — у неё в меню «Добавить строку заголовков выше» и «Преобразовать».
    fn is_first_body_row(&self, row: usize) -> bool {
        row == self.header_rows as usize && row + (self.footer_rows as usize) < self.rows.len()
    }

    pub fn can_add_header_row_above(&self, row: usize) -> bool {
        self.has_room_for_header() && self.is_first_body_row(row)
    }

    /// У строк заголовков вместо «Добавить строку ниже» — «Добавить строку заголовков ниже».
    pub fn can_add_header_row_below(&self, row: usize) -> bool {
        self.has_room_for_header() && row < self.header_rows as usize
    }

    /// Первую строку тела можно сделать заголовком, если она не часть ячейки, объединённой по вертикали.
    pub fn can_convert_to_header_row(&self, row: usize) -> bool {
        // Строка тела становится заголовком — тело не должно опустеть.
        self.header_rows < self.max_header_rows() && self.is_first_body_row(row) && !self.layout().places.iter().any(|p| p.r_end - p.r > 1 && p.r <= row && p.r_end > row)
    }

    /// «Добавить строку заголовков выше»: пустая строка встаёт последней строкой заголовков.
    pub fn add_header_row_above(&mut self, row: usize) -> bool {
        if !self.can_add_header_row_above(row) {
            return false;
        }
        self.insert_row(row);
        self.header_rows += 1;
        true
    }

    /// «Добавить строку заголовков ниже»: пустая строка заголовка прямо под строкой `row`.
    pub fn add_header_row_below(&mut self, row: usize) -> bool {
        if !self.can_add_header_row_below(row) {
            return false;
        }
        self.insert_row(row + 1);
        self.header_rows += 1;
        true
    }

    /// «Преобразовать в строку заголовков»: строка остаётся на месте и становится последним заголовком.
    pub fn convert_to_header_row(&mut self, row: usize) -> bool {
        if !self.can_convert_to_header_row(row) {
            return false;
        }
        self.header_rows += 1;
        true
    }

    /// Как в Keynote, новая строка заголовков не меняет общую высоту таблицы `total`.
    /// Новая строка — по одной строке текста, затем все строки ужимаются в одной пропорции.
    pub fn keep_height(&mut self, new_row: usize, total: f64, measure: impl FnMut(&TextContent, f64) -> f64) {
        if new_row >= self.rows.len() {
            return;
        }
        self.fit_rows(&[new_row], measure);
        let sum: f64 = self.rows.iter().map(|r| r.height).sum();
        if sum <= 0.0 {
            return;
        }
        // Как у Keynote: все строки, и новая тоже, в одной пропорции, без нижнего предела по тексту.
        let k = total / sum;
        self.rows.iter_mut().for_each(|r| r.height *= k);
    }
}
