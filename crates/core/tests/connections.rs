//! Соединительная линия, как в Keynote: концы держатся за два объекта и идут
//! за ними, когда объекты двигают; объект удалили — линия остаётся простой.
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn session() -> Session {
    Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() })
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn rect(x: f64, y: f64) -> SlideObject {
    SlideObject::shape(Frame::new(x, y, 200.0, 100.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK))
}

fn connector(from: &ObjectId, to: &ObjectId) -> SlideObject {
    let mut o = SlideObject::shape(Frame::new(0.0, 0.0, 10.0, 20.0), ShapeGeometry::Line { arrow_start: false, arrow_end: true, bend: None, start_head: None, end_head: None, elbow: None, connector: false, offsets: [0.0, 0.0] }, Fill::None);
    if let ObjectContent::Shape(s) = &mut o.content {
        s.connection = Some(LineConnection::new(from.clone(), to.clone()));
    }
    o
}

fn ends(f: &Frame) -> ((f64, f64), (f64, f64)) {
    let (cx, cy) = f.center();
    let (c, s) = (f.rotation.to_radians().cos(), f.rotation.to_radians().sin());
    let h = f.width / 2.0;
    ((cx - h * c, cy - h * s), (cx + h * c, cy + h * s))
}

fn near(a: (f64, f64), b: (f64, f64)) {
    assert!((a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6, "{a:?} ≠ {b:?}");
}

struct Scene {
    s: Session,
    slide: SlideId,
    b: ObjectId,
    line: ObjectId,
}

fn scene() -> Scene {
    let mut s = session();
    let r = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap();
    let slide = r.result.created_slides[0].clone();
    let (a, b) = (rect(100.0, 100.0), rect(800.0, 500.0));
    let line = connector(&a.id, &b.id);
    let ids = (b.id.clone(), line.id.clone());
    s.execute(Command::InsertObjects { slide: slide.clone(), objects: vec![a, b, line], index: None }, &user()).unwrap();
    Scene { s, slide, b: ids.0, line: ids.1 }
}

impl Scene {
    fn line(&self) -> SlideObject {
        self.s.presentation().slide(&self.slide).unwrap().objects.iter().find(|o| o.id == self.line).unwrap().clone()
    }
}

#[test]
fn connection_line_runs_between_object_edges_along_the_centers() {
    let sc = scene();
    let line = sc.line();
    // Центры (200, 150) и (900, 550): концы — там, где прямая между ними выходит из рамок.
    let (start, end) = ends(&line.frame);
    near(start, (287.5, 200.0));
    near(end, (812.5, 500.0));
    assert_eq!(line.frame.height, 20.0, "высота рамки линии (зона попадания) не меняется");
}

#[test]
fn connection_line_follows_a_moved_object_and_undo_returns_it() {
    let mut sc = scene();
    let before = sc.line().frame;
    sc.s.execute(Command::SetObjectFrames { slide: sc.slide.clone(), frames: vec![ObjectFrame { id: sc.b.clone(), frame: Frame::new(800.0, 100.0, 200.0, 100.0) }] }, &user()).unwrap();
    let (start, end) = ends(&sc.line().frame);
    near(start, (300.0, 150.0));
    near(end, (800.0, 150.0));
    sc.s.undo().unwrap();
    assert_eq!(sc.line().frame, before);
}

#[test]
fn deleting_a_connected_object_leaves_a_plain_line() {
    let mut sc = scene();
    let before = sc.line().frame;
    sc.s.execute(Command::DeleteObjects { slide: sc.slide.clone(), objects: vec![sc.b.clone()] }, &user()).unwrap();
    let line = sc.line();
    assert_eq!(line.frame, before);
    assert!(matches!(&line.content, ObjectContent::Shape(s) if s.connection.is_none()));
}

#[test]
fn a_line_let_go_by_its_object_keeps_its_offset() {
    // Как у свободной соединительной Keynote (k25): «Сдвиг» хранится и без соединения.
    let mut sc = scene();
    let mut line = sc.line();
    if let ObjectContent::Shape(s) = &mut line.content {
        let c = s.connection.as_mut().unwrap();
        (c.start_offset, c.end_offset) = (10.0, 20.0);
    }
    sc.s.execute(Command::UpdateObjects { slide: sc.slide.clone(), objects: vec![line] }, &user()).unwrap();
    sc.s.execute(Command::DeleteObjects { slide: sc.slide.clone(), objects: vec![sc.b.clone()] }, &user()).unwrap();
    match &sc.line().content {
        ObjectContent::Shape(s) => {
            assert!(s.connection.is_none());
            assert!(matches!(s.geometry, ShapeGeometry::Line { connector: true, offsets: [10.0, 20.0], .. }), "{:?}", s.geometry);
        }
        c => panic!("{c:?}"),
    }
}

fn elbow_scene() -> Scene {
    let mut sc = scene();
    let mut line = sc.line();
    if let ObjectContent::Shape(s) = &mut line.content {
        s.geometry = s.geometry.clone().with_elbow(Some(Elbow::new(false, false, false, 0.5)));
    }
    sc.s.execute(Command::UpdateObjects { slide: sc.slide.clone(), objects: vec![line] }, &user()).unwrap();
    sc
}

fn elbow_of(o: &SlideObject) -> Elbow {
    match &o.content {
        ObjectContent::Shape(ShapeObject { geometry: ShapeGeometry::Line { elbow: Some(e), .. }, .. }) => e.clone(),
        c => panic!("не угловая линия: {c:?}"),
    }
}

fn move_b(sc: &mut Scene, x: f64, y: f64) {
    sc.s.execute(Command::SetObjectFrames { slide: sc.slide.clone(), frames: vec![ObjectFrame { id: sc.b.clone(), frame: Frame::new(x, y, 200.0, 100.0) }] }, &user()).unwrap();
}

#[test]
fn elbow_connection_runs_at_right_angles_between_facing_sides() {
    // Центры (200, 150) и (900, 550): по горизонтали дальше — от правой стороны A к левой стороне B,
    // поворот на полпути, как «Углом» у Keynote.
    let mut sc = elbow_scene();
    let line = sc.line();
    assert_eq!(line.frame, Frame::new(300.0, 150.0, 500.0, 400.0));
    assert_eq!(elbow_of(&line), Elbow::new(false, false, false, 0.5));

    // B прямо под A: от нижней стороны A к верхней стороне B, первый отрезок вертикальный.
    move_b(&mut sc, 150.0, 400.0);
    let line = sc.line();
    assert_eq!(line.frame, Frame::new(200.0, 200.0, 50.0, 200.0));
    assert_eq!(elbow_of(&line), Elbow::new(false, false, true, 0.5));

    // B слева выше: начало справа внизу рамки линии.
    move_b(&mut sc, -700.0, -100.0);
    let line = sc.line();
    assert_eq!(line.frame, Frame::new(-500.0, -50.0, 600.0, 200.0));
    assert_eq!(elbow_of(&line), Elbow::new(true, true, false, 0.5));
}

#[test]
fn elbow_connection_with_a_via_point_goes_round_like_keynote() {
    // Ряд «a-row» из Keynote, вдвое крупнее (слайд 1920): прямоугольник слева, овал справа,
    // точка прохода у центра слайда — путь из четырёх отрезков входит в низ овала.
    // Отступ от объектов — 20 пт и на слайде 1920 (замер k15), не вдвое больше.
    let mut sc = elbow_scene();
    let size = sc.s.presentation().slide_size;
    assert_eq!((size.width, size.height), (1920.0, 1080.0));
    let mut line = sc.line();
    let e = elbow_of(&line).with_via(Some(Elbow::default_via(size)));
    if let ObjectContent::Shape(s) = &mut line.content {
        s.geometry = s.geometry.clone().with_elbow(Some(e));
    }
    sc.s.execute(Command::UpdateObjects { slide: sc.slide.clone(), objects: vec![line] }, &user()).unwrap();
    let a = sc.s.presentation().slide(&sc.slide).unwrap().objects[0].id.clone();
    let frames = vec![
        ObjectFrame { id: a, frame: Frame::new(200.0, 440.0, 300.0, 200.0) },
        ObjectFrame { id: sc.b.clone(), frame: Frame::new(1300.0, 440.0, 300.0, 200.0) },
    ];
    sc.s.execute(Command::SetObjectFrames { slide: sc.slide.clone(), frames }, &user()).unwrap();
    let line = sc.line();
    let e = elbow_of(&line);
    assert_eq!(e.via, Some((860.0, 640.0)));
    let f = line.frame;
    let path: Vec<(f64, f64)> = e.points(f.width, f.height).into_iter().map(|(x, y)| ((f.x + x).round(), (f.y + y).round())).collect();
    assert_eq!(path, vec![(500.0, 540.0), (860.0, 540.0), (860.0, 660.0), (1450.0, 660.0), (1450.0, 640.0)]);
}

fn set_offsets(sc: &mut Scene, start: f64, end: f64) {
    let mut line = sc.line();
    if let ObjectContent::Shape(s) = &mut line.content {
        let c = s.connection.as_mut().unwrap();
        (c.start_offset, c.end_offset) = (start, end);
    }
    sc.s.execute(Command::UpdateObjects { slide: sc.slide.clone(), objects: vec![line] }, &user()).unwrap();
}

#[test]
fn offset_moves_the_ends_of_a_straight_connection_away_from_the_objects() {
    // «Сдвиг» Keynote: начало на 10 пт, конец на 20 пт дальше от своих объектов вдоль линии.
    let mut sc = scene();
    set_offsets(&mut sc, 10.0, 20.0);
    let (start, end) = ends(&sc.line().frame);
    let (dx, dy) = (812.5 - 287.5, 500.0 - 200.0);
    let len = f64::hypot(dx, dy);
    near(start, (287.5 + 10.0 * dx / len, 200.0 + 10.0 * dy / len));
    near(end, (812.5 - 20.0 * dx / len, 500.0 - 20.0 * dy / len));
}

#[test]
fn offset_moves_the_ends_of_an_elbow_connection_out_from_the_sides() {
    let mut sc = elbow_scene();
    set_offsets(&mut sc, 10.0, 20.0);
    // Центры (200, 150) и (900, 550): от правой стороны A (300, 150) к левой стороне B (800, 550).
    let line = sc.line();
    let e = elbow_of(&line);
    let f = line.frame;
    let p = e.points(f.width, f.height);
    near((f.x + p[0].0, f.y + p[0].1), (310.0, 150.0));
    near((f.x + p[p.len() - 1].0, f.y + p[p.len() - 1].1), (780.0, 550.0));
}

#[test]
fn offset_longer_than_the_gap_stops_at_zero_length_instead_of_turning_the_line_back() {
    let mut sc = scene();
    set_offsets(&mut sc, 2000.0, 1000.0);
    let f = sc.line().frame;
    assert!(f.width < 1e-6, "линия сжалась в точку: {f:?}");
    let (start, end) = ends(&f);
    near(start, end);
    // Точка встала там же, где сошлись бы концы при сдвигах в той же пропорции 2:1.
    let (dx, dy) = (812.5 - 287.5, 500.0 - 200.0);
    near(start, (287.5 + dx * 2.0 / 3.0, 200.0 + dy * 2.0 / 3.0));
}

#[test]
fn elbow_connection_meets_a_turned_object_at_its_visible_side() {
    // B 200×100 повёрнут на 90°: на слайде он 100×200, левая сторона — x 850, а не 800.
    let mut sc = elbow_scene();
    let turned = Frame { rotation: 90.0, ..Frame::new(800.0, 500.0, 200.0, 100.0) };
    sc.s.execute(Command::SetObjectFrames { slide: sc.slide.clone(), frames: vec![ObjectFrame { id: sc.b.clone(), frame: turned }] }, &user()).unwrap();
    let line = sc.line();
    let f = line.frame;
    let p = elbow_of(&line).points(f.width, f.height);
    near((f.x + p[p.len() - 1].0, f.y + p[p.len() - 1].1), (850.0, 550.0));
}

#[test]
fn opening_a_document_does_not_reroute_its_connections() {
    // Старый файл: угловое соединение сохранено с путём, который нынешнее ядро
    // проложило бы иначе (отступ 20 пт). Открытие ничего не перестраивает и не
    // делает документ изменённым; путь меняется только после правки.
    let sc = elbow_scene();
    let mut doc = sc.s.document().clone();
    let slide = doc.presentation.slides.iter_mut().find(|s| s.id == sc.slide).unwrap();
    let line = std::sync::Arc::make_mut(slide).objects.iter_mut().find(|o| o.id == sc.line).unwrap();
    line.frame = Frame::new(310.0, 160.0, 480.0, 380.0);
    if let ObjectContent::Shape(s) = &mut line.content {
        s.geometry = s.geometry.clone().with_elbow(Some(Elbow::new(false, false, false, 0.3).with_via(Some((560.0, 400.0)))));
    }
    let saved = doc.presentation.clone();
    let opened = Session::new(doc);
    assert!(!opened.is_dirty());
    let now = opened.presentation().slide(&sc.slide).unwrap().objects.iter().find(|o| o.id == sc.line).unwrap().clone();
    let was = saved.slide(&sc.slide).unwrap().objects.iter().find(|o| o.id == sc.line).unwrap().clone();
    assert_eq!(now, was);
}
