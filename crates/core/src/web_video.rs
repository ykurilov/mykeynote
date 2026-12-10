//! Подготовка «Видео из интернета» (YouTube / Vimeo): строгий разбор URL,
//! безопасная загрузка названия и постера через официальный oEmbed (без SSRF),
//! потоковое ограничение размера ответа, блокировка несуществующего ролика
//! («Не удалось найти видео.» как в Keynote 14.5) и мягкая работа в офлайне.
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use mk_model::{
    clamp_web_video_meta, is_allowed_thumbnail_url, parse_web_video_url, MediaInfo, ParsedWebVideo,
    WebVideoProvider,
};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{prepare_picture, CoreError, PreparedPicture};

/// Поколение активного предпросмотра веб-видео (для отмены устаревшего `curl`).
static PREVIEW_GEN: AtomicU64 = AtomicU64::new(0);
/// `(поколение, pid)` запущенного `curl` предпросмотра; очищается строго до `child.wait()`.
static ACTIVE_PREVIEW: Mutex<Option<(u64, u32)>> = Mutex::new(None);

/// Максимум байт для тела ответа oEmbed JSON (256 КБ).
const MAX_OEMBED_BYTES: usize = 256 * 1024;
/// Максимум байт для скачанного постера (5 МБ).
const MAX_POSTER_BYTES: usize = 5 * 1024 * 1024;
/// Максимум байт, отводимый на HTTP-заголовки при `curl -i` (32 КБ).
const MAX_HEADER_BYTES: usize = 32 * 1024;

/// Сообщение Keynote 14.5 при попытке вставить несуществующее или скрытое видео.
pub const WEB_VIDEO_NOT_FOUND_MSG: &str = "Не удалось найти видео.";

/// Результат подготовки веб-видео на стороне ядра (до вставки в документ).
pub struct PreparedWebVideoRaw {
    pub parsed: ParsedWebVideo,
    pub title: Option<String>,
    pub author: Option<String>,
    pub poster: Option<PreparedPicture>,
    pub pixel_size: Option<(u32, u32)>,
    pub offline: bool,
}

/// Результат подготовки веб-видео после записи постера в медиатеку документа.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PreparedWebVideo {
    pub url: String,
    pub provider: WebVideoProvider,
    pub video_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub start_sec: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub poster: Option<MediaInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pixel_size: Option<(u32, u32)>,
    pub offline: bool,
}

/// Предпросмотр веб-видео для окна «Добавление видео из интернета» без записи в документ.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WebVideoPreview {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub author: Option<String>,
    /// Data-URL миниатюры (`data:image/jpeg;base64,...`) — совместим со строгим CSP (`img-src data:`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub poster_data_url: Option<String>,
    pub offline: bool,
}

#[derive(Deserialize)]
struct OEmbedResponse {
    title: Option<String>,
    author_name: Option<String>,
    thumbnail_url: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

#[derive(Debug, PartialEq, Eq)]
enum HttpFetch {
    Ok(Vec<u8>),
    /// Сервер ответил 400/401/403/404/410: сеть есть, но видео не найдено или недоступно.
    NotFound,
    /// Нет сети, таймаут, 5xx или превышен лимит размера.
    Offline,
}

#[derive(Default)]
struct ParsedOEmbed {
    title: Option<String>,
    author: Option<String>,
    pixel_size: Option<(u32, u32)>,
    thumb_url: Option<String>,
}

/// Разобрать oEmbed JSON с ограничением длины `title` и `author` до `MAX_WEB_VIDEO_META_CHARS`.
fn parse_oembed_metadata(body: &[u8]) -> ParsedOEmbed {
    let Ok(meta) = serde_json::from_slice::<OEmbedResponse>(body) else {
        return ParsedOEmbed::default();
    };
    let title = meta.title.as_deref().and_then(clamp_web_video_meta);
    let author = meta.author_name.as_deref().and_then(clamp_web_video_meta);
    let pixel_size = match (meta.width, meta.height) {
        (Some(w), Some(h)) if w > 0 && h > 0 && w <= 16_384 && h <= 16_384 => Some((w, h)),
        _ => None,
    };
    let thumb_url = meta.thumbnail_url.filter(|u| is_allowed_thumbnail_url(u));
    ParsedOEmbed { title, author, pixel_size, thumb_url }
}

/// Начать новое поколение предпросмотра и немедленно завершить предыдущий запущенный `curl`.
fn begin_preview_generation() -> u64 {
    let gen = PREVIEW_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let mut guard = ACTIVE_PREVIEW.lock();
    if let Some((old_gen, pid)) = *guard {
        if old_gen < gen {
            // Убиваем под мьютексом, пока владелец не прошёл `clear_preview_pid` и не вызвал `child.wait()`.
            kill_pid(pid);
            *guard = None;
        }
    }
    gen
}

fn register_preview_pid(gen: u64, pid: u32) -> bool {
    let mut guard = ACTIVE_PREVIEW.lock();
    if PREVIEW_GEN.load(Ordering::SeqCst) != gen {
        return false;
    }
    if let Some((old_gen, old_pid)) = guard.replace((gen, pid)) {
        if old_gen < gen {
            kill_pid(old_pid);
        }
    }
    true
}

fn clear_preview_pid(gen: u64, pid: u32) {
    let mut guard = ACTIVE_PREVIEW.lock();
    if *guard == Some((gen, pid)) {
        *guard = None;
    }
}

fn kill_pid(pid: u32) {
    #[cfg(unix)]
    if let Ok(p) = i32::try_from(pid) {
        if p > 0 {
            // Безопасно: `ACTIVE_PREVIEW` очищается до `child.wait()`, так что PID ещё принадлежит
            // нашему дочернему процессу и не может быть повторно выдан ОС другому процессу.
            unsafe {
                libc::kill(p, libc::SIGKILL);
            }
        }
    }
    #[cfg(not(unix))]
    let _ = pid;
}

/// Снимает PID из `ACTIVE_PREVIEW` при выходе из области видимости (в том числе при панике).
struct PreviewPidGuard(Option<(u64, u32)>);

impl Drop for PreviewPidGuard {
    fn drop(&mut self) {
        if let Some((gen, pid)) = self.0.take() {
            clear_preview_pid(gen, pid);
        }
    }
}

/// Разобрать ссылку YouTube/Vimeo и (если есть сеть) скачать название и постер.
/// - Если видео не существует / недоступно (HTTP 400/401/403/404/410 от oEmbed) — возвращает
///   ошибку `Не удалось найти видео.`, как в Keynote 14.5.
/// - Если нет сети или хост временно не отвечает — не падает: возвращает проверенный URL и `offline: true`.
pub fn fetch_web_video_metadata(raw_url: &str) -> Result<PreparedWebVideoRaw, CoreError> {
    fetch_web_video_metadata_inner(raw_url, None)
}

fn fetch_web_video_metadata_inner(raw_url: &str, preview_gen: Option<u64>) -> Result<PreparedWebVideoRaw, CoreError> {
    let parsed = parse_web_video_url(raw_url).map_err(|e| CoreError::Invalid(e.to_string()))?;

    let mut title = None;
    let mut author = None;
    let mut pixel_size = None;
    let mut thumb_url = None;
    let mut got_network = false;

    match https_get_no_redirect(&parsed.oembed_url(), MAX_OEMBED_BYTES, preview_gen) {
        HttpFetch::Ok(body) => {
            got_network = true;
            let meta = parse_oembed_metadata(&body);
            title = meta.title;
            author = meta.author;
            pixel_size = meta.pixel_size;
            thumb_url = meta.thumb_url;
        }
        HttpFetch::NotFound => {
            return Err(CoreError::Invalid(WEB_VIDEO_NOT_FOUND_MSG.into()));
        }
        HttpFetch::Offline => {}
    }

    let poster_url = thumb_url.or_else(|| parsed.fallback_thumbnail_url());
    let mut poster = None;
    if let Some(url) = poster_url.filter(|u| is_allowed_thumbnail_url(u)) {
        if let HttpFetch::Ok(bytes) = https_get_no_redirect(&url, MAX_POSTER_BYTES, preview_gen) {
            got_network = true;
            if let Ok(pic) = prepare_picture(bytes) {
                if pixel_size.is_none() {
                    pixel_size = pic.pixel_size;
                }
                poster = Some(pic);
            }
        }
    }

    Ok(PreparedWebVideoRaw { parsed, title, author, poster, pixel_size, offline: !got_network })
}

/// Загрузить предпросмотр (миниатюру data-URL, название и автора) для окна ввода ссылки без записи в документ.
/// При новом вызове немедленно отменяет ещё идущий `curl` предыдущего предпросмотра.
pub fn preview_web_video(raw_url: &str) -> Result<WebVideoPreview, CoreError> {
    let gen = begin_preview_generation();
    let raw = fetch_web_video_metadata_inner(raw_url, Some(gen))?;
    let poster_data_url = raw.poster.map(|p| format!("data:{};base64,{}", p.mime, encode_base64(&p.bytes)));
    Ok(WebVideoPreview {
        title: raw.title,
        author: raw.author,
        poster_data_url,
        offline: raw.offline,
    })
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// Безопасный HTTPS GET без редиректов (исключает SSRF-перенаправления на локальные адреса),
/// с `-q` (без `~/.curlrc`), `-g` (без глоббинга URL), таймаутами и потоковым лимитом байт.
/// Вызывается только из `spawn_blocking`, никогда не на главной/IPC-нити Tauri.
fn https_get_no_redirect(url: &str, max_body_bytes: usize, preview_gen: Option<u64>) -> HttpFetch {
    if !url.starts_with("https://") {
        return HttpFetch::Offline;
    }
    if preview_gen.is_some_and(|g| PREVIEW_GEN.load(Ordering::SeqCst) != g) {
        return HttpFetch::Offline;
    }
    let mut child = match Command::new("curl")
        .args([
            "-q",
            "-g",
            "-sS",
            "-i",
            "--proto",
            "=https",
            "--max-redirs",
            "0",
            "--connect-timeout",
            "3",
            "--max-time",
            "5",
            "--max-filesize",
            &max_body_bytes.to_string(),
            "--",
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return HttpFetch::Offline,
    };

    let pid = child.id();
    let pid_guard = match preview_gen {
        Some(g) => {
            if !register_preview_pid(g, pid) {
                let _ = child.kill();
                let _ = child.wait();
                return HttpFetch::Offline;
            }
            PreviewPidGuard(Some((g, pid)))
        }
        None => PreviewPidGuard(None),
    };

    let total_cap = max_body_bytes.saturating_add(MAX_HEADER_BYTES);
    let read_res = match child.stdout.take() {
        Some(stdout) => read_limited(stdout, total_cap),
        None => Err(()),
    };

    // Всегда снимаем PID с учёта до `kill`/`wait`, чтобы исключить гонку с повторным использованием PID.
    drop(pid_guard);

    let raw = match read_res {
        Ok(buf) => buf,
        Err(()) => {
            let _ = child.kill();
            let _ = child.wait();
            return HttpFetch::Offline;
        }
    };

    let status = match child.wait() {
        Ok(s) => s,
        Err(_) => return HttpFetch::Offline,
    };
    if !status.success() {
        return HttpFetch::Offline;
    }

    parse_http_response(&raw, max_body_bytes)
}

/// Потоково читает из `reader` не более `limit` байт; при превышении сразу возвращает `Err(())`.
fn read_limited<R: Read>(reader: R, limit: usize) -> Result<Vec<u8>, ()> {
    let mut buf = Vec::new();
    let mut limited = reader.take(limit.saturating_add(1) as u64);
    if limited.read_to_end(&mut buf).is_err() {
        return Err(());
    }
    if buf.len() > limit {
        return Err(());
    }
    Ok(buf)
}

/// Разбирает сырой HTTP-ответ (`curl -i`): выделяет код ответа и тело с проверкой лимита.
fn parse_http_response(raw: &[u8], max_body_bytes: usize) -> HttpFetch {
    let Some(split) = raw.windows(4).position(|w| w == b"\r\n\r\n") else {
        return HttpFetch::Offline;
    };
    let head = &raw[..split];
    let body = &raw[split + 4..];
    let first_line = head.split(|&b| b == b'\n').next().unwrap_or_default();
    let Ok(line_str) = std::str::from_utf8(first_line) else {
        return HttpFetch::Offline;
    };
    let mut parts = line_str.trim().split_whitespace();
    let Some(proto) = parts.next() else {
        return HttpFetch::Offline;
    };
    if !proto.starts_with("HTTP/") {
        return HttpFetch::Offline;
    }
    let Some(code) = parts.next().and_then(|s| s.parse::<u16>().ok()) else {
        return HttpFetch::Offline;
    };
    match code {
        200 => {
            if body.len() > max_body_bytes {
                HttpFetch::Offline
            } else {
                HttpFetch::Ok(body.to_vec())
            }
        }
        400 | 401 | 403 | 404 | 410 => HttpFetch::NotFound,
        _ => HttpFetch::Offline,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_disallowed_url_without_touching_network() {
        let err = fetch_web_video_metadata("https://evil.example/watch?v=dQw4w9WgXcQ").err().unwrap();
        assert!(err.to_string().contains("YouTube") || err.to_string().contains("Vimeo"));
    }

    #[test]
    fn read_limited_cuts_off_oversized_stream() {
        let small = b"hello world";
        assert_eq!(read_limited(&small[..], 16).unwrap(), small);
        assert!(read_limited(&small[..], 5).is_err());
    }

    #[test]
    fn parse_http_response_distinguishes_ok_not_found_and_offline() {
        let ok = b"HTTP/2 200 \r\ncontent-type: application/json\r\n\r\n{\"title\":\"Demo\"}";
        assert_eq!(parse_http_response(ok, 1024), HttpFetch::Ok(b"{\"title\":\"Demo\"}".to_vec()));

        let not_found = b"HTTP/2 404 \r\ncontent-type: text/plain\r\n\r\nNot Found";
        assert_eq!(parse_http_response(not_found, 1024), HttpFetch::NotFound);

        let bad_req = b"HTTP/1.1 400 Bad Request\r\n\r\nBad Request";
        assert_eq!(parse_http_response(bad_req, 1024), HttpFetch::NotFound);

        let forbidden = b"HTTP/2 403 \r\n\r\nForbidden";
        assert_eq!(parse_http_response(forbidden, 1024), HttpFetch::NotFound);

        let server_err = b"HTTP/2 503 \r\n\r\nService Unavailable";
        assert_eq!(parse_http_response(server_err, 1024), HttpFetch::Offline);

        let too_big = b"HTTP/2 200 \r\n\r\n1234567890";
        assert_eq!(parse_http_response(too_big, 5), HttpFetch::Offline);
    }

    #[test]
    fn parse_oembed_metadata_clamps_long_title_and_author_utf8_safely() {
        let long_title = format!("  {}  ", "Я".repeat(450));
        let long_author = format!("  {}  ", "Автор ".repeat(100));
        let body = serde_json::json!({
            "title": long_title,
            "author_name": long_author,
            "width": 1280,
            "height": 720,
            "thumbnail_url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg"
        });
        let parsed = parse_oembed_metadata(body.to_string().as_bytes());
        assert_eq!(parsed.title.as_deref().unwrap().chars().count(), mk_model::MAX_WEB_VIDEO_META_CHARS);
        assert!(parsed.author.as_deref().unwrap().chars().count() <= mk_model::MAX_WEB_VIDEO_META_CHARS);
        assert!(parsed.author.as_deref().unwrap().chars().count() >= mk_model::MAX_WEB_VIDEO_META_CHARS - 1);
        assert_eq!(parsed.pixel_size, Some((1280, 720)));
        assert_eq!(parsed.thumb_url.as_deref(), Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg"));
    }

    #[cfg(unix)]
    #[test]
    fn begin_preview_generation_cancels_active_preview_process() {
        let g1 = begin_preview_generation();
        let mut child = Command::new("sleep").arg("30").spawn().expect("spawn sleep");
        let pid = child.id();
        assert!(register_preview_pid(g1, pid));

        let g2 = begin_preview_generation();
        assert!(g2 > g1);
        // После отмены запись уже снята, а процесс завершён сигналом.
        clear_preview_pid(g1, pid);
        let status = child.wait().expect("wait cancelled child");
        assert!(!status.success(), "отменённый дочерний процесс должен завершиться сигналом");
    }
}
