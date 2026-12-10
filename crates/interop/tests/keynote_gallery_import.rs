//! Импорт «Галереи изображений» Keynote 14.5 (.key): кадры, подписи, описания кадров, видимый кадр,
//! эффект смены кадра и сборки «Действие» (каждая смена кадра — свой шаг, как в «Порядке сборок»).
//! Числа и структура сверены с файлом, сохранённым Keynote 14.5; ресурсы Apple не используются.

use std::io::Write;

use mk_interop::import_keynote;
use mk_model::{
    BuildEffect, BuildPhase, BuildTrigger, Direction, GalleryDirection, GalleryTransition, ObjectContent,
};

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
    push_varint(out, (u64::from(field) << 3) | 0);
    push_varint(out, v);
}

fn pb_f32(out: &mut Vec<u8>, field: u32, v: f32) {
    push_varint(out, (u64::from(field) << 3) | 5);
    out.extend_from_slice(&v.to_le_bytes());
}

fn pb_f64(out: &mut Vec<u8>, field: u32, v: f64) {
    push_varint(out, (u64::from(field) << 3) | 1);
    out.extend_from_slice(&v.to_le_bytes());
}

fn pb_bytes(out: &mut Vec<u8>, field: u32, data: &[u8]) {
    push_varint(out, (u64::from(field) << 3) | 2);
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

fn pb_packed(out: &mut Vec<u8>, field: u32, vals: &[u64]) {
    let mut p = Vec::new();
    for &v in vals {
        push_varint(&mut p, v);
    }
    pb_bytes(out, field, &p);
}

/// Объект IWA: основная запись и (необязательно) заплатки `(diff_field_path, diff_read_version, payload)`.
fn iwa_object_with_diffs(id: u64, msg_type: u32, payload: &[u8], diffs: &[(u32, Option<&[u64]>, Vec<u8>)]) -> Vec<u8> {
    let mut archive_info = Vec::new();
    pb_varint(&mut archive_info, 1, id);
    let mut mi = Vec::new();
    pb_varint(&mut mi, 1, u64::from(msg_type));
    pb_varint(&mut mi, 3, payload.len() as u64);
    pb_bytes(&mut archive_info, 2, &mi);
    for (path, read_version, patch) in diffs {
        let mut mi = Vec::new();
        pb_varint(&mut mi, 1, 0);
        pb_varint(&mut mi, 3, patch.len() as u64);
        pb_varint(&mut mi, 7, 0);
        let mut fp = Vec::new();
        pb_packed(&mut fp, 1, &[u64::from(*path)]);
        pb_bytes(&mut mi, 9, &fp);
        if let Some(v) = read_version {
            pb_packed(&mut mi, 11, v);
        }
        pb_bytes(&mut archive_info, 2, &mi);
    }
    let mut seg = Vec::new();
    push_varint(&mut seg, archive_info.len() as u64);
    seg.extend_from_slice(&archive_info);
    seg.extend_from_slice(payload);
    for (_, _, patch) in diffs {
        seg.extend_from_slice(patch);
    }
    seg
}

fn iwa_object(id: u64, msg_type: u32, payload: &[u8]) -> Vec<u8> {
    iwa_object_with_diffs(id, msg_type, payload, &[])
}

fn pack_iwa(uncompressed: &[u8]) -> Vec<u8> {
    let comp = snap::raw::Encoder::new().compress_vec(uncompressed).unwrap();
    let len = comp.len();
    let mut out = vec![0x00, (len & 0xff) as u8, ((len >> 8) & 0xff) as u8, ((len >> 16) & 0xff) as u8];
    out.extend_from_slice(&comp);
    out
}

fn zip_files(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, data) in entries {
            zw.start_file(*name, opts).unwrap();
            zw.write_all(data).unwrap();
        }
        zw.finish().unwrap();
    }
    buf.into_inner()
}

fn png(rgb: [u8; 3]) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(4, 3, image::Rgba([rgb[0], rgb[1], rgb[2], 255]));
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img).write_to(&mut buf, image::ImageFormat::Png).unwrap();
    buf.into_inner()
}

fn pb_data_info(out: &mut Vec<u8>, id: u64, preferred: &str, stored: &str) {
    let mut di = Vec::new();
    pb_varint(&mut di, 1, id);
    pb_str(&mut di, 3, preferred);
    pb_str(&mut di, 4, stored);
    pb_bytes(out, 4, &di);
}

fn storage(text: &str) -> Vec<u8> {
    let mut st = Vec::new();
    if !text.is_empty() {
        pb_str(&mut st, 3, text);
    }
    st
}

/// `DrawableArchive` галереи: рамка и ссылка на подпись (`11`).
fn gallery_drawable(x: f32, y: f32, w: f32, h: f32, caption_ref: u64) -> Vec<u8> {
    let mut pos = Vec::new();
    pb_f32(&mut pos, 1, x);
    pb_f32(&mut pos, 2, y);
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, w);
    pb_f32(&mut sz, 2, h);
    let mut g = Vec::new();
    pb_bytes(&mut g, 1, &pos);
    pb_bytes(&mut g, 2, &sz);
    pb_varint(&mut g, 3, 3);
    let mut d = Vec::new();
    pb_bytes(&mut d, 1, &g);
    pb_ref(&mut d, 11, caption_ref);
    d
}

/// `TSA.GalleryItem` (623): картинка (`3`), подпись (`8`), описание (`9`).
fn gallery_item(data_id: u64, caption_storage: Option<u64>, description: &str) -> Vec<u8> {
    let mut it = Vec::new();
    pb_ref(&mut it, 3, data_id);
    if let Some(sid) = caption_storage {
        pb_ref(&mut it, 8, sid);
    }
    if !description.is_empty() {
        pb_str(&mut it, 9, description);
    }
    it
}

/// `TSD.ImageArchive` (3005) c `TSA.GalleryInfo` (200): видимый кадр — `shown_data`.
fn gallery_image(drawable: &[u8], shown_data: u64, items: &[u64], caption_mode: u32, shared_caption: Option<u64>) -> Vec<u8> {
    let mut info = Vec::new();
    for &it in items {
        pb_ref(&mut info, 1, it);
    }
    pb_varint(&mut info, 2, u64::from(caption_mode));
    if let Some(sid) = shared_caption {
        pb_ref(&mut info, 3, sid);
    }
    let mut img = Vec::new();
    pb_bytes(&mut img, 1, drawable);
    pb_ref(&mut img, 11, shown_data);
    pb_bytes(&mut img, 200, &info);
    img
}

/// `KN.BuildArchive` (8) смены кадра галереи: «Content» + `apple:gallery-*`, направление (`18.4`),
/// дистанция «Выцветания и перемещения» (`custom_travel_distance`, `4.35`, доля 0..1).
fn gallery_build(target: u64, effect: &str, duration_s: f64, direction: Option<u32>, distance: Option<f64>) -> Vec<u8> {
    let mut anim = Vec::new();
    pb_str(&mut anim, 1, "Content");
    pb_str(&mut anim, 2, effect);
    pb_f64(&mut anim, 3, duration_s);
    if let Some(d) = direction {
        pb_varint(&mut anim, 4, u64::from(d));
    }
    pb_f64(&mut anim, 5, 0.0);
    let mut attrs = Vec::new();
    pb_varint(&mut attrs, 4, 1);
    pb_bytes(&mut attrs, 18, &anim);
    if let Some(d) = distance {
        pb_f64(&mut attrs, 35, d);
    }
    let mut b = Vec::new();
    pb_ref(&mut b, 1, target);
    pb_str(&mut b, 2, "All at Once");
    pb_bytes(&mut b, 4, &attrs);
    b
}

/// `KN.BuildChunkArchive` (153): шаг `step` сборки `build`.
fn chunk(build: u64, step: u64, delay_s: f64, automatic: bool) -> Vec<u8> {
    let mut ch = Vec::new();
    pb_ref(&mut ch, 1, build);
    pb_f64(&mut ch, 3, delay_s);
    pb_f64(&mut ch, 4, 0.5);
    pb_varint(&mut ch, 5, u64::from(automatic));
    pb_varint(&mut ch, 6, 1);
    let mut cid = Vec::new();
    pb_varint(&mut cid, 2, step);
    pb_bytes(&mut ch, 7, &cid);
    ch
}

struct Sample {
    key: Vec<u8>,
    pngs: [Vec<u8>; 3],
}

/// Слайд 1: галерея A (3 кадра, своя подпись у каждого, видим 2-й, «Выцветание и перемещение»
/// слева направо 1,25 с, 40 %; шаг 1 — по щелчку, шаг 2 — после предыдущего через 0,7 с;
/// заплатка Keynote для старых версий подменяет эффект на «Наплыв»).
/// Слайд 2: галерея B (2 кадра, единая подпись, «Смещение внутрь» справа налево 0,8 с),
/// галерея C (2 кадра, подпись выключена, без сборок).
/// Слайд 3: галерея D (подпись «нет» при объекте подписи 633, повторённая картинка).
fn sample() -> Sample {
    let pngs = [png([220, 40, 40]), png([40, 160, 60]), png([40, 90, 220])];
    let mut meta = Vec::new();
    pb_data_info(&mut meta, 21, "red.png", "red-21.png");
    pb_data_info(&mut meta, 22, "green.png", "green-22.png");
    pb_data_info(&mut meta, 23, "blue.png", "blue-23.png");

    let mut s = Vec::new();
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    pb_ref(&mut tree, 2, 11);
    pb_ref(&mut tree, 2, 12);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(3, 11006, &meta));
    for (node, slide) in [(10u64, 100u64), (11, 101), (12, 102)] {
        let mut n = Vec::new();
        pb_ref(&mut n, 2, slide);
        pb_varint(&mut n, 21, 1);
        s.extend_from_slice(&iwa_object(node, 4, &n));
    }

    // Подпись галереи включает режим подписи (`GalleryInfo.caption_mode` ≠ 0), а не объект подписи:
    // Keynote 14.5 и у галереи с подписью держит в `DrawableArchive.caption` пустую заглушку 3097.
    let mut cap = Vec::new();
    let mut si = Vec::new();
    let mut sh = Vec::new();
    let mut d = Vec::new();
    let mut g = Vec::new();
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, 200.0);
    pb_f32(&mut sz, 2, 30.0);
    pb_bytes(&mut g, 2, &sz);
    pb_bytes(&mut d, 1, &g);
    pb_bytes(&mut sh, 1, &d);
    pb_bytes(&mut si, 1, &sh);
    pb_ref(&mut si, 2, 700);
    pb_bytes(&mut cap, 1, &si);
    pb_varint(&mut cap, 3, 1);
    s.extend_from_slice(&iwa_object(700, 2001, &storage("")));
    s.extend_from_slice(&iwa_object(601, 633, &cap));
    s.extend_from_slice(&iwa_object(602, 633, &cap));
    s.extend_from_slice(&iwa_object(603, 3097, &[]));

    s.extend_from_slice(&iwa_object(711, 2001, &storage("Красный закат")));
    s.extend_from_slice(&iwa_object(712, 2001, &storage("Зелёный лес")));
    s.extend_from_slice(&iwa_object(713, 2001, &storage("")));
    s.extend_from_slice(&iwa_object(714, 2001, &storage("Общая подпись")));

    // Галерея A (id 200).
    s.extend_from_slice(&iwa_object(301, 623, &gallery_item(21, Some(711), "")));
    s.extend_from_slice(&iwa_object(302, 623, &gallery_item(22, Some(712), "Лес у реки")));
    s.extend_from_slice(&iwa_object(303, 623, &gallery_item(23, Some(713), "")));
    let a_draw = gallery_drawable(100.0, 80.0, 640.0, 360.0, 603);
    s.extend_from_slice(&iwa_object(200, 3005, &gallery_image(&a_draw, 22, &[301, 302, 303], 1, None)));

    // Галерея B (id 210) и C (id 220).
    s.extend_from_slice(&iwa_object(311, 623, &gallery_item(21, None, "")));
    s.extend_from_slice(&iwa_object(312, 623, &gallery_item(23, None, "")));
    let b_draw = gallery_drawable(40.0, 40.0, 400.0, 300.0, 602);
    s.extend_from_slice(&iwa_object(210, 3005, &gallery_image(&b_draw, 21, &[311, 312], 2, Some(714))));
    s.extend_from_slice(&iwa_object(321, 623, &gallery_item(22, None, "")));
    s.extend_from_slice(&iwa_object(322, 623, &gallery_item(23, None, "")));
    let c_draw = gallery_drawable(500.0, 40.0, 400.0, 300.0, 603);
    s.extend_from_slice(&iwa_object(220, 3005, &gallery_image(&c_draw, 23, &[321, 322], 0, None)));

    // Сборки слайда 1: одна сборка, два шага; заплатка для старых Keynote («Наплыв»).
    let mut old_reader_anim = Vec::new();
    pb_str(&mut old_reader_anim, 2, "apple:gallery-dissolve");
    let mut old_reader_patch = Vec::new();
    pb_bytes(&mut old_reader_patch, 18, &old_reader_anim);
    s.extend_from_slice(&iwa_object_with_diffs(
        400,
        8,
        &gallery_build(200, "apple:gallery-fade-and-move", 1.25, Some(11), Some(0.4)),
        &[(4, Some(&[2, 0, 25]), old_reader_patch)],
    ));
    s.extend_from_slice(&iwa_object(501, 153, &chunk(400, 1, 0.0, false)));
    s.extend_from_slice(&iwa_object(502, 153, &chunk(400, 2, 0.7, true)));
    let mut sl1 = Vec::new();
    pb_ref(&mut sl1, 2, 400);
    pb_ref(&mut sl1, 7, 200);
    pb_ref(&mut sl1, 42, 200);
    pb_ref(&mut sl1, 43, 501);
    pb_ref(&mut sl1, 43, 502);
    s.extend_from_slice(&iwa_object(100, 5, &sl1));

    // Сборка слайда 2: «Смещение внутрь», направление по умолчанию (поле не записано).
    s.extend_from_slice(&iwa_object(410, 8, &gallery_build(210, "apple:gallery-move", 0.8, None, None)));
    s.extend_from_slice(&iwa_object(511, 153, &chunk(410, 1, 0.0, false)));
    let mut sl2 = Vec::new();
    pb_ref(&mut sl2, 2, 410);
    for id in [210u64, 220] {
        pb_ref(&mut sl2, 7, id);
        pb_ref(&mut sl2, 42, id);
    }
    pb_ref(&mut sl2, 43, 511);
    s.extend_from_slice(&iwa_object(101, 5, &sl2));

    // Слайд 3: галерея D (id 230) — режим подписи 0 («нет») при включённой подписи 633
    // и повторённая картинка: видимый кадр (data 21) — первый из совпавших.
    s.extend_from_slice(&iwa_object(331, 623, &gallery_item(21, Some(711), "")));
    s.extend_from_slice(&iwa_object(332, 623, &gallery_item(22, Some(712), "")));
    s.extend_from_slice(&iwa_object(333, 623, &gallery_item(21, None, "")));
    let d_draw = gallery_drawable(60.0, 60.0, 400.0, 300.0, 601);
    s.extend_from_slice(&iwa_object(230, 3005, &gallery_image(&d_draw, 21, &[331, 332, 333], 0, Some(714))));
    let mut sl3 = Vec::new();
    pb_ref(&mut sl3, 7, 230);
    pb_ref(&mut sl3, 42, 230);
    s.extend_from_slice(&iwa_object(102, 5, &sl3));

    let key = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&s)),
        ("Data/red-21.png", &pngs[0]),
        ("Data/green-22.png", &pngs[1]),
        ("Data/blue-23.png", &pngs[2]),
    ]);
    Sample { key, pngs }
}

#[test]
fn imports_gallery_frames_captions_description_and_current_frame() {
    let sm = sample();
    let (imported, report) = import_keynote(&sm.key).unwrap();
    let slide = &imported.presentation.slides[0];
    assert_eq!(slide.objects.len(), 1);
    let obj = &slide.objects[0];
    let ObjectContent::Gallery(g) = &obj.content else { panic!("ожидали галерею, а не {:?}", obj.content) };

    assert_eq!(g.images.len(), 3);
    for (img, bytes) in g.images.iter().zip(&sm.pngs) {
        assert_eq!(imported.media.get(&img.media).unwrap().bytes.as_ref(), bytes.as_slice());
    }
    let names: Vec<_> = g.images.iter().map(|i| i.file_name.as_deref()).collect();
    assert_eq!(names, [Some("red.png"), Some("green.png"), Some("blue.png")]);
    assert_eq!(g.current, 1, "видимый кадр — второй");
    assert!(g.caption_per_image);
    assert_eq!(g.images[1].description, "Лес у реки");

    // Видимый кадр держит подпись в `obj.caption`; остальные — у себя.
    assert_eq!(obj.caption.as_ref().map(|c| c.body.text()), Some("Зелёный лес".into()));
    assert_eq!(g.images[0].caption.as_ref().map(|c| c.body.text()), Some("Красный закат".into()));
    assert!(g.images[2].caption.is_none(), "пустая подпись кадра — нет подписи");

    assert!((obj.frame.x - 100.0).abs() < 0.01 && (obj.frame.width - 640.0).abs() < 0.01);
    assert!(obj.lock_aspect);
    assert!(
        !report.skipped.iter().any(|s| s.contains("галере") || s.contains("воспроизведения")),
        "галерея перенесена без потерь: {:?}",
        report.skipped
    );
}

#[test]
fn imports_gallery_transition_and_one_build_per_frame_change() {
    let (imported, _) = import_keynote(&sample().key).unwrap();
    let slide = &imported.presentation.slides[0];
    let obj = &slide.objects[0];
    let ObjectContent::Gallery(g) = &obj.content else { panic!("ожидали галерею") };

    // Заплатка для старых версий Keynote («Наплыв») не накладывается: эффект — из основной записи.
    assert_eq!(
        g.transition,
        GalleryTransition::FadeAndMove { duration_ms: 1250, direction: GalleryDirection::Right, travel_distance: 40.0 }
    );

    assert_eq!(slide.builds.len(), 2, "две смены кадра — две строки: {:?}", slide.builds);
    for b in &slide.builds {
        assert_eq!(b.object, obj.id);
        assert_eq!(b.phase, BuildPhase::Action);
        assert_eq!(b.effect, BuildEffect::FadeAndMove { direction: Direction::Right });
        assert_eq!(b.duration_ms, 1250);
    }
    assert_eq!(slide.builds[0].trigger, BuildTrigger::OnClick);
    assert_eq!(slide.builds[1].trigger, BuildTrigger::AfterPrevious { delay_ms: 700 });
}

#[test]
fn imports_shared_caption_move_in_default_direction_and_gallery_without_builds() {
    let (imported, _) = import_keynote(&sample().key).unwrap();
    let slide = &imported.presentation.slides[1];
    assert_eq!(slide.objects.len(), 2);

    let b = &slide.objects[0];
    let ObjectContent::Gallery(gb) = &b.content else { panic!("ожидали галерею B") };
    assert!(!gb.caption_per_image, "единая подпись");
    assert_eq!(b.caption.as_ref().map(|c| c.body.text()), Some("Общая подпись".into()));
    assert!(gb.images.iter().all(|i| i.caption.is_none()));
    assert_eq!(gb.current, 0);
    assert_eq!(gb.transition, GalleryTransition::MoveIn { duration_ms: 800, direction: GalleryDirection::Left });
    assert_eq!(slide.builds.len(), 1);
    assert_eq!(slide.builds[0].effect, BuildEffect::MoveIn { direction: Direction::Left, bounce: false });
    assert_eq!(slide.builds[0].trigger, BuildTrigger::OnClick);

    let c = &slide.objects[1];
    let ObjectContent::Gallery(gc) = &c.content else { panic!("ожидали галерею C") };
    assert!(c.caption.is_none(), "подпись выключена (режим подписи 0)");
    assert_eq!(gc.current, 1);
    assert_eq!(gc.transition, GalleryTransition::None, "без сборок кадры в Keynote не листаются");
}

#[test]
fn caption_mode_none_hides_captions_and_repeated_image_shows_first_frame() {
    let (imported, _) = import_keynote(&sample().key).unwrap();
    let slide = &imported.presentation.slides[2];
    let d = &slide.objects[0];
    let ObjectContent::Gallery(gd) = &d.content else { panic!("ожидали галерею D") };
    assert!(d.caption.is_none(), "режим подписи 0 — подписей нет");
    assert!(gd.images.iter().all(|i| i.caption.is_none()), "у кадров подписей тоже нет");
    assert_eq!(gd.images.len(), 3);
    assert_eq!(gd.current, 0, "картинка повторяется — видимый кадр первый из совпавших");
}
