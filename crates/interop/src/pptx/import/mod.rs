//! Пакет PPTX → документ.
//!
//! Порядок: презентация → мастер и тема → макеты → слайды. Стили текста
//! раскрываются по цепочке «тема → мастер → макет → фигура» в явные значения,
//! поэтому документ выглядит так же и без исходного мастера.
mod action_anim;
mod anim;
mod color;
mod fill;
mod geometry;
mod shapes;
mod table;
mod text;

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use mk_model::*;

use self::color::{ColorCx, Scheme};
use self::fill::{fill_el, fill_from, style_fill};
use self::shapes::{collect_placeholders, read_tree, Chain, Imported, PhShape};
use self::text::{parse_list, ListStyle, TextCx};
use super::export::pixel_size;
use super::package::{Package, Rel};
use super::units::Units;
use super::xml::El;
use crate::{ImportReport, InteropError};

/// Часть пакета, из которой читаются фигуры: путь, связи и цвета.
pub(crate) struct Part {
    pub path: String,
    pub rels: HashMap<String, Rel>,
    pub colors: ColorCx,
}

impl Part {
    fn new(pkg: &Package, path: &str, colors: ColorCx) -> Self {
        Self { path: path.to_string(), rels: pkg.rels(path), colors }
    }

    fn rel_of_type(&self, suffix: &str) -> Option<&Rel> {
        self.rels.values().find(|r| !r.external && r.ty.ends_with(suffix))
    }
}

pub(crate) struct Importer<'a> {
    pkg: &'a Package,
    pub u: Units,
    pub slide_width: f64,
    pub scheme: Rc<Scheme>,
    media: MediaLibrary,
    media_by_path: HashMap<String, Option<MediaId>>,
    av_by_path: HashMap<(String, bool), Option<(MediaId, Option<u64>)>>,
    report: Vec<String>,
    /// Номер слайда (с 1) для отчёта; `None` — оформление.
    slide_no: Option<usize>,
    /// Соединительные линии слайда: линия и номера фигур её концов (stCxn, endCxn).
    pub connections: Vec<(ObjectId, i64, i64)>,
    /// Файл не от MyKeynote: фигуры и блоки читаются, как их открывает Keynote.
    pub foreign: bool,
}

impl Importer<'_> {
    /// Разобранная XML-часть пакета; нет или не читается — `None`.
    pub fn part_xml(&self, path: &str) -> Option<crate::pptx::xml::El> {
        self.pkg.xml(path).ok()
    }

    /// Записать в отчёт, что не перенеслось (без повторов).
    pub fn skip(&mut self, what: &str) {
        let line = match self.slide_no {
            Some(n) => format!("Слайд {n}: {what}"),
            None => format!("Оформление: {what}"),
        };
        if !self.report.contains(&line) {
            self.report.push(line);
        }
    }

    /// Картинка из `a:blip` (векторная svgBlip — в приоритете) → медиатека.
    pub fn blip_media(&mut self, blip: &El, part: &Part) -> Option<MediaId> {
        let svg = blip
            .child("extLst")
            .and_then(|l| l.children_named("ext").find_map(|e| e.child("svgBlip")))
            .and_then(|s| s.attr("r:embed"));
        let mut ids: Vec<&str> = svg.into_iter().collect();
        if let Some(r) = blip.attr("r:embed") {
            ids.push(r);
        }
        if ids.is_empty() && blip.attr("r:link").is_some() {
            self.skip("картинка по внешней ссылке не перенесена");
            return None;
        }
        for rid in ids {
            let Some(rel) = part.rels.get(rid).filter(|r| !r.external) else { continue };
            if let Some(id) = self.media_at(&rel.target) {
                return Some(id);
            }
        }
        None
    }

    /// Свои картинки пунктов текста: номер связи части → картинка медиатеки; не нашлась — первая картинка галереи.
    pub fn resolve_bullet_blips(&mut self, text: &mut TextContent) {
        let styles = std::iter::once(&mut text.paragraph_style).chain(text.body.paragraphs.iter_mut().map(|p| &mut p.style));
        for style in styles {
            let Some(Bullet::Image { picture: picture @ BulletPicture::Custom { .. } }) = &mut style.bullet else { continue };
            let BulletPicture::Custom { media } = picture else { continue };
            let Some((path, rid)) = media.0.strip_prefix(text::BULLET_BLIP_REL).and_then(|r| r.rsplit_once('#')) else { continue };
            // Связь ищется в той части, где записан пункт: слайд, макет, мастер или презентация.
            let found = self.pkg.rels(path).get(rid).filter(|r| !r.external).map(|r| r.target.clone()).and_then(|t| self.media_at(&t));
            *picture = match found {
                Some(media) => BulletPicture::Custom { media },
                None => {
                    self.skip("картинка пункта не найдена — взята первая картинка галереи");
                    BulletPicture::Square
                }
            };
        }
    }

    fn media_at(&mut self, path: &str) -> Option<MediaId> {
        if let Some(cached) = self.media_by_path.get(path) {
            return cached.clone();
        }
        let id = match self.pkg.shared_bytes(path) {
            None => {
                self.skip("картинка не найдена в файле");
                None
            }
            Some(bytes) => match sniff_mime(&bytes) {
                Some(mime) => {
                    let size = if mime == "image/svg+xml" { None } else { pixel_size(&bytes) };
                    let id = MediaId::for_bytes(&bytes);
                    Some(self.media.insert_prehashed(id, bytes, mime, size, None))
                }
                None => {
                    let ext = path.rsplit('.').next().unwrap_or("?").to_uppercase();
                    self.skip(&format!("картинка в формате {ext} не перенесена"));
                    None
                }
            },
        };
        self.media_by_path.insert(path.to_string(), id.clone());
        id
    }

    /// Видео- или аудиофайл из пакета → медиатека (с распознанной длительностью, если есть).
    pub fn av_media_at(&mut self, path: &str, is_video: bool) -> Option<(MediaId, Option<u64>)> {
        let key = (path.to_string(), is_video);
        if let Some(cached) = self.av_by_path.get(&key) {
            return cached.clone();
        }
        let result = match self.pkg.shared_bytes(path) {
            None => {
                self.skip(if is_video { "файл видео не найден в презентации" } else { "файл аудио не найден в презентации" });
                None
            }
            Some(bytes) => {
                let probe = if is_video { probe_video(&bytes) } else { probe_audio(&bytes) };
                if let Some(p) = probe {
                    let id = MediaId::for_bytes(&bytes);
                    let id = self.media.insert_prehashed(id, bytes, p.mime, p.pixel_size, p.duration_ms);
                    Some((id, p.duration_ms))
                } else {
                    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
                    let fallback = if is_video {
                        match ext.as_str() {
                            "mp4" => Some("video/mp4"),
                            "mov" => Some("video/quicktime"),
                            "m4v" => Some("video/x-m4v"),
                            _ => None,
                        }
                    } else {
                        match ext.as_str() {
                            "m4a" => Some("audio/mp4"),
                            "mp3" => Some("audio/mpeg"),
                            "wav" => Some("audio/wav"),
                            "aac" => Some("audio/aac"),
                            "aif" | "aiff" => Some("audio/aiff"),
                            _ => None,
                        }
                    };
                    match fallback {
                        Some(mime) => {
                            let id = MediaId::for_bytes(&bytes);
                            let id = self.media.insert_prehashed(id, bytes, mime, None, None);
                            Some((id, None))
                        }
                        None => {
                            let label = if ext.is_empty() { "?".to_string() } else { ext.to_uppercase() };
                            let kind = if is_video { "видео" } else { "аудио" };
                            self.skip(&format!("{kind} в формате {label} не перенесено"));
                            None
                        }
                    }
                }
            }
        };
        self.av_by_path.insert(key, result.clone());
        result
    }

    /// Фон части (`p:cSld/p:bg`).
    fn background(&mut self, root: &El, part: &Part) -> Option<Fill> {
        let bg = root.path(&["cSld", "bg"])?;
        if let Some(pr) = bg.child("bgPr") {
            return fill_el(pr).and_then(|f| fill_from(f, self, part, &part.colors));
        }
        bg.child("bgRef").and_then(|r| style_fill(r, self, part, &part.colors))
    }
}

/// Мастер: стили текста, заполнители, украшения, фон.
struct MasterInfo {
    part: Part,
    root: El,
    title: ListStyle,
    body: ListStyle,
    other: ListStyle,
    placeholders: Vec<PhShape>,
    background: Option<Fill>,
    decorations: Vec<SlideObject>,
}

/// Макет файла и наш макет, на который он ложится.
struct LayoutInfo {
    id: LayoutId,
    master: usize,
    placeholders: Vec<PhShape>,
    background: Option<Fill>,
    decorations: Vec<SlideObject>,
    /// Заполнители, прочитанные как объекты (для макетов темы).
    placeholder_objects: Vec<SlideObject>,
    /// Первый макет файла с этим id — он и становится макетом темы.
    main: bool,
    /// Имя макета, если файл записан MyKeynote (`matchingName` = наш id).
    name: Option<String>,
    /// Скрытые заполнители из нашего расширения (файл MyKeynote).
    hidden: Option<Vec<SlideObject>>,
    guides: Vec<SlideGuide>,
}

/// Скрытые заполнители макета из расширения MyKeynote.
fn own_hidden_placeholders(root: &El) -> Option<Vec<SlideObject>> {
    let ext = root.child("extLst")?.children_named("ext").find(|e| e.attr("uri") == Some(super::common::MK_HIDDEN_PH_URI))?;
    let json = &ext.child("hiddenPlaceholders")?.text;
    // Чужой файл не раздувает макет: текст расширения не длиннее 256 КБ,
    // берутся только текстовые заполнители, по одному на роль.
    if json.len() > 256 * 1024 {
        return None;
    }
    let all: Vec<SlideObject> = serde_json::from_str(json).ok()?;
    let mut out: Vec<SlideObject> = Vec::new();
    for o in all {
        let role = matches!(o.placeholder, Some(PlaceholderKind::Title | PlaceholderKind::Subtitle | PlaceholderKind::Body));
        if role && o.text_content().is_some() && !out.iter().any(|h| h.placeholder == o.placeholder) {
            out.push(o);
        }
    }
    Some(out)
}

/// Наш id макета из `matchingName` (его пишет экспорт MyKeynote).
fn own_layout_id(root: &El) -> Option<LayoutId> {
    root.attr("matchingName").filter(|n| !n.is_empty()).map(LayoutId::from)
}

fn clr_map_override<'a>(root: &'a El) -> Option<&'a El> {
    root.path(&["clrMapOvr", "overrideClrMapping"])
}

/// Тип макета PowerPoint → наш макет.
fn layout_id(root: &El, placeholders: &[PhShape]) -> LayoutId {
    let by_type = match root.attr("type") {
        Some("title") => Some("title"),
        Some("obj" | "tx" | "twoObj" | "twoTxTwoObj" | "objTx" | "txAndObj" | "objAndTx") => Some("title-body"),
        Some("titleOnly") => Some("title-only"),
        Some("blank") => Some("blank"),
        _ => None,
    };
    let id = by_type.unwrap_or_else(|| {
        let has = |f: &dyn Fn(&str) -> bool| placeholders.iter().any(|p| f(&p.ph.ty));
        if has(&|t| t == "ctrTitle") || (has(&|t| t == "title") && has(&|t| t == "subTitle")) {
            "title"
        } else if has(&|t| t == "title") && has(&|t| matches!(t, "body" | "obj")) {
            "title-body"
        } else if has(&|t| t == "title") {
            "title-only"
        } else {
            "blank"
        }
    });
    LayoutId::from(id)
}

fn empty_list() -> ListStyle {
    ListStyle::default()
}

/// Текст заметок: абзацы через перевод строки.
fn notes_text(root: &El) -> String {
    let mut shapes = Vec::new();
    root.descendants("sp", &mut shapes);
    let body = shapes.into_iter().find(|sp| sp.path(&["nvSpPr", "nvPr", "ph"]).is_some_and(|ph| ph.attr("type") == Some("body")));
    let Some(tx) = body.and_then(|sp| sp.child("txBody")) else { return String::new() };
    let paras: Vec<String> = tx
        .children_named("p")
        .map(|p| {
            p.children
                .iter()
                .map(|r| match r.name.as_str() {
                    "r" | "fld" => r.child("t").map(|t| t.text.clone()).unwrap_or_default(),
                    "br" => "\n".to_string(),
                    _ => String::new(),
                })
                .collect()
        })
        .collect();
    paras.join("\n").trim_end().to_string()
}

/// Заметки с оформлением: заданные у кусков жирный, курсив, подчёркнутый, зачёркнутый,
/// кегль, шрифт и цвет. Без единого такого свойства — `None` (заметки простым текстом).
fn notes_body(root: &El) -> Option<TextBody> {
    let mut shapes = Vec::new();
    root.descendants("sp", &mut shapes);
    let body = shapes.into_iter().find(|sp| sp.path(&["nvSpPr", "nvPr", "ph"]).is_some_and(|ph| ph.attr("type") == Some("body")))?;
    let tx = body.child("txBody")?;
    let mut styled = false;
    let mut paragraphs: Vec<Paragraph> = tx
        .children_named("p")
        .map(|p| {
            let mut para = Paragraph::default();
            for r in &p.children {
                let (text, style) = match r.name.as_str() {
                    "r" | "fld" => (r.child("t").map(|t| t.text.clone()).unwrap_or_default(), r.child("rPr").map(notes_char_style).unwrap_or_default()),
                    "br" => ("\n".to_string(), CharStyle::default()),
                    _ => continue,
                };
                styled |= style != CharStyle::default();
                para.runs.push(TextRun { text, style, char_style_name: None });
            }
            para
        })
        .collect();
    // Как в notes_text: пустые абзацы в конце не берём.
    while paragraphs.last().is_some_and(|p| p.text().trim().is_empty()) && paragraphs.len() > 1 {
        paragraphs.pop();
    }
    styled.then_some(TextBody { paragraphs })
}

fn notes_char_style(rpr: &El) -> CharStyle {
    let flag = |k: &str| rpr.attr(k).map(|v| v == "1" || v == "true");
    CharStyle {
        bold: flag("b"),
        italic: flag("i"),
        underline: rpr.attr("u").map(|v| v != "none"),
        strikethrough: rpr.attr("strike").map(|v| v != "noStrike"),
        font_size: rpr.attr("sz").and_then(|v| v.parse::<f64>().ok()).map(|v| v / 100.0),
        font_family: rpr.child("latin").and_then(|l| l.attr("typeface")).filter(|f| !f.starts_with('+')).map(str::to_string),
        color: rpr.path(&["solidFill", "srgbClr"]).and_then(|c| c.attr("val")).and_then(|v| Color::parse(&format!("#{v}"))).map(crate::pptx::file_colors::from_file),
        ..Default::default()
    }
}

/// Настройки показа из `presProps.xml`: повтор и перезапуск по простою.
/// Переходы слайдов, как их пишет PPTX, — по прочитанным слайдам.
struct Incoming {
    /// Эффект входа в слайд.
    entering: Vec<Option<Transition>>,
    /// Слайд сам сменяется через столько миллисекунд.
    advance: Vec<Option<u32>>,
    /// Переход из нашего расширения (его PowerPoint не играет).
    own: Vec<Option<Transition>>,
    /// Номер слайда в файле — для отчёта.
    numbers: Vec<usize>,
}

/// Переход у нас — у слайда, с которого уходим: эффект входа в следующий показываемый слайд
/// и своя смена по времени. Что в показе не играет, уходит в отчёт.
fn own_transitions(imp: &mut Importer, slides: &[Arc<Slide>], incoming: Incoming, loop_show: bool) -> Vec<Option<Transition>> {
    let skipped: Vec<bool> = slides.iter().map(|s| s.skipped).collect();
    let entered_from = super::transition_order::entered_from(&skipped, loop_show);
    let left_to = super::transition_order::left_to(&skipped, loop_show);
    let mut out = Vec::with_capacity(slides.len());
    let slide_no = imp.slide_no;
    for i in 0..slides.len() {
        imp.slide_no = Some(incoming.numbers[i]);
        if incoming.entering[i].is_some() && entered_from[i].is_none() {
            imp.skip(if skipped[i] {
                "переход в пропущенный слайд в показе не играет и не перенесён"
            } else {
                "переход в первый слайд без «Повторять слайд-шоу» в показе не играет и не перенесён"
            });
        }
        if let Some(t) = &incoming.own[i] {
            out.push(Some(t.clone()));
            continue;
        }
        let trigger = match incoming.advance[i] {
            Some(delay_ms) => TransitionTrigger::Automatic { delay_ms },
            None => TransitionTrigger::OnClick,
        };
        match left_to[i].and_then(|j| incoming.entering[j].clone()) {
            Some(t) => out.push(Some(Transition { trigger, ..t })),
            None => {
                if incoming.advance[i].is_some() {
                    imp.skip("смена слайда по времени без эффекта перехода не перенесена");
                }
                out.push(None);
            }
        }
    }
    imp.slide_no = slide_no;
    out
}

/// Свои направляющие слайда или макета (`p15:sldGuideLst` PowerPoint): место в восьмых
/// долях пункта; `orient` по умолчанию «vert» (ECMA-376), горизонтальная — `orient="horz"`.
fn slide_guides(root: &El, u: &Units) -> Vec<SlideGuide> {
    let Some(list) = root.child("extLst").and_then(|l| l.children_named("ext").find(|e| e.attr("uri") == Some(super::common::SLD_GUIDE_URI))).and_then(|e| e.child("sldGuideLst")) else {
        return Vec::new();
    };
    list.children_named("guide")
        .take(1000)
        .map(|g| {
            let axis = if g.attr("orient") == Some("horz") { GuideAxis::Horizontal } else { GuideAxis::Vertical };
            let pos = g.attr_i64("pos").unwrap_or(0);
            SlideGuide { axis, position: u.from_emu((pos as f64 * super::units::EMU_PER_PT / 8.0).round() as i64) }
        })
        .collect()
}

/// Переход из расширения MyKeynote (тот, что PowerPoint не сыграет).
fn own_transition(root: &El) -> Option<Transition> {
    let ext = root.child("extLst")?.children_named("ext").find(|e| e.attr("uri") == Some(super::common::MK_TRANSITION_URI))?;
    let json = &ext.child("transition")?.text;
    if json.len() > 16 * 1024 {
        return None;
    }
    serde_json::from_str(json).ok()
}

fn read_show_settings(pkg: &Package, pres_path: &str) -> ShowSettings {
    let mut show = ShowSettings::default();
    let props = pkg.rels(pres_path).values().find(|r| r.ty.ends_with("/presProps")).and_then(|r| pkg.xml(&r.target).ok());
    if let Some(show_pr) = props.as_ref().and_then(|p| p.child("showPr")) {
        show.loop_show = show_pr.attr_bool("loop").unwrap_or(false);
        show.restart_after_idle_s = show_pr.child("kiosk").and_then(|k| k.attr_i64("restart")).filter(|ms| *ms > 0).map(|ms| (ms / 1000) as u32);
    }
    show
}

/// Наша метка единиц в `presentation.xml` (`mk:units emuPerPoint`).
fn marked_units(pres: &super::xml::El) -> Option<f64> {
    pres.child("extLst")?.children_named("ext").find(|e| e.attr("uri") == Some(crate::pptx::units::MK_UNITS_URI))?.child("units")?.attr("emuPerPoint")?.parse().ok()
}

/// Наша метка «Пользовательской темы» рядом с меткой единиц (`mk:units customTheme`).
fn marked_custom_theme(pres: &super::xml::El) -> bool {
    pres.child("extLst").and_then(|l| l.children_named("ext").find(|e| e.attr("uri") == Some(crate::pptx::units::MK_UNITS_URI))).and_then(|e| e.child("units")).and_then(|u| u.attr("customTheme")) == Some("1")
}

/// Свой файл, записанный до метки единиц: `Application` в `docProps/app.xml` — MyKeynote.
fn old_own_file(pkg: &Package) -> bool {
    let rels = pkg.rels("");
    let path = rels.values().find(|r| r.ty.ends_with("/extended-properties")).map(|r| r.target.clone()).unwrap_or_else(|| "docProps/app.xml".into());
    pkg.xml(&path).ok().and_then(|app| app.child("Application").map(|a| a.text.trim() == "MyKeynote")).unwrap_or(false)
}

fn core_title(pkg: &Package) -> Option<String> {
    let rels = pkg.rels("");
    let path = rels.values().find(|r| r.ty.ends_with("/core-properties")).map(|r| r.target.clone()).unwrap_or_else(|| "docProps/core.xml".into());
    let core = pkg.xml(&path).ok()?;
    let t = core.child("title")?.text.trim().to_string();
    (!t.is_empty()).then_some(t)
}

pub(crate) fn import(bytes: &[u8]) -> Result<(Document, ImportReport), InteropError> {
    let pkg = Package::open(bytes)?;
    let root_rels = pkg.rels("");
    let pres_path = root_rels
        .values()
        .find(|r| r.ty.ends_with("/officeDocument"))
        .map(|r| r.target.clone())
        .unwrap_or_else(|| "ppt/presentation.xml".into());
    let pres = pkg.xml(&pres_path)?;
    if pres.name != "presentation" {
        return Err(InteropError::BadFile("в файле нет презентации PowerPoint".into()));
    }
    let exact = pres.child("extLst").and_then(|l| l.children_named("ext").find(|e| e.attr("uri") == Some(crate::pptx::file_colors::MK_P3_URI))).and_then(|e| e.child("p3")).and_then(|p| p.attr("colors"));
    let _colors = crate::pptx::file_colors::read_import(exact);
    let pres_rels = pkg.rels(&pres_path);
    let size_el = pres.child("sldSz");
    let (file_cx, file_cy) = (size_el.and_then(|s| s.attr_i64("cx")).unwrap_or(12_192_000), size_el.and_then(|s| s.attr_i64("cy")).unwrap_or(6_858_000));
    // Размер вне пределов PowerPoint (битый или чужой файл) зажимается, как при экспорте.
    let slide_emu = crate::pptx::units::SLIDE_EMU;
    let (cx, cy) = (file_cx.clamp(*slide_emu.start(), *slide_emu.end()), file_cy.clamp(*slide_emu.start(), *slide_emu.end()));
    // Свой файл MyKeynote (с меткой единиц или старый) — тема и подсказки свои; чужой — как у Keynote.
    let own_file = marked_units(&pres).is_some() || old_own_file(&pkg);
    let u = Units::for_import(marked_units(&pres), old_own_file(&pkg));

    // Тема: из первого мастера.
    let master_paths: Vec<String> = pres
        .child("sldMasterIdLst")
        .map(|l| l.children_named("sldMasterId").filter_map(|m| pres_rels.get(m.attr("r:id")?).map(|r| r.target.clone())).collect())
        .unwrap_or_default();
    let theme_el = master_paths
        .first()
        .and_then(|m| pkg.rels(m).values().find(|r| r.ty.ends_with("/theme")).map(|r| r.target.clone()))
        .and_then(|p| pkg.xml(&p).ok());
    let scheme = Rc::new(theme_el.as_ref().map(Scheme::parse).unwrap_or_default());

    let mut imp = Importer { pkg: &pkg, u, slide_width: u.from_emu(cx), scheme: scheme.clone(), media: MediaLibrary::default(), media_by_path: HashMap::new(), av_by_path: HashMap::new(), report: Vec::new(), slide_no: None, connections: Vec::new(), foreign: !own_file };

    if (cx, cy) != (file_cx, file_cy) {
        let inches = |emu: i64| format!("{:.2}", emu as f64 / 914_400.0).replace('.', ",");
        imp.report.push(format!("Размер слайда {}×{} дюйма вне пределов PowerPoint (1–56 дюймов) — приведён к {}×{}", inches(file_cx), inches(file_cy), inches(cx), inches(cy)));
    }
    // После пересчёта в точки — пределы «Размера слайда» в инспекторе.
    let points = crate::pptx::units::SLIDE_POINTS;
    let (raw_w, raw_h) = (u.from_emu(cx), u.from_emu(cy));
    let slide_size = Size::new(raw_w.clamp(*points.start(), *points.end()), raw_h.clamp(*points.start(), *points.end()));
    if (slide_size.width, slide_size.height) != (raw_w, raw_h) {
        imp.report.push(format!("Размер слайда {}×{} точек вне пределов MyKeynote (100–10 000) — приведён к {}×{}", raw_w.round(), raw_h.round(), slide_size.width.round(), slide_size.height.round()));
    }
    imp.slide_width = slide_size.width;

    // Мастера
    let mut masters: Vec<MasterInfo> = Vec::new();
    let mut master_index: HashMap<String, usize> = HashMap::new();
    let load_master = |imp: &mut Importer, path: &str| -> Option<MasterInfo> {
        let root = imp.pkg.xml(path).ok()?;
        let colors = ColorCx::new(&scheme, root.child("clrMap"));
        let part = Part::new(imp.pkg, path, colors);
        let cxt = TextCx { u, scheme: &scheme, colors: &part.colors, part: &part.path };
        let styles = root.child("txStyles");
        let list = |n: &str| parse_list(styles.and_then(|s| s.child(n)), &cxt);
        let (title, body, other) = (list("titleStyle"), list("bodyStyle"), list("otherStyle"));
        let tree = root.path(&["cSld", "spTree"]).cloned().unwrap_or_default();
        let placeholders = collect_placeholders(&tree, imp, &part);
        Some(MasterInfo { part, root, title, body, other, placeholders, background: None, decorations: Vec::new() })
    };
    for path in &master_paths {
        if let Some(m) = load_master(&mut imp, path) {
            master_index.insert(path.clone(), masters.len());
            masters.push(m);
        }
    }
    // Текст вне заполнителей: p:defaultTextStyle презентации.
    let default_list = match masters.first() {
        Some(m) => parse_list(pres.child("defaultTextStyle"), &TextCx { u, scheme: &scheme, colors: &m.part.colors, part: &pres_path }),
        None => empty_list(),
    };
    for i in 0..masters.len() {
        let (part, root) = (&masters[i].part, masters[i].root.clone());
        let background = imp.background(&root, part);
        let objects = match root.path(&["cSld", "spTree"]) {
            Some(tree) => {
                let m = &masters[i];
                let chain = Chain { title: &m.title, body: &m.body, other: &m.other, default: &default_list, master: &[], layout: &[] };
                read_tree(&mut imp, part, &chain, tree)
            }
            None => Vec::new(),
        };
        masters[i].background = background;
        masters[i].decorations = decorations(objects);
    }

    // Макеты, которые используются слайдами (в порядке первого появления).
    let slide_paths: Vec<String> = pres
        .child("sldIdLst")
        .map(|l| l.children_named("sldId").filter_map(|s| pres_rels.get(s.attr("r:id")?).map(|r| r.target.clone())).collect())
        .unwrap_or_default();
    let mut layouts: Vec<LayoutInfo> = Vec::new();
    let mut layout_index: HashMap<String, usize> = HashMap::new();
    let mut slide_layout: Vec<Option<usize>> = Vec::new();
    // Макеты, записанные MyKeynote, — все и в порядке мастера (и без слайдов).
    let own_layouts: Vec<String> = master_paths
        .iter()
        .flat_map(|mp| {
            let rels = pkg.rels(mp);
            let list: Vec<String> = pkg
                .xml(mp)
                .ok()
                .and_then(|m| m.child("sldLayoutIdLst").cloned())
                .map(|l| l.children_named("sldLayoutId").filter_map(|e| rels.get(e.attr("r:id")?).map(|r| r.target.clone())).collect())
                .unwrap_or_default();
            list
        })
        .filter(|p| pkg.xml(p).ok().is_some_and(|r| own_layout_id(&r).is_some()))
        .collect();
    // Сначала макеты слайдов (по одному на слайд), потом остальные свои.
    let sources: Vec<(bool, Option<String>)> = slide_paths
        .iter()
        .map(|sp| (true, pkg.rels(sp).values().find(|r| r.ty.ends_with("/slideLayout")).map(|r| r.target.clone())))
        .chain(own_layouts.iter().map(|p| (false, Some(p.clone()))))
        .collect();
    for (for_slide, path) in sources {
        let push = |v: &mut Vec<Option<usize>>, i: Option<usize>| {
            if for_slide {
                v.push(i);
            }
        };
        let Some(path) = path else {
            push(&mut slide_layout, None);
            continue;
        };
        if let Some(&i) = layout_index.get(&path) {
            push(&mut slide_layout, Some(i));
            continue;
        }
        let Ok(root) = pkg.xml(&path) else {
            push(&mut slide_layout, None);
            continue;
        };
        let master_path = pkg.rels(&path).values().find(|r| r.ty.ends_with("/slideMaster")).map(|r| r.target.clone());
        let master = master_path.and_then(|p| master_index.get(&p).copied()).unwrap_or(0);
        let Some(m) = masters.get(master) else {
            push(&mut slide_layout, None);
            continue;
        };
        let colors = ColorCx::new(&scheme, clr_map_override(&root).or(m.root.child("clrMap")));
        let part = Part::new(&pkg, &path, colors);
        let tree = root.path(&["cSld", "spTree"]).cloned().unwrap_or_default();
        let placeholders = collect_placeholders(&tree, &imp, &part);
        let own = own_layout_id(&root);
        let name = own.as_ref().map(|_| root.path(&["cSld"]).and_then(|c| c.attr("name")).unwrap_or_default().to_string());
        let id = own.unwrap_or_else(|| layout_id(&root, &placeholders));
        let background = imp.background(&root, &part);
        let chain = Chain { title: &m.title, body: &m.body, other: &m.other, default: &default_list, master: &m.placeholders, layout: &[] };
        let objects = read_tree(&mut imp, &part, &chain, &tree);
        // Заполнители без нашего типа (дата, колонтитул) на макете не показываются.
        let (ph, decor): (Vec<_>, Vec<_>) = objects.into_iter().partition(|i| i.is_ph);
        let ph: Vec<SlideObject> = ph.into_iter().map(|i| i.obj).filter(|o| o.placeholder.is_some()).collect();
        let decor: Vec<SlideObject> = decor.into_iter().map(|i| i.obj).collect();
        let main = !layouts.iter().any(|l| l.id == id);
        layout_index.insert(path.clone(), layouts.len());
        push(&mut slide_layout, Some(layouts.len()));
        layouts.push(LayoutInfo { id, master, placeholders, background, decorations: decor, placeholder_objects: ph, main, name, hidden: own_hidden_placeholders(&root), guides: slide_guides(&root, &u) });
    }

    // Тема документа: встроенная, с палитрой, шрифтами, фоном и рамками из файла.
    let mut theme = mk_themes::default_theme();
    apply_scheme(&mut theme, &scheme, masters.first().map(|m| &m.part.colors));
    // Стили абзацев — из шрифтов файла, как стили ролей.
    theme.paragraph_styles = paragraph_styles_from_roles(&theme.text_styles);
    if let Some(m) = masters.first() {
        theme.background = m.background.clone().unwrap_or(Fill::solid(theme.palette.background));
    }
    if !own_file {
        theme.name = FOREIGN_THEME_NAME.to_string();
        theme.custom = true;
    } else {
        if let Some(name) = theme_el.as_ref().and_then(|t| t.attr("name")).filter(|n| !n.is_empty()) {
            theme.name = name.to_string();
        }
        theme.custom = marked_custom_theme(&pres);
    }
    // Тема чужого файла (и своего, сохранённого с ней): стили абзаца под английскими именами, как у Keynote.
    if theme.name == FOREIGN_THEME_NAME {
        (theme.paragraph_styles, theme.role_style_names) = pptx_paragraph_styles(&theme.text_styles);
    }
    for l in layouts.iter().filter(|l| l.main) {
        // Свой макет файла MyKeynote, которого нет во встроенной теме, — новый макет.
        if let Some(name) = l.name.as_ref().filter(|_| !theme.layouts.iter().any(|t| t.id == l.id)) {
            theme.layouts.push(Layout { id: l.id.clone(), name: name.clone(), background: None, objects: Vec::new(), hidden_placeholders: Vec::new(), guides: Vec::new() });
        }
        let Some(target) = theme.layouts.iter_mut().find(|t| t.id == l.id) else { continue };
        if let Some(hidden) = &l.hidden {
            target.hidden_placeholders = hidden.clone();
        }
        target.guides = l.guides.clone();
        if let Some(name) = l.name.as_ref().filter(|n| !n.is_empty()) {
            target.name = name.clone();
        }
        let master_decor = masters.get(l.master).map(|m| m.decorations.clone()).unwrap_or_default();
        let defaults: Vec<SlideObject> = target.placeholders().cloned().collect();
        let mut objects: Vec<SlideObject> = master_decor.into_iter().chain(l.decorations.iter().cloned()).map(fresh_id).collect();
        let mut placeholders: Vec<SlideObject> = l.placeholder_objects.iter().cloned().map(empty_placeholder).collect();
        if own_file {
            placeholders = placeholders.into_iter().map(|o| with_prompt_of(o, &defaults)).collect();
        }
        if placeholders.is_empty() {
            placeholders = defaults;
        }
        if !own_file {
            with_foreign_prompts(&mut placeholders);
        }
        objects.extend(placeholders);
        target.objects = objects;
        target.background = l.background.clone();
    }
    // Порядок макетов файла MyKeynote — как в мастере.
    if !own_layouts.is_empty() {
        let order: Vec<LayoutId> = own_layouts.iter().filter_map(|p| layout_index.get(p).map(|&i| layouts[i].id.clone())).collect();
        theme.layouts.sort_by_key(|l| order.iter().position(|o| *o == l.id).unwrap_or(usize::MAX));
    }
    let theme_layout_bg: HashMap<LayoutId, Option<Fill>> = theme.layouts.iter().map(|l| (l.id.clone(), l.background.clone())).collect();

    // Слайды
    let comment_authors = super::comments::FileAuthors::read(&pkg, &pres_path);
    let mut slides = Vec::new();
    // Переходы в PPTX — эффект входа в слайд; к слайду, с которого уходим, их переносит `own_transitions`.
    let mut entering = Vec::new();
    let mut advance = Vec::new();
    let mut own = Vec::new();
    let mut numbers = Vec::new();
    for (n, path) in slide_paths.iter().enumerate() {
        imp.slide_no = Some(n + 1);
        let Ok(root) = pkg.xml(path) else {
            imp.skip("слайд повреждён и пропущен");
            continue;
        };
        let layout = slide_layout.get(n).copied().flatten().and_then(|i| layouts.get(i));
        let master = layout.and_then(|l| masters.get(l.master)).or(masters.first());
        let master_map = master.and_then(|m| m.root.child("clrMap"));
        let colors = ColorCx::new(&scheme, clr_map_override(&root).or(master_map));
        let part = Part::new(&pkg, path, colors);
        let mut slide = Slide::new(layout.map(|l| l.id.clone()).unwrap_or_else(|| LayoutId::from("blank")));
        slide.skipped = root.attr_bool("show") == Some(false);
        slide.guides = slide_guides(&root, &u);

        // Фон: свой; иначе фон неосновного макета, если он отличается от темы.
        slide.background = imp.background(&root, &part);
        if slide.background.is_none() {
            if let Some(l) = layout.filter(|l| !l.main) {
                if l.background != theme_layout_bg.get(&l.id).cloned().flatten() && l.background.is_some() {
                    slide.background = l.background.clone();
                }
            }
        }

        // Украшения неосновного макета (и его мастера) — закреплёнными объектами.
        if let Some(l) = layout.filter(|l| !l.main) {
            let master_decor = masters.get(l.master).filter(|_| l.master != 0).map(|m| m.decorations.clone()).unwrap_or_default();
            for mut o in master_decor.into_iter().chain(l.decorations.iter().cloned()).map(fresh_id) {
                o.locked = true;
                slide.objects.push(o);
            }
        }

        let empty: Vec<PhShape> = Vec::new();
        let (title, body, other) = match master {
            Some(m) => (&m.title, &m.body, &m.other),
            None => (&default_list, &default_list, &default_list),
        };
        let chain = Chain {
            title,
            body,
            other,
            default: &default_list,
            master: master.map(|m| m.placeholders.as_slice()).unwrap_or(&empty),
            layout: layout.map(|l| l.placeholders.as_slice()).unwrap_or(&empty),
        };
        let objects: Vec<Imported> = match root.path(&["cSld", "spTree"]) {
            Some(tree) => read_tree(&mut imp, &part, &chain, tree),
            None => Vec::new(),
        };
        let mut by_spid = HashMap::new();
        for i in objects {
            for id in i.spid.into_iter().chain(i.inner_spids.iter().copied()) {
                by_spid.insert(id, i.obj.id.clone());
            }
            slide.objects.push(i.obj);
        }
        for (line, start, end) in std::mem::take(&mut imp.connections) {
            if let (Some(a), Some(b)) = (by_spid.get(&start), by_spid.get(&end)) {
                if a != b && *a != line && *b != line {
                    shapes::connect_line(&mut slide.objects, &line, LineConnection::new(a.clone(), b.clone()));
                }
            }
        }
        slide.comments = super::comments::read_slide(&pkg, path, &comment_authors, &u, &slide, &by_spid);
        entering.push(anim::read_transition(&mut imp, &root));
        advance.push(anim::read_advance(&root));
        own.push(own_transition(&root));
        numbers.push(n + 1);
        slide.builds = anim::read_builds(&mut imp, &root, &by_spid, slide_size, &mut slide.objects);
        if let Some(notes) = part.rel_of_type("/notesSlide").and_then(|r| pkg.xml(&r.target).ok()) {
            slide.notes = notes_text(&notes);
            slide.notes_body = notes_body(&notes).filter(|b| b.text() == slide.notes);
        }
        slides.push(Arc::new(slide));
    }

    if !own_file {
        for slide in &mut slides {
            shapes::fit_text_boxes(&mut Arc::make_mut(slide).objects, &theme, slide_size.width);
        }
    }
    let show = read_show_settings(&pkg, &pres_path);
    let transitions = own_transitions(&mut imp, &slides, Incoming { entering, advance, own, numbers }, show.loop_show);
    for (slide, t) in slides.iter_mut().zip(transitions) {
        Arc::make_mut(slide).transition = t;
    }
    let comment_colors = comment_authors.colors(&slides, own_file);
    let presentation = Presentation {
        title: core_title(&pkg).unwrap_or_else(|| "Без названия".into()),
        slide_size,
        theme: Arc::new(theme),
        slides,
        show,
        view: ViewSettings::default(),
        comment_colors,
        recording: None,
        locale: Default::default(), formula_moment: Default::default(), stock_quotes: Default::default(),
    };
    let report = ImportReport { slide_count: presentation.slides.len() as u32, skipped: imp.report };
    Ok((Document { presentation, media: imp.media }, report))
}

fn decorations(objects: Vec<Imported>) -> Vec<SlideObject> {
    objects.into_iter().filter(|i| !i.is_ph).map(|i| i.obj).collect()
}

fn fresh_id(mut o: SlideObject) -> SlideObject {
    o.id = ObjectId::random();
    o
}

/// Подсказка заполнителя («Заголовок слайда») — из того же заполнителя встроенной темы:
/// холст редактора показывает её, пока заполнитель слайда пуст.
fn with_prompt_of(mut o: SlideObject, defaults: &[SlideObject]) -> SlideObject {
    let prompt = defaults.iter().find(|d| d.placeholder == o.placeholder).and_then(|d| d.text_content()).map(|t| t.body.text());
    if let (Some(prompt), Some(t)) = (prompt, o.text_content_mut()) {
        t.body = TextBody::plain(&prompt);
    }
    o
}

/// Название темы чужого PPTX, как у Keynote 14.
pub(crate) const FOREIGN_THEME_NAME: &str = "Пользовательская тема";
/// Подсказка пустого заголовка и основного текста макета чужого PPTX, как у Keynote 14.
pub(crate) const FOREIGN_PROMPT: &str = "Нажмите дважды";

/// Подсказки макета чужого PPTX, как у Keynote 14: первый заголовок и первый подзаголовок
/// или текст макета — «Нажмите дважды», остальные текстовые заполнители пустые.
fn with_foreign_prompts(placeholders: &mut [SlideObject]) {
    let (mut title, mut body) = (false, false);
    for o in placeholders.iter_mut() {
        let prompt = match o.placeholder {
            Some(PlaceholderKind::Title) if !title => {
                title = true;
                FOREIGN_PROMPT
            }
            Some(PlaceholderKind::Subtitle | PlaceholderKind::Body) if !body => {
                body = true;
                FOREIGN_PROMPT
            }
            Some(PlaceholderKind::Title | PlaceholderKind::Subtitle | PlaceholderKind::Body) => "",
            _ => continue,
        };
        if let Some(t) = o.text_content_mut() {
            t.body = TextBody::plain(prompt);
        }
    }
}

/// Заполнитель макета без текста файла, со стилями первого абзаца.
fn empty_placeholder(mut o: SlideObject) -> SlideObject {
    o.id = ObjectId::random();
    if let Some(t) = o.text_content_mut() {
        if let Some(first) = t.body.paragraphs.first().cloned() {
            if t.paragraph_style == ParagraphStyle::default() {
                t.paragraph_style = first.style.clone();
            }
            if let Some(r) = first.runs.first() {
                t.char_style = t.char_style.merged(&r.style);
            }
        }
        t.body = TextBody::plain("");
    }
    o
}

/// Палитра и шрифты темы из файла.
fn apply_scheme(theme: &mut Theme, scheme: &Scheme, colors: Option<&ColorCx>) {
    let pick = |name: &str| colors.and_then(|c| c.colors.get(name).copied()).or_else(|| scheme.colors.get(name).copied()).map(crate::pptx::file_colors::from_file);
    if let Some(c) = pick("bg1").or_else(|| pick("lt1")) {
        theme.palette.background = c;
    }
    if let Some(c) = pick("tx1").or_else(|| pick("dk1")) {
        theme.palette.text = c;
    }
    let accents: Vec<Color> = (1..=6).filter_map(|i| pick(&format!("accent{i}"))).collect();
    if !accents.is_empty() {
        theme.palette.accents = accents;
    }
    let styles = &mut theme.text_styles;
    if let Some(f) = &scheme.minor_font {
        for s in [&mut styles.default, &mut styles.subtitle, &mut styles.body, &mut styles.caption, &mut styles.label, &mut styles.text_box] {
            s.char_style.font_family = Some(f.clone());
        }
    }
    if let Some(f) = &scheme.major_font {
        styles.title.char_style.font_family = Some(f.clone());
    }
}
