//! Разбор комментариев (`TSWP.CommentInfoArchive` / `TSD.CommentStorageArchive` /
//! `TSK.AnnotationAuthorArchive`) и заголовков/подписей объектов
//! (`TSD.DrawableArchive` поля 10–13 → `type=633`/`634`).

use mk_model::{
    CommentId, ObjectId, ObjectTitle, Paragraph, SlideComment, SlideObject, TextContent, TextRole,
    TextRun, TitlePosition,
};

use super::import::Importer;
use super::shapes::parse_geometry;
use super::text::read_text_content;
use super::types::*;
use super::wire::ProtoMsg;

/// Сдвиг эпохи Apple Cocoa Reference Date (`2001-01-01T00:00:00Z`) от Unix epoch (`1970-01-01`).
const COCOA_EPOCH_OFFSET_SECS: i64 = 978_307_200;
/// Допустимые границы Unix-времени (0001-01-01..9999-12-31 UTC).
const MIN_UNIX_SECS: i64 = -62_135_596_800;
const MAX_UNIX_SECS: i64 = 253_402_300_799;

/// Максимум комментариев на один слайд (защита от патологических файлов).
pub(crate) const MAX_SLIDE_COMMENTS: usize = 200;
/// Максимум длины текста одного комментария (64 КБ UTF-8).
const MAX_COMMENT_BYTES: usize = 64 * 1024;

fn clamp_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

/// Данные `TSD.CommentStorageArchive` (`type = 3056`).
struct ParsedCommentStorage {
    text: String,
    author: String,
    created: String,
}

fn parse_comment_storage(imp: &mut Importer<'_>, storage_id: u64) -> Option<ParsedCommentStorage> {
    let obj = imp.archive.get(storage_id)?;
    if obj.msg_type != TSD_COMMENT_STORAGE {
        return None;
    }
    let msg = &obj.msg;
    let text = clamp_utf8(msg.str(1).unwrap_or(""), MAX_COMMENT_BYTES);
    let created = msg
        .msg(2)
        .and_then(|d| d.f64(1))
        .and_then(cocoa_secs_to_iso8601)
        .unwrap_or_default();
    let author = msg
        .ref_id(3)
        .and_then(|aid| imp.archive.get(aid))
        .filter(|a| a.msg_type == TSK_ANNOTATION_AUTHOR)
        .and_then(|a| a.msg.str(1))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| clamp_utf8(s, 256))
        .unwrap_or_else(|| "Автор".to_string());
    if !msg.repeated_ref_ids(4).is_empty() {
        imp.skip("ответы на комментарии не поддерживаются и не перенесены");
    }
    Some(ParsedCommentStorage { text, author, created })
}

/// Перевести секунды от Apple Cocoa Reference Date (`2001-01-01T00:00:00Z`) в ISO 8601 UTC.
pub(crate) fn cocoa_secs_to_iso8601(cocoa_secs: f64) -> Option<String> {
    if !cocoa_secs.is_finite() {
        return None;
    }
    let unix_f = cocoa_secs.floor() + COCOA_EPOCH_OFFSET_SECS as f64;
    if unix_f < MIN_UNIX_SECS as f64 || unix_f > MAX_UNIX_SECS as f64 {
        return None;
    }
    let unix = unix_f as i64;
    let days = unix.div_euclid(86_400);
    let secs_of_day = unix.rem_euclid(86_400);
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;
    let (year, month, day) = civil_from_days(days);
    Some(format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"))
}

/// Алгоритм Говарда Хиннанта: количество дней от 1970-01-01 → `(year, month, day)`.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = y + i64::from(m <= 2);
    (year, m as u32, d as u32)
}

/// Импортировать свободный комментарий слайда (`TSWP.CommentInfoArchive`, `type = 2014`).
pub(crate) fn import_free_comment(
    imp: &mut Importer<'_>,
    comment_info: &ProtoMsg,
    offset: (f64, f64),
) -> Option<SlideComment> {
    if !imp.claim_comment_slot() {
        return None;
    }
    let shape_info = comment_info.msg(1)?;
    let geom = shape_info
        .msg(1)
        .and_then(|s| s.msg(1))
        .and_then(|d| d.msg(1))
        .map(|g| parse_geometry(&g, offset))?;
    // В Keynote геометрия стикера задаёт левый верхний угол и размер; в MyKeynote `(x, y)` —
    // центр жёлтого стикера (см. `CommentLayer.tsx` / `comments.css`).
    let cx = geom.frame.x + geom.frame.width / 2.0;
    let cy = geom.frame.y + geom.frame.height / 2.0;

    let body_text = shape_info
        .ref_id(4)
        .or_else(|| shape_info.ref_id(2))
        .and_then(|sid| read_text_content(imp, sid, TextRole::Caption, &Default::default()))
        .map(|tc| tc.body.text())
        .unwrap_or_default();

    let storage = comment_info
        .ref_id(2)
        .and_then(|cid| parse_comment_storage(imp, cid));

    let (text, author, created) = match storage {
        Some(st) => {
            let text = if !body_text.is_empty() {
                clamp_utf8(&body_text, MAX_COMMENT_BYTES)
            } else {
                st.text
            };
            (text, st.author, st.created)
        }
        None => (clamp_utf8(&body_text, MAX_COMMENT_BYTES), "Автор".to_string(), String::new()),
    };

    Some(SlideComment {
        id: CommentId::random(),
        author,
        created,
        text,
        object: None,
        x: cx,
        y: cy,
    })
}

/// Импортировать комментарий, прикреплённый к объекту (`TSD.DrawableArchive` поле `6`).
pub(crate) fn import_object_comment(
    imp: &mut Importer<'_>,
    comment_storage_id: u64,
    object_id: ObjectId,
    x: f64,
    y: f64,
) -> Option<SlideComment> {
    if !imp.claim_comment_slot() {
        return None;
    }
    let st = parse_comment_storage(imp, comment_storage_id)?;
    Some(SlideComment {
        id: CommentId::random(),
        author: st.author,
        created: st.created,
        text: st.text,
        object: Some(object_id),
        x,
        y,
    })
}

/// Применить к объекту заголовок, подпись и объектный комментарий из `TSD.DrawableArchive`.
///
/// Вызывается для каждого импортированного объекта слайда (фигура, текст, картинка, видео,
/// аудио, группа, таблица, диаграмма). Уже заданный `obj.title` (например, из модели таблицы
/// или диаграммы) не перезаписывается.
pub(crate) fn apply_drawable_extras(
    imp: &mut Importer<'_>,
    drawable: &ProtoMsg,
    obj: &mut SlideObject,
    comments: Option<&mut Vec<SlideComment>>,
) {
    // 1) Объектный комментарий (`DrawableArchive.comment`, поле 6 → `TSD.CommentStorageArchive`).
    if let Some(comment_id) = drawable.ref_id(6) {
        if let Some(comments) = comments {
            if comments.len() < MAX_SLIDE_COMMENTS {
                if let Some(c) = import_object_comment(
                    imp,
                    comment_id,
                    obj.id.clone(),
                    obj.frame.x,
                    obj.frame.y,
                ) {
                    comments.push(c);
                }
            } else {
                imp.skip("превышен предел числа комментариев на слайде — часть не перенесена");
            }
        } else {
            imp.theme_comments_skipped = true;
            imp.skip("комментарии в макетах не поддерживаются и не перенесены");
        }
    }

    // 2) Заголовок объекта (`DrawableArchive.title`, поле 10; `title_hidden`, поле 12).
    if obj.title.is_none() && !drawable.bool(12).unwrap_or(false) {
        if let Some(tid) = drawable.ref_id(10) {
            if let Some((text, position)) = parse_caption_or_title(imp, tid, "Заголовок") {
                obj.title = Some(ObjectTitle { text, position });
            }
        }
    }

    // 3) Подпись объекта (`DrawableArchive.caption`, поле 11; `caption_hidden`, поле 13).
    // Подпись галереи уже решена при её разборе (режим подписи, текст видимого кадра).
    if obj.caption.is_none() && !drawable.bool(13).unwrap_or(false) && !matches!(obj.content, mk_model::ObjectContent::Gallery(_)) {
        if let Some(cid) = drawable.ref_id(11) {
            if let Some((text, _)) = parse_caption_or_title(imp, cid, "Подпись") {
                obj.caption = Some(text);
            }
        }
    }
}

/// Разобрать `TSD.CaptionOrTitleInfoArchive` (`type = 633`).
/// Возвращает `None` для пустой заглушки `type = 3097`.
fn parse_caption_or_title(
    imp: &mut Importer<'_>,
    id: u64,
    default_placeholder: &str,
) -> Option<(TextContent, TitlePosition)> {
    let entry = imp.archive.get(id)?;
    if entry.msg_type == TSD_EMPTY_CAPTION || entry.msg_type != TSD_CAPTION_OR_TITLE {
        return None;
    }
    let shape_info = entry.msg.msg(1)?;
    let style = shape_info
        .msg(1)
        .and_then(|sh| sh.ref_id(2))
        .map(|sid| imp.shape_style(sid))
        .unwrap_or_default();
    let storage_id = shape_info.ref_id(4).or_else(|| shape_info.ref_id(2));
    let mut text = storage_id
        .and_then(|sid| read_text_content(imp, sid, TextRole::Caption, &style.text_props))
        .unwrap_or_else(|| mk_model::object_label_text(default_placeholder));

    // Если в Keynote пользователь включил заголовок/подпись, не меняя текст по умолчанию,
    // `TSWP.StorageArchive` не содержит поля 3 (пустая строка), а на слайде показывается
    // «Заголовок» / «Подпись» стилем объекта.
    if text.body.text().is_empty() {
        if let Some(p) = text.body.paragraphs.first_mut() {
            if let Some(r) = p.runs.first_mut() {
                r.text = default_placeholder.to_string();
            } else {
                p.runs.push(TextRun {
                    text: default_placeholder.to_string(),
                    style: Default::default(),
                    char_style_name: None,
                });
            }
        } else {
            text.body.paragraphs.push(Paragraph::plain(default_placeholder));
        }
    }

    // `TSD.CaptionPositionArchive` (`type = 634`, поле 2):
    // в живом Keynote 14.5: `(1=7, 2=1)` — сверху, `(1=1, 2=7)` — снизу.
    let position = entry
        .msg
        .ref_id(2)
        .and_then(|pid| imp.archive.get(pid))
        .filter(|p| p.msg_type == TSD_CAPTION_POSITION)
        .map(|p| {
            if p.msg.u32(1) == Some(1) {
                TitlePosition::Bottom
            } else {
                TitlePosition::Top
            }
        })
        .unwrap_or(TitlePosition::Top);

    Some((text, position))
}
