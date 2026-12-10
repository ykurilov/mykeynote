//! Таблица → a:tbl. Объединённые ячейки: в PowerPoint у каждой клетки сетки
//! свой a:tc, закрытые клетки помечаются hMerge/vMerge.
use mk_model::*;

use super::super::xml::Xml;
use super::shapes::{fill_xml, solid_fill, PartCtx};
use super::text::{anchor_name, write_paragraphs};

/// Клетка сетки: начало ячейки (строка, номер в `cells`) или закрытая соседом.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum GridCell {
    Anchor { cell: usize, col_span: usize, row_span: usize },
    Covered { h: bool, v: bool },
    /// В строке не хватило ячеек.
    Missing,
}

/// Разложить строки таблицы по сетке (так же, как mk-render).
pub(crate) fn table_grid(t: &TableObject) -> Vec<Vec<GridCell>> {
    let cols = t.columns.len();
    let rows = t.rows.len();
    let mut grid = vec![vec![GridCell::Missing; cols]; rows];
    for (r, row) in t.rows.iter().enumerate() {
        let mut c = 0;
        for (i, cell) in row.cells.iter().enumerate() {
            while c < cols && grid[r][c] != GridCell::Missing {
                c += 1;
            }
            if c >= cols {
                break;
            }
            let c_end = (c + cell.col_span.max(1) as usize).min(cols);
            let r_end = (r + cell.row_span.max(1) as usize).min(rows);
            for (rr, grid_row) in grid.iter_mut().enumerate().take(r_end).skip(r) {
                for (cc, slot) in grid_row.iter_mut().enumerate().take(c_end).skip(c) {
                    *slot = if rr == r && cc == c {
                        GridCell::Anchor { cell: i, col_span: c_end - c, row_span: r_end - r }
                    } else {
                        GridCell::Covered { h: cc > c, v: rr > r }
                    };
                }
            }
            c = c_end;
        }
    }
    grid
}

pub(crate) fn write_table(x: &mut Xml, ctx: &mut PartCtx, id: &ObjectId, t: &TableObject, opacity: f64) {
    let u = ctx.u;
    let grid = table_grid(t);
    let layout = t.layout();
    let values = t.values_in(id, &ctx.doc.presentation);
    let mut attrs = Vec::new();
    for (on, name) in [(t.header_rows > 0, "firstRow"), (t.header_columns > 0, "firstCol"), (t.footer_rows > 0, "lastRow"), (t.alternating_rows.is_some(), "bandRow")] {
        if on {
            attrs.push((name, "1".to_string()));
        }
    }
    x.el("a:tbl", &[], |x| {
        x.empty("a:tblPr", &attrs);
        x.el("a:tblGrid", &[], |x| {
            for w in &t.columns {
                x.empty("a:gridCol", &[("w", u.to_emu(w.max(0.0)).to_string())]);
            }
        });
        for (r, row) in t.rows.iter().enumerate() {
            x.el("a:tr", &[("h", u.to_emu(row.height.max(0.0)).to_string())], |x| {
                for slot in &grid[r] {
                    match slot {
                        GridCell::Anchor { cell, col_span, row_span } => {
                            let cell = &row.cells[*cell];
                            let mut attrs = Vec::new();
                            if *col_span > 1 {
                                attrs.push(("gridSpan", col_span.to_string()));
                            }
                            if *row_span > 1 {
                                attrs.push(("rowSpan", row_span.to_string()));
                            }
                            let col = slot_col(&grid[r], slot);
                            // Как рисует mk-render: значение по формату, жирные заголовки,
                            // цвета оформления и правил; флажок и звёзды — знаками.
                            let mut content = t.effective_text(&values, r, col, cell);
                            match t.cell_display(&values, r, col, cell) {
                                CellValue::Checkbox(on) => set_text(&mut content, if on { "☑" } else { "☐" }),
                                CellValue::Stars(n) => set_text(&mut content, &"★".repeat(n as usize)),
                                CellValue::Error(_) => set_text(&mut content, "⚠"),
                                CellValue::Text(_) => {}
                            }
                            let fill = t.effective_fill(&values, r, col, cell);
                            let (w, h) = (t.columns.iter().skip(col).take(*col_span).sum::<f64>(), row.height);
                            let sides = cell_sides(t, &layout, r, col, *row_span, *col_span);
                            x.el("a:tc", &attrs, |x| {
                                x.el("a:txBody", &[], |x| {
                                    x.empty("a:bodyPr", &[]);
                                    x.empty("a:lstStyle", &[]);
                                    write_paragraphs(x, ctx.theme, u, &content, opacity, None, ctx);
                                });
                                cell_props(x, ctx, &content, &fill, &sides, opacity, w, h);
                            });
                        }
                        GridCell::Covered { h, v } => {
                            let mut attrs = Vec::new();
                            if *h {
                                attrs.push(("hMerge", "1".to_string()));
                            }
                            if *v {
                                attrs.push(("vMerge", "1".to_string()));
                            }
                            let sides = cell_sides(t, &layout, r, slot_col(&grid[r], slot), 1, 1);
                            x.el("a:tc", &attrs, |x| empty_cell(x, ctx, &sides, opacity));
                        }
                        GridCell::Missing => {
                            let sides = cell_sides(t, &layout, r, slot_col(&grid[r], slot), 1, 1);
                            x.el("a:tc", &[], |x| empty_cell(x, ctx, &sides, opacity))
                        }
                    }
                }
            });
        }
    });
}

fn slot_col(row: &[GridCell], slot: &GridCell) -> usize {
    row.iter().position(|s| std::ptr::eq(s, slot)).unwrap_or(0)
}

/// Линии по краям клетки (лево, право, верх, низ) — те же, что рисует mk-render.
fn cell_sides(t: &TableObject, layout: &TableLayout, r: usize, c: usize, row_span: usize, col_span: usize) -> [Option<Stroke>; 4] {
    [
        t.edge_stroke(layout, TableEdge::Vertical { col: c, row: r }),
        t.edge_stroke(layout, TableEdge::Vertical { col: c + col_span, row: r }),
        t.edge_stroke(layout, TableEdge::Horizontal { row: r, col: c }),
        t.edge_stroke(layout, TableEdge::Horizontal { row: r + row_span, col: c }),
    ]
}

fn set_text(content: &mut TextContent, text: &str) {
    if let Some(run) = content.body.paragraphs.first_mut().and_then(|p| p.runs.first_mut()) {
        run.text = text.to_string();
    }
}

fn empty_cell(x: &mut Xml, ctx: &mut PartCtx, sides: &[Option<Stroke>; 4], opacity: f64) {
    x.el("a:txBody", &[], |x| {
        x.empty("a:bodyPr", &[]);
        x.empty("a:lstStyle", &[]);
        x.el("a:p", &[], |x| x.empty("a:endParaRPr", &[("lang", "ru-RU".into())]));
    });
    let c = TextContent::default();
    cell_props(x, ctx, &c, &Fill::None, sides, opacity, 0.0, 0.0);
}

#[allow(clippy::too_many_arguments)]
fn cell_props(x: &mut Xml, ctx: &mut PartCtx, c: &TextContent, fill: &Fill, sides: &[Option<Stroke>; 4], opacity: f64, w: f64, h: f64) {
    let u = ctx.u;
    let attrs = vec![
        ("marL", u.to_emu(c.insets.left).to_string()),
        ("marR", u.to_emu(c.insets.right).to_string()),
        ("marT", u.to_emu(c.insets.top).to_string()),
        ("marB", u.to_emu(c.insets.bottom).to_string()),
        ("anchor", anchor_name(c.vertical_align).to_string()),
    ];
    x.el("a:tcPr", &attrs, |x| {
        for (side, border) in ["a:lnL", "a:lnR", "a:lnT", "a:lnB"].into_iter().zip(sides) {
            match border {
                Some(s) if s.width > 0.0 => x.el(side, &super::shapes::ln_attrs(u, s), |x| {
                    solid_fill(x, s.color, opacity);
                    if let Some(d) = super::super::common::dash_name(s.dash) {
                        x.empty("a:prstDash", &[("val", d.into())]);
                    }
                }),
                _ => x.el(side, &[("w", "0".into())], |x| x.empty("a:noFill", &[])),
            }
        }
        fill_xml(x, ctx, fill, opacity, w, h);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_marks_merged_cells() {
        let mut a = TableCell::new("a");
        a.col_span = 2;
        let mut b = TableCell::new("b");
        b.row_span = 2;
        let t = TableObject {
            columns: vec![1.0, 1.0, 1.0],
            rows: vec![
                TableRow { height: 1.0, cells: vec![a, TableCell::new("c")] },
                TableRow { height: 1.0, cells: vec![b, TableCell::new("d"), TableCell::new("e")] },
                TableRow { height: 1.0, cells: vec![TableCell::new("f"), TableCell::new("g")] },
            ],
            border: None,
            header_rows: 0,
            ..TableObject::new(Vec::new(), Vec::new())
        };
        let g = table_grid(&t);
        assert_eq!(g[0][0], GridCell::Anchor { cell: 0, col_span: 2, row_span: 1 });
        assert_eq!(g[0][1], GridCell::Covered { h: true, v: false });
        assert_eq!(g[1][0], GridCell::Anchor { cell: 0, col_span: 1, row_span: 2 });
        assert_eq!(g[2][0], GridCell::Covered { h: false, v: true });
        assert_eq!(g[2][1], GridCell::Anchor { cell: 0, col_span: 1, row_span: 1 });
        assert_eq!(g[2][2], GridCell::Anchor { cell: 1, col_span: 1, row_span: 1 });
    }
}
