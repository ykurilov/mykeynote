//! Импорт iPad-рисунков от руки из Apple Keynote (`.key`):
//! `TSD.GroupArchive` (3008) с расширением 100 (`FreehandDrawingArchive`) и `TSD_FREEHAND_DRAWING` (3090).
//!
//! Схема сверена по встроенному дескриптору `TSDArchives.proto` в `Keynote.app` 14.5:
//! - `GroupArchive.children` (f2) — дочерние штрихи/фигуры (`TSD.ShapeArchive`);
//! - `GroupArchive.fake_shape_for_empty_group` (f3) — служебная пустышка (пропускается);
//! - `FreehandDrawingArchive` (ext 100): `spacer_shape` (f1 — пропускается),
//!   `opacity` (f2, double), `animation` (f3: `duration` f1, `should_loop` f2).

use std::io::Write;

use mk_interop::import_keynote;
use mk_model::{DashStyle, Fill, ObjectContent, ShapeGeometry};
use mk_render::{rasterize_rgba, slide_scene, FontLibrary, SceneOptions};

fn push_varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let mut b = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            b |= 0x80;
        }
        out.push(b);
        if v == 0 {
            break;
        }
    }
}
fn pb_varint(out: &mut Vec<u8>, field: u32, v: u64) {
    push_varint(out, ((field as u64) << 3) | 0);
    push_varint(out, v);
}
fn pb_f64(out: &mut Vec<u8>, field: u32, v: f64) {
    push_varint(out, ((field as u64) << 3) | 1);
    out.extend_from_slice(&v.to_le_bytes());
}
fn pb_bytes(out: &mut Vec<u8>, field: u32, data: &[u8]) {
    push_varint(out, ((field as u64) << 3) | 2);
    push_varint(out, data.len() as u64);
    out.extend_from_slice(data);
}
fn pb_str(out: &mut Vec<u8>, field: u32, s: &str) {
    pb_bytes(out, field, s.as_bytes());
}
fn pb_f32(out: &mut Vec<u8>, field: u32, v: f32) {
    push_varint(out, ((field as u64) << 3) | 5);
    out.extend_from_slice(&v.to_le_bytes());
}
fn pb_ref(out: &mut Vec<u8>, field: u32, id: u64) {
    let mut r = Vec::new();
    pb_varint(&mut r, 1, id);
    pb_bytes(out, field, &r);
}
fn iwa_obj(id: u64, msg_type: u32, payload: &[u8]) -> Vec<u8> {
    let mut mi = Vec::new();
    pb_varint(&mut mi, 1, msg_type as u64);
    pb_varint(&mut mi, 3, payload.len() as u64);
    let mut ai = Vec::new();
    pb_varint(&mut ai, 1, id);
    pb_bytes(&mut ai, 2, &mi);
    let mut seg = Vec::new();
    push_varint(&mut seg, ai.len() as u64);
    seg.extend_from_slice(&ai);
    seg.extend_from_slice(payload);
    seg
}
fn pack_iwa(uncompressed: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = snap::raw::Encoder::new();
    let c = enc.compress_vec(uncompressed).unwrap();
    let len = c.len();
    out.push(0);
    out.push((len & 0xff) as u8);
    out.push(((len >> 8) & 0xff) as u8);
    out.push(((len >> 16) & 0xff) as u8);
    out.extend_from_slice(&c);
    out
}
fn wrap_key(iwa_bytes: &[u8]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        zw.start_file("Index/Document.iwa", zip::write::SimpleFileOptions::default()).unwrap();
        zw.write_all(&pack_iwa(iwa_bytes)).unwrap();
        zw.finish().unwrap();
    }
    buf.into_inner()
}

fn pb_color(r: f32, g: f32, b: f32, a: f32) -> Vec<u8> {
    let mut c = Vec::new();
    pb_varint(&mut c, 1, 1); // RGB
    pb_f32(&mut c, 3, r);
    pb_f32(&mut c, 4, g);
    pb_f32(&mut c, 5, b);
    pb_f32(&mut c, 6, a);
    c
}

fn pb_drawable(x: f32, y: f32, w: f32, h: f32, angle_ccw: f32, flags: u32) -> Vec<u8> {
    let mut pos = Vec::new();
    pb_f32(&mut pos, 1, x);
    pb_f32(&mut pos, 2, y);
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, w);
    pb_f32(&mut sz, 2, h);
    let mut geom = Vec::new();
    pb_bytes(&mut geom, 1, &pos);
    pb_bytes(&mut geom, 2, &sz);
    pb_varint(&mut geom, 3, flags as u64);
    if angle_ccw.abs() > 1e-6 {
        pb_f32(&mut geom, 4, angle_ccw);
    }
    let mut d = Vec::new();
    pb_bytes(&mut d, 1, &geom);
    d
}

fn pb_shape_style(fill_rgb: Option<(f32, f32, f32)>, stroke: Option<((f32, f32, f32), f32, Option<&str>)>) -> Vec<u8> {
    let mut props = Vec::new();
    if let Some((r, g, b)) = fill_rgb {
        let mut fill = Vec::new();
        pb_bytes(&mut fill, 1, &pb_color(r, g, b, 1.0));
        pb_bytes(&mut props, 1, &fill);
    }
    if let Some(((r, g, b), width, smart_name)) = stroke {
        let mut st = Vec::new();
        pb_bytes(&mut st, 1, &pb_color(r, g, b, 1.0));
        pb_f32(&mut st, 2, width);
        if let Some(name) = smart_name {
            let mut smart = Vec::new();
            pb_str(&mut smart, 2, name);
            pb_bytes(&mut st, 7, &smart);
        }
        pb_bytes(&mut props, 2, &st);
    }
    let mut style = Vec::new();
    pb_bytes(&mut style, 11, &props);
    style
}

fn pb_bezier_path_source(nw: f32, nh: f32, elems: &[(u32, &[(f32, f32)])]) -> Vec<u8> {
    let mut path = Vec::new();
    for &(ty, pts) in elems {
        let mut el = Vec::new();
        pb_varint(&mut el, 1, ty as u64);
        for &(px, py) in pts {
            let mut pt = Vec::new();
            pb_f32(&mut pt, 1, px);
            pb_f32(&mut pt, 2, py);
            pb_bytes(&mut el, 2, &pt);
        }
        pb_bytes(&mut path, 1, &el);
    }
    let mut nat = Vec::new();
    pb_f32(&mut nat, 1, nw);
    pb_f32(&mut nat, 2, nh);
    let mut bz = Vec::new();
    pb_bytes(&mut bz, 2, &nat);
    pb_bytes(&mut bz, 3, &path);
    let mut ps = Vec::new();
    pb_bytes(&mut ps, 5, &bz);
    ps
}

fn pb_shape(drawable: &[u8], style_ref: Option<u64>, path_source: Option<&[u8]>) -> Vec<u8> {
    let mut sh = Vec::new();
    pb_bytes(&mut sh, 1, drawable);
    if let Some(sid) = style_ref {
        pb_ref(&mut sh, 2, sid);
    }
    if let Some(ps) = path_source {
        pb_bytes(&mut sh, 3, ps);
    }
    sh
}

fn make_doc_header(slide_drawables: &[u64], slide_builds: &[u64]) -> Vec<u8> {
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);

    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, 1920.0);
    pb_f32(&mut sz, 2, 1080.0);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 4);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    pb_bytes(&mut show, 4, &sz);

    let mut snode = Vec::new();
    pb_ref(&mut snode, 2, 5);
    pb_varint(&mut snode, 21, 1);

    let mut slide = Vec::new();
    for &b in slide_builds {
        pb_ref(&mut slide, 2, b);
    }
    for &d in slide_drawables {
        pb_ref(&mut slide, 7, d);
    }
    pb_varint(&mut slide, 19, 1);

    let mut raw = Vec::new();
    raw.extend(iwa_obj(1, 1, &doc));
    raw.extend(iwa_obj(2, 2, &show));
    raw.extend(iwa_obj(4, 4, &snode));
    raw.extend(iwa_obj(5, 5, &slide));
    raw
}

#[test]
fn imports_ipad_freehand_drawing_group_ext100_strokes_brushes_opacity_and_skips_spacer() {
    let mut raw = make_doc_header(&[100], &[]);

    // Стили штрихов: перо, карандаш, мелок, заливка.
    raw.extend(iwa_obj(201, 3015, &pb_shape_style(None, Some(((0.05, 0.45, 0.95), 6.0, Some("kTSDSmartStrokeNamePen"))))));
    raw.extend(iwa_obj(202, 3015, &pb_shape_style(None, Some(((0.2, 0.2, 0.2), 4.0, Some("kTSDSmartStrokeNamePencil"))))));
    raw.extend(iwa_obj(203, 3015, &pb_shape_style(None, Some(((0.9, 0.3, 0.1), 10.0, Some("kTSDSmartStrokeNameCrayon"))))));
    raw.extend(iwa_obj(204, 3015, &pb_shape_style(Some((1.0, 0.8, 0.1)), None)));

    // 11: Штрих пером (кривая Безье).
    let pen_ps = pb_bezier_path_source(
        200.0,
        100.0,
        &[
            (1, &[(0.0, 80.0)]),
            (4, &[(50.0, 0.0), (150.0, 0.0), (200.0, 80.0)]),
            (2, &[(180.0, 100.0)]),
        ],
    );
    raw.extend(iwa_obj(11, 3004, &pb_shape(&pb_drawable(20.0, 30.0, 200.0, 100.0, 0.0, 3), Some(201), Some(&pen_ps))));

    // 12: Штрих карандашом (ломаная из 3 точек).
    let pencil_ps = pb_bezier_path_source(
        160.0,
        60.0,
        &[(1, &[(0.0, 0.0)]), (2, &[(80.0, 60.0)]), (2, &[(160.0, 10.0)])],
    );
    raw.extend(iwa_obj(12, 3004, &pb_shape(&pb_drawable(40.0, 120.0, 160.0, 60.0, 0.0, 3), Some(202), Some(&pencil_ps))));

    // 13: Штрих мелком.
    let crayon_ps = pb_bezier_path_source(
        180.0,
        40.0,
        &[(1, &[(0.0, 20.0)]), (2, &[(90.0, 0.0)]), (2, &[(180.0, 40.0)])],
    );
    raw.extend(iwa_obj(13, 3004, &pb_shape(&pb_drawable(30.0, 200.0, 180.0, 40.0, 0.0, 3), Some(203), Some(&crayon_ps))));

    // 14: Залитая область (инструмент «Заливка» на iPad).
    let fill_ps = pb_bezier_path_source(
        120.0,
        120.0,
        &[(1, &[(60.0, 0.0)]), (2, &[(120.0, 60.0)]), (2, &[(80.0, 120.0)]), (2, &[(10.0, 90.0)]), (5, &[])],
    );
    raw.extend(iwa_obj(14, 3004, &pb_shape(&pb_drawable(240.0, 40.0, 120.0, 120.0, 0.0, 3), Some(204), Some(&fill_ps))));

    // 15: Служебная распорка `spacer_shape` — должна быть пропущена!
    raw.extend(iwa_obj(15, 3004, &pb_shape(&pb_drawable(0.0, 0.0, 400.0, 300.0, 0.0, 3), Some(204), None)));

    // 100: TSD.GroupArchive (3008) с расширением 100 (`FreehandDrawingArchive`: spacer=15, opacity=0.65).
    let mut fh_ext = Vec::new();
    pb_ref(&mut fh_ext, 1, 15);
    pb_f64(&mut fh_ext, 2, 0.65);

    let mut grp = Vec::new();
    pb_bytes(&mut grp, 1, &pb_drawable(300.0, 200.0, 400.0, 300.0, -30.0, 3));
    for cid in [15u64, 11, 12, 13, 14] {
        pb_ref(&mut grp, 2, cid);
    }
    pb_bytes(&mut grp, 100, &fh_ext);
    raw.extend(iwa_obj(100, 3008, &grp));

    let (doc, report) = import_keynote(&wrap_key(&raw)).unwrap();
    assert!(report.skipped.is_empty(), "не ожидалось предупреждений о потере: {:?}", report.skipped);
    assert_eq!(doc.presentation.slides[0].objects.len(), 1);

    let obj = &doc.presentation.slides[0].objects[0];
    assert!((obj.opacity - 0.65).abs() < 1e-6, "opacity={}", obj.opacity);
    assert!((obj.frame.x - 300.0).abs() < 1e-4 && (obj.frame.y - 200.0).abs() < 1e-4);
    assert!((obj.frame.rotation - 30.0).abs() < 1e-3, "rot={}", obj.frame.rotation);

    let ObjectContent::Group(g) = &obj.content else {
        panic!("рисунок от руки должен стать группой штрихов");
    };
    assert_eq!(g.objects.len(), 4, "spacer_shape должен быть пропущен, остаётся 4 штриха");

    // Проверяем типы кистей и заливку.
    let strokes: Vec<_> = g
        .objects
        .iter()
        .map(|o| match &o.content {
            ObjectContent::Shape(s) => (s.stroke.as_ref().map(|st| st.dash), !matches!(s.fill, Fill::None)),
            _ => panic!("дочерний объект штриха должен быть фигурой"),
        })
        .collect();
    assert_eq!(
        strokes,
        vec![
            (Some(DashStyle::Pen), false),
            (Some(DashStyle::Chalk), false),
            (Some(DashStyle::Chalk), false),
            (None, true),
        ]
    );

    // Проверяем, что импортированный рисунок рендерится без паники и оставляет непустые пиксели.
    let fonts = FontLibrary::bundled_only();
    let scene = slide_scene(&doc.presentation, &doc.presentation.slides[0], &fonts, &SceneOptions::default());
    let px = rasterize_rgba(&scene, &doc.media, &fonts, 640, 360, false).unwrap();
    let drawn = px.chunks_exact(4).filter(|c| c[0] < 245 || c[1] < 245 || c[2] < 245).count();
    assert!(drawn > 200, "ожидались нарисованные штрихи на кадре, получено {drawn} пикселей");
}

#[test]
fn imports_tsd_freehand_drawing_3090_with_dot_stroke_and_animation_warning() {
    let mut raw = make_doc_header(&[100], &[]);

    raw.extend(iwa_obj(201, 3015, &pb_shape_style(None, Some(((0.1, 0.1, 0.1), 12.0, Some("kTSDSmartStrokeNamePen"))))));

    // 11: Одиночное касание Apple Pencil — вырожденный штрих 0×0.
    let dot_ps = pb_bezier_path_source(0.0, 0.0, &[(1, &[(0.0, 0.0)]), (2, &[(0.0, 0.0)])]);
    raw.extend(iwa_obj(11, 3004, &pb_shape(&pb_drawable(50.0, 60.0, 0.0, 0.0, 0.0, 3), Some(201), Some(&dot_ps))));

    // 12: fake_shape_for_empty_group — должен быть пропущен.
    raw.extend(iwa_obj(12, 3004, &pb_shape(&pb_drawable(0.0, 0.0, 100.0, 100.0, 0.0, 3), None, None)));

    // 100: TSD_FREEHAND_DRAWING (3090) с FreehandDrawingAnimationArchive (duration=2.5, should_loop=true).
    let mut anim = Vec::new();
    pb_f64(&mut anim, 1, 2.5);
    pb_varint(&mut anim, 2, 1);
    let mut fh_ext = Vec::new();
    pb_f64(&mut fh_ext, 2, 1.0);
    pb_bytes(&mut fh_ext, 3, &anim);

    let mut grp = Vec::new();
    pb_bytes(&mut grp, 1, &pb_drawable(100.0, 100.0, 200.0, 200.0, 0.0, 3));
    pb_ref(&mut grp, 2, 11);
    pb_ref(&mut grp, 2, 12);
    pb_ref(&mut grp, 3, 12); // fake_shape_for_empty_group
    pb_bytes(&mut grp, 100, &fh_ext);
    raw.extend(iwa_obj(100, 3090, &grp));

    let (doc, report) = import_keynote(&wrap_key(&raw)).unwrap();
    assert!(
        report.skipped.iter().any(|s| s.contains("автоматическое воспроизведение анимации рисунка от руки")),
        "ожидалось предупреждение о зацикленной анимации рисунка: {:?}",
        report.skipped
    );
    assert_eq!(doc.presentation.slides[0].objects.len(), 1);
    let ObjectContent::Group(g) = &doc.presentation.slides[0].objects[0].content else {
        panic!("ожидалась группа");
    };
    assert_eq!(g.objects.len(), 1);
    let dot = &g.objects[0];
    assert!((dot.frame.width - 12.0).abs() < 1e-3 && (dot.frame.height - 12.0).abs() < 1e-3);
    match &dot.content {
        ObjectContent::Shape(sh) => {
            assert_eq!(sh.geometry, ShapeGeometry::Ellipse);
            assert!(!matches!(sh.fill, Fill::None));
        }
        _ => panic!("точка должна стать круглой фигурой"),
    }
}

#[test]
fn empty_freehand_drawing_with_only_spacer_produces_no_objects_and_no_warnings() {
    let mut raw = make_doc_header(&[100], &[]);
    raw.extend(iwa_obj(15, 3004, &pb_shape(&pb_drawable(0.0, 0.0, 300.0, 200.0, 0.0, 3), None, None)));

    let mut fh_ext = Vec::new();
    pb_ref(&mut fh_ext, 1, 15);
    let mut grp = Vec::new();
    pb_bytes(&mut grp, 1, &pb_drawable(100.0, 100.0, 300.0, 200.0, 0.0, 3));
    pb_ref(&mut grp, 2, 15);
    pb_bytes(&mut grp, 100, &fh_ext);
    raw.extend(iwa_obj(100, 3008, &grp));

    let (doc, report) = import_keynote(&wrap_key(&raw)).unwrap();
    assert!(doc.presentation.slides[0].objects.is_empty());
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
}

#[test]
fn handles_patterned_stroke_nan_opacity_and_self_cycle_safely() {
    let mut raw = make_doc_header(&[100], &[]);

    // Стиль с PatternedStrokeArchive (f9, pattern_name = "Crayon") вместо SmartStrokeArchive (f7).
    let mut pat = Vec::new();
    pb_str(&mut pat, 2, "Crayon");
    let mut st = Vec::new();
    pb_bytes(&mut st, 1, &pb_color(0.2, 0.6, 0.3, 1.0));
    pb_f32(&mut st, 2, 5.0);
    pb_bytes(&mut st, 9, &pat);
    let mut props = Vec::new();
    pb_bytes(&mut props, 2, &st);
    let mut style = Vec::new();
    pb_bytes(&mut style, 11, &props);
    raw.extend(iwa_obj(201, 3015, &style));

    let ps = pb_bezier_path_source(100.0, 40.0, &[(1, &[(0.0, 0.0)]), (2, &[(50.0, 40.0)]), (2, &[(100.0, 0.0)])]);
    raw.extend(iwa_obj(11, 3004, &pb_shape(&pb_drawable(10.0, 10.0, 100.0, 40.0, 0.0, 3), Some(201), Some(&ps))));

    // NaN opacity + цикл (children включает сам id=100) + описание (f10 на DrawableArchive).
    let mut fh_ext = Vec::new();
    pb_f64(&mut fh_ext, 2, f64::NAN);

    let mut d = pb_drawable(200.0, 150.0, 120.0, 60.0, 0.0, 3);
    pb_str(&mut d, 10, "Эскиз с iPad");
    let mut grp = Vec::new();
    pb_bytes(&mut grp, 1, &d);
    pb_ref(&mut grp, 2, 100); // цикл сам на себя — должен быть безопасно проигнорирован
    pb_ref(&mut grp, 2, 11);
    pb_bytes(&mut grp, 100, &fh_ext);
    raw.extend(iwa_obj(100, 3090, &grp));

    let (doc, report) = import_keynote(&wrap_key(&raw)).unwrap();
    assert!(
        report.skipped.iter().any(|s| s.contains("дублирующие ссылки")),
        "цикл на себя должен безопасно резаться с отчётом: {:?}",
        report.skipped
    );
    assert_eq!(doc.presentation.slides[0].objects.len(), 1);
    let obj = &doc.presentation.slides[0].objects[0];
    assert!((obj.opacity - 1.0).abs() < 1e-6, "NaN opacity должен откатываться к 1.0");
    let ObjectContent::Group(g) = &obj.content else { panic!("ожидалась группа") };
    assert_eq!(g.objects.len(), 1);
    let ObjectContent::Shape(sh) = &g.objects[0].content else { panic!("ожидалась фигура") };
    assert_eq!(sh.stroke.as_ref().map(|s| s.dash), Some(DashStyle::Chalk));
}

#[test]
fn freehand_tight_bbox_and_brush_calibration_apply_only_inside_freehand() {
    let mut raw = make_doc_header(&[100, 13], &[]);
    // 201: Pencil (14 пт, полная непрозрачность)
    raw.extend(iwa_obj(201, 3015, &pb_shape_style(None, Some(((0.2, 0.2, 0.2), 14.0, Some("Pencil"))))));
    // 202: Pen (18 пт) на кубической дуге с tight bbox y=45..180 при naturalSize=(1440, 180)
    raw.extend(iwa_obj(202, 3015, &pb_shape_style(None, Some(((0.4, 0.2, 0.8), 18.0, Some("Pen"))))));
    // 203: Crayon (20 пт)
    raw.extend(iwa_obj(203, 3015, &pb_shape_style(None, Some(((0.05, 0.58, 0.53), 20.0, Some("Crayon"))))));

    let pencil_ps = pb_bezier_path_source(200.0, 20.0, &[(1, &[(0.0, 10.0)]), (2, &[(200.0, 10.0)])]);
    raw.extend(iwa_obj(11, 3004, &pb_shape(&pb_drawable(0.0, 0.0, 200.0, 20.0, 0.0, 3), Some(201), Some(&pencil_ps))));

    let arc_ps = pb_bezier_path_source(
        1440.0,
        180.0,
        &[(1, &[(0.0, 180.0)]), (4, &[(480.0, 0.0), (960.0, 0.0), (1440.0, 180.0)])],
    );
    raw.extend(iwa_obj(12, 3004, &pb_shape(&pb_drawable(40.0, 30.0, 1440.0, 180.0, 0.0, 3), Some(202), Some(&arc_ps))));
    raw.extend(iwa_obj(14, 3004, &pb_shape(&pb_drawable(40.0, 60.0, 200.0, 20.0, 0.0, 3), Some(203), Some(&pencil_ps))));

    // 13: Обычная линия с тем же стилем Pencil ВНЕ рисунка от руки — толщина не должна меняться!
    raw.extend(iwa_obj(13, 3004, &pb_shape(&pb_drawable(100.0, 50.0, 200.0, 20.0, 0.0, 3), Some(201), Some(&pencil_ps))));

    let mut fh_ext = Vec::new();
    pb_f64(&mut fh_ext, 2, 1.0);
    let mut grp = Vec::new();
    pb_bytes(&mut grp, 1, &pb_drawable(200.0, 720.0, 1520.0, 260.0, 0.0, 3));
    pb_ref(&mut grp, 2, 11);
    pb_ref(&mut grp, 2, 12);
    pb_ref(&mut grp, 2, 14);
    pb_bytes(&mut grp, 100, &fh_ext);
    raw.extend(iwa_obj(100, 3008, &grp));

    let (doc, _) = import_keynote(&wrap_key(&raw)).unwrap();
    assert_eq!(doc.presentation.slides[0].objects.len(), 2);

    // 1) Внутри рисунка от руки: Pencil тоньше с полной плотностью графита, Pen и Crayon откалиброваны, дуга на все 180 пт.
    let ObjectContent::Group(g) = &doc.presentation.slides[0].objects[0].content else {
        panic!("ожидалась группа");
    };
    let ObjectContent::Shape(pencil) = &g.objects[0].content else { panic!("ожидался штрих") };
    let pst = pencil.stroke.as_ref().unwrap();
    assert_eq!(pst.dash, DashStyle::Chalk);
    assert!((pst.width - 14.0 * 0.92).abs() < 0.1, "width={}", pst.width);
    assert_eq!(pst.color.a, 255, "карандаш сохраняет тёмную плотность графита");

    let ObjectContent::Shape(arc) = &g.objects[1].content else { panic!("ожидалась дуга") };
    assert!((arc.stroke.as_ref().unwrap().width - 18.0 * 0.68).abs() < 0.1);
    match arc.geometry {
        ShapeGeometry::Line { bend: Some(b), .. } => {
            assert!((b - 180.0).abs() < 1.0, "дуга должна растягиваться по tight bbox на всю высоту 180 пт, получено bend={b}");
        }
        ref other => panic!("ожидалась изогнутая линия, получено {other:?}"),
    }

    let ObjectContent::Shape(crayon) = &g.objects[2].content else { panic!("ожидался мелок") };
    assert!((crayon.stroke.as_ref().unwrap().width - 20.0 * 0.96).abs() < 0.1);

    // 2) Вне рисунка от руки: обычная линия сохраняет точную толщину из файла Keynote (14.0 пт).
    let ObjectContent::Shape(plain) = &doc.presentation.slides[0].objects[1].content else {
        panic!("ожидалась обычная линия");
    };
    let plain_st = plain.stroke.as_ref().unwrap();
    assert!((plain_st.width - 14.0).abs() < 1e-4, "вне рисунка толщина должна быть 14.0, получено {}", plain_st.width);
    assert_eq!(plain_st.color.a, 255);
}
