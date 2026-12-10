//! Текст: наследование стилей (txStyles мастера → заполнители мастера и
//! макета → lstStyle → pPr/rPr) и сборка `TextContent` с явными значениями.
use mk_model::*;

use super::super::common::MK_BULLET_URI;
use super::super::units::Units;
use super::super::xml::El;
use super::super::export::{PPTX_SUBSCRIPT, PPTX_SUPERSCRIPT};
use super::color::{first_color, ColorCx, Scheme};
use super::fill::{shadow_from, stroke_from};

/// Межстрочный или отступ абзаца: в долях строки или в пунктах.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Spacing {
    Pct(f64),
    Pts(f64),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RunProps {
    pub size: Option<f64>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    pub spacing: Option<f64>,
    pub color: Option<Color>,
    pub font: Option<String>,
    /// Насыщенность из имени начертания («Inter Medium»).
    pub weight: Option<u16>,
    /// Смещение базовой линии в долях кегля.
    pub baseline: Option<f64>,
    pub caps: Option<Capitalization>,
    pub outline: Option<TextOutline>,
    pub shadow: Option<TextShadow>,
    pub highlight: Option<Color>,
}

impl RunProps {
    pub fn over(&self, o: &RunProps) -> RunProps {
        RunProps {
            size: o.size.or(self.size),
            bold: o.bold.or(self.bold),
            italic: o.italic.or(self.italic),
            underline: o.underline.or(self.underline),
            strike: o.strike.or(self.strike),
            spacing: o.spacing.or(self.spacing),
            color: o.color.or(self.color),
            font: o.font.clone().or_else(|| self.font.clone()),
            weight: o.weight.or(self.weight),
            baseline: o.baseline.or(self.baseline),
            caps: o.caps.or(self.caps),
            outline: o.outline.clone().or_else(|| self.outline.clone()),
            shadow: o.shadow.clone().or_else(|| self.shadow.clone()),
            highlight: o.highlight.or(self.highlight),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ParaProps {
    pub align: Option<TextAlign>,
    pub line: Option<Spacing>,
    pub before: Option<Spacing>,
    pub after: Option<Spacing>,
    pub bullet: Option<Bullet>,
    pub bullet_color: Option<Color>,
    /// Размер маркера к кеглю (`buSzPct`) и наше смещение вверх (расширение MK_BULLET_URI).
    pub bullet_size: Option<f64>,
    pub bullet_shift: Option<f64>,
    /// Имя стиля списка (расширение MK_BULLET_URI).
    pub list_style: Option<String>,
    /// Шаг уровня абзаца первого уровня из нашего pptx (расширение MK_BULLET_URI):
    /// по полям PowerPoint его не восстановить.
    pub level_step: Option<f64>,
    /// Пункты слайда.
    pub mar_l: Option<f64>,
    pub indent: Option<f64>,
    pub mar_r: Option<f64>,
    pub run: RunProps,
}

impl ParaProps {
    pub fn over(&self, o: &ParaProps) -> ParaProps {
        ParaProps {
            align: o.align.or(self.align),
            line: o.line.or(self.line),
            before: o.before.or(self.before),
            after: o.after.or(self.after),
            bullet: o.bullet.clone().or_else(|| self.bullet.clone()),
            bullet_color: o.bullet_color.or(self.bullet_color),
            bullet_size: o.bullet_size.or(self.bullet_size),
            bullet_shift: o.bullet_shift.or(self.bullet_shift),
            list_style: o.list_style.clone().or_else(|| self.list_style.clone()),
            level_step: o.level_step.or(self.level_step),
            mar_l: o.mar_l.or(self.mar_l),
            indent: o.indent.or(self.indent),
            mar_r: o.mar_r.or(self.mar_r),
            run: self.run.over(&o.run),
        }
    }
}

/// Стили девяти уровней списка.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ListStyle(pub Vec<ParaProps>);

impl Default for ListStyle {
    fn default() -> Self {
        Self(vec![ParaProps::default(); 9])
    }
}

impl ListStyle {
    pub fn over(&self, o: &ListStyle) -> ListStyle {
        ListStyle(self.0.iter().zip(&o.0).map(|(a, b)| a.over(b)).collect())
    }

    pub fn level(&self, lvl: u8) -> &ParaProps {
        &self.0[(lvl as usize).min(8)]
    }
}

/// Что нужно для разбора стилей текста в части.
pub(crate) struct TextCx<'a> {
    pub u: Units,
    pub scheme: &'a Scheme,
    pub colors: &'a ColorCx,
    /// Часть пакета, чьи связи у этого текста (`a:buBlip`).
    pub part: &'a str,
}

fn align(v: &str) -> Option<TextAlign> {
    Some(match v {
        "l" => TextAlign::Left,
        "ctr" => TextAlign::Center,
        "r" => TextAlign::Right,
        "just" | "justLow" | "dist" | "thaiDist" => TextAlign::Justify,
        _ => return None,
    })
}

fn spacing(el: Option<&El>, cx: &TextCx) -> Option<Spacing> {
    let el = el?;
    if let Some(p) = el.child("spcPct") {
        return Some(Spacing::Pct(p.attr_f64("val")? / 100_000.0));
    }
    el.child("spcPts").and_then(|p| p.attr_i64("val")).map(|v| Spacing::Pts(cx.u.from_centipoints(v)))
}

/// Имя начертания в конце названия шрифта: («Inter Medium» → «Inter», 500).
fn split_weight(face: String) -> (String, Option<u16>) {
    for (weight, name) in super::super::export::WEIGHT_NAMES {
        if let Some(family) = face.strip_suffix(&format!(" {name}")) {
            if !family.is_empty() {
                return (family.to_string(), Some(weight));
            }
        }
    }
    (face, None)
}

pub(crate) fn parse_rpr(el: &El, cx: &TextCx) -> RunProps {
    let face = el.child("latin").and_then(|l| l.attr("typeface")).and_then(|f| cx.scheme.font(f));
    let (font, weight) = match face {
        Some(f) => {
            let (family, weight) = split_weight(f);
            (Some(family), weight)
        }
        None => (None, None),
    };
    RunProps {
        weight,
        baseline: el.attr_f64("baseline").map(|v| v / 100_000.0),
        caps: el.attr("cap").and_then(|c| match c {
            "all" => Some(Capitalization::AllCaps),
            "small" => Some(Capitalization::SmallCaps),
            "none" => Some(Capitalization::None),
            _ => None,
        }),
        font,
        size: el.attr_i64("sz").map(|v| cx.u.from_centipoints(v)),
        bold: el.attr_bool("b"),
        italic: el.attr_bool("i"),
        underline: el.attr("u").map(|v| v != "none"),
        strike: el.attr("strike").map(|v| v != "noStrike"),
        spacing: el.attr_i64("spc").map(|v| cx.u.from_centipoints(v)),
        color: el.child("solidFill").and_then(|f| first_color(f, cx.colors)),
        outline: el.child("ln").and_then(|ln| stroke_from(Some(ln), None, cx.u, cx.colors).0).map(|st| TextOutline { on: true, color: st.color, width: st.width, dash: st.dash }),
        shadow: shadow_from(el.child("effectLst"), cx.u, cx.colors).map(|sh| TextShadow { on: true, color: sh.color, offset_x: sh.offset_x, offset_y: sh.offset_y, blur: sh.blur }),
        highlight: el.child("highlight").and_then(|h| first_color(h, cx.colors)),
    }
}

/// `baseline` в долях кегля → надстрочный или подстрочный (числа кнопок PowerPoint) и остаток сдвига.
fn split_script(b: f64) -> (TextScript, f64) {
    let sup = PPTX_SUPERSCRIPT as f64 / 100_000.0;
    let sub = PPTX_SUBSCRIPT as f64 / 100_000.0;
    if (b - sup).abs() < 1e-6 {
        (TextScript::Superscript, 0.0)
    } else if (b - sub).abs() < 1e-6 {
        (TextScript::Subscript, 0.0)
    } else {
        (TextScript::None, b)
    }
}

/// Своя картинка пункта, пока медиатека не нашла её по связи части: `MediaId("rel:<часть>#<rId>")`.
pub(crate) const BULLET_BLIP_REL: &str = "rel:";

/// `a:pPr` или `a:lvlNpPr`.
pub(crate) fn parse_ppr(el: &El, cx: &TextCx) -> ParaProps {
    let mk_bullet = el
        .child("extLst")
        .and_then(|l| l.children_named("ext").find(|e| e.attr("uri") == Some(MK_BULLET_URI)))
        .and_then(|e| e.child("bullet"));
    let mk_flag = |name: &str| mk_bullet.and_then(|b| b.attr(name)) == Some("1");
    // Картинка галереи, выгруженная знаком или картинкой: имя в нашем расширении.
    let gallery = mk_bullet.and_then(|m| m.attr("picture")).and_then(BulletPicture::from_name);
    let bullet = if el.child("buNone").is_some() {
        Some(Bullet::None)
    } else if let (Some(picture), true) = (gallery.clone(), el.child("buChar").is_some() || el.child("buBlip").is_some()) {
        Some(Bullet::Image { picture })
    } else if el.child("buNone").is_some() {
        Some(Bullet::None)
    } else if let Some(c) = el.child("buChar") {
        Some(Bullet::Char { char: c.attr("char").unwrap_or("•").to_string() })
    } else if let Some(n) = el.child("buAutoNum") {
        Some(Bullet::Numbered {
            start: n.attr_i64("startAt").unwrap_or(1).clamp(1, 32_767) as u32,
            format: super::super::common::autonum_format(n.attr("type").unwrap_or("arabicPeriod")),
            tiered: mk_flag("tiered"),
            // Чужой pptx: Keynote 14.5 показывает у такого списка «Начать с:» (kn-l2-num-panel);
            // наш — как записан.
            restart: mk_bullet.map_or(true, |b| b.attr("restart") == Some("1")),
        })
    } else if let Some(b) = el.child("buBlip") {
        // Свою картинку медиатека находит по связи части (Importer::resolve_bullet_blips).
        let picture = match b.child("blip").and_then(|bl| bl.attr("r:embed")) {
            Some(rid) => BulletPicture::Custom { media: MediaId(format!("{BULLET_BLIP_REL}{}#{rid}", cx.part)) },
            None => BulletPicture::Square,
        };
        Some(Bullet::Image { picture })
    } else {
        None
    };
    let picture_bullet = matches!(bullet, Some(Bullet::Image { .. }));
    ParaProps {
        align: el.attr("algn").and_then(align),
        line: spacing(el.child("lnSpc"), cx),
        before: spacing(el.child("spcBef"), cx),
        after: spacing(el.child("spcAft"), cx),
        bullet,
        bullet_color: el.child("buClr").and_then(|c| first_color(c, cx.colors)),
        // У PowerPoint картинка пункта — доля кегля, у Keynote — доля высоты строки шрифта.
        bullet_size: el.child("buSzPct").and_then(|b| b.attr_i64("val")).map(|v| v as f64 / 100_000.0 / if picture_bullet { BULLET_PICTURE_EM } else { 1.0 }),
        bullet_shift: mk_bullet
            .and_then(|b| b.attr("shift"))
            .and_then(|v| v.parse().ok()),
        list_style: mk_bullet.and_then(|b| b.attr("style")).map(str::to_string),
        level_step: mk_bullet.and_then(|b| b.attr("step")).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v >= 0.0),
        mar_l: el.attr_i64("marL").map(|v| cx.u.from_emu(v)),
        indent: el.attr_i64("indent").map(|v| cx.u.from_emu(v)),
        mar_r: el.attr_i64("marR").map(|v| cx.u.from_emu(v)),
        run: el.child("defRPr").map(|r| parse_rpr(r, cx)).unwrap_or_default(),
    }
}

/// `a:lstStyle`, `p:titleStyle`, `p:defaultTextStyle`...
pub(crate) fn parse_list(el: Option<&El>, cx: &TextCx) -> ListStyle {
    let mut out = ListStyle::default();
    let Some(el) = el else { return out };
    let def = el.child("defPPr").map(|d| parse_ppr(d, cx)).unwrap_or_default();
    for (i, slot) in out.0.iter_mut().enumerate() {
        let lvl = el.child(&format!("lvl{}pPr", i + 1)).map(|d| parse_ppr(d, cx)).unwrap_or_default();
        *slot = def.over(&lvl);
    }
    out
}

/// Свойства `a:bodyPr`, накопленные по цепочке наследования.
#[derive(Clone, Debug, Default)]
pub(crate) struct BodyProps {
    pub insets: [Option<i64>; 4],
    pub anchor: Option<VerticalAlign>,
    pub autofit: Option<AutoFit>,
    pub columns: Option<u32>,
    pub column_gap: Option<i64>,
    pub warp: bool,
    /// `wrap="none"`: строки не переносятся.
    pub wrap_none: Option<bool>,
}

impl BodyProps {
    pub fn apply(&mut self, el: &El) {
        for (i, n) in ["lIns", "tIns", "rIns", "bIns"].iter().enumerate() {
            if let Some(v) = el.attr_i64(n) {
                self.insets[i] = Some(v);
            }
        }
        if let Some(a) = el.attr("anchor") {
            self.anchor = Some(match a {
                "ctr" => VerticalAlign::Middle,
                "b" => VerticalAlign::Bottom,
                _ => VerticalAlign::Top,
            });
        }
        if let Some(w) = el.attr("wrap") {
            self.wrap_none = Some(w == "none");
        }
        if let Some(n) = el.attr_i64("numCol") {
            self.columns = Some(n.clamp(1, 16) as u32);
        }
        if let Some(g) = el.attr_i64("spcCol") {
            self.column_gap = Some(g);
        }
        if el.child("normAutofit").is_some() {
            self.autofit = Some(AutoFit::ShrinkText);
        } else if el.child("spAutoFit").is_some() {
            self.autofit = Some(AutoFit::GrowHeight);
        } else if el.child("noAutofit").is_some() {
            self.autofit = Some(AutoFit::None);
        }
        if el.child("prstTxWarp").is_some_and(|w| w.attr("prst") != Some("textNoShape")) {
            self.warp = true;
        }
    }
}

/// Значения по умолчанию, если цепочка ничего не задала.
const DEFAULT_SIZE_CPT: i64 = 1800;

/// Собрать текст фигуры. `base` — стили уровней из мастера и макета,
/// `body` — bodyPr по цепочке, `font_color` — цвет из p:style fontRef.
pub(crate) fn text_content(tx: &El, base: &ListStyle, mut body: BodyProps, role: TextRole, font_color: Option<Color>, cx: &TextCx) -> (TextContent, bool) {
    if let Some(bp) = tx.child("bodyPr") {
        body.apply(bp);
    }
    let list = base.over(&parse_list(tx.child("lstStyle"), cx));
    let mut content = TextContent { role, ..Default::default() };
    let ins = |i: usize, d: i64| cx.u.from_emu(body.insets[i].unwrap_or(d));
    content.insets = Insets { left: ins(0, 91_440), top: ins(1, 45_720), right: ins(2, 91_440), bottom: ins(3, 45_720) };
    content.vertical_align = body.anchor.unwrap_or(VerticalAlign::Top);
    content.autofit = body.autofit.unwrap_or(AutoFit::None);
    content.columns = body.columns.unwrap_or(1);
    // Текстовый блок без переноса строк Keynote сужает по тексту и дальше растит по ширине.
    if role == TextRole::TextBox && body.wrap_none == Some(true) {
        content.auto_width = Some(true);
    }
    if let Some(gap) = body.column_gap {
        content.column_gap = cx.u.from_emu(gap);
    }

    let default_font = cx.scheme.minor_font.clone().unwrap_or_else(|| FALLBACK_FONT_FAMILY.to_string());
    let resolve_run = |p: &RunProps| CharStyle {
        font_family: Some(p.font.clone().unwrap_or_else(|| default_font.clone())),
        font_size: Some(p.size.unwrap_or_else(|| cx.u.from_centipoints(DEFAULT_SIZE_CPT))),
        bold: Some(p.bold.unwrap_or(false)),
        italic: Some(p.italic.unwrap_or(false)),
        underline: Some(p.underline.unwrap_or(false)),
        strikethrough: Some(p.strike.unwrap_or(false)),
        color: Some(p.color.or(font_color).unwrap_or_else(|| cx.colors.text())),
        letter_spacing: Some(p.spacing.unwrap_or(0.0)),
        font_weight: p.weight,
        baseline_shift: p.baseline.map(|b| split_script(b).1).filter(|b| *b != 0.0).map(|b| b * p.size.unwrap_or_else(|| cx.u.from_centipoints(DEFAULT_SIZE_CPT))),
        capitalization: p.caps.filter(|c| *c != Capitalization::None),
        script: p.baseline.map(|b| split_script(b).0).filter(|s| *s != TextScript::None),
        ligatures: None,
        outline: p.outline.clone(),
        text_shadow: p.shadow.clone(),
        highlight: p.highlight,
    };
    // Отступ уровня для абзацев первого уровня — по второму уровню списка. Без него шаг нулевой,
    // как у Keynote: «Увеличить отступ» поднимает уровень, а текст стоит на месте (kn-l1-inc1, kn-s4-lines-inc2).
    let lvl2 = list.level(1);
    let fallback_indent = match (lvl2.mar_l, lvl2.indent) {
        (Some(m), i) if m + i.unwrap_or(0.0) > 0.0 => Some(m + i.unwrap_or(0.0)),
        _ => None,
    };

    let mut first_para: Option<(ParagraphStyle, CharStyle)> = None;
    for p in tx.children_named("p") {
        let ppr = p.child("pPr");
        let level = ppr.and_then(|e| e.attr_i64("lvl")).unwrap_or(0).clamp(0, 8) as u8;
        let props = list.level(level).over(&ppr.map(|e| parse_ppr(e, cx)).unwrap_or_default());
        let mut runs: Vec<TextRun> = Vec::new();
        let mut after_break = false;
        for r in &p.children {
            let (text, rpr) = match r.name.as_str() {
                // Поле номера слайда хранится знаком `#`: его заменяет рендер.
                "fld" if r.attr("type") == Some("slidenum") => ("#".to_string(), r.child("rPr")),
                "r" | "fld" => (r.child("t").map(|t| t.text.clone()).unwrap_or_default(), r.child("rPr")),
                "br" => ("\n".to_string(), r.child("rPr")),
                _ => continue,
            };
            let style = resolve_run(&props.run.over(&rpr.map(|e| parse_rpr(e, cx)).unwrap_or_default()));
            let is_break = r.name == "br";
            // Перенос строки внутри куска: склеиваем с соседями того же стиля.
            match runs.last_mut() {
                Some(last) if (is_break || after_break) && last.style == style => last.text.push_str(&text),
                _ => runs.push(TextRun { text, style, ..Default::default() }),
            }
            after_break = is_break;
        }
        let end_style = resolve_run(&props.run.over(&p.child("endParaRPr").map(|e| parse_rpr(e, cx)).unwrap_or_default()));
        let first_size = runs.first().map(|r| &r.style).unwrap_or(&end_style).font_size.unwrap();
        // Отступ до и после абзаца в процентах — доля строки PowerPoint (1,2 кегля), это его правило.
        let to_points = |s: Spacing| match s {
            Spacing::Pct(v) => v * first_size * 1.2,
            Spacing::Pts(v) => v,
        };
        // Свой стиль списка из нашего pptx без второго уровня — шаг его (стиля), иначе нулевой.
        let list_style = props.list_style.clone().filter(|n| mk_model::builtin_list_styles().iter().any(|s| &s.name == n));
        let indent_per_level = if level > 0 {
            let start = props.mar_l.unwrap_or(0.0) + props.indent.unwrap_or(0.0);
            Some((start / level as f64).max(0.0))
        } else {
            props.level_step.or(fallback_indent).or(if list_style.is_some() { None } else { Some(0.0) })
        };
        let (line_spacing, line_spacing_rule) = match props.line {
            Some(Spacing::Pct(v)) => (v, LineSpacingRule::Multiple),
            Some(Spacing::Pts(v)) => (v, LineSpacingRule::Exactly),
            None => (1.0, LineSpacingRule::Multiple),
        };
        let has_bullet = !matches!(props.bullet, None | Some(Bullet::None));
        let (mar_l, first) = (props.mar_l.unwrap_or(0.0), props.indent.unwrap_or(0.0));
        // Отступы: у списка — где маркер и где текст; у обычного абзаца — левый и первой строки.
        let (left_indent, first_line_indent, bullet_indent, text_indent) = if has_bullet && first < 0.0 {
            let bullet_x = (mar_l + first).max(0.0);
            (None, None, Some((bullet_x - level as f64 * indent_per_level.unwrap_or(0.0)).max(0.0)), Some(-first))
        } else if has_bullet {
            // Без висячего отступа Keynote 14.5 ставит «Пункт» = marL, «Текст» = indent:
            // 0 и 0 — текст вплотную к маркеру (kn-h0-dot-panel), indent 18 — «Текст: 18» (kn-hp-dot-panel).
            (None, None, Some((mar_l - level as f64 * indent_per_level.unwrap_or(0.0)).max(0.0)), Some(first))
        } else if level == 0 {
            (Some(mar_l), Some(first), None, None)
        } else {
            (None, None, None, None)
        };
        let style = ParagraphStyle {
            align: Some(props.align.unwrap_or(TextAlign::Left)),
            line_spacing: Some(line_spacing),
            line_spacing_rule: Some(line_spacing_rule),
            left_indent,
            first_line_indent,
            bullet_indent,
            text_indent,
            right_indent: props.mar_r.filter(|r| *r > 0.0),
            space_before: Some(props.before.map(to_points).unwrap_or(0.0)),
            space_after: Some(props.after.map(to_points).unwrap_or(0.0)),
            bullet: Some(props.bullet.clone().unwrap_or(Bullet::None)),
            bullet_color: props.bullet_color.filter(|_| has_bullet),
            bullet_size: props.bullet_size.filter(|_| has_bullet),
            bullet_shift: props.bullet_shift.filter(|_| has_bullet),
            indent_per_level,
            // Тема импорта — новая, в ней только стили списков Keynote.
            list_style,
            ..Default::default()
        };
        if first_para.is_none() {
            first_para = Some((style.clone(), runs.first().map(|r| r.style.clone()).unwrap_or_else(|| end_style.clone())));
        }
        content.body.paragraphs.push(Paragraph { runs, style, level });
    }
    if let Some((ps, cs)) = first_para {
        content.paragraph_style = ps;
        content.char_style = cs;
    }
    (content, body.warp)
}

#[cfg(test)]
mod tests {
    use super::super::super::xml::parse;
    use super::*;

    fn with_cx<R>(f: impl FnOnce(&TextCx) -> R) -> R {
        let mut scheme = Scheme::default();
        scheme.colors.insert("dk1".into(), Color::rgb(1, 1, 1));
        scheme.minor_font = Some("Calibri".into());
        let colors = ColorCx::new(&scheme, None);
        let cx = TextCx { u: Units::for_import(None, true), scheme: &scheme, colors: &colors, part: "" };
        f(&cx)
    }

    #[test]
    fn levels_inherit_and_override() {
        with_cx(|cx| {
            let master = parse(br#"<p:bodyStyle xmlns:p="p" xmlns:a="a"><a:lvl1pPr marL="0"><a:buChar char="-"/><a:defRPr sz="2800"/></a:lvl1pPr><a:lvl2pPr marL="457200" indent="0"><a:defRPr sz="2400"/></a:lvl2pPr></p:bodyStyle>"#).unwrap();
            let base = parse_list(Some(&master), cx);
            let tx = parse(br#"<p:txBody xmlns:p="p" xmlns:a="a"><a:bodyPr anchor="ctr"/><a:p><a:r><a:rPr b="1"/><a:t>A</a:t></a:r></a:p><a:p><a:pPr lvl="1"/><a:r><a:t>B</a:t></a:r></a:p></p:txBody>"#).unwrap();
            let (c, _) = text_content(&tx, &base, BodyProps::default(), TextRole::Body, None, cx);
            assert_eq!(c.vertical_align, VerticalAlign::Middle);
            let p0 = &c.body.paragraphs[0];
            assert_eq!(p0.style.bullet, Some(Bullet::Char { char: "-".into() }));
            assert_eq!(p0.runs[0].style.bold, Some(true));
            // 28 пт PowerPoint → 56 точек слайда 1920×1080.
            assert!((p0.runs[0].style.font_size.unwrap() - 56.0).abs() < 1e-6);
            assert_eq!(p0.runs[0].style.font_family.as_deref(), Some("Calibri"));
            assert_eq!(p0.runs[0].style.color, Some(Color::rgb(1, 1, 1)));
            let p1 = &c.body.paragraphs[1];
            assert_eq!(p1.level, 1);
            assert!((p1.style.indent_per_level.unwrap() - 72.0).abs() < 1e-6);
        });
    }

    /// Как у Keynote (замеры kn-s4-lines-inc2, kn-l1-inc1, kn-l6-lvl): у текстового блока из pptx без
    /// второго уровня в стилях шаг уровня нулевой — «Увеличить отступ» поднимает уровень, а текст
    /// и маркер стоят на месте; абзац уровня 1 без marL — у левого края.
    #[test]
    fn level_step_is_zero_without_second_level() {
        with_cx(|cx| {
            let tx = parse(br#"<p:txBody xmlns:p="p" xmlns:a="a"><a:p><a:pPr marL="0" indent="0"><a:buNone/></a:pPr><a:r><a:t>a</a:t></a:r></a:p><a:p><a:pPr marL="254000" indent="-228600"><a:buChar char="&#8226;"/></a:pPr><a:r><a:t>b</a:t></a:r></a:p><a:p><a:pPr lvl="1" marL="0" indent="0"><a:buNone/></a:pPr><a:r><a:t>c</a:t></a:r></a:p></p:txBody>"#).unwrap();
            let (c, _) = text_content(&tx, &ListStyle::default(), BodyProps::default(), TextRole::Body, None, cx);
            for p in &c.body.paragraphs {
                assert_eq!(p.style.indent_per_level, Some(0.0), "{:?}", p.runs[0].text);
            }
        });
    }

    #[test]
    fn foreign_numbered_list_starts_at_like_keynote() {
        with_cx(|cx| {
            // Чужой pptx: Keynote 14.5 показывает «Начать с: 1» (kn-l2-num-panel). Наша отметка — как записана.
            let tx = parse(br#"<p:txBody xmlns:p="p" xmlns:a="a"><a:p><a:pPr><a:buAutoNum type="arabicPeriod"/></a:pPr><a:r><a:t>A</a:t></a:r></a:p><a:p><a:pPr><a:buAutoNum type="arabicPeriod"/><a:extLst><a:ext uri="{6F1C2B7E-4D3A-4E5B-9C8D-7A6B5C4D3E32}"><mk:bullet xmlns:mk="m" restart="0"/></a:ext></a:extLst></a:pPr><a:r><a:t>B</a:t></a:r></a:p></p:txBody>"#).unwrap();
            let (c, _) = text_content(&tx, &ListStyle::default(), BodyProps::default(), TextRole::Body, None, cx);
            let restart = |i: usize| matches!(c.body.paragraphs[i].style.bullet, Some(Bullet::Numbered { restart: true, .. }));
            assert!(restart(0), "чужой список — «Начать с:»");
            assert!(!restart(1), "наш «Продолжать» остаётся");
        });
    }

    #[test]
    fn bullet_without_hanging_indent_keeps_text_indent_like_keynote() {
        with_cx(|cx| {
            // Keynote 14.5: marL=0 indent=0 — «Пункт 0, Текст 0», текст вплотную к маркеру (kn-h0-dot-panel);
            // marL=0 indent>0 — «Текст» = indent (18 пт у kn-hp-dot-panel). Роль не важна: отступ записан явно.
            let tx = parse(br#"<p:txBody xmlns:p="p" xmlns:a="a"><a:p><a:pPr marL="0" indent="0"><a:buChar char="&#8226;"/></a:pPr><a:r><a:t>A</a:t></a:r></a:p><a:p><a:pPr marL="0" indent="228600"><a:buChar char="&#8226;"/></a:pPr><a:r><a:t>B</a:t></a:r></a:p></p:txBody>"#).unwrap();
            for role in [TextRole::TextBox, TextRole::Body] {
                let (c, _) = text_content(&tx, &ListStyle::default(), BodyProps::default(), role, None, cx);
                let indents = |i: usize| (c.body.paragraphs[i].style.bullet_indent, c.body.paragraphs[i].style.text_indent);
                assert_eq!(indents(0), (Some(0.0), Some(0.0)), "{role:?}");
                assert_eq!(indents(1), (Some(0.0), Some(cx.u.from_emu(228_600))), "{role:?}: «Текст» = indent");
            }
        });
    }

    #[test]
    fn line_break_joins_runs() {
        with_cx(|cx| {
            let tx = parse(br#"<p:txBody xmlns:p="p" xmlns:a="a"><a:p><a:r><a:t>a</a:t></a:r><a:br/><a:r><a:t>b</a:t></a:r></a:p></p:txBody>"#).unwrap();
            let (c, _) = text_content(&tx, &ListStyle::default(), BodyProps::default(), TextRole::Body, None, cx);
            assert_eq!(c.body.paragraphs[0].runs.len(), 1);
            assert_eq!(c.body.text(), "a\nb");
        });
    }
}
