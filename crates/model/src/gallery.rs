//! «Галерея изображений», как в Keynote 14.5: несколько картинок в одной рамке, видна одна.
//! Кадры листаются стрелками в окне и щелчком на показе; под рамкой — подпись и точки кадров.
//! Вкладок у неё две, как у Keynote: «Галерея» и «Расстановка» — без стиля и обводки.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{MediaId, TextContent};

fn default_true() -> bool {
    true
}

/// Длительность смены кадра галереи по умолчанию в Keynote 14.5 (0,5 с).
pub const GALLERY_TRANSITION_DEFAULT_MS: u32 = 500;
/// «Дистанция перемещения» по умолчанию в Keynote 14.5 (100 %).
pub const GALLERY_TRAVEL_DISTANCE_DEFAULT: f64 = 100.0;

fn gallery_default_ms() -> u32 {
    GALLERY_TRANSITION_DEFAULT_MS
}

fn gallery_default_distance() -> f64 {
    GALLERY_TRAVEL_DISTANCE_DEFAULT
}

/// Направление смены кадра в Галерее изображений (Keynote 14.5: «Справа налево» и «Слева направо»).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GalleryDirection {
    /// «Справа налево» (по умолчанию в Keynote 14.5).
    #[default]
    Left,
    /// «Слева направо».
    Right,
}

/// Эффект смены кадра в Галерее изображений («Анимация › Действие › Изменить» в Keynote 14.5).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum GalleryTransition {
    /// «Нет»: кадры не листаются на показе.
    None,
    /// «Появление» (по умолчанию у новой галереи, 0 с — мгновенная смена).
    #[default]
    Appear,
    /// «Наплыв» (по умолчанию 0,5 с).
    Dissolve {
        #[serde(default = "gallery_default_ms")]
        duration_ms: u32,
    },
    /// «Выцветание и перемещение» (по умолчанию 0,5 с, «Справа налево», дистанция 100 %).
    FadeAndMove {
        #[serde(default = "gallery_default_ms")]
        duration_ms: u32,
        #[serde(default)]
        direction: GalleryDirection,
        /// «Дистанция перемещения», % ширины рамки (0..=100, по умолчанию 100).
        #[serde(default = "gallery_default_distance")]
        travel_distance: f64,
    },
    /// «Смещение внутрь» (по умолчанию 0,5 с, «Справа налево»).
    MoveIn {
        #[serde(default = "gallery_default_ms")]
        duration_ms: u32,
        #[serde(default)]
        direction: GalleryDirection,
    },
}

impl GalleryTransition {
    pub fn is_appear(&self) -> bool {
        matches!(self, Self::Appear)
    }

    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }

    /// Длительность смены кадра, мс (`0` для «Нет» и «Появления»).
    pub fn duration_ms(&self) -> u32 {
        match *self {
            Self::None | Self::Appear => 0,
            Self::Dissolve { duration_ms }
            | Self::FadeAndMove { duration_ms, .. }
            | Self::MoveIn { duration_ms, .. } => duration_ms,
        }
    }
}

/// Кадр галереи.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GalleryImage {
    pub media: MediaId,
    /// «Описание изображения» (alt для людей и агентов).
    #[serde(default)]
    pub description: String,
    /// Своя подпись кадра («Своя для каждого изображения»), пока кадр не виден. У видимого кадра
    /// подпись — `SlideObject::caption` (её правят прямо на слайде); при смене кадра они меняются местами.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub caption: Option<TextContent>,
    /// Имя файла в списке «Изображения».
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub file_name: Option<String>,
}

impl GalleryImage {
    pub fn new(media: MediaId) -> Self {
        Self { media, description: String::new(), caption: None, file_name: None }
    }
}

/// Галерея: кадры по порядку и тот, что виден в окне (с него начинается показ).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GalleryObject {
    #[serde(default)]
    pub images: Vec<GalleryImage>,
    /// Видимый кадр (номер с 0).
    #[serde(default)]
    pub current: u32,
    /// «Подпись»: «Своя для каждого изображения» (как у Keynote по умолчанию) или «Единая для всех»;
    /// видна всегда `SlideObject::caption`.
    #[serde(default = "default_true")]
    pub caption_per_image: bool,
    /// Эффект смены кадра на показе и в фильме («Анимация › Действие», по умолчанию «Появление»).
    #[serde(default, skip_serializing_if = "GalleryTransition::is_appear")]
    #[ts(as = "Option<GalleryTransition>", optional)]
    pub transition: GalleryTransition,
}

impl GalleryObject {
    pub fn new() -> Self {
        Self { caption_per_image: true, ..Default::default() }
    }

    /// Видимый кадр; номер за пределами списка прижимается к последнему.
    pub fn current_image(&self) -> Option<&GalleryImage> {
        self.images.get(self.current_index())
    }

    /// Номер видимого кадра в пределах списка.
    pub fn current_index(&self) -> usize {
        (self.current as usize).min(self.images.len().saturating_sub(1))
    }
}

/// Подпись галереи: как у Keynote 14.5 — по центру под рамкой, крупнее подписи обычного объекта (замер k58: ~24 пт).
pub fn gallery_caption_text(text: &str) -> TextContent {
    let mut t = crate::object_label_text(text);
    t.paragraph_style.align = Some(crate::TextAlign::Center);
    t.char_style.font_size = Some(24.0);
    t
}

/// Нетронутая заготовка подписи галереи: пустой текст, а «Подпись» рисуется подсказкой только в
/// редакторе (Keynote 14.5, k61, k62). Подпись, которую человек сам написал «Подпись», — уже его текст.
pub fn gallery_caption_placeholder() -> TextContent {
    gallery_caption_text("")
}

impl crate::SlideObject {
    /// Подпись, которую видно вне редактора (показ, PowerPoint): у галереи нетронутая заготовка — не подпись.
    pub fn visible_caption(&self) -> Option<&TextContent> {
        self.caption.as_ref().filter(|c| !(matches!(self.content, crate::ObjectContent::Gallery(_)) && c.body.is_empty()))
    }

    /// Показать кадр `index` галереи (стрелки, список «Изображения», щелчок на показе). При «Своей для
    /// каждого изображения» подпись уходит в прежний кадр, а видимой становится подпись нового
    /// (у кадра без своей — заготовка). Не галерея или номер вне списка — ничего.
    pub fn show_gallery_image(&mut self, index: usize) {
        let crate::ObjectContent::Gallery(g) = &mut self.content else { return };
        if index >= g.images.len() {
            return;
        }
        let old = g.current_index();
        g.current = index as u32;
        if old == index || !g.caption_per_image || self.caption.is_none() {
            return;
        }
        if let Some(prev) = g.images.get_mut(old) {
            prev.caption = self.caption.take();
        }
        self.caption = Some(g.images[index].caption.take().unwrap_or_else(gallery_caption_placeholder));
    }

    /// Галерея как обычная картинка видимого кадра (с обрезкой по рамке, как она видна) и её подписью —
    /// для форматов, где галереи нет (PowerPoint). `pixel_size` — размер кадра в пикселях. Не галерея
    /// или пустая галерея — `None`.
    pub fn gallery_as_picture(&self, pixel_size: Option<(u32, u32)>) -> Option<crate::SlideObject> {
        let crate::ObjectContent::Gallery(g) = &self.content else { return None };
        let img = g.current_image()?;
        let fa = self.frame.width / self.frame.height.max(1e-6);
        let crop = pixel_size.filter(|(w, h)| *w > 0 && *h > 0).map(|(w, h)| w as f64 / h as f64).filter(|a| (a - fa).abs() > 1e-3).map(|a| {
            if a > fa {
                let cut = (1.0 - fa / a) / 2.0;
                crate::Crop { left: cut, top: 0.0, right: cut, bottom: 0.0 }
            } else {
                let cut = (1.0 - a / fa) / 2.0;
                crate::Crop { left: 0.0, top: cut, right: 0.0, bottom: cut }
            }
        });
        let mut out = self.clone();
        out.caption = self.visible_caption().cloned();
        out.content = crate::ObjectContent::Image(crate::ImageObject {
            crop,
            description: img.description.clone(),
            file_name: img.file_name.clone(),
            ..crate::ImageObject::new(img.media.clone())
        });
        Some(out)
    }
}

/// Подпись кадра `index` на показе. `None` — подпись выключена или это нетронутая заготовка
/// (пустой текст): на показе её нет (Keynote 14.5, k61, k62).
pub fn gallery_show_caption(obj: &crate::SlideObject, g: &GalleryObject, index: usize) -> Option<TextContent> {
    let caption = obj.caption.as_ref()?;
    let text = if !g.caption_per_image || g.images.is_empty() || index == g.current_index() {
        caption.clone()
    } else {
        g.images.get(index)?.caption.clone()?
    };
    (!text.body.is_empty()).then_some(text)
}

/// Эффект сборки (`BuildEffect`) для смены кадра галереи по `GalleryTransition`.
pub fn gallery_build_effect(transition: &GalleryTransition) -> crate::BuildEffect {
    let dir = |d: GalleryDirection| match d {
        GalleryDirection::Left => crate::Direction::Left,
        GalleryDirection::Right => crate::Direction::Right,
    };
    match *transition {
        GalleryTransition::Dissolve { .. } => crate::BuildEffect::Dissolve,
        GalleryTransition::FadeAndMove { direction, .. } => crate::BuildEffect::FadeAndMove { direction: dir(direction) },
        GalleryTransition::MoveIn { direction, .. } => crate::BuildEffect::MoveIn { direction: dir(direction), bounce: false },
        GalleryTransition::None | GalleryTransition::Appear => crate::BuildEffect::Appear,
    }
}

/// Эффект смены кадра галереи по вставленной сборке «Действие» (обратное к [`gallery_build_effect`]):
/// «Вставить анимацию» на галерею переносит эффект и длительность образца. Дистанция «Выцветания
/// и перемещения» остаётся своя, если у галереи уже был этот эффект. `None` — сборка не смена кадра.
pub fn gallery_transition_from_build(b: &crate::Build, current: &GalleryTransition) -> Option<GalleryTransition> {
    if b.phase != crate::BuildPhase::Action {
        return None;
    }
    let dir = |d: crate::Direction| if d == crate::Direction::Right { GalleryDirection::Right } else { GalleryDirection::Left };
    let duration_ms = b.duration_ms;
    Some(match b.effect {
        crate::BuildEffect::Appear => GalleryTransition::Appear,
        crate::BuildEffect::Dissolve => GalleryTransition::Dissolve { duration_ms },
        crate::BuildEffect::FadeAndMove { direction } => GalleryTransition::FadeAndMove {
            duration_ms,
            direction: dir(direction),
            travel_distance: match *current {
                GalleryTransition::FadeAndMove { travel_distance, .. } => travel_distance,
                _ => gallery_default_distance(),
            },
        },
        crate::BuildEffect::MoveIn { direction, .. } => GalleryTransition::MoveIn { duration_ms, direction: dir(direction) },
        _ => return None,
    })
}

/// Создать одну сборку смены кадра галереи (`phase: Action`).
pub fn make_gallery_action_build(object_id: crate::ObjectId, transition: &GalleryTransition) -> crate::Build {
    crate::Build {
        id: crate::BuildId::random(),
        object: object_id,
        phase: crate::BuildPhase::Action,
        effect: gallery_build_effect(transition),
        trigger: crate::BuildTrigger::OnClick,
        duration_ms: transition.duration_ms(),
        delivery: crate::BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    }
}

/// Привести `Action`-сборки смены кадров галереи в `builds` к числу шагов (`images.len() - 1`
/// при эффекте отличном от «Нет», иначе `0`), как в Keynote 14.5: каждая смена кадра — отдельная
/// сборка со своим положением и запуском. Существующие сборки обновляются на своих местах (сохраняя
/// `id`, позицию и `trigger`), недостающие вставляются сразу после последней существующей сборки
/// галереи (или в конец списка), лишние хвостовые удаляются. Возвращает `true`, если список изменился.
pub fn sync_gallery_builds(
    builds: &mut Vec<crate::Build>,
    object_id: &crate::ObjectId,
    gallery: &GalleryObject,
) -> bool {
    let need = if gallery.images.len() < 2 || gallery.transition.is_none() {
        0
    } else {
        gallery.images.len() - 1
    };
    let positions: Vec<usize> = builds
        .iter()
        .enumerate()
        .filter_map(|(i, b)| (b.object == *object_id && b.phase == crate::BuildPhase::Action).then_some(i))
        .collect();

    if need == 0 {
        if positions.is_empty() {
            return false;
        }
        builds.retain(|b| !(b.object == *object_id && b.phase == crate::BuildPhase::Action));
        return true;
    }

    let effect = gallery_build_effect(&gallery.transition);
    let duration_ms = gallery.transition.duration_ms();
    let mut changed = false;

    for &pos in positions.iter().take(need) {
        let b = &mut builds[pos];
        if b.effect != effect || b.duration_ms != duration_ms {
            b.effect = effect.clone();
            b.duration_ms = duration_ms;
            changed = true;
        }
    }

    if positions.len() > need {
        let mut kept = 0usize;
        builds.retain(|b| {
            if b.object == *object_id && b.phase == crate::BuildPhase::Action {
                kept += 1;
                kept <= need
            } else {
                true
            }
        });
        changed = true;
    } else if positions.len() < need {
        let add = need - positions.len();
        let insert_at = positions.last().map(|&p| p + 1).unwrap_or(builds.len());
        let extras: Vec<crate::Build> = (0..add)
            .map(|_| make_gallery_action_build(object_id.clone(), &gallery.transition))
            .collect();
        builds.splice(insert_at..insert_at, extras);
        changed = true;
    }

    changed
}

impl crate::Slide {
    /// Перенести старые файлы: развернуть отсутствующие или одиночные сборки 3+-кадровых галерей
    /// в отдельные `Action`-сборки по числу смен кадров (`images.len() - 1`).
    pub fn normalize_gallery_builds(&mut self) -> bool {
        let mut changed = false;
        let galleries: Vec<(crate::ObjectId, GalleryObject)> = self
            .objects
            .iter()
            .filter_map(|o| match &o.content {
                crate::ObjectContent::Gallery(g) => Some((o.id.clone(), g.clone())),
                _ => None,
            })
            .collect();
        for (oid, g) in galleries {
            if sync_gallery_builds(&mut self.builds, &oid, &g) {
                changed = true;
            }
        }
        changed
    }
}

impl crate::Presentation {
    /// Привести сборки галерей на всех слайдах к модели отдельных сборок кадров (как в Keynote 14.5).
    pub fn normalize_gallery_builds(&mut self) -> bool {
        let mut changed = false;
        for slide in &mut self.slides {
            let needs = slide.objects.iter().any(|o| {
                let crate::ObjectContent::Gallery(g) = &o.content else { return false };
                let need = if g.images.len() < 2 || g.transition.is_none() { 0 } else { g.images.len() - 1 };
                let have = slide.builds.iter().filter(|b| b.object == o.id && b.phase == crate::BuildPhase::Action).count();
                have != need
            });
            if needs && std::sync::Arc::make_mut(slide).normalize_gallery_builds() {
                changed = true;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Build, BuildDelivery, BuildEffect, BuildId, BuildPhase, BuildTrigger, Frame, LayoutId, ObjectContent, ObjectId, Slide, SlideObject};

    fn gal_with(n: usize, tr: GalleryTransition) -> GalleryObject {
        let mut g = GalleryObject::new();
        g.transition = tr;
        for i in 0..n {
            let mut img = GalleryImage::new(MediaId(format!("m{i}")));
            img.file_name = Some(format!("{i}.png"));
            g.images.push(img);
        }
        g
    }

    #[test]
    fn sync_gallery_builds_creates_updates_expands_trims_and_clears() {
        let oid = ObjectId::from("g1");
        let other = Build {
            id: BuildId::from("b-shape"),
            object: ObjectId::from("sh1"),
            phase: BuildPhase::In,
            effect: BuildEffect::Appear,
            trigger: BuildTrigger::OnClick,
            duration_ms: 0,
            delivery: BuildDelivery::AllAtOnce,
            range: None,
            text_animation: None,
        };
        let mut builds = vec![other.clone()];

        // 3 кадра -> 2 отдельные Action-сборки.
        let g3 = gal_with(3, GalleryTransition::Dissolve { duration_ms: 500 });
        assert!(sync_gallery_builds(&mut builds, &oid, &g3));
        assert_eq!(builds.len(), 3);
        assert_eq!(builds[0].id, other.id);
        assert_eq!(builds[1].phase, BuildPhase::Action);
        assert_eq!(builds[2].phase, BuildPhase::Action);
        assert_ne!(builds[1].id, builds[2].id);

        // Поставим фигуру МЕЖДУ строками галереи и зададим 1-й строке свой trigger.
        builds[1].trigger = BuildTrigger::AfterPrevious { delay_ms: 200 };
        let id1 = builds[1].id.clone();
        let id2 = builds[2].id.clone();
        builds = vec![builds[1].clone(), other.clone(), builds[2].clone()];

        // Смена эффекта обновляет обе строки на местах, не ломая позиции и trigger.
        let g3_move = gal_with(3, GalleryTransition::MoveIn { duration_ms: 600, direction: GalleryDirection::Right });
        assert!(sync_gallery_builds(&mut builds, &oid, &g3_move));
        assert_eq!(builds[0].id, id1);
        assert_eq!(builds[0].trigger, BuildTrigger::AfterPrevious { delay_ms: 200 });
        assert_eq!(builds[0].duration_ms, 600);
        assert_eq!(builds[1].id, other.id);
        assert_eq!(builds[2].id, id2);
        assert_eq!(builds[2].duration_ms, 600);

        // Добавление 4-го кадра вставляет 3-ю сборку сразу после 2-й.
        let g4 = gal_with(4, GalleryTransition::MoveIn { duration_ms: 600, direction: GalleryDirection::Right });
        assert!(sync_gallery_builds(&mut builds, &oid, &g4));
        assert_eq!(builds.len(), 4);
        assert_eq!(builds[0].id, id1);
        assert_eq!(builds[1].id, other.id);
        assert_eq!(builds[2].id, id2);
        assert_eq!(builds[3].object, oid);

        // Уменьшение до 2 кадров оставляет только 1-ю сборку на её месте.
        let g2 = gal_with(2, GalleryTransition::MoveIn { duration_ms: 600, direction: GalleryDirection::Right });
        assert!(sync_gallery_builds(&mut builds, &oid, &g2));
        assert_eq!(builds.len(), 2);
        assert_eq!(builds[0].id, id1);
        assert_eq!(builds[1].id, other.id);

        // Эффект «Нет» убирает все сборки галереи, оставляя фигуру.
        let g_none = gal_with(3, GalleryTransition::None);
        assert!(sync_gallery_builds(&mut builds, &oid, &g_none));
        assert_eq!(builds.len(), 1);
        assert_eq!(builds[0].id, other.id);
    }

    #[test]
    fn normalize_gallery_builds_migrates_legacy_single_and_empty_builds() {
        let g3 = gal_with(3, GalleryTransition::Dissolve { duration_ms: 500 });
        let obj = SlideObject::gallery(Frame::new(0.0, 0.0, 400.0, 300.0), g3);
        let oid = obj.id.clone();
        let shape = Build {
            id: BuildId::from("b-sh"),
            object: ObjectId::from("sh"),
            phase: BuildPhase::In,
            effect: BuildEffect::Appear,
            trigger: BuildTrigger::OnClick,
            duration_ms: 0,
            delivery: BuildDelivery::AllAtOnce,
            range: None,
            text_animation: None,
        };
        let legacy_one = Build {
            id: BuildId::from("b-legacy"),
            object: oid.clone(),
            phase: BuildPhase::Action,
            effect: BuildEffect::Dissolve,
            trigger: BuildTrigger::AfterPrevious { delay_ms: 100 },
            duration_ms: 500,
            delivery: BuildDelivery::AllAtOnce,
            range: None,
            text_animation: None,
        };

        // Старый файл с 1 сборкой перед фигурой разворачивается в 2 сборки перед фигурой, сохраняя trigger первой.
        let mut slide = Slide::new(LayoutId::from("blank"));
        slide.objects = vec![obj.clone()];
        slide.builds = vec![legacy_one.clone(), shape.clone()];
        assert!(slide.normalize_gallery_builds());
        assert_eq!(slide.builds.len(), 3);
        assert_eq!(slide.builds[0].id, legacy_one.id);
        assert_eq!(slide.builds[0].trigger, BuildTrigger::AfterPrevious { delay_ms: 100 });
        assert_eq!(slide.builds[1].object, oid);
        assert_eq!(slide.builds[1].trigger, BuildTrigger::OnClick);
        assert_eq!(slide.builds[2].id, shape.id);

        // Повторный вызов идемпотентен.
        assert!(!slide.normalize_gallery_builds());

        // Старый файл вообще без сборок получает 2 сборки в конец.
        let mut slide0 = Slide::new(LayoutId::from("blank"));
        slide0.objects = vec![SlideObject { content: ObjectContent::Gallery(gal_with(3, GalleryTransition::Appear)), ..obj }];
        slide0.builds = vec![shape.clone()];
        assert!(slide0.normalize_gallery_builds());
        assert_eq!(slide0.builds.len(), 3);
        assert_eq!(slide0.builds[0].id, shape.id);
        assert_eq!(slide0.builds[1].object, oid);
        assert_eq!(slide0.builds[2].object, oid);
    }
}
