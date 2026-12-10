use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Layout, MediaId, ObjectId, PlaceholderKind, Size, Slide, SlideId, SlideObject, Theme};

/// Презентация. Слайды и тема лежат в `Arc`: копия презентации дешёвая,
/// а неизменённые слайды делятся между версиями (на этом построена отмена
/// и вычисление «что изменилось»).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Presentation {
    pub title: String,
    pub slide_size: Size,
    pub theme: Arc<Theme>,
    pub slides: Vec<Arc<Slide>>,
    /// «Настройки слайд-шоу» и «Тип презентации» (панель «Документ»).
    #[serde(default)]
    pub show: ShowSettings,
    /// Вид окна документа, как Keynote хранит его в файле. В историю отмены не входит.
    #[serde(default)]
    pub view: ViewSettings,
    /// Авторские цвета комментариев: имя автора — цвет его стикеров. Нет автора — жёлтый.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<crate::AuthorColor>>")]
    pub comment_colors: Vec<crate::AuthorColor>,
    /// Запись показа («Записать слайд-шоу»): голос и когда что показано.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub recording: Option<ShowRecording>,
    /// «Язык и регион» презентации: числа, даты и сортировка в таблицах и диаграммах.
    /// Нет — язык системы.
    #[serde(default)]
    pub locale: crate::DocumentLocale,
    /// Миг открытия документа для СЕГОДНЯ, ТДАТА и СЛЧИС: в файл не пишется.
    #[serde(skip)]
    #[ts(skip)]
    pub formula_moment: crate::DocumentMoment,
    /// Последние котировки АКЦИЯ и АКЦИЯП: файл без сети показывает их, как Keynote.
    #[serde(default, skip_serializing_if = "crate::StockCache::is_empty")]
    #[ts(skip)]
    pub stock_quotes: crate::StockCache,
}

/// Запись показа, как в Keynote: голос докладчика и ход показа по времени.
/// Проигрывание повторяет ход под звук.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ShowRecording {
    /// Голос (медиафайл документа); нет — запись без звука.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub audio: Option<crate::MediaId>,
    /// Длина записи, мс.
    pub duration_ms: u64,
    /// Что было на экране: каждое событие — с этого момента и до следующего.
    pub events: Vec<RecordingEvent>,
}

/// С момента `at_ms` от начала записи на экране слайд `slide`, сыграно `step` шагов.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RecordingEvent {
    pub at_ms: u64,
    pub slide: SlideId,
    pub step: u32,
}

/// Пределы ширины ленты слайдов, точки окна (замерено в Keynote).
pub const NAVIGATOR_WIDTH_MIN: u32 = 140;
pub const NAVIGATOR_WIDTH_MAX: u32 = 302;

/// Пределы высоты панели заметок докладчика под слайдом, точки окна.
pub const NOTES_HEIGHT_MIN: u32 = 40;
pub const NOTES_HEIGHT_MAX: u32 = 2000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ViewSettings {
    /// Ширина ленты слайдов; нет — исходная (наименьшая).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub navigator_width: Option<u32>,
    /// Лента спрятана («Только слайд»).
    pub navigator_hidden: bool,
    /// Масштаб холста, как в Keynote: 1 — точка слайда на точку экрана; нет — «По размеру окна».
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub zoom: Option<f64>,
    /// Под слайдом открыта панель заметок докладчика («Показать заметки докладчика»).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub notes_shown: bool,
    /// Высота панели заметок; нет — исходная.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub notes_height: Option<u32>,
    /// Слева от слайда открыт «Список объектов» («Показать список объектов»).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub object_list_shown: bool,
    /// Комментарии спрятаны («Вид › Скрыть комментарии»).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub comments_hidden: bool,
    /// Свои направляющие слайда спрятаны («Вид › Направляющие › Скрыть направляющие»).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub guides_hidden: bool,
    /// Видны направляющие макета слайда («Вид › Направляющие › Показать направляющие на макете слайда»).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub layout_guides_shown: bool,
    /// «Вид › Световой стол»: сетка миниатюр вместо ленты и слайда. Прежний вид
    /// (лента или «Только слайд») остаётся записан — к нему возвращает двойной щелчок.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub light_table: bool,
    /// Масштаб миниатюр светового стола: 1 — 180 точек в ширину; нет — 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub light_table_scale: Option<f64>,
    /// Флажок светового стола «Скрыть пропущенные слайды».
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub skipped_hidden: bool,
    /// «Вид › Структура»: слева вместо ленты миниатюр — колонка с заголовками и пунктами
    /// слайдов. Со световым столом не бывает вместе.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub outline: bool,
    /// Ширина колонки структуры; нет — исходная (наименьшая).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub outline_width: Option<u32>,
}

/// Пределы ширины колонки структуры, точки окна (замерено в Keynote).
pub const OUTLINE_WIDTH_MIN: u32 = 271;
pub const OUTLINE_WIDTH_MAX: u32 = 460;

/// Пределы масштаба миниатюр светового стола (ползунок Keynote: 50–200 %).
pub const LIGHT_TABLE_SCALE_MIN: f64 = 0.5;
pub const LIGHT_TABLE_SCALE_MAX: f64 = 2.0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ShowSettings {
    /// Начинать показ сразу при открытии файла.
    pub autoplay_on_open: bool,
    /// Повторять показ по кругу.
    pub loop_show: bool,
    /// Перезапустить показ с начала после бездействия, секунды.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub restart_after_idle_s: Option<u32>,
    pub kind: PresentationKind,
    /// Саундтрек: музыка на весь показ (панель «Документ» → «Аудио»).
    pub soundtrack: Soundtrack,
}

/// Саундтрек презентации, как в Keynote: список песен, режим и громкость.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Soundtrack {
    pub mode: SoundtrackMode,
    /// Громкость 0..1.
    pub volume: f64,
    /// Песни по порядку; файлы лежат в медиатеке документа.
    pub tracks: Vec<SoundtrackTrack>,
}

impl Default for Soundtrack {
    fn default() -> Self {
        Self { mode: SoundtrackMode::Off, volume: 1.0, tracks: Vec::new() }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SoundtrackMode {
    /// «Выкл.»: песни в документе остаются, но не играют.
    #[default]
    Off,
    /// «Воспроизвести один раз».
    PlayOnce,
    /// «Воспроизводить по кругу».
    Loop,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SoundtrackTrack {
    pub media: MediaId,
    /// Имя файла, как его показывает список песен.
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum PresentationKind {
    #[default]
    Normal,
    /// Слайды меняются только по ссылкам.
    LinksOnly,
    /// Автовоспроизведение: задержки перед переходом и между сборками.
    SelfPlaying { transition_delay_ms: u32, build_delay_ms: u32 },
}

impl Presentation {
    /// `f` видит документ, как он показан: формулы — в миг его открытия, числа, даты и
    /// сортировка — по его языку и региону.
    pub fn in_document<T>(&self, f: impl FnOnce() -> T) -> T {
        self.formula_moment.run(|| self.stock_quotes.run(|| self.locale.run(f)))
    }

    pub fn slide(&self, id: &SlideId) -> Option<&Slide> {
        self.slides.iter().find(|s| &s.id == id).map(|s| s.as_ref())
    }

    pub fn slide_index(&self, id: &SlideId) -> Option<usize> {
        self.slides.iter().position(|s| &s.id == id)
    }

    /// Макет слайда; если макета нет в теме — первый макет темы.
    pub fn layout_for(&self, slide: &Slide) -> Option<&Layout> {
        self.theme.layout(&slide.layout).or_else(|| self.theme.layouts.first())
    }

    pub fn find_object(&self, id: &ObjectId) -> Option<(&Slide, &SlideObject)> {
        self.slides.iter().find_map(|s| s.object(id).map(|o| (s.as_ref(), o)))
    }

    /// Старые документы хранили в заполнителях слайда копию текста макета
    /// («Заголовок», «Текст»). Теперь этот текст — подсказка, а заполнитель пуст:
    /// такие копии очищаются. Возвращает, сколько заполнителей очищено.
    pub fn clear_layout_prompt_copies(&mut self) -> usize {
        let mut cleared = 0;
        for i in 0..self.slides.len() {
            let Some(layout) = self.layout_for(&self.slides[i]) else { continue };
            let copies: Vec<usize> = self.slides[i]
                .objects
                .iter()
                .enumerate()
                .filter(|(_, o)| o.placeholder.is_some() && o.placeholder != Some(PlaceholderKind::SlideNumber))
                .filter(|(_, o)| {
                    let text = o.text_content().map(|t| t.body.text()).unwrap_or_default();
                    !text.is_empty()
                        && layout.placeholders().any(|l| l.placeholder == o.placeholder && l.text_content().is_some_and(|t| t.body.text() == text))
                })
                .map(|(n, _)| n)
                .collect();
            if copies.is_empty() {
                continue;
            }
            let slide = Arc::make_mut(&mut self.slides[i]);
            for n in copies {
                if let Some(t) = slide.objects[n].text_content_mut() {
                    t.body.clear_keeping_style();
                    cleared += 1;
                }
            }
        }
        cleared
    }
}
