//! Фильм снимает сборки и действия с показа: отрезок слайда со сборками целиком из кадров показа,
//! шаги начинаются в моменты автовоспроизведения, без показа — явная ошибка, а не фильм без анимаций.
use std::sync::Arc;

use mk_interop::movie::show_frames::{ShowFrameSource, ShowStep, StepStart};
use mk_interop::movie::timeline::{plan_movie_timeline_with_show, SegmentKind};
use mk_interop::movie::{MovieFrameRate, MovieOptions, MoviePlayback, MovieResolution, SlideRange};
use mk_interop::InteropError;
use mk_model::*;
use mk_themes::{default_theme, new_presentation};

fn slide(id: &str, bg: Color, effect: Option<BuildEffect>) -> Slide {
    let mut s = Slide::new(LayoutId("blank".into()));
    s.id = SlideId(id.into());
    s.background = Some(Fill::solid(bg));
    let rect = SlideObject::shape(Frame::new(300.0, 200.0, 600.0, 400.0), ShapeGeometry::Rectangle, Fill::solid(Color::WHITE));
    if let Some(effect) = effect {
        s.builds.push(Build {
            id: BuildId(format!("{id}-b")),
            object: rect.id.clone(),
            phase: BuildPhase::In,
            effect,
            trigger: BuildTrigger::OnClick,
            duration_ms: 1000,
            delivery: BuildDelivery::AllAtOnce,
            range: None,
            text_animation: None,
        });
    }
    s.objects = vec![rect];
    s
}

fn doc() -> Document {
    let mut p = new_presentation(default_theme());
    let mut s1 = slide("s1", Color::rgb(220, 40, 40), Some(BuildEffect::Dissolve));
    s1.transition = Some(Transition { effect: TransitionEffect::Dissolve, duration_ms: 500, trigger: TransitionTrigger::OnClick });
    p.slides = vec![Arc::new(s1), Arc::new(slide("s2", Color::rgb(30, 90, 220), None))];
    Document { presentation: p, media: MediaLibrary::default() }
}

fn options() -> MovieOptions {
    MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 3.0, build_delay_s: 1.0 },
        slides: SlideRange::All,
        resolution: MovieResolution::Custom { width: 320, height: 180 },
        frame_rate: MovieFrameRate::Fps24,
        ..Default::default()
    }
}

/// Показ-заглушка: сборка идёт 1 с; кадр — сплошной цвет, по которому видно момент.
#[derive(Default)]
struct FakeShow {
    begun: Vec<(String, usize, Vec<StepStart>)>,
    frames: Vec<f64>,
}

impl ShowFrameSource for FakeShow {
    fn slide_steps(&mut self, slide: &SlideId) -> Result<Vec<ShowStep>, InteropError> {
        Ok(if slide.0 == "s1" { vec![ShowStep { auto: false, duration_ms: 1000 }] } else { vec![] })
    }
    fn begin_slide(&mut self, slide: &SlideId, steps_done: usize, starts: &[StepStart]) -> Result<(), InteropError> {
        self.begun.push((slide.0.clone(), steps_done, starts.to_vec()));
        Ok(())
    }
    fn frame(&mut self, local_ms: f64, out: &mut Vec<u8>) -> Result<(), InteropError> {
        self.frames.push(local_ms);
        let px = [0u8, (local_ms / 20.0).min(255.0) as u8, 0, 255];
        out.clear();
        out.extend(std::iter::repeat_n(px, 320 * 180).flatten());
        Ok(())
    }
}

#[test]
fn слайд_со_сборкой_один_отрезок_показа_шаг_по_щелчку_через_задержку_сборки() {
    let doc = doc();
    let mut show = FakeShow::default();
    let tl = plan_movie_timeline_with_show(&doc, &options(), Some(&mut show)).unwrap();
    let shown: Vec<_> = tl
        .segments
        .iter()
        .filter_map(|s| match &s.kind {
            SegmentKind::ShowSlide { slide_index, steps_done, starts, .. } => Some((*slide_index, *steps_done, starts.clone(), s.end_ms - s.start_ms)),
            _ => None,
        })
        .collect();
    // 1 с задержки до щелчка + 1 с сборки + 3 с на слайде.
    assert_eq!(shown, vec![(0, 0, vec![StepStart { step: 0, at_ms: 1000 }], 5000)]);
    // Слайд без сборок — как раньше, из кадров самого фильма.
    assert!(tl.segments.iter().any(|s| matches!(&s.kind, SegmentKind::Hold(k) if k.slide_index == 1)));
    assert_eq!(tl.duration_ms, 5000 + 500 + 3000);
}

#[cfg(target_os = "macos")]
#[test]
fn без_показа_фильм_со_сборками_не_выходит_молча() {
    let dir = tempfile::tempdir().unwrap();
    let fonts = mk_render::FontLibrary::bundled_only();
    let err = mk_interop::export_movie_to_path(&doc(), &fonts, &options(), &dir.path().join("a.m4v")).unwrap_err();
    assert!(err.to_string().contains("откройте презентацию в программе MyKeynote"), "{err}");
    assert!(!dir.path().join("a.m4v").exists());
}

#[cfg(target_os = "macos")]
#[test]
fn фильм_берёт_кадры_слайда_со_сборкой_у_показа_по_часам_фильма() {
    use std::sync::atomic::AtomicBool;
    let dir = tempfile::tempdir().unwrap();
    let fonts = mk_render::FontLibrary::bundled_only();
    let mut show = FakeShow::default();
    let stats = mk_interop::export_movie_with_show(
        &doc(),
        &fonts,
        &options(),
        &dir.path().join("a.m4v"),
        &AtomicBool::new(false),
        None,
        Some(&mut show),
    )
    .unwrap();
    assert_eq!(stats.duration_ms, 8500);
    assert_eq!(show.begun[0], ("s1".into(), 0, vec![StepStart { step: 0, at_ms: 1000 }]));
    // Каждый кадр отрезка — у показа, по часам фильма и по порядку: 24 к/с, 5 с.
    let in_slide: Vec<f64> = show.frames.iter().copied().filter(|&t| t < 5000.0).collect();
    assert!(in_slide.len() >= 120, "{}", in_slide.len());
    assert!(in_slide.windows(2).all(|w| w[1] >= w[0]));
    assert!(in_slide.iter().any(|&t| (t - 1500.0).abs() < 42.0));
}
