//! Операции «Расстановки»: выравнивание, распределение, группы, а также поля
//! `lockAspect`, `flipH`, `flipV`, `reflection` и `preset` операции `update`.
use serde_json::Value;

use mk_core::{AlignEdge, Command, DistributeAxis};
use mk_model::*;

use super::{EditCtx, Ref};
use crate::output::{AResult, AgentError};
use crate::values::Fields;

/// Тень по умолчанию, как у стилей темы.

impl EditCtx<'_> {
    /// `shadow: {kind?, color?, opacity?, angle?, distance?, blur?, perspective?, curve?, x?, y?}` поверх тени объекта.
    /// Новый вид начинается с чисел Keynote для этого вида.
    fn parse_shadow(&self, v: &Value, current: Option<&Shadow>) -> AResult<Shadow> {
        let sf = Fields::of(v, "shadow")?;
        sf.allow(&["kind", "color", "opacity", "angle", "distance", "blur", "perspective", "curve", "x", "y"])?;
        let kind_name = |k: Option<&ShadowKind>| match k {
            None => "drop",
            Some(ShadowKind::Contact { .. }) => "contact",
            Some(ShadowKind::Curved { .. }) => "curved",
        };
        let mut s = match (sf.str("kind")?, current) {
            (Some(k), cur) if cur.is_none_or(|c| kind_name(c.kind.as_ref()) != k) => Shadow::keynote(match k {
                "drop" => None,
                "contact" => Some(ShadowKind::Contact { perspective: 10.0 }),
                "curved" => Some(ShadowKind::Curved { curve: -0.12 }),
                other => return Err(AgentError::new(format!("unknown shadow kind '{other}': drop, contact or curved"))),
            }),
            (_, Some(cur)) => cur.clone(),
            (_, None) => Shadow::keynote(None),
        };
        if let Some(c) = sf.get("color") {
            s.color = crate::values::parse_color(c, &self.theme())?;
        }
        if let Some(a) = sf.num_in("opacity", 0.0, 1.0)? {
            s.color.a = (a * 255.0).round() as u8;
        }
        if let Some(x) = sf.num_in("x", -1000.0, 1000.0)? {
            s.offset_x = x;
        }
        if let Some(y) = sf.num_in("y", -1000.0, 1000.0)? {
            s.offset_y = y;
        }
        let angle = sf.num("angle")?;
        let distance = sf.num_in("distance", 0.0, 1000.0)?;
        if angle.is_some() || distance.is_some() {
            let (a, d) = (angle.unwrap_or(s.angle()), distance.unwrap_or(s.distance()));
            s.set_polar(a, d);
        }
        if let Some(b) = sf.num_in("blur", 0.0, 1000.0)? {
            s.blur = b;
        }
        match &mut s.kind {
            Some(ShadowKind::Contact { perspective }) => {
                if let Some(p) = sf.num_in("perspective", 0.0, 90.0)? {
                    *perspective = p;
                }
            }
            Some(ShadowKind::Curved { curve }) => {
                if let Some(c) = sf.num_in("curve", -1.0, 1.0)? {
                    *curve = c;
                }
            }
            None => {}
        }
        if sf.has("perspective") && !matches!(s.kind, Some(ShadowKind::Contact { .. })) {
            return Err(AgentError::new("'perspective' is for kind contact"));
        }
        if sf.has("curve") && !matches!(s.kind, Some(ShadowKind::Curved { .. })) {
            return Err(AgentError::new("'curve' is for kind curved"));
        }
        Ok(s)
    }

    /// Объекты одного слайда из `objects` (или одного `object`).
    fn objects_of_one_slide(&self, f: &Fields) -> AResult<(SlideId, Vec<ObjectId>)> {
        let list: Vec<&Value> = match (f.get("objects"), f.get("object")) {
            (Some(Value::Array(a)), _) => a.iter().collect(),
            (Some(v), _) | (None, Some(v)) => vec![v],
            (None, None) => return Err(AgentError::new("'objects' is required: ids of objects on one slide")),
        };
        let mut slide: Option<SlideId> = None;
        let mut ids = Vec::new();
        for v in list {
            let (s, o) = self.object(v, f.get("slide"))?;
            if slide.as_ref().is_some_and(|prev| *prev != s) {
                return Err(AgentError::new("all objects must be on the same slide"));
            }
            slide = Some(s);
            ids.push(o.id);
        }
        Ok((slide.ok_or_else(|| AgentError::new("'objects' is empty"))?, ids))
    }

    pub(super) fn align(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "objects", "slide", "edge"])?;
        let (slide, objects) = self.objects_of_one_slide(f)?;
        let edge = match f.req_str("edge")? {
            "left" => AlignEdge::Left,
            "center" => AlignEdge::Center,
            "right" => AlignEdge::Right,
            "top" => AlignEdge::Top,
            "middle" => AlignEdge::Middle,
            "bottom" => AlignEdge::Bottom,
            o => return Err(AgentError::new(format!("bad edge '{o}': left, center, right, top, middle or bottom"))),
        };
        self.push(Command::AlignObjects { slide, objects, edge }).map(drop)
    }

    pub(super) fn distribute(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "objects", "slide", "axis"])?;
        let (slide, objects) = self.objects_of_one_slide(f)?;
        let axis = match f.req_str("axis")? {
            "horizontal" => DistributeAxis::Horizontal,
            "vertical" => DistributeAxis::Vertical,
            o => return Err(AgentError::new(format!("bad axis '{o}': horizontal or vertical"))),
        };
        self.push(Command::DistributeObjects { slide, objects, axis }).map(drop)
    }

    pub(super) fn group(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "objects", "slide", "ref"])?;
        let (slide, objects) = self.objects_of_one_slide(f)?;
        // Id выбираем сами: пробный прогон и настоящий должны дать одну и ту же группу.
        let id = ObjectId::random();
        self.push(Command::GroupObjects { slide: slide.clone(), objects, id: Some(id.clone()) })?;
        self.remember(f, Ref::Object(slide, id))
    }

    pub(super) fn ungroup(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "objects", "slide"])?;
        let (slide, groups) = self.objects_of_one_slide(f)?;
        let result = self.push(Command::UngroupObjects { slide, groups })?;
        self.created.extend(result.created_objects.iter().map(|o| o.0.clone()));
        Ok(())
    }

    /// «Формат › Фигуры и линии › Объединить / Пересечение / Вычесть / Исключить»,
    /// как Keynote: нижняя фигура (по слою) получает общий контур и сохраняет
    /// стиль, текст и id; остальные удаляются. «Вычесть» — нижняя минус верхние.
    pub(super) fn combine_shapes(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "objects", "slide", "combine"])?;
        let op = match f.req_str("combine")? {
            "unite" => mk_render::ShapeCombine::Unite,
            "intersect" => mk_render::ShapeCombine::Intersect,
            "subtract" => mk_render::ShapeCombine::Subtract,
            "exclude" => mk_render::ShapeCombine::Exclude,
            o => return Err(AgentError::new(format!("bad combine '{o}': unite, intersect, subtract (bottom minus the others) or exclude"))),
        };
        let (slide, ids) = self.objects_of_one_slide(f)?;
        let surface = self.surface(&slide).ok_or_else(|| AgentError::new(format!("no slide {slide}")))?;
        // Снизу вверх, как лежат на слайде.
        let objects: Vec<SlideObject> = surface.objects.iter().filter(|o| ids.contains(&o.id)).cloned().collect();
        if objects.len() < 2 {
            return Err(AgentError::new("combineShapes needs two or more objects of the slide itself (not inside a group)"));
        }
        if let Some(o) = objects.iter().find(|o| o.locked) {
            return Err(AgentError::new(format!("'{}' is locked; unlock it first (update locked:false)", o.id)));
        }
        if let Some(o) = objects.iter().find(|o| o.text_content().is_some_and(|t| !t.body.is_empty()) && matches!(o.content, ObjectContent::Shape(_))) {
            return Err(AgentError::new(format!("'{}' has text inside; like Keynote, shapes with text do not combine (clear the text first)", o.id)));
        }
        if let Some(o) = objects.iter().find(|o| !mk_render::shape_combinable(o)) {
            return Err(AgentError::new(format!("'{}' is not a closed shape: only shapes combine, not lines, open paths or {}", o.id, super::kind_name(&o.content))));
        }
        let combined = mk_render::combine_shapes(&objects, op).map_err(|e| {
            AgentError::new(match e {
                mk_render::CombineFailure::Empty if op == mk_render::ShapeCombine::Intersect => "nothing is left: the shapes do not overlap",
                mk_render::CombineFailure::Empty => "nothing is left of the shapes",
                mk_render::CombineFailure::NotShapes => "combineShapes needs two or more closed shapes",
                mk_render::CombineFailure::Failed => "could not compute the combined outline (shapes touch in a degenerate way); move them slightly and retry",
                mk_render::CombineFailure::TooManyParts => "too many outlines",
            })
        })?;
        let mut bottom = objects[0].clone();
        if let ObjectContent::Shape(s) = &mut bottom.content {
            s.geometry = ShapeGeometry::Path { d: combined.d, start_head: None, end_head: None, from_rounded_rectangle: false };
        }
        bottom.frame = combined.frame;
        bottom.flip_horizontal = false;
        bottom.flip_vertical = false;
        let others = objects[1..].iter().map(|o| o.id.clone()).collect();
        self.push(Command::UpdateObjects { slide: slide.clone(), objects: vec![bottom] })?;
        self.push(Command::DeleteObjects { slide, objects: others }).map(drop)
    }

    /// «Разъединить»: части фигуры — отдельными фигурами с её стилем; первая сохраняет id и место,
    /// остальные встают сразу над ней.
    pub(super) fn break_apart(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "object", "slide"])?;
        let (slide, ids) = self.objects_of_one_slide(f)?;
        let surface = self.surface(&slide).ok_or_else(|| AgentError::new(format!("no slide {slide}")))?;
        let Some(index) = surface.objects.iter().position(|o| o.id == ids[0]) else {
            return Err(AgentError::new("breakApart needs an object of the slide itself (not inside a group)"));
        };
        let object = surface.objects[index].clone();
        if object.locked {
            return Err(AgentError::new(format!("'{}' is locked; unlock it first (update locked:false)", object.id)));
        }
        let parts = mk_render::break_apart(&object).map_err(|e| {
            AgentError::new(match e {
                mk_render::CombineFailure::Failed => "could not split the outline",
                mk_render::CombineFailure::TooManyParts => "too many outline points: breakApart splits shapes of up to 10000 points in all",
                _ => "breakApart needs one closed shape made of two or more separate parts",
            })
        })?;
        let part = |p: &mk_render::CombinedShape, id: ObjectId| {
            let mut o = object.clone();
            o.id = id;
            o.frame = p.frame;
            o.flip_horizontal = false;
            o.flip_vertical = false;
            // Как Keynote 14 (k16): заголовок и подпись частям не достаются, имя — только первой.
            o.title = None;
            o.caption = None;
            if o.id != object.id {
                o.name = None;
            }
            if let ObjectContent::Shape(s) = &mut o.content {
                s.geometry = ShapeGeometry::Path { d: p.d.clone(), start_head: None, end_head: None, from_rounded_rectangle: false };
            }
            o
        };
        let first = part(&parts[0], object.id.clone());
        let others = parts[1..].iter().map(|p| part(p, ObjectId::random())).collect();
        // Одним пакетом: часть-первая и остальные части появляются вместе или никак.
        let commands = vec![
            super::on_surface(Command::UpdateObjects { slide: slide.clone(), objects: vec![first] }),
            super::on_surface(Command::InsertObjects { slide, objects: others, index: Some(index as u32 + 1) }),
        ];
        self.push(Command::Batch { label: "разъединение".into(), commands }).map(drop)
    }

    /// Объекты операции по одному: каждый проверяется и меняется `change`, все — одной командой.
    fn update_each(&mut self, f: &Fields, change: impl Fn(&SlideObject) -> AResult<SlideObject>) -> AResult<()> {
        f.allow(&["op", "object", "objects", "slide"])?;
        let list: Vec<Value> = match (f.get("objects"), f.get("object")) {
            (Some(Value::Array(a)), _) => a.clone(),
            (Some(v), _) | (None, Some(v)) => vec![v.clone()],
            (None, None) => return Err(AgentError::new("'objects' is required: ids of objects on one slide")),
        };
        let mut slide: Option<SlideId> = None;
        let mut objects = Vec::new();
        for v in &list {
            let (s, o) = self.object(v, f.get("slide"))?;
            if slide.as_ref().is_some_and(|prev| *prev != s) {
                return Err(AgentError::new("all objects must be on the same slide"));
            }
            if o.locked {
                return Err(AgentError::new(format!("'{}' is locked; unlock it first (update locked:false)", o.id)));
            }
            slide = Some(s);
            objects.push(change(&o)?);
        }
        let slide = slide.ok_or_else(|| AgentError::new("'objects' is empty"))?;
        self.push(Command::UpdateObjects { slide, objects }).map(drop)
    }

    /// «Сбросить манипуляторы текста и объекта» (Keynote 14, k12): фигура с ручками
    /// становится контуром того же вида в той же рамке; стиль и текст — как были.
    pub(super) fn reset_handles(&mut self, f: &Fields) -> AResult<()> {
        self.update_each(f, |o| {
            let mut o = o.clone();
            let ObjectContent::Shape(s) = &mut o.content else {
                return Err(AgentError::new(format!("'{}' is not a shape: resetHandles works on shapes", o.id)));
            };
            let d = mk_render::handles_reset_d(&s.geometry, o.frame.width, o.frame.height)
                .ok_or_else(|| AgentError::new(format!("'{}' has no handles to reset (lines and outlines have none)", o.id)))?;
            let from_rounded_rectangle = matches!(s.geometry, ShapeGeometry::RoundedRectangle { .. });
            s.geometry = ShapeGeometry::Path { d, start_head: None, end_head: None, from_rounded_rectangle };
            Ok(o)
        })
    }

    /// «Переключить тип линии» (Keynote 14, k11): у соединительной линии угловая
    /// становится прямой, прямая и кривая — угловой через свою середину.
    pub(super) fn toggle_line_type(&mut self, f: &Fields) -> AResult<()> {
        self.update_each(f, |o| {
            let mut o = o.clone();
            let ObjectContent::Shape(s) = &mut o.content else {
                return Err(AgentError::new(format!("'{}' is not a connection line", o.id)));
            };
            if s.connection.is_none() {
                return Err(AgentError::new(format!("'{}' is not a connection line: toggleLineType works on lines made with connect, as in Keynote", o.id)));
            }
            let ShapeGeometry::Line { bend, elbow, .. } = &mut s.geometry else {
                return Err(AgentError::new(format!("'{}' is not a connection line", o.id)));
            };
            if elbow.is_some() {
                *elbow = None;
                *bend = None;
            } else {
                let fr = &o.frame;
                let a = fr.rotation.to_radians();
                let b = bend.take().unwrap_or(0.0);
                // Середина дуги — на `bend` пунктов от центра рамки вверх по её оси.
                let via = (fr.x + fr.width / 2.0 + b * a.sin(), fr.y + fr.height / 2.0 - b * a.cos());
                *elbow = Some(Elbow::new(false, false, false, 0.5).with_via(Some(via)));
            }
            Ok(o)
        })
    }

    /// Поля расстановки операции `update`. Стиль из сетки применяется первым:
    /// явные `fill`, `stroke` и другие поля идут поверх него.
    pub(super) fn update_arrange_fields(&self, f: &Fields, o: &mut SlideObject) -> AResult<()> {
        if let Some(n) = f.uint("preset")? {
            let theme = self.theme();
            if let ObjectContent::Table(t) = &mut o.content {
                let grid = &theme.table_styles;
                let style = n.checked_sub(1).and_then(|i| grid.get(i as usize)).ok_or_else(|| AgentError::new(format!("'preset' must be 1..{} (the theme's table styles)", grid.len())))?;
                t.apply_style(style);
            } else if matches!(o.content, ObjectContent::LiveVideo(_)) && theme.keynote_image_styles.is_none() {
                let mut styles = mk_model::builtin_live_video_styles();
                let ours = styles.len();
                let own = theme.image_styles.len();
                styles.extend(theme.image_styles.iter().cloned());
                let style = n.checked_sub(1).and_then(|i| styles.get(i as usize)).ok_or_else(|| AgentError::new(format!("'preset' must be 1..{} ({ours} theme styles, then {own} of the document's own)", styles.len())))?;
                o.apply_image_style(style);
            } else {
                let grid = mk_model::ObjectStyleGrid::of(o).ok_or_else(|| AgentError::new(format!("'preset' applies to shapes, text boxes, images, videos, lines and tables, not {}", super::kind_name(&o.content))))?;
                let (ours, own) = (theme.theme_styles(grid).len(), theme.own_styles(grid).len());
                let styles = theme.style_grid(grid);
                let style = n.checked_sub(1).and_then(|i| styles.get(i as usize)).ok_or_else(|| AgentError::new(format!("'preset' must be 1..{} ({ours} theme styles, then {own} of the document's own)", styles.len())))?;
                o.apply_grid_style(style);
            }
        }
        if let Some(v) = f.bool("lockAspect")? {
            o.lock_aspect = v;
        }
        if let Some(v) = f.bool("flipH")? {
            o.flip_horizontal = v;
        }
        if let Some(v) = f.bool("flipV")? {
            o.flip_vertical = v;
        }
        if f.has("shadow") {
            o.shadow = match f.get("shadow") {
                None | Some(Value::Bool(false)) => None,
                Some(Value::String(s)) if s == "none" => None,
                Some(Value::Bool(true)) => Some(Shadow::keynote(None)),
                Some(v) => Some(self.parse_shadow(v, o.shadow.as_ref())?),
            };
        }
        if f.has("reflection") {
            o.reflection = match f.get("reflection") {
                None => None,
                Some(Value::String(s)) if s == "none" => None,
                Some(Value::Bool(false)) => None,
                Some(Value::Bool(true)) => Some(Reflection { opacity: 0.5 }),
                Some(Value::Number(n)) => Some(Reflection { opacity: n.as_f64().unwrap_or(0.5).clamp(0.0, 1.0) }),
                Some(_) => return Err(AgentError::new("'reflection' must be an opacity 0..1 or \"none\"")),
            };
        }
        Ok(())
    }
}
