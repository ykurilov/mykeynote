//! Комментарии-стикеры в PPTX.
//!
//! Пишем классический вид PowerPoint: авторы — `ppt/commentAuthors.xml` (`p:cmAuthor`, авторский
//! цвет — `clrIdx`, номер в списке цветов Keynote), стикеры слайда — `ppt/comments/commentN.xml`
//! (`p:cm`, место — в восьмых долях пункта). Привязку к объекту PowerPoint в этом виде не хранит:
//! стикер стоит у левого верхнего угла объекта, а id объекта уходит в наше расширение.
//! Читаем и его, и современный вид PowerPoint 365 (`p188:cm` и `ppt/authors.xml`).

use std::collections::HashMap;

use mk_model::{AuthorColor, CommentColor, CommentId, ObjectId, Slide, SlideComment};

use super::common::{NS_MK, NS_P};
use super::package::{Package, PackageWriter, Rels};
use super::units::{Units, EMU_PER_PT};
use super::xml::{El, Xml};

/// Наше расширение `p:cm`: id фигуры, к которой прикреплён стикер.
const MK_COMMENT_URI: &str = "{6F1C2B7E-4D3A-4E5B-9C8D-7A6B5C4D3E37}";
const CT_COMMENTS: &str = "application/vnd.openxmlformats-officedocument.presentationml.comments+xml";
const CT_AUTHORS: &str = "application/vnd.openxmlformats-officedocument.presentationml.commentAuthors+xml";
const REL_COMMENTS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments";
const REL_AUTHORS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/commentAuthors";

/// Защита от патологических файлов: стикеров на слайд и байт текста стикера.
const MAX_SLIDE_COMMENTS: usize = 200;
/// Половина свободного стикера слайда (450 × 262,5 пт, как у Keynote 14 и в `CommentLayer.tsx`): у нас его точка —
/// центр стикера, а в PPTX — левый верхний угол (так Keynote ставит стикер из `p:pos`, пара pA, 04.12).
const STICKER_HALF: (f64, f64) = (225.0, 131.25);
const MAX_TEXT_BYTES: usize = 64 * 1024;

/// Цвета в порядке подменю «Авторский цвет» Keynote: номер — `clrIdx`.
const COLORS: [CommentColor; 10] = [
    CommentColor::Yellow,
    CommentColor::Green,
    CommentColor::Blue,
    CommentColor::Pink,
    CommentColor::Purple,
    CommentColor::Turquoise,
    CommentColor::Orange,
    CommentColor::Red,
    CommentColor::Brown,
    CommentColor::BlueGray,
];

/// Авторы комментариев документа на время экспорта: номер автора и число его стикеров.
#[derive(Default)]
pub(crate) struct CommentAuthors {
    list: Vec<(String, u32)>,
}

impl CommentAuthors {
    fn index(&mut self, name: &str) -> (usize, u32) {
        let i = self.list.iter().position(|(n, _)| n == name).unwrap_or_else(|| {
            self.list.push((name.to_string(), 0));
            self.list.len() - 1
        });
        self.list[i].1 += 1;
        (i, self.list[i].1)
    }

    /// `ppt/commentAuthors.xml` и связь к нему из презентации, если стикеры были.
    pub fn write(&self, pkg: &mut PackageWriter, pres_rels: &mut Rels, colors: &[AuthorColor]) {
        if self.list.is_empty() {
            return;
        }
        let mut x = Xml::new();
        x.el("p:cmAuthorLst", &[("xmlns:p", NS_P.into())], |x| {
            for (i, (name, last)) in self.list.iter().enumerate() {
                let color = colors.iter().find(|c| &c.author == name).map(|c| c.color).unwrap_or_default();
                let clr = COLORS.iter().position(|c| *c == color).unwrap_or(0);
                x.empty("p:cmAuthor", &[("id", i.to_string()), ("name", name.clone()), ("initials", initials(name)), ("lastIdx", last.to_string()), ("clrIdx", clr.to_string())]);
            }
        });
        pkg.add_xml("ppt/commentAuthors.xml", CT_AUTHORS, x.finish());
        pres_rels.add(REL_AUTHORS, "commentAuthors.xml");
    }
}

/// Первые буквы первых двух слов имени, заглавными.
fn initials(name: &str) -> String {
    name.split_whitespace().take(2).filter_map(|w| w.chars().next()).flat_map(char::to_uppercase).collect()
}

/// Стикеры слайда `n` → `ppt/comments/comment{n}.xml` и связь к нему от слайда.
/// `spids` — номера фигур слайда в файле.
pub(crate) fn write_slide(pkg: &mut PackageWriter, rels: &mut Rels, authors: &mut CommentAuthors, slide: &Slide, n: usize, spids: &HashMap<ObjectId, u32>) {
    if slide.comments.is_empty() {
        return;
    }
    let mut x = Xml::new();
    x.el("p:cmLst", &[("xmlns:p", NS_P.into())], |x| {
        for c in &slide.comments {
            let (author, idx) = authors.index(&c.author);
            // Стикер объекта стоит у его левого верхнего угла (у вложенного в группу — по своему месту).
            let at = c.object.as_ref().and_then(|id| slide.object(id)).map(|o| (o.frame.x, o.frame.y)).unwrap_or((c.x - STICKER_HALF.0, c.y - STICKER_HALF.1));
            let eighths = |v: f64| (v * 8.0).round() as i64;
            let mut attrs = vec![("authorId", author.to_string())];
            // `dt` необязателен: пустое или неразборчивое время не пишем — иначе PowerPoint просит восстановить файл.
            attrs.extend(local_time(&c.created, mk_model::local_offset).map(|dt| ("dt", dt)));
            attrs.push(("idx", idx.to_string()));
            x.el("p:cm", &attrs, |x| {
                x.empty("p:pos", &[("x", eighths(at.0).to_string()), ("y", eighths(at.1).to_string())]);
                x.text_el("p:text", &[], &c.text);
                if let Some(spid) = c.object.as_ref().and_then(|id| spids.get(id)) {
                    x.el("p:extLst", &[], |x| {
                        x.el("p:ext", &[("uri", MK_COMMENT_URI.into())], |x| {
                            x.empty("mk:anchor", &[("xmlns:mk", NS_MK.into()), ("spid", spid.to_string())]);
                        });
                    });
                }
            });
        }
    });
    let path = format!("ppt/comments/comment{n}.xml");
    pkg.add_xml(&path, CT_COMMENTS, x.finish());
    rels.add(REL_COMMENTS, &format!("../comments/comment{n}.xml"));
}

/// Цвета, которыми Keynote 14 красит авторов чужого PPTX: по порядку списка авторов, по кругу;
/// `clrIdx` файла он не читает (сверено 04.12).
const KEYNOTE_IMPORT_COLORS: [CommentColor; 7] = [
    CommentColor::Blue,
    CommentColor::Purple,
    CommentColor::Green,
    CommentColor::Orange,
    CommentColor::Red,
    CommentColor::Brown,
    CommentColor::Turquoise,
];

/// Автор файла: имя и `clrIdx` (у современных авторов его нет).
struct FileAuthor {
    name: String,
    clr: Option<usize>,
}

/// Авторы файла в порядке списков: классические по номеру, современные по GUID.
pub(crate) struct FileAuthors {
    list: Vec<FileAuthor>,
    legacy: HashMap<String, usize>,
    modern: HashMap<String, usize>,
}

impl FileAuthors {
    pub fn read(pkg: &Package, pres_path: &str) -> Self {
        let mut me = Self { list: Vec::new(), legacy: HashMap::new(), modern: HashMap::new() };
        let mut rels: Vec<_> = pkg.rels(pres_path).into_iter().collect();
        rels.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, r) in rels {
            let modern = r.ty.ends_with("/authors");
            if !modern && !r.ty.ends_with("/commentAuthors") {
                continue;
            }
            let Ok(root) = pkg.xml(&r.target) else { continue };
            for a in root.children_named(if modern { "author" } else { "cmAuthor" }) {
                let (Some(id), Some(name)) = (a.attr("id"), a.attr("name")) else { continue };
                let clr = if modern { None } else { a.attr_i64("clrIdx").map(|i| i.rem_euclid(COLORS.len() as i64) as usize) };
                let i = me.list.iter().position(|f| f.name == name).unwrap_or_else(|| {
                    me.list.push(FileAuthor { name: name.to_string(), clr });
                    me.list.len() - 1
                });
                if modern { &mut me.modern } else { &mut me.legacy }.insert(id.to_string(), i);
            }
        }
        me
    }

    fn name(&self, ids: &HashMap<String, usize>, id: Option<&str>) -> String {
        id.and_then(|id| ids.get(id)).map(|&i| self.list[i].name.clone()).unwrap_or_default()
    }

    /// Авторские цвета тех, у кого стикеры есть. Свой файл — по `clrIdx` (жёлтый не пишем: он и так
    /// по умолчанию); чужой — как у Keynote, по порядку авторов.
    pub fn colors(&self, slides: &[std::sync::Arc<Slide>], own_file: bool) -> Vec<AuthorColor> {
        let mut out: Vec<AuthorColor> = Vec::new();
        for (i, a) in self.list.iter().enumerate() {
            let color = if own_file { a.clr.map(|c| COLORS[c]) } else { Some(KEYNOTE_IMPORT_COLORS[i % KEYNOTE_IMPORT_COLORS.len()]) };
            let Some(color) = color.filter(|c| *c != CommentColor::Yellow) else { continue };
            if slides.iter().any(|s| s.comments.iter().any(|c| c.author == a.name)) {
                out.push(AuthorColor { author: a.name.clone(), color });
            }
        }
        out.sort_by(|a, b| a.author.cmp(&b.author));
        out
    }
}

/// Стикеры слайда из всех его частей комментариев. `by_spid` — объект по номеру фигуры файла.
pub(crate) fn read_slide(pkg: &Package, slide_path: &str, authors: &FileAuthors, u: &Units, slide: &Slide, by_spid: &HashMap<i64, ObjectId>) -> Vec<SlideComment> {
    let mut out = Vec::new();
    let mut rels: Vec<_> = pkg.rels(slide_path).into_iter().filter(|(_, r)| r.ty.ends_with("/comments") && !r.external).collect();
    rels.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, r) in rels {
        let Ok(root) = pkg.xml(&r.target) else { continue };
        for cm in root.children_named("cm") {
            if out.len() >= MAX_SLIDE_COMMENTS {
                return out;
            }
            if cm.child("text").is_some() {
                legacy_comment(cm, authors, u, slide, by_spid, &mut out);
            } else {
                modern_comment(cm, authors, u, slide, by_spid, &mut out);
            }
        }
    }
    out
}

fn legacy_comment(cm: &El, authors: &FileAuthors, u: &Units, slide: &Slide, by_spid: &HashMap<i64, ObjectId>, out: &mut Vec<SlideComment>) {
    let author = authors.name(&authors.legacy, cm.attr("authorId"));
    let pos = cm.child("pos");
    let point = |name: &str| u.from_emu((pos.and_then(|p| p.attr_i64(name)).unwrap_or(0) as f64 * EMU_PER_PT / 8.0).round() as i64);
    let object = cm
        .child("extLst")
        .and_then(|l| l.children_named("ext").find(|e| e.attr("uri") == Some(MK_COMMENT_URI)))
        .and_then(|e| e.child("anchor"))
        .and_then(|a| a.attr_i64("spid"))
        .and_then(|spid| by_spid.get(&spid))
        .filter(|id| slide.find_object(id).is_some())
        .cloned();
    let text = cm.child("text").map(|t| t.text.clone()).unwrap_or_default();
    let (x, y) = free_center(object.is_none(), point("x"), point("y"));
    out.push(comment(author, from_local_time(cm.attr("dt").unwrap_or_default(), mk_model::local_offset), text, object, x, y));
}

/// `p188:cm`: привязка — первая фигура из `ac:deMkLst`/`ac:txMkLst`, место — EMU от её угла
/// (без фигуры — от угла слайда); ответы `p188:reply` — стикерами там же.
fn modern_comment(cm: &El, authors: &FileAuthors, u: &Units, slide: &Slide, by_spid: &HashMap<i64, ObjectId>, out: &mut Vec<SlideComment>) {
    let mut marks = Vec::new();
    for list in cm.children.iter().filter(|c| c.name == "deMkLst" || c.name == "txMkLst") {
        list.descendants("spMk", &mut marks);
    }
    let object = marks.iter().filter_map(|m| m.attr_i64("id")).find_map(|spid| by_spid.get(&spid)).filter(|id| slide.find_object(id).is_some()).cloned();
    let origin = object.as_ref().and_then(|id| slide.find_object(id)).map(|o| (o.frame.x, o.frame.y)).unwrap_or((0.0, 0.0));
    let pos = cm.child("pos");
    let x = origin.0 + u.from_emu(pos.and_then(|p| p.attr_i64("x")).unwrap_or(0));
    let y = origin.1 + u.from_emu(pos.and_then(|p| p.attr_i64("y")).unwrap_or(0));
    let (x, y) = free_center(object.is_none(), x, y);
    let author = |el: &El| authors.name(&authors.modern, el.attr("authorId"));
    out.push(comment(author(cm), utc(cm.attr("created").unwrap_or_default()), body_text(cm), object.clone(), x, y));
    for reply in cm.child("replyLst").into_iter().flat_map(|l| l.children_named("reply")) {
        if out.len() >= MAX_SLIDE_COMMENTS {
            break;
        }
        out.push(comment(author(reply), utc(reply.attr("created").unwrap_or_default()), body_text(reply), object.clone(), x, y));
    }
}

/// Свободный стикер: из левого верхнего угла файла — в центр; стикер объекта остаётся у угла объекта.
fn free_center(free: bool, x: f64, y: f64) -> (f64, f64) {
    if free {
        (x + STICKER_HALF.0, y + STICKER_HALF.1)
    } else {
        (x, y)
    }
}

/// Текст `txBody`: абзацы через перевод строки.
fn body_text(el: &El) -> String {
    let Some(body) = el.child("txBody") else { return String::new() };
    body.children_named("p")
        .map(|p| {
            let mut runs = Vec::new();
            p.descendants("t", &mut runs);
            runs.iter().map(|t| t.text.as_str()).collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn comment(author: String, created: String, mut text: String, object: Option<ObjectId>, x: f64, y: f64) -> SlideComment {
    if text.len() > MAX_TEXT_BYTES {
        let mut end = MAX_TEXT_BYTES;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    SlideComment { id: CommentId::random(), author, created, text, object, x, y }
}

/// Время современного стикера (`p188:cm created`): без часового пояса — всемирное, дописываем `Z`.
fn utc(dt: &str) -> String {
    let dt = dt.trim();
    match parse_time(dt) {
        Some(t) if t.zone.is_none() => format!("{dt}Z"),
        _ => dt.to_string(),
    }
}

/// Время классического стикера (`p:cm dt`) — местное, без пояса: так пишет PowerPoint и так читает Keynote 14
/// (пояс в `dt` он не замечает, сверено 04.12). `offset` — сдвиг местного времени от всемирного в секундах.
/// Неразборчивое или пустое время — `None`.
fn local_time(created: &str, offset: impl Fn(i64) -> i64) -> Option<String> {
    let t = parse_time(created.trim())?;
    let utc = t.secs - t.zone.unwrap_or(0);
    Some(format_time(utc + offset(utc), &t.fraction, ""))
}

/// Местное время файла (`dt`) — во всемирное с `Z`; время с поясом пересчитывается по нему.
fn from_local_time(dt: &str, offset: impl Fn(i64) -> i64) -> String {
    let dt = dt.trim();
    match parse_time(dt) {
        Some(t) => {
            let utc = match t.zone {
                Some(zone) => t.secs - zone,
                // Сдвиг берётся на сам момент: местное минус сдвиг, уточнённый по найденному всемирному.
                None => t.secs - offset(t.secs - offset(t.secs)),
            };
            format_time(utc, &t.fraction, "Z")
        }
        None => dt.to_string(),
    }
}

/// Разобранное время `ГГГГ-ММ-ДДTчч:мм:сс[.доли][Z|±чч:мм]`: секунды от 1970 по часам записи, доли и пояс в секундах.
struct FileTime {
    secs: i64,
    fraction: String,
    zone: Option<i64>,
}

fn parse_time(dt: &str) -> Option<FileTime> {
    let (date, time) = dt.split_once('T')?;
    let mut d = date.splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, mo, day) = (d.next()??, d.next()??, d.next()??);
    let (clock, zone) = if let Some(c) = time.strip_suffix('Z') {
        (c, Some(0))
    } else if let Some(i) = time.rfind(['+', '-']) {
        let (h, m) = time[i + 1..].split_once(':').unwrap_or((&time[i + 1..], "0"));
        let z = h.parse::<i64>().ok()? * 3600 + m.parse::<i64>().ok()? * 60;
        (&time[..i], Some(if time[i..].starts_with('-') { -z } else { z }))
    } else {
        (time, None)
    };
    let (hms, fraction) = clock.split_once('.').map(|(a, f)| (a, format!(".{f}"))).unwrap_or((clock, String::new()));
    let mut t = hms.splitn(3, ':').map(|p| p.parse::<i64>().ok());
    let (h, mi, sec) = (t.next()??, t.next()??, t.next().flatten().unwrap_or(0));
    if !(1..=12).contains(&mo) || !(1..=31).contains(&day) || fraction[fraction.len().min(1)..].bytes().any(|b| !b.is_ascii_digit()) {
        return None;
    }
    Some(FileTime { secs: days_from_civil(y, mo, day) * 86_400 + h * 3600 + mi * 60 + sec, fraction, zone })
}

fn format_time(secs: i64, fraction: &str, suffix: &str) -> String {
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}{fraction}{suffix}", rest / 3600, rest / 60 % 60, rest % 60)
}

/// Дни от 1970-01-01 по григорианскому календарю (алгоритм Хиннанта).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_take_two_words() {
        assert_eq!(initials("Yury Kurilov"), "YK");
        assert_eq!(initials("анна мария петрова"), "АМ");
        assert_eq!(initials(""), "");
    }

    #[test]
    fn modern_time_without_zone_is_utc() {
        assert_eq!(utc("2021-03-01T09:30:00.123"), "2021-03-01T09:30:00.123Z");
        assert_eq!(utc("2021-03-01T09:30:00Z"), "2021-03-01T09:30:00Z");
        assert_eq!(utc("2021-03-01T09:30:00+03:00"), "2021-03-01T09:30:00+03:00");
        assert_eq!(utc(""), "");
    }

    #[test]
    fn legacy_time_is_local_both_ways() {
        let wita = |_| 8 * 3600;
        assert_eq!(local_time("2026-12-03T20:15:00.250Z", wita).as_deref(), Some("2026-12-04T04:15:00.250"));
        assert_eq!(local_time("2026-12-31T20:00:00+03:00", wita).as_deref(), Some("2027-01-01T01:00:00"));
        assert_eq!((local_time("", wita), local_time("вчера", wita)), (None, None));
        assert_eq!(from_local_time("2026-12-04T04:15:00.250", wita), "2026-12-03T20:15:00.250Z");
        assert_eq!(from_local_time("2024-03-01T07:00:00", wita), "2024-02-29T23:00:00Z");
        assert_eq!(from_local_time("2021-03-01T09:30:00Z", wita), "2021-03-01T09:30:00Z");
        assert_eq!(from_local_time("2021-03-01T09:30:00-02:30", wita), "2021-03-01T12:00:00Z");
        assert_eq!(from_local_time("вчера", wita), "вчера");
        assert_eq!(from_local_time("", wita), "");
        assert_eq!(local_time("1969-12-31T23:59:59Z", |_| 0).as_deref(), Some("1969-12-31T23:59:59"));
    }
}
