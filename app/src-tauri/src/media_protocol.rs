//! Протокол `mkmedia://localhost/<doc>/<media>`: картинки, видео и звук документа
//! для окна без перекодирования в base64. Поддерживает HTTP `Range` (206 Partial Content)
//! кусками до 4 МБ без копирования всего файла в память.
use std::borrow::Cow;

use tauri::http::{header, Method, Request, Response, StatusCode};
use tauri::{Manager, Runtime, UriSchemeContext};

use mk_core::DocId;
use mk_model::MediaId;
use mk_render::{processed_image, ImageEdit};

use crate::state::AppState;

pub const SCHEME: &str = "mkmedia";

/// Начало адреса медиафайлов документа (к нему дописывается id медиафайла).
pub fn url_prefix(doc: &DocId) -> String {
    format!("{SCHEME}://localhost/{}/", doc.0)
}

/// Длинная сторона обработанной картинки в окне: экрану больше не нужно,
/// а протяжка ползунка остаётся быстрой. Экспорт берёт исходный размер.
const WINDOW_MAX_SIDE: u32 = 2560;

/// Размер куска при отдаче потоковых медиафайлов (`bytes=0-` и крупные видео/аудио): 4 МБ.
const MEDIA_CHUNK_BYTES: usize = 4 * 1024 * 1024;

pub fn handle<R: Runtime>(ctx: UriSchemeContext<'_, R>, request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let path = request.uri().path().trim_start_matches('/');
    let Some((doc, media)) = path.split_once('/') else { return not_found() };
    // `?edit=<ключ>` — картинка после регулировок и Мгновенной альфы.
    let edit = request.uri().query().and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("edit="))).and_then(ImageEdit::from_key);
    let state = ctx.app_handle().state::<AppState>();
    let entry = state.workspace.read(&DocId(doc.to_string()), |s| s.document().media.get(&MediaId(media.to_string())).cloned()).ok().flatten();
    let found = entry.map(|e| match edit.as_ref().and_then(|ed| processed_image(&e, ed, Some(WINDOW_MAX_SIDE))) {
        Some(p) => ("image/png".to_string(), p.png),
        None => (e.info.mime.clone(), e.bytes.clone()),
    });
    let Some((mime, bytes)) = found else { return not_found() };
    let head = request.method() == Method::HEAD;
    let range_hdr = request.headers().get(header::RANGE).and_then(|v| v.to_str().ok());
    build_media_response_with_limit(&mime, &bytes, range_hdr, head, MEDIA_CHUNK_BYTES)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ByteRange {
    /// Валидный диапазон `start..=end` (включительно).
    Satisfiable(usize, usize),
    /// Синтаксически неверный или многодиапазонный заголовок — по RFC 9110 игнорируется (ответ 200).
    Ignore,
    /// Диапазон выходит за пределы файла (или файл пустой) — 416 Range Not Satisfiable.
    Unsatisfiable,
}

fn build_media_response_with_limit(mime: &str, bytes: &[u8], range_hdr: Option<&str>, head: bool, max_chunk: usize) -> Response<Cow<'static, [u8]>> {
    let total = bytes.len();
    let chunk_limit = max_chunk.max(1);
    if let Some(hdr) = range_hdr {
        match parse_byte_range(hdr, total) {
            ByteRange::Satisfiable(start, req_end) => {
                let end = req_end.min(start.saturating_add(chunk_limit - 1));
                return partial_response(mime, bytes, start, end, total, head);
            }
            ByteRange::Unsatisfiable => {
                return Response::builder()
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{total}"))
                    .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                    .body(Cow::Borrowed(&[][..]))
                    .unwrap_or_else(|_| not_found());
            }
            ByteRange::Ignore => {}
        }
    }
    if !head && total > chunk_limit && (mime.starts_with("video/") || mime.starts_with("audio/")) {
        return partial_response(mime, bytes, 0, chunk_limit - 1, total, false);
    }
    let body = if head || total == 0 { Cow::Borrowed(&[][..]) } else { Cow::Owned(bytes.to_vec()) };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, total.to_string())
        // Имя файла — хэш содержимого, ключ — вся обработка: файл по адресу не меняется никогда.
        .header(header::CACHE_CONTROL, "max-age=31536000, immutable")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(body)
        .unwrap_or_else(|_| not_found())
}

fn partial_response(mime: &str, bytes: &[u8], start: usize, end: usize, total: usize, head: bool) -> Response<Cow<'static, [u8]>> {
    let len = end - start + 1;
    let body = if head { Cow::Borrowed(&[][..]) } else { Cow::Owned(bytes[start..=end].to_vec()) };
    Response::builder()
        .status(StatusCode::PARTIAL_CONTENT)
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{total}"))
        .header(header::CONTENT_LENGTH, len.to_string())
        .header(header::CACHE_CONTROL, "max-age=31536000, immutable")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(body)
        .unwrap_or_else(|_| not_found())
}

/// Разобрать `Range: bytes=start-end` (включительно) для буфера длиной `total`.
pub(crate) fn parse_byte_range(header: &str, total: usize) -> ByteRange {
    let Some(spec) = header.trim().strip_prefix("bytes=") else {
        return ByteRange::Ignore;
    };
    // Несколько диапазонов через запятую (например `bytes=0-1,5-6`) — игнорируем по RFC 9110.
    if spec.contains(',') {
        return ByteRange::Ignore;
    }
    let Some((s, e)) = spec.trim().split_once('-') else {
        return ByteRange::Ignore;
    };
    let (s, e) = (s.trim(), e.trim());
    if s.is_empty() {
        let Ok(suffix) = e.parse::<usize>() else {
            return ByteRange::Ignore;
        };
        if suffix == 0 || total == 0 {
            return ByteRange::Unsatisfiable;
        }
        let start = total.saturating_sub(suffix);
        return ByteRange::Satisfiable(start, total - 1);
    }
    let Ok(start) = s.parse::<usize>() else {
        return ByteRange::Ignore;
    };
    if e.is_empty() {
        if total == 0 || start >= total {
            return ByteRange::Unsatisfiable;
        }
        return ByteRange::Satisfiable(start, total - 1);
    }
    let Ok(req_end) = e.parse::<usize>() else {
        return ByteRange::Ignore;
    };
    if start > req_end {
        return ByteRange::Ignore;
    }
    if total == 0 || start >= total {
        return ByteRange::Unsatisfiable;
    }
    ByteRange::Satisfiable(start, req_end.min(total - 1))
}

fn not_found() -> Response<Cow<'static, [u8]>> {
    Response::builder().status(StatusCode::NOT_FOUND).body(Cow::Borrowed(&[][..])).expect("пустой ответ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_ranges_edge_cases_and_chunking() {
        assert_eq!(parse_byte_range("bytes=0-1", 100), ByteRange::Satisfiable(0, 1));
        assert_eq!(parse_byte_range("bytes=10-", 100), ByteRange::Satisfiable(10, 99));
        assert_eq!(parse_byte_range("bytes=50-500", 100), ByteRange::Satisfiable(50, 99));
        assert_eq!(parse_byte_range("bytes=-20", 100), ByteRange::Satisfiable(80, 99));
        // Суффикс больше размера файла — весь файл.
        assert_eq!(parse_byte_range("bytes=-500", 100), ByteRange::Satisfiable(0, 99));
        // Невалидный синтаксис и инверсия start>end — игнор (ответ 200).
        assert_eq!(parse_byte_range("bytes=20-10", 100), ByteRange::Ignore);
        assert_eq!(parse_byte_range("bytes=a-b", 100), ByteRange::Ignore);
        assert_eq!(parse_byte_range("bytes=0-1,5-6", 100), ByteRange::Ignore);
        // Невыполнимые диапазоны — 416.
        assert_eq!(parse_byte_range("bytes=-0", 100), ByteRange::Unsatisfiable);
        assert_eq!(parse_byte_range("bytes=100-120", 100), ByteRange::Unsatisfiable);
        assert_eq!(parse_byte_range("bytes=0-0", 0), ByteRange::Unsatisfiable);

        // Обычный частичный запрос
        let resp = build_media_response_with_limit("video/mp4", b"0123456789", Some("bytes=2-5"), false, 1024);
        assert_eq!(resp.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(resp.headers().get(header::CONTENT_RANGE).unwrap(), "bytes 2-5/10");
        assert_eq!(resp.headers().get(header::CONTENT_LENGTH).unwrap(), "4");
        assert_eq!(resp.body().as_ref(), b"2345");

        // `bytes=0-` режется куском max_chunk с верным Content-Range
        let chunked = build_media_response_with_limit("video/mp4", b"0123456789", Some("bytes=0-"), false, 4);
        assert_eq!(chunked.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(chunked.headers().get(header::CONTENT_RANGE).unwrap(), "bytes 0-3/10");
        assert_eq!(chunked.headers().get(header::CONTENT_LENGTH).unwrap(), "4");
        assert_eq!(chunked.body().as_ref(), b"0123");

        // Крупный GET без Range для видео тоже отдаётся куском с Content-Range, без копии всего файла
        let bare_large = build_media_response_with_limit("video/mp4", b"0123456789", None, false, 4);
        assert_eq!(bare_large.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(bare_large.headers().get(header::CONTENT_RANGE).unwrap(), "bytes 0-3/10");
        assert_eq!(bare_large.body().as_ref(), b"0123");

        // `bytes=20-10`, `bytes=a-b`, `bytes=0-1,5-6` → игнор и 200
        for bad_hdr in ["bytes=20-10", "bytes=a-b", "bytes=0-1,5-6"] {
            let r = build_media_response_with_limit("video/mp4", b"0123456789", Some(bad_hdr), false, 1024);
            assert_eq!(r.status(), StatusCode::OK, "заголовок {bad_hdr} должен игнорироваться");
            assert_eq!(r.body().as_ref(), b"0123456789");
        }

        // `bytes=-0` → 416
        let zero_suffix = build_media_response_with_limit("video/mp4", b"0123456789", Some("bytes=-0"), false, 1024);
        assert_eq!(zero_suffix.status(), StatusCode::RANGE_NOT_SATISFIABLE);
        assert_eq!(zero_suffix.headers().get(header::CONTENT_RANGE).unwrap(), "bytes */10");

        // HEAD с Range → 206, заголовки есть, тело пустое
        let head_range = build_media_response_with_limit("video/mp4", b"0123456789", Some("bytes=2-5"), true, 1024);
        assert_eq!(head_range.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(head_range.headers().get(header::CONTENT_RANGE).unwrap(), "bytes 2-5/10");
        assert_eq!(head_range.headers().get(header::CONTENT_LENGTH).unwrap(), "4");
        assert!(head_range.body().is_empty());

        // Пустой файл: GET → 200 пустой, Range → 416 bytes */0
        let empty_get = build_media_response_with_limit("video/mp4", b"", None, false, 1024);
        assert_eq!(empty_get.status(), StatusCode::OK);
        assert_eq!(empty_get.headers().get(header::CONTENT_LENGTH).unwrap(), "0");
        assert!(empty_get.body().is_empty());

        let empty_range = build_media_response_with_limit("video/mp4", b"", Some("bytes=0-"), false, 1024);
        assert_eq!(empty_range.status(), StatusCode::RANGE_NOT_SATISFIABLE);
        assert_eq!(empty_range.headers().get(header::CONTENT_RANGE).unwrap(), "bytes */0");
    }
}
