//! Функции, которым нужна сама ссылка, а не значения ячеек: ОБЛАСТИ, ПЕРЕСЕЧ.ДИАПАЗОН,
//! СЛИЯНИЕ.ДИАПАЗОНОВ и ИМЯССЫЛКИ. Курсор разбора — сразу после «(».
use super::*;

/// Ссылка: таблица и два угла (строка, столбец).
type Area = (usize, (usize, usize), (usize, usize));

impl Parser<'_, '_, '_> {
    /// `None` — это другая функция.
    pub(super) fn by_reference(&mut self, name: &str) -> Option<Res<Arg>> {
        Some(match name {
            "AREAS" | "ОБЛАСТИ" => self.areas(),
            "INTERSECT.RANGES" | "ПЕРЕСЕЧ.ДИАПАЗОН" => self.intersect(),
            "UNION.RANGES" | "СЛИЯНИЕ.ДИАПАЗОНОВ" => self.union(),
            "REFERENCE.NAME" | "ИМЯССЫЛКИ" => self.reference_name(),
            _ => return None,
        })
    }

    fn close(&mut self) -> Res<()> {
        (self.peek() == Some(&Tok::Close)).then_some(()).ok_or(ERR)?;
        self.at += 1;
        Ok(())
    }

    /// Ссылки через «;» до «)»; хотя бы одна.
    fn areas_list(&mut self) -> Res<Vec<Area>> {
        let mut out = vec![self.reference().ok_or(BROKEN_REF)?];
        while self.peek() == Some(&Tok::Sep) {
            self.at += 1;
            out.push(self.reference().ok_or(BROKEN_REF)?);
        }
        Ok(out)
    }

    /// ОБЛАСТИ(диапазон) — 1; ОБЛАСТИ((д1; д2; …)) — сколько диапазонов в скобках.
    fn areas(&mut self) -> Res<Arg> {
        let count = if self.peek() == Some(&Tok::Open) {
            self.at += 1;
            let list = self.areas_list()?;
            self.close()?;
            list.len()
        } else {
            self.reference().ok_or(BROKEN_REF)?;
            1
        };
        self.close()?;
        Ok(Arg::One(Val::Number(count as f64)))
    }

    /// ПЕРЕСЕЧ.ДИАПАЗОН(д1; д2; …) — ячейки, общие для всех диапазонов одной таблицы.
    fn intersect(&mut self) -> Res<Arg> {
        let list = self.areas_list()?;
        self.close()?;
        let (t, mut from, mut to) = list[0];
        for &(t2, f2, to2) in &list[1..] {
            if t2 != t {
                return Err(BROKEN_REF);
            }
            from = (from.0.max(f2.0), from.1.max(f2.1));
            to = (to.0.min(to2.0), to.1.min(to2.1));
            if from.0 > to.0 || from.1 > to.1 {
                return Err(BROKEN_REF);
            }
        }
        self.range(t, from, to)
    }

    /// СЛИЯНИЕ.ДИАПАЗОНОВ(сверху; д1; …) — ячейки всех диапазонов без промежутков: слева
    /// (по строкам) или сверху (по столбцам). Ровная таблица — она, иначе одна строка.
    fn union(&mut self) -> Res<Arg> {
        let top = self.nested(Self::expr)?.truthy()?;
        (self.peek() == Some(&Tok::Sep)).then_some(()).ok_or(ARGUMENTS)?;
        self.at += 1;
        let list = self.areas_list()?;
        self.close()?;
        let t = list[0].0;
        if list.iter().any(|a| a.0 != t) {
            return Err(BROKEN_REF);
        }
        let mut cells: Vec<(usize, usize)> = list.iter().flat_map(|&(_, f, to)| (f.0..=to.0).flat_map(move |r| (f.1..=to.1).map(move |c| (r, c)))).collect();
        // Слева — строки по порядку, сверху — столбцы.
        if top {
            cells.sort_by_key(|&(r, c)| (c, r));
        } else {
            cells.sort();
        }
        cells.dedup();
        let line = |&(r, c): &(usize, usize)| if top { c } else { r };
        let mut lines: Vec<Vec<(usize, usize)>> = Vec::new();
        for cell in cells {
            match lines.last_mut() {
                Some(l) if line(&l[0]) == line(&cell) => l.push(cell),
                _ => lines.push(vec![cell]),
            }
        }
        let value = |p: &mut Self, (r, c): (usize, usize)| p.eval.cell((t, r, c)).map(|v| if v == Val::Empty { Val::Number(0.0) } else { v });
        let even = lines.iter().all(|l| l.len() == lines[0].len());
        let mut out = Vec::new();
        if even && top {
            // Столбцы одной длины — таблица: строка i из i-х ячеек столбцов.
            for i in 0..lines[0].len() {
                for l in &lines {
                    out.push(value(self, l[i])?);
                }
            }
            return Ok(Arg::Range(out, lines.len()));
        }
        for cell in lines.iter().flatten() {
            out.push(value(self, *cell)?);
        }
        Ok(Arg::Range(out, if even { lines[0].len() } else { lines.iter().map(Vec::len).sum() }))
    }

    /// ИМЯССЫЛКИ([ссылка]; [подробность 0…2]; [вид: 0 заголовки, 1 A1]) — ссылка текстом.
    fn reference_name(&mut self) -> Res<Arg> {
        let area = match self.peek() {
            Some(Tok::Ref(..)) => self.reference().ok_or(BROKEN_REF)?,
            Some(Tok::Close) => (self.table, self.here, self.here),
            _ => return Err(ERR),
        };
        let mut opts = Vec::new();
        while self.peek() == Some(&Tok::Sep) {
            self.at += 1;
            opts.push(self.nested(Self::expr)?.number()?.trunc());
        }
        self.close()?;
        if opts.len() > 2 {
            return Err(ARGUMENTS);
        }
        let detail = opts.first().copied().unwrap_or(0.0);
        let headers = opts.get(1).copied().unwrap_or(0.0);
        if !(0.0..=2.0).contains(&detail) || !(0.0..=1.0).contains(&headers) {
            return Err(BAD_VALUE);
        }
        let (t, from, to) = area;
        // В ячейке заголовка — всегда вид A1.
        let (head_rows, head_cols) = self.eval.heads.get(self.table).copied().unwrap_or((0, 0));
        let in_header = self.table == t && (self.here.0 < head_rows || self.here.1 < head_cols);
        let by_headers = headers == 0.0 && !in_header;
        let cell = |p: &mut Self, (r, c): (usize, usize)| -> Res<String> { if by_headers { p.header_name(t, r, c) } else { Ok(a1(r, c)) } };
        let mut text = cell(self, from)?;
        if to != from {
            text = format!("{text}:{}", cell(self, to)?);
        }
        if detail >= 1.0 {
            let table = self.eval.names.get(t).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| "Таблица 1".into());
            text = format!("{table}::{text}");
        }
        if detail >= 2.0 {
            text = format!("{}::{text}", self.eval.place);
        }
        Ok(Arg::One(Val::Text(text)))
    }

    /// Имя ячейки по заголовкам: заголовок столбца и заголовок строки; где заголовка
    /// нет — буквы столбца или номер строки.
    fn header_name(&mut self, t: usize, r: usize, c: usize) -> Res<String> {
        let (head_rows, head_cols) = self.eval.heads.get(t).copied().unwrap_or((0, 0));
        let column = if head_rows > 0 && r >= head_rows { self.eval.cell((t, 0, c))?.text() } else { String::new() };
        let row = if head_cols > 0 && c >= head_cols { self.eval.cell((t, r, 0))?.text() } else { String::new() };
        Ok(match (column.is_empty(), row.is_empty()) {
            (true, true) => a1(r, c),
            (false, true) => column,
            (true, false) => row,
            (false, false) => format!("{column} {row}"),
        })
    }
}

/// «B3» по строке и столбцу от нуля.
fn a1(r: usize, c: usize) -> String {
    let mut letters = String::new();
    let mut k = c + 1;
    while k > 0 {
        letters.insert(0, (b'A' + ((k - 1) % 26) as u8) as char);
        k = (k - 1) / 26;
    }
    format!("{letters}{}", r + 1)
}
