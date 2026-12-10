//! Перенос строк и столбцов, как в Keynote: выбранные строки (столбцы) едут целиком —
//! с высотой (шириной), видом и формулами — на место перед строкой `to` (номер до переноса).
//! Строки не уходят из своей части: заголовок, тело и итоги переставляются каждый у себя.
//! Объединённую ячейку перенос не режет: она либо едет целиком, либо стоит.
//! Вытянутые за таблицу на холст строки (столбцы) становятся новой таблицей (замер 01.12):
//! уходят целиком, новая таблица — с теми же столбцами (строками) и видом; строки заголовка
//! и итогов остаются заголовком и итогами. Ссылки внутри вынесенного едут за ним, ссылки,
//! разошедшиеся по двум таблицам, — «#REF!», как при удалении. Отпущенные на другую таблицу —
//! встают в неё со своим видом и высотой (шириной), а цель дорастает пустыми ячейками до их
//! числа столбцов (строк). Так же — на фронте (tableExtract.ts).
use super::super::formula_refs::{moved_line, RefShift};
use super::TableObject;
use std::ops::Range;

impl TableObject {
    /// Можно ли перенести `count` строк с `from` на место перед `to`.
    pub fn can_move_rows(&self, from: usize, count: usize, to: usize) -> bool {
        let n = self.rows.len();
        let header = (self.header_rows as usize).min(n);
        let footer = n - (self.footer_rows as usize).min(n - header);
        let parts = [0..header, header..footer, footer..n];
        let layout = self.layout();
        let cuts = |x: usize| layout.places.iter().any(|p| p.r < x && x < p.r_end);
        movable(&parts, from, count, to) && ![from, from + count, to].into_iter().any(cuts)
    }

    /// Можно ли перенести `count` столбцов с `from` на место перед `to`.
    pub fn can_move_columns(&self, from: usize, count: usize, to: usize) -> bool {
        let n = self.columns.len();
        let header = (self.header_columns as usize).min(n);
        let layout = self.layout();
        let cuts = |x: usize| layout.places.iter().any(|p| p.c < x && x < p.c_end);
        movable(&[0..header, header..n], from, count, to) && ![from, from + count, to].into_iter().any(cuts)
    }

    /// Перенести `count` строк с `from` на место перед `to`; ответ — куда уехала каждая
    /// строка (`moved[старая] = новая`). Нельзя или некуда — таблица не меняется, ответ `None`.
    pub fn move_rows(&mut self, from: usize, count: usize, to: usize) -> Option<Vec<usize>> {
        if !self.can_move_rows(from, count, to) {
            return None;
        }
        let moved = moves(self.rows.len(), from, count, to);
        self.rows = reorder(std::mem::take(&mut self.rows), &moved);
        self.shift_formula_references(&RefShift::MoveRows { from, count, to });
        Some(moved)
    }

    /// Перенести `count` столбцов с `from` на место перед `to`; ответ — как у `move_rows`.
    pub fn move_columns(&mut self, from: usize, count: usize, to: usize) -> Option<Vec<usize>> {
        if !self.can_move_columns(from, count, to) {
            return None;
        }
        let moved = moves(self.columns.len(), from, count, to);
        let g = self.grid().into_iter().map(|row| reorder(row, &moved)).collect();
        self.columns = reorder(std::mem::take(&mut self.columns), &moved);
        let h = self.heights();
        self.set_grid(g, h);
        self.shift_formula_references(&RefShift::MoveColumns { from, count, to });
        Some(moved)
    }

    /// Можно ли вынести `count` строк (столбцов) с `from`: не все, внутри таблицы, без разреза
    /// объединённой ячейки.
    pub fn can_extract_lines(&self, rows: bool, from: usize, count: usize) -> bool {
        let n = if rows { self.rows.len() } else { self.columns.len() };
        let layout = self.layout();
        let cuts = |x: usize| layout.places.iter().any(|p| if rows { p.r < x && x < p.r_end } else { p.c < x && x < p.c_end });
        count >= 1 && from + count <= n && count < n && !cuts(from) && !cuts(from + count)
    }

    /// Вынести `count` строк с `from` в новую таблицу; ответ — она. Сдвиги ссылок оставшейся
    /// таблицы — `count` раз `DeleteRow { at: from }`. Нельзя — таблица не меняется, `None`.
    pub fn extract_rows(&mut self, from: usize, count: usize) -> Option<TableObject> {
        self.extract_lines(true, from, count)
    }

    /// Вынести `count` столбцов с `from` в новую таблицу; как `extract_rows`, сдвиги — `DeleteColumn`.
    pub fn extract_columns(&mut self, from: usize, count: usize) -> Option<TableObject> {
        self.extract_lines(false, from, count)
    }

    fn extract_lines(&mut self, rows: bool, from: usize, count: usize) -> Option<TableObject> {
        if !self.can_extract_lines(rows, from, count) {
            return None;
        }
        let n = if rows { self.rows.len() } else { self.columns.len() };
        let remove = |t: &mut TableObject, i: usize| if rows { t.delete_row(i) } else { t.delete_column(i) };
        // Новая таблица — та же, без всего остального: с конца, потом с начала.
        let mut piece = self.clone();
        for i in (from + count..n).rev() {
            remove(&mut piece, i);
        }
        for _ in 0..from {
            remove(&mut piece, 0);
        }
        for _ in 0..count {
            remove(self, from);
        }
        Some(piece)
    }

    /// Вставить строки (`rows`) или столбцы таблицы `piece` перед `at`; ответ — сдвиги ссылок
    /// на эту таблицу из других (дорастание поперёк, затем вставка). Место режет объединённую
    /// ячейку или мимо таблицы — таблица не меняется, `None`.
    pub fn insert_lines_from(&mut self, rows: bool, piece: &TableObject, at: usize) -> Option<Vec<RefShift>> {
        let n = if rows { self.rows.len() } else { self.columns.len() };
        let layout = self.layout();
        if at > n || layout.places.iter().any(|p| if rows { p.r < at && at < p.r_end } else { p.c < at && at < p.c_end }) {
            return None;
        }
        let mut shifts = Vec::new();
        let mut p = piece.clone();
        // Цель дорастает до размера куска поперёк вставки, кусок — до размера цели.
        if rows {
            while self.columns.len() < p.columns.len() {
                let i = self.columns.len();
                self.insert_column(i);
                self.columns[i] = p.columns[i];
                shifts.push(RefShift::InsertColumn { at: i });
            }
            while p.columns.len() < self.columns.len() {
                p.insert_column(p.columns.len());
            }
        } else {
            while self.rows.len() < p.rows.len() {
                let i = self.rows.len();
                self.insert_row(i);
                self.rows[i].height = p.rows[i].height;
                shifts.push(RefShift::InsertRow { at: i });
            }
            while p.rows.len() < self.rows.len() {
                p.insert_row(p.rows.len());
            }
        }
        // Кусок сдвигается на место вставки (его формулы едут с ним), в цели — пустые строки под него.
        let count = if rows { p.rows.len() } else { p.columns.len() };
        for _ in 0..at {
            if rows { p.insert_row(0) } else { p.insert_column(0) }
        }
        for _ in 0..count {
            if rows { self.insert_row(at) } else { self.insert_column(at) }
            shifts.push(if rows { RefShift::InsertRow { at } } else { RefShift::InsertColumn { at } });
        }
        let mut g = self.grid();
        let pg = p.grid();
        let mut h = self.heights();
        for i in at..at + count {
            if rows {
                g[i] = pg[i].clone();
                h[i] = p.rows[i].height;
            } else {
                for (r, row) in g.iter_mut().enumerate() {
                    row[i] = pg[r][i].clone();
                }
                self.columns[i] = p.columns[i];
            }
        }
        self.set_grid(g, h);
        Some(shifts)
    }
}

/// Строки `from..from + count` и место `to` — в одной части, и перенос что-то меняет.
fn movable(parts: &[Range<usize>], from: usize, count: usize, to: usize) -> bool {
    let end = from + count;
    count > 0 && !(from..=end).contains(&to) && parts.iter().any(|p| p.start <= from && end <= p.end && p.start <= to && to <= p.end)
}

fn moves(n: usize, from: usize, count: usize, to: usize) -> Vec<usize> {
    (0..n).map(|x| moved_line(x, from, count, to)).collect()
}

/// Элементы `items` на новых местах: `moved[старое] = новое`.
fn reorder<T>(items: Vec<T>, moved: &[usize]) -> Vec<T> {
    let mut out: Vec<Option<T>> = items.iter().map(|_| None).collect();
    for (item, &to) in items.into_iter().zip(moved) {
        out[to] = Some(item);
    }
    out.into_iter().map(|x| x.expect("перестановка заполняет все места")).collect()
}
