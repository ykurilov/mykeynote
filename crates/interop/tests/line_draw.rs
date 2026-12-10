//! Интеграционные тесты «Прорисовки линии» (Line Draw, Keynote 14.5):
//! PPTX-экспорт (замена «Растворением» + предупреждение), покадровый рендер фильма и импорт `.key`.
mod common;

use std::io::Write;
use std::sync::Arc;

use common::*;
use mk_interop::movie::timeline::{plan_movie_timeline, SegmentKind};
use mk_interop::movie::{MovieCodec, MovieFrameRate, MovieOptions, MoviePlayback, MovieResolution, SceneFrameCache, SlideRange};
use mk_interop::{export_pptx_with_report, import_keynote};
use mk_model::*;
use mk_render::FontLibrary;
use mk_themes::{default_theme, new_presentation};

fn line_draw_doc(phase: BuildPhase, direction: LineDrawDirection, include_endpoints: bool) -> (Document, usize) {
    let mut doc = sample_document();
    let mut slide = Slide::new("blank".into());
    slide.background = Some(Fill::solid(Color::WHITE));
    let mut line = SlideObject::shape(
        Frame::new(200.0, 400.0, 1000.0, 10.0),
        ShapeGeometry::Line {
            arrow_start: false,
            arrow_end: true,
            bend: None,
            start_head: Some(LineEnd::None),
            end_head: Some(LineEnd::Arrow),
            elbow: None,
            connector: false,
            offsets: [0.0, 0.0],
        },
        Fill::None,
    );
    if let ObjectContent::Shape(sh) = &mut line.content {
        sh.stroke = Some(Stroke { color: Color::rgb(0, 122, 255), width: 8.0, dash: DashStyle::Solid });
    }
    slide.builds = vec![Build {
        id: BuildId::random(),
        object: line.id.clone(),
        phase,
        duration_ms: 2000,
        effect: BuildEffect::LineDraw { direction, include_endpoints, acceleration: Acceleration::EaseInOut },
        trigger: BuildTrigger::OnClick,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    }];
    slide.objects.push(line);
    doc.presentation.slides.push(Arc::new(slide));
    let n = doc.presentation.slides.len();
    (doc, n)
}

#[test]
fn pptx_replaces_line_draw_with_dissolve_and_warns() {
    let (doc, n) = line_draw_doc(BuildPhase::In, LineDrawDirection::StartToEnd, true);
    let (bytes, report) = export_pptx_with_report(&doc).unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut zip.by_name(&format!("ppt/slides/slide{n}.xml")).unwrap(), &mut xml).unwrap();
    assert!(xml.contains(r#"presetID="10""#), "в PPTX «Прорисовка линии» заменяется «Растворением»");
    assert!(
        report.warnings.iter().any(|w| w.ends_with("Анимация «Прорисовка линии» в PowerPoint заменена «Растворением».")),
        "ожидалось предупреждение о замене, получено: {:?}",
        report.warnings
    );
}

#[test]
fn movie_timeline_and_frames_animate_line_draw_smoothly() {
    let mut p = new_presentation(default_theme());
    let mut slide = Slide::new(LayoutId("blank".into()));
    slide.id = SlideId("s-ld".into());
    slide.background = Some(Fill::solid(Color::WHITE));
    let mut line = SlideObject::shape(
        Frame::new(200.0, 500.0, 1200.0, 20.0),
        ShapeGeometry::Line {
            arrow_start: false,
            arrow_end: true,
            bend: None,
            start_head: Some(LineEnd::None),
            end_head: Some(LineEnd::Arrow),
            elbow: None,
            connector: false,
            offsets: [0.0, 0.0],
        },
        Fill::None,
    );
    if let ObjectContent::Shape(sh) = &mut line.content {
        sh.stroke = Some(Stroke { color: Color::rgb(0, 122, 255), width: 10.0, dash: DashStyle::Solid });
    }
    let id = line.id.clone();
    slide.objects.push(line);
    slide.builds.push(Build {
        id: BuildId("b-in".into()),
        object: id.clone(),
        phase: BuildPhase::In,
        effect: BuildEffect::LineDraw {
            direction: LineDrawDirection::StartToEnd,
            include_endpoints: true,
            acceleration: Acceleration::EaseInOut,
        },
        trigger: BuildTrigger::OnClick,
        duration_ms: 2000,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    });
    p.slides = vec![Arc::new(slide)];

    let doc = Document { presentation: p, media: MediaLibrary::default() };
    let opts = MovieOptions {
        playback: MoviePlayback::SelfPlaying { slide_delay_s: 0.5, build_delay_s: 0.2 },
        slides: SlideRange::All,
        resolution: MovieResolution::Custom { width: 640, height: 360 },
        frame_rate: MovieFrameRate::Fps30,
        codec: MovieCodec::H264,
        ..MovieOptions::default()
    };
    let tl = plan_movie_timeline(&doc, &opts).unwrap();
    let ld_seg = tl.segments.iter().find_map(|s| match &s.kind {
        SegmentKind::LineDrawBuild { base_key, items } => Some((*base_key, items.clone())),
        _ => None,
    });
    let (base_key, items) = ld_seg.expect("в таймлайне фильма должен быть сегмент LineDrawBuild");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].object, id);

    let fonts = FontLibrary::bundled_only();
    let mut cache = SceneFrameCache::new(&doc, &fonts, &tl, 640, 360, false).unwrap();

    let mut f0 = Vec::new();
    let mut f50 = Vec::new();
    let mut f100 = Vec::new();
    cache.render_line_draw_frame(base_key, &items, 0.0, &mut f0).unwrap();
    cache.render_line_draw_frame(base_key, &items, 1000.0, &mut f50).unwrap();
    cache.render_line_draw_frame(base_key, &items, 2000.0, &mut f100).unwrap();

    let non_white = |buf: &[u8]| buf.chunks_exact(4).filter(|px| px[0] < 245 || px[1] < 245 || px[2] < 245).count();
    let c0 = non_white(&f0);
    let c50 = non_white(&f50);
    let c100 = non_white(&f100);
    assert!(c0 < c50 && c50 < c100, "линия должна расти по кадрам: 0%={c0}, 50%={c50}, 100%={c100}");
}

// --- Синтетический импорт `.key` с LineDrawForLine (f30=0/1, f13=3) и LineDraw ---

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

#[test]
fn keynote_import_reads_line_draw_for_line_and_shape() {
    // 1 = DocumentArchive (type 1) -> show = 2
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);

    // 2 = ShowArchive (type 2): inline tree (f3) + size (f4)
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, 1920.0);
    pb_f32(&mut sz, 2, 1080.0);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 4); // slide node 4
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    pb_bytes(&mut show, 4, &sz);

    // 4 = SlideNodeArchive (type 4) -> slide 5
    let mut snode = Vec::new();
    pb_ref(&mut snode, 2, 5);
    pb_varint(&mut snode, 21, 1);

    // 5 = SlideArchive (type 5) with 2 drawables (10 = shape, 11 = line) and 2 builds (20, 21)
    let mut slide = Vec::new();
    pb_ref(&mut slide, 2, 20);
    pb_ref(&mut slide, 2, 21);
    pb_ref(&mut slide, 7, 10);
    pb_ref(&mut slide, 7, 11);
    pb_varint(&mut slide, 19, 1); // inDocument

    // Geometry helper (TSD.GeometryArchive)
    let mk_geom = |x: f32, y: f32, w: f32, h: f32| {
        let mut pos = Vec::new();
        pb_f32(&mut pos, 1, x);
        pb_f32(&mut pos, 2, y);
        let mut size = Vec::new();
        pb_f32(&mut size, 1, w);
        pb_f32(&mut size, 2, h);
        let mut g = Vec::new();
        pb_bytes(&mut g, 1, &pos);
        pb_bytes(&mut g, 2, &size);
        g
    };
    let mk_shape = |x: f32, y: f32, w: f32, h: f32| {
        let mut d = Vec::new();
        pb_bytes(&mut d, 1, &mk_geom(x, y, w, h));
        let mut sh = Vec::new();
        pb_bytes(&mut sh, 1, &d);
        sh
    };
    let shape_payload = mk_shape(100.0, 100.0, 300.0, 200.0);
    let line_payload = mk_shape(100.0, 400.0, 500.0, 20.0);

    // Build 20: Shape -> com.apple.iWork.Keynote.LineDraw, dir=31 (CW), f30=1, f13=3 (EaseInOut), duration=2.0
    let mut anim20 = Vec::new();
    pb_str(&mut anim20, 1, "in");
    pb_str(&mut anim20, 2, "com.apple.iWork.Keynote.LineDraw");
    pb_f64(&mut anim20, 3, 2.0);
    pb_varint(&mut anim20, 4, 31); // Clockwise
    let mut attr20 = Vec::new();
    pb_varint(&mut attr20, 13, 3); // EaseInOut
    pb_bytes(&mut attr20, 18, &anim20);
    pb_varint(&mut attr20, 30, 1); // includeEndpoints = true
    let mut b20 = Vec::new();
    pb_ref(&mut b20, 1, 10);
    pb_bytes(&mut b20, 4, &attr20);

    // Build 21: Line -> com.apple.iWork.Keynote.LineDrawForLine, dir=41 (FromCenter), f30=0 (OFF), f13=1 (EaseIn), duration=2.5
    let mut anim21 = Vec::new();
    pb_str(&mut anim21, 1, "in");
    pb_str(&mut anim21, 2, "com.apple.iWork.Keynote.LineDrawForLine");
    pb_f64(&mut anim21, 3, 2.5);
    pb_varint(&mut anim21, 4, 41); // FromCenter
    let mut attr21 = Vec::new();
    pb_varint(&mut attr21, 13, 1); // EaseIn
    pb_bytes(&mut attr21, 18, &anim21);
    pb_varint(&mut attr21, 30, 0); // includeEndpoints = false
    let mut b21 = Vec::new();
    pb_ref(&mut b21, 1, 11);
    pb_bytes(&mut b21, 4, &attr21);

    let mut raw = Vec::new();
    raw.extend(iwa_obj(1, 1, &doc));
    raw.extend(iwa_obj(2, 2, &show));
    raw.extend(iwa_obj(4, 4, &snode));
    raw.extend(iwa_obj(5, 5, &slide));
    raw.extend(iwa_obj(10, 3004, &shape_payload)); // TSD.ShapeArchive = 3004
    raw.extend(iwa_obj(11, 3004, &line_payload));
    raw.extend(iwa_obj(20, 8, &b20)); // KN.BuildArchive = 8
    raw.extend(iwa_obj(21, 8, &b21));

    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        zw.start_file("Index/Document.iwa", zip::write::SimpleFileOptions::default()).unwrap();
        zw.write_all(&pack_iwa(&raw)).unwrap();
        zw.finish().unwrap();
    }

    let (imported, _report) = import_keynote(&buf.into_inner()).unwrap();
    let builds = &imported.presentation.slides[0].builds;
    assert_eq!(builds.len(), 2, "ожидались 2 сборки LineDraw, получено: {builds:?}");
    assert_eq!(
        builds[0].effect,
        BuildEffect::LineDraw {
            direction: LineDrawDirection::Clockwise,
            include_endpoints: true,
            acceleration: Acceleration::EaseInOut,
        }
    );
    assert_eq!(builds[0].duration_ms, 2000);
    assert_eq!(
        builds[1].effect,
        BuildEffect::LineDraw {
            direction: LineDrawDirection::FromCenter,
            include_endpoints: false,
            acceleration: Acceleration::EaseIn,
        }
    );
    assert_eq!(builds[1].duration_ms, 2500);
}

#[test]
fn keynote_import_none_line_end_with_empty_path_stays_none() {
    // Keynote 14.5 пишет в TSD.LineEndArchive для отсутствующего наконечника
    // пустой TSP.Path (f1) + identifier = "none" (f5). Такой конец должен
    // оставаться LineEnd::None, а не превращаться в лишнюю стрелку.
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
    pb_ref(&mut slide, 7, 11);
    pb_varint(&mut slide, 19, 1);

    // Стиль линии 12: head_line_end = none (с f1=пустой Path), tail_line_end = simple arrow.
    let mut head_none = Vec::new();
    pb_bytes(&mut head_none, 1, &[]); // пустой TSP.Path, как сохраняет Keynote
    pb_varint(&mut head_none, 4, 1); // is_filled = true
    pb_str(&mut head_none, 5, "none");

    let mut tail_arrow = Vec::new();
    pb_bytes(&mut tail_arrow, 1, &[]);
    pb_varint(&mut tail_arrow, 4, 1);
    pb_str(&mut tail_arrow, 5, "simple arrow");

    let mut sp = Vec::new();
    pb_bytes(&mut sp, 6, &head_none);
    pb_bytes(&mut sp, 7, &tail_arrow);
    let mut style = Vec::new();
    pb_bytes(&mut style, 11, &sp);

    // Геометрия линии (TSD.PointPathSourceArchive: type=0, point=(300,200), size=(300,200))
    let mut pos = Vec::new();
    pb_f32(&mut pos, 1, 800.0);
    pb_f32(&mut pos, 2, 400.0);
    let mut gsz = Vec::new();
    pb_f32(&mut gsz, 1, 300.0);
    pb_f32(&mut gsz, 2, 200.0);
    let mut geom = Vec::new();
    pb_bytes(&mut geom, 1, &pos);
    pb_bytes(&mut geom, 2, &gsz);
    let mut drawable = Vec::new();
    pb_bytes(&mut drawable, 1, &geom);

    // TSP.Path с двумя точками (MoveTo 0,200 -> LineTo 300,0) в BezierPathSourceArchive (f3 -> f1)
    let mk_pt = |x: f32, y: f32| {
        let mut p = Vec::new();
        pb_f32(&mut p, 1, x);
        pb_f32(&mut p, 2, y);
        p
    };
    let mut el1 = Vec::new();
    pb_varint(&mut el1, 1, 1); // MoveTo
    pb_bytes(&mut el1, 2, &mk_pt(0.0, 200.0));
    let mut el2 = Vec::new();
    pb_varint(&mut el2, 1, 2); // LineTo
    pb_bytes(&mut el2, 2, &mk_pt(300.0, 0.0));
    let mut tsp_path = Vec::new();
    pb_bytes(&mut tsp_path, 1, &el1);
    pb_bytes(&mut tsp_path, 1, &el2);
    let mut bez = Vec::new();
    pb_bytes(&mut bez, 2, &gsz);
    pb_bytes(&mut bez, 3, &tsp_path);
    let mut ps = Vec::new();
    pb_bytes(&mut ps, 5, &bez);

    let mut line_shape = Vec::new();
    pb_bytes(&mut line_shape, 1, &drawable);
    pb_ref(&mut line_shape, 2, 12);
    pb_bytes(&mut line_shape, 3, &ps);

    let mut raw = Vec::new();
    raw.extend(iwa_obj(1, 1, &doc));
    raw.extend(iwa_obj(2, 2, &show));
    raw.extend(iwa_obj(4, 4, &snode));
    raw.extend(iwa_obj(5, 5, &slide));
    raw.extend(iwa_obj(11, 3004, &line_shape));
    raw.extend(iwa_obj(12, 3015, &style));

    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        zw.start_file("Index/Document.iwa", zip::write::SimpleFileOptions::default()).unwrap();
        zw.write_all(&pack_iwa(&raw)).unwrap();
        zw.finish().unwrap();
    }

    let (imported, _report) = import_keynote(&buf.into_inner()).unwrap();
    let ObjectContent::Shape(sh) = &imported.presentation.slides[0].objects[0].content else {
        panic!("ожидалась линия");
    };
    assert_eq!(
        sh.geometry.line_ends(),
        Some((LineEnd::None, LineEnd::Arrow)),
        "начальный конец с identifier=\"none\" и пустым path не должен становиться стрелкой"
    );
}

fn pb_f32(out: &mut Vec<u8>, field: u32, v: f32) {
    push_varint(out, ((field as u64) << 3) | 5);
    out.extend_from_slice(&v.to_le_bytes());
}
