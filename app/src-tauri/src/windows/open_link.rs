//! Ссылка объекта на сайт, письмо или телефон: адрес открывает система (браузер, Почта, звонок), как у Keynote.

/// Открыть можно только веб, письмо и телефон: страница не должна запускать файлы и чужие схемы.
pub fn openable(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else { return false };
    !rest.is_empty() && ["http", "https", "mailto", "tel"].contains(&scheme.to_ascii_lowercase().as_str())
}

/// Кнопки окна ссылки («Открыть ссылку», «Составить e‑mail», «Позвонить») и щелчок по ссылке в показе.
#[tauri::command]
pub fn window_open_link(url: String) -> Result<(), String> {
    if !openable(&url) {
        return Err(format!("ссылку не открыть: {url}"));
    }
    let mut child = std::process::Command::new("/usr/bin/open").arg(&url).spawn().map_err(|e| e.to_string())?;
    // `open` завершается сразу; ждём его в потоке, чтобы не копить завершённые процессы.
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::openable;

    #[test]
    fn opens_only_web_mail_and_phone() {
        assert!(openable("http://example.com") && openable("HTTPS://a.ru") && openable("mailto:a@b.ru") && openable("tel:8-123"));
        assert!(!openable("file:///etc/passwd") && !openable("javascript:alert(1)") && !openable("-a") && !openable("http:") && !openable("example.com"));
    }
}
