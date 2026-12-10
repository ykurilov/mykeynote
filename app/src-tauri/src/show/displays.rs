//! На каком экране идёт показ, а на каком докладчик — как у Keynote 14.5.
//!
//! Keynote: показ — на внешнем экране, экран докладчика — на экране Mac.
//! Экран Mac — встроенный, а без встроенного (Mac с монитором, Mac mini) —
//! главный, с полосой меню. Клавиша X в показе меняет экраны местами, и этот
//! выбор держится до конца работы приложения. Экран один — показ во весь экран,
//! докладчик окном на том же экране.
//!
//! Три экрана и больше (у Keynote — миниатюры экранов и «Настроить» в
//! «Параметрах экрана») ждут второго экрана для замера: пока докладчик только
//! на экране Mac, показ — на первом другом.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, Monitor, Runtime, WebviewWindow};

/// Экран для выбора: встроенный ли он и главный ли (с полосой меню).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Screen {
    pub builtin: bool,
    pub main: bool,
}

/// Номера экранов в списке: где показ и где докладчик.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Placement {
    pub show: usize,
    pub presenter: usize,
}

/// Расстановка по списку экранов. `None` — экранов нет.
pub(crate) fn plan(screens: &[Screen], swapped: bool) -> Option<Placement> {
    if screens.is_empty() {
        return None;
    }
    let mac = screens.iter().position(|s| s.builtin).or_else(|| screens.iter().position(|s| s.main)).unwrap_or(0);
    let Some(external) = (0..screens.len()).find(|&i| i != mac) else {
        return Some(Placement { show: mac, presenter: mac });
    };
    Some(if swapped { Placement { show: mac, presenter: external } } else { Placement { show: external, presenter: mac } })
}

/// «X» в показе: экраны поменяны местами (до конца работы приложения).
static SWAPPED: AtomicBool = AtomicBool::new(false);

/// Идёт перенос по X: повторное X до его конца не считается (иначе два переноса разом).
static MOVING: AtomicBool = AtomicBool::new(false);

/// Начать перенос по X; `false` — предыдущий ещё идёт, это X пропустить.
fn begin_move(moving: &AtomicBool) -> bool {
    !moving.swap(true, Ordering::AcqRel)
}

fn end_move(moving: &AtomicBool) {
    moving.store(false, Ordering::Release);
}

pub(crate) fn swapped() -> bool {
    SWAPPED.load(Ordering::Relaxed)
}

/// Экраны системы и расстановка показа и докладчика на них.
pub(crate) fn current<R: Runtime>(app: &AppHandle<R>) -> Option<(Monitor, Monitor, bool)> {
    let monitors = app.available_monitors().unwrap_or_default();
    let screens: Vec<Screen> = monitors.iter().map(screen_of).collect();
    let p = plan(&screens, swapped())?;
    Some((monitors[p.show].clone(), monitors[p.presenter].clone(), p.show != p.presenter))
}

fn screen_of(m: &Monitor) -> Screen {
    let scale = m.scale_factor();
    let pos = m.position().to_logical::<f64>(scale);
    cg::screen_at(pos.x, pos.y)
}

/// «X»: поменять экраны показа и докладчика, если их два и показ во весь экран.
#[tauri::command]
pub(crate) fn show_swap_displays<R: Runtime>(app: AppHandle<R>) {
    if super::windowed_mode(&app) {
        return;
    }
    let windows = app.webview_windows();
    let show = windows.iter().find(|(l, _)| l.starts_with("show-")).map(|(_, w)| w.clone());
    let presenter = windows.iter().find(|(l, _)| l.starts_with("presenter-")).map(|(_, w)| w.clone());
    // Без экрана докладчика («Включить экран докладчика…» снят) X переносит один показ.
    let Some(show) = show else { return };
    if !begin_move(&MOVING) {
        return;
    }
    SWAPPED.fetch_xor(true, Ordering::Relaxed);
    let Some((show_on, presenter_on, true)) = current(&app) else {
        SWAPPED.fetch_xor(true, Ordering::Relaxed);
        end_move(&MOVING);
        return;
    };
    tauri::async_runtime::spawn(async move {
        super::stage::move_to(&show, &show_on);
        if let Some(presenter) = &presenter {
            move_maximized(presenter, &presenter_on);
        }
        let _ = show.set_focus();
        end_move(&MOVING);
    });
}

/// «Слайд‑шоу › Открыть настройки дисплея»: раздел «Дисплеи» Системных настроек, как у Keynote.
#[tauri::command]
pub(crate) fn show_open_display_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg(DISPLAY_SETTINGS_URL).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

pub(crate) const DISPLAY_SETTINGS_URL: &str = "x-apple.systempreferences:com.apple.Displays-Settings.extension";

fn move_maximized<R: Runtime>(w: &WebviewWindow<R>, to: &Monitor) {
    let _ = w.unmaximize();
    let _ = w.set_position(*to.position());
    let _ = w.maximize();
}

#[cfg(target_os = "macos")]
mod cg {
    use super::Screen;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGPoint {
        x: f64,
        y: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGSize {
        width: f64,
        height: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGGetActiveDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
        fn CGDisplayBounds(display: u32) -> CGRect;
        fn CGDisplayIsBuiltin(display: u32) -> u32;
        fn CGMainDisplayID() -> u32;
    }

    /// Экран, чей левый верхний угол (в точках) — `x`, `y`.
    pub(super) fn screen_at(x: f64, y: f64) -> Screen {
        let mut ids = [0u32; 16];
        let mut count = 0u32;
        // SAFETY: буфер на 16 номеров, CoreGraphics пишет не больше `max`.
        if unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) } != 0 {
            return Screen { builtin: false, main: false };
        }
        // SAFETY: чистые запросы о номере экрана из списка CoreGraphics.
        let main = unsafe { CGMainDisplayID() };
        ids[..count as usize]
            .iter()
            .find(|&&id| {
                let b = unsafe { CGDisplayBounds(id) };
                (b.origin.x - x).abs() < 1.0 && (b.origin.y - y).abs() < 1.0
            })
            .map(|&id| Screen { builtin: unsafe { CGDisplayIsBuiltin(id) } != 0, main: id == main })
            .unwrap_or(Screen { builtin: false, main: false })
    }
}

#[cfg(not(target_os = "macos"))]
mod cg {
    use super::Screen;
    pub(super) fn screen_at(x: f64, y: f64) -> Screen {
        Screen { builtin: false, main: x == 0.0 && y == 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: Screen = Screen { builtin: true, main: false };
    const MAIN: Screen = Screen { builtin: false, main: true };
    const EXT: Screen = Screen { builtin: false, main: false };

    #[test]
    fn один_экран_показ_и_докладчик_на_нём() {
        assert_eq!(plan(&[MAIN], false), Some(Placement { show: 0, presenter: 0 }));
        assert_eq!(plan(&[MAIN], true), Some(Placement { show: 0, presenter: 0 }));
        assert_eq!(plan(&[], false), None);
    }

    #[test]
    fn ноутбук_и_монитор_показ_на_внешнем_докладчик_на_экране_mac() {
        // Полоса меню может быть и на внешнем — экран Mac всё равно встроенный.
        assert_eq!(plan(&[MAIN, MAC], false), Some(Placement { show: 0, presenter: 1 }));
        assert_eq!(plan(&[MAC, EXT], false), Some(Placement { show: 1, presenter: 0 }));
    }

    #[test]
    fn без_встроенного_экран_mac_главный() {
        assert_eq!(plan(&[EXT, MAIN], false), Some(Placement { show: 0, presenter: 1 }));
        assert_eq!(plan(&[MAIN, EXT], false), Some(Placement { show: 1, presenter: 0 }));
    }

    #[test]
    fn x_меняет_экраны_местами() {
        assert_eq!(plan(&[MAC, EXT], true), Some(Placement { show: 0, presenter: 1 }));
        assert_eq!(plan(&[EXT, MAIN], true), Some(Placement { show: 1, presenter: 0 }));
    }

    #[test]
    fn повторное_x_во_время_переноса_пропускается() {
        let moving = AtomicBool::new(false);
        assert!(begin_move(&moving));
        assert!(!begin_move(&moving), "второе быстрое X не начинает второй перенос");
        end_move(&moving);
        assert!(begin_move(&moving), "после переноса X снова работает");
    }

    #[test]
    fn три_экрана_показ_на_первом_другом() {
        assert_eq!(plan(&[EXT, MAC, EXT], false), Some(Placement { show: 0, presenter: 1 }));
    }
}
