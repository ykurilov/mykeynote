//! Смена темы документа одним шагом отмены — одна для окна «Изменить тему»
//! (встроенные и свои темы) и для агента. Настройки документа, а не темы,
//! остаются: именованные цвета, свои стили фигур, текстовых блоков, изображений и линий (стили темы, даже вновь определённые, — от новой темы), стили списков (абзацы
//! ссылаются на них по имени) и клавиши стилей F1–F8. Заполнители, которые
//! пользователь не двигал, встают по макету новой темы; фигуры в акцентных
//! цветах старой темы берут те же по счёту цвета новой.
use mk_model::*;

use crate::{Command, ObjectFrame};

/// Выбор в окне «Изменить тему…» сверх самой темы, как у Keynote 14.5.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeChange {
    /// «Сохранить изменения стиля» (включено по умолчанию): снято — текст заполнителей
    /// берёт оформление новой темы.
    pub keep_style_changes: bool,
    /// Новый размер слайда из списка «Широкие (16:9) / Стандартные (4:3)»; `None` — прежний.
    pub size: Option<Size>,
}

impl Default for ThemeChange {
    fn default() -> Self {
        Self { keep_style_changes: true, size: None }
    }
}

/// Команда смены темы `p` на `theme` с правками стиля и прежним размером — как у агента.
pub fn theme_change_command(p: &Presentation, theme: Theme) -> Command {
    theme_change_command_with(p, theme, ThemeChange::default())
}

/// Команда смены темы `p` на встроенную `theme` с выбором окна «Изменить тему…».
pub fn theme_change_command_with(p: &Presentation, theme: Theme, change: ThemeChange) -> Command {
    theme_change_command_sized(p, theme, mk_themes::DEFAULT_SLIDE_SIZE, change)
}

/// Команда смены темы `p` на `theme`, сделанную для слайдов `theme_size` (своя тема — размер
/// её документа). Тема встаёт в размере документа или выбранном в окне. Новый размер — как у
/// Keynote 14.5: всё на слайдах ×k по центру, а заполнители, которые не двигали, — по макету.
pub fn theme_change_command_sized(original: &Presentation, theme: Theme, theme_size: Size, change: ThemeChange) -> Command {
    let size = change.size.filter(|s| s.width > 0.0 && s.height > 0.0).unwrap_or(original.slide_size);
    let mut theme = mk_themes::theme_for_size(&theme, theme_size, size);
    let untouched = untouched_placeholders(original);
    let resized;
    let p = if size != original.slide_size {
        resized = crate::slide_size::resized(original, size);
        &resized
    } else {
        original
    };
    let old = &p.theme;
    theme.palette.named = old.palette.named.clone();
    theme.image_styles = old.image_styles.clone();
    theme.line_styles = old.line_styles.clone();
    theme.own_shape_styles = old.own_shape_styles.clone();
    theme.own_text_box_styles = old.own_text_box_styles.clone();
    theme.list_styles = old.list_styles.clone();
    theme.style_shortcuts = old.style_shortcuts.clone();
    // Слайд на своём макете старой темы, которого нет в новой, сначала переходит
    // на ближайший общий макет: иначе он откроется первым макетом новой темы.
    let mut moved = p.clone();
    let mut commands = Vec::new();
    for slide in &p.slides {
        let has = |t: &Theme, id: &LayoutId| t.layouts.iter().any(|l| &l.id == id);
        if has(&theme, &slide.layout) {
            continue;
        }
        let Some(layout) = mk_themes::layout_ids::common_layout_for(slide.layout.as_str()).map(LayoutId::from) else { continue };
        if has(&theme, &layout) && crate::layouts::set_slide_layout(&mut moved, &slide.id, &layout).is_ok() {
            commands.push(Command::SetSlideLayout { slide: slide.id.clone(), layout });
        }
    }
    let moves = commands.len();
    let p = &moved;
    for slide in &p.slides {
        let layout_of = |t: &Theme| t.layouts.iter().find(|l| l.id == slide.layout).or_else(|| t.layouts.first()).cloned();
        let (Some(before), Some(after)) = (layout_of(old), layout_of(&theme)) else { continue };
        let frames: Vec<ObjectFrame> = slide
            .objects
            .iter()
            .filter_map(|o| {
                let kind = o.placeholder?;
                let was = before.objects.iter().find(|x| x.placeholder == Some(kind))?;
                let now = after.objects.iter().find(|x| x.placeholder == Some(kind))?;
                ((untouched.contains(&o.id) || same_frame(&was.frame, &o.frame)) && !same_frame(&now.frame, &o.frame)).then(|| ObjectFrame { id: o.id.clone(), frame: now.frame })
            })
            .collect();
        // Флажок «Сохранить изменения стиля» снят: текст заполнителей — по макету новой темы,
        // место — то, куда его ставит смена темы.
        let reset: Vec<SlideObject> = if change.keep_style_changes {
            Vec::new()
        } else {
            crate::layouts::placeholders_restyled(slide, &after, |o| frames.iter().find(|f| f.id == o.id).map_or(o.frame, |f| f.frame))
        };
        if !frames.is_empty() {
            commands.push(Command::SetObjectFrames { slide: slide.id.clone(), frames });
        }
        if !reset.is_empty() {
            commands.push(Command::UpdateObjects { slide: slide.id.clone(), objects: reset });
        }
        let recolored: Vec<SlideObject> = slide.objects.iter().filter_map(|o| recolor_accents(o, &old.palette.accents, &theme.palette.accents)).collect();
        if !recolored.is_empty() {
            commands.push(Command::UpdateObjects { slide: slide.id.clone(), objects: recolored });
        }
    }
    commands.insert(moves, Command::SetTheme { theme });
    if size != original.slide_size {
        commands.insert(0, Command::SetSlideSize { size });
    }
    Command::Batch { label: "смену темы".into(), commands }
}

/// Заполнители слайдов `p`, которые стоят по своему макету: их не двигали.
fn untouched_placeholders(p: &Presentation) -> std::collections::HashSet<ObjectId> {
    let mut ids = std::collections::HashSet::new();
    for slide in &p.slides {
        let Some(layout) = p.theme.layouts.iter().find(|l| l.id == slide.layout).or_else(|| p.theme.layouts.first()) else { continue };
        for o in &slide.objects {
            let Some(kind) = o.placeholder else { continue };
            if layout.objects.iter().find(|x| x.placeholder == Some(kind)).is_some_and(|was| same_frame(&was.frame, &o.frame)) {
                ids.insert(o.id.clone());
            }
        }
    }
    ids
}

fn same_frame(a: &Frame, b: &Frame) -> bool {
    a.x == b.x && a.y == b.y && a.width == b.width && a.height == b.height && a.rotation == b.rotation
}

/// Фигура с акцентными цветами старой темы, перекрашенная в новые; `None` — перекрашивать нечего.
fn recolor_accents(o: &SlideObject, from: &[Color], to: &[Color]) -> Option<SlideObject> {
    let ObjectContent::Shape(shape) = &o.content else { return None };
    let map = |c: Color| from.iter().position(|x| *x == c).and_then(|i| to.get(i).copied()).unwrap_or(c);
    let mut next = shape.clone();
    if let Fill::Solid { color } = &mut next.fill {
        *color = map(*color);
    }
    if let Some(stroke) = &mut next.stroke {
        stroke.color = map(stroke.color);
    }
    let changed = next.fill != shape.fill || next.stroke != shape.stroke;
    changed.then(|| SlideObject { content: ObjectContent::Shape(next), ..o.clone() })
}
