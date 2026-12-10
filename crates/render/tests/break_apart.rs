//! «Формат › Фигуры и линии › Разъединить», как у Keynote 14 (замер 30.11):
//! фигура из нескольких отдельных частей делится на фигуры по частям, рамка
//! каждой — по её контуру; дыра остаётся в той части, что её окружает.
use mk_model::*;
use mk_render::*;

fn rect(x: f64, y: f64, w: f64, h: f64) -> SlideObject {
    SlideObject::shape(Frame::new(x, y, w, h), ShapeGeometry::Rectangle, Fill::None)
}

fn ellipse(x: f64, y: f64, w: f64, h: f64) -> SlideObject {
    SlideObject::shape(Frame::new(x, y, w, h), ShapeGeometry::Ellipse, Fill::None)
}

/// Результат операции — фигура-контур на слайде, как её делает редактор.
fn path_object(c: &CombinedShape) -> SlideObject {
    SlideObject::shape(c.frame, ShapeGeometry::Path { d: c.d.clone(), start_head: None, end_head: None, from_rounded_rectangle: false }, Fill::None)
}

fn subpaths(c: &CombinedShape) -> usize {
    c.d.matches('M').count()
}

fn close(a: Frame, b: Frame) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.width, b.width), (a.height, b.height)].iter().all(|(p, q)| (p - q).abs() < 0.5)
}

#[test]
fn two_separate_parts_become_two_shapes_with_own_frames() {
    let left = ellipse(100.0, 100.0, 80.0, 80.0);
    let right = ellipse(400.0, 120.0, 60.0, 90.0);
    let united = combine_shapes(&[left.clone(), right.clone()], ShapeCombine::Unite).unwrap();
    let parts = break_apart(&path_object(&united)).unwrap();
    assert_eq!(parts.len(), 2, "{parts:?}");
    assert!(close(parts[0].frame, left.frame), "{:?}", parts[0].frame);
    assert!(close(parts[1].frame, right.frame), "{:?}", parts[1].frame);
    assert!(parts.iter().all(|p| subpaths(p) == 1));
}

#[test]
fn hole_stays_with_the_part_around_it() {
    let ring = combine_shapes(&[ellipse(0.0, 0.0, 200.0, 200.0), ellipse(50.0, 50.0, 100.0, 100.0)], ShapeCombine::Subtract).unwrap();
    let both = combine_shapes(&[path_object(&ring), rect(400.0, 0.0, 100.0, 50.0)], ShapeCombine::Unite).unwrap();
    assert_eq!(subpaths(&both), 3);
    let parts = break_apart(&path_object(&both)).unwrap();
    assert_eq!(parts.len(), 2, "{parts:?}");
    let ring_part = parts.iter().find(|p| p.frame.x < 1.0).expect("кольцо");
    assert_eq!(subpaths(ring_part), 2, "дыра осталась в кольце: {}", ring_part.d);
    assert!(close(ring_part.frame, Frame::new(0.0, 0.0, 200.0, 200.0)), "{:?}", ring_part.frame);
}

#[test]
fn one_part_lines_and_text_shapes_do_not_break_apart() {
    assert_eq!(break_apart(&rect(0.0, 0.0, 100.0, 100.0)), Err(CombineFailure::NotShapes));
    let ring = combine_shapes(&[ellipse(0.0, 0.0, 200.0, 200.0), ellipse(50.0, 50.0, 100.0, 100.0)], ShapeCombine::Subtract).unwrap();
    assert_eq!(break_apart(&path_object(&ring)), Err(CombineFailure::NotShapes));
    let line = SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 0.0), ShapeGeometry::Line { arrow_start: false, arrow_end: false, bend: None, start_head: None, end_head: None, elbow: None, connector: false, offsets: [0.0, 0.0] }, Fill::None);
    assert_eq!(break_apart(&line), Err(CombineFailure::NotShapes));
}

/// Квадраты 2×2 пт в ряд с шагом 4 пт одной фигурой-контуром.
fn squares(n: usize) -> SlideObject {
    let d: String = (0..n).map(|i| format!("M{} 0 L{} 0 L{} 2 L{} 2 Z ", i * 4, i * 4 + 2, i * 4 + 2, i * 4)).collect();
    SlideObject::shape(Frame::new(0.0, 0.0, (n * 4) as f64, 2.0), ShapeGeometry::Path { d, start_head: None, end_head: None, from_rounded_rectangle: false }, Fill::None)
}

/// Многоугольник из `n` точек по кругу, сдвинутый на `dx`.
fn polygon(n: usize, dx: f64) -> String {
    let at = |i: usize| {
        let a = i as f64 * std::f64::consts::TAU / n as f64;
        (dx + 50.0 + 50.0 * a.cos(), 50.0 + 50.0 * a.sin())
    };
    let (x, y) = at(0);
    let mut d = format!("M{x} {y}");
    for i in 1..n {
        let (x, y) = at(i);
        d += &format!(" L{x} {y}");
    }
    d + " Z "
}

#[test]
fn too_many_outline_points_are_refused_before_splitting() {
    // Разбор частей растёт с числом точек контура, а команда идёт на главной нити:
    // предел — сумма точек всех контуров, а не число контуров.
    assert_eq!(break_apart(&squares(2501)), Err(CombineFailure::TooManyParts));
    assert_eq!(break_apart(&squares(500)).map(|p| p.len()), Ok(500));
    let two_big = format!("{}{}", polygon(MAX_OUTLINE_POINTS / 2 + 10, 0.0), polygon(MAX_OUTLINE_POINTS / 2 + 10, 200.0));
    let o = SlideObject::shape(Frame::new(0.0, 0.0, 300.0, 100.0), ShapeGeometry::Path { d: two_big, start_head: None, end_head: None, from_rounded_rectangle: false }, Fill::None);
    assert_eq!(break_apart(&o), Err(CombineFailure::TooManyParts));
}

/// Общие с редактором случаи (fixtures/break_apart_parts.json): ядро и меню
/// считают части одинаково, в том числе на кривых.
#[test]
fn part_count_matches_the_shared_cases() {
    let text = include_str!("fixtures/break_apart_parts.json");
    let cases: serde_json::Value = serde_json::from_str(text).unwrap();
    for case in cases["cases"].as_array().unwrap() {
        let d = case["d"].as_str().unwrap().to_string();
        let o = SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 100.0), ShapeGeometry::Path { d, start_head: None, end_head: None, from_rounded_rectangle: false }, Fill::None);
        let parts = match break_apart(&o) {
            Ok(p) => p.len(),
            Err(CombineFailure::NotShapes) => 1,
            Err(e) => panic!("{}: {e:?}", case["name"]),
        };
        assert_eq!(parts as u64, case["parts"].as_u64().unwrap(), "{}", case["name"]);
    }
}
