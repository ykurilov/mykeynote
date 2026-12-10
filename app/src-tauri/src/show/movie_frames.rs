//! Кадры фильма из самого показа: невидимое окно показа (`?view=movie`), где сборки и действия
//! играют по часам фильма, а программа снимает кадр в нужный момент. Окно человек не видит:
//! оно не показывается, не берёт фокус, его нет в Dock, «Mission Control» и на снимках экрана.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use mk_core::DocId;
use mk_interop::{InteropError, ShowFrameSource, ShowStep, StepStart};
use mk_model::{Document, SlideId};
use mk_render::BuildStage;
use serde::Deserialize;
use tauri::{AppHandle, Manager, Runtime, WebviewUrl};

/// Один вызов страницы: столько ждём ответа, прежде чем сдаться.
const CALL_TIMEOUT: Duration = Duration::from_secs(60);
/// Окно грузит программу и документ.
const READY_TIMEOUT: Duration = Duration::from_secs(60);
/// Окно съёмки рисует страницу в этом масштабе на любом экране: кадры не зависят от экрана Mac.
const CAPTURE_SCALE: f64 = 2.0;

pub struct ShowCapture<R: Runtime> {
    app: AppHandle<R>,
    label: String,
    /// Снимок документа, по которому построен план фильма: его и играет окно.
    snapshot: DocId,
    width: u32,
    height: u32,
}

fn err(message: impl std::fmt::Display) -> InteropError {
    InteropError::Write(format!("съёмка показа: {message}"))
}

/// Что снимать: документ и его снимок для плана фильма, размер кадра и вид.
pub struct CaptureRequest<'a> {
    pub doc: &'a DocId,
    pub document: &'a Document,
    pub width: u32,
    pub height: u32,
    pub motion_blur: bool,
    pub transparent_background: bool,
}

impl<R: Runtime> ShowCapture<R> {
    /// Открыть окно съёмки снимка `document` документа `doc` для фильма `width × height` пикселей.
    pub fn open(app: &AppHandle<R>, request: CaptureRequest<'_>) -> Result<Self, InteropError> {
        let CaptureRequest { doc, document, width, height, motion_blur, transparent_background } = request;
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let label = format!("movie-capture-{}", SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let workspace = app.state::<crate::state::AppState>().workspace.clone();
        let snapshot = workspace.open_snapshot_preview(doc, document.clone()).map_err(err)?;
        // С этого места окно и снимок убирает Drop — при любой ошибке ниже.
        let capture = Self { app: app.clone(), label: label.clone(), snapshot: snapshot.clone(), width, height };
        let query = format!(
            "view=movie&doc={}&motionBlur={}&transparent={}",
            query_value(&snapshot.0),
            u8::from(motion_blur),
            u8::from(transparent_background)
        );
        let url = WebviewUrl::App(format!("index.html?{query}").into());
        let (tx, rx) = mpsc::channel::<Result<(), String>>();
        // Ответ опоздал — окно, собранное позже, закрывается само, а не висит невидимым.
        let abandoned = Arc::new(AtomicBool::new(false));
        {
            let app2 = app.clone();
            let label = label.clone();
            let abandoned = Arc::clone(&abandoned);
            app.run_on_main_thread(move || {
                let built = crate::windows::separate_window(&app2, &label, url)
                    .visible(false)
                    .focused(false)
                    .skip_taskbar(true)
                    .decorations(false)
                    .content_protected(true)
                    .inner_size(width as f64 / CAPTURE_SCALE, height as f64 / CAPTURE_SCALE)
                    .build();
                let _ = tx.send(match built {
                    Ok(w) if abandoned.load(Ordering::Acquire) => {
                        let _ = w.destroy();
                        Err("окно собралось после отказа".into())
                    }
                    Ok(w) => {
                        #[cfg(target_os = "macos")]
                        unsafe {
                            if let Ok(ns) = w.ns_window() {
                                native::hide_from_people(ns, width, height, CAPTURE_SCALE);
                            }
                            let _ = w.with_webview(move |wv| native::prepare_web_view(wv.inner(), CAPTURE_SCALE, transparent_background));
                        }
                        Ok(())
                    }
                    Err(e) => Err(e.to_string()),
                });
            })
            .map_err(err)?;
        }
        match rx.recv_timeout(CALL_TIMEOUT) {
            Ok(built) => built.map_err(err)?,
            Err(e) => {
                abandoned.store(true, Ordering::Release);
                return Err(err(e));
            }
        }
        capture.wait_ready()?;
        Ok(capture)
    }

    fn wait_ready(&self) -> Result<(), InteropError> {
        let start = std::time::Instant::now();
        loop {
            let answer = self.js("const r = window.__mkMovieReady; if (!r) return '\u{1}'; return (await r) ?? '';");
            match answer {
                Ok(s) if s == "\u{1}" => {}
                Ok(s) if s.is_empty() => return Ok(()),
                Ok(s) => return Err(err(format!("документ не открылся: {s}"))),
                // Страница ещё грузится: вызов в пустой странице тоже бывает неудачным.
                Err(_) => {}
            }
            if start.elapsed() > READY_TIMEOUT {
                return Err(err("окно съёмки не загрузилось"));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Выполнить тело асинхронной функции в окне и вернуть её строковый ответ.
    fn js(&self, body: &str) -> Result<String, InteropError> {
        let w = self.app.get_webview_window(&self.label).ok_or_else(|| err("окно съёмки закрыто"))?;
        let (tx, rx) = mpsc::channel::<Result<String, String>>();
        let body = format!("try {{ {body} }} catch (e) {{ return '\u{2}' + String(e && e.message || e); }}");
        #[cfg(target_os = "macos")]
        w.with_webview(move |wv| unsafe { native::call_async(wv.inner(), &body, tx) }).map_err(err)?;
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (w, body, tx);
            return Err(err("съёмка показа есть только в macOS"));
        }
        let out = rx.recv_timeout(CALL_TIMEOUT).map_err(|_| err("окно съёмки не ответило"))?.map_err(err)?;
        match out.strip_prefix('\u{2}') {
            Some(message) => Err(err(message)),
            None => Ok(out),
        }
    }
}

impl<R: Runtime> Drop for ShowCapture<R> {
    fn drop(&mut self) {
        // Окно могло собраться на главной нити уже после отказа: закрываем и его, на той же нити.
        let (app, label) = (self.app.clone(), self.label.clone());
        let _ = self.app.run_on_main_thread(move || {
            if let Some(w) = app.get_webview_window(&label) {
                let _ = w.destroy();
            }
        });
        let _ = self.app.state::<crate::state::AppState>().workspace.close(&self.snapshot);
    }
}

/// Съёмка показа для экспорта фильма агентом (инструмент `export`).
pub struct AppMovieFrames<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> AppMovieFrames<R> {
    pub fn new(app: &AppHandle<R>) -> Self {
        Self { app: app.clone() }
    }
}

impl<R: Runtime> mk_agent::movie_frames::MovieFramesHost for AppMovieFrames<R> {
    fn open(&self, request: mk_agent::movie_frames::MovieCaptureRequest<'_>) -> Result<Box<dyn ShowFrameSource>, String> {
        let mk_agent::movie_frames::MovieCaptureRequest { doc, document, width, height, motion_blur, transparent_background } = request;
        let request = CaptureRequest { doc, document, width, height, motion_blur, transparent_background };
        Ok(Box::new(ShowCapture::open(&self.app, request).map_err(|e| e.to_string())?))
    }

    fn build_stages(&self, doc: &DocId, document: &Document) -> Result<HashMap<SlideId, Vec<BuildStage>>, String> {
        // Размер окна на стадии не влияет: страница только считает их по документу.
        let request = CaptureRequest { doc, document, width: 320, height: 180, motion_blur: false, transparent_background: false };
        let capture = ShowCapture::open(&self.app, request).map_err(|e| e.to_string())?;
        let json = capture.js("return JSON.stringify(window.__mkMovie.stages());").map_err(|e| e.to_string())?;
        serde_json::from_str(&json).map_err(|e| format!("стадии сборок: {e}"))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageStep {
    auto: bool,
    duration_ms: u64,
}

fn query_value(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

impl<R: Runtime> ShowFrameSource for ShowCapture<R> {
    fn slide_steps(&mut self, slide: &SlideId) -> Result<Vec<ShowStep>, InteropError> {
        let json = self.js(&format!("return JSON.stringify(window.__mkMovie.steps({}));", js_str(&slide.0)))?;
        let steps: Vec<PageStep> = serde_json::from_str(&json).map_err(err)?;
        Ok(steps.into_iter().map(|s| ShowStep { auto: s.auto, duration_ms: s.duration_ms }).collect())
    }

    fn begin_slide(&mut self, slide: &SlideId, steps_done: usize, starts: &[StepStart]) -> Result<(), InteropError> {
        let starts: Vec<serde_json::Value> =
            starts.iter().map(|s| serde_json::json!({ "step": s.step, "atMs": s.at_ms })).collect();
        self.js(&format!(
            "await window.__mkMovie.begin({}, {steps_done}, {}); return '';",
            js_str(&slide.0),
            serde_json::Value::from(starts)
        ))?;
        Ok(())
    }

    fn frame(&mut self, local_ms: f64, out: &mut Vec<u8>) -> Result<(), InteropError> {
        self.js(&format!("await window.__mkMovie.seek({local_ms}); return '';"))?;
        let w = self.app.get_webview_window(&self.label).ok_or_else(|| err("окно съёмки закрыто"))?;
        let (tx, rx) = mpsc::channel::<Result<Vec<u8>, String>>();
        let (width, height) = (self.width, self.height);
        #[cfg(target_os = "macos")]
        w.with_webview(move |wv| unsafe { native::snapshot_rgba(wv.inner(), width, height, tx) }).map_err(err)?;
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (w, tx, width, height);
            return Err(err("съёмка показа есть только в macOS"));
        }
        *out = rx.recv_timeout(CALL_TIMEOUT).map_err(|_| err("снимок окна не пришёл"))?.map_err(err)?;
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod native {
    use std::ffi::c_void;
    use std::ptr::null_mut;
    use std::sync::mpsc::Sender;

    use objc2::runtime::{AnyObject, Sel};
    use objc2::{class, msg_send, sel};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

    /// Окно не мелькает и не попадает в «Mission Control», перебор окон и снимки экрана;
    /// размер в точках — кадр фильма в масштабе съёмки `scale`.
    pub unsafe fn hide_from_people(ns: *mut c_void, width: u32, height: u32, scale: f64) {
        let w = ns as *mut AnyObject;
        // NSWindowCollectionBehaviorTransient | IgnoresCycle | FullScreenNone (не в «Mission Control»).
        let behavior: usize = (1 << 3) | (1 << 6) | (1 << 9);
        let _: () = msg_send![w, setCollectionBehavior: behavior];
        let _: () = msg_send![w, setIgnoresMouseEvents: true];
        // NSWindowSharingNone: окна нет на снимках и записи экрана.
        let _: () = msg_send![w, setSharingType: 0usize];
        let size = NSSize::new(width as f64 / scale, height as f64 / scale);
        let _: () = msg_send![w, setContentSize: size];
    }

    /// Подготовить WebKit окна съёмки:
    /// - невидимое окно иначе перестаёт рисовать, и снимок выходит старым;
    /// - страница рисуется в масштабе `scale`, а не экрана, где стоит окно: кадры одинаковы на любом Mac;
    /// - при прозрачном фоне WebKit не закрашивает фон под страницей.
    pub unsafe fn prepare_web_view(web_view: *mut c_void, scale: f64, transparent: bool) {
        let wv = web_view as *mut AnyObject;
        let responds = |s: Sel| -> bool { msg_send![wv, respondsToSelector: s] };
        if responds(sel!(_setWindowOcclusionDetectionEnabled:)) {
            let _: () = msg_send![wv, _setWindowOcclusionDetectionEnabled: false];
        }
        if responds(sel!(_setOverrideDeviceScaleFactor:)) {
            let _: () = msg_send![wv, _setOverrideDeviceScaleFactor: scale];
        }
        if transparent {
            let no: *mut AnyObject = msg_send![class!(NSNumber), numberWithBool: false];
            let key = NSString::from_str("drawsBackground");
            let _: () = msg_send![wv, setValue: no, forKey: &*key];
        }
    }

    unsafe fn describe(obj: *mut AnyObject) -> String {
        if obj.is_null() {
            return String::new();
        }
        let d: *mut NSString = msg_send![obj, description];
        if d.is_null() { String::new() } else { (*d).to_string() }
    }

    pub unsafe fn call_async(web_view: *mut c_void, body: &str, tx: Sender<Result<String, String>>) {
        let wv = web_view as *mut AnyObject;
        let src = NSString::from_str(body);
        let world: *mut AnyObject = msg_send![class!(WKContentWorld), pageWorld];
        let handler = block2::RcBlock::new(move |result: *mut AnyObject, error: *mut AnyObject| {
            let answer = if !error.is_null() {
                Err(describe(error))
            } else if result.is_null() {
                Ok(String::new())
            } else {
                let is_string: bool = msg_send![result, isKindOfClass: class!(NSString)];
                if is_string { Ok((*(result as *mut NSString)).to_string()) } else { Ok(describe(result)) }
            };
            let _ = tx.send(answer);
        });
        let nil: *mut AnyObject = null_mut();
        let _: () = msg_send![wv, callAsyncJavaScript: &*src, arguments: nil, inFrame: nil, inContentWorld: world, completionHandler: &*handler];
    }

    /// Снимок окна в RGBA `width × height`, цвета в sRGB.
    pub unsafe fn snapshot_rgba(web_view: *mut c_void, width: u32, height: u32, tx: Sender<Result<Vec<u8>, String>>) {
        let wv = web_view as *mut AnyObject;
        let handler = block2::RcBlock::new(move |image: *mut AnyObject, error: *mut AnyObject| {
            let _ = tx.send(if image.is_null() { Err(format!("нет снимка: {}", describe(error))) } else { draw_rgba(image, width, height) });
        });
        let bounds: NSRect = msg_send![wv, bounds];
        let conf: *mut AnyObject = msg_send![class!(WKSnapshotConfiguration), new];
        let _: () = msg_send![conf, setRect: bounds];
        let _: () = msg_send![conf, setAfterScreenUpdates: true];
        let _: () = msg_send![wv, takeSnapshotWithConfiguration: conf, completionHandler: &*handler];
        let _: () = msg_send![conf, release];
    }

    /// Снимок в RGBA ровно `width × height` пикселей (альфа премножена, как у кадров самого фильма).
    unsafe fn draw_rgba(image: *mut AnyObject, width: u32, height: u32) -> Result<Vec<u8>, String> {
        let (w, h) = (width as isize, height as isize);
        let rep: *mut AnyObject = msg_send![class!(NSBitmapImageRep), alloc];
        let planes: *mut *mut u8 = null_mut();
        let device_rgb = NSString::from_str("NSDeviceRGBColorSpace");
        let rep: *mut AnyObject = msg_send![rep, initWithBitmapDataPlanes: planes, pixelsWide: w, pixelsHigh: h, bitsPerSample: 8isize, samplesPerPixel: 4isize, hasAlpha: true, isPlanar: false, colorSpaceName: &*device_rgb, bytesPerRow: w * 4, bitsPerPixel: 32isize];
        let srgb: *mut AnyObject = msg_send![class!(NSColorSpace), sRGBColorSpace];
        if rep.is_null() {
            return Err("не удалось завести картинку кадра".into());
        }
        let tagged: *mut AnyObject = msg_send![rep, bitmapImageRepByRetaggingWithColorSpace: srgb];
        if tagged.is_null() {
            let _: () = msg_send![rep, release];
            return Err("не удалось завести картинку кадра".into());
        }
        let ctx: *mut AnyObject = msg_send![class!(NSGraphicsContext), graphicsContextWithBitmapImageRep: tagged];
        let _: () = msg_send![class!(NSGraphicsContext), saveGraphicsState];
        let _: () = msg_send![class!(NSGraphicsContext), setCurrentContext: ctx];
        // NSImageInterpolationHigh.
        let _: () = msg_send![ctx, setImageInterpolation: 3usize];
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width as f64, height as f64));
        let zero = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
        // NSCompositingOperationCopy.
        let _: () = msg_send![image, drawInRect: rect, fromRect: zero, operation: 1usize, fraction: 1.0f64];
        let _: () = msg_send![ctx, flushGraphics];
        let _: () = msg_send![class!(NSGraphicsContext), restoreGraphicsState];
        let row: isize = msg_send![tagged, bytesPerRow];
        let data: *const u8 = msg_send![tagged, bitmapData];
        if data.is_null() {
            let _: () = msg_send![rep, release];
            return Err("у картинки кадра нет пикселей".into());
        }
        let mut out = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height as isize {
            out.extend_from_slice(std::slice::from_raw_parts(data.offset(y * row), (width * 4) as usize));
        }
        let _: () = msg_send![rep, release];
        Ok(out)
    }
}
