use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    Build, BuildDelivery, BuildEffect, BuildId, BuildPhase, BuildTrigger, CommentId, Fill, LayoutId,
    ObjectId, SlideId, SlideObject, TextBody, Transition,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Slide {
    pub id: SlideId,
    /// Макет темы, из которого создан слайд (фон и декор макета рисуются под объектами слайда).
    pub layout: LayoutId,
    /// Свой фон слайда вместо фона макета/темы.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub background: Option<Fill>,
    /// Объекты снизу вверх (последний — сверху).
    #[serde(default)]
    pub objects: Vec<SlideObject>,
    /// Заметки докладчика.
    #[serde(default)]
    pub notes: String,
    /// Заметки с оформлением (жирный, курсив, подчёркнутый, шрифт, кегль), как у Keynote.
    /// Есть — их текст равен `notes`; нет — заметки простым текстом.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub notes_body: Option<TextBody>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub transition: Option<Transition>,
    #[serde(default)]
    pub builds: Vec<Build>,
    /// Пропускать при показе.
    #[serde(default)]
    pub skipped: bool,
    /// Группа слайдов: сдвиг миниатюры вправо (0 — верхний уровень). Не больше
    /// чем на шаг правее предыдущего слайда и не больше [`MAX_SLIDE_INDENT`].
    #[serde(default)]
    pub indent: u8,
    /// Группа под этим слайдом свёрнута в навигаторе (в показе её слайды идут как обычно).
    #[serde(default)]
    pub collapsed: bool,
    /// Комментарии-стикеры, как в Keynote. В показ и экспорт не попадают.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<SlideComment>>", optional)]
    pub comments: Vec<SlideComment>,
    /// Свои направляющие слайда, как в Keynote: вытягиваются из линеек, объекты к ним
    /// прилипают. В показ и экспорт картинок не попадают.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<SlideGuide>>", optional)]
    pub guides: Vec<SlideGuide>,
}

/// Своя направляющая слайда или макета.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SlideGuide {
    pub axis: GuideAxis,
    /// Место в пунктах от левого края слайда (вертикальная) или от верхнего (горизонтальная).
    pub position: f64,
}

/// Направление линии: горизонтальная тянется из верхней линейки и стоит на высоте `position`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum GuideAxis {
    Horizontal,
    Vertical,
}

/// «Вид › Комментарии › Авторский цвет» Keynote: цвет стикеров автора.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CommentColor {
    #[default]
    Yellow,
    Green,
    Blue,
    Pink,
    Purple,
    Turquoise,
    Orange,
    Red,
    Brown,
    BlueGray,
}

/// Авторский цвет одного автора комментариев.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthorColor {
    pub author: String,
    pub color: CommentColor,
}

/// Комментарий к слайду: стикер с автором, временем и текстом.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SlideComment {
    pub id: CommentId,
    pub author: String,
    /// Время создания, ISO 8601 в UTC.
    pub created: String,
    pub text: String,
    /// Объект, к которому прикреплён стикер (стоит у его левого верхнего угла).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub object: Option<ObjectId>,
    /// Место стикера на слайде, если объекта нет.
    pub x: f64,
    pub y: f64,
}

/// Наибольший сдвиг слайда в группе.
pub const MAX_SLIDE_INDENT: u8 = 5;

impl Slide {
    pub fn new(layout: LayoutId) -> Self {
        Self {
            id: SlideId::random(),
            layout,
            background: None,
            objects: Vec::new(),
            notes: String::new(),
            notes_body: None,
            transition: None,
            builds: Vec::new(),
            skipped: false,
            indent: 0,
            collapsed: false,
            comments: Vec::new(),
            guides: Vec::new(),
        }
    }

    /// Слайд по макету: пустые копии заполнителей макета с новыми id
    /// (текст макета — подсказка, см. [`SlideObject::placeholder_copy`]).
    pub fn from_layout(layout: &crate::Layout) -> Self {
        let mut slide = Slide::new(layout.id.clone());
        slide.objects = layout
            .placeholders()
            // Номер слайда в Keynote по умолчанию выключен («Оформление»).
            .filter(|o| o.placeholder != Some(crate::PlaceholderKind::SlideNumber))
            .map(|o| {
                let mut o = o.placeholder_copy();
                o.id = ObjectId::random();
                o
            })
            .collect();
        slide
    }

    pub fn object(&self, id: &ObjectId) -> Option<&SlideObject> {
        self.objects.iter().find(|o| &o.id == id)
    }

    /// Найти объект по id на слайде, включая вложенные внутрь групп.
    pub fn find_object(&self, id: &ObjectId) -> Option<&SlideObject> {
        fn walk<'a>(objs: &'a [SlideObject], id: &ObjectId) -> Option<&'a SlideObject> {
            for o in objs {
                if &o.id == id {
                    return Some(o);
                }
                if let crate::ObjectContent::Group(g) = &o.content {
                    if let Some(found) = walk(&g.objects, id) {
                        return Some(found);
                    }
                }
            }
            None
        }
        walk(&self.objects, id)
    }

    pub fn object_index(&self, id: &ObjectId) -> Option<usize> {
        self.objects.iter().position(|o| &o.id == id)
    }

    /// Начинается ли видео/аудио по нажатию (замер Keynote 14.5):
    /// `true`, если нет сборки запуска или первая сборка запуска идёт `OnClick`;
    /// `false`, если первая сборка запуска идёт автоматически (`AfterPrevious` или `WithPrevious`,
    /// в том числе `StartMovie WithPrevious` после клик-сборки другого объекта).
    pub fn media_starts_on_click(&self, id: &ObjectId) -> bool {
        match self.builds.iter().find(|b| {
            &b.object == id && matches!(b.effect, BuildEffect::StartMovie | BuildEffect::StartAudio)
        }) {
            Some(b) => matches!(b.trigger, BuildTrigger::OnClick),
            None => true,
        }
    }

    /// Переключить «Начинать воспроизведение по нажатию» для видео/аудио через список сборок,
    /// как в Keynote 14.5: автостарт — это сборка `StartMovie`/`StartAudio` с `AfterPrevious { delay_ms: 0 }`.
    pub fn set_media_start_on_click(&mut self, id: &ObjectId, is_video: bool, start_on_click: bool) {
        set_media_start_on_click_in_builds(&mut self.builds, id, is_video, start_on_click);
    }
}

/// Обновить или вставить сборку `StartMovie`/`StartAudio` в список сборок слайда.
///
/// Поведение сверено с Keynote 14.5:
/// - если сборка запуска уже есть — меняется только её триггер (`OnClick` ↔ `AfterPrevious { delay_ms: 0 }`);
/// - если сборки запуска нет — новая вставляется так, чтобы не сдвигать момент запуска чужих сборок:
///   после визуального появления объекта (пропуская сразу следующие `WithPrevious`, привязанные к нему)
///   или в блок ведущих автостартов в начале списка (`duration_ms = 0`, не меняет время чужих сборок).
pub fn set_media_start_on_click_in_builds(
    builds: &mut Vec<Build>,
    id: &ObjectId,
    is_video: bool,
    start_on_click: bool,
) {
    let existing = builds.iter().position(|b| {
        &b.object == id && matches!(b.effect, BuildEffect::StartMovie | BuildEffect::StartAudio)
    });
    if start_on_click {
        if let Some(pos) = existing {
            builds[pos].trigger = BuildTrigger::OnClick;
        }
        return;
    }
    if let Some(pos) = existing {
        if matches!(builds[pos].trigger, BuildTrigger::OnClick) {
            builds[pos].trigger = BuildTrigger::AfterPrevious { delay_ms: 0 };
        }
        return;
    }
    let build = Build {
        id: BuildId::random(),
        object: id.clone(),
        phase: BuildPhase::In,
        effect: if is_video { BuildEffect::StartMovie } else { BuildEffect::StartAudio },
        trigger: BuildTrigger::AfterPrevious { delay_ms: 0 },
        duration_ms: 0,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    };
    let insert_at = if let Some(vis_in) = builds
        .iter()
        .rposition(|b| &b.object == id && b.phase == BuildPhase::In && !b.effect.is_media_playback())
    {
        // Пропускаем сборки `WithPrevious`, идущие одновременно с визуальным появлением,
        // чтобы вставка `StartMovie (AfterPrevious)` не сдвинула их на конец эффекта появления.
        let mut idx = vis_in + 1;
        while idx < builds.len() && matches!(builds[idx].trigger, BuildTrigger::WithPrevious) {
            idx += 1;
        }
        idx
    } else {
        // Медиа видно с момента входа на слайд — ставим автозапуск в ведущий блок «После перехода»
        // (до возможных `StopMovie`/`StopAudio` и не разрывая чужие группы `WithPrevious`).
        builds
            .iter()
            .take_while(|b| {
                matches!(b.effect, BuildEffect::StartMovie | BuildEffect::StartAudio)
                    && !matches!(b.trigger, BuildTrigger::OnClick)
            })
            .count()
    };
    builds.insert(insert_at, build);
}
