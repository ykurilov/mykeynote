//! «Галерея изображений» для агента: `addGallery` и поля `update` галереи — кадры,
//! видимый кадр, подписи и «Описание изображения», как вкладка «Галерея» Keynote 14.5.
use serde_json::Value;

use mk_core::Command;
use mk_model::*;

use super::{image, EditCtx};
use crate::output::{AResult, AgentError};
use crate::values::Fields;

pub(super) const GALLERY_FIELDS: &[&str] = &["addImages", "removeImage", "moveImage", "current", "captionPerImage", "imageCaption", "imageDescription", "transition"];

/// Длительность смены кадра галереи в инспекторе Keynote: 0,1..60 с.
const MIN_TRANSITION_MS: u32 = 100;
const MAX_TRANSITION_MS: u32 = 60_000;

/// Разбор эффекта смены кадра галереи из строки (`none`, `appear`, `dissolve`, `fadeAndMove`, `moveIn`)
/// или объекта `{ type, durationMs?, direction?, travelDistance? }`.
fn parse_gallery_transition(v: &Value) -> AResult<GalleryTransition> {
    if v.is_null() {
        return Ok(GalleryTransition::Appear);
    }
    if let Some(s) = v.as_str() {
        return match s {
            "none" => Ok(GalleryTransition::None),
            "appear" => Ok(GalleryTransition::Appear),
            "dissolve" => Ok(GalleryTransition::Dissolve { duration_ms: GALLERY_TRANSITION_DEFAULT_MS }),
            "fadeAndMove" => Ok(GalleryTransition::FadeAndMove {
                duration_ms: GALLERY_TRANSITION_DEFAULT_MS,
                direction: GalleryDirection::Left,
                travel_distance: GALLERY_TRAVEL_DISTANCE_DEFAULT,
            }),
            "moveIn" => Ok(GalleryTransition::MoveIn {
                duration_ms: GALLERY_TRANSITION_DEFAULT_MS,
                direction: GalleryDirection::Left,
            }),
            o => Err(AgentError::new(format!("bad gallery transition '{o}': none, appear, dissolve, fadeAndMove or moveIn"))),
        };
    }
    let m = v.as_object().ok_or_else(|| AgentError::new("gallery 'transition' must be a string or {type, durationMs?, direction?, travelDistance?}"))?;
    let f = Fields { map: m };
    let kind = f.str("type")?.ok_or_else(|| AgentError::new("gallery 'transition' object needs 'type'"))?;
    let parse_duration = || -> AResult<u32> {
        match f.uint("durationMs")? {
            None => Ok(GALLERY_TRANSITION_DEFAULT_MS),
            Some(ms) if (MIN_TRANSITION_MS..=MAX_TRANSITION_MS).contains(&ms) => Ok(ms),
            Some(ms) => Err(AgentError::new(format!("gallery transition 'durationMs' {ms} out of range {MIN_TRANSITION_MS}..{MAX_TRANSITION_MS}"))),
        }
    };
    let parse_direction = || -> AResult<GalleryDirection> {
        match f.str("direction")? {
            None | Some("left") => Ok(GalleryDirection::Left),
            Some("right") => Ok(GalleryDirection::Right),
            Some(o) => Err(AgentError::new(format!("bad gallery transition direction '{o}': left or right"))),
        }
    };
    match kind {
        "none" => {
            f.allow(&["type"])?;
            Ok(GalleryTransition::None)
        }
        "appear" => {
            f.allow(&["type"])?;
            Ok(GalleryTransition::Appear)
        }
        "dissolve" => {
            f.allow(&["type", "durationMs"])?;
            Ok(GalleryTransition::Dissolve { duration_ms: parse_duration()? })
        }
        "moveIn" => {
            f.allow(&["type", "durationMs", "direction"])?;
            Ok(GalleryTransition::MoveIn { duration_ms: parse_duration()?, direction: parse_direction()? })
        }
        "fadeAndMove" => {
            f.allow(&["type", "durationMs", "direction", "travelDistance"])?;
            let travel_distance = match f.num("travelDistance")? {
                None => GALLERY_TRAVEL_DISTANCE_DEFAULT,
                Some(d) if (0.0..=100.0).contains(&d) => d,
                Some(d) => return Err(AgentError::new(format!("gallery transition 'travelDistance' {d} out of range 0..100"))),
            };
            Ok(GalleryTransition::FadeAndMove { duration_ms: parse_duration()?, direction: parse_direction()?, travel_distance })
        }
        o => Err(AgentError::new(format!("bad gallery transition '{o}': none, appear, dissolve, fadeAndMove or moveIn"))),
    }
}

/// Рамка новой галереи — как у Keynote 14.5 на слайде 1920×1080: 1731×609 по центру, верх на 215.
fn default_frame(slide: Size) -> Frame {
    let (w, h) = (slide.width * 1731.0 / 1920.0, slide.height * 609.0 / 1080.0);
    Frame::new((slide.width - w) / 2.0, slide.height * 215.0 / 1080.0, w, h)
}

impl EditCtx<'_> {
    pub(super) fn add_gallery_op(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "slide", "frame", "images", "captionPerImage", "transition", "title", "caption", "name", "rotation", "opacity", "ref"])?;
        let slide = self.slide_field(f)?;
        let mut g = GalleryObject::new();
        if let Some(list) = f.array("images")? {
            for v in list {
                g.images.push(self.gallery_image(v)?);
            }
        }
        if let Some(per) = f.bool("captionPerImage")? {
            g.caption_per_image = per;
        }
        if let Some(v) = f.map.get("transition") {
            g.transition = parse_gallery_transition(v)?;
        }
        let frame = match f.get("frame") {
            None => default_frame(self.p().slide_size),
            Some(v) => match super::parse_frame(v, true)? {
                (x, y, w, None) => Frame::new(x, y, w, w * 609.0 / 1731.0),
                (x, y, w, Some(h)) => Frame::new(x, y, w, h),
            },
        };
        // Как у Keynote: «Подпись» у новой галереи включена.
        // Подпись видимого (первого) кадра — подпись объекта.
        let first = g.images.first_mut().and_then(|i| i.caption.take());
        let g_for_builds = g.clone();
        let mut obj = SlideObject::gallery(frame, g);
        let obj_id = obj.id.clone();
        obj.caption = Some(first.unwrap_or_else(gallery_caption_placeholder));
        self.update_label_fields(f, &mut obj)?;
        self.insert(f, slide.clone(), obj)?;
        self.sync_gallery_builds_op(&slide, &obj_id, &g_for_builds)
    }

    pub(super) fn sync_gallery_builds_op(&mut self, slide: &SlideId, object_id: &ObjectId, g: &GalleryObject) -> AResult<()> {
        let Some(surface) = self.surface(slide) else { return Ok(()) };
        let mut builds = surface.builds;
        if mk_model::sync_gallery_builds(&mut builds, object_id, g) {
            self.push(Command::SetBuilds { slide: slide.clone(), builds })?;
        }
        Ok(())
    }

    /// Кадр из пути к файлу или `{path, description?, caption?}`.
    fn gallery_image(&mut self, v: &Value) -> AResult<GalleryImage> {
        let (path, description, caption) = match v {
            Value::String(p) => (p.as_str(), None, None),
            Value::Object(m) => {
                let text = |k: &str| match m.get(k) {
                    None | Some(Value::Null) => Ok(None),
                    Some(Value::String(s)) => Ok(Some(s.as_str())),
                    Some(_) => Err(AgentError::new(format!("image '{k}' must be a string"))),
                };
                let path = text("path")?.ok_or_else(|| AgentError::new("gallery image needs 'path'"))?;
                (path, text("description")?, text("caption")?)
            }
            _ => return Err(AgentError::new("gallery image must be a path or {path, description?, caption?}")),
        };
        let info = self.add_image_with(path, mk_core::MediaInsertOptions::default())?;
        let mut img = GalleryImage::new(info.id);
        img.file_name = image::file_name(path);
        img.description = description.unwrap_or_default().to_string();
        img.caption = caption.map(gallery_caption_text);
        Ok(img)
    }

    pub(super) fn update_gallery_fields(&mut self, f: &Fields, o: &mut SlideObject) -> AResult<()> {
        if !GALLERY_FIELDS.iter().any(|k| f.has(k)) {
            return Ok(());
        }
        if !matches!(o.content, ObjectContent::Gallery(_)) {
            return Err(AgentError::new(format!("{} apply only to gallery objects", GALLERY_FIELDS.iter().map(|k| format!("'{k}'")).collect::<Vec<_>>().join(", "))));
        }
        if let Some(per) = f.bool("captionPerImage")? {
            gallery_mut(o).caption_per_image = per;
        }
        if let Some(v) = f.map.get("transition") {
            gallery_mut(o).transition = parse_gallery_transition(v)?;
        }
        if let Some(i) = image_index(o, f.uint("removeImage")?, "removeImage")? {
            remove_image(o, i);
        }
        if let Some(v) = f.get("moveImage") {
            let pair = v.as_array().filter(|a| a.len() == 2).and_then(|a| Some((a[0].as_u64()? as u32, a[1].as_u64()? as u32)));
            let (from, to) = pair.ok_or_else(|| AgentError::new("'moveImage' must be [from, to] (1-based)"))?;
            let from = image_index(o, Some(from), "moveImage")?.unwrap();
            let to = image_index(o, Some(to), "moveImage")?.unwrap();
            let g = gallery_mut(o);
            let shown = g.current_index();
            let img = g.images.remove(from);
            g.images.insert(to, img);
            // Видимым остаётся тот же кадр на новом месте.
            g.current = match shown {
                s if s == from => to,
                s if from < s && s <= to => s - 1,
                s if to <= s && s < from => s + 1,
                s => s,
            } as u32;
        }
        if let Some(list) = f.array("addImages")? {
            for v in list {
                let img = self.gallery_image(v)?;
                gallery_mut(o).images.push(img);
            }
            // Как вставка в выделенную галерею в Keynote: последний добавленный становится видимым.
            let n = gallery_mut(o).images.len();
            if !list.is_empty() {
                o.show_gallery_image(n - 1);
            }
        }
        if let Some(i) = image_index(o, f.uint("current")?, "current")? {
            o.show_gallery_image(i);
        }
        for (field, is_caption) in [("imageCaption", true), ("imageDescription", false)] {
            let Some(v) = f.get(field) else { continue };
            let m = v.as_object().ok_or_else(|| AgentError::new(format!("'{field}' must be {{image, text}}")))?;
            let n = m.get("image").and_then(Value::as_u64).ok_or_else(|| AgentError::new(format!("'{field}.image' must be an image number (1-based)")))?;
            let i = image_index(o, Some(n as u32), field)?.unwrap();
            let text = match m.get("text") {
                Some(Value::String(s)) => Some(s.as_str()),
                None | Some(Value::Null) => None,
                Some(_) => return Err(AgentError::new(format!("'{field}.text' must be a string or null"))),
            };
            let shown = gallery_mut(o).current_index() == i;
            if !is_caption {
                gallery_mut(o).images[i].description = text.unwrap_or_default().to_string();
            } else if shown {
                // У видимого кадра подпись — подпись объекта.
                o.caption = text.map(|t| o.caption.clone().map_or_else(|| gallery_caption_text(t), |mut c| {
                    c.body = TextBody::plain(t);
                    c
                }));
            } else {
                gallery_mut(o).images[i].caption = text.map(gallery_caption_text);
            }
        }
        Ok(())
    }
}

fn gallery_mut(o: &mut SlideObject) -> &mut GalleryObject {
    match &mut o.content {
        ObjectContent::Gallery(g) => g,
        _ => unreachable!("проверено выше"),
    }
}

/// Номер кадра с 1, как в списке «Изображения».
fn image_index(o: &SlideObject, v: Option<u32>, field: &str) -> AResult<Option<usize>> {
    let ObjectContent::Gallery(g) = &o.content else { return Ok(None) };
    match v {
        None => Ok(None),
        Some(n) if n >= 1 && (n as usize) <= g.images.len() => Ok(Some(n as usize - 1)),
        Some(n) => Err(AgentError::new(format!("'{field}' {n}: the gallery has {} images", g.images.len()))),
    }
}

/// Убрать кадр; убрали видимый — виден сосед (следующий, у последнего — предыдущий), со своей подписью.
fn remove_image(o: &mut SlideObject, i: usize) {
    let g = gallery_mut(o);
    let shown = g.current_index();
    if i != shown {
        g.images.remove(i);
        if i < shown {
            g.current -= 1;
        }
        return;
    }
    let next = if i + 1 < g.images.len() { i + 1 } else { i.saturating_sub(1) };
    if next != i {
        o.show_gallery_image(next);
    }
    let g = gallery_mut(o);
    g.images.remove(i);
    g.current = if next > i { i as u32 } else { next as u32 };
    if g.images.is_empty() {
        g.current = 0;
    }
}
