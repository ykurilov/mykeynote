//! «Заголовок» и «Подпись» объекта → обычные текстовые блоки над и под ним.
//! PowerPoint видит простой текст; наша метка в cNvPr говорит импорту, чей
//! это заголовок, чтобы при открытии он снова стал полем объекта.
use mk_model::*;

use super::super::common::{MK_LABEL_URI, NS_MK};
use super::super::xml::Xml;
use super::shapes::{xfrm, PartCtx};
use super::text::write_text_body;

/// Зазор между объектом и его заголовком или подписью — как в mk-render.
const GAP: f64 = 6.0;

/// Блоки заголовка и подписи объекта `obj` (номер фигуры `owner`), если они есть.
pub(crate) fn write_labels(x: &mut Xml, ctx: &mut PartCtx, obj: &SlideObject, owner: u32) {
    for (kind, text, frame) in label_boxes(ctx.theme, obj) {
        let id = ctx.next_id();
        let name = match kind {
            LabelKind::Title(_) => format!("Заголовок {id}"),
            LabelKind::Caption => format!("Подпись {id}"),
        };
        let mut marker = vec![("xmlns:mk", NS_MK.to_string()), ("of", owner.to_string())];
        match kind {
            LabelKind::Title(p) => {
                marker.push(("kind", "title".into()));
                marker.push(("position", if p == TitlePosition::Bottom { "bottom" } else { "top" }.into()));
            }
            LabelKind::Caption => marker.push(("kind", "caption".into())),
        }
        let u = ctx.u;
        x.el("p:sp", &[], |x| {
            x.el("p:nvSpPr", &[], |x| {
                x.el("p:cNvPr", &[("id", id.to_string()), ("name", name)], |x| {
                    x.el("a:extLst", &[], |x| {
                        x.el("a:ext", &[("uri", MK_LABEL_URI.into())], |x| x.empty("mk:label", &marker));
                    });
                });
                x.empty("p:cNvSpPr", &[("txBox", "1".into())]);
                x.empty("p:nvPr", &[]);
            });
            x.el("p:spPr", &[], |x| {
                xfrm(x, "a:xfrm", u, &frame);
                x.el("a:prstGeom", &[("prst", "rect".into())], |x| x.empty("a:avLst", &[]));
                x.empty("a:noFill", &[]);
            });
            write_text_body(x, "p:txBody", ctx.theme, u, &text, obj.opacity, None, ctx);
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum LabelKind {
    Title(TitlePosition),
    Caption,
}

/// Где лежат блоки: заголовок сверху прижат к объекту низом, нижний заголовок
/// и подпись — под объектом друг за другом, как рисует mk-render.
fn label_boxes(theme: &Theme, obj: &SlideObject) -> Vec<(LabelKind, TextContent, Frame)> {
    let f = obj.frame;
    let mut out = Vec::new();
    let mut below = f.y + f.height + GAP;
    if let Some(t) = &obj.title {
        let h = estimated_height(theme, &t.text);
        let mut text = t.text.clone();
        let y = match t.position {
            TitlePosition::Top => {
                // Высота оценочная: текст прижат к низу блока, чтобы не наехать на объект.
                text.vertical_align = VerticalAlign::Bottom;
                f.y - GAP - h
            }
            TitlePosition::Bottom => {
                let y = below;
                below += h + GAP;
                y
            }
        };
        out.push((LabelKind::Title(t.position), text, Frame::new(f.x, y, f.width, h)));
    }
    if let Some(c) = obj.visible_caption() {
        let h = estimated_height(theme, c);
        out.push((LabelKind::Caption, c.clone(), Frame::new(f.x, below, f.width, h)));
    }
    out
}

/// Высота текста без переноса строк: по строке на абзац — одинарная строка самого крупного куска
/// (по шрифту, как в вёрстке) × интервал.
fn estimated_height(theme: &Theme, c: &TextContent) -> f64 {
    let cascade = TextStyleCascade::new(theme, c);
    let lines: f64 = c
        .body
        .paragraphs
        .iter()
        .map(|p| {
            let ps = cascade.paragraph_of(p);
            let largest = p.runs.iter().map(|r| cascade.text_run_in(&p.style, r)).filter(|s| s.font_size > 0.0).max_by(|a, b| a.font_size.total_cmp(&b.font_size));
            let style = largest.unwrap_or_else(|| cascade.text_run_in(&p.style, &TextRun::default()));
            mk_render::style_natural_line_height(&style, super::export_fonts()) * ps.line_spacing.max(1.0) + ps.space_before + ps.space_after
        })
        .sum();
    lines + c.insets.top + c.insets.bottom
}
