//! Разбор объектов слайда Keynote: заполнители, текстовые блоки, фигуры, линии,
//! картинки из `Data/` и группы (`TSD.GroupArchive`), включая положение, размер,
//! поворот, отражение и обрезку.

use std::collections::HashMap;

use mk_model::{
    Crop, Elbow, Fill, Frame, GroupObject, ImageAdjustments, ImageObject, LineEnd, ObjectContent,
    ObjectId, PlaceholderKind, ShapeGeometry, ShapeObject, SlideComment, SlideObject, TextContent,
    TextObject, TextRole,
};

use super::comments::{apply_drawable_extras, import_free_comment, MAX_SLIDE_COMMENTS};
use super::import::Importer;
use super::style::{parse_line_end, resolve_media_style, ResolvedShapeStyle};
use super::text::read_text_content;
use super::types::*;
use super::wire::ProtoMsg;

/// Максимальная глубина вложенности групп `TSD.GroupArchive`.
const MAX_GROUP_DEPTH: usize = 32;
/// Максимум дочерних объектов в одной группе.
const MAX_GROUP_CHILDREN: usize = 2_000;
/// Максимум сегментов в одном векторном контуре Безье.
const MAX_PATH_OPS: usize = 20_000;

/// Результат разбора геометрии `TSD.GeometryArchive`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ParsedGeometry {
    pub frame: Frame,
    pub width_valid: bool,
    pub height_valid: bool,
    pub flip_h: bool,
    pub flip_v: bool,
}

/// Разобрать `TSD.GeometryArchive` со смещением родительской группы `(ox, oy)`.
pub(crate) fn parse_geometry(msg: &ProtoMsg, offset: (f64, f64)) -> ParsedGeometry {
    let fin = |v: Option<f32>| v.filter(|x| x.is_finite()).unwrap_or(0.0) as f64;
    let (px, py) = msg
        .msg(1)
        .map(|p| (fin(p.f32(1)), fin(p.f32(2))))
        .unwrap_or((0.0, 0.0));
    let (w, h) = msg
        .msg(2)
        .map(|s| (fin(s.f32(1)).max(0.0), fin(s.f32(2)).max(0.0)))
        .unwrap_or((0.0, 0.0));
    let flags = msg.u32(3).unwrap_or(3);
    // Биты TSD.GeometryArchive.flags: 1=widthValid, 2=heightValid, 4=horizontalFlip, 8=verticalFlip.
    let width_valid = (flags & 1) != 0;
    let height_valid = (flags & 2) != 0;
    let flip_h = (flags & 4) != 0;
    let flip_v = (flags & 8) != 0;
    // Угол в Keynote хранится против часовой стрелки в градусах; у нас — по часовой.
    let ccw = msg.f32(4).unwrap_or(0.0) as f64;
    let rotation = if !ccw.is_finite() || ccw.abs() < 1e-4 {
        0.0
    } else {
        (-ccw).rem_euclid(360.0)
    };
    ParsedGeometry {
        frame: Frame { x: px + offset.0, y: py + offset.1, width: w, height: h, rotation },
        width_valid,
        height_valid,
        flip_h,
        flip_v,
    }
}

/// Разобрать базовые свойства `TSD.DrawableArchive`.
pub(crate) struct DrawableBase {
    pub geom: ParsedGeometry,
    pub locked: bool,
    pub lock_aspect: bool,
    pub description: String,
}

pub(crate) fn parse_drawable_base(msg: &ProtoMsg, offset: (f64, f64)) -> DrawableBase {
    let geom = msg
        .msg(1)
        .map(|g| parse_geometry(&g, offset))
        .unwrap_or(ParsedGeometry {
            frame: Frame::new(offset.0, offset.1, 0.0, 0.0),
            width_valid: true,
            height_valid: true,
            flip_h: false,
            flip_v: false,
        });
    DrawableBase {
        geom,
        locked: msg.bool(5).unwrap_or(false),
        lock_aspect: msg.bool(7).unwrap_or(false),
        description: msg.str(8).unwrap_or("").to_string(),
    }
}

/// Импортировать один объект слайда по id (без клонирования `ProtoMsg`).
/// Заполняет `id_map` (`keynote_id -> ObjectId`) для привязки соединительных линий и сборок,
/// а также собирает свободные и объектные комментарии слайда в `comments`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn import_drawable<'a>(
    imp: &mut Importer<'a>,
    obj_id: u64,
    offset: (f64, f64),
    slide_number_visible: bool,
    group_depth: usize,
    id_map: &mut HashMap<u64, ObjectId>,
    connections: &mut Vec<(ObjectId, u64, u64)>,
    comments: Option<&mut Vec<SlideComment>>,
) -> Option<SlideObject> {
    import_drawable_inner(
        imp,
        obj_id,
        offset,
        slide_number_visible,
        group_depth,
        false,
        id_map,
        connections,
        comments,
    )
}

#[allow(clippy::too_many_arguments)]
fn import_drawable_inner<'a>(
    imp: &mut Importer<'a>,
    obj_id: u64,
    offset: (f64, f64),
    slide_number_visible: bool,
    group_depth: usize,
    in_freehand: bool,
    id_map: &mut HashMap<u64, ObjectId>,
    connections: &mut Vec<(ObjectId, u64, u64)>,
    mut comments: Option<&mut Vec<SlideComment>>,
) -> Option<SlideObject> {
    if group_depth > MAX_GROUP_DEPTH {
        imp.skip("превышен предел глубины групп — часть объектов пропущена");
        return None;
    }
    if !imp.claim_drawable(obj_id) {
        return None;
    }
    let archive: &'a super::package::KeynoteArchive = imp.archive;
    let obj = archive.get(obj_id)?;
    let mut result = match obj.msg_type {
        KN_PLACEHOLDER | KN_PLACEHOLDER_OLD => {
            let kind = obj.msg.u32(2).unwrap_or(0);
            let placeholder = match kind {
                1 => {
                    if !slide_number_visible {
                        return None;
                    }
                    Some(PlaceholderKind::SlideNumber)
                }
                2 => Some(PlaceholderKind::Title),
                3 => Some(PlaceholderKind::Body),
                4 => Some(PlaceholderKind::Media),
                _ => None,
            };
            let shape_info = obj.msg.msg(1)?;
            let mut so = import_wp_shape(imp, &shape_info, offset, placeholder)?;
            id_map.insert(obj_id, so.id.clone());
            // У заполнителя номера слайда ставим маркер «#», если текст пустой.
            if placeholder == Some(PlaceholderKind::SlideNumber) {
                if let Some(tc) = so.text_content_mut() {
                    if tc.body.text().trim().is_empty() {
                        tc.body = mk_model::TextBody::plain("#");
                    }
                }
            }
            Some(so)
        }
        TSWP_SHAPE_INFO => {
            let so = import_wp_shape(imp, &obj.msg, offset, None)?;
            id_map.insert(obj_id, so.id.clone());
            Some(so)
        }
        TSWP_COMMENT_INFO => {
            if let Some(list) = comments.as_deref_mut() {
                if list.len() < MAX_SLIDE_COMMENTS {
                    if let Some(c) = import_free_comment(imp, &obj.msg, offset) {
                        list.push(c);
                    }
                } else {
                    imp.skip("превышен предел числа комментариев на слайде — часть не перенесена");
                }
            } else {
                imp.theme_comments_skipped = true;
                imp.skip("комментарии в макетах не поддерживаются и не перенесены");
            }
            return None;
        }
        TSD_SHAPE => {
            let so = import_tsd_shape(imp, &obj.msg, offset, None, false, None, in_freehand)?;
            id_map.insert(obj_id, so.id.clone());
            Some(so)
        }
        TSD_CONNECTION_LINE => {
            let shape_arc = obj.msg.msg(1)?;
            let so = import_tsd_shape(imp, &shape_arc, offset, None, false, None, false)?;
            id_map.insert(obj_id, so.id.clone());
            if let (Some(from_id), Some(to_id)) = (obj.msg.ref_id(2), obj.msg.ref_id(3)) {
                connections.push((so.id.clone(), from_id, to_id));
            }
            Some(so)
        }
        TSD_IMAGE => {
            let so = import_image(imp, obj_id, &obj.msg, offset)?;
            id_map.insert(obj_id, so.id.clone());
            Some(so)
        }
        TSD_GROUP | TSD_FREEHAND_DRAWING => {
            import_group_or_freehand(
                imp,
                obj_id,
                obj.msg_type,
                &obj.msg,
                offset,
                slide_number_visible,
                group_depth,
                id_map,
                connections,
                comments.as_deref_mut(),
            )
        }
        // Срез 3: таблицы и диаграммы.
        TST_TABLE_INFO => {
            let so = super::table::import_table(imp, &obj.msg, offset)?;
            id_map.insert(obj_id, so.id.clone());
            Some(so)
        }
        TSCH_CHART_DRAWABLE => {
            let so = super::chart::import_chart(imp, &obj.msg, offset)?;
            id_map.insert(obj_id, so.id.clone());
            Some(so)
        }
        TSD_MOVIE => {
            let so = super::media::import_movie(imp, &obj.msg, offset)?;
            id_map.insert(obj_id, so.id.clone());
            Some(so)
        }
        TSWP_EQUATION_INFO => {
            imp.skip("математические уравнения не поддерживаются и не перенесены");
            None
        }
        _ => {
            imp.skip("неподдерживаемые объекты Keynote не перенесены");
            None
        }
    };

    if let Some(so) = result.as_mut() {
        if let Some(drawable_arc) = drawable_archive_of(obj.msg_type, &obj.msg) {
            apply_drawable_extras(imp, &drawable_arc, so, comments);
        }
    }
    result
}

/// Разобрать группу (`TSD.GroupArchive`, тип 3008) или iPad-рисунок от руки
/// (`TSD.GroupArchive` с расширением 100 `FreehandDrawingArchive` либо тип 3090 `TSDFreehandDrawingInfo`).
///
/// По `TSDArchives.proto` Keynote 14.5:
/// - `GroupArchive.children` (f2) — дочерние штрихи/фигуры (обычно `TSD.ShapeArchive` с `BezierPathSourceArchive`);
/// - `GroupArchive.fake_shape_for_empty_group` (f3) — служебная пустышка, пропускается;
/// - `FreehandDrawingArchive` (ext 100): `spacer_shape` (f1, невидимая распорка границ — пропускается),
///   `opacity` (f2, общая непрозрачность рисунка), `animation` (f3: `duration` f1, `should_loop` f2).
#[allow(clippy::too_many_arguments)]
fn import_group_or_freehand(
    imp: &mut Importer<'_>,
    obj_id: u64,
    msg_type: u32,
    msg: &ProtoMsg,
    offset: (f64, f64),
    slide_number_visible: bool,
    group_depth: usize,
    id_map: &mut HashMap<u64, ObjectId>,
    connections: &mut Vec<(ObjectId, u64, u64)>,
    mut comments: Option<&mut Vec<SlideComment>>,
) -> Option<SlideObject> {
    let freehand = msg.msg(100);
    let is_freehand = msg_type == TSD_FREEHAND_DRAWING || freehand.is_some();
    let fake_shape_id = msg.ref_id(3);
    let spacer_shape_id = freehand.as_ref().and_then(|fh| fh.ref_id(1));

    let drawing_opacity = freehand
        .as_ref()
        .and_then(|fh| fh.f64(2))
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, 1.0))
        .unwrap_or(1.0);

    if let Some(anim) = freehand.as_ref().and_then(|fh| fh.msg(3)) {
        let loops = anim.bool(2) == Some(true);
        let dur = anim.f64(1).filter(|v| v.is_finite()).unwrap_or(0.0);
        if loops || dur > 0.0 {
            imp.skip("автоматическое воспроизведение анимации рисунка от руки не перенесено");
        }
    }

    let base = msg
        .msg(1)
        .map(|d| parse_drawable_base(&d, offset))
        .unwrap_or_else(|| DrawableBase {
            geom: ParsedGeometry {
                frame: Frame::new(offset.0, offset.1, 0.0, 0.0),
                width_valid: true,
                height_valid: true,
                flip_h: false,
                flip_v: false,
            },
            locked: false,
            lock_aspect: false,
            description: String::new(),
        });
    let child_offset = (base.geom.frame.x, base.geom.frame.y);
    let comments_start = comments.as_ref().map_or(0, |list| list.len());
    let mut children = Vec::new();
    for cid in msg.repeated_ref_ids(2).into_iter().take(MAX_GROUP_CHILDREN) {
        if Some(cid) == fake_shape_id || Some(cid) == spacer_shape_id {
            continue;
        }
        if let Some(mut child) = import_drawable_inner(
            imp,
            cid,
            child_offset,
            slide_number_visible,
            group_depth + 1,
            is_freehand,
            id_map,
            connections,
            comments.as_deref_mut(),
        ) {
            if is_freehand {
                // Невидимая пустая распорка без заливки, обводки и текста — пропускаем.
                if let ObjectContent::Shape(sh) = &child.content {
                    if matches!(sh.fill, Fill::None) && sh.stroke.is_none() && sh.text.is_none() {
                        continue;
                    }
                }
                // Одиночное касание Apple Pencil (вырожденный штрих 0×0) превращаем в видимую точку.
                normalize_freehand_dot(&mut child);
            }
            children.push(child);
        }
    }
    if children.is_empty() {
        return None;
    }
    // Если группа отражена или повёрнута, переводим координаты комментариев
    // дочерних объектов в систему координат слайда (совпадает с `displayFrame`).
    if base.geom.flip_h || base.geom.flip_v || base.geom.frame.rotation.abs() > 1e-6 {
        if let Some(list) = comments.as_deref_mut() {
            transform_group_comments(
                &mut list[comments_start..],
                &children,
                &base.geom.frame,
                base.geom.flip_h,
                base.geom.flip_v,
            );
        }
    }
    let mut group = SlideObject::new(base.geom.frame, ObjectContent::Group(GroupObject { objects: children }));
    group.opacity = drawing_opacity;
    group.locked = base.locked;
    group.lock_aspect = base.lock_aspect;
    group.flip_horizontal = base.geom.flip_h;
    group.flip_vertical = base.geom.flip_v;
    id_map.insert(obj_id, group.id.clone());
    Some(group)
}

/// Вырожденный штрих-точку (0×0 от одиночного касания пером на iPad) превращаем в круг диаметром в толщину штриха.
fn normalize_freehand_dot(child: &mut SlideObject) {
    if child.frame.width >= 0.5 || child.frame.height >= 0.5 {
        return;
    }
    if let ObjectContent::Shape(sh) = &mut child.content {
        if matches!(sh.fill, Fill::None) && sh.text.is_none() {
            if let Some(st) = sh.stroke.take() {
                let d = st.width.clamp(1.0, 200.0);
                child.frame.x -= (d - child.frame.width) * 0.5;
                child.frame.y -= (d - child.frame.height) * 0.5;
                child.frame.width = d;
                child.frame.height = d;
                sh.geometry = ShapeGeometry::Ellipse;
                sh.fill = Fill::solid(st.color);
            }
        }
    }
}

/// Подгонка толщины кистей внутри iPad-рисунков от руки под визуальную толщину Keynote 14.5
/// (замер по пикселям живого Keynote 14.5; обычные линии вне рисунков от руки не затрагиваются).
fn adjust_freehand_stroke(stroke: &mut mk_model::Stroke, brush_name: Option<&str>) {
    let Some(name) = brush_name else { return };
    let factor: f64 = if name.contains("Pencil") {
        0.92
    } else if name.contains("Crayon") {
        0.96
    } else if name.contains("Pen") {
        0.68
    } else {
        1.0
    };
    if (factor - 1.0).abs() > 1e-3 {
        stroke.width = (stroke.width * factor).max(0.5);
    }
}

/// Достать базовый `TSD.DrawableArchive` из сообщения любого поддерживаемого объекта слайда.
fn drawable_archive_of(msg_type: u32, msg: &ProtoMsg) -> Option<ProtoMsg> {
    match msg_type {
        KN_PLACEHOLDER | KN_PLACEHOLDER_OLD => msg.msg(1)?.msg(1)?.msg(1),
        TSWP_SHAPE_INFO | TSD_CONNECTION_LINE => msg.msg(1)?.msg(1),
        TSD_SHAPE
        | TSD_IMAGE
        | TSD_GROUP
        | TSD_FREEHAND_DRAWING
        | TST_TABLE_INFO
        | TSCH_CHART_DRAWABLE
        | TSD_MOVIE => msg.msg(1),
        _ => None,
    }
}

fn import_wp_shape(
    imp: &mut Importer<'_>,
    shape_info: &ProtoMsg,
    offset: (f64, f64),
    placeholder: Option<PlaceholderKind>,
) -> Option<SlideObject> {
    let tsd_shape = shape_info.msg(1)?;
    let storage_id = shape_info.ref_id(4).or_else(|| shape_info.ref_id(2));
    let is_text_box = shape_info.bool(6).unwrap_or(false);
    import_tsd_shape(imp, &tsd_shape, offset, storage_id, is_text_box, placeholder, false)
}

fn import_tsd_shape(
    imp: &mut Importer<'_>,
    tsd_shape: &ProtoMsg,
    offset: (f64, f64),
    storage_id: Option<u64>,
    is_text_box: bool,
    placeholder: Option<PlaceholderKind>,
    in_freehand: bool,
) -> Option<SlideObject> {
    let base = tsd_shape
        .msg(1)
        .map(|d| parse_drawable_base(&d, offset))?;
    let style: ResolvedShapeStyle = tsd_shape
        .ref_id(2)
        .map(|sid| imp.shape_style(sid))
        .unwrap_or_default();

    let head_end = style
        .head_end
        .or_else(|| tsd_shape.msg(4).map(|e| parse_line_end(&e)))
        .unwrap_or(LineEnd::None);
    let tail_end = style
        .tail_end
        .or_else(|| tsd_shape.msg(5).map(|e| parse_line_end(&e)))
        .unwrap_or(LineEnd::None);

    let mut frame = base.geom.frame;
    let (geometry, path_fh, path_fv) = match tsd_shape.msg(3) {
        Some(ps) => parse_path_source(&ps, head_end, tail_end, &mut frame, false, in_freehand),
        None => (ShapeGeometry::Rectangle, false, false),
    };

    let has_fill_or_stroke = !matches!(style.fill, Fill::None) || style.stroke.is_some();

    let role = match placeholder {
        Some(PlaceholderKind::Title) => TextRole::Title,
        Some(PlaceholderKind::Subtitle) => TextRole::Subtitle,
        Some(PlaceholderKind::Body) => TextRole::Body,
        Some(PlaceholderKind::SlideNumber) => TextRole::Caption,
        _ if is_text_box || (matches!(geometry, ShapeGeometry::Rectangle) && !has_fill_or_stroke) => {
            TextRole::TextBox
        }
        _ => TextRole::Label,
    };

    let text: Option<TextContent> =
        storage_id.and_then(|sid| read_text_content(imp, sid, role, &style.text_props));

    let has_visible_text = text.as_ref().is_some_and(|t| !t.body.text().is_empty());

    // Пустой текстовый блок без заливки/обводки (например, нижний блок «Автор и дата»
    // на титульном слайде Keynote, приходящий как `TSWP.ShapeInfoArchive`) ведёт себя как
    // текстовый заполнитель: редактор рисует тонкую рамку на холсте, а показ/PDF — нет.
    let empty_text_guide = placeholder.is_none()
        && storage_id.is_some()
        && matches!(geometry, ShapeGeometry::Rectangle)
        && !has_fill_or_stroke
        && !has_visible_text;
    let effective_placeholder = if empty_text_guide {
        Some(PlaceholderKind::Subtitle)
    } else {
        placeholder
    };

    // Текстовый блок или заполнитель текста: прямоугольник без фигуры (или с флагом is_text_box).
    let as_text_object = effective_placeholder.is_some()
        || (is_text_box && matches!(geometry, ShapeGeometry::Rectangle))
        || (matches!(geometry, ShapeGeometry::Rectangle) && !has_fill_or_stroke && has_visible_text);

    let content = if as_text_object {
        let tc = text.unwrap_or_else(|| TextContent::new(role, ""));
        // В Keynote свежевставленный текстовый блок («Вставить › Текстовый блок») до ручного
        // изменения ширины хранит `size = (0, 0)` и `flags` без `widthValid`/`heightValid`,
        // подбирая размер по содержимому. Мерим общим движком вёрстки `mk_render::measure_text_box_size`,
        // чтобы блок не схлопывался в однобуквенную колонку.
        if (!base.geom.width_valid && frame.width <= 1.0)
            || (!base.geom.height_valid && frame.height <= 1.0)
        {
            let max_w = if frame.x >= 0.0 && frame.x < imp.slide_size.width - 120.0 {
                (imp.slide_size.width - frame.x - 16.0).max(160.0)
            } else {
                (imp.slide_size.width * 0.9).max(160.0)
            };
            let measured = mk_render::measure_text_box_size(
                &imp.theme,
                &tc,
                max_w,
                mk_render::FontLibrary::shared(),
            );
            if !base.geom.width_valid && frame.width <= 1.0 {
                if measured.width.is_finite() && measured.width > 0.0 {
                    frame.width = measured.width;
                } else {
                    frame.width = 160.0_f64.min(max_w);
                }
            }
            if !base.geom.height_valid && frame.height <= 1.0 {
                if measured.height.is_finite() && measured.height > 0.0 {
                    frame.height = measured.height.min(imp.slide_size.height);
                } else {
                    frame.height = 48.0_f64.min(imp.slide_size.height);
                }
            }
        }
        ObjectContent::Text(TextObject { text: tc, fill: style.fill, stroke: style.stroke })
    } else {
        let mut stroke = style.stroke;
        if in_freehand && (frame.width >= 0.5 || frame.height >= 0.5) {
            if let Some(st) = stroke.as_mut() {
                adjust_freehand_stroke(st, style.stroke_brush_name.as_deref());
            }
        }
        ObjectContent::Shape(ShapeObject {
            geometry,
            fill: style.fill,
            stroke,
            text: text.filter(|t| !t.body.text().is_empty()),
            connection: None,
        })
    };

    let mut obj = SlideObject::new(frame, content);
    obj.opacity = style.opacity;
    obj.locked = base.locked;
    obj.lock_aspect = base.lock_aspect;
    obj.shadow = style.shadow;
    obj.reflection = style.reflection;
    obj.placeholder = effective_placeholder;
    obj.flip_horizontal = base.geom.flip_h ^ path_fh;
    obj.flip_vertical = base.geom.flip_v ^ path_fv;
    Some(obj)
}

/// Разобрать `TSD.ImageAdjustmentsArchive` (поле 14 в `TSD.ImageArchive`).
/// Возвращает `(adjustments, use_baked_adjusted)`: если включены `enhance` (13) или
/// `gamma` (12), для которых в `ImageAdjustments` нет отдельного поля, лучше взять
/// предзапечённую картинку `adjustedData` (15), не дублируя фильтры.
fn parse_image_adjustments(msg: &ProtoMsg) -> (Option<ImageAdjustments>, bool) {
    let f = |field: u32, lo: f64, hi: f64, default: f64| -> f64 {
        msg.f32(field)
            .filter(|v| v.is_finite())
            .map(|v| (v as f64).clamp(lo, hi))
            .unwrap_or(default)
    };
    let enhance = msg.bool(13).unwrap_or(false);
    let has_gamma = msg.f32(12).is_some_and(|g| g.is_finite() && g.abs() > 1e-3);
    let black_level = f(10, 0.0, 0.99, 0.0);
    let white_level = f(11, (black_level + 0.01).min(1.0), 1.0, 1.0);
    let adj = ImageAdjustments {
        exposure: f(1, -1.0, 1.0, 0.0),
        saturation: f(2, -1.0, 1.0, 0.0),
        contrast: f(3, -1.0, 1.0, 0.0),
        highlights: f(4, 0.0, 1.0, 0.0),
        shadows: f(5, 0.0, 1.0, 0.0),
        sharpness: f(6, 0.0, 1.0, 0.0),
        denoise: f(7, 0.0, 1.0, 0.0),
        temperature: f(8, -1.0, 1.0, 0.0),
        tint: f(9, -1.0, 1.0, 0.0),
        black_level,
        white_level,
    };
    let adj = if adj.is_neutral() { None } else { Some(adj) };
    (adj, enhance || has_gamma)
}

fn import_image(
    imp: &mut Importer<'_>,
    img_obj_id: u64,
    img_arc: &ProtoMsg,
    offset: (f64, f64),
) -> Option<SlideObject> {
    // Keynote 14+ хранит «Видео из интернета» как `TSD.ImageArchive` с расширением 300:
    // f1 = URL, f2 = постер DataRef (дублирует f11), f3 = метаданные (f1 = title, f3 = canonical URL, f4 = author).
    if let Some(wv_ext) = img_arc.msg(300) {
        let poster_id = wv_ext
            .data_ref_id(2)
            .or_else(|| img_arc.data_ref_id(11))
            .or_else(|| img_arc.data_ref_id(15))
            .or_else(|| img_arc.data_ref_id(13));
        if imp.forbid_media_import {
            imp.mark_theme_media(poster_id);
            imp.mark_theme_media(img_arc.data_ref_id(11));
            return None;
        }
        let Some(base) = img_arc.msg(1).map(|d| parse_drawable_base(&d, offset)) else {
            imp.skip("веб-видео без геометрии не перенесено");
            return None;
        };
        let style = img_arc
            .ref_id(3)
            .map(|sid| resolve_media_style(imp.archive, sid))
            .unwrap_or_default();
        let meta = wv_ext.msg(3);
        let url = wv_ext
            .str(1)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                meta.as_ref()
                    .and_then(|m| m.str(3))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or("");
        let title = meta.as_ref().and_then(|m| m.str(1));
        let author = meta.as_ref().and_then(|m| m.str(4));
        return super::media::import_web_video(imp, base, style, url, poster_id, title, author);
    }

    // Keynote 14+ хранит «Галерею изображений» как `TSD.ImageArchive` с расширением `TSA.GalleryInfo` (200).
    if let Some(info) = img_arc.msg(200) {
        if imp.forbid_media_import {
            let archive = imp.archive;
            imp.mark_theme_media(img_arc.data_ref_id(11));
            for item in info.repeated_ref_ids(1).into_iter().filter_map(|id| archive.get(id)) {
                imp.mark_theme_media(item.msg.data_ref_id(3));
                imp.mark_theme_media(item.msg.data_ref_id(6));
            }
            return None;
        }
        return super::gallery::import_gallery(imp, img_arc, &info, offset);
    }

    let base = img_arc.msg(1).map(|d| parse_drawable_base(&d, offset))?;
    let (parsed_adj, prefer_baked_adj) = img_arc
        .msg(14)
        .map(|m| parse_image_adjustments(&m))
        .unwrap_or((None, false));
    // При «Мгновенной альфе» (`instantAlphaPath`, поле 8) прозрачный фон запечён только в
    // `adjustedData` (15), поэтому брать сырой `data` (11) нельзя — вернётся вырезанный фон.
    let prefer_baked = prefer_baked_adj || img_arc.msg(8).is_some();

    // Если есть переносимые `ImageAdjustments` (без `enhance`/`gamma`/`instantAlphaPath`) и доступен
    // необработанный исходник (`data` 11 / `originalData` 13), берём исходник + настройки,
    // чтобы не накладывать фильтры дважды поверх предзапечённого `adjustedData` (15) и
    // сохранить живые ползунки в инспекторе MyKeynote.
    let raw_data_id = img_arc
        .data_ref_id(23)
        .or_else(|| img_arc.data_ref_id(11))
        .or_else(|| img_arc.data_ref_id(13));
    let baked_data_id = img_arc.data_ref_id(15);
    let (data_id, adjustments) = if prefer_baked && baked_data_id.is_some() {
        (baked_data_id.unwrap(), None)
    } else if let (Some(adj), Some(did)) = (&parsed_adj, raw_data_id) {
        (did, Some(adj.clone()))
    } else {
        let did = img_arc
            .data_ref_id(23)
            .or(baked_data_id)
            .or_else(|| img_arc.data_ref_id(11))
            .or_else(|| img_arc.data_ref_id(13))?;
        (did, None)
    };

    let media = imp.media_from_data_id(data_id)?;
    let file_name = imp.archive.data_by_id.get(&data_id).map(|a| {
        if !a.display_name.is_empty() { a.display_name.clone() } else { a.file_name.clone() }
    });

    let style = img_arc
        .ref_id(3)
        .map(|sid| resolve_media_style(imp.archive, sid))
        .unwrap_or_default();

    let mut image = ImageObject::new(media);
    image.stroke = style.stroke;
    image.description = base.description;
    image.file_name = file_name;
    image.adjustments = adjustments;

    let mut frame = base.geom.frame;

    // Если у картинки есть маска (`TSD.MaskArchive`, поле 5):
    // 1) Обрезка (`Crop`) и новая рамка, когда рамка маски уже самой картинки;
    //    в Keynote `MaskArchive.super.parent` указывает на саму картинку, тогда позиция маски
    //    локальна относительно `(frame.x, frame.y)`.
    // 2) Фигурная маска (`mask_shape`) из `MaskArchive.pathSource` (поле 2) — для овала,
    //    скруглённого прямоугольника, звезды, многоугольника и произвольных контуров,
    //    в том числе при нулевой обрезке.
    if let Some(mask_id) = img_arc.ref_id(5) {
        if let Some(mask_obj) = imp.archive.get(mask_id) {
            if mask_obj.msg_type == TSD_MASK {
                let mask_drawable = mask_obj.msg.msg(1);
                let is_local =
                    mask_drawable.as_ref().and_then(|d| d.ref_id(2)) == Some(img_obj_id);
                let mask_offset = if is_local { (frame.x, frame.y) } else { offset };
                if let Some(mgeom) = mask_drawable.as_ref().and_then(|d| d.msg(1)) {
                    let mg = parse_geometry(&mgeom, mask_offset);
                    if frame.width > 0.0
                        && frame.height > 0.0
                        && mg.frame.width > 0.0
                        && mg.frame.height > 0.0
                    {
                        let left = ((mg.frame.x - frame.x) / frame.width).clamp(0.0, 0.99);
                        let top = ((mg.frame.y - frame.y) / frame.height).clamp(0.0, 0.99);
                        let right = (((frame.x + frame.width) - (mg.frame.x + mg.frame.width))
                            / frame.width)
                            .clamp(0.0, 0.99);
                        let bottom = (((frame.y + frame.height) - (mg.frame.y + mg.frame.height))
                            / frame.height)
                            .clamp(0.0, 0.99);
                        if left + right < 0.99
                            && top + bottom < 0.99
                            && (left > 1e-3 || top > 1e-3 || right > 1e-3 || bottom > 1e-3)
                        {
                            image.crop = Some(Crop { left, top, right, bottom });
                            frame.x = mg.frame.x;
                            frame.y = mg.frame.y;
                            frame.width = mg.frame.width;
                            frame.height = mg.frame.height;
                        }
                    }
                }
                if let Some(ps) = mask_obj.msg.msg(2) {
                    let mut mask_frame = frame;
                    let (mask_geom, _, _) =
                        parse_path_source(&ps, LineEnd::None, LineEnd::None, &mut mask_frame, true, false);
                    if !matches!(
                        mask_geom,
                        ShapeGeometry::Rectangle | ShapeGeometry::Line { .. }
                    ) {
                        image.mask_shape = Some(mask_geom);
                    }
                }
            }
        }
    }

    let mut obj = SlideObject::new(frame, ObjectContent::Image(image));
    obj.opacity = style.opacity;
    obj.locked = base.locked;
    obj.lock_aspect = true;
    obj.shadow = style.shadow;
    obj.reflection = style.reflection;
    obj.flip_horizontal = base.geom.flip_h;
    obj.flip_vertical = base.geom.flip_v;
    Some(obj)
}

/// Пересчитать координаты комментариев внутри отражённой или повёрнутой группы
/// в систему координат слайда (совпадает с `displayFrame` редактора и рендера).
fn transform_group_comments(
    comments: &mut [SlideComment],
    children: &[SlideObject],
    group_frame: &Frame,
    flip_h: bool,
    flip_v: bool,
) {
    let gcx = group_frame.x + group_frame.width / 2.0;
    let gcy = group_frame.y + group_frame.height / 2.0;
    let rad = group_frame.rotation.to_radians();
    let (cos, sin) = (rad.cos(), rad.sin());
    for c in comments {
        let obj_size = c
            .object
            .as_ref()
            .and_then(|oid| find_object_size(children, oid));
        let (mut px, mut py) = match obj_size {
            Some((w, h)) => (c.x + w / 2.0, c.y + h / 2.0),
            None => (c.x, c.y),
        };
        if flip_h {
            px = 2.0 * gcx - px;
        }
        if flip_v {
            py = 2.0 * gcy - py;
        }
        let dx = px - gcx;
        let dy = py - gcy;
        let rx = gcx + dx * cos - dy * sin;
        let ry = gcy + dx * sin + dy * cos;
        match obj_size {
            Some((w, h)) => {
                c.x = rx - w / 2.0;
                c.y = ry - h / 2.0;
            }
            None => {
                c.x = rx;
                c.y = ry;
            }
        }
    }
}

fn find_object_size(objects: &[SlideObject], id: &ObjectId) -> Option<(f64, f64)> {
    for o in objects {
        if &o.id == id {
            return Some((o.frame.width, o.frame.height));
        }
        if let ObjectContent::Group(g) = &o.content {
            if let Some(sz) = find_object_size(&g.objects, id) {
                return Some(sz);
            }
        }
    }
    None
}

/// Разобрать `TSD.PathSourceArchive` → `(ShapeGeometry, path_flip_h, path_flip_v)`.
/// При `is_mask = true` очищает нулевые `Line` и висячий `Move` после `Close`
/// (Keynote записывает их в овальные маски после импорта PPTX).
fn parse_path_source(
    ps: &ProtoMsg,
    head_end: LineEnd,
    tail_end: LineEnd,
    frame: &mut Frame,
    is_mask: bool,
    in_freehand: bool,
) -> (ShapeGeometry, bool, bool) {
    let fh = ps.bool(1).unwrap_or(false);
    let fv = ps.bool(2).unwrap_or(false);

    // 1) ScalarPathSourceArchive (поле 4): скруглённый прямоугольник, правильный многоугольник, шеврон.
    if let Some(sc) = ps.msg(4) {
        let stype = sc.u32(1).unwrap_or(0);
        let scalar = sc.f32(2).unwrap_or(10.0) as f64;
        let geom = match stype {
            0 => ShapeGeometry::RoundedRectangle { corner_radius: scalar.max(0.0) },
            1 => ShapeGeometry::Polygon { sides: (scalar.round() as u32).clamp(3, 24) },
            2 => ShapeGeometry::path("M 0 0 L 0.75 0 L 1 0.5 L 0.75 1 L 0 1 L 0.25 0.5 Z"),
            _ => ShapeGeometry::Rectangle,
        };
        return (geom, fh, fv);
    }

    // 2) PointPathSourceArchive (поле 3): стрелки, звезда, плюс.
    if let Some(pt) = ps.msg(3) {
        let ptype = pt.u32(1).unwrap_or(1);
        let p = pt.msg(2).map(|m| (m.f32(1).unwrap_or(0.0) as f64, m.f32(2).unwrap_or(0.0) as f64));
        let geom = match ptype {
            0 => return (ShapeGeometry::Arrow, !fh, fv),
            1 => ShapeGeometry::Arrow,
            10 => ShapeGeometry::DoubleArrow,
            100 => {
                let points = p.map(|(x, _)| (x.round() as u32).clamp(3, 20)).unwrap_or(5);
                let inner_ratio = p.map(|(_, y)| y.clamp(0.1, 0.95)).unwrap_or(0.4);
                ShapeGeometry::Star { points, inner_ratio }
            }
            200 => ShapeGeometry::path("M 0.33 0 L 0.67 0 L 0.67 0.33 L 1 0.33 L 1 0.67 L 0.67 0.67 L 0.67 1 L 0.33 1 L 0.33 0.67 L 0 0.67 L 0 0.33 L 0.33 0.33 Z"),
            _ => ShapeGeometry::Rectangle,
        };
        return (geom, fh, fv);
    }

    // 3) CalloutPathSourceArchive (поле 6): «Облачко с цитатой» (tailAtCenter=true)
    //    или «Прямоугольный комментарий» (tailAtCenter=false).
    if let Some(co) = ps.msg(6) {
        let geom = if co.bool(5) == Some(true) {
            ShapeGeometry::QuoteBubble
        } else {
            ShapeGeometry::Callout
        };
        return (geom, fh, fv);
    }

    // 4) ConnectionLinePathSourceArchive (поле 7) / BezierPathSourceArchive (поле 5).
    let conn_info = ps.msg(7).map(|c| {
        let conn_type = c.u32(2).unwrap_or(0);
        let outset = |field: u32| {
            c.f32(field)
                .filter(|v| v.is_finite())
                .map(|v| (v as f64).clamp(0.0, 500.0))
                .unwrap_or(0.0)
        };
        (conn_type, [outset(3), outset(4)])
    });
    let bezier = ps.msg(5).or_else(|| ps.msg(7).and_then(|c| c.msg(1)));
    if let Some(bz) = bezier {
        let nat = bz.msg(2).map(|s| (s.f32(1).unwrap_or(0.0) as f64, s.f32(2).unwrap_or(0.0) as f64));
        if let Some(path_msg) = bz.msg(3) {
            if let Some(geom) =
                parse_tsp_path(&path_msg, nat, head_end, tail_end, frame, is_mask, conn_info, in_freehand)
            {
                return (geom, fh, fv);
            }
        }
    }

    // 5) EditableBezierPathSourceArchive (поле 8).
    if let Some(eb) = ps.msg(8) {
        let nat = eb.msg(2).map(|s| (s.f32(1).unwrap_or(0.0) as f64, s.f32(2).unwrap_or(0.0) as f64));
        if let Some(geom) = parse_editable_bezier(&eb, nat, head_end, tail_end, frame, is_mask, in_freehand) {
            return (geom, fh, fv);
        }
    }

    (ShapeGeometry::Rectangle, fh, fv)
}

#[derive(Clone, Copy)]
enum PathOp {
    Move(f64, f64),
    Line(f64, f64),
    Quad(f64, f64, f64, f64),
    Curve(f64, f64, f64, f64, f64, f64),
    Close,
}

/// Как делает `TSDBezierPathSource` в Keynote 14.5: растянуть точную (tight) ограничивающую
/// коробку кривой Безье на `naturalSize` `(0..nw, 0..nh)`. Если контрольные точки шире самой
/// кривой (например, кубическая дуга без экстремумов на концах), дуга в Keynote заполняет всю
/// высоту `naturalSize` — повторяем это поведение при импорте штрихов рисунка от руки.
fn fit_ops_tight_bbox_to_natural_size(ops: &mut [PathOp], natural_size: Option<(f64, f64)>) {
    let Some((nw, nh)) = natural_size else { return };
    if nw <= 1e-3 && nh <= 1e-3 {
        return;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut include_x = |v: f64| {
        if v.is_finite() {
            min_x = min_x.min(v);
            max_x = max_x.max(v);
        }
    };
    let mut include_y = |v: f64| {
        if v.is_finite() {
            min_y = min_y.min(v);
            max_y = max_y.max(v);
        }
    };
    let quad_ext = |p0: f64, p1: f64, p2: f64, add: &mut dyn FnMut(f64)| {
        add(p0);
        add(p2);
        let denom = p0 - 2.0 * p1 + p2;
        if denom.abs() > 1e-9 {
            let t = (p0 - p1) / denom;
            if t > 0.0 && t < 1.0 {
                let u = 1.0 - t;
                add(u * u * p0 + 2.0 * u * t * p1 + t * t * p2);
            }
        }
    };
    let cubic_ext = |p0: f64, p1: f64, p2: f64, p3: f64, add: &mut dyn FnMut(f64)| {
        add(p0);
        add(p3);
        let eval = |t: f64| {
            let u = 1.0 - t;
            u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3
        };
        let a = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
        let b = 2.0 * (p0 - 2.0 * p1 + p2);
        let c = p1 - p0;
        if a.abs() < 1e-9 {
            if b.abs() > 1e-9 {
                let t = -c / b;
                if t > 0.0 && t < 1.0 {
                    add(eval(t));
                }
            }
        } else {
            let disc = b * b - 4.0 * a * c;
            if disc >= 0.0 {
                let sd = disc.sqrt();
                for t in [(-b - sd) / (2.0 * a), (-b + sd) / (2.0 * a)] {
                    if t > 0.0 && t < 1.0 {
                        add(eval(t));
                    }
                }
            }
        }
    };

    let mut cur = (0.0, 0.0);
    for &op in ops.iter() {
        match op {
            PathOp::Move(x, y) | PathOp::Line(x, y) => {
                include_x(x);
                include_y(y);
                cur = (x, y);
            }
            PathOp::Quad(cx, cy, x1, y1) => {
                quad_ext(cur.0, cx, x1, &mut include_x);
                quad_ext(cur.1, cy, y1, &mut include_y);
                cur = (x1, y1);
            }
            PathOp::Curve(c1x, c1y, c2x, c2y, x1, y1) => {
                cubic_ext(cur.0, c1x, c2x, x1, &mut include_x);
                cubic_ext(cur.1, c1y, c2y, y1, &mut include_y);
                cur = (x1, y1);
            }
            PathOp::Close => {}
        }
    }
    if !min_x.is_finite() || !min_y.is_finite() {
        return;
    }
    let bw = max_x - min_x;
    let bh = max_y - min_y;
    let map_x = nw > 1e-3 && bw > 1e-3 && (min_x.abs() > 1e-3 || (bw - nw).abs() > 1e-3);
    let map_y = nh > 1e-3 && bh > 1e-3 && (min_y.abs() > 1e-3 || (bh - nh).abs() > 1e-3);
    if !map_x && !map_y {
        return;
    }
    let tx = |x: f64| if map_x { (x - min_x) * (nw / bw) } else { x };
    let ty = |y: f64| if map_y { (y - min_y) * (nh / bh) } else { y };
    for op in ops.iter_mut() {
        match op {
            PathOp::Move(x, y) | PathOp::Line(x, y) => {
                *x = tx(*x);
                *y = ty(*y);
            }
            PathOp::Quad(cx, cy, x1, y1) => {
                *cx = tx(*cx);
                *cy = ty(*cy);
                *x1 = tx(*x1);
                *y1 = ty(*y1);
            }
            PathOp::Curve(c1x, c1y, c2x, c2y, x1, y1) => {
                *c1x = tx(*c1x);
                *c1y = ty(*c1y);
                *c2x = tx(*c2x);
                *c2y = ty(*c2y);
                *x1 = tx(*x1);
                *y1 = ty(*y1);
            }
            PathOp::Close => {}
        }
    }
}

fn parse_tsp_path(
    path_msg: &ProtoMsg,
    natural_size: Option<(f64, f64)>,
    head_end: LineEnd,
    tail_end: LineEnd,
    frame: &mut Frame,
    is_mask: bool,
    conn_info: Option<(u32, [f64; 2])>,
    in_freehand: bool,
) -> Option<ShapeGeometry> {
    let mut ops = Vec::new();
    for el in path_msg.repeated_msg(1).into_iter().take(MAX_PATH_OPS) {
        let ty = el.u32(1)?;
        let pts: Vec<(f64, f64)> = el
            .repeated_msg(2)
            .into_iter()
            .take(4)
            .map(|p| {
                let x = p.f32(1).filter(|v| v.is_finite()).unwrap_or(0.0) as f64;
                let y = p.f32(2).filter(|v| v.is_finite()).unwrap_or(0.0) as f64;
                (x, y)
            })
            .collect();
        match ty {
            1 if !pts.is_empty() => ops.push(PathOp::Move(pts[0].0, pts[0].1)),
            2 if !pts.is_empty() => ops.push(PathOp::Line(pts[0].0, pts[0].1)),
            3 if pts.len() >= 2 => ops.push(PathOp::Quad(pts[0].0, pts[0].1, pts[1].0, pts[1].1)),
            4 if pts.len() >= 3 => ops.push(PathOp::Curve(pts[0].0, pts[0].1, pts[1].0, pts[1].1, pts[2].0, pts[2].1)),
            5 => ops.push(PathOp::Close),
            _ => {}
        }
    }
    if in_freehand {
        fit_ops_tight_bbox_to_natural_size(&mut ops, natural_size);
    }
    classify_or_build_path(&ops, natural_size, head_end, tail_end, frame, is_mask, conn_info)
}

fn parse_editable_bezier(
    eb: &ProtoMsg,
    natural_size: Option<(f64, f64)>,
    head_end: LineEnd,
    tail_end: LineEnd,
    frame: &mut Frame,
    is_mask: bool,
    in_freehand: bool,
) -> Option<ShapeGeometry> {
    let mut ops = Vec::new();
    for sub in eb.repeated_msg(1) {
        if ops.len() >= MAX_PATH_OPS {
            break;
        }
        let closed = sub.bool(2).unwrap_or(false);
        let budget = MAX_PATH_OPS.saturating_sub(ops.len());
        let nodes: Vec<((f64, f64), (f64, f64), (f64, f64))> = sub
            .repeated_msg(1)
            .into_iter()
            .take(budget)
            .map(|n| {
                let pt = |f: u32| {
                    n.msg(f)
                        .map(|p| {
                            let x = p.f32(1).filter(|v| v.is_finite()).unwrap_or(0.0) as f64;
                            let y = p.f32(2).filter(|v| v.is_finite()).unwrap_or(0.0) as f64;
                            (x, y)
                        })
                        .unwrap_or((0.0, 0.0))
                };
                (pt(1), pt(2), pt(3))
            })
            .collect();
        if nodes.is_empty() {
            continue;
        }
        ops.push(PathOp::Move(nodes[0].1 .0, nodes[0].1 .1));
        for i in 1..nodes.len() {
            let (_, prev, prev_out) = nodes[i - 1];
            let (cur_in, cur, _) = nodes[i];
            if dist_sq(prev, prev_out) < 1e-4 && dist_sq(cur, cur_in) < 1e-4 {
                ops.push(PathOp::Line(cur.0, cur.1));
            } else {
                ops.push(PathOp::Curve(prev_out.0, prev_out.1, cur_in.0, cur_in.1, cur.0, cur.1));
            }
        }
        if closed {
            if nodes.len() > 1 {
                let (_, last, last_out) = nodes[nodes.len() - 1];
                let (first_in, first, _) = nodes[0];
                if dist_sq(last, last_out) >= 1e-4 || dist_sq(first, first_in) >= 1e-4 {
                    ops.push(PathOp::Curve(last_out.0, last_out.1, first_in.0, first_in.1, first.0, first.1));
                }
            }
            ops.push(PathOp::Close);
        }
    }
    if in_freehand {
        fit_ops_tight_bbox_to_natural_size(&mut ops, natural_size);
    }
    classify_or_build_path(&ops, natural_size, head_end, tail_end, frame, is_mask, None)
}

fn dist_sq(a: (f64, f64), b: (f64, f64)) -> f64 {
    let dx = a.0 - b.0;
    let dy = a.1 - b.1;
    dx * dx + dy * dy
}

fn classify_or_build_path(
    raw_ops: &[PathOp],
    natural_size: Option<(f64, f64)>,
    head_end: LineEnd,
    tail_end: LineEnd,
    frame: &mut Frame,
    is_mask: bool,
    conn_info: Option<(u32, [f64; 2])>,
) -> Option<ShapeGeometry> {
    if raw_ops.is_empty() {
        return None;
    }

    // Только для масок (`TSD.MaskArchive`): убираем нулевые `Line` (Keynote пишет их между
    // кубическими дугами овала из PPTX) и висячий одиночный `Move` в конце после `Close`.
    // Обычные фигуры старых `.key` разбираются без изменения контура.
    let mut clean: Vec<PathOp> = Vec::new();
    let ops: &[PathOp] = if is_mask {
        clean.reserve(raw_ops.len());
        let mut cur: Option<(f64, f64)> = None;
        for &op in raw_ops {
            match op {
                PathOp::Move(x, y) => {
                    cur = Some((x, y));
                    clean.push(op);
                }
                PathOp::Line(x, y) => {
                    if cur.is_some_and(|p| dist_sq(p, (x, y)) < 1e-6) {
                        continue;
                    }
                    cur = Some((x, y));
                    clean.push(op);
                }
                PathOp::Quad(_, _, x2, y2) => {
                    cur = Some((x2, y2));
                    clean.push(op);
                }
                PathOp::Curve(_, _, _, _, x3, y3) => {
                    cur = Some((x3, y3));
                    clean.push(op);
                }
                PathOp::Close => {
                    cur = None;
                    clean.push(op);
                }
            }
        }
        while clean.len() >= 2
            && matches!(clean.last(), Some(PathOp::Move(..)))
            && matches!(clean[clean.len() - 2], PathOp::Close)
        {
            clean.pop();
        }
        clean.as_slice()
    } else {
        raw_ops
    };
    if ops.is_empty() {
        return None;
    }

    let apply_connector = |geom: &mut ShapeGeometry| {
        if let (Some((_, offs)), ShapeGeometry::Line { connector, offsets, .. }) =
            (conn_info, geom)
        {
            *connector = true;
            *offsets = offs;
        }
    };

    // 1) Простая прямая линия из 2 точек: Move(a), Line(b).
    if let [PathOp::Move(x0, y0), PathOp::Line(x1, y1)] = ops {
        let (sx, sy) = match natural_size {
            Some((nw, nh)) if nw > 1e-3 && nh > 1e-3 => (frame.width / nw, frame.height / nh),
            _ => (1.0, 1.0),
        };
        let (ax, ay) = (x0 * sx, y0 * sy);
        let (bx, by) = (x1 * sx, y1 * sy);
        if set_line_frame((ax, ay), (bx, by), frame) {
            let mut geom = ShapeGeometry::line(head_end, tail_end, None);
            apply_connector(&mut geom);
            return Some(geom);
        }
    }

    // 1б) Симметричная кривая линия: Move(a) + Quad(c, b) или эквивалентная квадратичная Curve.
    if !is_mask {
        if let Some(mut geom) = try_curved_line(ops, natural_size, head_end, tail_end, frame) {
            apply_connector(&mut geom);
            return Some(geom);
        }
    }

    // 1в) Угловая соединительная линия (`ConnectionLinePathSourceArchive` type=1):
    // ортогональная ломаная из ≥ 3 вершин → `ShapeGeometry::Line { elbow: Some(..), connector: true }`.
    if !is_mask {
        if let Some((1, offsets)) = conn_info {
            if let Some(geom) =
                try_orthogonal_elbow(ops, natural_size, head_end, tail_end, offsets)
            {
                return Some(geom);
            }
        }
    }

    // Собираем ограничивающую коробку для нормализации 0..1.
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut add = |x: f64, y: f64| {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    };
    for &op in ops {
        match op {
            PathOp::Move(x, y) | PathOp::Line(x, y) => add(x, y),
            PathOp::Quad(x1, y1, x2, y2) => {
                add(x1, y1);
                add(x2, y2);
            }
            PathOp::Curve(x1, y1, x2, y2, x3, y3) => {
                add(x1, y1);
                add(x2, y2);
                add(x3, y3);
            }
            PathOp::Close => {}
        }
    }
    let (ox, oy, bw, bh) = match natural_size {
        Some((nw, nh)) if nw > 1e-3 && nh > 1e-3 => (0.0, 0.0, nw, nh),
        _ => (min_x, min_y, (max_x - min_x).max(1e-3), (max_y - min_y).max(1e-3)),
    };
    let nx = |x: f64| (x - ox) / bw;
    let ny = |y: f64| (y - oy) / bh;

    // 2) Узнаём стандартный овал Keynote: Move + 4 кубические дуги + Close.
    if ops.len() == 6
        && matches!(ops[0], PathOp::Move(_, _))
        && ops[1..5].iter().all(|o| matches!(o, PathOp::Curve(..)))
        && matches!(ops[5], PathOp::Close)
    {
        return Some(ShapeGeometry::Ellipse);
    }

    // 3) Узнаём стандартный прямоугольник (4 угла).
    let closed = ops.iter().any(|o| matches!(o, PathOp::Close));
    if closed && ops.iter().all(|o| matches!(o, PathOp::Move(..) | PathOp::Line(..) | PathOp::Close)) {
        let mut verts: Vec<(f64, f64)> = ops
            .iter()
            .filter_map(|&o| match o {
                PathOp::Move(x, y) | PathOp::Line(x, y) => Some((nx(x), ny(y))),
                _ => None,
            })
            .collect();
        if verts.len() >= 2 && dist_sq(*verts.first().unwrap(), *verts.last().unwrap()) < 1e-4 {
            verts.pop();
        }
        if verts.len() == 4 {
            let is_axis_rect = verts.iter().all(|&(x, y)| {
                (x.abs() < 0.02 || (x - 1.0).abs() < 0.02) && (y.abs() < 0.02 || (y - 1.0).abs() < 0.02)
            });
            if is_axis_rect {
                return Some(ShapeGeometry::Rectangle);
            }
            let is_diamond = verts.iter().all(|&(x, y)| {
                ((x - 0.5).abs() < 0.03 && (y.abs() < 0.03 || (y - 1.0).abs() < 0.03))
                    || ((y - 0.5).abs() < 0.03 && (x.abs() < 0.03 || (x - 1.0).abs() < 0.03))
            });
            if is_diamond {
                return Some(ShapeGeometry::Diamond);
            }
        }
        if verts.len() == 3 {
            let has_top_mid = verts.iter().any(|&(x, y)| (x - 0.5).abs() < 0.03 && y.abs() < 0.03);
            let has_bl = verts.iter().any(|&(x, y)| x.abs() < 0.03 && (y - 1.0).abs() < 0.03);
            let has_br = verts.iter().any(|&(x, y)| (x - 1.0).abs() < 0.03 && (y - 1.0).abs() < 0.03);
            if has_top_mid && has_bl && has_br {
                return Some(ShapeGeometry::Triangle);
            }
            let has_tl = verts.iter().any(|&(x, y)| x.abs() < 0.03 && y.abs() < 0.03);
            if has_tl && has_bl && has_br {
                return Some(ShapeGeometry::RightTriangle);
            }
        }
    }

    // 4) Произвольный векторный контур в координатах 0..1.
    let mut d = String::new();
    let fmt = |v: f64| {
        let r = (v * 10000.0).round() / 10000.0;
        format!("{r}")
    };
    for &op in ops {
        if !d.is_empty() {
            d.push(' ');
        }
        match op {
            PathOp::Move(x, y) => d.push_str(&format!("M {} {}", fmt(nx(x)), fmt(ny(y)))),
            PathOp::Line(x, y) => d.push_str(&format!("L {} {}", fmt(nx(x)), fmt(ny(y)))),
            PathOp::Quad(x1, y1, x2, y2) => d.push_str(&format!(
                "Q {} {} {} {}",
                fmt(nx(x1)),
                fmt(ny(y1)),
                fmt(nx(x2)),
                fmt(ny(y2))
            )),
            PathOp::Curve(x1, y1, x2, y2, x3, y3) => d.push_str(&format!(
                "C {} {} {} {} {} {}",
                fmt(nx(x1)),
                fmt(ny(y1)),
                fmt(nx(x2)),
                fmt(ny(y2)),
                fmt(nx(x3)),
                fmt(ny(y3))
            )),
            PathOp::Close => d.push('Z'),
        }
    }
    let mut geom = ShapeGeometry::path(d);
    if !closed && (head_end != LineEnd::None || tail_end != LineEnd::None) {
        geom.set_line_ends(head_end, tail_end);
    }
    Some(geom)
}

/// Перевести концы линии `(ax, ay) → (bx, by)` в локальных координатах рамки в
/// повёрнутую рамку высотой 0, как у `ShapeGeometry::Line`.
fn set_line_frame(a: (f64, f64), b: (f64, f64), frame: &mut Frame) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    if len <= 1e-3 {
        return false;
    }
    let mid_local_x = (a.0 + b.0) / 2.0 - frame.width / 2.0;
    let mid_local_y = (a.1 + b.1) / 2.0 - frame.height / 2.0;
    let rad = frame.rotation.to_radians();
    let (cos, sin) = (rad.cos(), rad.sin());
    let cx = frame.x + frame.width / 2.0 + mid_local_x * cos - mid_local_y * sin;
    let cy = frame.y + frame.height / 2.0 + mid_local_x * sin + mid_local_y * cos;
    let line_angle = (frame.rotation + dy.atan2(dx).to_degrees()).rem_euclid(360.0);
    frame.x = cx - len / 2.0;
    frame.y = cy;
    frame.width = len;
    frame.height = 0.0;
    frame.rotation = line_angle;
    true
}

/// Распознать симметричную квадратичную дугу (`Move + Quad` или кубическую запись
/// квадратичной дуги Keynote `Move + Curve`) как `ShapeGeometry::Line { bend }`.
fn try_curved_line(
    ops: &[PathOp],
    natural_size: Option<(f64, f64)>,
    head_end: LineEnd,
    tail_end: LineEnd,
    frame: &mut Frame,
) -> Option<ShapeGeometry> {
    let (sx, sy) = match natural_size {
        Some((nw, nh)) if nw > 1e-3 && nh > 1e-3 => (frame.width / nw, frame.height / nh),
        _ => (1.0, 1.0),
    };
    let (a, b, q) = match ops {
        [PathOp::Move(x0, y0), PathOp::Quad(cx, cy, x1, y1)] => {
            ((x0 * sx, y0 * sy), (x1 * sx, y1 * sy), (cx * sx, cy * sy))
        }
        [PathOp::Move(x0, y0), PathOp::Curve(c1x, c1y, c2x, c2y, x1, y1)] => {
            let a = (x0 * sx, y0 * sy);
            let b = (x1 * sx, y1 * sy);
            let c1 = (c1x * sx, c1y * sy);
            let c2 = (c2x * sx, c2y * sy);
            let len = (b.0 - a.0).hypot(b.1 - a.1);
            if len <= 1e-3 {
                return None;
            }
            // Обратное преобразование кубической кривой Безье, полученной из квадратичной (P0, Q, P2):
            // C1 = P0 + 2/3*(Q - P0), C2 = P2 + 2/3*(Q - P2).
            let q1 = (a.0 + 1.5 * (c1.0 - a.0), a.1 + 1.5 * (c1.1 - a.1));
            let q2 = (b.0 + 1.5 * (c2.0 - b.0), b.1 + 1.5 * (c2.1 - b.1));
            if (q1.0 - q2.0).hypot(q1.1 - q2.1) > (0.05 * len).max(1.0) {
                return None;
            }
            (a, b, ((q1.0 + q2.0) / 2.0, (q1.1 + q2.1) / 2.0))
        }
        _ => return None,
    };

    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    if len <= 1e-3 {
        return None;
    }
    let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let (ux, uy) = (dx / len, dy / len);
    // Нормаль «вверх рамки» (как у `QuadTo(w/2, h/2 - 2*bend, w, h/2)` в `mk-render`).
    let (nx, ny) = (dy / len, -dx / len);
    let (qx, qy) = (q.0 - mid.0, q.1 - mid.1);
    // Контрольная точка должна лежать на серединном перпендикуляре к отрезку AB.
    if (qx * ux + qy * uy).abs() > (0.05 * len).max(1.0) {
        return None;
    }
    let bend = (qx * nx + qy * ny) / 2.0;
    if !set_line_frame(a, b, frame) {
        return None;
    }
    Some(ShapeGeometry::line(
        head_end,
        tail_end,
        (bend.abs() > 0.5).then_some(bend),
    ))
}

/// Распознать ортогональную ломаную из `ConnectionLinePathSourceArchive` (`type = 1`)
/// как нативную угловую соединительную линию `ShapeGeometry::Line { elbow: Some(..), connector: true }`.
fn try_orthogonal_elbow(
    ops: &[PathOp],
    natural_size: Option<(f64, f64)>,
    head_end: LineEnd,
    tail_end: LineEnd,
    offsets: [f64; 2],
) -> Option<ShapeGeometry> {
    if ops.len() < 3 || !ops.iter().all(|o| matches!(o, PathOp::Move(..) | PathOp::Line(..))) {
        return None;
    }
    let mut pts: Vec<(f64, f64)> = Vec::with_capacity(ops.len());
    for &op in ops {
        let p = match op {
            PathOp::Move(x, y) | PathOp::Line(x, y) => (x, y),
            _ => return None,
        };
        if pts.last().is_some_and(|&prev| dist_sq(prev, p) < 1e-6) {
            continue;
        }
        pts.push(p);
    }
    if pts.len() < 3 {
        return None;
    }

    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for &(x, y) in &pts {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    let (ox, oy, bw, bh) = match natural_size {
        Some((nw, nh)) if nw > 1e-3 && nh > 1e-3 => (0.0, 0.0, nw, nh),
        _ => (min_x, min_y, (max_x - min_x).max(1e-3), (max_y - min_y).max(1e-3)),
    };
    let tol = (bw.max(bh) * 0.02).max(0.5);
    for w in pts.windows(2) {
        let dx = (w[1].0 - w[0].0).abs();
        let dy = (w[1].1 - w[0].1).abs();
        if dx > tol && dy > tol {
            return None;
        }
    }

    let norm: Vec<(f64, f64)> = pts
        .iter()
        .map(|&(x, y)| ((x - ox) / bw, (y - oy) / bh))
        .collect();
    let first = norm[0];
    let last = norm[norm.len() - 1];
    let start_right = first.0 > last.0;
    let start_bottom = first.1 > last.1;
    let vertical = (norm[1].0 - first.0).abs() <= (norm[1].1 - first.1).abs();

    // Чистый 4-точечный Z-изгиб от угла к противоположному углу с внутренним коленом —
    // оставляем `route` пустым, чтобы редактор вёл среднюю ручку по `middle`.
    // Для 3-точечного L-изгиба (как новая угловая Keynote) или обхода из 5+ вершин
    // сохраняем явные вершины в `route`, чтобы не возникало нулевых конечных сегментов.
    let sx = if start_right { 1.0 } else { 0.0 };
    let ex = 1.0 - sx;
    let sy = if start_bottom { 1.0 } else { 0.0 };
    let ey = 1.0 - sy;

    let clean_z_middle = if norm.len() == 4
        && (first.0 - sx).abs() < 0.02
        && (first.1 - sy).abs() < 0.02
        && (last.0 - ex).abs() < 0.02
        && (last.1 - ey).abs() < 0.02
    {
        if vertical
            && (norm[1].0 - sx).abs() < 0.02
            && (norm[2].0 - ex).abs() < 0.02
            && (norm[1].1 - norm[2].1).abs() < 0.02
        {
            let m = (norm[1].1 - sy) / (ey - sy);
            (m.is_finite() && (0.02..=0.98).contains(&m)).then_some(m)
        } else if !vertical
            && (norm[1].1 - sy).abs() < 0.02
            && (norm[2].1 - ey).abs() < 0.02
            && (norm[1].0 - norm[2].0).abs() < 0.02
        {
            let m = (norm[1].0 - sx) / (ex - sx);
            (m.is_finite() && (0.02..=0.98).contains(&m)).then_some(m)
        } else {
            None
        }
    } else {
        None
    };

    let elbow = match clean_z_middle {
        Some(middle) => Elbow::new(start_right, start_bottom, vertical, middle),
        None => Elbow {
            start_right,
            start_bottom,
            vertical,
            middle: if norm.len() == 3 { 1.0 } else { 0.5 },
            via: None,
            route: norm,
        },
    };

    let mut geom = ShapeGeometry::line(head_end, tail_end, None).with_elbow(Some(elbow));
    if let ShapeGeometry::Line { connector, offsets: geom_offsets, .. } = &mut geom {
        *connector = true;
        *geom_offsets = offsets;
    }
    Some(geom)
}
