//! a:tbl → таблица. Закрытые соседом клетки (hMerge, vMerge) пропускаются:
//! у нас ячейка с объединением просто занимает несколько клеток сетки.
use mk_model::*;

use super::super::xml::El;
use super::fill::{fill_el, fill_from, stroke_from};
use super::text::{text_content, BodyProps, ListStyle, TextCx};
use super::{Importer, Part};

/// Поля и выравнивание ячейки из `a:tcPr` (там свои имена атрибутов).
fn cell_body(tc_pr: Option<&El>) -> BodyProps {
    let mut body = BodyProps::default();
    // Поля ячейки по умолчанию в PowerPoint.
    body.insets = [Some(91_440), Some(45_720), Some(91_440), Some(45_720)];
    let Some(p) = tc_pr else { return body };
    for (i, n) in ["marL", "marT", "marR", "marB"].iter().enumerate() {
        if let Some(v) = p.attr_i64(n) {
            body.insets[i] = Some(v);
        }
    }
    body.anchor = Some(match p.attr("anchor") {
        Some("ctr") => VerticalAlign::Middle,
        Some("b") => VerticalAlign::Bottom,
        _ => VerticalAlign::Top,
    });
    body
}

pub(crate) fn read_table(imp: &mut Importer, part: &Part, default: &ListStyle, tbl: &El) -> TableObject {
    let u = imp.u;
    let columns: Vec<f64> = tbl.child("tblGrid").map(|g| g.children_named("gridCol").map(|c| u.from_emu(c.attr_i64("w").unwrap_or(0))).collect()).unwrap_or_default();
    let flag = |n: &str| u32::from(tbl.child("tblPr").and_then(|p| p.attr_bool(n)).unwrap_or(false));
    let (header_rows, header_columns, footer_rows) = (flag("firstRow"), flag("firstCol"), flag("lastRow"));
    if tbl.child("tblPr").is_some_and(|p| p.child("tableStyleId").is_some()) {
        imp.skip("оформление таблицы по стилю PowerPoint перенесено не полностью");
    }
    let mut border: Option<Stroke> = None;
    let mut rows = Vec::new();
    let mut all_sides = Vec::new();
    for tr in tbl.children_named("tr") {
        let mut cells = Vec::new();
        let mut cell_sides = Vec::new();
        for tc in tr.children_named("tc") {
            if tc.attr_bool("hMerge").unwrap_or(false) || tc.attr_bool("vMerge").unwrap_or(false) {
                continue;
            }
            let tc_pr = tc.child("tcPr");
            let scheme = imp.scheme.clone();
            let cx = TextCx { u, scheme: &scheme, colors: &part.colors, part: &part.path };
            let mut text = match tc.child("txBody") {
                Some(tx) => text_content(tx, default, cell_body(tc_pr), TextRole::Label, None, &cx).0,
                None => TextContent::new(TextRole::Label, ""),
            };
            imp.resolve_bullet_blips(&mut text);
            let fill = tc_pr.and_then(fill_el).and_then(|f| fill_from(f, imp, part, &part.colors)).unwrap_or(Fill::None);
            // Линии по краям: лево, право, верх, низ (внешнее None — края нет в файле).
            let sides: Vec<Option<Option<Stroke>>> = ["lnL", "lnR", "lnT", "lnB"]
                .iter()
                .map(|side| tc_pr.and_then(|p| p.child(side)).map(|el| stroke_from(Some(el), None, u, &part.colors).0))
                .collect();
            if border.is_none() {
                border = sides.iter().flatten().flatten().find(|s| s.width > 0.0).cloned();
            }
            let span = |n: &str| tc.attr_i64(n).unwrap_or(1).max(1) as u32;
            cells.push(TableCell { text, fill, col_span: span("gridSpan"), row_span: span("rowSpan"), ..TableCell::new("") });
            cell_sides.push(sides);
        }
        rows.push(TableRow { height: u.from_emu(tr.attr_i64("h").unwrap_or(0)), cells });
        all_sides.push(cell_sides);
    }
    // Строка тела остаётся всегда, как у Keynote: заголовок и итоги — в пределах тех же, что у окна и агента.
    let header_rows = header_rows.min(mk_model::max_edge_rows(rows.len(), 0));
    let footer_rows = footer_rows.min(mk_model::max_edge_rows(rows.len(), header_rows));
    let mut table = TableObject { columns, rows, border, header_rows, header_columns, footer_rows, ..TableObject::new(Vec::new(), Vec::new()) };
    // Края, которые отличаются от того, что таблица нарисует сама (сетка, разделитель
    // частей), — своя рамка ячейки. Сравнение по первому отрезку края: край высокой
    // ячейки в PPTX один на все её строки.
    let none = Stroke { color: Color::TRANSPARENT, width: 0.0, dash: DashStyle::Solid };
    let layout = table.layout();
    let mut own_borders = Vec::new();
    for p in &layout.places {
        let Some(sides) = all_sides.get(p.r).and_then(|row| row.get(p.index)) else { continue };
        let drawn = [
            table.edge_stroke(&layout, TableEdge::Vertical { col: p.c, row: p.r }),
            table.edge_stroke(&layout, TableEdge::Vertical { col: p.c_end, row: p.r }),
            table.edge_stroke(&layout, TableEdge::Horizontal { row: p.r, col: p.c }),
            table.edge_stroke(&layout, TableEdge::Horizontal { row: p.r_end, col: p.c }),
        ];
        // Нет элемента края — линия по таблице, своей рамки нет.
        let own = |i: usize| -> Option<Stroke> {
            let s = sides[i].as_ref()?.clone().filter(|s| s.width > 0.0);
            let d = drawn[i].clone().filter(|s| s.width > 0.0);
            match s {
                s if s == d => None,
                None => Some(none.clone()),
                Some(s) => Some(s),
            }
        };
        let b = CellBorders { left: own(0), right: own(1), top: own(2), bottom: own(3) };
        own_borders.push((p.r, p.index, (!b.is_empty()).then_some(b)));
    }
    for (r, i, b) in own_borders {
        table.rows[r].cells[i].borders = b;
    }
    table
}
