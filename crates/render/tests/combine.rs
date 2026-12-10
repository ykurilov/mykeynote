//! «Формат › Фигуры и линии › Объединить / Пересечение / Вычесть / Исключить»:
//! контур результата, как у Keynote 14 (замер 30.11): рамка — по самому
//! контуру, «Вычесть» — нижняя фигура минус верхние. Площадь меряется сеткой
//! точек по правилу «чётно-нечётно», чтобы дыры считались дырами.
use mk_model::*;
use mk_render::*;

fn rect(x: f64, y: f64, w: f64, h: f64) -> SlideObject {
    SlideObject::shape(Frame::new(x, y, w, h), ShapeGeometry::Rectangle, Fill::None)
}

fn ellipse(x: f64, y: f64, w: f64, h: f64) -> SlideObject {
    SlideObject::shape(Frame::new(x, y, w, h), ShapeGeometry::Ellipse, Fill::None)
}

/// Контур результата в координатах слайда: замкнутые ломаные.
fn polygons(c: &CombinedShape) -> Vec<Vec<(f64, f64)>> {
    let f = c.frame;
    let to = |x: f64, y: f64| (f.x + x * f.width, f.y + y * f.height);
    let mut out: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut cur = (0.0, 0.0);
    for seg in svgtypes::SimplifyingPathParser::from(c.d.as_str()) {
        match seg.expect("d разбирается") {
            svgtypes::SimplePathSegment::MoveTo { x, y } => {
                cur = (x, y);
                out.push(vec![to(x, y)]);
            }
            svgtypes::SimplePathSegment::LineTo { x, y } => {
                cur = (x, y);
                out.last_mut().unwrap().push(to(x, y));
            }
            svgtypes::SimplePathSegment::CurveTo { x1, y1, x2, y2, x, y } => {
                for i in 1..=24 {
                    let t = i as f64 / 24.0;
                    let m = 1.0 - t;
                    let px = m * m * m * cur.0 + 3.0 * m * m * t * x1 + 3.0 * m * t * t * x2 + t * t * t * x;
                    let py = m * m * m * cur.1 + 3.0 * m * m * t * y1 + 3.0 * m * t * t * y2 + t * t * t * y;
                    out.last_mut().unwrap().push(to(px, py));
                }
                cur = (x, y);
            }
            svgtypes::SimplePathSegment::ClosePath => {}
            other => panic!("неожиданный отрезок {other:?}"),
        }
    }
    out
}

fn inside(polys: &[Vec<(f64, f64)>], px: f64, py: f64) -> bool {
    let mut odd = false;
    for p in polys {
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if (a.1 > py) != (b.1 > py) && px < a.0 + (py - a.1) / (b.1 - a.1) * (b.0 - a.0) {
                odd = !odd;
            }
        }
    }
    odd
}

/// Площадь по сетке с шагом 1 пт (точки в серединах клеток).
fn area(c: &CombinedShape) -> f64 {
    let polys = polygons(c);
    let f = c.frame;
    let mut n = 0.0;
    let mut y = f.y.floor() + 0.5;
    while y < f.y + f.height {
        let mut x = f.x.floor() + 0.5;
        while x < f.x + f.width {
            if inside(&polys, x, y) {
                n += 1.0;
            }
            x += 1.0;
        }
        y += 1.0;
    }
    n
}

/// Знаковая площадь каждой части контура: по ней видно направление обхода.
fn signed_areas(c: &CombinedShape) -> Vec<f64> {
    polygons(c)
        .iter()
        .map(|p| (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>() / 2.0)
        .collect()
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn frame_is(c: &CombinedShape, x: f64, y: f64, w: f64, h: f64) {
    let f = c.frame;
    assert!(near(f.x, x, 0.5) && near(f.y, y, 0.5) && near(f.width, w, 0.5) && near(f.height, h, 0.5), "рамка {f:?}, ждали ({x},{y},{w},{h})");
    assert_eq!(f.rotation, 0.0);
}

#[test]
fn unite_two_rectangles() {
    let c = combine_shapes(&[rect(0.0, 0.0, 100.0, 100.0), rect(50.0, 50.0, 100.0, 100.0)], ShapeCombine::Unite).unwrap();
    frame_is(&c, 0.0, 0.0, 150.0, 150.0);
    assert!(near(area(&c), 17500.0, 100.0), "площадь {}", area(&c));
    assert!(!c.d.contains('C'), "у прямоугольников — только отрезки: {}", c.d);
}

#[test]
fn intersect_two_rectangles() {
    let c = combine_shapes(&[rect(0.0, 0.0, 100.0, 100.0), rect(50.0, 50.0, 100.0, 100.0)], ShapeCombine::Intersect).unwrap();
    frame_is(&c, 50.0, 50.0, 50.0, 50.0);
    assert!(near(area(&c), 2500.0, 60.0), "площадь {}", area(&c));
}

#[test]
fn subtract_takes_bottom_minus_top() {
    let c = combine_shapes(&[rect(0.0, 0.0, 100.0, 100.0), rect(50.0, 50.0, 100.0, 100.0)], ShapeCombine::Subtract).unwrap();
    frame_is(&c, 0.0, 0.0, 100.0, 100.0);
    assert!(near(area(&c), 7500.0, 100.0), "площадь {}", area(&c));
}

#[test]
fn exclude_keeps_everything_but_the_overlap() {
    let c = combine_shapes(&[rect(0.0, 0.0, 100.0, 100.0), rect(50.0, 50.0, 100.0, 100.0)], ShapeCombine::Exclude).unwrap();
    frame_is(&c, 0.0, 0.0, 150.0, 150.0);
    assert!(near(area(&c), 15000.0, 150.0), "площадь {}", area(&c));
}

#[test]
fn hole_winds_against_outline() {
    // Маленький квадрат в середине большого: «Вычесть» даёт рамку с дырой.
    // Дыра обходится в другую сторону, чтобы и обычное правило заливки
    // (ненулевое, как у отрисовки и PPTX) оставило её пустой.
    let c = combine_shapes(&[rect(0.0, 0.0, 100.0, 100.0), rect(25.0, 25.0, 50.0, 50.0)], ShapeCombine::Subtract).unwrap();
    frame_is(&c, 0.0, 0.0, 100.0, 100.0);
    assert!(near(area(&c), 7500.0, 100.0), "площадь {}", area(&c));
    let s = signed_areas(&c);
    assert_eq!(s.len(), 2, "две части: {}", c.d);
    assert!(s[0].signum() != s[1].signum(), "дыра обходится в другую сторону: {s:?}");
}

#[test]
fn curves_stay_curves() {
    let c = combine_shapes(&[rect(400.0, 300.0, 600.0, 400.0), ellipse(700.0, 450.0, 600.0, 400.0)], ShapeCombine::Unite).unwrap();
    frame_is(&c, 400.0, 300.0, 900.0, 550.0);
    assert!(c.d.contains('C'), "край эллипса — кривые: {}", c.d);
    // Та же сетка по самим фигурам: в прямоугольнике или в эллипсе.
    let mut expected = 0.0;
    for iy in 300..850 {
        for ix in 400..1300 {
            let (x, y) = (ix as f64 + 0.5, iy as f64 + 0.5);
            let in_rect = x < 1000.0 && y < 700.0;
            let in_ellipse = ((x - 1000.0) / 300.0).powi(2) + ((y - 650.0) / 200.0).powi(2) <= 1.0;
            if in_rect || in_ellipse {
                expected += 1.0;
            }
        }
    }
    assert!(near(area(&c), expected, 1500.0), "площадь {}", area(&c));
}

#[test]
fn rotated_shape_counts_its_rotation() {
    // Квадрат 100×100, повёрнутый на 45°, вокруг центра (50,50): ромб с
    // вершинами на расстоянии 70,7 от центра.
    let mut turned = rect(0.0, 0.0, 100.0, 100.0);
    turned.frame.rotation = 45.0;
    let c = combine_shapes(&[turned, rect(200.0, 0.0, 10.0, 10.0)], ShapeCombine::Unite).unwrap();
    let f = c.frame;
    assert!(near(f.x, 50.0 - 70.71, 0.5) && near(f.y, 50.0 - 70.71, 0.5), "рамка {f:?}");
    assert!(near(area(&c), 10100.0, 150.0), "площадь {}", area(&c));
}

#[test]
fn disjoint_intersection_is_nothing() {
    assert_eq!(combine_shapes(&[rect(0.0, 0.0, 10.0, 10.0), rect(50.0, 50.0, 10.0, 10.0)], ShapeCombine::Intersect), Err(CombineFailure::Empty));
}

#[test]
fn three_shapes_subtract_all_tops_from_bottom() {
    let c = combine_shapes(
        &[rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 50.0, 100.0), rect(50.0, 0.0, 50.0, 50.0)],
        ShapeCombine::Subtract,
    )
    .unwrap();
    frame_is(&c, 50.0, 50.0, 50.0, 50.0);
    assert!(near(area(&c), 2500.0, 60.0), "площадь {}", area(&c));
}

#[test]
fn only_closed_shapes_combine() {
    let line = SlideObject::shape(
        Frame::new(0.0, 0.0, 100.0, 0.0),
        ShapeGeometry::Line { arrow_start: false, arrow_end: false, bend: None, start_head: None, end_head: None, elbow: None, connector: false, offsets: [0.0, 0.0] },
        Fill::None,
    );
    let open = SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 100.0), ShapeGeometry::Path { d: "M0 0 L1 1".into(), start_head: None, end_head: None, from_rounded_rectangle: false }, Fill::None);
    let closed = SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 100.0), ShapeGeometry::Path { d: "M0 0 L1 0 L1 1 Z".into(), start_head: None, end_head: None, from_rounded_rectangle: false }, Fill::None);
    assert!(!shape_combinable(&line));
    assert!(!shape_combinable(&open));
    assert!(shape_combinable(&closed));
    assert!(shape_combinable(&rect(0.0, 0.0, 1.0, 1.0)));
    // Keynote 14 (замер 30.11): фигуру с текстом внутри объединить нельзя,
    // пустой текст не мешает.
    let mut with_text = rect(0.0, 0.0, 100.0, 100.0);
    let mut empty_text = with_text.clone();
    if let ObjectContent::Shape(s) = &mut with_text.content {
        s.text = Some(TextContent::new(TextRole::Body, "Нижняя"));
    }
    if let ObjectContent::Shape(s) = &mut empty_text.content {
        s.text = Some(TextContent::new(TextRole::Body, ""));
    }
    assert!(!shape_combinable(&with_text));
    assert!(shape_combinable(&empty_text));
    assert_eq!(combine_shapes(&[rect(0.0, 0.0, 100.0, 100.0), line], ShapeCombine::Unite), Err(CombineFailure::NotShapes));
    assert_eq!(combine_shapes(&[rect(0.0, 0.0, 100.0, 100.0)], ShapeCombine::Unite), Err(CombineFailure::NotShapes), "нужны две фигуры");
}

#[test]
fn op_names_match_agent() {
    assert_eq!(serde_json::to_string(&ShapeCombine::Unite).unwrap(), "\"unite\"");
    assert_eq!(serde_json::from_str::<ShapeCombine>("\"subtract\"").unwrap(), ShapeCombine::Subtract);
}

const OPS: [ShapeCombine; 4] = [ShapeCombine::Unite, ShapeCombine::Intersect, ShapeCombine::Subtract, ShapeCombine::Exclude];

/// Площадь результата или `None`, если от фигур ничего не осталось. Сбой
/// библиотеки контуров — провал теста: такие случаи должны считаться.
fn area_of(objects: &[SlideObject], op: ShapeCombine) -> Option<f64> {
    match combine_shapes(objects, op) {
        Ok(c) => Some(area(&c)),
        Err(CombineFailure::Empty) => None,
        Err(e) => panic!("{op:?}: {e:?}"),
    }
}

fn expect_areas(name: &str, objects: &[SlideObject], want: [Option<f64>; 4]) {
    for (op, want) in OPS.iter().zip(want) {
        let got = area_of(objects, *op);
        match (got, want) {
            (Some(g), Some(w)) => assert!(near(g, w, w * 0.01 + 60.0), "{name} {op:?}: площадь {g}, ждали {w}"),
            (None, None) => {}
            _ => panic!("{name} {op:?}: {got:?}, ждали {want:?}"),
        }
    }
}

#[test]
fn shared_edges_and_touches() {
    // Встык по общему ребру.
    expect_areas("встык", &[rect(0.0, 0.0, 100.0, 100.0), rect(100.0, 0.0, 100.0, 100.0)], [Some(20000.0), None, Some(10000.0), Some(20000.0)]);
    // Одна в другой с общим краем (угол в угол).
    expect_areas("внутри с краем", &[rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 50.0, 50.0)], [Some(10000.0), Some(2500.0), Some(7500.0), Some(7500.0)]);
    // Совпадающие.
    expect_areas("совпадают", &[rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 100.0, 100.0)], [Some(10000.0), Some(10000.0), None, None]);
    // Почти общее ребро: зазор меньше точности сшивки.
    expect_areas("почти встык", &[rect(0.0, 0.0, 100.0, 100.0), rect(100.001, 0.0, 100.0, 100.0)], [Some(20000.0), None, Some(10000.0), Some(20000.0)]);
}

#[test]
fn degenerate_shapes_never_crash() {
    // Нулевая ширина: контур без площади. Ответ — любой, но не сбой и не паника.
    for op in OPS {
        let r = combine_shapes(&[rect(0.0, 0.0, 100.0, 100.0), rect(50.0, 0.0, 0.0, 100.0)], op);
        if let Ok(c) = &r {
            assert!(c.frame.width.is_finite() && c.frame.height.is_finite(), "{op:?}: {c:?}");
        }
        let r = combine_shapes(&[rect(0.0, 0.0, 0.0, 0.0), rect(0.0, 0.0, 0.0, 0.0)], op);
        assert!(r.is_err(), "{op:?}: две точки — пусто: {r:?}");
    }
}

/// Фигура из готового контура: так результат снова идёт в дело.
fn path_shape(frame: Frame, d: &str) -> SlideObject {
    SlideObject::shape(frame, ShapeGeometry::Path { d: d.into(), start_head: None, end_head: None, from_rounded_rectangle: false }, Fill::None)
}

#[test]
fn hole_survives_the_next_operation() {
    let ring = combine_shapes(&[rect(0.0, 0.0, 100.0, 100.0), rect(25.0, 25.0, 50.0, 50.0)], ShapeCombine::Subtract).unwrap();
    let ring = path_shape(ring.frame, &ring.d);
    expect_areas("кольцо и квадрат сбоку", &[ring.clone(), rect(200.0, 0.0, 10.0, 10.0)], [Some(7600.0), None, Some(7500.0), Some(7600.0)]);
    // Квадрат в дыре кольца: объединение заполняет его часть, пересечение пусто.
    expect_areas("квадрат в дыре", &[ring, rect(40.0, 40.0, 20.0, 20.0)], [Some(7900.0), None, Some(7500.0), Some(7900.0)]);
}

#[test]
fn hole_drawn_the_same_way_is_still_a_hole() {
    // Контур из PPTX или пера: дыра обходится в ту же сторону, что и край.
    let same = path_shape(Frame::new(0.0, 0.0, 100.0, 100.0), "M0 0 L1 0 L1 1 L0 1 Z M0.25 0.25 L0.75 0.25 L0.75 0.75 L0.25 0.75 Z");
    expect_areas("дыра в ту же сторону", &[same.clone(), rect(200.0, 0.0, 10.0, 10.0)], [Some(7600.0), None, Some(7500.0), Some(7600.0)]);
    let c = combine_shapes(&[same, rect(200.0, 0.0, 10.0, 10.0)], ShapeCombine::Unite).unwrap();
    let s = signed_areas(&c);
    let big = s.iter().cloned().fold(0.0_f64, |a, b| if b.abs() > a.abs() { b } else { a });
    assert!(s.iter().any(|a| a.signum() != big.signum()), "дыра обходится против края: {s:?}");
}
