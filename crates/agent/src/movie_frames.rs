//! Кадры сборок и действий для фильма: их снимает программа MyKeynote со своего показа.
//! Стадии сборок для картинок по стадиям программа считает там же, где окно экспорта.
//! Без программы (режим файлов) фильм и стадии с такими сборками не выходят — экспорт говорит об этом прямо.
use std::collections::HashMap;

use mk_core::DocId;
use mk_interop::ShowFrameSource;
use mk_model::{Document, SlideId};
use mk_render::BuildStage;

/// Что снимать: документ и его снимок, по которому построен план фильма, размер кадра и вид.
pub struct MovieCaptureRequest<'a> {
    pub doc: &'a DocId,
    /// Показ играет именно этот снимок: правки документа во время экспорта фильм не ломают.
    pub document: &'a Document,
    pub width: u32,
    pub height: u32,
    pub motion_blur: bool,
    pub transparent_background: bool,
}

pub trait MovieFramesHost: Send + Sync {
    /// Открыть съёмку показа для фильма.
    fn open(&self, request: MovieCaptureRequest<'_>) -> Result<Box<dyn ShowFrameSource>, String>;
    /// Стадии сборок снимка `document`: тот же расчёт, что у окна «Экспортировать в» (`pdfBuildStages`).
    /// Слайда нет в ответе — у него нет щелчков, он одна картинка.
    fn build_stages(&self, doc: &DocId, document: &Document) -> Result<HashMap<SlideId, Vec<BuildStage>>, String>;
}
