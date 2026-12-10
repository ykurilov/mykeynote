//! Вертикальные снимки iPhone в документах, сохранённых до учёта EXIF-поворота. Тогда размер JPEG
//! брался как лежит в файле — боком, и рамка вставки получала боковые пропорции, а окно рисовало
//! снимок прямо и растягивало его. При открытии размер выпрямляется, а рамка — только нетронутая.

use std::collections::HashSet;
use std::sync::Arc;

use mk_model::{jpeg_orientation, picture_pixel_size, Crop, Frame, MediaId, ObjectContent, Presentation, SlideObject};

/// Прямой размер снимка, если в файле записан боковой: JPEG с поворотом на четверть (EXIF 5–8),
/// а записанный размер — прямой с переставленными сторонами.
pub(crate) fn upright_size(bytes: &[u8], mime: &str, stored: Option<(u32, u32)>) -> Option<(u32, u32)> {
    let (w, h) = stored?;
    if mime != "image/jpeg" || w == h || !jpeg_orientation(bytes).is_some_and(|o| (5..=8).contains(&o)) {
        return None;
    }
    picture_pixel_size(bytes, mime).filter(|&upright| upright == (h, w))
}

/// Повернуть на четверть вокруг центра рамки картинок с выпрямленным снимком, если человек рамку
/// не менял: без обрезки, без поворота и с пропорциями снимка боком. Растянутую нарочно рамку не
/// трогаем; рамку в группе — тоже, если повёрнутая она вышла бы за рамку группы. У заполнителя
/// «заполнить» рамка остаётся, а центрированная обрезка пересчитывается по прямому снимку.
pub(crate) fn straighten_frames(presentation: &mut Presentation, sideways: &HashSet<(MediaId, (u32, u32))>) {
    if sideways.is_empty() {
        return;
    }
    for slide in &mut presentation.slides {
        if slide.objects.iter().any(|o| needs_straightening(o, sideways, None)) {
            Arc::make_mut(slide).objects.iter_mut().for_each(|o| straighten(o, sideways, None));
        }
    }
    let theme_needs = presentation.theme.layouts.iter().flat_map(|l| l.objects.iter().chain(&l.hidden_placeholders)).any(|o| needs_straightening(o, sideways, None));
    if theme_needs {
        for layout in &mut Arc::make_mut(&mut presentation.theme).layouts {
            layout.objects.iter_mut().chain(layout.hidden_placeholders.iter_mut()).for_each(|o| straighten(o, sideways, None));
        }
    }
}

fn needs_straightening(o: &SlideObject, sideways: &HashSet<(MediaId, (u32, u32))>, group: Option<&Frame>) -> bool {
    match &o.content {
        ObjectContent::Group(g) => g.objects.iter().any(|c| needs_straightening(c, sideways, Some(&o.frame))),
        _ => straightened(o, sideways, group).is_some() || refilled(o, sideways).is_some(),
    }
}

fn sideways_aspect(media: &MediaId, sideways: &HashSet<(MediaId, (u32, u32))>) -> Option<f64> {
    sideways.iter().find(|(id, _)| id == media).map(|(_, (w, h))| *w as f64 / *h as f64)
}

/// Обрезка «заполнить» по прямому снимку — если записанная обрезка без поворота рамки, симметрична
/// и совпадает (допуск 1 %) с центрированной «заполнить» для снимка боком. Сдвинутую человеком не трогаем.
fn refilled(o: &SlideObject, sideways: &HashSet<(MediaId, (u32, u32))>) -> Option<Option<Crop>> {
    let ObjectContent::Image(image) = &o.content else { return None };
    let (f, c) = (&o.frame, image.crop?);
    if f.rotation != 0.0 || (c.left - c.right).abs() > 1e-3 || (c.top - c.bottom).abs() > 1e-3 {
        return None;
    }
    let aspect = sideways_aspect(&image.media, sideways)?;
    let fill = Crop::cover(f.width, f.height, aspect)?;
    let close = |a: f64, b: f64| (a - b).abs() <= 0.01;
    if !(close(c.left, fill.left) && close(c.top, fill.top) && close(c.right, fill.right) && close(c.bottom, fill.bottom)) {
        return None;
    }
    Some(Crop::cover(f.width, f.height, 1.0 / aspect))
}

/// Рамка, повёрнутая на четверть вокруг центра, — если объект (или что-то в группе) её ждёт.
fn straightened(o: &SlideObject, sideways: &HashSet<(MediaId, (u32, u32))>, group: Option<&Frame>) -> Option<Frame> {
    match &o.content {
        ObjectContent::Group(g) => g.objects.iter().find_map(|c| straightened(c, sideways, Some(&o.frame))),
        ObjectContent::Image(image) => {
            let f = &o.frame;
            let cropped = image.crop.is_some_and(|c| c.left != 0.0 || c.top != 0.0 || c.right != 0.0 || c.bottom != 0.0);
            if cropped || f.rotation != 0.0 || f.width <= 0.0 || f.height <= 0.0 {
                return None;
            }
            let sideways_aspect = sideways_aspect(&image.media, sideways)?;
            if ((f.width / f.height) / sideways_aspect - 1.0).abs() >= 0.01 {
                return None;
            }
            let (cx, cy) = (f.x + f.width / 2.0, f.y + f.height / 2.0);
            let turned = Frame { x: cx - f.height / 2.0, y: cy - f.width / 2.0, width: f.height, height: f.width, ..*f };
            let inside = |g: &Frame| {
                let e = 1e-6;
                turned.x >= g.x - e && turned.y >= g.y - e && turned.x + turned.width <= g.x + g.width + e && turned.y + turned.height <= g.y + g.height + e
            };
            group.is_none_or(inside).then_some(turned)
        }
        _ => None,
    }
}

fn straighten(o: &mut SlideObject, sideways: &HashSet<(MediaId, (u32, u32))>, group: Option<&Frame>) {
    let own = o.frame;
    if let ObjectContent::Group(g) = &mut o.content {
        g.objects.iter_mut().for_each(|c| straighten(c, sideways, Some(&own)));
        return;
    }
    if let Some(turned) = straightened(o, sideways, group) {
        o.frame = turned;
    } else if let Some(crop) = refilled(o, sideways) {
        if let ObjectContent::Image(image) = &mut o.content {
            image.crop = crop;
        }
    }
}
