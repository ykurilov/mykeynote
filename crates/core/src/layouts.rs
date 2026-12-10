//! Макеты слайдов: правка, добавление, удаление и наследование.
//!
//! Слайд хранит свои копии заполнителей макета. Как в Keynote, копия берёт
//! из макета всё, что на слайде не меняли: при правке макета каждое поле
//! заполнителя, равное прежнему значению из макета, получает новое. Поля
//! сравниваются по отдельности (положение, размер, стиль текста…), поэтому
//! заголовок, сдвинутый руками, сохраняет место, но получает новый шрифт.
//! Текст пользователя остаётся; общий стиль кусков текста макета
//! переносится на куски слайда, где стиль не меняли.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde_json::{Map, Value};

use mk_model::*;

use crate::apply::{apply, check_index, check_media, check_objects_media, slide_index};
use crate::{Command, CommandResult, CoreError};

pub(crate) fn layout_index(p: &Presentation, id: &LayoutId) -> Result<usize, CoreError> {
    p.theme.layouts.iter().position(|l| &l.id == id).ok_or_else(|| CoreError::LayoutNotFound(id.clone()))
}

pub(crate) fn layout_mut<'a>(p: &'a mut Presentation, id: &LayoutId) -> Result<&'a mut Layout, CoreError> {
    let i = layout_index(p, id)?;
    Ok(&mut Arc::make_mut(&mut p.theme).layouts[i])
}

/// Применить команды объектов к макету как к слайду и обновить слайды макета.
pub(crate) fn edit_layout(p: &mut Presentation, media: &MediaLibrary, id: &LayoutId, commands: Vec<Command>, out: &mut CommandResult) -> Result<(), CoreError> {
    let i = layout_index(p, id)?;
    let old = p.theme.layouts[i].clone();
    let surface = SlideId(format!("layout:{}", id.0));
    let mut temp = Slide::new(id.clone());
    temp.id = surface.clone();
    temp.objects = old.objects.clone();
    temp.background = old.background.clone();
    temp.guides = old.guides.clone();
    let mut scratch = p.clone();
    scratch.slides = vec![Arc::new(temp)];
    for c in commands {
        apply(&mut scratch, media, retarget(c, &surface)?, out)?;
    }
    let edited = &scratch.slides[0];
    let mut new = old.clone();
    new.objects = edited.objects.clone();
    new.background = edited.background.clone();
    new.guides = edited.guides.clone();
    if new == old {
        return Ok(());
    }
    Arc::make_mut(&mut p.theme).layouts[i] = new.clone();
    for s in p.slides.iter_mut().filter(|s| &s.layout == id) {
        let mut copy = (**s).clone();
        rebase_slide(&mut copy, Some(&old), &new);
        if copy != **s {
            *s = Arc::new(copy);
        }
    }
    Ok(())
}

/// Вложенная команда правки макета: только объекты и фон; слайд — поверхность макета.
fn retarget(c: Command, surface: &SlideId) -> Result<Command, CoreError> {
    let slide = surface.clone();
    Ok(match c {
        Command::InsertObjects { objects, index, .. } => Command::InsertObjects { slide, objects, index },
        Command::UpdateObjects { objects, .. } => Command::UpdateObjects { slide, objects },
        Command::ShiftTableReferences { table, shifts, .. } => Command::ShiftTableReferences { slide, table, shifts },
        Command::SetObjectFrames { frames, .. } => Command::SetObjectFrames { slide, frames },
        Command::DeleteObjects { objects, .. } => Command::DeleteObjects { slide, objects },
        Command::ReplaceImage { object, media, .. } => Command::ReplaceImage { slide, object, media },
        Command::MoveObjects { objects, to_index, .. } => Command::MoveObjects { slide, objects, to_index },
        Command::AlignObjects { objects, edge, .. } => Command::AlignObjects { slide, objects, edge },
        Command::DistributeObjects { objects, axis, .. } => Command::DistributeObjects { slide, objects, axis },
        Command::GroupObjects { objects, id, .. } => Command::GroupObjects { slide, objects, id },
        Command::UngroupObjects { groups, .. } => Command::UngroupObjects { slide, groups },
        Command::SetSlideBackground { background, .. } => Command::SetSlideBackground { slide, background },
        Command::SetGuides { guides, .. } => Command::SetGuides { slide, guides },
        Command::Batch { label, commands } => Command::Batch { label, commands: commands.into_iter().map(|c| retarget(c, surface)).collect::<Result<_, _>>()? },
        other => return Err(CoreError::Invalid(format!("в макете можно менять только объекты, фон и направляющие, не «{}»", other.label()))),
    })
}

pub(crate) fn add_layout(p: &mut Presentation, media: &MediaLibrary, layout: Layout, index: Option<u32>) -> Result<(), CoreError> {
    if p.theme.layout(&layout.id).is_some() {
        return Err(CoreError::DuplicateId(layout.id.0.clone()));
    }
    let mut ids = HashSet::new();
    for o in &layout.objects {
        if !ids.insert(&o.id) {
            return Err(CoreError::DuplicateId(o.id.0.clone()));
        }
    }
    check_objects_media(media, &layout.objects)?;
    if let Some(Fill::Image { media: m, .. }) = &layout.background {
        check_media(media, m)?;
    }
    let at = check_index(index, p.theme.layouts.len())?;
    Arc::make_mut(&mut p.theme).layouts.insert(at, layout);
    Ok(())
}

pub(crate) fn move_layout(p: &mut Presentation, id: &LayoutId, to_index: u32) -> Result<(), CoreError> {
    let i = layout_index(p, id)?;
    let max = (p.theme.layouts.len() - 1) as u32;
    if to_index > max {
        return Err(CoreError::InvalidIndex { index: to_index, max });
    }
    let layouts = &mut Arc::make_mut(&mut p.theme).layouts;
    let l = layouts.remove(i);
    layouts.insert(to_index as usize, l);
    Ok(())
}

pub(crate) fn delete_layout(p: &mut Presentation, id: &LayoutId, replacement: &LayoutId) -> Result<(), CoreError> {
    let i = layout_index(p, id)?;
    if p.theme.layouts.len() < 2 {
        return Err(CoreError::Invalid("в теме должен остаться хотя бы один макет".into()));
    }
    if id == replacement {
        return Err(CoreError::Invalid("макет не может заменить сам себя".into()));
    }
    let new = p.theme.layouts[layout_index(p, replacement)?].clone();
    let old = p.theme.layouts[i].clone();
    for s in p.slides.iter_mut().filter(|s| &s.layout == id) {
        let s = Arc::make_mut(s);
        rebase_slide(s, Some(&old), &new);
        s.layout = replacement.clone();
    }
    Arc::make_mut(&mut p.theme).layouts.remove(i);
    Ok(())
}

pub(crate) fn set_slide_layout(p: &mut Presentation, slide: &SlideId, layout: &LayoutId) -> Result<(), CoreError> {
    let new = p.theme.layout(layout).ok_or_else(|| CoreError::LayoutNotFound(layout.clone()))?.clone();
    let i = slide_index(p, slide)?;
    let old = p.theme.layout(&p.slides[i].layout).cloned();
    let s = Arc::make_mut(&mut p.slides[i]);
    rebase_slide(s, old.as_ref(), &new);
    s.layout = layout.clone();
    Ok(())
}

/// «Повторно применить макет слайда»: заполнители слайда возвращаются на место,
/// к размеру и оформлению из макета; текст и уровни пунктов остаются. Свои объекты
/// слайда и удалённые заполнители не трогаются.
pub(crate) fn reapply_slide_layout(p: &mut Presentation, slide: &SlideId, only: Option<&[ObjectId]>) -> Result<(), CoreError> {
    let i = slide_index(p, slide)?;
    let id = p.slides[i].layout.clone();
    let layout = p.theme.layout(&id).ok_or(CoreError::LayoutNotFound(id))?.clone();
    let s = Arc::make_mut(&mut p.slides[i]);
    let mut seen: HashMap<PlaceholderKind, usize> = HashMap::new();
    for o in s.objects.iter_mut() {
        let Some(kind) = o.placeholder else { continue };
        let count = seen.entry(kind).or_default();
        let nth = *count;
        *count += 1;
        if only.is_some_and(|ids| !ids.contains(&o.id)) {
            continue;
        }
        if let Some(t) = template(Some(&layout), kind, nth) {
            *o = reapplied(&t, o);
        }
    }
    Ok(())
}

/// Заполнители слайда, у которых текст заново оформлен по макету `layout` (текст и уровни
/// пунктов остаются), а рамка — `frame(o)`. Картинки в заполнителях не трогаются.
pub(crate) fn placeholders_restyled(slide: &Slide, layout: &Layout, frame: impl Fn(&SlideObject) -> Frame) -> Vec<SlideObject> {
    let mut seen: HashMap<PlaceholderKind, usize> = HashMap::new();
    let mut out = Vec::new();
    for o in &slide.objects {
        let Some(kind) = o.placeholder else { continue };
        let count = seen.entry(kind).or_default();
        let nth = *count;
        *count += 1;
        if o.text_content().is_none() {
            continue;
        }
        if let Some(t) = template(Some(layout), kind, nth) {
            let mut next = reapplied(&t, o);
            next.frame = frame(o);
            if next != *o {
                out.push(next);
            }
        }
    }
    out
}

/// Заполнитель `cur`, заново собранный по шаблону макета `t`.
fn reapplied(t: &SlideObject, cur: &SlideObject) -> SlideObject {
    // Картинка в заполнителе остаётся, рамка — из макета.
    if matches!(cur.content, ObjectContent::Image(_)) {
        let mut out = cur.clone();
        out.frame = t.frame;
        out.refit_image_crop(&cur.frame);
        return out;
    }
    let mut out = t.clone();
    out.id = cur.id.clone();
    out.name = cur.name.clone();
    if let (Some(text), Some(own)) = (out.text_content_mut(), cur.text_content()) {
        let first = text.body.paragraphs.first().cloned().unwrap_or_default();
        let run = first.runs.first().cloned().unwrap_or_default();
        text.body.paragraphs = own
            .body
            .paragraphs
            .iter()
            .map(|p| Paragraph { runs: vec![TextRun { text: p.text(), ..run.clone() }], style: first.style.clone(), level: p.level })
            .collect();
    }
    out
}

/// `nth`-й заполнитель вида `kind` макета в том виде, в каком он попадает на слайд
/// (без текста-подсказки). Заполнителей одного вида может быть несколько
/// («Фото (3 шт.)»): они сопоставляются со слайдом по порядку.
fn template(layout: Option<&Layout>, kind: PlaceholderKind, nth: usize) -> Option<SlideObject> {
    layout.and_then(|l| l.placeholders().filter(|o| o.placeholder == Some(kind)).nth(nth)).map(SlideObject::placeholder_copy)
}

/// Перевести заполнители слайда с макета `old` на `new`:
/// * общий заполнитель берёт из нового макета всё, что на слайде не меняли;
/// * заполнитель, которого нет в новом макете, уходит, если его не трогали;
/// * заполнитель нового макета, которого не было в старом, появляется
///   (кроме номера слайда — его включают в «Оформлении»).
pub(crate) fn rebase_slide(s: &mut Slide, old: Option<&Layout>, new: &Layout) {
    let mut present: HashMap<PlaceholderKind, usize> = HashMap::new();
    let mut gone = HashSet::new();
    for o in s.objects.iter_mut() {
        let Some(kind) = o.placeholder else { continue };
        let count = present.entry(kind).or_default();
        let nth = *count;
        *count += 1;
        match (template(old, kind, nth), template(Some(new), kind, nth)) {
            (Some(ot), Some(nt)) => {
                let before = o.frame;
                *o = inherit(&ot, &nt, o);
                if kind == PlaceholderKind::Media {
                    o.refit_image_crop(&before);
                }
            }
            (Some(ot), None) if same_except_id(&ot, o) => {
                gone.insert(o.id.clone());
            }
            _ => {}
        }
    }
    if !gone.is_empty() {
        s.objects.retain(|o| !gone.contains(&o.id));
        s.builds.retain(|b| !gone.contains(&b.object));
    }
    // Место заполнителя (вид, номер) в стопке нового макета.
    let order: Vec<(PlaceholderKind, usize)> = {
        let mut seen: HashMap<PlaceholderKind, usize> = HashMap::new();
        new.placeholders()
            .map(|o| {
                let kind = o.placeholder.expect("заполнитель");
                let n = seen.entry(kind).or_default();
                *n += 1;
                (kind, *n - 1)
            })
            .collect()
    };
    for (pos, &(kind, nth)) in order.iter().enumerate() {
        if kind == PlaceholderKind::SlideNumber || nth < present.get(&kind).copied().unwrap_or(0) || template(old, kind, nth).is_some() {
            continue;
        }
        let mut o = template_object(new, pos);
        o.id = crate::apply::derived_object_id(&s.objects, &format!("{}/{kind:?}", s.id));
        // Как у Keynote: под заполнители, которые в макете выше него (фото «Заголовка
        // и фото» — под заголовок), а не поверх всего слайда.
        let at = stacking_index(s, &order, pos);
        s.objects.insert(at, o);
    }
}

fn template_object(layout: &Layout, pos: usize) -> SlideObject {
    layout.placeholders().nth(pos).expect("заполнитель макета").placeholder_copy()
}

/// Куда на слайде встаёт заполнитель с местом `pos` в стопке макета: перед первым
/// заполнителем слайда, который в макете выше него; нет такого — наверх.
fn stacking_index(s: &Slide, order: &[(PlaceholderKind, usize)], pos: usize) -> usize {
    let mut seen: HashMap<PlaceholderKind, usize> = HashMap::new();
    for (i, o) in s.objects.iter().enumerate() {
        let Some(kind) = o.placeholder else { continue };
        let n = seen.entry(kind).or_default();
        let nth = *n;
        *n += 1;
        if order.iter().position(|&k| k == (kind, nth)).is_some_and(|p| p > pos) {
            return i;
        }
    }
    s.objects.len()
}

fn same_except_id(a: &SlideObject, b: &SlideObject) -> bool {
    let mut b = b.clone();
    b.id = a.id.clone();
    *a == b
}

/// Заполнитель слайда `cur` после смены шаблона макета `old` → `new`.
pub(crate) fn inherit(old: &SlideObject, new: &SlideObject, cur: &SlideObject) -> SlideObject {
    if old == new {
        return cur.clone();
    }
    let (Ok(o), Ok(n), Ok(c)) = (serde_json::to_value(old), serde_json::to_value(new), serde_json::to_value(cur)) else {
        return cur.clone();
    };
    match serde_json::from_value::<SlideObject>(merge(&o, &n, &c, None)) {
        Ok(mut m) => {
            m.id = cur.id.clone();
            m.placeholder = cur.placeholder;
            m
        }
        Err(_) => cur.clone(),
    }
}

/// Трёхстороннее слияние: значение слайда `c`, равное прежнему значению
/// макета `o`, заменяется новым `n`; объекты сливаются по полям.
fn merge(o: &Value, n: &Value, c: &Value, key: Option<&str>) -> Value {
    if o == n {
        return c.clone();
    }
    if c == o {
        return n.clone();
    }
    if key == Some("paragraphs") {
        return merge_paragraphs(o, n, c);
    }
    match (o, n, c) {
        // Варианты перечислений (поле `type`) сливаются по полям, только если вариант один и тот же.
        (Value::Object(om), Value::Object(nm), Value::Object(cm)) if om.get("type") == nm.get("type") && nm.get("type") == cm.get("type") => {
            let mut out = cm.clone();
            let keys: Vec<&String> = om.keys().chain(nm.keys()).collect();
            for k in keys {
                if k == "id" {
                    continue;
                }
                let v = merge(field(om, k), field(nm, k), field(cm, k), Some(k));
                if v.is_null() {
                    out.remove(k);
                } else {
                    out.insert(k.clone(), v);
                }
            }
            Value::Object(out)
        }
        _ => c.clone(),
    }
}

fn field<'a>(m: &'a Map<String, Value>, k: &str) -> &'a Value {
    m.get(k).unwrap_or(&Value::Null)
}

/// Абзацы с текстом пользователя: переносится только общий стиль кусков и абзацев макета.
fn merge_paragraphs(o: &Value, n: &Value, c: &Value) -> Value {
    let mut out = c.clone();
    let Some(paragraphs) = out.as_array_mut() else { return out };
    if let (Some(os), Some(ns)) = (uniform(o, run_styles), uniform(n, run_styles)) {
        for r in paragraphs.iter_mut().flat_map(|p| p.get_mut("runs").and_then(Value::as_array_mut).into_iter().flatten()) {
            let cur = r.get("style").cloned().unwrap_or(Value::Null);
            r["style"] = merge(&os, &ns, &cur, Some("style"));
        }
    }
    if let (Some(os), Some(ns)) = (uniform(o, paragraph_styles), uniform(n, paragraph_styles)) {
        for p in paragraphs.iter_mut() {
            let cur = p.get("style").cloned().unwrap_or(Value::Null);
            p["style"] = merge(&os, &ns, &cur, Some("style"));
        }
    }
    out
}

fn run_styles(paragraphs: &[Value]) -> Vec<Value> {
    paragraphs
        .iter()
        .flat_map(|p| p.get("runs").and_then(Value::as_array).into_iter().flatten())
        .map(|r| r.get("style").cloned().unwrap_or(Value::Null))
        .collect()
}

fn paragraph_styles(paragraphs: &[Value]) -> Vec<Value> {
    paragraphs.iter().map(|p| p.get("style").cloned().unwrap_or(Value::Null)).collect()
}

/// Стиль, если он одинаков у всех кусков (абзацев).
fn uniform(paragraphs: &Value, styles: fn(&[Value]) -> Vec<Value>) -> Option<Value> {
    let all = styles(paragraphs.as_array()?);
    let first = all.first()?.clone();
    all.iter().all(|s| *s == first).then_some(first)
}
