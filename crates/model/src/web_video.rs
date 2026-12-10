//! Разбор и строгая проверка URL для «Видео из интернета» (YouTube и Vimeo).
//!
//! Безопасность: допускаются только точно перечисленные хосты YouTube и Vimeo;
//! `embed_url` всегда собирается с нуля из проверенного идентификатора видео
//! и никогда не пропускает произвольную пользовательскую строку в `iframe.src`.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{MediaId, Stroke};

/// Разрешённый видеохостинг для «Видео из интернета».
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum WebVideoProvider {
    YouTube,
    Vimeo,
}

fn default_true() -> bool {
    true
}

fn deserialize_clamped_meta<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: Option<String> = Option::deserialize(deserializer)?;
    Ok(raw.as_deref().and_then(clamp_web_video_meta))
}

impl WebVideoProvider {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::YouTube => "YouTube",
            Self::Vimeo => "Vimeo",
        }
    }
}

/// Видео из интернета (YouTube / Vimeo) на слайде, как в Keynote 14.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WebVideoObject {
    /// Канонический URL видео (`https://www.youtube.com/watch?v=...` или `https://vimeo.com/...`).
    pub url: String,
    pub provider: WebVideoProvider,
    /// Проверенный идентификатор ролика (11 символов YouTube или цифры Vimeo).
    pub video_id: String,
    /// Необязательный хэш доступа для скрытых роликов Vimeo (`[0-9a-f]{6,20}`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hash: Option<String>,
    /// Время старта из ссылки (`t`/`start`), секунды.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub start_sec: Option<u32>,
    /// Название ролика (из oEmbed или заданное вручную).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_clamped_meta")]
    #[ts(optional)]
    pub title: Option<String>,
    /// Автор / канал ролика (из oEmbed `author_name`).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_clamped_meta")]
    #[ts(optional)]
    pub author: Option<String>,
    /// Локально сохранённый постер в медиатеке (для офлайн-показа, миниатюр, PDF и PPTX).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub poster: Option<MediaId>,
    /// Обрамление (вкладка «Стиль»).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stroke: Option<Stroke>,
    /// «Загружать видео по нажатию» (в Keynote 14 по умолчанию включено).
    #[serde(default = "default_true")]
    pub load_on_click: bool,
    /// Описание (alt для PDF и агента).
    #[serde(default)]
    pub description: String,
}

impl WebVideoObject {
    /// Создать объект из проверенного разобранного URL.
    pub fn from_parsed(p: ParsedWebVideo) -> Self {
        Self {
            url: p.canonical_url,
            provider: p.provider,
            video_id: p.video_id,
            hash: p.hash,
            start_sec: p.start_sec,
            title: None,
            author: None,
            poster: None,
            stroke: None,
            load_on_click: true,
            description: String::new(),
        }
    }

    /// Безопасный URL встраивания (`youtube-nocookie.com` или `player.vimeo.com`).
    /// Повторно проверяет идентификатор, чтобы даже подправленный файл не подсунул чужой адрес.
    pub fn safe_embed_url(&self, autoplay: bool) -> Option<String> {
        build_embed_url(self.provider, &self.video_id, self.hash.as_deref(), self.start_sec, autoplay)
    }
}

/// Результат строгой проверки пользовательской ссылки.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedWebVideo {
    pub provider: WebVideoProvider,
    pub video_id: String,
    pub hash: Option<String>,
    pub start_sec: Option<u32>,
    pub canonical_url: String,
    pub embed_url: String,
}

impl ParsedWebVideo {
    /// Официальный HTTPS-адрес oEmbed для получения названия и ссылки на постер.
    pub fn oembed_url(&self) -> String {
        match self.provider {
            WebVideoProvider::YouTube => {
                format!("https://www.youtube.com/oembed?url=https://www.youtube.com/watch?v={}&format=json", self.video_id)
            }
            WebVideoProvider::Vimeo => match &self.hash {
                Some(h) => format!("https://vimeo.com/api/oembed.json?url=https://vimeo.com/{}/{}", self.video_id, h),
                None => format!("https://vimeo.com/api/oembed.json?url=https://vimeo.com/{}", self.video_id),
            },
        }
    }

    /// Запасной официальный адрес постера YouTube (без oEmbed).
    pub fn fallback_thumbnail_url(&self) -> Option<String> {
        match self.provider {
            WebVideoProvider::YouTube => Some(format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", self.video_id)),
            WebVideoProvider::Vimeo => None,
        }
    }
}

/// Ошибка разбора ссылки на веб-видео.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WebVideoUrlError {
    #[error("Вы не ввели действительный URL-адрес видео на YouTube или Vimeo.")]
    InvalidUrl,
}

/// Максимальный сдвиг начала ролика (24 часа).
const MAX_START_SEC: u32 = 86_400;

/// Максимальная длина названия и автора веб-видео (в символах Юникода).
pub const MAX_WEB_VIDEO_META_CHARS: usize = 300;

/// Обрезать пробелы по краям и ограничить длину метаданных веб-видео (`title`, `author`).
pub fn clamp_web_video_meta(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let clamped: String = trimmed.chars().take(MAX_WEB_VIDEO_META_CHARS).collect();
    let cleaned = clamped.trim_end();
    (!cleaned.is_empty()).then(|| cleaned.to_string())
}

/// Строго разобрать пользовательскую ссылку YouTube или Vimeo.
pub fn parse_web_video_url(raw: &str) -> Result<ParsedWebVideo, WebVideoUrlError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(WebVideoUrlError::InvalidUrl);
    }

    let rest = if let Some(r) = strip_scheme_ci(trimmed, "https://") {
        r
    } else if let Some(r) = strip_scheme_ci(trimmed, "http://") {
        r
    } else {
        return Err(WebVideoUrlError::InvalidUrl);
    };

    // Отделить authority от пути/query/fragment.
    let (authority, path_and_more) = match rest.find(['/', '?', '#']) {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };

    // Запретить userinfo (`user@host`), порты (`host:8080`) и пустой хост.
    if authority.is_empty() || authority.contains('@') || authority.contains(':') || authority.contains('\\') {
        return Err(WebVideoUrlError::InvalidUrl);
    }
    let host = authority.to_ascii_lowercase();

    // Отделить fragment и query от path.
    let before_hash = path_and_more.split('#').next().unwrap_or("");
    let (path, query) = match before_hash.split_once('?') {
        Some((p, q)) => (p, q),
        None => (before_hash, ""),
    };
    if path.contains('\\') || path.contains("..") {
        return Err(WebVideoUrlError::InvalidUrl);
    }
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();

    match host.as_str() {
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "youtube-nocookie.com" | "www.youtube-nocookie.com" => {
            let id = match segments.as_slice() {
                ["watch"] => query_param(query, "v"),
                ["embed", id] | ["shorts", id] | ["live", id] => Some(*id),
                _ => None,
            }
            .filter(|id| is_valid_youtube_id(id))
            .ok_or(WebVideoUrlError::InvalidUrl)?;

            let start_sec = query_param(query, "t")
                .or_else(|| query_param(query, "start"))
                .and_then(parse_time_seconds);
            let canonical_url = match start_sec {
                Some(s) => format!("https://www.youtube.com/watch?v={id}&t={s}s"),
                None => format!("https://www.youtube.com/watch?v={id}"),
            };
            let embed_url = build_embed_url(WebVideoProvider::YouTube, id, None, start_sec, false)
                .ok_or(WebVideoUrlError::InvalidUrl)?;
            Ok(ParsedWebVideo {
                provider: WebVideoProvider::YouTube,
                video_id: id.to_string(),
                hash: None,
                start_sec,
                canonical_url,
                embed_url,
            })
        }
        "youtu.be" => {
            let id = match segments.as_slice() {
                [id] => Some(*id),
                _ => None,
            }
            .filter(|id| is_valid_youtube_id(id))
            .ok_or(WebVideoUrlError::InvalidUrl)?;

            let start_sec = query_param(query, "t")
                .or_else(|| query_param(query, "start"))
                .and_then(parse_time_seconds);
            let canonical_url = match start_sec {
                Some(s) => format!("https://www.youtube.com/watch?v={id}&t={s}s"),
                None => format!("https://www.youtube.com/watch?v={id}"),
            };
            let embed_url = build_embed_url(WebVideoProvider::YouTube, id, None, start_sec, false)
                .ok_or(WebVideoUrlError::InvalidUrl)?;
            Ok(ParsedWebVideo {
                provider: WebVideoProvider::YouTube,
                video_id: id.to_string(),
                hash: None,
                start_sec,
                canonical_url,
                embed_url,
            })
        }
        "vimeo.com" | "www.vimeo.com" => {
            let (id, path_hash) = match segments.as_slice() {
                [id] => (*id, None),
                ["video", id] => (*id, None),
                [id, h] => (*id, Some(*h)),
                ["channels", _, id] => (*id, None),
                ["groups", _, "videos", id] => (*id, None),
                ["manage", "videos", id] => (*id, None),
                ["manage", "videos", id, h] => (*id, Some(*h)),
                _ => return Err(WebVideoUrlError::InvalidUrl),
            };
            if !is_valid_vimeo_id(id) {
                return Err(WebVideoUrlError::InvalidUrl);
            }
            let hash = match path_hash.or_else(|| query_param(query, "h")) {
                Some(h) if is_valid_vimeo_hash(h) => Some(h.to_string()),
                Some(_) => return Err(WebVideoUrlError::InvalidUrl),
                None => None,
            };
            let canonical_url = match &hash {
                Some(h) => format!("https://vimeo.com/{id}/{h}"),
                None => format!("https://vimeo.com/{id}"),
            };
            let embed_url = build_embed_url(WebVideoProvider::Vimeo, id, hash.as_deref(), None, false)
                .ok_or(WebVideoUrlError::InvalidUrl)?;
            Ok(ParsedWebVideo {
                provider: WebVideoProvider::Vimeo,
                video_id: id.to_string(),
                hash,
                start_sec: None,
                canonical_url,
                embed_url,
            })
        }
        "player.vimeo.com" => {
            let id = match segments.as_slice() {
                ["video", id] => *id,
                _ => return Err(WebVideoUrlError::InvalidUrl),
            };
            if !is_valid_vimeo_id(id) {
                return Err(WebVideoUrlError::InvalidUrl);
            }
            let hash = match query_param(query, "h") {
                Some(h) if is_valid_vimeo_hash(h) => Some(h.to_string()),
                Some(_) => return Err(WebVideoUrlError::InvalidUrl),
                None => None,
            };
            let canonical_url = match &hash {
                Some(h) => format!("https://vimeo.com/{id}/{h}"),
                None => format!("https://vimeo.com/{id}"),
            };
            let embed_url = build_embed_url(WebVideoProvider::Vimeo, id, hash.as_deref(), None, false)
                .ok_or(WebVideoUrlError::InvalidUrl)?;
            Ok(ParsedWebVideo {
                provider: WebVideoProvider::Vimeo,
                video_id: id.to_string(),
                hash,
                start_sec: None,
                canonical_url,
                embed_url,
            })
        }
        _ => Err(WebVideoUrlError::InvalidUrl),
    }
}

/// Собрать безопасный URL встраивания из проверенных полей.
pub fn build_embed_url(
    provider: WebVideoProvider,
    video_id: &str,
    hash: Option<&str>,
    start_sec: Option<u32>,
    autoplay: bool,
) -> Option<String> {
    match provider {
        WebVideoProvider::YouTube => {
            if !is_valid_youtube_id(video_id) {
                return None;
            }
            let mut url = format!("https://www.youtube-nocookie.com/embed/{video_id}?rel=0&modestbranding=1&playsinline=1");
            if autoplay {
                url.push_str("&autoplay=1");
            }
            if let Some(s) = start_sec.filter(|&s| s > 0 && s <= MAX_START_SEC) {
                url.push_str(&format!("&start={s}"));
            }
            Some(url)
        }
        WebVideoProvider::Vimeo => {
            if !is_valid_vimeo_id(video_id) {
                return None;
            }
            if let Some(h) = hash {
                if !is_valid_vimeo_hash(h) {
                    return None;
                }
            }
            let mut url = format!("https://player.vimeo.com/video/{video_id}?dnt=1");
            if let Some(h) = hash {
                url.push_str(&format!("&h={h}"));
            }
            if autoplay {
                url.push_str("&autoplay=1");
            }
            Some(url)
        }
    }
}

/// Проверить, что ссылка на миниатюру-постер ведёт только на официальный HTTPS-CDN YouTube/Vimeo.
pub fn is_allowed_thumbnail_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let Some(rest) = strip_scheme_ci(trimmed, "https://") else {
        return false;
    };
    let (authority, path_and_more) = match rest.find(['/', '?', '#']) {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    if authority.is_empty() || authority.contains('@') || authority.contains(':') || authority.contains('\\') {
        return false;
    }
    if path_and_more.contains('\\') || path_and_more.contains("..") {
        return false;
    }
    let host = authority.to_ascii_lowercase();
    matches!(host.as_str(), "i.ytimg.com" | "img.youtube.com" | "i.vimeocdn.com")
}

pub fn is_valid_youtube_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn is_valid_vimeo_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 15 && id.bytes().all(|b| b.is_ascii_digit())
}

pub fn is_valid_vimeo_hash(h: &str) -> bool {
    (6..=20).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_hexdigit())
}

fn strip_scheme_ci<'a>(s: &'a str, scheme: &str) -> Option<&'a str> {
    let prefix = s.get(..scheme.len())?;
    prefix.eq_ignore_ascii_case(scheme).then(|| &s[scheme.len()..])
}

fn query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key && !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

fn parse_time_seconds(raw: &str) -> Option<u32> {
    if raw.is_empty() || raw.len() > 16 {
        return None;
    }
    if raw.bytes().all(|b| b.is_ascii_digit()) {
        let secs = raw.parse::<u32>().ok()?;
        return (secs > 0 && secs <= MAX_START_SEC).then_some(secs);
    }
    // Формат `1h2m3s`, `2m30s`, `45s`.
    let mut total: u64 = 0;
    let mut num: u64 = 0;
    let mut has_digits = false;
    let mut has_unit = false;
    for b in raw.bytes() {
        if b.is_ascii_digit() {
            num = num.checked_mul(10)?.checked_add((b - b'0') as u64)?;
            has_digits = true;
        } else {
            if !has_digits {
                return None;
            }
            let mult = match b.to_ascii_lowercase() {
                b'h' => 3600,
                b'm' => 60,
                b's' => 1,
                _ => return None,
            };
            total = total.checked_add(num.checked_mul(mult)?)?;
            num = 0;
            has_digits = false;
            has_unit = true;
        }
    }
    if has_digits || !has_unit || total == 0 || total > MAX_START_SEC as u64 {
        return None;
    }
    Some(total as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_valid_youtube_forms_to_nocookie_embed() {
        let cases = [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtube.com/watch?v=dQw4w9WgXcQ&list=PL123",
            "https://m.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXcQ",
            "https://www.youtube.com/embed/dQw4w9WgXcQ",
            "https://www.youtube.com/shorts/dQw4w9WgXcQ",
            "https://www.youtube.com/live/dQw4w9WgXcQ",
            "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ",
            "http://youtu.be/dQw4w9WgXcQ",
        ];
        for raw in cases {
            let p = parse_web_video_url(raw).unwrap_or_else(|e| panic!("{raw}: {e}"));
            assert_eq!(p.provider, WebVideoProvider::YouTube);
            assert_eq!(p.video_id, "dQw4w9WgXcQ");
            assert_eq!(p.canonical_url, "https://www.youtube.com/watch?v=dQw4w9WgXcQ");
            assert_eq!(p.embed_url, "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?rel=0&modestbranding=1&playsinline=1");
        }
    }

    #[test]
    fn parses_youtube_start_time() {
        let p1 = parse_web_video_url("https://youtu.be/dQw4w9WgXcQ?t=1m30s").unwrap();
        assert_eq!(p1.start_sec, Some(90));
        assert!(p1.embed_url.ends_with("&start=90"));

        let p2 = parse_web_video_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42").unwrap();
        assert_eq!(p2.start_sec, Some(42));
    }

    #[test]
    fn parses_all_valid_vimeo_forms_including_private_hash() {
        let p = parse_web_video_url("https://vimeo.com/76979871").unwrap();
        assert_eq!(p.provider, WebVideoProvider::Vimeo);
        assert_eq!(p.video_id, "76979871");
        assert_eq!(p.hash, None);
        assert_eq!(p.canonical_url, "https://vimeo.com/76979871");
        assert_eq!(p.embed_url, "https://player.vimeo.com/video/76979871?dnt=1");

        let p_hash = parse_web_video_url("https://vimeo.com/76979871/abcdef1234").unwrap();
        assert_eq!(p_hash.hash.as_deref(), Some("abcdef1234"));
        assert_eq!(p_hash.embed_url, "https://player.vimeo.com/video/76979871?dnt=1&h=abcdef1234");

        let p_player = parse_web_video_url("https://player.vimeo.com/video/76979871?h=abcdef1234").unwrap();
        assert_eq!(p_player.canonical_url, "https://vimeo.com/76979871/abcdef1234");

        let p_chan = parse_web_video_url("https://vimeo.com/channels/staffpicks/76979871").unwrap();
        assert_eq!(p_chan.video_id, "76979871");
    }

    #[test]
    fn rejects_non_allowlisted_and_malicious_urls() {
        let bad = [
            "",
            "javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "file:///etc/passwd",
            "mkmedia://localhost/doc/m1",
            "https://evil.com/watch?v=dQw4w9WgXcQ",
            "https://youtube.com.evil.com/watch?v=dQw4w9WgXcQ",
            "https://evil-youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtube.com@evil.com/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com:8443/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=short",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ/../evil",
            "https://www.youtube.com/embed/../../evil",
            "https://vimeo.com/notanumber",
            "https://vimeo.com/76979871/not-hex!",
            "https://player.vimeo.com/76979871",
            "https://dailymotion.com/video/x123",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ\nevil",
        ];
        for raw in bad {
            assert!(parse_web_video_url(raw).is_err(), "должен отклонять: {raw:?}");
        }
    }

    #[test]
    fn thumbnail_allowlist_blocks_arbitrary_hosts_and_ssrf() {
        assert!(is_allowed_thumbnail_url("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg"));
        assert!(is_allowed_thumbnail_url("https://i.vimeocdn.com/video/123456_640.jpg"));
        assert!(!is_allowed_thumbnail_url("http://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg"));
        assert!(!is_allowed_thumbnail_url("https://127.0.0.1/secret.png"));
        assert!(!is_allowed_thumbnail_url("https://i.ytimg.com.evil.com/a.jpg"));
        assert!(!is_allowed_thumbnail_url("https://i.ytimg.com@127.0.0.1/a.jpg"));
        assert!(!is_allowed_thumbnail_url("https://i.ytimg.com:8080/a.jpg"));
    }

    #[test]
    fn matches_shared_web_video_cases_fixture() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../app/src/editor/logic/fixtures/webVideoCases.json"
        ))
        .expect("valid webVideoCases.json");

        for case in fixture["valid"].as_array().expect("valid array") {
            let input = case["input"].as_str().unwrap();
            let parsed = parse_web_video_url(input)
                .unwrap_or_else(|e| panic!("ожидался валидный URL {input:?}, но ошибка: {e}"));
            let want_provider = match case["provider"].as_str().unwrap() {
                "youTube" => WebVideoProvider::YouTube,
                "vimeo" => WebVideoProvider::Vimeo,
                other => panic!("неизвестный provider: {other}"),
            };
            assert_eq!(parsed.provider, want_provider, "provider для {input:?}");
            assert_eq!(parsed.video_id, case["videoId"].as_str().unwrap(), "videoId для {input:?}");
            assert_eq!(parsed.hash.as_deref(), case["hash"].as_str(), "hash для {input:?}");
            assert_eq!(
                parsed.start_sec.map(u64::from),
                case["startSec"].as_u64(),
                "startSec для {input:?}"
            );
            assert_eq!(
                parsed.canonical_url,
                case["canonicalUrl"].as_str().unwrap(),
                "canonicalUrl для {input:?}"
            );
            assert_eq!(parsed.embed_url, case["embedUrl"].as_str().unwrap(), "embedUrl для {input:?}");
        }

        for raw in fixture["invalid"].as_array().expect("invalid array") {
            let input = raw.as_str().unwrap();
            assert!(
                parse_web_video_url(input).is_err(),
                "должен отклонять URL из общего списка: {input:?}"
            );
        }
    }

    #[test]
    fn deserializes_legacy_web_video_without_author_or_load_on_click() {
        let raw = r#"{
            "url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "provider": "youTube",
            "videoId": "dQw4w9WgXcQ",
            "title": "Старый ролик"
        }"#;
        let wv: WebVideoObject = serde_json::from_str(raw).expect("old WebVideoObject JSON must deserialize");
        assert_eq!(wv.author, None);
        assert!(wv.load_on_click, "по умолчанию загрузка по нажатию включена");
        assert_eq!(wv.description, "");
    }

    #[test]
    fn clamp_web_video_meta_limits_unicode_chars_and_trims() {
        assert_eq!(clamp_web_video_meta("   \t\n "), None);
        assert_eq!(clamp_web_video_meta("  Заголовок ролика  "), Some("Заголовок ролика".into()));
        let long_ru = "Ж".repeat(450);
        let clamped = clamp_web_video_meta(&long_ru).unwrap();
        assert_eq!(clamped.chars().count(), MAX_WEB_VIDEO_META_CHARS);
        assert_eq!(clamped, "Ж".repeat(MAX_WEB_VIDEO_META_CHARS));

        // Десериализация .mykey также обрезает слишком длинные title и author до 300 символов.
        let json = serde_json::json!({
            "url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "provider": "youTube",
            "videoId": "dQw4w9WgXcQ",
            "title": "Т".repeat(450),
            "author": "А".repeat(420)
        });
        let wv: WebVideoObject = serde_json::from_value(json).expect("deserializes with clamped meta");
        assert_eq!(wv.title.as_deref().unwrap().chars().count(), MAX_WEB_VIDEO_META_CHARS);
        assert_eq!(wv.author.as_deref().unwrap().chars().count(), MAX_WEB_VIDEO_META_CHARS);
    }
}
