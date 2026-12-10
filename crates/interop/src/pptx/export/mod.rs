//! Документ → пакет PPTX: тема, мастер и макеты из нашей темы, слайды,
//! заметки, картинки, переходы и появления.
mod action_anim;
mod anim;
mod labels;
mod media;
mod shapes;
mod table;
mod text;
mod warnings;

pub(crate) use anim::subtype_direction;
pub(crate) use media::pixel_size;
pub(crate) use text::{PPTX_SUBSCRIPT, PPTX_SUPERSCRIPT, WEIGHT_NAMES};

use mk_model::*;

use super::common::*;
use super::package::{ct, rel, PackageWriter, Rels};
use super::units::Units;
use super::xml::Xml;
use crate::InteropError;
use media::MediaStore;
use shapes::{fill_xml, write_object, xfrm, PartCtx};
use text::{align_name, paragraph_props, run_props};

const MASTER_ID: u32 = 2_147_483_648;

thread_local! {
    /// Шрифты документа на время экспорта (with_fonts); вне его — общая библиотека.
    static FONTS: std::cell::Cell<*const mk_render::FontLibrary> = const { std::cell::Cell::new(std::ptr::null()) };
}

/// Экспорт `f` со шрифтами документа: одинарная строка «Не менее» — по тем же шрифтам, что на экране.
pub(crate) fn with_fonts<T>(fonts: &mk_render::FontLibrary, f: impl FnOnce() -> T) -> T {
    struct Restore(*const mk_render::FontLibrary);
    impl Drop for Restore {
        fn drop(&mut self) {
            FONTS.with(|c| c.set(self.0));
        }
    }
    let _restore = Restore(FONTS.with(|c| c.replace(fonts)));
    f()
}

/// Шрифты экспорта: документа внутри with_fonts, иначе общая библиотека (тесты, экспорт без окна).
pub(crate) fn export_fonts() -> &'static mk_render::FontLibrary {
    let p = FONTS.with(|c| c.get());
    // SAFETY: указатель ставит только with_fonts на время своего вызова и снимает при выходе (и при
    // панике); экспорт идёт в этом же потоке, ссылка за пределы вызова не уходит — её берут только
    // для замера строки внутри экспорта.
    if p.is_null() { mk_render::FontLibrary::shared() } else { unsafe { &*p } }
}

/// Файл и отчёт: что PowerPoint покажет упрощённо.
pub(crate) fn export_with_report(doc: &Document) -> Result<(Vec<u8>, crate::ExportReport), InteropError> {
    let colors = crate::pptx::file_colors::record_export();
    let bytes = write(doc)?;
    let mut warnings = warnings::export_warnings(doc);
    if colors.clipped() {
        warnings.push(warnings::WIDE_COLORS.to_string());
    }
    Ok((bytes, crate::ExportReport { warnings }))
}

pub(crate) fn export(doc: &Document) -> Result<Vec<u8>, InteropError> {
    let _colors = crate::pptx::file_colors::record_export();
    write(doc)
}

/// Общий вход обеих дорог: числа и даты таблиц — по языку и региону документа, как на экране.
fn write(doc: &Document) -> Result<Vec<u8>, InteropError> {
    doc.presentation.in_document(|| write_parts(doc))
}

fn write_parts(doc: &Document) -> Result<Vec<u8>, InteropError> {
    let p = &doc.presentation;
    let theme = &*p.theme;
    let u = Units::export();
    let mut pkg = PackageWriter::new();
    let mut media = MediaStore::default();
    let has_notes = p.slides.iter().any(|s| !s.notes.trim().is_empty());

    // Тема
    pkg.add_xml("ppt/theme/theme1.xml", ct::THEME, theme_xml(theme));

    // Мастер и макеты
    let mut master_rels = Rels::default();
    let mut layout_entries = Vec::new();
    for (i, layout) in theme.layouts.iter().enumerate() {
        let path = format!("ppt/slideLayouts/slideLayout{}.xml", i + 1);
        let mut ctx = PartCtx::new(doc, &mut media);
        ctx.placeholders = layout_placeholders(layout);
        ctx.rels.add(&rel::ty("slideMaster"), "../slideMasters/slideMaster1.xml");
        let xml = layout_xml(&mut ctx, layout);
        pkg.add_xml(&path, ct::LAYOUT, xml);
        pkg.add_rels(&path, &ctx.rels);
        let rid = master_rels.add(&rel::ty("slideLayout"), &format!("../slideLayouts/slideLayout{}.xml", i + 1));
        layout_entries.push(rid);
    }
    master_rels.add(&rel::ty("theme"), "../theme/theme1.xml");
    {
        let mut ctx = PartCtx::new(doc, &mut media);
        ctx.rels = master_rels;
        let xml = master_xml(&mut ctx, &layout_entries, p.slide_size);
        pkg.add_xml("ppt/slideMasters/slideMaster1.xml", ct::MASTER, xml);
        pkg.add_rels("ppt/slideMasters/slideMaster1.xml", &ctx.rels);
    }

    if has_notes {
        pkg.add_xml("ppt/theme/theme2.xml", ct::THEME, theme_xml(theme));
        let mut r = Rels::default();
        r.add(&rel::ty("theme"), "../theme/theme2.xml");
        pkg.add_xml("ppt/notesMasters/notesMaster1.xml", ct::NOTES_MASTER, notes_master_xml());
        pkg.add_rels("ppt/notesMasters/notesMaster1.xml", &r);
    }

    // Слайды
    crate::pptx::file_colors::count_slides_from_here();
    let skipped: Vec<bool> = p.slides.iter().map(|s| s.skipped).collect();
    let mut comment_authors = super::comments::CommentAuthors::default();
    let entered_from = crate::pptx::transition_order::entered_from(&skipped, p.show.loop_show);
    let left_to = crate::pptx::transition_order::left_to(&skipped, p.show.loop_show);
    for (i, slide) in p.slides.iter().enumerate() {
        let n = i + 1;
        let path = format!("ppt/slides/slide{n}.xml");
        let layout_index = theme.layouts.iter().position(|l| l.id == slide.layout).unwrap_or(0);
        let mut ctx = PartCtx::new(doc, &mut media);
        if let Some(l) = theme.layouts.get(layout_index) {
            ctx.placeholders = layout_placeholders(l);
        }
        ctx.rels.add(&rel::ty("slideLayout"), &format!("../slideLayouts/slideLayout{}.xml", layout_index + 1));
        if !slide.notes.trim().is_empty() {
            ctx.rels.add(&rel::ty("notesSlide"), &format!("../notesSlides/notesSlide{n}.xml"));
            let notes_path = format!("ppt/notesSlides/notesSlide{n}.xml");
            pkg.add_xml(&notes_path, ct::NOTES_SLIDE, notes_slide_xml(&slide.notes, slide.notes_body.as_ref()));
            let mut r = Rels::default();
            r.add(&rel::ty("notesMaster"), "../notesMasters/notesMaster1.xml");
            r.add(&rel::ty("slide"), &format!("../slides/slide{n}.xml"));
            pkg.add_rels(&notes_path, &r);
        }
        let entering = entered_from[i].and_then(|j| p.slides[j].transition.as_ref());
        let unplayed = slide.transition.as_ref().filter(|_| left_to[i].is_none());
        let xml = slide_xml(&mut ctx, slide, entering, unplayed);
        super::comments::write_slide(&mut pkg, &mut ctx.rels, &mut comment_authors, slide, n, &ctx.spids);
        pkg.add_xml(&path, ct::SLIDE, xml);
        pkg.add_rels(&path, &ctx.rels);
    }

    // Презентация
    let mut pres_rels = Rels::default();
    let master_rid = pres_rels.add(&rel::ty("slideMaster"), "slideMasters/slideMaster1.xml");
    let slide_rids: Vec<String> = (1..=p.slides.len()).map(|n| pres_rels.add(&rel::ty("slide"), &format!("slides/slide{n}.xml"))).collect();
    let notes_rid = has_notes.then(|| pres_rels.add(&rel::ty("notesMaster"), "notesMasters/notesMaster1.xml"));
    pres_rels.add(&rel::ty("presProps"), "presProps.xml");
    pres_rels.add(&rel::ty("viewProps"), "viewProps.xml");
    pres_rels.add(&rel::ty("theme"), "theme/theme1.xml");
    pres_rels.add(&rel::ty("tableStyles"), "tableStyles.xml");
    comment_authors.write(&mut pkg, &mut pres_rels, &p.comment_colors);
    pkg.add_xml("ppt/presentation.xml", ct::PRESENTATION, presentation_xml(u, p, &master_rid, &slide_rids, notes_rid.as_deref(), theme));
    pkg.add_rels("ppt/presentation.xml", &pres_rels);
    pkg.add_xml("ppt/presProps.xml", ct::PRES_PROPS, pres_props_xml(&p.show));
    pkg.add_xml("ppt/viewProps.xml", ct::VIEW_PROPS, simple_root("p:viewPr"));
    pkg.add_xml(
        "ppt/tableStyles.xml",
        ct::TABLE_STYLES,
        format!("{}<a:tblStyleLst xmlns:a=\"{NS_A}\" def=\"{{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}}\"/>", super::xml::XML_DECL),
    );

    // Свойства файла
    pkg.add_xml("docProps/core.xml", ct::CORE, core_xml(&p.title));
    pkg.add_xml("docProps/app.xml", ct::APP, app_xml(p.slides.len()));
    let mut root = Rels::default();
    root.add(&rel::ty("officeDocument"), "ppt/presentation.xml");
    root.add(rel::CORE, "docProps/core.xml");
    root.add(&rel::ty("extended-properties"), "docProps/app.xml");
    pkg.add_rels("", &root);

    media.write(&mut pkg);
    pkg.finish()
}

/// Заполнители макета: роль → idx (заголовок без idx, остальные по порядку).
/// Заполнителей-картинок может быть несколько: у каждого свой idx.
fn layout_placeholders(layout: &Layout) -> Vec<(PlaceholderKind, u32)> {
    let mut out: Vec<(PlaceholderKind, u32)> = Vec::new();
    for o in layout.placeholders() {
        let k = o.placeholder.unwrap();
        if k != PlaceholderKind::Media && out.iter().any(|(pk, _)| *pk == k) {
            continue;
        }
        let idx = match k {
            PlaceholderKind::Title => 0,
            PlaceholderKind::SlideNumber => 12,
            _ => out.len() as u32 + 1,
        };
        out.push((k, idx));
    }
    out
}

/// `presProps.xml`: настройки показа. Повтор показа — `showPr/@loop`,
/// перезапуск по простою — `kiosk/@restart` (миллисекунды).
fn pres_props_xml(show: &ShowSettings) -> String {
    if !show.loop_show && show.restart_after_idle_s.is_none() {
        return simple_root("p:presentationPr");
    }
    let mut x = Xml::new();
    x.el("p:presentationPr", &root_ns(), |x| {
        let attrs: Vec<(&str, String)> = if show.loop_show { vec![("loop", "1".into())] } else { vec![] };
        x.el("p:showPr", &attrs, |x| match show.restart_after_idle_s {
            Some(s) => x.empty("p:kiosk", &[("restart", (s as u64 * 1000).to_string())]),
            None => x.empty("p:present", &[]),
        });
    });
    x.finish()
}

fn simple_root(tag: &str) -> String {
    let mut x = Xml::new();
    x.empty(tag, &root_ns());
    x.finish()
}

fn hex(c: Color) -> String {
    let c = crate::pptx::file_colors::to_file(c);
    format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

fn theme_xml(theme: &Theme) -> String {
    let p = &theme.palette;
    let fallback = [Color::rgb(0x0a, 0x84, 0xff), Color::rgb(0x30, 0xd1, 0x58), Color::rgb(0xff, 0x9f, 0x0a), Color::rgb(0xff, 0x45, 0x3a), Color::rgb(0xbf, 0x5a, 0xf2), Color::rgb(0x64, 0xd2, 0xff)];
    let accent = |i: usize| p.accents.get(i).copied().unwrap_or(fallback[i]);
    let font = theme.text_styles.default.char_style.font_family.clone().unwrap_or_else(|| FALLBACK_FONT_FAMILY.into());
    let title_font = theme.text_styles.title.char_style.font_family.clone().unwrap_or_else(|| font.clone());
    let mut x = Xml::new();
    x.el("a:theme", &[("xmlns:a", NS_A.into()), ("name", theme.name.clone())], |x| {
        x.el("a:themeElements", &[], |x| {
            x.el("a:clrScheme", &[("name", theme.name.clone())], |x| {
                let colors = [
                    ("a:dk1", p.text),
                    ("a:lt1", p.background),
                    ("a:dk2", p.text),
                    ("a:lt2", p.background),
                    ("a:accent1", accent(0)),
                    ("a:accent2", accent(1)),
                    ("a:accent3", accent(2)),
                    ("a:accent4", accent(3)),
                    ("a:accent5", accent(4)),
                    ("a:accent6", accent(5)),
                    ("a:hlink", accent(0)),
                    ("a:folHlink", accent(4)),
                ];
                for (tag, c) in colors {
                    x.el(tag, &[], |x| x.empty("a:srgbClr", &[("val", hex(c))]));
                }
            });
            x.el("a:fontScheme", &[("name", theme.name.clone())], |x| {
                for (tag, f) in [("a:majorFont", &title_font), ("a:minorFont", &font)] {
                    x.el(tag, &[], |x| {
                        x.empty("a:latin", &[("typeface", f.clone())]);
                        x.empty("a:ea", &[("typeface", String::new())]);
                        x.empty("a:cs", &[("typeface", String::new())]);
                    });
                }
            });
            x.el("a:fmtScheme", &[("name", theme.name.clone())], |x| {
                let ph = |x: &mut Xml| x.el("a:solidFill", &[], |x| x.empty("a:schemeClr", &[("val", "phClr".into())]));
                x.el("a:fillStyleLst", &[], |x| (0..3).for_each(|_| ph(x)));
                x.el("a:lnStyleLst", &[], |x| {
                    for w in [6350, 12700, 19050] {
                        x.el("a:ln", &[("w", w.to_string())], |x| ph(x));
                    }
                });
                x.el("a:effectStyleLst", &[], |x| (0..3).for_each(|_| x.el("a:effectStyle", &[], |x| x.empty("a:effectLst", &[]))));
                x.el("a:bgFillStyleLst", &[], |x| (0..3).for_each(|_| ph(x)));
            });
        });
        x.empty("a:objectDefaults", &[]);
        x.empty("a:extraClrSchemeLst", &[]);
    });
    x.finish()
}

fn bg_xml(x: &mut Xml, ctx: &mut PartCtx, fill: &Fill, size: Size) {
    if matches!(fill, Fill::None) {
        return;
    }
    x.el("p:bg", &[], |x| {
        x.el("p:bgPr", &[], |x| {
            fill_xml(x, ctx, fill, 1.0, size.width, size.height);
            x.empty("a:effectLst", &[]);
        });
    });
}

fn group_root(x: &mut Xml) {
    x.el("p:nvGrpSpPr", &[], |x| {
        x.empty("p:cNvPr", &[("id", "1".into()), ("name", String::new())]);
        x.empty("p:cNvGrpSpPr", &[]);
        x.empty("p:nvPr", &[]);
    });
    x.el("p:grpSpPr", &[], |x| {
        x.el("a:xfrm", &[], |x| {
            x.empty("a:off", &[("x", "0".into()), ("y", "0".into())]);
            x.empty("a:ext", &[("cx", "0".into()), ("cy", "0".into())]);
            x.empty("a:chOff", &[("x", "0".into()), ("y", "0".into())]);
            x.empty("a:chExt", &[("cx", "0".into()), ("cy", "0".into())]);
        });
    });
}

/// `entering` — переход слайда, с которого входят в этот (в PPTX эффект входа);
/// `unplayed` — свой переход, который PowerPoint не сыграет: он уходит в наше расширение.
fn slide_xml(ctx: &mut PartCtx, slide: &Slide, entering: Option<&Transition>, unplayed: Option<&Transition>) -> String {
    let size = ctx.doc.presentation.slide_size;
    let mut attrs = root_ns();
    attrs.push(("xmlns:mc", NS_MC.into()));
    if slide.skipped {
        attrs.push(("show", "0".into()));
    }
    let mut x = Xml::new();
    x.el("p:sld", &attrs, |x| {
        x.el("p:cSld", &[], |x| {
            if let Some(bg) = &slide.background {
                bg_xml(x, ctx, bg, size);
            }
            x.el("p:spTree", &[], |x| {
                group_root(x);
                for o in &slide.objects {
                    write_object(x, ctx, o);
                }
            });
        });
        x.el("p:clrMapOvr", &[], |x| x.empty("a:masterClrMapping", &[]));
        let advance_ms = match slide.transition.as_ref().map(|t| &t.trigger) {
            Some(TransitionTrigger::Automatic { delay_ms }) => Some(*delay_ms),
            _ => None,
        };
        anim::write_transition(x, entering, advance_ms);
        anim::write_timing(x, slide, &ctx.spids, size);
        // Единственный `p:extLst` слайда: по схеме PresentationML он один и стоит последним, после `p:timing`.
        // Понадобится своё расширение в `write_timing` — дописывать его `p:ext` сюда, а не второй `p:extLst`.
        if unplayed.is_some() || !slide.guides.is_empty() {
            x.el("p:extLst", &[], |x| {
                guides_ext(x, &slide.guides);
                if let Some(t) = unplayed {
                    let json = serde_json::to_string(t).unwrap_or_default();
                    x.el("p:ext", &[("uri", MK_TRANSITION_URI.into())], |x| {
                        x.text_el("mk:transition", &[("xmlns:mk", NS_MK.into())], &json);
                    });
                }
            });
        }
    });
    shapes::resolve_connection_marks(x.finish(), slide, &ctx.spids)
}

fn layout_type(id: &LayoutId) -> &'static str {
    match id.as_str() {
        "title" => "title",
        "title-body" => "obj",
        "title-only" => "titleOnly",
        "blank" => "blank",
        _ => "cust",
    }
}

fn layout_xml(ctx: &mut PartCtx, layout: &Layout) -> String {
    let size = ctx.doc.presentation.slide_size;
    let mut attrs = root_ns();
    attrs.push(("type", layout_type(&layout.id).into()));
    attrs.push(("preserve", "1".into()));
    // Id макета: при импорте своего файла макет возвращается под ним и с именем.
    attrs.push(("matchingName", layout.id.0.clone()));
    let mut x = Xml::new();
    x.el("p:sldLayout", &attrs, |x| {
        x.el("p:cSld", &[("name", layout.name.clone())], |x| {
            if let Some(bg) = &layout.background {
                bg_xml(x, ctx, bg, size);
            }
            x.el("p:spTree", &[], |x| {
                group_root(x);
                for o in &layout.objects {
                    write_object(x, ctx, o);
                }
            });
        });
        x.el("p:clrMapOvr", &[], |x| x.empty("a:masterClrMapping", &[]));
        if !layout.hidden_placeholders.is_empty() || !layout.guides.is_empty() {
            x.el("p:extLst", &[], |x| {
                guides_ext(x, &layout.guides);
                if !layout.hidden_placeholders.is_empty() {
                    let json = serde_json::to_string(&layout.hidden_placeholders).unwrap_or_default();
                    x.el("p:ext", &[("uri", MK_HIDDEN_PH_URI.into())], |x| {
                        x.text_el("mk:hiddenPlaceholders", &[("xmlns:mk", NS_MK.into())], &json);
                    });
                }
            });
        }
    });
    x.finish()
}

/// Свои направляющие, как их пишет PowerPoint: место в восьмых долях пункта, у вертикальной — `orient="vert"`.
fn guides_ext(x: &mut Xml, guides: &[SlideGuide]) {
    if guides.is_empty() {
        return;
    }
    x.el("p:ext", &[("uri", SLD_GUIDE_URI.into())], |x| {
        x.el("p15:sldGuideLst", &[("xmlns:p15", NS_P15.into())], |x| {
            for (i, g) in guides.iter().enumerate() {
                let orient = if g.axis == GuideAxis::Vertical { "vert" } else { "horz" };
                let pos = (g.position * 8.0).round() as i64;
                x.empty("p15:guide", &[("id", (i + 1).to_string()), ("orient", orient.into()), ("pos", pos.to_string()), ("userDrawn", "1".into())]);
            }
        });
    });
}

const CLR_MAP: [(&str, &str); 12] = [
    ("bg1", "lt1"),
    ("tx1", "dk1"),
    ("bg2", "lt2"),
    ("tx2", "dk2"),
    ("accent1", "accent1"),
    ("accent2", "accent2"),
    ("accent3", "accent3"),
    ("accent4", "accent4"),
    ("accent5", "accent5"),
    ("accent6", "accent6"),
    ("hlink", "hlink"),
    ("folHlink", "folHlink"),
];

fn clr_map(x: &mut Xml) {
    x.empty("p:clrMap", &CLR_MAP.iter().map(|(k, v)| (*k, v.to_string())).collect::<Vec<_>>());
}

/// Стили уровней списка для txStyles мастера.
fn level_styles(x: &mut Xml, theme: &Theme, u: Units, role: TextRole, levels: u8) {
    let c = TextContent::new(role, "");
    let cascade = TextStyleCascade::new(theme, &c);
    let ps = cascade.paragraph(&ParagraphStyle::default());
    let rs = cascade.text_run(&TextRun::default());
    for lvl in 0..levels {
        x.el(&format!("a:lvl{}pPr", lvl + 1), &[], |x| {
            // Свойства уровня в том же виде, что у абзаца, плюс стиль символов.
            let mut inner = Xml::fragment();
            paragraph_props(&mut inner, u, &ps, lvl, &rs, &mut ());
            let ppr = inner.finish();
            // Содержимое a:pPr без самого тега и с defRPr в конце.
            let open_end = ppr.find('>').unwrap();
            let attrs = &ppr["<a:pPr".len()..open_end];
            let body = ppr[open_end + 1..].trim_end_matches("</a:pPr>").to_string();
            let _ = attrs;
            x.raw(&body);
            run_props(x, "a:defRPr", u, &rs, 1.0);
        });
    }
}

fn master_xml(ctx: &mut PartCtx, layout_rids: &[String], size: Size) -> String {
    let theme = ctx.theme;
    let u = ctx.u;
    let w = size.width;
    // Заголовок и текст мастера — по макету «Заголовок и текст».
    let tb = theme.layout(&"title-body".into()).or_else(|| theme.layouts.first());
    let frame_of = |k: PlaceholderKind, dflt: Frame| tb.and_then(|l| l.placeholders().find(|o| o.placeholder == Some(k))).map(|o| o.frame).unwrap_or(dflt);
    let title_frame = frame_of(PlaceholderKind::Title, Frame::new(w * 0.0625, 80.0, w * 0.875, 180.0));
    let body_frame = frame_of(PlaceholderKind::Body, Frame::new(w * 0.0625, 300.0, w * 0.875, size.height - 400.0));
    let prompt_of = |k: PlaceholderKind, dflt: &str| {
        tb.and_then(|l| l.placeholders().find(|o| o.placeholder == Some(k)))
            .and_then(|o| o.text_content().map(|t| t.body.text()))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| dflt.to_string())
    };
    let mut x = Xml::new();
    x.el("p:sldMaster", &root_ns(), |x| {
        x.el("p:cSld", &[], |x| {
            bg_xml(x, ctx, &theme.background.clone(), size);
            x.el("p:spTree", &[], |x| {
                group_root(x);
                let title_prompt = prompt_of(PlaceholderKind::Title, mk_themes::TITLE_PROMPT);
                let body_prompt = prompt_of(PlaceholderKind::Body, mk_themes::BODY_PROMPT);
                for (i, (kind, frame, prompt)) in [(PlaceholderKind::Title, title_frame, title_prompt.as_str()), (PlaceholderKind::Body, body_frame, body_prompt.as_str())].into_iter().enumerate() {
                    let id = i + 2;
                    x.el("p:sp", &[], |x| {
                        x.el("p:nvSpPr", &[], |x| {
                            x.empty("p:cNvPr", &[("id", id.to_string()), ("name", prompt.into())]);
                            x.el("p:cNvSpPr", &[], |x| x.empty("a:spLocks", &[("noGrp", "1".into())]));
                            x.el("p:nvPr", &[], |x| {
                                let mut a = vec![("type", ph_type(kind).to_string())];
                                if kind == PlaceholderKind::Body {
                                    a.push(("idx", "1".into()));
                                }
                                x.empty("p:ph", &a);
                            });
                        });
                        x.el("p:spPr", &[], |x| {
                            xfrm(x, "a:xfrm", u, &frame);
                            x.el("a:prstGeom", &[("prst", "rect".into())], |x| x.empty("a:avLst", &[]));
                        });
                        x.el("p:txBody", &[], |x| {
                            x.empty("a:bodyPr", &[]);
                            x.empty("a:lstStyle", &[]);
                            x.el("a:p", &[], |x| {
                                x.el("a:r", &[], |x| {
                                    x.empty("a:rPr", &[("lang", "ru-RU".into())]);
                                    x.text_el("a:t", &[], prompt);
                                });
                            });
                        });
                    });
                }
            });
        });
        clr_map(x);
        x.el("p:sldLayoutIdLst", &[], |x| {
            for (i, rid) in layout_rids.iter().enumerate() {
                x.empty("p:sldLayoutId", &[("id", (MASTER_ID + 1 + i as u32).to_string()), ("r:id", rid.clone())]);
            }
        });
        x.el("p:txStyles", &[], |x| {
            x.el("p:titleStyle", &[], |x| level_styles(x, theme, u, TextRole::Title, 1));
            x.el("p:bodyStyle", &[], |x| level_styles(x, theme, u, TextRole::Body, 9));
            x.el("p:otherStyle", &[], |x| level_styles(x, theme, u, TextRole::Label, 1));
        });
    });
    x.finish()
}

fn notes_master_xml() -> String {
    let mut x = Xml::new();
    x.el("p:notesMaster", &root_ns(), |x| {
        x.el("p:cSld", &[], |x| {
            x.el("p:bg", &[], |x| x.el("p:bgRef", &[("idx", "1001".into())], |x| x.empty("a:schemeClr", &[("val", "bg1".into())])));
            x.el("p:spTree", &[], |x| {
                group_root(x);
                notes_placeholder(x, 2, "sldImg", Some((685_800, 1_143_000, 5_486_400, 3_086_100)), None);
                notes_placeholder(x, 3, "body", Some((685_800, 4_400_550, 5_486_400, 3_600_450)), Some(""));
            });
        });
        clr_map(x);
        x.el("p:notesStyle", &[], |x| {
            x.el("a:lvl1pPr", &[("marL", "0".into()), ("algn", "l".into())], |x| {
                x.el("a:defRPr", &[("sz", "1200".into())], |x| {
                    x.el("a:solidFill", &[], |x| x.empty("a:schemeClr", &[("val", "tx1".into())]));
                    x.empty("a:latin", &[("typeface", "+mn-lt".into())]);
                });
            });
        });
    });
    x.finish()
}

fn notes_placeholder(x: &mut Xml, id: u32, ty: &str, frame: Option<(i64, i64, i64, i64)>, text: Option<&str>) {
    x.el("p:sp", &[], |x| {
        x.el("p:nvSpPr", &[], |x| {
            let name = if ty == "sldImg" { "Изображение слайда" } else { "Заметки" };
            x.empty("p:cNvPr", &[("id", id.to_string()), ("name", name.into())]);
            if ty == "sldImg" {
                x.el("p:cNvSpPr", &[], |x| x.empty("a:spLocks", &[("noGrp", "1".into()), ("noRot", "1".into()), ("noChangeAspect", "1".into())]));
            } else {
                x.el("p:cNvSpPr", &[], |x| x.empty("a:spLocks", &[("noGrp", "1".into())]));
            }
            x.el("p:nvPr", &[], |x| {
                let mut a = vec![("type", ty.to_string())];
                if ty == "body" {
                    a.push(("idx", "1".into()));
                }
                x.empty("p:ph", &a);
            });
        });
        match frame {
            Some((ox, oy, cx, cy)) => x.el("p:spPr", &[], |x| {
                x.el("a:xfrm", &[], |x| {
                    x.empty("a:off", &[("x", ox.to_string()), ("y", oy.to_string())]);
                    x.empty("a:ext", &[("cx", cx.to_string()), ("cy", cy.to_string())]);
                });
                x.el("a:prstGeom", &[("prst", "rect".into())], |x| x.empty("a:avLst", &[]));
            }),
            None => x.empty("p:spPr", &[]),
        }
        if let Some(text) = text {
            x.el("p:txBody", &[], |x| {
                x.empty("a:bodyPr", &[]);
                x.empty("a:lstStyle", &[]);
                for line in text.split('\n') {
                    x.el("a:p", &[], |x| {
                        if !line.is_empty() {
                            x.el("a:r", &[], |x| {
                                x.empty("a:rPr", &[("lang", "ru-RU".into()), ("dirty", "0".into())]);
                                x.text_el("a:t", &[], line);
                            });
                        }
                        x.empty("a:endParaRPr", &[("lang", "ru-RU".into()), ("dirty", "0".into())]);
                    });
                }
            });
        }
    });
}

fn notes_slide_xml(notes: &str, body: Option<&TextBody>) -> String {
    let mut x = Xml::new();
    x.el("p:notes", &root_ns(), |x| {
        x.el("p:cSld", &[], |x| {
            x.el("p:spTree", &[], |x| {
                group_root(x);
                notes_placeholder(x, 2, "sldImg", None, None);
                match body {
                    Some(body) => notes_body_placeholder(x, body),
                    None => notes_placeholder(x, 3, "body", None, Some(notes)),
                }
            });
        });
        x.el("p:clrMapOvr", &[], |x| x.empty("a:masterClrMapping", &[]));
    });
    x.finish()
}

/// Заметки с оформлением: у каждого куска только заданные им свойства (жирный, курсив,
/// подчёркнутый, зачёркнутый, кегль, шрифт, цвет), остальное — от образца заметок.
fn notes_body_placeholder(x: &mut Xml, body: &TextBody) {
    x.el("p:sp", &[], |x| {
        x.el("p:nvSpPr", &[], |x| {
            x.empty("p:cNvPr", &[("id", "3".to_string()), ("name", "Заметки".into())]);
            x.el("p:cNvSpPr", &[], |x| x.empty("a:spLocks", &[("noGrp", "1".into())]));
            x.el("p:nvPr", &[], |x| x.empty("p:ph", &[("type", "body".to_string()), ("idx", "1".into())]));
        });
        x.empty("p:spPr", &[]);
        x.el("p:txBody", &[], |x| {
            x.empty("a:bodyPr", &[]);
            x.empty("a:lstStyle", &[]);
            for p in &body.paragraphs {
                x.el("a:p", &[], |x| {
                    for r in p.runs.iter().filter(|r| !r.text.is_empty()) {
                        x.el("a:r", &[], |x| {
                            notes_run_props(x, &r.style);
                            x.text_el("a:t", &[], &r.text);
                        });
                    }
                    x.empty("a:endParaRPr", &[("lang", "ru-RU".into()), ("dirty", "0".into())]);
                });
            }
        });
    });
}

fn notes_run_props(x: &mut Xml, s: &CharStyle) {
    let mut attrs = vec![("lang", "ru-RU".to_string())];
    if let Some(size) = s.font_size {
        attrs.push(("sz", ((size * 100.0).round() as i64).clamp(100, 400_000).to_string()));
    }
    let bold = s.font_weight.map(|w| w >= 600).or(s.bold);
    for (key, on, yes, no) in [("b", bold, "1", "0"), ("i", s.italic, "1", "0"), ("u", s.underline, "sng", "none"), ("strike", s.strikethrough, "sngStrike", "noStrike")] {
        if let Some(on) = on {
            attrs.push((key, if on { yes } else { no }.into()));
        }
    }
    attrs.push(("dirty", "0".into()));
    if s.color.is_none() && s.font_family.is_none() {
        x.empty("a:rPr", &attrs);
        return;
    }
    x.el("a:rPr", &attrs, |x| {
        if let Some(c) = s.color {
            shapes::solid_fill(x, c, 1.0);
        }
        if let Some(f) = &s.font_family {
            let face = vec![("typeface", f.clone())];
            x.empty("a:latin", &face);
            x.empty("a:ea", &face);
            x.empty("a:cs", &face);
        }
    });
}

fn presentation_xml(u: Units, p: &Presentation, master_rid: &str, slide_rids: &[String], notes_rid: Option<&str>, theme: &Theme) -> String {
    let mut attrs = root_ns();
    attrs.push(("saveSubsetFonts", "1".into()));
    let mut x = Xml::new();
    x.el("p:presentation", &attrs, |x| {
        x.el("p:sldMasterIdLst", &[], |x| x.empty("p:sldMasterId", &[("id", MASTER_ID.to_string()), ("r:id", master_rid.into())]));
        if let Some(rid) = notes_rid {
            x.el("p:notesMasterIdLst", &[], |x| x.empty("p:notesMasterId", &[("r:id", rid.into())]));
        }
        if !slide_rids.is_empty() {
            x.el("p:sldIdLst", &[], |x| {
                for (i, rid) in slide_rids.iter().enumerate() {
                    x.empty("p:sldId", &[("id", (256 + i).to_string()), ("r:id", rid.clone())]);
                }
            });
        }
        let slide_emu = crate::pptx::units::SLIDE_EMU;
        let cx = u.to_emu(p.slide_size.width).clamp(*slide_emu.start(), *slide_emu.end());
        let cy = u.to_emu(p.slide_size.height).clamp(*slide_emu.start(), *slide_emu.end());
        x.empty("p:sldSz", &[("cx", cx.to_string()), ("cy", cy.to_string())]);
        x.empty("p:notesSz", &[("cx", "6858000".into()), ("cy", "9144000".into())]);
        x.el("p:defaultTextStyle", &[], |x| {
            let c = TextContent::new(TextRole::Body, "");
            let cascade = TextStyleCascade::new(theme, &TextContent { role: TextRole::Label, ..c });
            let rs = cascade.text_run(&TextRun::default());
            x.el("a:lvl1pPr", &[("marL", "0".into()), ("algn", align_name(TextAlign::Left).into())], |x| run_props(x, "a:defRPr", u, &rs, 1.0));
        });
        x.el("p:extLst", &[], |x| {
            // Метка единиц: по ней импорт отличает такой файл от своих старых (6350 EMU на точку).
            // `customTheme` — тема документа «Пользовательская» (из чужого файла): импорт вернёт метку.
            x.el("p:ext", &[("uri", crate::pptx::units::MK_UNITS_URI.into())], |x| {
                let mut attrs = vec![("xmlns:mk", NS_MK.to_string()), ("emuPerPoint", u.emu_per_point().to_string())];
                if theme.custom {
                    attrs.push(("customTheme", "1".to_string()));
                }
                x.empty("mk:units", &attrs)
            });
            // Последним: таблица точных цветов собрана со всех частей файла.
            if let Some(colors) = crate::pptx::file_colors::exact_table() {
                x.el("p:ext", &[("uri", crate::pptx::file_colors::MK_P3_URI.into())], |x| x.empty("mk:p3", &[("xmlns:mk", NS_MK.to_string()), ("colors", colors)]))
            }
        });
    });
    x.finish()
}

fn core_xml(title: &str) -> String {
    let mut x = Xml::new();
    x.el(
        "cp:coreProperties",
        &[
            ("xmlns:cp", "http://schemas.openxmlformats.org/package/2006/metadata/core-properties".into()),
            ("xmlns:dc", "http://purl.org/dc/elements/1.1/".into()),
            ("xmlns:dcterms", "http://purl.org/dc/terms/".into()),
            ("xmlns:dcmitype", "http://purl.org/dc/dcmitype/".into()),
            ("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance".into()),
        ],
        |x| {
            x.text_el("dc:title", &[], title);
            x.text_el("dc:creator", &[], "MyKeynote");
        },
    );
    x.finish()
}

fn app_xml(slides: usize) -> String {
    let mut x = Xml::new();
    x.el(
        "Properties",
        &[
            ("xmlns", "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties".into()),
            ("xmlns:vt", "http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes".into()),
        ],
        |x| {
            x.text_el("Application", &[], "MyKeynote");
            x.text_el("Slides", &[], &slides.to_string());
        },
    );
    x.finish()
}
