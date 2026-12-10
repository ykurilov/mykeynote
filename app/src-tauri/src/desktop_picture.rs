//! Обои рабочего стола — размытым фоном окна версий, как у Keynote: его окно
//! версий стоит на своём экране поверх размытой картинки рабочего стола.
//! Берётся уменьшенная копия: под размытием мелкие детали не видны.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::SystemTime;

/// Ширина копии обоев: фон всё равно размыт.
const WIDTH: u32 = 800;

/// Обои главного экрана картинкой `data:`; `None` — обоев нет или их не прочесть
/// (тогда фон — тёмная заливка).
pub fn backdrop(path: Option<PathBuf>) -> Option<String> {
    // Те же обои сменили на месте (тот же путь, новое содержимое) — копия заново.
    static CACHE: Mutex<Option<(PathBuf, Option<SystemTime>, String)>> = Mutex::new(None);
    let path = path?;
    let modified = modified(&path);
    if let Some((cached, at, url)) = CACHE.lock().ok()?.as_ref() {
        if *cached == path && *at == modified {
            return Some(url.clone());
        }
    }
    let out = scratch_file();
    // sips читает любые обои macOS (HEIC, PNG, JPEG) и уменьшает их.
    let ok = std::process::Command::new("/usr/bin/sips")
        .args(["-Z", &WIDTH.to_string(), "-s", "format", "jpeg", "-s", "formatOptions", "70"])
        .arg(&path)
        .arg("--out")
        .arg(&out)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let bytes = ok.then(|| std::fs::read(&out).ok()).flatten();
    let _ = std::fs::remove_file(&out);
    use base64::Engine;
    let url = format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes?));
    *CACHE.lock().ok()? = Some((path, modified, url.clone()));
    Some(url)
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Своё имя копии на каждый запрос: два окна версий сразу друг другу не мешают.
fn scratch_file() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("mykeynote-backdrop-{}-{n}.jpg", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_request_writes_its_own_scratch_file() {
        assert_ne!(scratch_file(), scratch_file());
    }
}

/// Файл обоев главного экрана. Только в главном потоке.
#[cfg(target_os = "macos")]
pub fn current_path() -> Option<PathBuf> {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;
    unsafe {
        let screen: *mut AnyObject = msg_send![class!(NSScreen), mainScreen];
        if screen.is_null() {
            return None;
        }
        let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        let url: *mut AnyObject = msg_send![workspace, desktopImageURLForScreen: screen];
        if url.is_null() {
            return None;
        }
        let path: *mut NSString = msg_send![url, path];
        path.as_ref().map(|p| PathBuf::from(p.to_string())).filter(|p| p.is_file())
    }
}

#[cfg(not(target_os = "macos"))]
pub fn current_path() -> Option<PathBuf> {
    None
}
