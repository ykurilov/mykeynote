//! Показ по просьбе агента (`play`): тот же вход, что у меню «Воспроизведение»
//! (`show_start`, `show_stop`, пункты режима), и те же события, что шлёт
//! окно докладчика окну показа (`show-nav`). Раскладку окон показа не трогает.
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Listener, Manager, Runtime};

use mk_agent::play::{PauseScreen, PlayMove, PlayRequest, PlayStatus, Player};

/// Сколько ждать, пока окно показа сообщит новое положение.
const STATE_WAIT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Default, Deserialize)]
struct ShowPosition {
    slide: u32,
    step: u32,
}

/// Состояние, которое окно показа публикует событием `show-state` (show/channel.ts).
#[derive(Debug, Clone, Default, Deserialize)]
struct ShowState {
    position: Option<ShowPosition>,
    #[serde(default)]
    ended: bool,
    #[serde(default)]
    paused: Option<String>,
}

#[derive(Default)]
struct Latest {
    state: Option<ShowState>,
    /// Растёт с каждым событием: по нему видно, что окно показа ответило.
    seq: u64,
}

pub struct AppPlayer<R: Runtime> {
    app: AppHandle<R>,
    latest: Arc<(Mutex<Latest>, Condvar)>,
}

impl<R: Runtime> AppPlayer<R> {
    pub fn new(app: &AppHandle<R>) -> Self {
        let latest: Arc<(Mutex<Latest>, Condvar)> = Arc::default();
        let sink = latest.clone();
        app.listen_any("show-state", move |e| {
            let Ok(state) = serde_json::from_str::<ShowState>(e.payload()) else { return };
            let (m, cv) = &*sink;
            let mut l = m.lock().unwrap();
            l.state = Some(state);
            l.seq += 1;
            cv.notify_all();
        });
        Self { app: app.clone(), latest }
    }

    fn windows(&self, prefix: &str) -> Vec<tauri::WebviewWindow<R>> {
        self.app.webview_windows().into_iter().filter(|(l, _)| l.starts_with(prefix)).map(|(_, w)| w).collect()
    }

    /// (показ закончен, стоит пауза) по последнему состоянию окна показа.
    fn ended_and_paused(&self) -> (bool, bool) {
        self.latest.0.lock().unwrap().state.as_ref().map_or((false, false), |s| (s.ended, s.paused.is_some()))
    }

    fn seq(&self) -> u64 {
        self.latest.0.lock().unwrap().seq
    }

    /// Дождаться события новее `after` (окно показа загрузилось или сделало ход).
    fn wait_after(&self, after: u64) {
        let (m, cv) = &*self.latest;
        let guard = m.lock().unwrap();
        let _ = cv.wait_timeout_while(guard, STATE_WAIT, |l| l.seq <= after);
    }

    fn status(&self) -> PlayStatus {
        let running = !self.windows("show-").is_empty();
        let mut s = PlayStatus { running, windowed: crate::show::windowed_mode(&self.app), presenter: self.windows("presenter-").iter().any(|w| w.is_visible().unwrap_or(false)), ..Default::default() };
        if !running {
            return s;
        }
        if let Some(st) = self.latest.0.lock().unwrap().state.clone() {
            s.ended = st.ended;
            s.slide = st.position.as_ref().map(|p| p.slide + 1);
            s.step = st.position.as_ref().map(|p| p.step);
            s.paused = st.paused.as_deref().and_then(|p| match p {
                "black" => Some(PauseScreen::Black),
                "white" => Some(PauseScreen::White),
                "freeze" => Some(PauseScreen::Freeze),
                _ => None,
            });
        }
        s.slides = self.showing_doc().and_then(|d| self.app.state::<crate::AppState>().workspace.summary(&mk_core::DocId(d)).ok()).map(|sm| sm.slide_count);
        s
    }

    /// Документ идущего показа — из адреса окна показа.
    fn showing_doc(&self) -> Option<String> {
        let url = self.windows("show-").first()?.url().ok()?;
        url.query_pairs().find(|(k, _)| k == "doc").map(|(_, v)| v.into_owned())
    }

    fn nav(&self, payload: Value) -> Result<(), String> {
        let before = self.seq();
        self.app.emit("show-nav", payload).map_err(|e| e.to_string())?;
        self.wait_after(before);
        Ok(())
    }
}

impl<R: Runtime> Player for AppPlayer<R> {
    fn play(&self, request: PlayRequest) -> Result<PlayStatus, String> {
        match request {
            PlayRequest::Status => {}
            PlayRequest::Start { doc, slide, windowed, presenter } => {
                if let Some(w) = windowed {
                    crate::show::handle_menu(&self.app, if w { crate::show::MODE_WINDOW } else { crate::show::MODE_FULLSCREEN });
                }
                let aspect = self.app.state::<crate::AppState>().workspace.snapshot(&doc).ok().map(|d| d.presentation.slide_size).filter(|s| s.height > 0.0).map(|s| s.width / s.height);
                {
                    let mut l = self.latest.0.lock().unwrap();
                    l.state = None;
                }
                let before = self.seq();
                let app = self.app.clone();
                // Окна создаются на главном потоке, как из меню.
                let (tx, rx) = std::sync::mpsc::channel();
                self.app
                    .run_on_main_thread(crate::appkit_guard::guarded_or_tell(&self.app, "начать показ", move || {
                        let _ = tx.send(crate::show::show_start(app, doc.0, slide.map(|s| s.0), None, aspect, None, None, None, presenter));
                    }))
                    .map_err(|e| e.to_string())?;
                rx.recv_timeout(Duration::from_secs(20)).map_err(|_| "the app did not open the slideshow windows".to_string())??;
                self.wait_after(before);
            }
            PlayRequest::Stop => {
                let app = self.app.clone();
                let (tx, rx) = std::sync::mpsc::channel();
                self.app
                    .run_on_main_thread(crate::appkit_guard::guarded_or_tell(&self.app, "остановить показ", move || {
                        crate::show::show_stop(app);
                        let _ = tx.send(());
                    }))
                    .map_err(|e| e.to_string())?;
                let _ = rx.recv_timeout(Duration::from_secs(20));
                // Окна закрываются не сразу: ответ «показ идёт» после stop сбивал агента.
                let deadline = std::time::Instant::now() + Duration::from_secs(3);
                while !self.windows("show-").is_empty() && std::time::Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            // Показ уже закончен и паузы нет: вперёд идти некуда, окно показа не ответит. Не ждём его, сразу «ended».
            PlayRequest::Go(m) if { let (ended, paused) = self.ended_and_paused(); m.does_nothing_when(ended, paused) } => {}
            PlayRequest::Go(m) => self.nav(match m {
                PlayMove::Next => json!("next"),
                PlayMove::Prev => json!("prev"),
                PlayMove::NextSlide => json!("nextSlide"),
                PlayMove::PrevSlide => json!("prevSlide"),
                PlayMove::SkipNext => json!("skipNext"),
                PlayMove::First => json!("first"),
                PlayMove::Last => json!("last"),
                PlayMove::Back => json!("back"),
                PlayMove::Slide(n) => json!({ "goTo": n }),
            })?,
            PlayRequest::Pause(p) => self.nav(json!({ "pause": match p {
                PauseScreen::Black => "black",
                PauseScreen::White => "white",
                PauseScreen::Freeze => "freeze",
            } }))?,
            PlayRequest::Resume => self.nav(json!("resume"))?,
            PlayRequest::SwapDisplays => crate::show::show_swap_displays(self.app.clone()),
            PlayRequest::Presenter => {
                if self.windows("presenter-").is_empty() {
                    return Err("no slideshow is running; start one first".into());
                }
                crate::show::show_focus_presenter(self.app.clone());
            }
        }
        Ok(self.status())
    }
}
