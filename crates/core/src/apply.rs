//! Применение команд к копии презентации. Неизменённые слайды остаются
//! теми же `Arc`, поэтому история и подсчёт изменений дешёвые.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use mk_model::*;

use crate::{AlignEdge, Command, CommandResult, CoreError, DistributeAxis};

pub(crate) fn apply(p: &mut Presentation, media: &MediaLibrary, cmd: Command, out: &mut CommandResult) -> Result<(), CoreError> {
    let batch = matches!(cmd, Command::Batch { .. });
    apply_one(p, media, cmd, out)?;
    if !batch {
        level_slide_groups(p);
        crate::connections::follow_connections(p);
    }
    Ok(())
}

/// Группы слайдов после вставки, удаления и перестановки: первый слайд — без сдвига,
/// каждый следующий — не больше чем на шаг правее предыдущего.
fn level_slide_groups(p: &mut Presentation) {
    let mut prev: Option<u8> = None;
    for s in p.slides.iter_mut() {
        let max = prev.map_or(0, |v| (v + 1).min(MAX_SLIDE_INDENT));
        if s.indent > max {
            Arc::make_mut(s).indent = max;
        }
        prev = Some(s.indent);
    }
}

fn apply_one(p: &mut Presentation, media: &MediaLibrary, cmd: Command, out: &mut CommandResult) -> Result<(), CoreError> {
    match cmd {
        Command::SetTitle { title } => p.title = title,
        Command::SetSlideSize { size } => {
            if !(size.width > 0.0 && size.height > 0.0) {
                return Err(CoreError::Invalid("размер слайда должен быть больше нуля".into()));
            }
            *p = crate::slide_size::resized(p, size);
        }
        Command::SetTheme { theme } => {
            if theme.layouts.is_empty() {
                return Err(CoreError::Invalid("в теме нет ни одного макета".into()));
            }
            for l in &theme.layouts {
                check_objects_media(media, &l.objects)?;
            }
            p.theme = Arc::new(theme);
            crate::style_shortcuts::drop_lost_shortcuts(Arc::make_mut(&mut p.theme));
        }
        Command::SetImageStyles { styles } => {
            Arc::make_mut(&mut p.theme).image_styles = styles;
        }
        Command::SetLineStyles { styles } => {
            Arc::make_mut(&mut p.theme).line_styles = styles;
        }
        Command::SetObjectStyles { grid, own, styles } => Arc::make_mut(&mut p.theme).set_styles(grid, own, styles),
        Command::SetListStyles { styles, renames } => crate::list_styles::set_list_styles(p, styles, &renames)?,
        Command::SetParagraphStyles { styles, renames } => crate::paragraph_styles::set_paragraph_styles(p, styles, &renames)?,
        Command::SetCharStyles { styles, renames } => crate::paragraph_styles::set_char_styles(p, styles, &renames)?,
        Command::SetStyleShortcut { kind, style, key } => crate::style_shortcuts::set_style_shortcut(p, kind, &style, key)?,

        Command::InsertSlide { index, layout } => {
            let l = p.theme.layout(&layout).ok_or_else(|| CoreError::LayoutNotFound(layout.clone()))?;
            let slide = Slide::from_layout(l);
            insert_slide(p, slide, index, out)?;
        }
        Command::AddSlide { slide, index } => {
            if p.slide(&slide.id).is_some() {
                return Err(CoreError::DuplicateId(slide.id.0.clone()));
            }
            validate_slide(&slide, media)?;
            insert_slide(p, slide, index, out)?;
        }
        Command::DuplicateSlides { slides } => {
            let mut positions = slides.iter().map(|id| slide_index(p, id)).collect::<Result<Vec<_>, _>>()?;
            positions.sort_unstable();
            positions.dedup();
            // С конца, чтобы индексы не сдвигались
            let mut created = Vec::new();
            for &i in positions.iter().rev() {
                let copy = duplicate_slide(p, &p.slides[i]);
                created.push(copy.id.clone());
                p.slides.insert(i + 1, Arc::new(copy));
            }
            created.reverse();
            out.created_slides.extend(created);
        }
        Command::DeleteSlides { slides } => {
            let set = slide_set(p, &slides)?;
            p.slides.retain(|s| !set.contains(&s.id));
        }
        Command::MoveSlides { slides, to_index } => {
            let set = slide_set(p, &slides)?;
            let max = (p.slides.len() - set.len()) as u32;
            if to_index > max {
                return Err(CoreError::InvalidIndex { index: to_index, max });
            }
            let (moving, mut rest): (Vec<_>, Vec<_>) = p.slides.drain(..).partition(|s| set.contains(&s.id));
            let tail = rest.split_off(to_index as usize);
            rest.extend(moving);
            rest.extend(tail);
            p.slides = rest;
        }
        Command::SetSlideLayout { slide, layout } => crate::layouts::set_slide_layout(p, &slide, &layout)?,
        Command::ReapplySlideLayout { slide, objects } => crate::layouts::reapply_slide_layout(p, &slide, objects.as_deref())?,
        Command::SetSlideBackground { slide, background } => {
            if let Some(Fill::Image { media: m, .. }) = &background {
                check_media(media, m)?;
            }
            slide_mut(p, &slide)?.background = background;
        }
        Command::SetNotes { slide, notes, body } => {
            let s = slide_mut(p, &slide)?;
            // Оформление без единого стиля не храним: такие заметки — простой текст.
            // Если куски переданы, простой текст берётся из них.
            s.notes = body.as_ref().map(|b| b.text()).unwrap_or(notes);
            s.notes_body = body.filter(|b| b.paragraphs.iter().any(|p| p.runs.iter().any(|r| r.style != Default::default() || r.char_style_name.is_some())));
        }
        Command::SetTransition { slide, transition } => slide_mut(p, &slide)?.transition = transition,
        Command::SetBuilds { slide, builds } => {
            let s = slide_mut(p, &slide)?;
            for b in &builds {
                let o = s.object(&b.object).ok_or_else(|| CoreError::ObjectNotFound(b.object.clone()))?;
                check_build_effect(b, Some(o))?;
                check_text_only(b, o)?;
                check_media_build(b, o)?;
                check_line_draw_build(b, o)?;
            }
            s.builds = builds;
        }
        Command::PasteStyle { slide, objects, style } => {
            let s = slide_mut(p, &slide)?;
            for id in &objects {
                let o = s.objects.iter_mut().find(|o| &o.id == id).ok_or_else(|| CoreError::ObjectNotFound(id.clone()))?;
                if !o.locked {
                    o.apply_style(&style);
                }
            }
        }
        Command::ReplaceFonts { replacements } => {
            if replacements.iter().any(|r| r.to.family.trim().is_empty() || !(100..=900).contains(&r.to.weight)) {
                return Err(CoreError::Invalid("новый шрифт: нужно семейство и насыщенность 100..900".into()));
            }
            let swaps: Vec<_> = replacements.into_iter().filter(|r| r.from != r.to).collect();
            if !swaps.is_empty() {
                crate::fonts::replace_fonts(p, &swaps);
            }
        }
        Command::ReplaceColor { from, to } => {
            if from != to {
                crate::colors::replace_color(p, from, to);
            }
        }
        Command::PasteAnimation { slide, objects, builds } => {
            for b in &builds {
                if !is_gallery_action_effect(b) {
                    check_build_effect(b, None)?;
                }
            }
            let s = slide_mut(p, &slide)?;
            let mut next: Vec<Build> = s.builds.iter().filter(|b| !objects.contains(&b.object)).cloned().collect();
            for id in &objects {
                let o = s.object(id).ok_or_else(|| CoreError::ObjectNotFound(id.clone()))?;
                let table = matches!(o.content, ObjectContent::Table(_));
                let chart_kind = match &o.content {
                    ObjectContent::Chart(c) => Some(c.kind),
                    _ => None,
                };
                for b in &builds {
                    // Сборки смены кадров галереи («Действие») подходят только к галерее.
                    if is_gallery_action_effect(b) && !matches!(o.content, ObjectContent::Gallery(_)) {
                        continue;
                    }
                    // «Клавиатура» и другие текстовые эффекты на объект без текста не переносим.
                    if b.effect.text_only() && o.text_content().is_none() {
                        continue;
                    }
                    // «Прорисовка линии» — только для линий, путей пера и фигур.
                    if b.effect.is_line_draw_only() && !matches!(o.content, ObjectContent::Shape(_)) {
                        continue;
                    }
                    let mut c = b.clone();
                    c.id = BuildId::random();
                    c.object = id.clone();
                    // Части образца (абзацы, строки таблицы) к другому объекту не подходят.
                    c.range = None;
                    if (c.delivery.is_by_table() && !table) || (c.delivery.is_by_chart() && !chart_kind.is_some_and(|k| BuildDelivery::chart_options(k).contains(&c.delivery))) {
                        c.delivery = BuildDelivery::default();
                    }
                    next.push(c);
                }
            }
            s.builds = next;
            // Галерея: эффект смены кадра берётся у образца, а строк сразу столько, сколько у неё смен кадров.
            for id in &objects {
                let Some(o) = s.objects.iter_mut().find(|o| o.id == *id) else { continue };
                let ObjectContent::Gallery(g) = &mut o.content else { continue };
                let pasted = s.builds.iter().find(|b| b.object == *id && is_gallery_action_effect(b));
                g.transition = pasted
                    .and_then(|b| gallery_transition_from_build(b, &g.transition))
                    .unwrap_or(GalleryTransition::None);
                let g = g.clone();
                sync_gallery_builds(&mut s.builds, id, &g);
            }
        }
        Command::SetSlideSkipped { slide, skipped } => slide_mut(p, &slide)?.skipped = skipped,
        Command::SetSlideIndent { slide, indent } => slide_mut(p, &slide)?.indent = indent.min(MAX_SLIDE_INDENT),
        Command::SetSlideCollapsed { slide, collapsed } => slide_mut(p, &slide)?.collapsed = collapsed,
        Command::DemoteSlide { slide } => crate::outline::demote_slide(p, &slide)?,
        Command::DemoteItem { slide, paragraph } => crate::outline::demote_item(p, &slide, paragraph)?,
        Command::PromoteItem { slide, paragraph } => crate::outline::promote_item(p, &slide, paragraph, out)?,
        Command::MoveItems { slide, paragraph, to_slide, before, level, as_slide } => {
            let at = crate::outline::move_items(p, &slide, paragraph, &to_slide, before, if as_slide == Some(true) { Some(0) } else { level })?;
            if as_slide == Some(true) {
                crate::outline::promote_item(p, &to_slide, at, out)?;
            }
        }
        Command::SetComments { slide, comments } => slide_mut(p, &slide)?.comments = comments,
        Command::SetAuthorColor { author, color } => {
            p.comment_colors.retain(|c| c.author != author);
            if color != CommentColor::default() {
                p.comment_colors.push(AuthorColor { author, color });
            }
        }
        Command::SetGuides { slide, guides } => {
            if guides.iter().any(|g| !g.position.is_finite()) {
                return Err(CoreError::Invalid("место направляющей — конечное число пунктов".into()));
            }
            slide_mut(p, &slide)?.guides = guides;
        }

        Command::InsertObjects { slide, objects, index } => {
            check_objects_media(media, &objects)?;
            let s = slide_mut(p, &slide)?;
            let mut ids: HashSet<ObjectId> = s.objects.iter().map(|o| o.id.clone()).collect();
            for o in &objects {
                if !ids.insert(o.id.clone()) {
                    return Err(CoreError::DuplicateId(o.id.0.clone()));
                }
            }
            let at = check_index(index, s.objects.len())?;
            out.created_objects.extend(objects.iter().map(|o| o.id.clone()));
            s.objects.splice(at..at, objects);
        }
        Command::ShiftTableReferences { slide, table, shifts } => {
            let s = slide_mut(p, &slide)?;
            for shift in &shifts {
                shift_slide_references(&mut s.objects, &table, shift);
            }
        }
        Command::UpdateObjects { slide, objects } => {
            check_objects_media(media, &objects)?;
            let s = slide_mut(p, &slide)?;
            // Заголовок таблицы — её имя в формулах: сменился — ссылки «Имя::B2» на неё тоже.
            // Имена слайда считаем, только если правка трогает заголовок (ввод в ячейку — нет).
            let retitles = objects.iter().any(|o| {
                let old = s.object_index(&o.id).map(|i| &s.objects[i]).or_else(|| find_member(&s.objects, &o.id));
                matches!(o.content, ObjectContent::Group(_)) || old.is_none_or(|old| old.title != o.title)
            });
            let names = retitles.then(|| slide_table_names(&s.objects));
            for mut o in objects {
                let Some(i) = s.object_index(&o.id) else {
                    replace_member(&mut s.objects, o)?;
                    continue;
                };
                // Новая рамка группы с прежними членами — двигаем и члены.
                if matches!(o.content, ObjectContent::Group(_)) && o.content == s.objects[i].content {
                    let target = o.frame;
                    o.frame = s.objects[i].frame;
                    set_frame(&mut o, target);
                }
                // Диаграмма сменила вид или данные — её сборки подгоняются (подача, диапазон шагов).
                if let ObjectContent::Chart(c) = &o.content {
                    for b in s.builds.iter_mut().filter(|b| b.object == o.id) {
                        b.fit_chart(c);
                    }
                }
                // Весь текст фигуры стёрт — её «Клавиатура», «Мерцание» и «Сверкание» уходят тем же шагом отмены.
                if matches!(&o.content, ObjectContent::Shape(sh) if sh.text.as_ref().is_none_or(|t| t.body.is_empty())) {
                    s.builds.retain(|b| b.object != o.id || !b.effect.text_only());
                }
                s.objects[i] = o;
            }
            if let Some(names) = names {
                rename_slide_references(&mut s.objects, &names);
            }
        }
        Command::SetObjectFrames { slide, frames } => {
            let s = slide_mut(p, &slide)?;
            for f in frames {
                match s.object_index(&f.id) {
                    Some(i) => set_frame(&mut s.objects[i], f.frame),
                    None => {
                        let mut m = find_member(&s.objects, &f.id).ok_or_else(|| CoreError::ObjectNotFound(f.id.clone()))?.clone();
                        set_frame(&mut m, f.frame);
                        replace_member(&mut s.objects, m)?;
                    }
                }
            }
        }
        Command::ReplaceImage { slide, object, media: id } => {
            let pixel_size = media.get(&id).ok_or_else(|| CoreError::MediaNotFound(id.clone()))?.info.pixel_size;
            let s = slide_mut(p, &slide)?;
            let i = s.object_index(&object).ok_or_else(|| CoreError::ObjectNotFound(object.clone()))?;
            let o = &mut s.objects[i];
            if !(o.placeholder == Some(PlaceholderKind::Media) || matches!(o.content, ObjectContent::Image(_))) {
                return Err(CoreError::Invalid("картинку можно поставить только в заполнитель-картинку или вместо картинки".into()));
            }
            o.place_image(id, pixel_size);
        }
        Command::DeleteObjects { slide, objects } => {
            let s = slide_mut(p, &slide)?;
            for id in &objects {
                if s.object(id).is_none() && find_member(&s.objects, id).is_none() {
                    return Err(CoreError::ObjectNotFound(id.clone()));
                }
            }
            let set: HashSet<_> = objects.into_iter().collect();
            s.objects.retain(|o| !set.contains(&o.id));
            remove_members(&mut s.objects, &set);
            s.builds.retain(|b| !set.contains(&b.object));
        }
        Command::MoveObjects { slide, objects, to_index } => {
            let s = slide_mut(p, &slide)?;
            for id in &objects {
                if s.object(id).is_none() {
                    return Err(CoreError::ObjectNotFound(id.clone()));
                }
            }
            let set: HashSet<_> = objects.iter().cloned().collect();
            let (moving, mut rest): (Vec<_>, Vec<_>) = std::mem::take(&mut s.objects).into_iter().partition(|o| set.contains(&o.id));
            let max = rest.len() as u32;
            if to_index > max {
                return Err(CoreError::InvalidIndex { index: to_index, max });
            }
            let tail = rest.split_off(to_index as usize);
            rest.extend(moving);
            rest.extend(tail);
            s.objects = rest;
        }

        Command::SetShowSettings { settings } => p.show = settings,
        Command::SetLocale { locale } => p.locale = locale,
        Command::SetRecording { recording } => p.recording = recording,
        Command::SetView { view } => p.view = view,
        Command::SetSlidePlaceholder { slide, kind, visible } => {
            // У макета может быть несколько заполнителей одного вида («Фото (3 шт.)»):
            // показываются все, которых на слайде не хватает.
            let templates: Vec<SlideObject> = {
                let s = &p.slides[slide_index(p, &slide)?];
                p.theme.placeholder_templates(p.layout_for(s), kind).into_iter().map(SlideObject::placeholder_copy).collect()
            };
            let s = slide_mut(p, &slide)?;
            let present = s.objects.iter().filter(|o| o.placeholder == Some(kind)).count();
            if visible && present == 0 && templates.is_empty() {
                return Err(CoreError::Invalid("в макете слайда нет такого заполнителя".into()));
            }
            if visible {
                for mut o in templates.into_iter().skip(present) {
                    o.id = derived_object_id(&s.objects, &format!("{slide}/{kind:?}"));
                    out.created_objects.push(o.id.clone());
                    s.objects.push(o);
                }
            } else {
                let gone: HashSet<ObjectId> = s.objects.iter().filter(|o| o.placeholder == Some(kind)).map(|o| o.id.clone()).collect();
                s.objects.retain(|o| !gone.contains(&o.id));
                s.builds.retain(|b| !gone.contains(&b.object));
            }
        }
        Command::AlignObjects { slide, objects, edge } => {
            let size = p.slide_size;
            let s = slide_mut(p, &slide)?;
            let idx = object_indices(s, &objects)?;
            let b = if idx.len() == 1 { Frame::new(0.0, 0.0, size.width, size.height) } else { bounds(idx.iter().map(|&i| &s.objects[i].frame)) };
            for i in idx {
                let mut f = s.objects[i].frame;
                match edge {
                    AlignEdge::Left => f.x = b.x,
                    AlignEdge::Center => f.x = b.x + (b.width - f.width) / 2.0,
                    AlignEdge::Right => f.x = b.x + b.width - f.width,
                    AlignEdge::Top => f.y = b.y,
                    AlignEdge::Middle => f.y = b.y + (b.height - f.height) / 2.0,
                    AlignEdge::Bottom => f.y = b.y + b.height - f.height,
                }
                set_frame(&mut s.objects[i], f);
            }
        }
        Command::DistributeObjects { slide, objects, axis } => {
            let s = slide_mut(p, &slide)?;
            let mut idx = object_indices(s, &objects)?;
            if idx.len() < 3 {
                return Err(CoreError::Invalid("распределить можно от трёх объектов".into()));
            }
            let horizontal = axis == DistributeAxis::Horizontal;
            let pos = |f: &Frame| if horizontal { (f.x, f.width) } else { (f.y, f.height) };
            idx.sort_by(|&a, &b| pos(&s.objects[a].frame).0.total_cmp(&pos(&s.objects[b].frame).0));
            let start = idx.iter().map(|&i| pos(&s.objects[i].frame).0).fold(f64::INFINITY, f64::min);
            let end = idx.iter().map(|&i| pos(&s.objects[i].frame)).map(|(a, l)| a + l).fold(f64::NEG_INFINITY, f64::max);
            let total: f64 = idx.iter().map(|&i| pos(&s.objects[i].frame).1).sum();
            let gap = (end - start - total) / (idx.len() - 1) as f64;
            let mut at = start;
            for i in idx {
                let mut f = s.objects[i].frame;
                if horizontal {
                    f.x = at;
                    at += f.width + gap;
                } else {
                    f.y = at;
                    at += f.height + gap;
                }
                set_frame(&mut s.objects[i], f);
            }
        }
        Command::GroupObjects { slide, objects, id } => {
            let s = slide_mut(p, &slide)?;
            let mut idx = object_indices(s, &objects)?;
            if idx.len() < 2 {
                return Err(CoreError::Invalid("сгруппировать можно от двух объектов".into()));
            }
            idx.sort_unstable();
            let members: Vec<SlideObject> = idx.iter().map(|&i| s.objects[i].clone()).collect();
            let frame = bounds(members.iter().map(|o| &o.frame));
            let ids: HashSet<ObjectId> = members.iter().map(|o| o.id.clone()).collect();
            let mut group = SlideObject::new(frame, ObjectContent::Group(GroupObject { objects: members }));
            if let Some(id) = id {
                group.id = id;
            }
            let gid = group.id.clone();
            let at = idx[idx.len() - 1] + 1 - idx.len();
            s.objects.retain(|o| !ids.contains(&o.id));
            s.objects.insert(at, group);
            let mut seen = HashSet::new();
            s.builds.retain_mut(|b| {
                if ids.contains(&b.object) {
                    b.object = gid.clone();
                    seen.insert(b.phase)
                } else {
                    true
                }
            });
            out.created_objects.push(gid);
        }
        Command::UngroupObjects { slide, groups } => {
            let s = slide_mut(p, &slide)?;
            for gid in &groups {
                let i = s.object_index(gid).ok_or_else(|| CoreError::ObjectNotFound(gid.clone()))?;
                let g = s.objects[i].clone();
                let ObjectContent::Group(group) = g.content.clone() else {
                    return Err(CoreError::Invalid("объект не группа".into()));
                };
                let members: Vec<SlideObject> = group.objects.into_iter().map(|m| ungrouped_member(&g, m)).collect();
                out.created_objects.extend(members.iter().map(|m| m.id.clone()));
                s.objects.splice(i..=i, members);
                s.builds.retain(|b| &b.object != gid);
            }
        }

        Command::EditLayout { layout, commands } => crate::layouts::edit_layout(p, media, &layout, commands, out)?,
        Command::AddLayout { layout, index } => crate::layouts::add_layout(p, media, layout, index)?,
        Command::SetLayoutName { layout, name } => crate::layouts::layout_mut(p, &layout)?.name = name,
        Command::MoveLayout { layout, to_index } => crate::layouts::move_layout(p, &layout, to_index)?,
        Command::DeleteLayout { layout, replacement } => crate::layouts::delete_layout(p, &layout, &replacement)?,

        Command::Batch { commands, .. } => {
            for c in commands {
                apply(p, media, c, out)?;
            }
        }
    }
    Ok(())
}

fn insert_slide(p: &mut Presentation, slide: Slide, index: Option<u32>, out: &mut CommandResult) -> Result<(), CoreError> {
    let at = check_index(index, p.slides.len())?;
    out.created_slides.push(slide.id.clone());
    p.slides.insert(at, Arc::new(slide));
    Ok(())
}

pub(crate) fn check_index(index: Option<u32>, len: usize) -> Result<usize, CoreError> {
    match index {
        None => Ok(len),
        Some(i) if (i as usize) <= len => Ok(i as usize),
        Some(i) => Err(CoreError::InvalidIndex { index: i, max: len as u32 }),
    }
}

pub(crate) fn slide_index(p: &Presentation, id: &SlideId) -> Result<usize, CoreError> {
    p.slide_index(id).ok_or_else(|| CoreError::SlideNotFound(id.clone()))
}

fn slide_mut<'a>(p: &'a mut Presentation, id: &SlideId) -> Result<&'a mut Slide, CoreError> {
    let i = slide_index(p, id)?;
    Ok(Arc::make_mut(&mut p.slides[i]))
}

fn slide_set(p: &Presentation, ids: &[SlideId]) -> Result<HashSet<SlideId>, CoreError> {
    for id in ids {
        slide_index(p, id)?;
    }
    Ok(ids.iter().cloned().collect())
}

pub(crate) fn check_media(media: &MediaLibrary, id: &MediaId) -> Result<(), CoreError> {
    if media.contains(id) {
        Ok(())
    } else {
        Err(CoreError::MediaNotFound(id.clone()))
    }
}

pub(crate) fn check_objects_media(media: &MediaLibrary, objects: &[SlideObject]) -> Result<(), CoreError> {
    for o in objects {
        for m in o.media_refs() {
            check_media(media, m)?;
        }
    }
    Ok(())
}

fn validate_slide(slide: &Slide, media: &MediaLibrary) -> Result<(), CoreError> {
    let mut ids = HashSet::new();
    for o in &slide.objects {
        if !ids.insert(&o.id) {
            return Err(CoreError::DuplicateId(o.id.0.clone()));
        }
    }
    check_objects_media(media, &slide.objects)?;
    if let Some(Fill::Image { media: m, .. }) = &slide.background {
        check_media(media, m)?;
    }
    for b in &slide.builds {
        if !ids.contains(&b.object) {
            return Err(CoreError::ObjectNotFound(b.object.clone()));
        }
    }
    Ok(())
}

/// Новый id объекта, созданного самим ядром: зависит только от зерна и
/// того, что уже есть на слайде. Пробная правка пульта и настоящая получают
/// один и тот же id, и на объект можно сослаться дальше в том же пакете.
pub(crate) fn derived_object_id(objects: &[SlideObject], seed: &str) -> ObjectId {
    fn taken(objects: &[SlideObject], id: &ObjectId) -> bool {
        objects.iter().any(|o| &o.id == id || matches!(&o.content, ObjectContent::Group(g) if taken(&g.objects, id)))
    }
    (0..).map(|n| ObjectId::derived(&format!("{seed}#{n}"))).find(|id| !taken(objects, id)).expect("свободный id")
}

/// Копия слайда; id копии и её объектов выводятся из оригинала (см. `derived_object_id`).
fn duplicate_slide(p: &Presentation, src: &Slide) -> Slide {
    fn renew(o: &mut SlideObject, slide: &SlideId, remap: &mut HashMap<ObjectId, ObjectId>) {
        let new_id = ObjectId::derived(&format!("{slide}/{}", o.id));
        remap.insert(o.id.clone(), new_id.clone());
        o.id = new_id;
        if let ObjectContent::Group(g) = &mut o.content {
            for m in &mut g.objects {
                renew(m, slide, remap);
            }
        }
    }
    let mut copy = src.clone();
    copy.id = (0..).map(|n| SlideId::derived(&format!("{}/copy#{n}", src.id))).find(|id| p.slide(id).is_none()).expect("свободный id");
    // Комментарии остаются у оригинала.
    copy.comments.clear();
    let mut remap = HashMap::new();
    for o in &mut copy.objects {
        renew(o, &copy.id.clone(), &mut remap);
    }
    for b in &mut copy.builds {
        b.id = BuildId::random();
        if let Some(n) = remap.get(&b.object) {
            b.object = n.clone();
        }
    }
    copy
}

/// Позиции объектов на слайде (без повторов, в порядке запроса).
fn object_indices(s: &Slide, ids: &[ObjectId]) -> Result<Vec<usize>, CoreError> {
    let mut out = Vec::new();
    for id in ids {
        let i = s.object_index(id).ok_or_else(|| CoreError::ObjectNotFound(id.clone()))?;
        if !out.contains(&i) {
            out.push(i);
        }
    }
    if out.is_empty() {
        return Err(CoreError::Invalid("не выбрано ни одного объекта".into()));
    }
    Ok(out)
}

/// Прямоугольник, охватывающий рамки (без учёта поворота).
fn bounds<'a>(frames: impl Iterator<Item = &'a Frame>) -> Frame {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for f in frames {
        x0 = x0.min(f.x);
        y0 = y0.min(f.y);
        x1 = x1.max(f.x + f.width);
        y1 = y1.max(f.y + f.height);
    }
    Frame::new(x0, y0, x1 - x0, y1 - y0)
}

/// Член группы (на любой глубине) по id.
fn find_member<'a>(objects: &'a [SlideObject], id: &ObjectId) -> Option<&'a SlideObject> {
    objects.iter().find_map(|o| match &o.content {
        ObjectContent::Group(g) => g.objects.iter().find(|m| &m.id == id).or_else(|| find_member(&g.objects, id)),
        _ => None,
    })
}

/// Заменить члена группы с тем же id; рамки охватывающих групп пересчитываются по членам.
fn replace_member(objects: &mut [SlideObject], new: SlideObject) -> Result<(), CoreError> {
    fn go(objects: &mut [SlideObject], new: &SlideObject) -> bool {
        for o in objects.iter_mut() {
            let ObjectContent::Group(g) = &mut o.content else { continue };
            let done = if let Some(m) = g.objects.iter_mut().find(|m| m.id == new.id) {
                *m = new.clone();
                true
            } else {
                go(&mut g.objects, new)
            };
            if done {
                o.frame = bounds(g.objects.iter().map(|m| &m.frame));
                return true;
            }
        }
        false
    }
    let id = new.id.clone();
    if go(objects, &new) {
        Ok(())
    } else {
        Err(CoreError::ObjectNotFound(id))
    }
}

/// Убрать членов групп с указанными id; рамка группы подгоняется, пустая группа исчезает.
fn remove_members(objects: &mut Vec<SlideObject>, ids: &HashSet<ObjectId>) {
    for o in objects.iter_mut() {
        if let ObjectContent::Group(g) = &mut o.content {
            g.objects.retain(|m| !ids.contains(&m.id));
            remove_members(&mut g.objects, ids);
            if !g.objects.is_empty() {
                o.frame = bounds(g.objects.iter().map(|m| &m.frame));
            }
        }
    }
    objects.retain(|o| !matches!(&o.content, ObjectContent::Group(g) if g.objects.is_empty()));
}

/// Новая рамка объекта; у группы члены двигаются и масштабируются вместе с ней.
fn set_frame(o: &mut SlideObject, new: Frame) {
    let old = o.frame;
    if let ObjectContent::Group(g) = &mut o.content {
        let sx = if old.width > 0.0 { new.width / old.width } else { 1.0 };
        let sy = if old.height > 0.0 { new.height / old.height } else { 1.0 };
        for m in &mut g.objects {
            let f = m.frame;
            let mf = Frame { x: new.x + (f.x - old.x) * sx, y: new.y + (f.y - old.y) * sy, width: f.width * sx, height: f.height * sy, rotation: f.rotation };
            set_frame(m, mf);
        }
    }
    o.frame = new;
}

/// Член группы после разгруппировки: отражение группы, затем её поворот
/// вокруг центра группы (так же рисует отрисовка).
fn ungrouped_member(g: &SlideObject, mut m: SlideObject) -> SlideObject {
    let (gx, gy) = g.frame.center();
    let (mut cx, mut cy) = m.frame.center();
    let mut rotation = m.frame.rotation;
    if g.flip_horizontal {
        cx = 2.0 * gx - cx;
        rotation = -rotation;
        m.flip_horizontal = !m.flip_horizontal;
    }
    if g.flip_vertical {
        cy = 2.0 * gy - cy;
        rotation = -rotation;
        m.flip_vertical = !m.flip_vertical;
    }
    let a = g.frame.rotation.to_radians();
    let (dx, dy) = (cx - gx, cy - gy);
    let (nx, ny) = (gx + dx * a.cos() - dy * a.sin(), gy + dx * a.sin() + dy * a.cos());
    let mut f = m.frame;
    f.rotation = (rotation + g.frame.rotation).rem_euclid(360.0);
    let target = Frame { x: nx - f.width / 2.0, y: ny - f.height / 2.0, ..f };
    set_frame(&mut m, target);
    m.frame.rotation = f.rotation;
    m
}

/// «Клавиатура», «Мерцание», «Сверкание» — только для текста, как у Keynote.
fn check_text_only(b: &Build, o: &SlideObject) -> Result<(), CoreError> {
    if b.effect.text_only() && o.text_content().is_none() {
        return Err(CoreError::Invalid("эффект только для текста: «Клавиатура», «Мерцание» и «Сверкание» — для текстового блока или фигуры с текстом".into()));
    }
    Ok(())
}

/// «Начать/Остановить фильм» — только для видео, «Запустить/Остановить аудио» — только для аудио.
fn check_media_build(b: &Build, o: &SlideObject) -> Result<(), CoreError> {
    if b.effect.is_video_only() && !matches!(o.content, ObjectContent::Video(_)) {
        return Err(CoreError::Invalid("эффекты «Начать фильм» и «Остановить фильм» подходят только к фильму".into()));
    }
    if b.effect.is_audio_only() && !matches!(o.content, ObjectContent::Audio(_)) {
        return Err(CoreError::Invalid("эффекты «Запустить аудио» и «Остановить аудио» подходят только к аудио".into()));
    }
    Ok(())
}

/// «Прорисовка линии» — только для линий, путей пера и фигур (как в Keynote 14.5).
fn check_line_draw_build(b: &Build, o: &SlideObject) -> Result<(), CoreError> {
    if b.effect.is_line_draw_only() && !matches!(o.content, ObjectContent::Shape(_)) {
        return Err(CoreError::Invalid("эффект «Прорисовка линии» подходит только к линиям, путям пера и фигурам".into()));
    }
    Ok(())
}

/// Сборка смены кадра галереи: фаза «Действие» с одним из четырёх эффектов галереи Keynote 14.5.
fn is_gallery_action_effect(b: &Build) -> bool {
    b.phase == BuildPhase::Action
        && matches!(
            b.effect,
            BuildEffect::Appear | BuildEffect::Dissolve | BuildEffect::FadeAndMove { .. } | BuildEffect::MoveIn { .. }
        )
}

/// Эффект действия — только в фазе «Действие», и наоборот (кроме смены кадра галереи); у пути есть конец; медиа-сборки — в своей фазе.
fn check_build_effect(b: &Build, o: Option<&SlideObject>) -> Result<(), CoreError> {
    let gallery_action = is_gallery_action_effect(b) && o.is_some_and(|obj| matches!(obj.content, ObjectContent::Gallery(_)));
    if !gallery_action && b.effect.is_action() != (b.phase == BuildPhase::Action) {
        return Err(CoreError::Invalid("эффект не подходит к фазе сборки".into()));
    }
    if let Some(expected) = b.effect.media_phase() {
        if b.phase != expected {
            return Err(CoreError::Invalid("эффект воспроизведения не подходит к фазе сборки".into()));
        }
    }
    if matches!(&b.effect, BuildEffect::Move { points, .. } if points.is_empty()) {
        return Err(CoreError::Invalid("у пути перемещения нет конечной точки".into()));
    }
    Ok(())
}
