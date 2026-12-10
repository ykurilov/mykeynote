//! Показ презентации из пульта: то же, что меню «Воспроизведение» и клавиши
//! в окне показа. Окна показа есть только у приложения, поэтому сам показ
//! ведёт [`Player`], который приложение отдаёт пульту; без приложения
//! инструмент `play` объясняет, что нужно открыть MyKeynote.
use mk_core::{DocId, Workspace};
use mk_model::SlideId;

use crate::output::{AResult, AgentError, ToolOutput};
use crate::values::Fields;

/// Ход показа — как клавиши в окне показа.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayMove {
    /// Следующий шаг: анимация или слайд (щелчок, пробел).
    Next,
    /// Шаг назад.
    Prev,
    /// К следующему слайду, минуя анимации.
    NextSlide,
    PrevSlide,
    /// Тот же шаг, что щелчок, но сразу: без анимации и перехода.
    SkipNext,
    First,
    Last,
    /// Назад по истории переходов.
    Back,
    /// К слайду с номером (с 1).
    Slide(u32),
}

impl PlayMove {
    /// Когда показ уже дошёл до конца (чёрный экран), ход вперёд ничего не делает:
    /// идти некуда, а окно он не закрывает. Окно показа на него не отвечает.
    /// Пока стоит пауза, ход нужен: он её снимает.
    pub fn does_nothing_when(&self, ended: bool, paused: bool) -> bool {
        ended && !paused && matches!(self, PlayMove::Next | PlayMove::NextSlide | PlayMove::SkipNext)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PauseScreen {
    Black,
    White,
    Freeze,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlayRequest {
    /// Начать показ документа; `windowed` меняет режим, как пункт меню «В окне» / «В полноэкранном режиме».
    /// `presenter` — «Включить экран докладчика в полноэкранном режиме» для этого показа
    /// (без него — по настройке окна); при одном экране не действует, как у Keynote.
    Start { doc: DocId, slide: Option<SlideId>, windowed: Option<bool>, presenter: Option<bool> },
    Stop,
    Go(PlayMove),
    Pause(PauseScreen),
    Resume,
    /// Вывести вперёд окно докладчика.
    Presenter,
    /// Клавиша X: поменять местами экраны показа и докладчика (при двух экранах).
    SwapDisplays,
    Status,
}

/// Что сейчас с показом.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayStatus {
    pub running: bool,
    /// Выбран режим «В окне» (иначе — полный экран).
    pub windowed: bool,
    pub presenter: bool,
    /// Показываемый слайд (с 1) и шаг анимации на нём.
    pub slide: Option<u32>,
    pub step: Option<u32>,
    pub slides: Option<u32>,
    /// Показ дошёл до конца (чёрный экран «конец показа»).
    pub ended: bool,
    pub paused: Option<PauseScreen>,
}

/// Окна показа приложения.
pub trait Player: Send + Sync {
    fn play(&self, request: PlayRequest) -> Result<PlayStatus, String>;
}

pub(crate) const NO_APP: &str = "play needs the MyKeynote app: slideshow windows belong to it. Open MyKeynote and call play again (other tools switch to live mode by themselves)";

pub(crate) fn play(ws: &Workspace, player: Option<&dyn Player>, f: &Fields, doc: impl FnOnce() -> AResult<DocId>) -> AResult<ToolOutput> {
    f.allow(&["action", "doc", "slide", "mode", "presenter", "screen"])?;
    let player = player.ok_or_else(|| AgentError::new(NO_APP))?;
    let action = f.str("action")?.unwrap_or("status");
    let allow_only = |keys: &[&str]| -> AResult<()> {
        // doc можно передать всегда: агенты часто передают его в каждый вызов.
        for k in ["slide", "mode", "presenter", "screen"] {
            if f.has(k) && !keys.contains(&k) {
                return Err(AgentError::new(format!("play {action} does not take {k}")));
            }
        }
        Ok(())
    };
    let request = match action {
        "start" => {
            allow_only(&["slide", "mode", "presenter"])?;
            let doc = doc()?;
            let slide = match f.get("slide") {
                None => None,
                Some(_) => {
                    let n = slide_number(ws, &doc, f)?;
                    Some(ws.snapshot(&doc)?.presentation.slides[n as usize - 1].id.clone())
                }
            };
            let windowed = match f.str("mode")? {
                None => None,
                Some("window") => Some(true),
                Some("fullscreen") => Some(false),
                Some(m) => return Err(AgentError::new(format!("mode '{m}': use window or fullscreen"))),
            };
            let presenter = f.bool("presenter")?;
            PlayRequest::Start { doc, slide, windowed, presenter }
        }
        "goto" => {
            allow_only(&["slide"])?;
            if !f.has("slide") {
                return Err(AgentError::new("play goto needs slide (number from 1 or slide id)"));
            }
            let doc = doc()?;
            PlayRequest::Go(PlayMove::Slide(slide_number(ws, &doc, f)?))
        }
        "pause" => {
            allow_only(&["screen"])?;
            PlayRequest::Pause(match f.str("screen")?.unwrap_or("black") {
                "black" => PauseScreen::Black,
                "white" => PauseScreen::White,
                "freeze" => PauseScreen::Freeze,
                s => return Err(AgentError::new(format!("screen '{s}': use black, white or freeze"))),
            })
        }
        simple => {
            allow_only(&[])?;
            match simple {
                "stop" => PlayRequest::Stop,
                "status" => PlayRequest::Status,
                "resume" => PlayRequest::Resume,
                "presenter" => PlayRequest::Presenter,
                "swapDisplays" => PlayRequest::SwapDisplays,
                "next" => PlayRequest::Go(PlayMove::Next),
                "prev" => PlayRequest::Go(PlayMove::Prev),
                "nextSlide" => PlayRequest::Go(PlayMove::NextSlide),
                "prevSlide" => PlayRequest::Go(PlayMove::PrevSlide),
                "skipNext" => PlayRequest::Go(PlayMove::SkipNext),
                "first" => PlayRequest::Go(PlayMove::First),
                "last" => PlayRequest::Go(PlayMove::Last),
                "back" => PlayRequest::Go(PlayMove::Back),
                other => return Err(AgentError::new(format!("unknown play action '{other}'; actions: {ACTIONS}"))),
            }
        }
    };
    let needs_show = matches!(request, PlayRequest::Go(_) | PlayRequest::Pause(_) | PlayRequest::Resume | PlayRequest::Presenter | PlayRequest::SwapDisplays);
    if needs_show && !player.play(PlayRequest::Status).map_err(AgentError::new)?.running {
        return Err(AgentError::new(format!("no slideshow is running: call play {{action:\"start\"}} first (then {action})")));
    }
    let status = player.play(request).map_err(AgentError::new)?;
    Ok(ToolOutput::text_only(describe(&status)))
}

pub(crate) const ACTIONS: &str = "start, stop, status, next, prev, nextSlide, prevSlide, skipNext, first, last, back, goto, pause, resume, presenter, swapDisplays";

fn slide_number(ws: &Workspace, doc: &DocId, f: &Fields) -> AResult<u32> {
    let p = ws.snapshot(doc)?.presentation;
    let n = p.slides.len();
    let v = f.get("slide").expect("checked by caller");
    let i = match v {
        serde_json::Value::Number(x) => x.as_u64().map(|x| x as usize),
        serde_json::Value::String(s) => s.parse().ok().or_else(|| p.slide_index(&s.as_str().into()).map(|i| i + 1)),
        _ => None,
    };
    i.filter(|i| (1..=n).contains(i)).map(|i| i as u32).ok_or_else(|| AgentError::new(format!("slide {v} not found: the presentation has {n} slides (1..{n})")))
}

fn describe(s: &PlayStatus) -> String {
    let mode = if s.windowed { "window" } else { "fullscreen" };
    if !s.running {
        return format!("slideshow: not running; mode: {mode}");
    }
    let mut out = format!("slideshow: running; mode: {mode}");
    if s.ended {
        out.push_str("; at the end (black screen; prev goes back, stop closes)");
    } else if let Some(n) = s.slide {
        out.push_str(&format!("; slide {n}"));
        if let Some(total) = s.slides {
            out.push_str(&format!(" of {total}"));
        }
        if let Some(step) = s.step.filter(|st| *st > 0) {
            out.push_str(&format!(", build step {step}"));
        }
    } else {
        out.push_str("; loading");
    }
    if let Some(p) = s.paused {
        out.push_str(&format!("; paused ({})", match p {
            PauseScreen::Black => "black screen",
            PauseScreen::White => "white screen",
            PauseScreen::Freeze => "frozen",
        }));
    }
    out.push_str(if s.presenter { "; presenter window shown" } else { "; presenter window hidden" });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_moves_do_nothing_at_the_end_and_others_still_work() {
        for m in [PlayMove::Next, PlayMove::NextSlide, PlayMove::SkipNext] {
            assert!(m.does_nothing_when(true, false), "{m:?}");
            assert!(!m.does_nothing_when(false, false), "{m:?}: показ идёт");
        }
        for m in [PlayMove::Prev, PlayMove::PrevSlide, PlayMove::First, PlayMove::Last, PlayMove::Back, PlayMove::Slide(2)] {
            assert!(!m.does_nothing_when(true, false), "{m:?}");
        }
    }

    #[test]
    fn forward_move_at_the_end_still_lifts_a_pause() {
        for m in [PlayMove::Next, PlayMove::NextSlide, PlayMove::SkipNext] {
            assert!(!m.does_nothing_when(true, true), "{m:?}: пауза стоит, ход её снимает");
        }
    }
}
