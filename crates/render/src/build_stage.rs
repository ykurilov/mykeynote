//! Стадия анимаций слайда — картинка слайда после N щелчков показа, для PDF
//! «Включать каждую стадию анимаций». Что скрыто, приглушено и куда сдвинуто,
//! считает расписание показа в окне (`app/src/show/schedule.ts`); здесь это
//! только накладывается на готовую сцену слайда.
use std::collections::{HashMap, HashSet};

use mk_model::ObjectId;
use serde::Deserialize;
use ts_rs::TS;

use crate::scene::{GroupNode, Node, Scene, Transform};

/// Насколько видны приглушённые пункты («По выделенному пункту»), как в показе.
pub const DIMMED_OPACITY: f32 = 0.35;

/// Состояние слайда после очередного щелчка. Ключи целей — как в показе:
/// `объект`, `объект#абзац`, `объект@строка,столбец`, `объект$часть` диаграммы.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct BuildStage {
    pub hidden: Vec<String>,
    pub dimmed: Vec<String>,
    pub poses: Vec<StagePose>,
}

/// Итог действий объекта к этой стадии: сдвиг, поворот и масштаб вокруг центра,
/// множитель непрозрачности.
#[derive(Clone, Debug, PartialEq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StagePose {
    pub object: ObjectId,
    pub dx: f32,
    pub dy: f32,
    /// Градусы по часовой стрелке.
    pub rotation: f32,
    pub sx: f32,
    pub sy: f32,
    pub cx: f32,
    pub cy: f32,
    pub opacity: f32,
}

impl StagePose {
    fn transform(&self) -> Transform {
        let scale = Transform { a: self.sx, d: self.sy, ..Transform::IDENTITY };
        Transform::translate(-self.cx, -self.cy)
            .then(&scale)
            .then(&Transform::rotate_about(self.rotation, 0.0, 0.0))
            .then(&Transform::translate(self.cx + self.dx, self.cy + self.dy))
    }
}

/// Сцена слайда в этой стадии.
pub fn stage_scene(scene: &Scene, stage: &BuildStage) -> Scene {
    let hidden: HashSet<&str> = stage.hidden.iter().map(String::as_str).collect();
    let dimmed: HashSet<&str> = stage.dimmed.iter().map(String::as_str).collect();
    let poses: HashMap<&ObjectId, &StagePose> = stage.poses.iter().map(|p| (&p.object, p)).collect();
    let marks = Marks { hidden, dimmed, poses };
    Scene { size: scene.size, fonts: scene.fonts.clone(), nodes: marks.nodes(&scene.nodes, None) }
}

struct Marks<'a> {
    hidden: HashSet<&'a str>,
    dimmed: HashSet<&'a str>,
    poses: HashMap<&'a ObjectId, &'a StagePose>,
}

impl Marks<'_> {
    fn nodes(&self, nodes: &[Node], object: Option<&ObjectId>) -> Vec<Node> {
        nodes.iter().filter_map(|n| self.node(n, object)).collect()
    }

    fn node(&self, node: &Node, object: Option<&ObjectId>) -> Option<Node> {
        let Node::Group(g) = node else { return Some(node.clone()) };
        let own = g.object.as_ref();
        let key = match (own, object) {
            (Some(o), _) => Some(o.as_str().to_string()),
            (None, Some(o)) => match (g.paragraph, g.cell) {
                _ if g.chart_part.is_some() => g.chart_part.map(|p| format!("{}${}", o.as_str(), p.key())),
                (_, Some([r, c])) => Some(format!("{}@{r},{c}", o.as_str())),
                (Some(p), None) => Some(format!("{}#{p}", o.as_str())),
                _ => None,
            },
            _ => None,
        };
        if key.as_deref().is_some_and(|k| self.hidden.contains(k)) {
            return None;
        }
        let mut group = GroupNode { children: self.nodes(&g.children, own.or(object)), ..g.clone() };
        if key.as_deref().is_some_and(|k| self.dimmed.contains(k)) {
            group.opacity *= DIMMED_OPACITY;
        }
        let Some(pose) = own.and_then(|o| self.poses.get(o)) else { return Some(Node::Group(group)) };
        // Действие — снаружи объекта, как обёртка в показе.
        Some(Node::Group(GroupNode { transform: pose.transform(), opacity: pose.opacity.clamp(0.0, 1.0), children: vec![Node::Group(group)], ..GroupNode::default() }))
    }
}

#[cfg(test)]
mod tests {
    use mk_model::Size;

    use super::*;
    use crate::scene::PathNode;

    fn leaf() -> Node {
        Node::Path(PathNode { path: crate::scene::PathData::rect(0.0, 0.0, 1.0, 1.0), fill: None, stroke: None })
    }

    fn group(object: Option<&str>, paragraph: Option<u32>, cell: Option<[u32; 2]>, children: Vec<Node>) -> Node {
        Node::Group(GroupNode { object: object.map(|o| ObjectId(o.into())), paragraph, cell, children, ..GroupNode::default() })
    }

    fn scene() -> Scene {
        let text = group(Some("t"), None, None, vec![group(None, Some(0), None, vec![leaf()]), group(None, Some(1), None, vec![leaf()])]);
        let table = group(Some("tab"), None, None, vec![group(None, None, Some([0, 0]), vec![leaf()]), group(None, None, Some([0, 1]), vec![leaf()]), group(None, None, Some([0, 1]), vec![leaf()])]);
        Scene { size: Size { width: 100.0, height: 100.0 }, fonts: Vec::new(), nodes: vec![leaf(), group(Some("a"), None, None, vec![leaf()]), text, table] }
    }

    fn keys(nodes: &[Node], out: &mut Vec<String>, object: Option<String>) {
        for n in nodes {
            if let Node::Group(g) = n {
                let o = g.object.as_ref().map(|o| o.as_str().to_string()).or(object.clone());
                match (&g.object, g.paragraph, g.cell) {
                    (Some(id), _, _) => out.push(id.as_str().into()),
                    (None, Some(p), _) => out.push(format!("{}#{p}", o.clone().unwrap())),
                    (None, None, Some([r, c])) => out.push(format!("{}@{r},{c}", o.clone().unwrap())),
                    _ => {}
                }
                keys(&g.children, out, o);
            }
        }
    }

    fn all_keys(s: &Scene) -> Vec<String> {
        let mut out = Vec::new();
        keys(&s.nodes, &mut out, None);
        out
    }

    #[test]
    fn скрытые_объекты_абзацы_и_ячейки_не_рисуются() {
        let stage = BuildStage { hidden: vec!["a".into(), "t#1".into(), "tab@0,1".into()], ..Default::default() };
        let s = stage_scene(&scene(), &stage);
        assert_eq!(all_keys(&s), ["t", "t#0", "tab", "tab@0,0"]);
        assert_eq!(s.nodes.len(), 3, "фон без группы остаётся");
    }

    #[test]
    fn без_стадии_сцена_та_же() {
        assert_eq!(all_keys(&stage_scene(&scene(), &BuildStage::default())), all_keys(&scene()));
    }

    #[test]
    fn приглушённый_пункт_полупрозрачен() {
        let s = stage_scene(&scene(), &BuildStage { dimmed: vec!["t#0".into()], ..Default::default() });
        let Node::Group(t) = &s.nodes[2] else { panic!() };
        let Node::Group(p0) = &t.children[0] else { panic!() };
        let Node::Group(p1) = &t.children[1] else { panic!() };
        assert_eq!((p0.opacity, p1.opacity), (DIMMED_OPACITY, 1.0));
    }

    #[test]
    fn действие_оборачивает_объект_сдвигом_поворотом_и_масштабом() {
        let pose = StagePose { object: ObjectId("a".into()), dx: 10.0, dy: 5.0, rotation: 90.0, sx: 2.0, sy: 2.0, cx: 50.0, cy: 50.0, opacity: 0.5 };
        let s = stage_scene(&scene(), &BuildStage { poses: vec![pose], ..Default::default() });
        let Node::Group(wrap) = &s.nodes[1] else { panic!() };
        assert_eq!(wrap.object, None);
        assert_eq!(wrap.opacity, 0.5);
        let Node::Group(inner) = &wrap.children[0] else { panic!() };
        assert_eq!(inner.object.as_ref().map(|o| o.as_str()), Some("a"));
        // Центр остаётся на месте и сдвигается; точка справа от центра на 10 после
        // масштаба 2 и поворота на 90° по часовой оказывается ниже центра на 20.
        let close = |(x, y): (f32, f32), (ex, ey): (f32, f32)| (x - ex).abs() < 1e-3 && (y - ey).abs() < 1e-3;
        assert!(close(wrap.transform.apply(50.0, 50.0), (60.0, 55.0)));
        assert!(close(wrap.transform.apply(60.0, 50.0), (60.0, 75.0)));
    }
}
