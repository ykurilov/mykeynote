//! Кадры сборок и действий из самого показа: фильм снимает их так, как их играет показ
//! (как фильм Keynote 14.5), а не подменяет сменой стадий.
use mk_model::{BuildEffect, BuildPhase, Document, ObjectContent, Slide, SlideId};

use crate::InteropError;

/// Шаг сборок слайда так, как его играет показ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShowStep {
    /// Идёт сам сразу после предыдущего (или после входа на слайд), без щелчка.
    pub auto: bool,
    /// Когда закончится последняя анимация шага, мс.
    pub duration_ms: u64,
}

/// Начало шага `step` в момент `at_ms` от начала отрезка слайда.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepStart {
    pub step: usize,
    pub at_ms: u64,
}

/// Источник кадров показа. Время внутри слайда только растёт; новый `begin_slide`
/// начинает слайд заново. Кадры определённые: часы анимаций полностью под управлением.
pub trait ShowFrameSource {
    /// Шаги сборок слайда в показе (пусто — сборок нет).
    fn slide_steps(&mut self, slide: &SlideId) -> Result<Vec<ShowStep>, InteropError>;
    /// Поставить слайд, сыграно `steps_done` шагов; шаги `starts` начнутся в свои моменты.
    fn begin_slide(&mut self, slide: &SlideId, steps_done: usize, starts: &[StepStart]) -> Result<(), InteropError>;
    /// Кадр RGBA (`width × height` фильма, sRGB) в момент `local_ms` от начала слайда.
    fn frame(&mut self, local_ms: f64, out: &mut Vec<u8>) -> Result<(), InteropError>;
}

/// Нужен ли слайду показ: у него есть сборки или действия с движением, которые фильм
/// без показа сыграть не может. «Прорисовку линии» и смену кадров галереи фильм рисует сам,
/// «Появление» и медиа движения не имеют.
pub fn slide_needs_show(slide: &Slide) -> bool {
    slide.builds.iter().any(|b| {
        if b.effect.is_media_playback() || matches!(b.effect, BuildEffect::Appear | BuildEffect::LineDraw { .. }) {
            return false;
        }
        let gallery = slide
            .objects
            .iter()
            .any(|o| o.id == b.object && matches!(o.content, ObjectContent::Gallery(_)));
        !(gallery && b.phase == BuildPhase::Action)
    })
}

/// Без показа фильм вышел бы без анимаций: так нельзя, нужна программа.
pub fn require_show(doc: &Document, slides: &[usize]) -> Result<(), InteropError> {
    let missing = slides
        .iter()
        .filter(|&&i| doc.presentation.slides.get(i).is_some_and(|s| slide_needs_show(s)))
        .count();
    if missing == 0 {
        return Ok(());
    }
    Err(InteropError::Write(format!(
        "сборки и действия ({missing} сл.) фильм снимает с показа: откройте презентацию в программе MyKeynote и повторите экспорт"
    )))
}

/// Начала шагов в автовоспроизведении: шаг без щелчка — сразу за предыдущим,
/// по щелчку — через `build_ms` после конца предыдущего. Возвращает начала и конец последнего шага.
pub fn self_playing_starts(steps: &[ShowStep], build_ms: u64) -> (Vec<StepStart>, u64) {
    let mut at = 0u64;
    let mut starts = Vec::with_capacity(steps.len());
    for (step, s) in steps.iter().enumerate() {
        if !s.auto {
            at += build_ms;
        }
        starts.push(StepStart { step, at_ms: at });
        at += s.duration_ms;
    }
    (starts, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn шаг_по_щелчку_ждёт_задержку_анимации_а_без_щелчка_идёт_сразу() {
        let steps = [
            ShowStep { auto: true, duration_ms: 500 },
            ShowStep { auto: false, duration_ms: 1000 },
            ShowStep { auto: true, duration_ms: 300 },
        ];
        let (starts, end) = self_playing_starts(&steps, 2000);
        assert_eq!(
            starts,
            vec![
                StepStart { step: 0, at_ms: 0 },
                StepStart { step: 1, at_ms: 2500 },
                StepStart { step: 2, at_ms: 3500 },
            ]
        );
        assert_eq!(end, 3800);
    }
}
