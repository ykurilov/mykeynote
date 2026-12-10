//! Текст → a:txBody. Стили раскрываются каскадом темы в явные значения:
//! файл выглядит так же и без нашей темы.
use mk_model::*;

use super::super::common::{MK_BULLET_URI, NS_MK};
use super::super::units::{to_pct, Units};
use super::super::xml::Xml;
use super::shapes::{effects_xml, line_xml, solid_fill};

pub(crate) fn align_name(a: TextAlign) -> &'static str {
    match a {
        TextAlign::Left | TextAlign::Auto => "l",
        TextAlign::Center => "ctr",
        TextAlign::Right => "r",
        TextAlign::Justify => "just",
    }
}

pub(crate) fn anchor_name(v: VerticalAlign) -> &'static str {
    match v {
        VerticalAlign::Top => "t",
        VerticalAlign::Middle => "ctr",
        VerticalAlign::Bottom => "b",
    }
}

fn body_pr(x: &mut Xml, u: Units, c: &TextContent) {
    let attrs = vec![
        ("wrap", "square".to_string()),
        ("lIns", u.to_emu(c.insets.left).to_string()),
        ("tIns", u.to_emu(c.insets.top).to_string()),
        ("rIns", u.to_emu(c.insets.right).to_string()),
        ("bIns", u.to_emu(c.insets.bottom).to_string()),
        ("rtlCol", "0".to_string()),
        ("anchor", anchor_name(c.vertical_align).to_string()),
    ];
    let mut attrs = attrs;
    if c.columns > 1 {
        attrs.push(("numCol", c.columns.min(16).to_string()));
        attrs.push(("spcCol", u.to_emu(c.column_gap).max(0).to_string()));
    }
    x.el("a:bodyPr", &attrs, |x| match c.autofit {
        AutoFit::None => x.empty("a:noAutofit", &[]),
        AutoFit::ShrinkText => x.empty("a:normAutofit", &[]),
        AutoFit::GrowHeight => x.empty("a:spAutoFit", &[]),
    });
}

/// Постоянный идентификатор поля номера слайда (как у PowerPoint).
const SLIDE_NUMBER_FIELD_ID: &str = "{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}";

/// `tag` — `p:txBody` у фигур или `a:txBody` в ячейках таблицы.
/// `empty_align` — выравнивание пустого абзаца, если текста нет вовсе.
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_text_body(x: &mut Xml, tag: &str, theme: &Theme, u: Units, c: &TextContent, opacity: f64, empty_align: Option<TextAlign>, blips: &mut dyn BulletBlips) {
    write_text_body_with(x, tag, theme, u, c, opacity, empty_align, false, blips);
}

/// Текст заполнителя «Номер слайда»: знак `#` пишется полем `slidenum`.
pub(crate) fn write_slide_number_body(x: &mut Xml, theme: &Theme, u: Units, c: &TextContent, opacity: f64, blips: &mut dyn BulletBlips) {
    write_text_body_with(x, "p:txBody", theme, u, c, opacity, None, true, blips);
}

#[allow(clippy::too_many_arguments)]
fn write_text_body_with(x: &mut Xml, tag: &str, theme: &Theme, u: Units, c: &TextContent, opacity: f64, empty_align: Option<TextAlign>, slide_number: bool, blips: &mut dyn BulletBlips) {
    x.el(tag, &[], |x| {
        body_pr(x, u, c);
        x.empty("a:lstStyle", &[]);
        write_paragraphs_with(x, theme, u, c, opacity, empty_align, slide_number, blips);
    });
}

pub(crate) fn write_paragraphs(x: &mut Xml, theme: &Theme, u: Units, c: &TextContent, opacity: f64, empty_align: Option<TextAlign>, blips: &mut dyn BulletBlips) {
    write_paragraphs_with(x, theme, u, c, opacity, empty_align, false, blips);
}

#[allow(clippy::too_many_arguments)]
fn write_paragraphs_with(x: &mut Xml, theme: &Theme, u: Units, c: &TextContent, opacity: f64, empty_align: Option<TextAlign>, slide_number: bool, blips: &mut dyn BulletBlips) {
    let cascade = TextStyleCascade::new(theme, c);
    if c.body.paragraphs.is_empty() {
        let ps = cascade.paragraph(&ParagraphStyle::default());
        let rs = cascade.text_run(&TextRun::default());
        x.el("a:p", &[], |x| {
            x.empty("a:pPr", &[("algn", align_name(empty_align.unwrap_or(ps.align)).into())]);
            run_props(x, "a:endParaRPr", u, &rs, opacity);
        });
        return;
    }
    for p in &c.body.paragraphs {
        let mut ps = cascade.paragraph_of(p);
        // PowerPoint не берёт направление по тексту: пишем, каким абзац виден у нас.
        ps.direction = Some(ps.direction.unwrap_or_else(|| TextDirection::of_text(&p.text())));
        let first = cascade.text_run_in(&p.style, p.runs.first().unwrap_or(&TextRun::default()));
        x.el("a:p", &[], |x| {
            paragraph_props(x, u, &ps, p.level, &first, blips);
            let mut word_caps = WordCaps::default();
            for r in &p.runs {
                if r.text.is_empty() {
                    continue;
                }
                let rs = cascade.text_run_in(&p.style, r);
                let text = word_caps.apply(&r.text, rs.capitalization);
                for (i, piece) in text.split('\n').enumerate() {
                    if i > 0 {
                        x.el("a:br", &[], |x| run_props(x, "a:rPr", u, &rs, opacity));
                    }
                    if slide_number {
                        // `#` — номер слайда: поле, которое PowerPoint и Keynote заполняют сами.
                        for (j, part) in piece.split('#').enumerate() {
                            if j > 0 {
                                x.el("a:fld", &[("id", SLIDE_NUMBER_FIELD_ID.into()), ("type", "slidenum".into())], |x| {
                                    run_props(x, "a:rPr", u, &rs, opacity);
                                    x.text_el("a:t", &[], "\u{2039}#\u{203a}");
                                });
                            }
                            if !part.is_empty() {
                                x.el("a:r", &[], |x| {
                                    run_props(x, "a:rPr", u, &rs, opacity);
                                    x.text_el("a:t", &[], part);
                                });
                            }
                        }
                    } else if !piece.is_empty() {
                        x.el("a:r", &[], |x| {
                            run_props(x, "a:rPr", u, &rs, opacity);
                            x.text_el("a:t", &[], piece);
                        });
                    }
                }
            }
            let last = p.runs.last().map(|r| cascade.text_run_in(&p.style, r)).unwrap_or(first.clone());
            run_props(x, "a:endParaRPr", u, &last, opacity);
        });
    }
}

/// Отступы абзаца: (marL, indent, marR) в точках слайда.
/// Маркер списка висит левее текста: indent отрицательный.
pub(crate) fn margins(ps: &ResolvedParagraphStyle, level: u8, first_size: f64) -> (f64, f64, f64) {
    let left = level as f64 * ps.indent_per_level + ps.left_indent;
    if matches!(ps.bullet, Bullet::None) {
        (left, ps.first_line_indent, ps.right_indent)
    } else {
        let bullet_x = left + ps.bullet_indent.unwrap_or(0.0);
        let text_x = bullet_x + ps.text_indent.unwrap_or(mk_model::default_text_indent(first_size));
        (text_x, bullet_x - text_x, ps.right_indent)
    }
}

/// Картинка пункта в пакете PowerPoint: номер связи части (`a:buBlip`).
pub(crate) trait BulletBlips {
    fn bullet_blip(&mut self, picture: &BulletPicture) -> Option<String>;
}

/// Без связей (стили мастера): картинку пункта заменяет похожий знак.
impl BulletBlips for () {
    fn bullet_blip(&mut self, _: &BulletPicture) -> Option<String> {
        None
    }
}

/// Знак вместо картинки пункта, когда картинку не положить в пакет.
fn picture_char(picture: &BulletPicture) -> (char, Option<Color>) {
    match picture {
        BulletPicture::Square | BulletPicture::Custom { .. } => ('■', Some(Color::rgb(0, 0, 0))),
        BulletPicture::SquareWhite => ('□', Some(Color::rgb(0, 0, 0))),
        BulletPicture::SquareGray => ('■', Some(Color::rgb(178, 178, 178))),
        BulletPicture::Ring => ('○', Some(Color::rgb(0, 0, 0))),
        BulletPicture::RingWhite => ('○', Some(Color::rgb(255, 255, 255))),
        BulletPicture::Diamond => ('◆', Some(Color::rgb(0, 0, 0))),
    }
}

/// `first` — стиль первого куска абзаца: от него отступ текста по умолчанию и одинарная строка.
pub(crate) fn paragraph_props(x: &mut Xml, u: Units, ps: &ResolvedParagraphStyle, level: u8, first: &ResolvedCharStyle, blips: &mut dyn BulletBlips) {
    let (mar_l, indent, mar_r) = margins(ps, level, first.font_size);
    let mut attrs = vec![("marL", u.to_emu(mar_l).max(0).to_string()), ("indent", u.to_emu(indent).to_string())];
    if mar_r != 0.0 {
        attrs.push(("marR", u.to_emu(mar_r).max(0).to_string()));
    }
    if level > 0 {
        attrs.push(("lvl", level.min(8).to_string()));
    }
    attrs.push(("algn", align_name(ps.align).into()));
    if ps.direction == Some(TextDirection::RightToLeft) {
        attrs.push(("rtl", "1".into()));
    }
    x.el("a:pPr", &attrs, |x| {
        x.el("a:lnSpc", &[], |x| match ps.line_spacing_rule {
            LineSpacingRule::Multiple => x.empty("a:spcPct", &[("val", to_pct(ps.line_spacing).to_string())]),
            // В PowerPoint нет «не менее»: берём большее из значения и естественной высоты строки.
            LineSpacingRule::Exactly => x.empty("a:spcPts", &[("val", u.to_centipoints(ps.line_spacing).clamp(1, 158_400).to_string())]),
            LineSpacingRule::AtLeast => {
                let natural = mk_render::style_natural_line_height(first, super::export_fonts());
                x.empty("a:spcPts", &[("val", u.to_centipoints(ps.line_spacing.max(natural)).clamp(1, 158_400).to_string())])
            }
        });
        x.el("a:spcBef", &[], |x| x.empty("a:spcPts", &[("val", u.to_centipoints(ps.space_before).clamp(0, 158_400).to_string())]));
        x.el("a:spcAft", &[], |x| x.empty("a:spcPts", &[("val", u.to_centipoints(ps.space_after).clamp(0, 158_400).to_string())]));
        // Картинка пункта: связь с картинкой в пакете, иначе похожий знак своего цвета.
        let picture = match &ps.bullet {
            Bullet::Image { picture } => Some((picture, blips.bullet_blip(picture))),
            _ => None,
        };
        let picture_color = picture.as_ref().filter(|(_, rid)| rid.is_none()).and_then(|(p, _)| picture_char(p).1);
        if let (Some(c), false) = (picture_color.or(ps.bullet_color.filter(|_| picture.is_none())), matches!(ps.bullet, Bullet::None)) {
            x.el("a:buClr", &[], |x| super::shapes::color_xml(x, c, 1.0));
        }
        let has_bullet = !matches!(ps.bullet, Bullet::None);
        // У Keynote картинка — доля высоты строки шрифта, у PowerPoint — доля кегля.
        let size = if picture.is_some() { ps.bullet_size * BULLET_PICTURE_EM } else { ps.bullet_size };
        if has_bullet && (size - 1.0).abs() > 1e-9 {
            // «Пункт › Размер»: доля кегля текста, у PowerPoint от 25 до 400 %.
            x.empty("a:buSzPct", &[("val", ((size * 100_000.0).round() as i64).clamp(25_000, 400_000).to_string())]);
        }
        match &ps.bullet {
            Bullet::None => x.empty("a:buNone", &[]),
            Bullet::Image { picture: p } => match picture.as_ref().and_then(|(_, rid)| rid.clone()) {
                Some(rid) => x.el("a:buBlip", &[], |x| x.empty("a:blip", &[("r:embed", rid)])),
                None => {
                    x.empty("a:buFontTx", &[]);
                    x.empty("a:buChar", &[("char", picture_char(p).0.to_string())]);
                }
            },
            Bullet::Char { char } => {
                x.empty("a:buFontTx", &[]);
                x.empty("a:buChar", &[("char", char.chars().next().unwrap_or('•').to_string())]);
            }
            Bullet::Numbered { start, format, .. } => {
                x.empty("a:buFontTx", &[]);
                let mut attrs = vec![("type", super::super::common::autonum_type(*format))];
                if *start != 1 {
                    attrs.push(("startAt", (*start).clamp(1, 32767).to_string()));
                }
                x.empty("a:buAutoNum", &attrs);
            }
        }
        // Чего нет в PowerPoint: смещение маркера, многоуровневые номера, «Начать с:» посреди списка.
        let mut ext = Vec::new();
        if has_bullet && ps.bullet_shift != 0.0 {
            ext.push(("shift", ps.bullet_shift.to_string()));
        }
        if let Bullet::Image { picture } = &ps.bullet {
            if !matches!(picture, BulletPicture::Custom { .. }) {
                ext.push(("picture", picture.name().to_string()));
            }
        }
        if let Bullet::Numbered { tiered, restart, .. } = &ps.bullet {
            if *tiered {
                ext.push(("tiered", "1".to_string()));
            }
            // «Продолжать» пишем явно: без нашей отметки чтение считает список чужим, «Начать с:».
            ext.push(("restart", if *restart { "1" } else { "0" }.to_string()));
        }
        // Шаг уровня у абзаца первого уровня в PowerPoint не хранится: без отметки чтение
        // возьмёт нулевой (так у чужих файлов в Keynote).
        if level == 0 && ps.indent_per_level != 0.0 {
            ext.push(("step", ps.indent_per_level.to_string()));
        }
        // Стиль списка Keynote: PowerPoint таких не знает, имя возвращается при импорте.
        if let Some(name) = &ps.list_style {
            ext.push(("style", name.clone()));
        }
        if !ext.is_empty() {
            ext.insert(0, ("xmlns:mk", NS_MK.to_string()));
            x.el("a:extLst", &[], |x| {
                x.el("a:ext", &[("uri", MK_BULLET_URI.into())], |x| {
                    x.empty("mk:bullet", &ext);
                });
            });
        }
    });
}

/// `baseline` кнопок «Надстрочный» и «Подстрочный» PowerPoint.
pub(crate) const PPTX_SUPERSCRIPT: i64 = 30_000;
pub(crate) const PPTX_SUBSCRIPT: i64 = -25_000;

/// Суффикс имени начертания для насыщенности, которой нет в b="0|1".
pub(crate) const WEIGHT_NAMES: [(u16, &str); 7] = [(100, "Thin"), (200, "ExtraLight"), (300, "Light"), (500, "Medium"), (600, "SemiBold"), (800, "ExtraBold"), (900, "Black")];

fn weight_suffix(weight: u16) -> Option<&'static str> {
    WEIGHT_NAMES.iter().find(|(w, _)| *w == weight).map(|(_, n)| *n)
}

pub(crate) fn run_props(x: &mut Xml, tag: &str, u: Units, s: &ResolvedCharStyle, opacity: f64) {
    let mut attrs = vec![("lang", "ru-RU".to_string()), ("sz", u.to_centipoints(s.font_size).clamp(100, 400_000).to_string())];
    attrs.push(("b", if s.bold { "1" } else { "0" }.into()));
    attrs.push(("i", if s.italic { "1" } else { "0" }.into()));
    attrs.push(("u", if s.underline { "sng" } else { "none" }.into()));
    attrs.push(("strike", if s.strikethrough { "sngStrike" } else { "noStrike" }.into()));
    if s.letter_spacing != 0.0 {
        attrs.push(("spc", u.to_centipoints(s.letter_spacing).clamp(-400_000, 400_000).to_string()));
    }
    match s.capitalization {
        Capitalization::AllCaps => attrs.push(("cap", "all".into())),
        Capitalization::SmallCaps => attrs.push(("cap", "small".into())),
        Capitalization::None | Capitalization::TitleCase | Capitalization::StartCase => {}
    }
    // Надстрочные и подстрочные — числа кнопок PowerPoint (он сам уменьшает такие знаки).
    let script_pct = match s.script {
        TextScript::None => 0,
        TextScript::Superscript => PPTX_SUPERSCRIPT,
        TextScript::Subscript => PPTX_SUBSCRIPT,
    };
    let shift_pct = if s.baseline_shift != 0.0 && s.font_size > 0.0 { to_pct(s.baseline_shift / s.font_size) } else { 0 };
    if script_pct != 0 || shift_pct != 0 {
        // Смещение в тысячных долях процента от кегля.
        attrs.push(("baseline", (script_pct + shift_pct).clamp(-400_000, 400_000).to_string()));
    }
    attrs.push(("dirty", "0".into()));
    x.el(tag, &attrs, |x| {
        // Порядок детей a:rPr задан схемой: ln, заливка, effectLst, highlight, шрифты.
        if let Some(o) = &s.outline {
            line_xml(x, u, Some(&Stroke { color: o.color, width: o.width, dash: o.dash }), opacity, (LineEnd::None, LineEnd::None));
        }
        solid_fill(x, s.color, opacity);
        if let Some(t) = &s.text_shadow {
            effects_xml(x, u, Some(&Shadow::drop(t.color, t.offset_x, t.offset_y, t.blur)), None);
        }
        if let Some(h) = s.highlight {
            x.el("a:highlight", &[], |x| solid_fill(x, h, opacity));
        }
        let name = match weight_suffix(s.font_weight) {
            Some(suffix) => format!("{} {suffix}", s.font_family),
            None => s.font_family.clone(),
        };
        let face = vec![("typeface", name)];
        x.empty("a:latin", &face);
        x.empty("a:ea", &face);
        x.empty("a:cs", &face);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> Theme {
        mk_themes::default_theme()
    }

    #[test]
    fn styles_are_resolved_from_theme() {
        let c = TextContent::new(TextRole::Title, "Привет");
        let mut x = Xml::fragment();
        write_paragraphs(&mut x, &theme(), Units::export(), &c, 1.0, None, &mut ());
        let s = x.finish();
        // Заголовок темы: 96 точек = 96 пт, жирный, Helvetica Neue, цвет текста темы.
        assert!(s.contains("sz=\"9600\""), "{s}");
        assert!(s.contains("b=\"1\""), "{s}");
        assert!(s.contains("typeface=\"Helvetica Neue\""), "{s}");
        assert!(s.contains("val=\"000000\""), "{s}");
        assert!(s.contains("<a:t>Привет</a:t>"), "{s}");
    }

    #[test]
    fn bullet_hangs_left_of_text() {
        let ps = ResolvedParagraphStyle::from_partial(&ParagraphStyle { bullet: Some(Bullet::Char { char: "•".into() }), indent_per_level: Some(48.0), ..Default::default() });
        // Без явного отступа — 1,1 кегля, как в mk-render: у пунктов в 40 пт промежуток после маркера.
        assert_eq!(margins(&ps, 1, 40.0), (48.0 + 44.0, -44.0, 0.0));
        let none = ResolvedParagraphStyle::from_partial(&ParagraphStyle { bullet: Some(Bullet::None), indent_per_level: Some(48.0), ..Default::default() });
        assert_eq!(margins(&none, 2, 40.0), (96.0, 0.0, 0.0));
    }

    #[test]
    fn numbered_list_keeps_start() {
        let ps = ResolvedParagraphStyle::from_partial(&ParagraphStyle { bullet: Some(Bullet::Numbered { start: 3, format: Default::default(), tiered: false, restart: false }), ..Default::default() });
        let mut x = Xml::fragment();
        paragraph_props(&mut x, Units::export(), &ps, 0, &ResolvedCharStyle::from_partial(&CharStyle { font_size: Some(20.0), ..Default::default() }), &mut ());
        let xml = x.finish();
        assert!(xml.contains("<a:buAutoNum type=\"arabicPeriod\" startAt=\"3\"/>"));
        assert!(xml.contains("restart=\"0\""), "«Продолжать» записан явно, иначе чтение примет список за чужой: {xml}");
    }

    #[test]
    fn gear_options_go_to_run_props() {
        let mut s = ResolvedCharStyle::from_partial(&CharStyle {
            font_size: Some(40.0),
            script: Some(TextScript::Superscript),
            outline: Some(TextOutline { width: 2.0, ..Default::default() }),
            text_shadow: Some(TextShadow::default()),
            highlight: Some(Color::rgb(255, 255, 0)),
            ..Default::default()
        });
        let mut x = Xml::fragment();
        run_props(&mut x, "a:rPr", Units::export(), &s, 1.0);
        let out = x.finish();
        assert!(out.contains("baseline=\"30000\""), "{out}");
        let (ln, fill, fx, hl) = (out.find("<a:ln").unwrap(), out.find("<a:solidFill").unwrap(), out.find("<a:effectLst").unwrap(), out.find("<a:highlight").unwrap());
        assert!(ln < fill && fill < fx && fx < hl, "порядок схемы: {out}");
        s.script = TextScript::Subscript;
        let mut x = Xml::fragment();
        run_props(&mut x, "a:rPr", Units::export(), &s, 1.0);
        assert!(x.finish().contains("baseline=\"-25000\""));
    }

    #[test]
    fn line_break_inside_run() {
        let mut c = TextContent::new(TextRole::Body, "");
        c.body.paragraphs = vec![Paragraph::plain("a\nb")];
        let mut x = Xml::fragment();
        write_paragraphs(&mut x, &theme(), Units::export(), &c, 1.0, None, &mut ());
        let s = x.finish();
        assert!(s.contains("<a:t>a</a:t></a:r><a:br>"), "{s}");
        assert!(s.contains("<a:t>b</a:t>"), "{s}");
    }

    #[test]
    fn exact_spacing_indents_and_columns() {
        let mut c = TextContent::new(TextRole::Body, "x");
        c.columns = 2;
        c.column_gap = 40.0;
        c.paragraph_style = ParagraphStyle {
            bullet: Some(Bullet::None),
            line_spacing: Some(60.0),
            line_spacing_rule: Some(LineSpacingRule::Exactly),
            left_indent: Some(20.0),
            first_line_indent: Some(10.0),
            right_indent: Some(8.0),
            ..Default::default()
        };
        let mut x = Xml::fragment();
        write_text_body(&mut x, "p:txBody", &theme(), Units::export(), &c, 1.0, None, &mut ());
        let s = x.finish();
        assert!(s.contains("numCol=\"2\"") && s.contains(&format!("spcCol=\"{}\"", 40 * 12700)), "{s}");
        assert!(s.contains(&format!("marL=\"{}\"", 20 * 12700)), "{s}");
        assert!(s.contains(&format!("indent=\"{}\"", 10 * 12700)), "{s}");
        assert!(s.contains(&format!("marR=\"{}\"", 8 * 12700)), "{s}");
        assert!(s.contains("<a:lnSpc><a:spcPts val=\"6000\"/></a:lnSpc>"), "{s}");
    }

    #[test]
    fn at_least_spacing_exports_the_larger_of_the_value_and_the_font_line_like_keynote() {
        // В PowerPoint нет «Не менее»: пишем «Точно» по большему из значения и одинарной строки
        // шрифта — той же, что в вёрстке (mk_render::line_box), а не 1,2 кегля.
        let first = ResolvedCharStyle::from_partial(&CharStyle { font_size: Some(48.0), ..Default::default() });
        let natural = mk_render::style_natural_line_height(&first, mk_render::FontLibrary::shared());
        let spacing = |value: f64| {
            let ps = ResolvedParagraphStyle::from_partial(&ParagraphStyle { line_spacing: Some(value), line_spacing_rule: Some(LineSpacingRule::AtLeast), ..Default::default() });
            let mut x = Xml::fragment();
            paragraph_props(&mut x, Units::export(), &ps, 0, &first, &mut ());
            x.finish()
        };
        assert!(natural > 48.0 && natural < 48.0 * 1.4, "{natural}");
        assert!(spacing(10.0).contains(&format!("<a:lnSpc><a:spcPts val=\"{}\"/></a:lnSpc>", (natural * 100.0).round() as i64)), "{}", spacing(10.0));
        assert!(spacing(200.0).contains("<a:lnSpc><a:spcPts val=\"20000\"/></a:lnSpc>"), "{}", spacing(200.0));
    }

    #[test]
    fn bullet_indents_become_margins() {
        let ps = ResolvedParagraphStyle::from_partial(&ParagraphStyle {
            bullet: Some(Bullet::Char { char: "•".into() }),
            bullet_indent: Some(10.0),
            text_indent: Some(30.0),
            left_indent: Some(5.0),
            ..Default::default()
        });
        assert_eq!(margins(&ps, 0, 40.0), (45.0, -30.0, 0.0));
    }

    #[test]
    fn run_caps_baseline_and_weight_name() {
        let mut c = TextContent::new(TextRole::Body, "");
        c.body.paragraphs = vec![Paragraph {
            runs: vec![TextRun {
                text: "ab cd".into(),
                style: CharStyle { capitalization: Some(Capitalization::SmallCaps), baseline_shift: Some(8.0), font_size: Some(40.0), font_weight: Some(500), ..Default::default() },
                ..Default::default()
            }],
            ..Default::default()
        }];
        let mut x = Xml::fragment();
        write_paragraphs(&mut x, &theme(), Units::export(), &c, 1.0, None, &mut ());
        let s = x.finish();
        assert!(s.contains("cap=\"small\""), "{s}");
        assert!(s.contains("baseline=\"20000\""), "{s}");
        assert!(s.contains("typeface=\"Helvetica Neue Medium\""), "{s}");
    }

    #[test]
    fn title_case_is_written_into_the_text() {
        let mut c = TextContent::new(TextRole::Body, "раз два");
        c.char_style.capitalization = Some(Capitalization::TitleCase);
        let mut x = Xml::fragment();
        write_paragraphs(&mut x, &theme(), Units::export(), &c, 1.0, None, &mut ());
        assert!(x.finish().contains("<a:t>Раз Два</a:t>"));
    }

    #[test]
    fn named_char_style_is_expanded_into_run_properties() {
        let mut t = theme();
        t.char_styles.push(NamedCharStyle { name: "Тестовый курсив".into(), style: CharStyle { italic: Some(true), ..Default::default() } });
        let mut c = TextContent::new(TextRole::Body, "x");
        c.body.paragraphs[0].runs[0].char_style_name = Some("Тестовый курсив".into());
        let mut x = Xml::fragment();
        write_paragraphs(&mut x, &t, Units::export(), &c, 1.0, None, &mut ());
        assert!(x.finish().contains("i=\"1\""));
    }
}
