//! Тесты 1-го среза импорта Apple Keynote (.key):
//! ZIP / пакет-папка / Index.zip, Apple Snappy IWA, protobuf-разбор документа,
//! размер слайда, порядок и уровни слайдов, пропуски, заметки докладчика, отчёт потерь.

use std::io::Write;

use mk_interop::{import_keynote, import_keynote_path, InteropError};

// --- Вспомогательный сборщик чистых синтетических .iwa / .key (без ресурсов Apple) ---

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

fn tag(field: u32, wire: u32) -> u64 {
    ((field as u64) << 3) | (wire as u64)
}

fn pb_varint(out: &mut Vec<u8>, field: u32, v: u64) {
    push_varint(out, tag(field, 0));
    push_varint(out, v);
}

fn pb_f32(out: &mut Vec<u8>, field: u32, v: f32) {
    push_varint(out, tag(field, 5));
    out.extend_from_slice(&v.to_le_bytes());
}

fn pb_f64(out: &mut Vec<u8>, field: u32, v: f64) {
    push_varint(out, tag(field, 1));
    out.extend_from_slice(&v.to_le_bytes());
}

fn pb_bytes(out: &mut Vec<u8>, field: u32, data: &[u8]) {
    push_varint(out, tag(field, 2));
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

fn iwa_object(id: u64, msg_type: u32, payload: &[u8]) -> Vec<u8> {
    let mut msg_info = Vec::new();
    pb_varint(&mut msg_info, 1, msg_type as u64);
    pb_varint(&mut msg_info, 3, payload.len() as u64);

    let mut archive_info = Vec::new();
    pb_varint(&mut archive_info, 1, id);
    pb_bytes(&mut archive_info, 2, &msg_info);

    let mut seg = Vec::new();
    push_varint(&mut seg, archive_info.len() as u64);
    seg.extend_from_slice(&archive_info);
    seg.extend_from_slice(payload);
    seg
}

fn pack_iwa(uncompressed: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = snap::raw::Encoder::new();
    // Режем по 65536 байт, как делает Apple Keynote.
    let chunks = if uncompressed.is_empty() { vec![&[][..]] } else { uncompressed.chunks(65536).collect() };
    for chunk in chunks {
        let comp = enc.compress_vec(chunk).unwrap();
        let len = comp.len();
        out.push(0x00);
        out.push((len & 0xff) as u8);
        out.push(((len >> 8) & 0xff) as u8);
        out.push(((len >> 16) & 0xff) as u8);
        out.extend_from_slice(&comp);
    }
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

fn make_storage(text: &str) -> Vec<u8> {
    let mut p = Vec::new();
    pb_varint(&mut p, 1, 4); // KindType::NOTE
    pb_str(&mut p, 3, text);
    p
}

fn make_note(storage_id: u64) -> Vec<u8> {
    let mut p = Vec::new();
    pb_ref(&mut p, 1, storage_id);
    p
}

fn make_slide_node(slide_id: u64, skipped: bool, depth: u32) -> Vec<u8> {
    let mut p = Vec::new();
    pb_ref(&mut p, 2, slide_id);
    pb_varint(&mut p, 4, skipped as u64);
    pb_varint(&mut p, 21, depth as u64);
    p
}

fn make_slide(note_id: Option<u64>, drawables: &[u64], has_transition_effect: Option<&str>, builds: &[u64]) -> Vec<u8> {
    let mut p = Vec::new();
    pb_ref(&mut p, 1, 900); // style ref
    for &b in builds {
        pb_ref(&mut p, 2, b);
    }
    if let Some(effect) = has_transition_effect {
        let mut anim = Vec::new();
        pb_str(&mut anim, 2, effect);
        pb_f64(&mut anim, 3, 0.8);
        let mut attrs = Vec::new();
        pb_bytes(&mut attrs, 8, &anim);
        let mut tr = Vec::new();
        pb_bytes(&mut tr, 2, &attrs);
        pb_bytes(&mut p, 4, &tr);
    }
    for &d in drawables {
        pb_ref(&mut p, 7, d);
    }
    pb_varint(&mut p, 19, 1); // inDocument
    if let Some(nid) = note_id {
        pb_ref(&mut p, 27, nid);
    }
    p
}

fn build_sample_key_iwa() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    // DocumentArchive (id=1, type=1) -> show=2
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);

    // ShowArchive (id=2, type=2): size 1024x768, 3 slides (nodes 10, 11, 12), loop=true, autoplay=true, idle=120s
    let mut size = Vec::new();
    pb_f32(&mut size, 1, 1024.0);
    pb_f32(&mut size, 2, 768.0);

    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    pb_ref(&mut tree, 2, 11);
    pb_ref(&mut tree, 2, 12);

    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    pb_bytes(&mut show, 4, &size);
    pb_varint(&mut show, 8, 1); // loop_presentation
    pb_varint(&mut show, 15, 1); // idle_timer_active
    pb_f64(&mut show, 16, 120.0); // idle_timer_delay
    pb_varint(&mut show, 18, 1); // automatically_plays_upon_open

    let mut doc_stream = Vec::new();
    doc_stream.extend_from_slice(&iwa_object(1, 1, &doc));
    doc_stream.extend_from_slice(&iwa_object(2, 2, &show));
    doc_stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    doc_stream.extend_from_slice(&iwa_object(11, 4, &make_slide_node(101, true, 2)));
    doc_stream.extend_from_slice(&iwa_object(12, 4, &make_slide_node(102, false, 1)));

    // Slide 1: note + 1 shape + 1 movie (unsupported) + dissolve transition
    let mut s1_stream = Vec::new();
    s1_stream.extend_from_slice(&iwa_object(100, 5, &make_slide(Some(200), &[300, 301], Some("apple:dissolve"), &[])));
    s1_stream.extend_from_slice(&iwa_object(200, 15, &make_note(201)));
    s1_stream.extend_from_slice(&iwa_object(201, 2001, &make_storage("Первая строка\u{2028}Вторая строка\n")));
    s1_stream.extend_from_slice(&iwa_object(300, 2011, &[])); // TSWP.ShapeInfoArchive
    s1_stream.extend_from_slice(&iwa_object(301, 3007, &[])); // TSD.MovieArchive

    // Slide 2 (skipped, indented) + Slide 3 (with table + chart + build)
    let mut s23_stream = Vec::new();
    s23_stream.extend_from_slice(&iwa_object(101, 5, &make_slide(Some(202), &[], None, &[])));
    s23_stream.extend_from_slice(&iwa_object(202, 15, &make_note(203)));
    s23_stream.extend_from_slice(&iwa_object(203, 2001, &make_storage("Пропущенный слайд")));

    s23_stream.extend_from_slice(&iwa_object(102, 5, &make_slide(None, &[400, 401], None, &[500])));
    s23_stream.extend_from_slice(&iwa_object(400, 6000, &[])); // TST.TableInfoArchive
    s23_stream.extend_from_slice(&iwa_object(401, 5021, &[])); // TSCH.ChartDrawableArchive
    s23_stream.extend_from_slice(&iwa_object(500, 8, &[])); // KN.BuildArchive

    (pack_iwa(&doc_stream), pack_iwa(&s1_stream), pack_iwa(&s23_stream))
}

#[test]
fn rejects_non_zip_and_legacy_and_encrypted_key() {
    assert!(matches!(import_keynote(b"not a zip"), Err(InteropError::BadFile(_))));

    let legacy = zip_files(&[("index.apxl", b"<presentation/>")]);
    let err = import_keynote(&legacy).unwrap_err().to_string();
    assert!(err.contains("09"), "expected Keynote '09 hint, got: {err}");

    // Зашифрованный iWork-поток начинается не с 0x00, а с заголовка IWDC / шифротекста.
    let encrypted = zip_files(&[("Index/Document.iwa", b"IWDC\x00\x01\x02\x03")]);
    let err = import_keynote(&encrypted).unwrap_err().to_string();
    assert!(err.contains("парол"), "expected password error, got: {err}");
}

#[test]
fn imports_slide_size_order_skipped_indent_notes_show_and_report() {
    let (doc_iwa, s1_iwa, s23_iwa) = build_sample_key_iwa();
    let key_bytes = zip_files(&[
        ("Index/Document.iwa", &doc_iwa),
        ("Index/Slide-100.iwa", &s1_iwa),
        ("Index/Slide-101.iwa", &s23_iwa),
    ]);

    let (doc, report) = import_keynote(&key_bytes).expect("import_keynote failed");
    let p = &doc.presentation;
    assert_eq!(p.slide_size.width, 1024.0);
    assert_eq!(p.slide_size.height, 768.0);
    assert!(p.show.loop_show);
    assert!(p.show.autoplay_on_open);
    assert_eq!(p.show.restart_after_idle_s, Some(120));

    assert_eq!(p.slides.len(), 3);
    assert_eq!(report.slide_count, 3);

    assert!(!p.slides[0].skipped);
    assert_eq!(p.slides[0].indent, 0);
    assert_eq!(p.slides[0].notes, "Первая строка\nВторая строка");

    assert!(p.slides[1].skipped);
    assert_eq!(p.slides[1].indent, 1);
    assert_eq!(p.slides[1].notes, "Пропущенный слайд");

    assert!(!p.slides[2].skipped);
    assert_eq!(p.slides[2].indent, 0);
    assert_eq!(p.slides[2].notes, "");

    // Переход и в Keynote, и у нас — у слайда, с которого уходим: остаётся на слайде 1.
    assert_eq!(
        p.slides[0].transition.as_ref().map(|t| &t.effect),
        Some(&mk_model::TransitionEffect::Dissolve)
    );
    assert!(p.slides[1].transition.is_none());
    assert!(p.slides[2].transition.is_none());

    // Отчёт о неподдержанном фиксирует медиа и пустую сборку без целевого объекта.
    let joined = report.skipped.join("\n");
    assert!(joined.contains("Слайд 1:"), "missing slide 1 report: {joined}");
    assert!(joined.contains("видео") || joined.contains("аудио"), "missing movie report: {joined}");
    assert!(joined.contains("Слайд 3:"), "missing slide 3 report: {joined}");
    assert!(joined.contains("анимац"), "missing builds report: {joined}");
}

#[test]
fn imports_directory_bundle_and_nested_index_zip() {
    let (doc_iwa, s1_iwa, s23_iwa) = build_sample_key_iwa();
    let index_zip = zip_files(&[
        ("Index/Document.iwa", &doc_iwa),
        ("Index/Slide-100.iwa", &s1_iwa),
        ("Index/Slide-101.iwa", &s23_iwa),
    ]);

    // 1) ZIP с вложенным Index.zip
    let outer_zip = zip_files(&[("Index.zip", &index_zip)]);
    let (doc1, _) = import_keynote(&outer_zip).expect("nested Index.zip failed");
    assert_eq!(doc1.presentation.slides.len(), 3);

    // 2) Папка-пакет macOS (.key/Index.zip)
    let dir = tempfile::tempdir().unwrap();
    let bundle = dir.path().join("Deck.key");
    std::fs::create_dir_all(&bundle).unwrap();
    std::fs::write(bundle.join("Index.zip"), &index_zip).unwrap();

    let (doc2, _) = import_keynote_path(&bundle).expect("directory bundle failed");
    assert_eq!(doc2.presentation.slides.len(), 3);
    assert_eq!(doc2.presentation.title, "Deck");
}

#[test]
fn decompresses_multi_chunk_iwa_stream() {
    // Создаём заметку длиннее 70 КБ, чтобы pack_iwa разрезал её на 2 кадра Snappy.
    let big_note = "А".repeat(40_000); // 80 КБ в UTF-8
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut size = Vec::new();
    pb_f32(&mut size, 1, 1920.0);
    pb_f32(&mut size, 2, 1080.0);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    pb_bytes(&mut show, 4, &size);

    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show));
    stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    stream.extend_from_slice(&iwa_object(100, 5, &make_slide(Some(200), &[], None, &[])));
    stream.extend_from_slice(&iwa_object(200, 15, &make_note(201)));
    stream.extend_from_slice(&iwa_object(201, 2001, &make_storage(&big_note)));

    let iwa = pack_iwa(&stream);
    let key = zip_files(&[("Index/Document.iwa", &iwa)]);
    let (res, _) = import_keynote(&key).expect("multi-chunk iwa failed");
    assert_eq!(res.presentation.slides[0].notes.len(), big_note.len());
}

#[test]
fn ignores_empty_soundtrack_and_lowercase_none_transition() {
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut size = Vec::new();
    pb_f32(&mut size, 1, 1920.0);
    pb_f32(&mut size, 2, 1080.0);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    pb_bytes(&mut show, 4, &size);
    pb_ref(&mut show, 17, 50); // пустой KN.Soundtrack без дорожек

    let mut soundtrack = Vec::new();
    pb_f64(&mut soundtrack, 1, 1.0); // volume, movie_media пустой

    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show));
    stream.extend_from_slice(&iwa_object(50, 21, &soundtrack));
    stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    stream.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &[], Some("none"), &[])));

    let iwa = pack_iwa(&stream);
    let key = zip_files(&[("Index/Document.iwa", &iwa)]);
    let (_, report) = import_keynote(&key).expect("import failed");
    assert!(report.skipped.is_empty(), "unexpected false warnings: {:?}", report.skipped);
}

// --- Тесты 2-го среза: текст, заполнители, фигуры, картинки из Data/, группы, геометрия ---

fn pb_color_rgb(out: &mut Vec<u8>, field: u32, r: f32, g: f32, b: f32, a: f32) {
    let mut c = Vec::new();
    pb_varint(&mut c, 1, 1); // ColorModel::rgb
    pb_f32(&mut c, 3, r);
    pb_f32(&mut c, 4, g);
    pb_f32(&mut c, 5, b);
    pb_f32(&mut c, 6, a);
    pb_bytes(out, field, &c);
}

fn pb_geometry(out: &mut Vec<u8>, field: u32, x: f32, y: f32, w: f32, h: f32, angle_ccw: f32, flags: u32) {
    let mut pos = Vec::new();
    pb_f32(&mut pos, 1, x);
    pb_f32(&mut pos, 2, y);
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, w);
    pb_f32(&mut sz, 2, h);
    let mut g = Vec::new();
    pb_bytes(&mut g, 1, &pos);
    pb_bytes(&mut g, 2, &sz);
    pb_varint(&mut g, 3, flags as u64);
    if angle_ccw != 0.0 {
        pb_f32(&mut g, 4, angle_ccw);
    }
    pb_bytes(out, field, &g);
}

fn pb_drawable(out: &mut Vec<u8>, field: u32, x: f32, y: f32, w: f32, h: f32, angle_ccw: f32, flags: u32) {
    let mut d = Vec::new();
    pb_geometry(&mut d, 1, x, y, w, h, angle_ccw, flags);
    pb_bytes(out, field, &d);
}

fn make_tiny_png() -> Vec<u8> {
    // Минимальный валидный 1×1 PNG (синий пиксель).
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([40, 120, 220, 255]));
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img).write_to(&mut buf, image::ImageFormat::Png).unwrap();
    buf.into_inner()
}

#[test]
fn imports_text_placeholders_styles_lists_shapes_images_and_groups() {
    use mk_model::{Bullet, Color, Fill, ObjectContent, PlaceholderKind, ShapeGeometry, TextAlign};

    // Document + Show + 1 slide
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut size = Vec::new();
    pb_f32(&mut size, 1, 1920.0);
    pb_f32(&mut size, 2, 1080.0);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    pb_bytes(&mut show, 4, &size);

    // 1) Родительский стиль абзаца (id=50): Helvetica Neue, 36pt, красный, по центру
    let mut p_super = Vec::new();
    pb_str(&mut p_super, 1, "Title");
    let mut p_char = Vec::new();
    pb_varint(&mut p_char, 1, 1); // bold
    pb_f32(&mut p_char, 3, 36.0);
    pb_str(&mut p_char, 5, "HelveticaNeue-Bold");
    pb_color_rgb(&mut p_char, 7, 0.8, 0.1, 0.1, 1.0);
    let mut p_para = Vec::new();
    pb_varint(&mut p_para, 1, 2); // Center (0=Left, 1=Right, 2=Center, 3=Justify)
    let mut parent_pstyle = Vec::new();
    pb_bytes(&mut parent_pstyle, 1, &p_super);
    pb_bytes(&mut parent_pstyle, 11, &p_char);
    pb_bytes(&mut parent_pstyle, 12, &p_para);

    // Дочерний стиль абзаца (id=51): наследует parent=50, переопределяет только italic=true
    let mut c_super = Vec::new();
    pb_ref(&mut c_super, 3, 50);
    let mut c_char = Vec::new();
    pb_varint(&mut c_char, 2, 1); // italic
    let mut child_pstyle = Vec::new();
    pb_bytes(&mut child_pstyle, 1, &c_super);
    pb_bytes(&mut child_pstyle, 11, &c_char);

    // Стиль списка (id=52): маркер «•»
    let mut ls_super = Vec::new();
    pb_str(&mut ls_super, 1, "Bullets");
    let mut list_style = Vec::new();
    pb_bytes(&mut list_style, 1, &ls_super);
    pb_varint(&mut list_style, 11, 2); // LabelType::kString
    pb_str(&mut list_style, 16, "•");

    // 2) Заполнитель заголовка (id=300, KN.PlaceholderArchive type=7, kind=2=Title)
    let mut ph_shape = Vec::new();
    pb_drawable(&mut ph_shape, 1, 100.0, 60.0, 800.0, 120.0, 0.0, 3);
    let mut ph_info = Vec::new();
    pb_bytes(&mut ph_info, 1, &ph_shape);
    pb_ref(&mut ph_info, 4, 301); // owned_storage
    let mut ph = Vec::new();
    pb_bytes(&mut ph, 1, &ph_info);
    pb_varint(&mut ph, 2, 2); // kKindTitlePlaceholder

    // Storage (id=301): 2 абзаца (UTF-16 индекс 2-го абзаца = 7: "Привет\n" = 7 code units)
    let mut storage = Vec::new();
    pb_str(&mut storage, 3, "Привет\nПункт 1");
    let mut ps_e0 = Vec::new();
    pb_varint(&mut ps_e0, 1, 0);
    pb_ref(&mut ps_e0, 2, 51);
    let mut ps_tbl = Vec::new();
    pb_bytes(&mut ps_tbl, 1, &ps_e0);
    pb_bytes(&mut storage, 5, &ps_tbl);
    let mut ls_e1 = Vec::new();
    pb_varint(&mut ls_e1, 1, 7);
    pb_ref(&mut ls_e1, 2, 52);
    let mut ls_tbl = Vec::new();
    pb_bytes(&mut ls_tbl, 1, &ls_e1);
    pb_bytes(&mut storage, 7, &ls_tbl);

    // 3) Фигура: скруглённый прямоугольник (id=310, TSWP.ShapeInfoArchive type=2011) с заливкой, обводкой и поворотом 15° CW (=-15° CCW = 345° CCW)
    let mut fill = Vec::new();
    pb_color_rgb(&mut fill, 1, 0.2, 0.4, 0.8, 1.0);
    let mut pat = Vec::new();
    pb_varint(&mut pat, 1, 1); // TSDSolidPattern
    let mut stroke = Vec::new();
    pb_color_rgb(&mut stroke, 1, 0.1, 0.1, 0.1, 1.0);
    pb_f32(&mut stroke, 2, 4.0);
    pb_bytes(&mut stroke, 6, &pat);
    let mut sh_props = Vec::new();
    pb_bytes(&mut sh_props, 1, &fill);
    pb_bytes(&mut sh_props, 2, &stroke);
    pb_f32(&mut sh_props, 3, 0.8); // opacity
    pb_bytes(&mut sh_props, 4, &[]); // пустой ShadowArchive — тень выключена (Keynote 14.5)
    pb_bytes(&mut sh_props, 5, &[]); // пустой ReflectionArchive — отражение выключено (Keynote 14.5)
    let mut sh_style = Vec::new();
    pb_bytes(&mut sh_style, 1, &[]);
    pb_bytes(&mut sh_style, 11, &sh_props);

    let mut scalar_ps = Vec::new();
    pb_varint(&mut scalar_ps, 1, 0); // kTSDRoundedRectangle
    pb_f32(&mut scalar_ps, 2, 24.0); // corner radius
    let mut path_src = Vec::new();
    pb_bytes(&mut path_src, 4, &scalar_ps);

    let mut sh_arc = Vec::new();
    pb_drawable(&mut sh_arc, 1, 120.0, 260.0, 360.0, 200.0, 345.0, 3);
    pb_ref(&mut sh_arc, 2, 60); // shape style
    pb_bytes(&mut sh_arc, 3, &path_src);
    let mut sh_info = Vec::new();
    pb_bytes(&mut sh_info, 1, &sh_arc);
    pb_ref(&mut sh_info, 4, 311);
    let mut sh_storage = Vec::new();
    pb_str(&mut sh_storage, 3, "Кнопка");

    // 4) Картинка из Data/ (id=320, TSD.ImageArchive type=3005, DataReference=77)
    let mut data_ref = Vec::new();
    pb_varint(&mut data_ref, 1, 77);
    let mut img_arc = Vec::new();
    pb_drawable(&mut img_arc, 1, 600.0, 200.0, 300.0, 240.0, 0.0, 3);
    pb_bytes(&mut img_arc, 11, &data_ref);

    // PackageMetadata (id=999, type=11006) связывает data id=77 -> "pic-77.png"
    let mut di = Vec::new();
    pb_varint(&mut di, 1, 77);
    pb_bytes(&mut di, 2, &[1, 2, 3, 4]);
    pb_str(&mut di, 3, "pic.png");
    pb_str(&mut di, 4, "pic-77.png");
    let mut meta = Vec::new();
    pb_varint(&mut meta, 1, 1000);
    pb_bytes(&mut meta, 4, &di);

    // 5) Группа (id=330, TSD.GroupArchive type=3008) в (1000, 500) с дочерним прямоугольником в локальных (20, 30)
    let mut child_sh = Vec::new();
    pb_drawable(&mut child_sh, 1, 20.0, 30.0, 100.0, 80.0, 0.0, 3);
    pb_ref(&mut child_sh, 2, 60);
    let mut grp = Vec::new();
    pb_drawable(&mut grp, 1, 1000.0, 500.0, 120.0, 110.0, 0.0, 3);
    pb_ref(&mut grp, 2, 331);

    let mut slide_stream = Vec::new();
    slide_stream.extend_from_slice(&iwa_object(1, 1, &doc));
    slide_stream.extend_from_slice(&iwa_object(2, 2, &show));
    slide_stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    slide_stream.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &[300, 310, 320, 330], None, &[])));
    slide_stream.extend_from_slice(&iwa_object(50, 2022, &parent_pstyle));
    slide_stream.extend_from_slice(&iwa_object(51, 2022, &child_pstyle));
    slide_stream.extend_from_slice(&iwa_object(52, 2023, &list_style));
    slide_stream.extend_from_slice(&iwa_object(60, 3015, &sh_style));
    slide_stream.extend_from_slice(&iwa_object(300, 7, &ph));
    slide_stream.extend_from_slice(&iwa_object(301, 2001, &storage));
    slide_stream.extend_from_slice(&iwa_object(310, 2011, &sh_info));
    slide_stream.extend_from_slice(&iwa_object(311, 2001, &sh_storage));
    slide_stream.extend_from_slice(&iwa_object(320, 3005, &img_arc));
    slide_stream.extend_from_slice(&iwa_object(330, 3008, &grp));
    slide_stream.extend_from_slice(&iwa_object(331, 3004, &child_sh));

    let meta_iwa = pack_iwa(&iwa_object(999, 11006, &meta));
    let doc_iwa = pack_iwa(&slide_stream);
    let png = make_tiny_png();
    let key = zip_files(&[
        ("Index/Document.iwa", &doc_iwa),
        ("Index/Metadata.iwa", &meta_iwa),
        ("Data/pic-77.png", &png),
    ]);

    let (imported, report) = import_keynote(&key).expect("slice 2 import failed");
    assert!(report.skipped.is_empty(), "unexpected skipped: {:?}", report.skipped);
    let objs = &imported.presentation.slides[0].objects;
    assert_eq!(objs.len(), 4, "expected 4 top-level objects, got {}", objs.len());

    // Проверка 1: заполнитель заголовка + наследование стилей + список на 2-м абзаце
    let title = &objs[0];
    assert_eq!(title.placeholder, Some(PlaceholderKind::Title));
    assert_eq!(title.frame.x, 100.0);
    assert_eq!(title.frame.y, 60.0);
    let ObjectContent::Text(t) = &title.content else { panic!("expected Text") };
    assert_eq!(t.text.body.paragraphs.len(), 2);
    assert_eq!(t.text.body.paragraphs[0].text(), "Привет");
    assert_eq!(t.text.body.paragraphs[0].style.align, Some(TextAlign::Center));
    assert_eq!(t.text.body.paragraphs[0].style.bullet, Some(Bullet::None));
    let r0 = &t.text.body.paragraphs[0].runs[0].style;
    assert_eq!(r0.font_family.as_deref(), Some("Helvetica Neue"));
    assert_eq!(r0.font_size, Some(36.0));
    assert_eq!(r0.bold, Some(true));
    assert_eq!(r0.italic, Some(true));
    assert_eq!(r0.color, Some(mk_render::srgb_to_p3(Color::rgb(204, 26, 26))));
    assert_eq!(t.text.body.paragraphs[1].text(), "Пункт 1");
    assert_eq!(t.text.body.paragraphs[1].style.bullet, Some(Bullet::Char { char: "•".into() }));

    // Проверка 2: скруглённый прямоугольник, заливка, обводка, прозрачность, поворот CW = 15°
    let shape = &objs[1];
    assert!((shape.frame.rotation - 15.0).abs() < 0.01, "rot={}", shape.frame.rotation);
    assert!((shape.opacity - 0.8).abs() < 0.01, "opacity={}", shape.opacity);
    assert!(shape.shadow.is_none(), "empty ShadowArchive must mean no shadow");
    assert!(shape.reflection.is_none(), "empty ReflectionArchive must mean no reflection");
    let ObjectContent::Shape(s) = &shape.content else { panic!("expected Shape") };
    assert!(matches!(s.geometry, ShapeGeometry::RoundedRectangle { corner_radius } if (corner_radius - 24.0).abs() < 0.01));
    assert!(matches!(s.fill, Fill::Solid { color } if color == mk_render::srgb_to_p3(Color::rgb(51, 102, 204))));
    assert_eq!(s.stroke.as_ref().map(|st| st.width), Some(4.0));
    assert_eq!(s.text.as_ref().map(|tx| tx.body.text()), Some("Кнопка".into()));

    // Проверка 3: картинка из Data/ попала в MediaLibrary
    let img = &objs[2];
    let ObjectContent::Image(im) = &img.content else { panic!("expected Image") };
    assert!(imported.media.get(&im.media).is_some(), "media missing");
    assert_eq!(img.frame.x, 600.0);
    assert_eq!(img.frame.width, 300.0);

    // Проверка 4: группа перевела локальные координаты (20, 30) дочернего объекта в слайд (1020, 530)
    let group = &objs[3];
    let ObjectContent::Group(g) = &group.content else { panic!("expected Group") };
    assert_eq!(g.objects.len(), 1);
    assert_eq!(g.objects[0].frame.x, 1020.0);
    assert_eq!(g.objects[0].frame.y, 530.0);
}

#[test]
fn imports_rich_runs_utf16_numbered_list_line_ellipse_gradient_and_shadow() {
    use mk_model::{Bullet, Color, Fill, LineEnd, NumberKind, NumberWrap, ObjectContent, ShapeGeometry};

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut size = Vec::new();
    pb_f32(&mut size, 1, 1920.0);
    pb_f32(&mut size, 2, 1080.0);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    pb_bytes(&mut show, 4, &size);

    // CharacterStyle (id=55): жирный синий
    let mut cs_props = Vec::new();
    pb_varint(&mut cs_props, 1, 1);
    pb_color_rgb(&mut cs_props, 7, 0.0, 0.0, 1.0, 1.0);
    let mut cstyle = Vec::new();
    pb_bytes(&mut cstyle, 1, &[]);
    pb_bytes(&mut cstyle, 11, &cs_props);

    // ListStyle (id=56): нумерация "I." (NumberType=3 = kRomanUpperDecimal)
    let mut lstyle = Vec::new();
    pb_bytes(&mut lstyle, 1, &[]);
    pb_varint(&mut lstyle, 11, 3); // kNumber
    pb_varint(&mut lstyle, 15, 3); // UpperRomanDot

    // Текст с суррогатной парой (😀 = 2 UTF-16 code units!) + смена стиля символов
    let mut st = Vec::new();
    pb_str(&mut st, 3, "😀Мир");
    let mut ce = Vec::new();
    pb_varint(&mut ce, 1, 2); // после 😀 начинается «Мир»
    pb_ref(&mut ce, 2, 55);
    let mut ctbl = Vec::new();
    pb_bytes(&mut ctbl, 1, &ce);
    pb_bytes(&mut st, 8, &ctbl);
    let mut le = Vec::new();
    pb_varint(&mut le, 1, 0);
    pb_ref(&mut le, 2, 56);
    let mut ltbl = Vec::new();
    pb_bytes(&mut ltbl, 1, &le);
    pb_bytes(&mut st, 7, &ltbl);

    let mut tb_sh = Vec::new();
    pb_drawable(&mut tb_sh, 1, 50.0, 50.0, 400.0, 100.0, 0.0, 3);
    let mut tb_info = Vec::new();
    pb_bytes(&mut tb_info, 1, &tb_sh);
    pb_ref(&mut tb_info, 4, 301);
    pb_varint(&mut tb_info, 6, 1); // is_text_box = true

    // Линия со стрелкой на конце: Move(0,0), Line(200, 0)
    let mut p0 = Vec::new();
    pb_f32(&mut p0, 1, 0.0);
    pb_f32(&mut p0, 2, 0.0);
    let mut p1 = Vec::new();
    pb_f32(&mut p1, 1, 200.0);
    pb_f32(&mut p1, 2, 0.0);
    let mut el_m = Vec::new();
    pb_varint(&mut el_m, 1, 1);
    pb_bytes(&mut el_m, 2, &p0);
    let mut el_l = Vec::new();
    pb_varint(&mut el_l, 1, 2);
    pb_bytes(&mut el_l, 2, &p1);
    let mut tsp_path = Vec::new();
    pb_bytes(&mut tsp_path, 1, &el_m);
    pb_bytes(&mut tsp_path, 1, &el_l);
    let mut bz = Vec::new();
    pb_bytes(&mut bz, 3, &tsp_path);
    let mut line_ps = Vec::new();
    pb_bytes(&mut line_ps, 5, &bz);

    let mut tail_end = Vec::new();
    pb_varint(&mut tail_end, 4, 1);
    pb_str(&mut tail_end, 5, "arrow");
    let mut line_props = Vec::new();
    pb_bytes(&mut line_props, 7, &tail_end);
    let mut pat = Vec::new();
    pb_varint(&mut pat, 1, 1);
    let mut stroke = Vec::new();
    pb_color_rgb(&mut stroke, 1, 0.0, 0.0, 0.0, 1.0);
    pb_f32(&mut stroke, 2, 3.0);
    pb_bytes(&mut stroke, 6, &pat);
    pb_bytes(&mut line_props, 2, &stroke);
    let mut line_style = Vec::new();
    pb_bytes(&mut line_style, 1, &[]);
    pb_bytes(&mut line_style, 11, &line_props);

    let mut line_arc = Vec::new();
    pb_drawable(&mut line_arc, 1, 100.0, 300.0, 200.0, 0.0, 0.0, 3);
    pb_ref(&mut line_arc, 2, 61);
    pb_bytes(&mut line_arc, 3, &line_ps);

    // Градиент + тень на прямоугольнике
    let mut stop0 = Vec::new();
    pb_color_rgb(&mut stop0, 1, 1.0, 0.0, 0.0, 1.0);
    pb_f32(&mut stop0, 2, 0.0);
    let mut stop1 = Vec::new();
    pb_color_rgb(&mut stop1, 1, 0.0, 0.0, 1.0, 1.0);
    pb_f32(&mut stop1, 2, 1.0);
    let mut grad = Vec::new();
    pb_varint(&mut grad, 1, 0); // Linear
    pb_bytes(&mut grad, 2, &stop0);
    pb_bytes(&mut grad, 2, &stop1);
    let mut fill = Vec::new();
    pb_bytes(&mut fill, 2, &grad);
    let mut shadow = Vec::new();
    pb_color_rgb(&mut shadow, 1, 0.0, 0.0, 0.0, 1.0);
    pb_f32(&mut shadow, 2, 270.0);
    pb_f32(&mut shadow, 3, 4.0);
    pb_varint(&mut shadow, 4, 8);
    pb_f32(&mut shadow, 5, 0.5);
    pb_varint(&mut shadow, 6, 1);
    let mut g_props = Vec::new();
    pb_bytes(&mut g_props, 1, &fill);
    pb_bytes(&mut g_props, 4, &shadow);
    let mut g_style = Vec::new();
    pb_bytes(&mut g_style, 1, &[]);
    pb_bytes(&mut g_style, 11, &g_props);
    let mut g_shape = Vec::new();
    pb_drawable(&mut g_shape, 1, 400.0, 300.0, 200.0, 120.0, 0.0, 3);
    pb_ref(&mut g_shape, 2, 62);

    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show));
    stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    stream.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &[300, 310, 320], None, &[])));
    stream.extend_from_slice(&iwa_object(55, 2021, &cstyle));
    stream.extend_from_slice(&iwa_object(56, 2023, &lstyle));
    stream.extend_from_slice(&iwa_object(61, 3015, &line_style));
    stream.extend_from_slice(&iwa_object(62, 3015, &g_style));
    stream.extend_from_slice(&iwa_object(300, 2011, &tb_info));
    stream.extend_from_slice(&iwa_object(301, 2001, &st));
    stream.extend_from_slice(&iwa_object(310, 3004, &line_arc));
    stream.extend_from_slice(&iwa_object(320, 3004, &g_shape));

    let iwa = pack_iwa(&stream);
    let key = zip_files(&[("Index/Document.iwa", &iwa)]);
    let (imported, report) = import_keynote(&key).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let objs = &imported.presentation.slides[0].objects;
    assert_eq!(objs.len(), 3);

    // 1) UTF-16 куски + римский нумерованный список
    let ObjectContent::Text(tb) = &objs[0].content else { panic!("expected Text") };
    let p0 = &tb.text.body.paragraphs[0];
    assert_eq!(p0.runs.len(), 2);
    assert_eq!(p0.runs[0].text, "😀");
    assert_eq!(p0.runs[1].text, "Мир");
    assert_eq!(p0.runs[1].style.color, Some(mk_render::srgb_to_p3(Color::rgb(0, 0, 255))));
    assert!(matches!(
        p0.style.bullet,
        Some(Bullet::Numbered { format, .. }) if format.kind == NumberKind::UpperRoman && format.wrap == NumberWrap::Dot
    ));

    // 2) Линия со стрелкой на конце
    let ObjectContent::Shape(ln) = &objs[1].content else { panic!("expected Line shape") };
    assert!(matches!(ln.geometry, ShapeGeometry::Line { .. }));
    assert_eq!(ln.geometry.line_ends(), Some((LineEnd::None, LineEnd::Arrow)));

    // 3) Линейный градиент + тень
    let ObjectContent::Shape(gs) = &objs[2].content else { panic!("expected gradient shape") };
    assert!(matches!(gs.fill, Fill::LinearGradient { ref stops, .. } if stops.len() == 2));
    assert!(objs[2].shadow.is_some());
}

#[test]
fn imports_formatted_speaker_notes_font_size_and_clamps_absurd_slide_size() {
    // 1) Стиль заметок с кеглем 12 пт и Helvetica Neue
    let mut nc = Vec::new();
    pb_f32(&mut nc, 3, 12.0);
    pb_str(&mut nc, 5, "HelveticaNeue");
    let mut np = Vec::new();
    pb_bytes(&mut np, 1, &[]);
    pb_bytes(&mut np, 11, &nc);

    let mut note_st = Vec::new();
    pb_str(&mut note_st, 3, "Заметка 12 пт\nВторая строка");
    let mut ps_e = Vec::new();
    pb_varint(&mut ps_e, 1, 0);
    pb_ref(&mut ps_e, 2, 70);
    let mut ps_tbl = Vec::new();
    pb_bytes(&mut ps_tbl, 1, &ps_e);
    pb_bytes(&mut note_st, 5, &ps_tbl);

    let mut note = Vec::new();
    pb_ref(&mut note, 1, 71);

    // 2) Чрезмерный размер слайда 40_000 x 20_000 → вписывается в потолок 10_000 x 5_000
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut size = Vec::new();
    pb_f32(&mut size, 1, 40_000.0);
    pb_f32(&mut size, 2, 20_000.0);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    pb_bytes(&mut show, 4, &size);

    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show));
    stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    stream.extend_from_slice(&iwa_object(100, 5, &make_slide(Some(72), &[], None, &[])));
    stream.extend_from_slice(&iwa_object(70, 2022, &np));
    stream.extend_from_slice(&iwa_object(71, 2001, &note_st));
    stream.extend_from_slice(&iwa_object(72, 15, &note));

    let key = zip_files(&[("Index/Document.iwa", &pack_iwa(&stream))]);
    let (imported, _) = import_keynote(&key).unwrap();

    assert_eq!(imported.presentation.slide_size.width, 10_000.0);
    assert_eq!(imported.presentation.slide_size.height, 5_000.0);

    let slide = &imported.presentation.slides[0];
    assert_eq!(slide.notes, "Заметка 12 пт\nВторая строка");
    let nb = slide.notes_body.as_ref().expect("formatted notes_body missing");
    assert_eq!(nb.paragraphs.len(), 2);
    assert_eq!(nb.paragraphs[0].runs[0].style.font_size, Some(12.0));
    assert_eq!(nb.paragraphs[0].runs[0].style.font_family.as_deref(), Some("Helvetica Neue"));
}

#[test]
fn rejects_truncated_iwa_at_every_prefix_and_bad_headers() {
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show));
    stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    stream.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &[], None, &[])));

    let valid_iwa = pack_iwa(&stream);
    // Обрезанный IWA на КАЖДОЙ длине 0..valid_iwa.len() — без паники, ошибка BadFile.
    for cut in 0..valid_iwa.len() {
        let key = zip_files(&[("Index/Document.iwa", &valid_iwa[..cut])]);
        let res = import_keynote(&key);
        assert!(res.is_err(), "expected error for truncated IWA at len={cut}");
    }

    // Кадр с огромной заявленной длиной (0xFFFFFF = 16 МБ) при 5 байтах данных.
    let huge_frame = [0x00, 0xff, 0xff, 0xff, 0x01];
    let key_huge = zip_files(&[("Index/Document.iwa", &huge_frame)]);
    assert!(matches!(import_keynote(&key_huge), Err(InteropError::BadFile(_))));

    // Snappy с несуразной заявленной распакованной длиной (2 ГБ в varint: ff ff ff ff 07) —
    // должен быть отвергнут ДО выделения памяти.
    let mut snappy_bomb = vec![0x00, 0x06, 0x00, 0x00]; // 6 байт в кадре
    snappy_bomb.extend_from_slice(&[0xff, 0xff, 0xff, 0xff, 0x07, 0x00]);
    let key_snappy = zip_files(&[("Index/Document.iwa", &snappy_bomb)]);
    assert!(matches!(import_keynote(&key_snappy), Err(InteropError::BadFile(_))));

    // 11-байтовый varint в начале ArchiveInfo (переполнение 64 бит).
    let varint_11 = vec![0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01];
    let key_v11 = zip_files(&[("Index/Document.iwa", &pack_iwa(&varint_11))]);
    assert!(matches!(import_keynote(&key_v11), Err(InteropError::BadFile(_))));

    // Поле length-delimited длиннее буфера внутри protobuf-сообщения.
    let mut bad_pb = Vec::new();
    pb_varint(&mut bad_pb, 1, 1); // tag field 1 wire 0
    bad_pb.push((2 << 3) | 2); // field 2 wire 2 (bytes)
    bad_pb.extend_from_slice(&[0xff, 0xff, 0x0f]); // длина 262143 > буфер
    let mut bad_stream = Vec::new();
    bad_stream.extend_from_slice(&iwa_object(1, 1, &bad_pb));
    let key_bad_pb = zip_files(&[("Index/Document.iwa", &pack_iwa(&bad_stream))]);
    assert!(matches!(import_keynote(&key_bad_pb), Err(InteropError::BadFile(_))));
}

#[test]
fn handles_slide_tree_cycle_and_300k_node_chain_without_stack_overflow() {
    // 1) Цикл ссылок в slideTree: 10 → 11 → 10
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut n10 = make_slide_node(100, false, 1);
    pb_ref(&mut n10, 1, 11);
    let mut n11 = make_slide_node(101, false, 2);
    pb_ref(&mut n11, 1, 10); // цикл назад!

    let mut cyc = Vec::new();
    cyc.extend_from_slice(&iwa_object(1, 1, &doc));
    cyc.extend_from_slice(&iwa_object(2, 2, &show));
    cyc.extend_from_slice(&iwa_object(10, 4, &n10));
    cyc.extend_from_slice(&iwa_object(11, 4, &n11));
    cyc.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &[], None, &[])));
    cyc.extend_from_slice(&iwa_object(101, 5, &make_slide(None, &[], None, &[])));

    let (res, _) = import_keynote(&zip_files(&[("Index/Document.iwa", &pack_iwa(&cyc))])).unwrap();
    assert_eq!(res.presentation.slides.len(), 2);

    // 2) Глубокая цепочка из 300 000 узлов-контейнеров в slideTree — обход циклом, без переполнения стека.
    const CHAIN: u64 = 300_000;
    let mut tree2 = Vec::new();
    pb_ref(&mut tree2, 2, 100);
    let mut show2 = Vec::new();
    pb_bytes(&mut show2, 3, &tree2);

    let mut stream = Vec::with_capacity((CHAIN as usize) * 24);
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show2));
    for i in 0..CHAIN {
        let id = 100 + i;
        let mut node = Vec::new();
        if i + 1 < CHAIN {
            pb_ref(&mut node, 1, id + 1);
        } else {
            // Последний узел ссылается на единственный реальный слайд
            pb_ref(&mut node, 2, 999_999);
        }
        stream.extend_from_slice(&iwa_object(id, 4, &node));
    }
    stream.extend_from_slice(&iwa_object(999_999, 5, &make_slide(None, &[], None, &[])));

    // Сжимаем по чанкам до 64 КБ, как делает Keynote.
    let mut iwa = Vec::new();
    for part in stream.chunks(65_536) {
        iwa.extend_from_slice(&pack_iwa(part));
    }
    let key = zip_files(&[("Index/Document.iwa", &iwa)]);
    let (doc_chain, _) = import_keynote(&key).expect("300k chain must not panic or fail");
    assert_eq!(doc_chain.presentation.slides.len(), 1);
}

#[test]
fn rejects_zip_bomb_nested_index_zip_bomb_and_symlink_loop_dir() {
    use mk_interop::keynote::import_keynote_with_limit;

    let zip_deflated = |files: &[(&str, &[u8])]| -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for (name, data) in files {
                zw.start_file(*name, opts).unwrap();
                zw.write_all(data).unwrap();
            }
            zw.finish().unwrap();
        }
        buf.into_inner()
    };

    // 1) ZIP-бомба: 4 МБ нулей, сжатых Deflate в ~4 КБ — при лимите 64 КБ отсекается сразу.
    let zeros = vec![0u8; 4 * 1024 * 1024];
    let bomb = zip_deflated(&[("Index/Document.iwa", &zeros)]);
    assert!(bomb.len() < 32 * 1024, "test zip bomb should compress tightly, got {}", bomb.len());
    let err = import_keynote_with_limit(&bomb, 64 * 1024, 100).unwrap_err();
    assert!(matches!(err, InteropError::BadFile(_)), "unexpected error: {err}");

    // 2) Вложенный Index.zip-бомба.
    let inner = zip_deflated(&[("Document.iwa", &zeros)]);
    let outer = zip_deflated(&[("Index.zip", &inner)]);
    let err2 = import_keynote_with_limit(&outer, 64 * 1024, 100).unwrap_err();
    assert!(matches!(err2, InteropError::BadFile(_)), "unexpected error: {err2}");

    // 2b) Накопление Snappy-кадров свыше лимита (4 кадра по 32 КБ = 128 КБ > 64 КБ).
    let chunk32k = vec![0u8; 32 * 1024];
    let mut snappy_many = Vec::new();
    for _ in 0..4 {
        snappy_many.extend_from_slice(&pack_iwa(&chunk32k));
    }
    let snappy_zip = zip_deflated(&[("Index/Document.iwa", &snappy_many)]);
    assert!(matches!(
        import_keynote_with_limit(&snappy_zip, 64 * 1024, 100),
        Err(InteropError::BadFile(_))
    ));

    // 3) Слишком много записей в ZIP (предел 5).
    let many = zip_files(&[
        ("Index/a.iwa", b""),
        ("Index/b.iwa", b""),
        ("Index/c.iwa", b""),
        ("Index/d.iwa", b""),
        ("Index/e.iwa", b""),
        ("Index/f.iwa", b""),
    ]);
    assert!(matches!(
        import_keynote_with_limit(&many, 1024 * 1024, 5),
        Err(InteropError::BadFile(_))
    ));

    // 4) Пакет-папка с петлёй симлинков (Index/loop -> ..) не зависает и открывает валидный Document.iwa.
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let tmp = std::env::temp_dir().join(format!("mk_key_symlink_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let idx = tmp.join("Index");
        std::fs::create_dir_all(&idx).unwrap();
        let mut doc = Vec::new();
        pb_ref(&mut doc, 2, 2);
        let mut tree = Vec::new();
        pb_ref(&mut tree, 2, 10);
        let mut show = Vec::new();
        pb_bytes(&mut show, 3, &tree);
        let mut s = Vec::new();
        s.extend_from_slice(&iwa_object(1, 1, &doc));
        s.extend_from_slice(&iwa_object(2, 2, &show));
        s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
        s.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &[], None, &[])));
        std::fs::write(idx.join("Document.iwa"), pack_iwa(&s)).unwrap();
        symlink(&tmp, idx.join("loop")).unwrap();

        let (imported, _) = import_keynote_path(&tmp).expect("symlink loop must be skipped cleanly");
        assert_eq!(imported.presentation.slides.len(), 1);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

#[test]
fn handles_slice2_malformed_cycles_utf16_bezier_and_corrupt_data_and_1000_mutations() {
    // 1) Патологические данные среза 2: цикл стилей, цикл групп, кривые с NaN,
    //    битые UTF-16 индексы посреди эмодзи и за пределами строки, битые байты в Data/.
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    // Цикл стилей абзаца: 50 → 51 → 50
    let mut sup50 = Vec::new();
    pb_ref(&mut sup50, 3, 51);
    let mut ps50 = Vec::new();
    pb_bytes(&mut ps50, 1, &sup50);
    let mut sup51 = Vec::new();
    pb_ref(&mut sup51, 3, 50);
    let mut ps51 = Vec::new();
    pb_bytes(&mut ps51, 1, &sup51);

    // Текст с эмодзи + UTF-16 срез прямо посреди суррогатной пары (1) и за концом (999999)
    let mut st = Vec::new();
    pb_str(&mut st, 3, "😀Привет");
    let mut pe0 = Vec::new();
    pb_varint(&mut pe0, 1, 0);
    pb_ref(&mut pe0, 2, 50);
    let mut ptbl = Vec::new();
    pb_bytes(&mut ptbl, 1, &pe0);
    pb_bytes(&mut st, 5, &ptbl);
    let mut ce1 = Vec::new();
    pb_varint(&mut ce1, 1, 1); // середина суррогатной пары 😀!
    pb_ref(&mut ce1, 2, 50);
    let mut ce2 = Vec::new();
    pb_varint(&mut ce2, 1, 999_999); // далеко за концом строки!
    let mut ctbl = Vec::new();
    pb_bytes(&mut ctbl, 1, &ce1);
    pb_bytes(&mut ctbl, 1, &ce2);
    pb_bytes(&mut st, 8, &ctbl);

    let mut tb_sh = Vec::new();
    pb_drawable(&mut tb_sh, 1, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 40.0, f32::NAN, 3);
    let mut tb_info = Vec::new();
    pb_bytes(&mut tb_info, 1, &tb_sh);
    pb_ref(&mut tb_info, 4, 301);

    // Кривая Безье с NaN координатами
    let mut nan_pt = Vec::new();
    pb_f32(&mut nan_pt, 1, f32::NAN);
    pb_f32(&mut nan_pt, 2, f32::INFINITY);
    let mut pel = Vec::new();
    pb_varint(&mut pel, 1, 1);
    pb_bytes(&mut pel, 2, &nan_pt);
    let mut pth = Vec::new();
    pb_bytes(&mut pth, 1, &pel);
    let mut bz = Vec::new();
    pb_bytes(&mut bz, 3, &pth);
    let mut ps_bz = Vec::new();
    pb_bytes(&mut ps_bz, 5, &bz);
    let mut bz_sh = Vec::new();
    pb_drawable(&mut bz_sh, 1, 10.0, 10.0, 100.0, 100.0, 0.0, 3);
    pb_bytes(&mut bz_sh, 3, &ps_bz);

    // Цикл групп: 400 → 401 → 400
    let mut g400 = Vec::new();
    pb_drawable(&mut g400, 1, 0.0, 0.0, 50.0, 50.0, 0.0, 3);
    pb_ref(&mut g400, 2, 401);
    let mut g401 = Vec::new();
    pb_drawable(&mut g401, 1, 0.0, 0.0, 50.0, 50.0, 0.0, 3);
    pb_ref(&mut g401, 2, 400);

    // Картинка с мусорными (не-PNG) байтами в Data/
    let mut img_dref = Vec::new();
    pb_varint(&mut img_dref, 1, 88);
    let mut img_arc = Vec::new();
    pb_drawable(&mut img_arc, 1, 0.0, 0.0, 100.0, 100.0, 0.0, 3);
    pb_bytes(&mut img_arc, 11, &img_dref);
    let mut di = Vec::new();
    pb_varint(&mut di, 1, 88);
    pb_str(&mut di, 4, "bad.bin");
    let mut meta = Vec::new();
    pb_bytes(&mut meta, 4, &di);

    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show));
    stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    stream.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &[300, 305, 400, 410], None, &[])));
    stream.extend_from_slice(&iwa_object(50, 2022, &ps50));
    stream.extend_from_slice(&iwa_object(51, 2022, &ps51));
    stream.extend_from_slice(&iwa_object(300, 2011, &tb_info));
    stream.extend_from_slice(&iwa_object(301, 2001, &st));
    stream.extend_from_slice(&iwa_object(305, 3004, &bz_sh));
    stream.extend_from_slice(&iwa_object(400, 3008, &g400));
    stream.extend_from_slice(&iwa_object(401, 3008, &g401));
    stream.extend_from_slice(&iwa_object(410, 3005, &img_arc));

    let doc_iwa = pack_iwa(&stream);
    let meta_iwa = pack_iwa(&iwa_object(900, 11006, &meta));
    let base_key = zip_files(&[
        ("Index/Document.iwa", &doc_iwa),
        ("Index/Metadata.iwa", &meta_iwa),
        ("Data/bad.bin", b"not an image at all"),
    ]);

    let (imported, report) = import_keynote(&base_key).expect("malformed slice2 should not fail");
    assert_eq!(imported.presentation.slides.len(), 1);
    assert!(report.skipped.iter().any(|s| s.contains("BIN")));

    // 2) 1000 детерминированных случайных искажений (фиксированное зерно xorshift64)
    //    поверх и целого ZIP, и самого IWA-потока среза 2 — ни паник, ни зависаний.
    let mut seed: u64 = 0x5EED_C0DE_2026_0001;
    let mut next_u64 = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };

    for iter in 0..1000 {
        let mut mutated_iwa = doc_iwa.clone();
        let flips = 1 + (next_u64() as usize % 8);
        for _ in 0..flips {
            let idx = next_u64() as usize % mutated_iwa.len();
            mutated_iwa[idx] ^= (next_u64() as u8).max(1);
        }
        let k = if iter % 3 == 0 {
            // Мутируем также сам ZIP-контейнер
            let mut z = base_key.clone();
            let idx = next_u64() as usize % z.len();
            z[idx] ^= (next_u64() as u8).max(1);
            z
        } else {
            zip_files(&[
                ("Index/Document.iwa", &mutated_iwa),
                ("Index/Metadata.iwa", &meta_iwa),
                ("Data/bad.bin", b"not an image"),
            ])
        };
        let _ = import_keynote(&k);
    }
}

#[test]
fn converts_keynote_srgb_colors_to_p3_preserves_p3_and_maps_template_layouts() {
    use mk_model::{Color, Fill, LayoutId, ObjectContent};

    let pb_color_space = |out: &mut Vec<u8>, field: u32, r: u8, g: u8, b: u8, a: f32, space: u64| {
        let mut c = Vec::new();
        pb_varint(&mut c, 1, 1); // rgb
        pb_f32(&mut c, 3, r as f32 / 255.0);
        pb_f32(&mut c, 4, g as f32 / 255.0);
        pb_f32(&mut c, 5, b as f32 / 255.0);
        pb_f32(&mut c, 6, a);
        pb_varint(&mut c, 12, space); // 1 = srgb, 2 = p3
        pb_bytes(out, field, &c);
    };

    let make_colored_shape = |style_id: u64, r: u8, g: u8, b: u8, a: f32, space: u64| -> (Vec<u8>, Vec<u8>) {
        let mut fill = Vec::new();
        pb_color_space(&mut fill, 1, r, g, b, a, space);
        let mut props = Vec::new();
        pb_bytes(&mut props, 1, &fill);
        let mut style = Vec::new();
        pb_bytes(&mut style, 1, &[]);
        pb_bytes(&mut style, 11, &props);
        let mut sh = Vec::new();
        pb_drawable(&mut sh, 1, 10.0, 10.0, 100.0, 100.0, 0.0, 3);
        pb_ref(&mut sh, 2, style_id);
        (style, sh)
    };

    // Три реальных sRGB-цвета из src_s2.key (синий, полупрозрачный зелёный, красный) + один Display P3
    let (st_blue, sh_blue) = make_colored_shape(60, 0x2B, 0x6C, 0xB0, 1.0, 1);
    let (st_green, sh_green) = make_colored_shape(61, 0x38, 0xA1, 0x69, 0.85, 1);
    let (st_red, sh_red) = make_colored_shape(62, 0xC8, 0x28, 0x28, 1.0, 1);
    let (st_p3, sh_p3) = make_colored_shape(63, 0x10, 0xE0, 0x50, 1.0, 2);

    // Шаблоны-макеты (KN.SlideArchive с полем 10 = name)
    let mut tmpl_title = Vec::new();
    pb_str(&mut tmpl_title, 10, "Заголовок");
    let mut tmpl_en_bullets = Vec::new();
    pb_str(&mut tmpl_en_bullets, 10, "Title & Bullets");

    let mut slide1 = make_slide(None, &[300, 301, 302, 303], None, &[]);
    pb_ref(&mut slide1, 17, 500); // template_slide -> «Заголовок»
    let mut slide2 = make_slide(None, &[], None, &[]);
    pb_ref(&mut slide2, 17, 501); // template_slide -> «Title & Bullets»

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    pb_ref(&mut tree, 2, 11);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show));
    stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    stream.extend_from_slice(&iwa_object(11, 4, &make_slide_node(101, false, 1)));
    stream.extend_from_slice(&iwa_object(500, 5, &tmpl_title));
    stream.extend_from_slice(&iwa_object(501, 5, &tmpl_en_bullets));
    stream.extend_from_slice(&iwa_object(100, 5, &slide1));
    stream.extend_from_slice(&iwa_object(101, 5, &slide2));
    stream.extend_from_slice(&iwa_object(60, 3015, &st_blue));
    stream.extend_from_slice(&iwa_object(61, 3015, &st_green));
    stream.extend_from_slice(&iwa_object(62, 3015, &st_red));
    stream.extend_from_slice(&iwa_object(63, 3015, &st_p3));
    stream.extend_from_slice(&iwa_object(300, 3004, &sh_blue));
    stream.extend_from_slice(&iwa_object(301, 3004, &sh_green));
    stream.extend_from_slice(&iwa_object(302, 3004, &sh_red));
    stream.extend_from_slice(&iwa_object(303, 3004, &sh_p3));

    let key = zip_files(&[("Index/Document.iwa", &pack_iwa(&stream))]);
    let (imported, _) = import_keynote(&key).unwrap();

    // Проверка макетов слайдов
    assert_eq!(imported.presentation.slides[0].layout, LayoutId::from("title"));
    assert_eq!(imported.presentation.slides[1].layout, LayoutId::from("title-body"));

    // Проверка перевода трёх sRGB-цветов в P3 через общий mk_render::srgb_to_p3 и сохранения P3 без сдвига
    let fill_of = |i: usize| match &imported.presentation.slides[0].objects[i].content {
        ObjectContent::Shape(s) => match s.fill {
            Fill::Solid { color } => color,
            _ => panic!("expected Solid fill"),
        },
        _ => panic!("expected Shape"),
    };

    assert_eq!(fill_of(0), mk_render::srgb_to_p3(Color::rgb(0x2B, 0x6C, 0xB0)));
    assert_eq!(fill_of(1), mk_render::srgb_to_p3(Color::rgba(0x38, 0xA1, 0x69, 217)));
    assert_eq!(fill_of(2), mk_render::srgb_to_p3(Color::rgb(0xC8, 0x28, 0x28)));
    assert_eq!(fill_of(3), Color::rgb(0x10, 0xE0, 0x50));
}

#[test]
fn stops_diamond_dag_and_5000_shared_text_repetition_bombs_fast_with_report() {
    use std::time::Instant;

    // 1) «Ромб» (DAG-бомба): 12 уровней групп, в каждой 20 ссылок на одного ребёнка
    //    (20^12 путей при наивном обходе со снятием visited_groups).
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut leaf = Vec::new();
    pb_drawable(&mut leaf, 1, 0.0, 0.0, 20.0, 20.0, 0.0, 3);

    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show));
    stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    stream.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &[200], None, &[])));

    for level in 0u64..12 {
        let mut grp = Vec::new();
        pb_drawable(&mut grp, 1, 0.0, 0.0, 100.0, 100.0, 0.0, 3);
        let child_id = if level + 1 < 12 { 200 + level + 1 } else { 500 };
        for _ in 0..20 {
            pb_ref(&mut grp, 2, child_id);
        }
        stream.extend_from_slice(&iwa_object(200 + level, 3008, &grp));
    }
    stream.extend_from_slice(&iwa_object(500, 3004, &leaf));

    let t0 = Instant::now();
    let (_, report_dag) =
        import_keynote(&zip_files(&[("Index/Document.iwa", &pack_iwa(&stream))])).unwrap();
    assert!(t0.elapsed().as_secs() < 5, "diamond DAG took too long: {:?}", t0.elapsed());
    assert!(
        report_dag.skipped.iter().any(|s| s.contains("предел")),
        "expected limit warning for diamond DAG, got {:?}",
        report_dag.skipped
    );

    // 2) 5000 фигур, ссылающихся на один большой текст (512 КБ × 5000 = 2.5 ГБ без защиты).
    let mut big_text_stream = Vec::new();
    big_text_stream.extend_from_slice(&iwa_object(1, 1, &doc));
    big_text_stream.extend_from_slice(&iwa_object(2, 2, &show));
    big_text_stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));

    let big_str = "А".repeat(256 * 1024); // 512 КБ UTF-8
    let mut shared_st = Vec::new();
    pb_str(&mut shared_st, 3, &big_str);

    let mut shape_ids = Vec::with_capacity(5000);
    for i in 0..5000u64 {
        let id = 1000 + i;
        shape_ids.push(id);
        let mut sh = Vec::new();
        pb_drawable(&mut sh, 1, 0.0, 0.0, 100.0, 40.0, 0.0, 3);
        let mut info = Vec::new();
        pb_bytes(&mut info, 1, &sh);
        pb_ref(&mut info, 4, 900); // одна и та же ссылка на текст
        big_text_stream.extend_from_slice(&iwa_object(id, 2011, &info));
    }
    big_text_stream.extend_from_slice(&iwa_object(900, 2001, &shared_st));
    big_text_stream.extend_from_slice(&iwa_object(
        100,
        5,
        &make_slide(None, &shape_ids, None, &[]),
    ));

    let mut iwa = Vec::new();
    for part in big_text_stream.chunks(65_536) {
        iwa.extend_from_slice(&pack_iwa(part));
    }

    let t1 = Instant::now();
    let (_, report_txt) = import_keynote(&zip_files(&[("Index/Document.iwa", &iwa)])).unwrap();
    assert!(t1.elapsed().as_secs() < 5, "5000 shared text refs took too long: {:?}", t1.elapsed());
    assert!(
        report_txt.skipped.iter().any(|s| s.contains("предел")),
        "expected limit warning for shared text bomb, got {:?}",
        report_txt.skipped
    );
}

// ---------- Срез 3: таблицы, диаграммы, фон слайда, макеты и тема ----------

fn pb_fixed32(out: &mut Vec<u8>, field: u32, v: u32) {
    push_varint(out, tag(field, 5));
    out.extend_from_slice(&v.to_le_bytes());
}

fn make_v5_cell_string(string_id: u32, cell_style_id: Option<u32>, text_style_id: Option<u32>) -> Vec<u8> {
    let mut mask = 1u32 << 3;
    if cell_style_id.is_some() {
        mask |= 1u32 << 5;
    }
    if text_style_id.is_some() {
        mask |= 1u32 << 6;
    }
    let mut b = vec![5u8, 3u8, 0, 0, 0, 0, 0, 0];
    b.extend_from_slice(&mask.to_le_bytes());
    b.extend_from_slice(&string_id.to_le_bytes());
    if let Some(cs) = cell_style_id {
        b.extend_from_slice(&cs.to_le_bytes());
    }
    if let Some(ts) = text_style_id {
        b.extend_from_slice(&ts.to_le_bytes());
    }
    b
}

fn make_v5_cell_bid128(int_val: i64, exp10: i32) -> Vec<u8> {
    let mask = 1u32 << 0;
    let mut b = vec![5u8, 2u8, 0, 0, 0, 0, 0, 0];
    b.extend_from_slice(&mask.to_le_bytes());
    let sign = if int_val < 0 { 1u64 << 63 } else { 0 };
    let coeff = int_val.unsigned_abs() as u128;
    let lo = coeff as u64;
    let biased_exp = (exp10 + 6176) as u64;
    let hi = sign | ((biased_exp & 0x3fff) << 49) | (((coeff >> 64) as u64) & ((1u64 << 49) - 1));
    b.extend_from_slice(&lo.to_le_bytes());
    b.extend_from_slice(&hi.to_le_bytes());
    b
}

fn make_v5_cell_rich(rich_id: u32) -> Vec<u8> {
    let mask = 1u32 << 4;
    let mut b = vec![5u8, 9u8, 0, 0, 0, 0, 0, 0];
    b.extend_from_slice(&mask.to_le_bytes());
    b.extend_from_slice(&rich_id.to_le_bytes());
    b
}

#[test]
fn imports_table_with_headers_merges_v5_cells_rich_text_and_styles() {
    use mk_model::{Color, Fill, ObjectContent, VerticalAlign};

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut size = Vec::new();
    pb_f32(&mut size, 1, 960.0);
    pb_f32(&mut size, 2, 540.0);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    pb_bytes(&mut show, 4, &size);

    // TableStyle (id=500): чередование строк + сетка + контур
    let mut banded_fill = Vec::new();
    pb_color_rgb(&mut banded_fill, 1, 0.94, 0.95, 0.97, 1.0);
    let mut pat = Vec::new();
    pb_varint(&mut pat, 1, 1);
    let mut grid_stroke = Vec::new();
    pb_color_rgb(&mut grid_stroke, 1, 0.7, 0.7, 0.7, 1.0);
    pb_f32(&mut grid_stroke, 2, 1.5);
    pb_bytes(&mut grid_stroke, 6, &pat);
    let mut ts_props = Vec::new();
    pb_varint(&mut ts_props, 1, 1); // banded_rows = true
    pb_bytes(&mut ts_props, 2, &banded_fill);
    pb_varint(&mut ts_props, 33, 1); // v_strokes_visible
    pb_varint(&mut ts_props, 34, 1); // h_strokes_visible
    pb_varint(&mut ts_props, 38, 1); // table_border_visible
    pb_bytes(&mut ts_props, 58, &grid_stroke);
    pb_bytes(&mut ts_props, 60, &grid_stroke);
    let mut table_style = Vec::new();
    pb_bytes(&mut table_style, 1, &[]);
    pb_bytes(&mut table_style, 11, &ts_props);

    // Header row cell style (id=501): светло-серая заливка, выравнивание Middle
    let mut hr_fill = Vec::new();
    pb_color_rgb(&mut hr_fill, 1, 0.85, 0.85, 0.88, 1.0);
    let mut hr_props = Vec::new();
    pb_bytes(&mut hr_props, 1, &hr_fill);
    pb_varint(&mut hr_props, 3, 1);
    pb_varint(&mut hr_props, 8, 1); // Middle
    let mut hr_style = Vec::new();
    pb_bytes(&mut hr_style, 1, &[]);
    pb_bytes(&mut hr_style, 11, &hr_props);

    // Body cell style (id=502): пустая заливка (FillArchive {}), text_wrap = false
    let mut body_props = Vec::new();
    pb_bytes(&mut body_props, 1, &[]);
    pb_varint(&mut body_props, 3, 0);
    pb_varint(&mut body_props, 8, 2); // Bottom
    let mut body_style = Vec::new();
    pb_bytes(&mut body_style, 1, &[]);
    pb_bytes(&mut body_style, 11, &body_props);

    // HeaderStorageBucket для строк (id=510): 3 строки высотой 40, 50, 60
    let mut row_bucket = Vec::new();
    pb_varint(&mut row_bucket, 1, 0);
    for (idx, h) in [(0u64, 40.0f32), (1, 50.0), (2, 60.0)] {
        let mut hdr = Vec::new();
        pb_varint(&mut hdr, 1, idx);
        pb_f32(&mut hdr, 2, h);
        pb_varint(&mut hdr, 3, 0);
        pb_varint(&mut hdr, 4, 3);
        pb_bytes(&mut row_bucket, 2, &hdr);
    }
    let mut row_headers = Vec::new();
    pb_varint(&mut row_headers, 1, 0);
    pb_ref(&mut row_headers, 2, 510);

    // HeaderStorageBucket для столбцов (id=511): 3 столбца шириной 100, 120, 140
    let mut col_bucket = Vec::new();
    pb_varint(&mut col_bucket, 1, 0);
    for (idx, w) in [(0u64, 100.0f32), (1, 120.0), (2, 140.0)] {
        let mut hdr = Vec::new();
        pb_varint(&mut hdr, 1, idx);
        pb_f32(&mut hdr, 2, w);
        pb_varint(&mut hdr, 3, 0);
        pb_varint(&mut hdr, 4, 3);
        pb_bytes(&mut col_bucket, 2, &hdr);
    }

    // StringTable (id=512)
    let mut str_tbl = Vec::new();
    pb_varint(&mut str_tbl, 1, 1);
    pb_varint(&mut str_tbl, 2, 5);
    for (k, s) in [(1u64, "Заголовок"), (2, "Итог"), (3, "Январь")] {
        let mut e = Vec::new();
        pb_varint(&mut e, 1, k);
        pb_varint(&mut e, 2, 1);
        pb_str(&mut e, 3, s);
        pb_bytes(&mut str_tbl, 3, &e);
    }

    // RichTextTable (id=513) → RichTextPayload (id=514) → Storage (id=515)
    let mut rich_storage = Vec::new();
    pb_str(&mut rich_storage, 3, "Жирный текст");
    let mut rich_payload = Vec::new();
    pb_ref(&mut rich_payload, 1, 515);
    let mut rich_entry = Vec::new();
    pb_varint(&mut rich_entry, 1, 1);
    pb_varint(&mut rich_entry, 2, 1);
    pb_ref(&mut rich_entry, 9, 514);
    let mut rich_tbl = Vec::new();
    pb_varint(&mut rich_tbl, 1, 8);
    pb_varint(&mut rich_tbl, 2, 2);
    pb_bytes(&mut rich_tbl, 3, &rich_entry);

    // MergeRegionMap (id=516): объединяем (row=0, col=0) на 2 столбца (col_span=2, row_span=1)
    let mut cid = Vec::new();
    pb_fixed32(&mut cid, 1, 0); // row=0, col=0
    let mut tsz = Vec::new();
    pb_fixed32(&mut tsz, 1, (1u32 << 16) | 2u32); // rows=1, cols=2
    let mut crange = Vec::new();
    pb_bytes(&mut crange, 1, &cid);
    pb_bytes(&mut crange, 2, &tsz);
    let mut merge_map = Vec::new();
    pb_bytes(&mut merge_map, 1, &crange);

    // Tile (id=520): 3 строки (0: string "Заголовок" + merged + "Итог", 1: "Январь" + 123.5 + rich, 2: -42)
    let make_row_info = |row_idx: u64, cells: &[Option<Vec<u8>>]| -> Vec<u8> {
        let mut buf = Vec::new();
        let mut offs = Vec::new();
        for c in cells {
            match c {
                Some(bytes) => {
                    offs.extend_from_slice(&(buf.len() as u16).to_le_bytes());
                    buf.extend_from_slice(bytes);
                }
                None => offs.extend_from_slice(&0xffffu16.to_le_bytes()),
            }
        }
        let mut ri = Vec::new();
        pb_varint(&mut ri, 1, row_idx);
        pb_varint(&mut ri, 2, cells.iter().filter(|c| c.is_some()).count() as u64);
        pb_bytes(&mut ri, 3, &[]);
        pb_bytes(&mut ri, 4, &[]);
        pb_bytes(&mut ri, 6, &buf);
        pb_bytes(&mut ri, 7, &offs);
        ri
    };
    let mut tile = Vec::new();
    pb_varint(&mut tile, 1, 3);
    pb_varint(&mut tile, 2, 3);
    pb_varint(&mut tile, 3, 6);
    pb_varint(&mut tile, 4, 3);
    pb_bytes(&mut tile, 5, &make_row_info(0, &[Some(make_v5_cell_string(1, None, None)), None, Some(make_v5_cell_string(2, None, None))]));
    pb_bytes(&mut tile, 5, &make_row_info(1, &[Some(make_v5_cell_string(3, None, None)), Some(make_v5_cell_bid128(1235, -1)), Some(make_v5_cell_rich(1))]));
    pb_bytes(&mut tile, 5, &make_row_info(2, &[Some(make_v5_cell_bid128(-42, 0)), None, None]));

    let mut tile_entry = Vec::new();
    pb_varint(&mut tile_entry, 1, 0);
    pb_ref(&mut tile_entry, 2, 520);
    let mut tile_storage = Vec::new();
    pb_bytes(&mut tile_storage, 1, &tile_entry);
    pb_varint(&mut tile_storage, 2, 256);

    let mut data_store = Vec::new();
    pb_bytes(&mut data_store, 1, &row_headers);
    pb_ref(&mut data_store, 2, 511);
    pb_bytes(&mut data_store, 3, &tile_storage);
    pb_ref(&mut data_store, 4, 512);
    pb_ref(&mut data_store, 13, 516);
    pb_ref(&mut data_store, 17, 513);

    // TableModel (id=505)
    let mut tmodel = Vec::new();
    pb_str(&mut tmodel, 1, "tbl-1");
    pb_ref(&mut tmodel, 3, 500);
    pb_bytes(&mut tmodel, 4, &data_store);
    pb_varint(&mut tmodel, 6, 3); // rows
    pb_varint(&mut tmodel, 7, 3); // cols
    pb_str(&mut tmodel, 8, "Сводка");
    pb_varint(&mut tmodel, 9, 1); // header_rows = 1
    pb_varint(&mut tmodel, 10, 1); // header_columns = 1
    pb_varint(&mut tmodel, 11, 0);
    pb_f64(&mut tmodel, 16, 36.0);
    pb_f64(&mut tmodel, 17, 100.0);
    pb_ref(&mut tmodel, 18, 502);
    pb_ref(&mut tmodel, 19, 501);
    pb_varint(&mut tmodel, 22, 1); // table_name_enabled = true

    // TableInfo (id=506)
    let mut tinfo = Vec::new();
    pb_drawable(&mut tinfo, 1, 60.0, 80.0, 360.0, 150.0, 0.0, 3);
    pb_ref(&mut tinfo, 2, 505);

    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show));
    stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    stream.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &[506], None, &[])));
    stream.extend_from_slice(&iwa_object(500, 6003, &table_style));
    stream.extend_from_slice(&iwa_object(501, 6004, &hr_style));
    stream.extend_from_slice(&iwa_object(502, 6004, &body_style));
    stream.extend_from_slice(&iwa_object(505, 6001, &tmodel));
    stream.extend_from_slice(&iwa_object(506, 6000, &tinfo));
    stream.extend_from_slice(&iwa_object(510, 6006, &row_bucket));
    stream.extend_from_slice(&iwa_object(511, 6006, &col_bucket));
    stream.extend_from_slice(&iwa_object(512, 6005, &str_tbl));
    stream.extend_from_slice(&iwa_object(513, 6005, &rich_tbl));
    stream.extend_from_slice(&iwa_object(514, 6218, &rich_payload));
    stream.extend_from_slice(&iwa_object(515, 2001, &rich_storage));
    stream.extend_from_slice(&iwa_object(516, 6011, &merge_map));
    stream.extend_from_slice(&iwa_object(520, 6002, &tile));

    let (imported, report) = import_keynote(&zip_files(&[("Index/Document.iwa", &pack_iwa(&stream))])).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let obj = &imported.presentation.slides[0].objects[0];
    assert_eq!(obj.frame.x, 60.0);
    assert_eq!(obj.frame.y, 80.0);
    assert_eq!(obj.frame.width, 360.0);
    assert_eq!(obj.frame.height, 150.0);
    assert_eq!(obj.title.as_ref().map(|t| t.text.body.text()), Some("Сводка".into()));

    let ObjectContent::Table(t) = &obj.content else { panic!("expected Table") };
    assert_eq!(t.columns, vec![100.0, 120.0, 140.0]);
    assert_eq!(t.rows.len(), 3);
    assert_eq!(t.rows[0].height, 40.0);
    assert_eq!(t.rows[1].height, 50.0);
    assert_eq!(t.rows[2].height, 60.0);
    assert_eq!(t.header_rows, 1);
    assert_eq!(t.header_columns, 1);
    assert!(t.alternating_rows.is_some());
    assert!(matches!(t.look.as_ref().unwrap().header_row_fill, Fill::Solid { color } if color == mk_render::srgb_to_p3(Color::rgb(217, 217, 224))));
    assert_eq!(t.look.as_ref().unwrap().body_fill, Fill::None);

    // В строке 0 из-за объединения (0,0)..(0,1) ровно 2 ячейки (закрытая клетка опущена).
    assert_eq!(t.rows[0].cells.len(), 2);
    assert_eq!(t.rows[0].cells[0].col_span, 2);
    assert_eq!(t.rows[0].cells[0].raw_text(), "Заголовок");
    assert_eq!(t.rows[0].cells[1].raw_text(), "Итог");

    // Строка 1: строка, Decimal128 (123.5), rich text.
    assert_eq!(t.rows[1].cells.len(), 3);
    assert_eq!(t.rows[1].cells[0].raw_text(), "Январь");
    assert_eq!(t.rows[1].cells[1].raw_text(), "123.5");
    assert_eq!(t.rows[1].cells[1].text.vertical_align, VerticalAlign::Bottom);
    assert!(t.rows[1].cells[1].no_wrap);
    assert_eq!(t.rows[1].cells[2].raw_text(), "Жирный текст");

    // Строка 2: отрицательный Decimal128 (-42).
    assert_eq!(t.rows[2].cells[0].raw_text(), "-42");

    // Проверяем, что TableObject::layout() разместил все клетки без конфликтов.
    let layout = t.layout();
    assert_eq!(layout.owner[0][0], layout.owner[0][1]);
    assert_ne!(layout.owner[0][1], layout.owner[0][2]);
}

#[test]
fn imports_charts_with_private_p3_colors_and_reports_3d_downgrade() {
    use mk_model::{ChartKind, Color, ObjectContent};

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    // 1) 2D Column chart (id=600) с 2 сериями в столбцах и своими цветами (sRGB → P3).
    let make_series_style = |r: f32, g: f32, b: f32| -> Vec<u8> {
        let mut fill = Vec::new();
        pb_color_rgb(&mut fill, 1, r, g, b, 1.0);
        let mut ext = Vec::new();
        pb_bytes(&mut ext, 13, &fill); // columnfill
        let mut st = Vec::new();
        pb_bytes(&mut st, 1, &[]);
        pb_bytes(&mut st, 10000, &ext);
        st
    };
    let ss0 = make_series_style(0.278, 0.624, 0.973); // ~#479FF8
    let ss1 = make_series_style(0.506, 0.839, 0.329); // ~#81D654

    let mut grid = Vec::new();
    for rn in ["Q1", "Q2", "Q3"] {
        pb_str(&mut grid, 1, rn);
    }
    for cn in ["План", "Факт"] {
        pb_str(&mut grid, 2, cn);
    }
    for row in [[10.0, 20.0], [30.0, 15.0], [25.0, 18.0]] {
        let mut gr = Vec::new();
        for v in row {
            let mut gv = Vec::new();
            pb_f64(&mut gv, 1, v);
            pb_bytes(&mut gr, 1, &gv);
        }
        pb_bytes(&mut grid, 3, &gr);
    }

    // SparseReferenceArray для series_private_styles
    let mut sparse = Vec::new();
    for (idx, oid) in [(0u64, 601u64), (1, 602)] {
        let mut ent = Vec::new();
        pb_varint(&mut ent, 1, idx);
        pb_ref(&mut ent, 2, oid);
        pb_bytes(&mut sparse, 2, &ent);
    }

    // ChartNonStyle (id=603): legend=true, show_title=true, title="Продажи"
    let mut cns_ext = Vec::new();
    pb_varint(&mut cns_ext, 20, 1);
    pb_varint(&mut cns_ext, 21, 1);
    pb_str(&mut cns_ext, 23, "Продажи");
    let mut cns = Vec::new();
    pb_bytes(&mut cns, 1, &[]);
    pb_bytes(&mut cns, 10000, &cns_ext);

    // ChartParagraphStyle (id=604): Helvetica Neue 10 pt, не жирный → font_scale = 10/34
    let mut cps_cp = Vec::new();
    pb_varint(&mut cps_cp, 1, 0);
    pb_f32(&mut cps_cp, 3, 10.0);
    pb_str(&mut cps_cp, 5, "HelveticaNeue");
    let mut cps = Vec::new();
    pb_bytes(&mut cps, 1, &[]);
    pb_bytes(&mut cps, 11, &cps_cp);

    let mut vas_ext = Vec::new();
    pb_varint(&mut vas_ext, 8, 0); // label paragraph style index = 0
    let mut vas = Vec::new();
    pb_bytes(&mut vas, 1, &[]);
    pb_bytes(&mut vas, 10000, &vas_ext);

    // ValueAxisNonStyle (id=606): FormatStructArchive с decimal_places = 0, без явного steps → 4 шага
    let mut vfmt = Vec::new();
    pb_varint(&mut vfmt, 1, 256); // kNumberFormatType
    pb_varint(&mut vfmt, 2, 0);   // decimal_places = 0
    let mut vans_ext = Vec::new();
    pb_varint(&mut vans_ext, 11, 1);
    pb_bytes(&mut vans_ext, 42, &vfmt);
    let mut vans = Vec::new();
    pb_bytes(&mut vans, 1, &[]);
    pb_bytes(&mut vans, 10000, &vans_ext);

    let mut unity = Vec::new();
    pb_varint(&mut unity, 1, 1); // columnChartType2D
    pb_varint(&mut unity, 5, 2); // series_direction_by_column
    pb_bytes(&mut unity, 7, &grid);
    pb_ref(&mut unity, 10, 603);
    pb_ref(&mut unity, 13, 605); // value_axis_styles
    pb_ref(&mut unity, 14, 606); // value_axis_nonstyles
    pb_bytes(&mut unity, 18, &sparse);
    pb_ref(&mut unity, 20, 604); // paragraph_styles[0]

    let mut ch1 = Vec::new();
    pb_drawable(&mut ch1, 1, 480.0, 60.0, 400.0, 200.0, 0.0, 3);
    pb_bytes(&mut ch1, 10000, &unity);

    // 2) 3D Pie chart (id=610) → переносится как 2D Pie с записью в отчёт потерь.
    let mut unity_3d = Vec::new();
    pb_varint(&mut unity_3d, 1, 16); // pieChartType3D
    pb_varint(&mut unity_3d, 5, 2);
    pb_bytes(&mut unity_3d, 7, &grid);
    let mut ch2 = Vec::new();
    pb_drawable(&mut ch2, 1, 50.0, 300.0, 300.0, 200.0, 0.0, 3);
    pb_bytes(&mut ch2, 10000, &unity_3d);

    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show));
    stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    stream.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &[600, 610], None, &[])));
    stream.extend_from_slice(&iwa_object(600, 5021, &ch1));
    stream.extend_from_slice(&iwa_object(601, 5028, &ss0));
    stream.extend_from_slice(&iwa_object(602, 5028, &ss1));
    stream.extend_from_slice(&iwa_object(603, 5023, &cns));
    stream.extend_from_slice(&iwa_object(604, 2022, &cps));
    stream.extend_from_slice(&iwa_object(605, 5026, &vas));
    stream.extend_from_slice(&iwa_object(606, 5027, &vans));
    stream.extend_from_slice(&iwa_object(610, 5021, &ch2));

    let (imported, report) = import_keynote(&zip_files(&[("Index/Document.iwa", &pack_iwa(&stream))])).unwrap();
    let objs = &imported.presentation.slides[0].objects;
    assert_eq!(objs.len(), 2);

    let ObjectContent::Chart(c1) = &objs[0].content else { panic!("expected Chart 1") };
    assert_eq!(c1.kind, ChartKind::Column);
    assert_eq!(c1.categories, vec!["Q1", "Q2", "Q3"]);
    assert_eq!(c1.series.len(), 2);
    assert_eq!(c1.series[0].name, "План");
    assert_eq!(c1.series[0].values, vec![Some(10.0), Some(30.0), Some(25.0)]);
    assert_eq!(c1.series[1].name, "Факт");
    assert_eq!(c1.series[1].values, vec![Some(20.0), Some(15.0), Some(18.0)]);
    assert!(c1.legend);
    assert_eq!(c1.look.font_family.as_deref(), Some("Helvetica Neue"));
    assert!(!c1.look.bold);
    assert!((c1.look.font_scale - 10.0 / 34.0).abs() < 0.01, "font_scale={}", c1.look.font_scale);
    assert_eq!(c1.axes.value.steps, Some(4));
    assert_eq!(c1.axes.value.decimals, Some(0));
    assert_eq!(objs[0].title.as_ref().map(|t| t.text.body.text()), Some("Продажи".into()));
    assert_eq!(c1.colors.len(), 2);
    assert_eq!(c1.colors[0], mk_render::srgb_to_p3(Color::rgb(71, 159, 248)));
    assert_eq!(c1.colors[1], mk_render::srgb_to_p3(Color::rgb(129, 214, 84)));

    let ObjectContent::Chart(c2) = &objs[1].content else { panic!("expected Chart 2") };
    assert_eq!(c2.kind, ChartKind::Pie);
    assert!(
        report.skipped.iter().any(|s| s.contains("3D-диаграмма")),
        "expected 3D downgrade warning, got {:?}",
        report.skipped
    );
}

#[test]
fn imports_slide_background_theme_templates_and_empty_text_guide_on_960x540() {
    use mk_model::{Color, Fill, LayoutId, ObjectContent, PlaceholderKind};

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut size = Vec::new();
    pb_f32(&mut size, 1, 960.0);
    pb_f32(&mut size, 2, 540.0);
    let mut show = Vec::new();
    pb_ref(&mut show, 2, 20); // theme
    pb_bytes(&mut show, 3, &tree);
    pb_bytes(&mut show, 4, &size);

    // Тема (id=20): имя «Морская», 2 пресета цвета, 2 шаблона («Заголовок» и «Пустой»).
    let mut tss_theme = Vec::new();
    pb_str(&mut tss_theme, 3, "Морская");
    pb_color_rgb(&mut tss_theme, 10, 0.1, 0.4, 0.8, 1.0);
    pb_color_rgb(&mut tss_theme, 10, 0.9, 0.3, 0.2, 1.0);
    let mut kn_theme = Vec::new();
    pb_bytes(&mut kn_theme, 1, &tss_theme);
    pb_ref(&mut kn_theme, 2, 30); // template node «Заголовок»
    pb_ref(&mut kn_theme, 2, 31); // template node «Пустой»

    // Стиль фона шаблона (id=40): белый
    let mut white_fill = Vec::new();
    pb_color_rgb(&mut white_fill, 1, 1.0, 1.0, 1.0, 1.0);
    let mut wp = Vec::new();
    pb_bytes(&mut wp, 1, &white_fill);
    let mut white_ss = Vec::new();
    pb_bytes(&mut white_ss, 1, &[]);
    pb_bytes(&mut white_ss, 11, &wp);

    // Стиль фона слайда 1 (id=41): светло-голубой (0.9569, 0.9686, 0.9843)
    let mut blue_fill = Vec::new();
    pb_color_rgb(&mut blue_fill, 1, 0.9569, 0.9686, 0.9843, 1.0);
    let mut bp = Vec::new();
    pb_bytes(&mut bp, 1, &blue_fill);
    let mut blue_ss = Vec::new();
    pb_bytes(&mut blue_ss, 1, &[]);
    pb_bytes(&mut blue_ss, 11, &bp);

    // Шаблон «Заголовок» (slide id=300) с заполнителем заголовка (301) в координатах 960×540.
    let mut tph_sh = Vec::new();
    pb_drawable(&mut tph_sh, 1, 48.0, 200.0, 864.0, 80.0, 0.0, 3);
    let mut tph_info = Vec::new();
    pb_bytes(&mut tph_info, 1, &tph_sh);
    pb_ref(&mut tph_info, 4, 302);
    let mut tph = Vec::new();
    pb_bytes(&mut tph, 1, &tph_info);
    pb_varint(&mut tph, 2, 2); // Title
    let mut tph_st = Vec::new();
    pb_str(&mut tph_st, 3, "");

    let mut tmpl_title = Vec::new();
    pb_ref(&mut tmpl_title, 1, 40);
    pb_ref(&mut tmpl_title, 5, 301);
    pb_ref(&mut tmpl_title, 7, 301);
    pb_ref(&mut tmpl_title, 42, 301);
    pb_str(&mut tmpl_title, 10, "Заголовок");

    let mut tmpl_blank = Vec::new();
    pb_ref(&mut tmpl_blank, 1, 40);
    pb_str(&mut tmpl_blank, 10, "Пустой");

    // На слайде 1: заголовок + пустой TSWP.ShapeInfo внизу (как «Автор и дата» на src_s1.key).
    let mut s1_title_sh = Vec::new();
    pb_drawable(&mut s1_title_sh, 1, 48.0, 200.0, 864.0, 80.0, 0.0, 3);
    let mut s1_title_info = Vec::new();
    pb_bytes(&mut s1_title_info, 1, &s1_title_sh);
    pb_ref(&mut s1_title_info, 4, 402);
    let mut s1_title = Vec::new();
    pb_bytes(&mut s1_title, 1, &s1_title_info);
    pb_varint(&mut s1_title, 2, 2);
    let mut s1_title_st = Vec::new();
    pb_str(&mut s1_title_st, 3, "Привет из Keynote");

    let mut empty_bottom_sh = Vec::new();
    pb_drawable(&mut empty_bottom_sh, 1, 48.0, 460.0, 864.0, 32.0, 0.0, 3);
    let mut empty_bottom_info = Vec::new();
    pb_bytes(&mut empty_bottom_info, 1, &empty_bottom_sh);
    pb_ref(&mut empty_bottom_info, 4, 404);
    let mut empty_bottom_st = Vec::new();
    pb_str(&mut empty_bottom_st, 3, "");

    let mut slide1 = Vec::new();
    pb_ref(&mut slide1, 1, 41); // свой светло-голубой фон
    pb_ref(&mut slide1, 5, 401);
    pb_ref(&mut slide1, 7, 401);
    pb_ref(&mut slide1, 7, 403);
    pb_ref(&mut slide1, 42, 401);
    pb_ref(&mut slide1, 42, 403);
    pb_ref(&mut slide1, 17, 300); // template_slide = 300 («Заголовок»)

    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show));
    stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    stream.extend_from_slice(&iwa_object(20, 10, &kn_theme));
    stream.extend_from_slice(&iwa_object(30, 4, &make_slide_node(300, false, 1)));
    stream.extend_from_slice(&iwa_object(31, 4, &make_slide_node(310, false, 1)));
    stream.extend_from_slice(&iwa_object(40, 9, &white_ss));
    stream.extend_from_slice(&iwa_object(41, 9, &blue_ss));
    stream.extend_from_slice(&iwa_object(300, 5, &tmpl_title));
    stream.extend_from_slice(&iwa_object(301, 7, &tph));
    stream.extend_from_slice(&iwa_object(302, 2001, &tph_st));
    stream.extend_from_slice(&iwa_object(310, 5, &tmpl_blank));
    stream.extend_from_slice(&iwa_object(100, 5, &slide1));
    stream.extend_from_slice(&iwa_object(401, 7, &s1_title));
    stream.extend_from_slice(&iwa_object(402, 2001, &s1_title_st));
    stream.extend_from_slice(&iwa_object(403, 2011, &empty_bottom_info));
    stream.extend_from_slice(&iwa_object(404, 2001, &empty_bottom_st));

    let (imported, report) = import_keynote(&zip_files(&[("Index/Document.iwa", &pack_iwa(&stream))])).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert_eq!(imported.presentation.theme.name, "Морская");
    assert_eq!(imported.presentation.theme.layouts.len(), 2);
    let title_layout = imported.presentation.theme.layout(&LayoutId::from("title")).expect("title layout");
    // Координаты заполнителя макета соответствуют 960×540 (не 1920×1080!).
    assert_eq!(title_layout.objects[0].frame.width, 864.0);
    assert_eq!(imported.presentation.theme.palette.accents.len(), 2);

    let s1 = &imported.presentation.slides[0];
    assert_eq!(s1.layout, LayoutId::from("title"));
    assert!(matches!(
        s1.background,
        Some(Fill::Solid { color }) if color == mk_render::srgb_to_p3(Color::rgb(244, 247, 251))
    ));
    assert_eq!(s1.objects.len(), 2);
    // Пустой нижний текстовый блок сохранился как Text с placeholder=Subtitle (даёт серую рамку в редакторе).
    assert_eq!(s1.objects[1].placeholder, Some(PlaceholderKind::Subtitle));
    assert!(matches!(s1.objects[1].content, ObjectContent::Text(_)));
}

#[test]
fn scales_fallback_theme_layouts_when_file_has_no_templates() {
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut size = Vec::new();
    pb_f32(&mut size, 1, 960.0);
    pb_f32(&mut size, 2, 540.0);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    pb_bytes(&mut show, 4, &size);

    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show));
    stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    stream.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &[], None, &[])));

    let (imported, _) = import_keynote(&zip_files(&[("Index/Document.iwa", &pack_iwa(&stream))])).unwrap();
    let title = imported.presentation.theme.layout(&mk_model::LayoutId::from("title")).unwrap();
    for o in &title.objects {
        assert!(
            o.frame.x + o.frame.width <= 961.0 && o.frame.y + o.frame.height <= 541.0,
            "layout object exceeds 960x540: {:?}",
            o.frame
        );
    }
}

#[test]
fn survives_malformed_table_and_chart_without_panic() {
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    // Таблица с миллионом строк и обрезанными буферами v5.
    let mut ri = Vec::new();
    pb_varint(&mut ri, 1, 0);
    pb_bytes(&mut ri, 6, &[5, 2, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 1, 2]); // битая маска и короткий буфер
    pb_bytes(&mut ri, 7, &[0, 0, 100, 0]);
    let mut tile = Vec::new();
    pb_bytes(&mut tile, 5, &ri);
    let mut te = Vec::new();
    pb_varint(&mut te, 1, 0);
    pb_ref(&mut te, 2, 703);
    let mut ts = Vec::new();
    pb_bytes(&mut ts, 1, &te);
    let mut ds = Vec::new();
    pb_bytes(&mut ds, 3, &ts);
    let mut tmodel = Vec::new();
    pb_bytes(&mut tmodel, 4, &ds);
    pb_varint(&mut tmodel, 6, 1_000_000);
    pb_varint(&mut tmodel, 7, 1_000_000);
    let mut tinfo = Vec::new();
    pb_drawable(&mut tinfo, 1, 0.0, 0.0, 200.0, 100.0, 0.0, 3);
    pb_ref(&mut tinfo, 2, 702);

    // Диаграмма с NaN/Inf и пустым grid.
    let mut gv = Vec::new();
    pb_f64(&mut gv, 1, f64::NAN);
    let mut gr = Vec::new();
    pb_bytes(&mut gr, 1, &gv);
    let mut grid = Vec::new();
    pb_bytes(&mut grid, 3, &gr);
    let mut unity = Vec::new();
    pb_varint(&mut unity, 1, 999);
    pb_bytes(&mut unity, 7, &grid);
    let mut ch = Vec::new();
    pb_drawable(&mut ch, 1, 0.0, 0.0, 200.0, 100.0, 0.0, 3);
    pb_bytes(&mut ch, 10000, &unity);

    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show));
    stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    stream.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &[701, 704], None, &[])));
    stream.extend_from_slice(&iwa_object(701, 6000, &tinfo));
    stream.extend_from_slice(&iwa_object(702, 6001, &tmodel));
    stream.extend_from_slice(&iwa_object(703, 6002, &tile));
    stream.extend_from_slice(&iwa_object(704, 5021, &ch));

    let (imported, report) = import_keynote(&zip_files(&[("Index/Document.iwa", &pack_iwa(&stream))])).unwrap();
    assert_eq!(imported.presentation.slides[0].objects.len(), 2);
    assert!(report.skipped.iter().any(|s| s.contains("пределу")));
}

#[test]
fn stops_table_and_chart_repetition_bombs_and_overlapping_merges_fast() {
    use std::time::Instant;

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    // 1) Бомба таблиц: 2000 TableInfo на одну модель (100×50 = 5000 ячеек)
    //    + 500 дублей одного tile_id + 10 000 перекрывающихся merge_regions.
    let mut merge_map = Vec::new();
    for i in 0..10_000u32 {
        let r = i % 90;
        let c = (i / 90) % 40;
        let mut cid = Vec::new();
        pb_fixed32(&mut cid, 1, ((c & 0xff) << 16) | (r & 0xffff));
        let mut tsz = Vec::new();
        pb_fixed32(&mut tsz, 1, (10u32 << 16) | 10u32); // 10×10 перекрывающихся областей
        let mut crange = Vec::new();
        pb_bytes(&mut crange, 1, &cid);
        pb_bytes(&mut crange, 2, &tsz);
        pb_bytes(&mut merge_map, 1, &crange);
    }

    let mut tile = Vec::new();
    let mut row_buf = make_v5_cell_string(1, None, None);
    let mut row_offs = Vec::new();
    for _ in 0..50 {
        row_offs.extend_from_slice(&0u16.to_le_bytes());
    }
    row_buf.extend_from_slice(&[0; 16]);
    for r in 0..100u64 {
        let mut ri = Vec::new();
        pb_varint(&mut ri, 1, r);
        pb_bytes(&mut ri, 6, &row_buf);
        pb_bytes(&mut ri, 7, &row_offs);
        pb_bytes(&mut tile, 5, &ri);
    }
    let mut tile_storage = Vec::new();
    for _ in 0..500 {
        let mut te = Vec::new();
        pb_varint(&mut te, 1, 0); // один и тот же tile_id = 0
        pb_ref(&mut te, 2, 803);
        pb_bytes(&mut tile_storage, 1, &te);
    }
    pb_varint(&mut tile_storage, 2, 256);

    let mut ds = Vec::new();
    pb_bytes(&mut ds, 3, &tile_storage);
    pb_ref(&mut ds, 13, 804);

    let mut tmodel = Vec::new();
    pb_bytes(&mut tmodel, 4, &ds);
    pb_varint(&mut tmodel, 6, 100);
    pb_varint(&mut tmodel, 7, 50);

    let mut tbl_stream = Vec::new();
    tbl_stream.extend_from_slice(&iwa_object(1, 1, &doc));
    tbl_stream.extend_from_slice(&iwa_object(2, 2, &show));
    tbl_stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    tbl_stream.extend_from_slice(&iwa_object(802, 6001, &tmodel));
    tbl_stream.extend_from_slice(&iwa_object(803, 6002, &tile));
    tbl_stream.extend_from_slice(&iwa_object(804, 6011, &merge_map));

    let mut tbl_ids = Vec::with_capacity(2000);
    for i in 0..2000u64 {
        let id = 2000 + i;
        tbl_ids.push(id);
        let mut ti = Vec::new();
        pb_drawable(&mut ti, 1, 0.0, 0.0, 200.0, 100.0, 0.0, 3);
        pb_ref(&mut ti, 2, 802); // все 2000 указывают на одну TableModel
        tbl_stream.extend_from_slice(&iwa_object(id, 6000, &ti));
    }
    tbl_stream.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &tbl_ids, None, &[])));

    let t0 = Instant::now();
    let (doc_tbl, rep_tbl) =
        import_keynote(&zip_files(&[("Index/Document.iwa", &pack_iwa(&tbl_stream))])).unwrap();
    assert!(t0.elapsed().as_secs() < 5, "2000 tables bomb took {:?}", t0.elapsed());
    assert_eq!(doc_tbl.presentation.slides[0].objects.len(), 1, "duplicate table models must be skipped");
    assert!(
        rep_tbl.skipped.iter().any(|s| s.contains("предел")),
        "expected limit warning for table bomb, got {:?}",
        rep_tbl.skipped
    );
    // Проверяем, что перекрывающиеся объединения не сломали сетку.
    if let mk_model::ObjectContent::Table(t) = &doc_tbl.presentation.slides[0].objects[0].content {
        let _ = t.layout();
    } else {
        panic!("expected Table");
    }

    // 2) Бомба диаграмм: 2000 ChartDrawable с большой сеткой (20×10 = 200 точек → 400 000 точек > лимит)
    //    и 2000 диаграмм, ссылающихся на один mediator.
    let mut big_grid = Vec::new();
    for r in 0..20 {
        pb_str(&mut big_grid, 1, &format!("R{r}"));
        let mut gr = Vec::new();
        for c in 0..10 {
            let mut gv = Vec::new();
            pb_f64(&mut gv, 1, (r * 10 + c) as f64);
            pb_bytes(&mut gr, 1, &gv);
        }
        pb_bytes(&mut big_grid, 3, &gr);
    }
    let mut unity_shared_grid = Vec::new();
    pb_varint(&mut unity_shared_grid, 1, 1);
    pb_varint(&mut unity_shared_grid, 5, 2);
    pb_bytes(&mut unity_shared_grid, 7, &big_grid);

    let mut ch_stream = Vec::new();
    ch_stream.extend_from_slice(&iwa_object(1, 1, &doc));
    ch_stream.extend_from_slice(&iwa_object(2, 2, &show));
    ch_stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    let mut ch_ids = Vec::with_capacity(2000);
    for i in 0..2000u64 {
        let id = 5000 + i;
        ch_ids.push(id);
        let mut ch = Vec::new();
        pb_drawable(&mut ch, 1, 0.0, 0.0, 300.0, 200.0, 0.0, 3);
        pb_bytes(&mut ch, 10000, &unity_shared_grid);
        ch_stream.extend_from_slice(&iwa_object(id, 5021, &ch));
    }
    ch_stream.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &ch_ids, None, &[])));

    let t1 = Instant::now();
    let (doc_ch, rep_ch) =
        import_keynote(&zip_files(&[("Index/Document.iwa", &pack_iwa(&ch_stream))])).unwrap();
    assert!(t1.elapsed().as_secs() < 5, "2000 charts bomb took {:?}", t1.elapsed());
    assert!(
        doc_ch.presentation.slides[0].objects.len() < 2000,
        "chart budget must stop before 2000 charts"
    );
    assert!(
        rep_ch.skipped.iter().any(|s| s.contains("предел")),
        "expected limit warning for chart bomb, got {:?}",
        rep_ch.skipped
    );
}

#[test]
fn never_copies_theme_images_or_template_backgrounds_into_media() {
    use mk_model::{Fill, ObjectContent, PlaceholderKind};

    let png = make_tiny_png();

    // Metadata с 4 картинками с обычными (не "placeholder") именами:
    // 901 = фон-картинка шаблона, 902 = картинка-объект шаблона, 903 = заливка фигуры шаблона,
    // 904 = пользовательская картинка на слайде.
    let mut meta = Vec::new();
    for (did, fname) in [
        (901u64, "wood-texture.png"),
        (902, "company-logo.png"),
        (903, "tile-pattern.png"),
        (904, "user-photo.png"),
    ] {
        let mut dm = Vec::new();
        pb_varint(&mut dm, 1, did);
        pb_str(&mut dm, 3, fname);
        pb_str(&mut dm, 4, fname);
        pb_bytes(&mut meta, 4, &dm);
    }

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut size = Vec::new();
    pb_f32(&mut size, 1, 960.0);
    pb_f32(&mut size, 2, 540.0);
    let mut show = Vec::new();
    pb_ref(&mut show, 2, 20);
    pb_bytes(&mut show, 3, &tree);
    pb_bytes(&mut show, 4, &size);

    // Тема (20) с шаблоном (node 30 -> slide 300)
    let mut tss_theme = Vec::new();
    pb_str(&mut tss_theme, 3, "Дерево");
    let mut kn_theme = Vec::new();
    pb_bytes(&mut kn_theme, 1, &tss_theme);
    pb_ref(&mut kn_theme, 2, 30);

    // Фон шаблона — ImageFillArchive с data_id=901 ("wood-texture.png")
    let mut img_fill_bg = Vec::new();
    pb_varint(&mut img_fill_bg, 2, 3); // Cover
    pb_ref(&mut img_fill_bg, 6, 901);
    let mut fill_bg = Vec::new();
    pb_bytes(&mut fill_bg, 3, &img_fill_bg);
    let mut ss_props = Vec::new();
    pb_bytes(&mut ss_props, 1, &fill_bg);
    let mut tmpl_ss = Vec::new();
    pb_bytes(&mut tmpl_ss, 1, &[]);
    pb_bytes(&mut tmpl_ss, 11, &ss_props);

    // Стиль слайда 1 (41) наследует стиль фона шаблона (parent = 40) — картинка темы не должна просочиться!
    let mut slide_ss_super = Vec::new();
    pb_ref(&mut slide_ss_super, 3, 40);
    let mut slide_ss = Vec::new();
    pb_bytes(&mut slide_ss, 1, &slide_ss_super);

    // Объект-картинка в шаблоне (301) с обычным именем "company-logo.png" (data_id=902)
    let mut tmpl_img = Vec::new();
    pb_drawable(&mut tmpl_img, 1, 20.0, 20.0, 200.0, 100.0, 0.0, 3);
    pb_ref(&mut tmpl_img, 11, 902);

    // Фигура в шаблоне (302) со стилем заливки-картинки "tile-pattern.png" (data_id=903)
    let mut img_fill_sh = Vec::new();
    pb_ref(&mut img_fill_sh, 6, 903);
    let mut fill_sh = Vec::new();
    pb_bytes(&mut fill_sh, 3, &img_fill_sh);
    let mut sh_props = Vec::new();
    pb_bytes(&mut sh_props, 1, &fill_sh);
    let mut sh_style = Vec::new();
    pb_bytes(&mut sh_style, 1, &[]);
    pb_bytes(&mut sh_style, 11, &sh_props);
    let mut tmpl_shape = Vec::new();
    pb_drawable(&mut tmpl_shape, 1, 300.0, 20.0, 150.0, 150.0, 0.0, 3);
    pb_ref(&mut tmpl_shape, 2, 303);

    let mut tmpl_slide = Vec::new();
    pb_ref(&mut tmpl_slide, 1, 40);
    pb_ref(&mut tmpl_slide, 7, 301);
    pb_ref(&mut tmpl_slide, 7, 302);
    pb_ref(&mut tmpl_slide, 42, 301);
    pb_ref(&mut tmpl_slide, 42, 302);
    pb_str(&mut tmpl_slide, 10, "Заголовок и фото");

    // Вариант A: слайд пользователя БЕЗ своих картинок → media должно быть абсолютно пустым!
    let mut s1_empty = Vec::new();
    pb_ref(&mut s1_empty, 1, 41);
    pb_ref(&mut s1_empty, 17, 300);

    let mut base_stream = Vec::new();
    base_stream.extend_from_slice(&iwa_object(1, 1, &doc));
    base_stream.extend_from_slice(&iwa_object(2, 2, &show));
    base_stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    base_stream.extend_from_slice(&iwa_object(20, 10, &kn_theme));
    base_stream.extend_from_slice(&iwa_object(30, 4, &make_slide_node(300, false, 1)));
    base_stream.extend_from_slice(&iwa_object(40, 9, &tmpl_ss));
    base_stream.extend_from_slice(&iwa_object(41, 9, &slide_ss));
    base_stream.extend_from_slice(&iwa_object(300, 5, &tmpl_slide));
    base_stream.extend_from_slice(&iwa_object(301, 3005, &tmpl_img));
    base_stream.extend_from_slice(&iwa_object(302, 3004, &tmpl_shape));
    base_stream.extend_from_slice(&iwa_object(303, 3015, &sh_style));

    let mut stream_a = base_stream.clone();
    stream_a.extend_from_slice(&iwa_object(100, 5, &s1_empty));

    let meta_iwa = pack_iwa(&iwa_object(999, 11006, &meta));
    let key_a = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&stream_a)),
        ("Index/Metadata.iwa", &meta_iwa),
        ("Data/wood-texture.png", &png),
        ("Data/company-logo.png", &png),
        ("Data/tile-pattern.png", &png),
        ("Data/user-photo.png", &png),
    ]);

    let (doc_a, rep_a) = import_keynote(&key_a).unwrap();
    assert!(doc_a.media.is_empty(), "theme images must NEVER enter MediaLibrary, got {}", doc_a.media.len());
    assert!(
        rep_a.skipped.iter().any(|s| s.contains("картинки темы не перенесены")),
        "expected 'картинки темы не перенесены' in report, got {:?}",
        rep_a.skipped
    );
    let tmpl_layout = doc_a.presentation.theme.layout(&mk_model::LayoutId::from("title-photo")).unwrap();
    assert!(tmpl_layout.background.is_none());
    assert_eq!(tmpl_layout.objects[0].placeholder, Some(PlaceholderKind::Media));
    if let ObjectContent::Shape(sh) = &tmpl_layout.objects[1].content {
        assert_eq!(sh.fill, Fill::None);
    }

    // Вариант B: на слайде пользователя лежит своя картинка ("user-photo.png", data_id=904) →
    // в MediaLibrary попадает ТОЛЬКО картинка пользователя (len == 1), картинки темы по-прежнему не копируются!
    let mut user_img = Vec::new();
    pb_drawable(&mut user_img, 1, 50.0, 50.0, 300.0, 200.0, 0.0, 3);
    pb_ref(&mut user_img, 11, 904);
    let mut s1_with_user = s1_empty;
    pb_ref(&mut s1_with_user, 7, 401);
    pb_ref(&mut s1_with_user, 42, 401);

    let mut stream_b = base_stream;
    stream_b.extend_from_slice(&iwa_object(100, 5, &s1_with_user));
    stream_b.extend_from_slice(&iwa_object(401, 3005, &user_img));

    let key_b = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&stream_b)),
        ("Index/Metadata.iwa", &meta_iwa),
        ("Data/wood-texture.png", &png),
        ("Data/company-logo.png", &png),
        ("Data/tile-pattern.png", &png),
        ("Data/user-photo.png", &png),
    ]);
    let (doc_b, _) = import_keynote(&key_b).unwrap();
    assert_eq!(doc_b.media.len(), 1, "only user slide image should be imported");
    assert!(matches!(doc_b.presentation.slides[0].objects[0].content, ObjectContent::Image(_)));
}

fn pb_transition(
    effect: &str,
    duration_s: f64,
    direction: u32,
    delay_s: f64,
    is_automatic: bool,
    color_srgb: Option<(f32, f32, f32)>,
    fade_unmatched: Option<bool>,
    text_delivery_type: Option<u32>,
) -> Vec<u8> {
    let mut anim = Vec::new();
    pb_str(&mut anim, 1, "Transition");
    pb_str(&mut anim, 2, effect);
    pb_f64(&mut anim, 3, duration_s);
    if direction != 0 {
        pb_varint(&mut anim, 4, direction as u64);
    }
    pb_f64(&mut anim, 5, delay_s);
    pb_varint(&mut anim, 6, u64::from(is_automatic));
    if let Some((r, g, b)) = color_srgb {
        let mut c = Vec::new();
        pb_varint(&mut c, 1, 1); // RGB
        pb_f32(&mut c, 3, r);
        pb_f32(&mut c, 4, g);
        pb_f32(&mut c, 5, b);
        pb_f32(&mut c, 6, 1.0);
        pb_varint(&mut c, 12, 1); // sRGB
        pb_bytes(&mut anim, 7, &c);
    }

    let mut attrs = Vec::new();
    pb_bytes(&mut attrs, 8, &anim);
    if let Some(fu) = fade_unmatched {
        pb_varint(&mut attrs, 13, u64::from(fu));
    }
    if let Some(td) = text_delivery_type {
        pb_varint(&mut attrs, 16, td as u64);
    }

    let mut trans = Vec::new();
    pb_bytes(&mut trans, 2, &attrs);
    trans
}

fn pb_build_chunk(build_id: u64, delay_s: f64, duration_s: f64, automatic: bool, referent: bool) -> Vec<u8> {
    let mut ch = Vec::new();
    pb_ref(&mut ch, 1, build_id);
    pb_f64(&mut ch, 3, delay_s);
    pb_f64(&mut ch, 4, duration_s);
    pb_varint(&mut ch, 5, u64::from(automatic));
    pb_varint(&mut ch, 6, u64::from(referent));
    ch
}

fn pb_motion_path_source(pts: &[(f32, f32)], curved_handle: Option<(f32, f32)>) -> Vec<u8> {
    let mut sub = Vec::new();
    for (i, &(x, y)) in pts.iter().enumerate() {
        let mut node = Vec::new();
        let mut pt = Vec::new();
        pb_f32(&mut pt, 1, x);
        pb_f32(&mut pt, 2, y);
        let h_out = if i == 0 {
            if let Some((hx, hy)) = curved_handle {
                let mut h = Vec::new();
                pb_f32(&mut h, 1, hx);
                pb_f32(&mut h, 2, hy);
                h
            } else {
                pt.clone()
            }
        } else {
            pt.clone()
        };
        pb_bytes(&mut node, 1, &pt);
        pb_bytes(&mut node, 2, &pt);
        pb_bytes(&mut node, 3, &h_out);
        pb_varint(&mut node, 4, 1);
        pb_bytes(&mut sub, 1, &node);
    }
    pb_varint(&mut sub, 2, 0);
    let mut eb = Vec::new();
    pb_bytes(&mut eb, 1, &sub);
    let mut ps = Vec::new();
    pb_bytes(&mut ps, 8, &eb);
    ps
}

#[test]
fn imports_transitions_directions_magic_move_color_automatic_and_fallback() {
    use mk_model::{Color, Direction, TextUnit, TransitionEffect, TransitionTrigger};

    // 6 слайдов + loop_show = false, затем вариант с loop_show = true.
    let build_deck = |loop_show: bool| -> Vec<u8> {
        let mut s = Vec::new();
        let mut doc = Vec::new();
        pb_ref(&mut doc, 2, 2);
        s.extend_from_slice(&iwa_object(1, 1, &doc));

        let mut show = Vec::new();
        let mut tree = Vec::new();
        for nid in 10..=15 {
            pb_ref(&mut tree, 2, nid);
        }
        pb_bytes(&mut show, 3, &tree);
        let mut sz = Vec::new();
        pb_f32(&mut sz, 1, 1920.0);
        pb_f32(&mut sz, 2, 1080.0);
        pb_bytes(&mut show, 4, &sz);
        pb_varint(&mut show, 8, u64::from(loop_show));
        s.extend_from_slice(&iwa_object(2, 2, &show));

        for (i, nid) in (10u64..=15).enumerate() {
            s.extend_from_slice(&iwa_object(nid, 4, &make_slide_node(100 + i as u64, false, 1)));
        }

        // Slide 1 -> Slide 2: Push Left (12), 1.2s, OnClick
        let mut sl1 = Vec::new();
        pb_bytes(&mut sl1, 4, &pb_transition("apple:push", 1.2, 12, 0.5, false, None, None, None));
        s.extend_from_slice(&iwa_object(100, 5, &sl1));

        // Slide 2 -> Slide 3: MoveIn (`apple:slide`) Right (11), 0.8s, Automatic delay 0.5s
        let mut sl2 = Vec::new();
        pb_bytes(&mut sl2, 4, &pb_transition("apple:slide", 0.8, 11, 0.5, true, None, None, None));
        s.extend_from_slice(&iwa_object(101, 5, &sl2));

        // Slide 3 -> Slide 4: FadeThroughColor (sRGB blue)
        let mut sl3 = Vec::new();
        pb_bytes(
            &mut sl3,
            4,
            &pb_transition("com.apple.iWork.Keynote.BLTFadeThruColor", 1.0, 0, 0.0, false, Some((0.0, 0.43, 0.71)), None, None),
        );
        s.extend_from_slice(&iwa_object(102, 5, &sl3));

        // Slide 4 -> Slide 5: MagicMove fade_unmatched=false, Word
        let mut sl4 = Vec::new();
        pb_bytes(
            &mut sl4,
            4,
            &pb_transition("apple:magic-move", 1.5, 0, 0.0, false, None, Some(false), Some(2)),
        );
        s.extend_from_slice(&iwa_object(103, 5, &sl4));

        // Slide 5 -> Slide 6: Flip (`apple:revolve`, Keynote «Зеркально») Right (11), 1.2s
        let mut sl5 = Vec::new();
        pb_bytes(&mut sl5, 4, &pb_transition("apple:revolve", 1.2, 11, 0.0, false, None, None, None));
        s.extend_from_slice(&iwa_object(104, 5, &sl5));

        // Slide 6 (последний): неподдержанный `apple:shimmer` («Мерцание») -> Dissolve (при loop_show=true уйдёт на слайд 1)
        let mut sl6 = Vec::new();
        pb_bytes(&mut sl6, 4, &pb_transition("apple:shimmer", 0.9, 0, 0.0, false, None, None, None));
        s.extend_from_slice(&iwa_object(105, 5, &sl6));

        zip_files(&[("Index/Document.iwa", &pack_iwa(&s))])
    };

    // Переход остаётся на слайде, с которого уходим, — как в Keynote, без сдвига.
    for loop_show in [false, true] {
        let (doc, rep) = import_keynote(&build_deck(loop_show)).expect("import failed");
        let slides = &doc.presentation.slides;
        assert_eq!(slides.len(), 6);

        let t1 = slides[0].transition.as_ref().expect("slide 1 transition");
        assert_eq!(t1.effect, TransitionEffect::Push { direction: Direction::Left });
        assert_eq!(t1.duration_ms, 1200);
        assert_eq!(t1.trigger, TransitionTrigger::OnClick);

        let t2 = slides[1].transition.as_ref().expect("slide 2 transition");
        assert_eq!(t2.effect, TransitionEffect::MoveIn { direction: Direction::Right });
        assert_eq!(t2.duration_ms, 800);
        assert_eq!(t2.trigger, TransitionTrigger::Automatic { delay_ms: 500 });

        let t3 = slides[2].transition.as_ref().expect("slide 3 transition");
        match t3.effect {
            TransitionEffect::FadeThroughColor { color } => {
                // sRGB (0, 110, 181) переведён в P3 (R > 0), а не оставлен сырым.
                assert!(color.r > 20 && color.b > 160, "expected P3-converted blue, got {color:?}");
                assert_ne!(color, Color::rgb(0, 110, 181));
            }
            ref other => panic!("expected FadeThroughColor, got {other:?}"),
        }

        let t4 = slides[3].transition.as_ref().expect("slide 4 transition");
        assert_eq!(t4.effect, TransitionEffect::MagicMove { fade_unmatched: false, matching: TextUnit::Word });
        assert_eq!(t4.duration_ms, 1500);

        let t5 = slides[4].transition.as_ref().expect("slide 5 transition");
        assert_eq!(t5.effect, TransitionEffect::Flip { direction: Direction::Right, bounce: true });
        assert_eq!(t5.duration_ms, 1200);

        // Последний слайд хранит свой переход и без повтора показа, как Keynote.
        assert_eq!(slides[5].transition.as_ref().map(|t| &t.effect), Some(&TransitionEffect::Dissolve));

        let joined = rep.skipped.join("\n");
        assert!(joined.contains("apple:shimmer") && joined.contains("растворением"), "{joined}");
        assert!(!joined.contains("последнем слайде"), "{joined}");
    }
}

#[test]
fn imports_builds_actions_triggers_delivery_range_and_order() {
    use mk_model::{
        Acceleration, BuildDelivery, BuildEffect, BuildPhase, BuildTrigger, Direction, Emphasis,
        ParagraphRange, PathPoint, TextAnimation, TextOrder, TextUnit,
    };

    let mut s = Vec::new();
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    s.extend_from_slice(&iwa_object(1, 1, &doc));

    let mut show = Vec::new();
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    pb_bytes(&mut show, 3, &tree);
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, 1920.0);
    pb_f32(&mut sz, 2, 1080.0);
    pb_bytes(&mut show, 4, &sz);
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));

    // 3 объекта: фигура 300, фигура 301, текст с 3 абзацами 302
    let mut sh1 = Vec::new();
    pb_drawable(&mut sh1, 1, 100.0, 100.0, 300.0, 180.0, 0.0, 3);
    let mut sh1_wrap = Vec::new();
    pb_bytes(&mut sh1_wrap, 1, &sh1);
    s.extend_from_slice(&iwa_object(300, 2011, &sh1_wrap));

    let mut sh2 = Vec::new();
    pb_drawable(&mut sh2, 1, 500.0, 100.0, 200.0, 200.0, 0.0, 3);
    let mut sh2_wrap = Vec::new();
    pb_bytes(&mut sh2_wrap, 1, &sh2);
    s.extend_from_slice(&iwa_object(301, 2011, &sh2_wrap));

    let mut tb = Vec::new();
    pb_drawable(&mut tb, 1, 100.0, 400.0, 600.0, 300.0, 0.0, 3);
    let mut tb_wrap = Vec::new();
    pb_bytes(&mut tb_wrap, 1, &tb);
    pb_ref(&mut tb_wrap, 2, 303);
    s.extend_from_slice(&iwa_object(302, 2011, &tb_wrap));
    s.extend_from_slice(&iwa_object(303, 2001, &make_storage("Пункт 1\nПункт 2\nПункт 3")));

    // Хелпер для KN.BuildArchive
    let make_build = |drawable: u64,
                      delivery: &str,
                      anim_type: &str,
                      effect: &str,
                      dur_s: f64,
                      dir: u32,
                      extra_attrs: &dyn Fn(&mut Vec<u8>)| {
        let mut anim = Vec::new();
        pb_str(&mut anim, 1, anim_type);
        pb_str(&mut anim, 2, effect);
        pb_f64(&mut anim, 3, dur_s);
        if dir != 0 {
            pb_varint(&mut anim, 4, dir as u64);
        }
        let mut attrs = Vec::new();
        pb_bytes(&mut attrs, 18, &anim);
        extra_attrs(&mut attrs);

        let mut b = Vec::new();
        pb_ref(&mut b, 1, drawable);
        pb_str(&mut b, 2, delivery);
        pb_bytes(&mut b, 4, &attrs);
        b
    };

    // 500: MoveIn Right (OnClick, 0.8s) на 300
    s.extend_from_slice(&iwa_object(500, 8, &make_build(300, "All at Once", "In", "apple:move in character", 0.8, 11, &|_| {})));
    // 501: Dissolve (WithPrevious, 0.6s, text by Word) на 301
    s.extend_from_slice(&iwa_object(501, 8, &make_build(301, "All at Once", "In", "apple:dissolve character", 0.6, 0, &|a| {
        pb_varint(a, 20, 2); // ByWord
    })));
    // 502: Action Move curved + align_to_path (AfterPrevious 300ms, EaseInOut) на 300
    s.extend_from_slice(&iwa_object(502, 8, &make_build(300, "All at Once", "Action", "apple:action-motion-path", 1.0, 0, &|a| {
        pb_varint(a, 13, 3); // EaseInOut
        pb_varint(a, 14, 1); // curved
        pb_bytes(a, 22, &pb_motion_path_source(&[(0.0, 0.0), (200.0, 100.0)], Some((80.0, 20.0))));
        pb_varint(a, 37, 1); // align_to_path
    })));
    // 503: Action Rotate 90° CCW (32) -> -90°, EaseIn, AfterPrevious 200ms на 300
    s.extend_from_slice(&iwa_object(503, 8, &make_build(300, "All at Once", "Action", "apple:action-rotation", 0.7, 0, &|a| {
        pb_f64(a, 9, 90.0);
        pb_varint(a, 10, 32); // CCW
        pb_varint(a, 13, 1); // EaseIn
    })));
    // 504: Action Scale 1.5 -> 150%, EaseOut на 300
    s.extend_from_slice(&iwa_object(504, 8, &make_build(300, "All at Once", "Action", "apple:action-scale", 0.5, 0, &|a| {
        pb_f64(a, 11, 1.5);
        pb_varint(a, 13, 2); // EaseOut
    })));
    // 505: Action Opacity 40.0 -> 0.4, None на 300
    s.extend_from_slice(&iwa_object(505, 8, &make_build(300, "All at Once", "Action", "apple:action-opacity", 0.5, 0, &|a| {
        pb_f64(a, 12, 40.0);
        pb_varint(a, 13, 0); // None
    })));
    // 506: Action Pulse на 301
    s.extend_from_slice(&iwa_object(506, 8, &make_build(301, "All at Once", "Action", "apple:action-pulse", 0.5, 0, &|_| {})));
    // 507: Text By Paragraph с диапазоном 0..=1 (шаги 1..=2) на 302 (два подряд чанка)
    s.extend_from_slice(&iwa_object(507, 8, &make_build(302, "By Paragraph", "In", "apple:bc-appear", 0.4, 0, &|a| {
        pb_varint(a, 27, 0);
        pb_varint(a, 28, 1);
    })));
    // 508: Keyboard Backward, cursor=false на 302
    s.extend_from_slice(&iwa_object(508, 8, &make_build(302, "All at Once", "In", "apple:keyboard", 2.5, 0, &|a| {
        pb_varint(a, 21, 2); // Backward
        pb_varint(a, 36, 0); // cursor=false
    })));
    // 509: Out Wipe Left (12) на 300
    s.extend_from_slice(&iwa_object(509, 8, &make_build(300, "All at Once", "Out", "apple:wipe", 0.9, 12, &|_| {})));
    // 510: Неподдержанный In эффект -> Dissolve + отчёт
    s.extend_from_slice(&iwa_object(510, 8, &make_build(301, "All at Once", "In", "apple:anvil", 1.0, 0, &|_| {})));
    // 511: Неподдержанное действие -> пропущено + отчёт
    s.extend_from_slice(&iwa_object(511, 8, &make_build(301, "All at Once", "Action", "apple:action-magic", 1.0, 0, &|_| {})));

    // BuildChunks (поле 43) задают точный порядок и триггеры:
    let chunks: &[(u64, u64, f64, f64, bool, bool)] = &[
        (600, 500, 0.0, 0.8, false, true),
        (601, 501, 0.0, 0.6, true, false), // WithPrevious!
        (602, 502, 0.3, 1.0, true, true),  // AfterPrevious 300ms
        (603, 503, 0.2, 0.7, true, true),  // AfterPrevious 200ms
        (604, 504, 0.0, 0.5, true, true),
        (605, 505, 0.0, 0.5, true, true),
        (606, 506, 0.0, 0.5, false, true),
        (607, 507, 0.0, 0.4, false, true), // чанк 1 из 2 для 507
        (608, 507, 0.0, 0.4, false, true), // чанк 2 из 2 для 507 — схлопывается!
        (609, 508, 0.0, 2.5, false, true),
        (610, 509, 0.0, 0.9, false, true),
        (611, 510, 0.0, 1.0, false, true),
        (612, 511, 0.0, 1.0, false, true),
    ];
    for &(cid, bid, delay, dur, auto, refr) in chunks {
        s.extend_from_slice(&iwa_object(cid, 153, &pb_build_chunk(bid, delay, dur, auto, refr)));
    }

    let mut sl1 = Vec::new();
    for oid in [300, 301, 302] {
        pb_ref(&mut sl1, 7, oid);
        pb_ref(&mut sl1, 42, oid);
    }
    for bid in 500..=511 {
        pb_ref(&mut sl1, 2, bid);
    }
    for &(cid, ..) in chunks {
        pb_ref(&mut sl1, 43, cid);
    }
    s.extend_from_slice(&iwa_object(100, 5, &sl1));

    let key = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (doc, rep) = import_keynote(&key).expect("import failed");
    let slide = &doc.presentation.slides[0];
    assert_eq!(slide.objects.len(), 3);
    let (id0, id1, id2) = (&slide.objects[0].id, &slide.objects[1].id, &slide.objects[2].id);

    // 11 перенесённых сборок (511 пропущено, два чанка 507 схлопнуты в 1).
    assert_eq!(slide.builds.len(), 11, "builds: {:?}", slide.builds);

    assert_eq!(slide.builds[0].object, *id0);
    assert_eq!(slide.builds[0].phase, BuildPhase::In);
    assert_eq!(slide.builds[0].effect, BuildEffect::MoveIn { direction: Direction::Right, bounce: true });
    assert_eq!(slide.builds[0].trigger, BuildTrigger::OnClick);
    assert_eq!(slide.builds[0].duration_ms, 800);

    assert_eq!(slide.builds[1].object, *id1);
    assert_eq!(slide.builds[1].effect, BuildEffect::Dissolve);
    assert_eq!(slide.builds[1].trigger, BuildTrigger::WithPrevious);
    assert_eq!(slide.builds[1].text_animation, Some(TextAnimation { unit: TextUnit::Word, delay_ms: None }));

    assert_eq!(slide.builds[2].phase, BuildPhase::Action);
    assert_eq!(
        slide.builds[2].effect,
        BuildEffect::Move {
            points: vec![PathPoint { x: 200.0, y: 100.0 }],
            curved: true,
            align_to_path: true,
            acceleration: Acceleration::EaseInOut,
        }
    );
    assert_eq!(slide.builds[2].trigger, BuildTrigger::AfterPrevious { delay_ms: 300 });

    assert_eq!(
        slide.builds[3].effect,
        BuildEffect::Rotate { degrees: -90.0, acceleration: Acceleration::EaseIn }
    );
    assert_eq!(slide.builds[3].trigger, BuildTrigger::AfterPrevious { delay_ms: 200 });

    assert_eq!(
        slide.builds[4].effect,
        BuildEffect::Resize { percent: 150.0, acceleration: Acceleration::EaseOut }
    );

    assert_eq!(
        slide.builds[5].effect,
        BuildEffect::Opacity { opacity: 0.4, acceleration: Acceleration::None }
    );

    assert_eq!(slide.builds[6].object, *id1);
    assert_eq!(slide.builds[6].effect, BuildEffect::Emphasis { kind: Emphasis::Pulse });

    assert_eq!(slide.builds[7].object, *id2);
    assert_eq!(slide.builds[7].effect, BuildEffect::Appear);
    assert_eq!(slide.builds[7].delivery, BuildDelivery::ByParagraph);
    assert_eq!(slide.builds[7].range, Some(ParagraphRange { first: 1, last: 2 }));

    assert_eq!(
        slide.builds[8].effect,
        BuildEffect::Keyboard { order: TextOrder::Backward, cursor: false }
    );

    assert_eq!(slide.builds[9].phase, BuildPhase::Out);
    assert_eq!(slide.builds[9].effect, BuildEffect::Wipe { direction: Direction::Left });

    assert_eq!(slide.builds[10].effect, BuildEffect::Dissolve);

    let joined = rep.skipped.join("\n");
    assert!(joined.contains("apple:anvil") && joined.contains("растворением"), "{joined}");
    assert!(joined.contains("apple:action-magic") && joined.contains("не перенесено"), "{joined}");
}

#[test]
fn stops_animation_repetition_bombs_and_malformed_numbers_fast() {
    let mut s = Vec::new();
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    s.extend_from_slice(&iwa_object(1, 1, &doc));

    let mut show = Vec::new();
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    pb_ref(&mut tree, 2, 11);
    pb_bytes(&mut show, 3, &tree);
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, 1920.0);
    pb_f32(&mut sz, 2, 1080.0);
    pb_bytes(&mut show, 4, &sz);
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(11, 4, &make_slide_node(101, false, 1)));

    // Объект на слайде 1
    let mut sh1 = Vec::new();
    pb_drawable(&mut sh1, 1, 100.0, 100.0, 200.0, 120.0, 0.0, 3);
    let mut sh1_wrap = Vec::new();
    pb_bytes(&mut sh1_wrap, 1, &sh1);
    s.extend_from_slice(&iwa_object(300, 2011, &sh1_wrap));

    // Сборка с NaN/Inf параметрами
    let mut anim_bad = Vec::new();
    pb_str(&mut anim_bad, 1, "Action");
    pb_str(&mut anim_bad, 2, "apple:action-rotation");
    pb_f64(&mut anim_bad, 3, f64::NAN);
    pb_f64(&mut anim_bad, 5, f64::INFINITY);
    let mut attrs_bad = Vec::new();
    pb_f64(&mut attrs_bad, 9, f64::NAN);
    pb_bytes(&mut attrs_bad, 18, &anim_bad);
    let mut b_bad = Vec::new();
    pb_ref(&mut b_bad, 1, 300);
    pb_str(&mut b_bad, 2, "All at Once");
    pb_bytes(&mut b_bad, 4, &attrs_bad);
    s.extend_from_slice(&iwa_object(500, 8, &b_bad));

    // 2500 встроенных чанков на слайде 1, ссылающихся на 500 + 600 разных сборок
    let mut sl1 = Vec::new();
    pb_ref(&mut sl1, 7, 300);
    pb_ref(&mut sl1, 42, 300);
    pb_ref(&mut sl1, 2, 500);
    for _ in 0..2_500 {
        pb_bytes(&mut sl1, 3, &pb_build_chunk(500, f64::NAN, f64::INFINITY, true, true));
    }
    s.extend_from_slice(&iwa_object(100, 5, &sl1));

    // Слайд 2: повторная ссылка на ту же сборку 500 (должна быть отсечена кэшем `processed_builds`)
    let mut sl2 = Vec::new();
    pb_ref(&mut sl2, 2, 500);
    s.extend_from_slice(&iwa_object(101, 5, &sl2));

    let key = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let t0 = std::time::Instant::now();
    let (doc, rep) = import_keynote(&key).expect("bomb import must not panic");
    assert!(t0.elapsed().as_secs() < 5, "bomb import too slow: {:?}", t0.elapsed());
    assert_eq!(doc.presentation.slides[0].builds.len(), 1);
    assert_eq!(doc.presentation.slides[1].builds.len(), 0);
    let joined = rep.skipped.join("\n");
    assert!(joined.contains("предел"), "expected limit warning in report: {joined}");
}

#[test]
fn keeps_transitions_on_their_slides_including_skipped_and_last() {
    use mk_model::{Direction, TransitionEffect};

    let build = |specs: &[(bool, Option<&str>, u32)], loop_show: bool| -> Vec<u8> {
        let mut s = Vec::new();
        let mut doc = Vec::new();
        pb_ref(&mut doc, 2, 2);
        s.extend_from_slice(&iwa_object(1, 1, &doc));

        let mut show = Vec::new();
        let mut tree = Vec::new();
        for i in 0..specs.len() {
            pb_ref(&mut tree, 2, 10 + i as u64);
        }
        pb_bytes(&mut show, 3, &tree);
        let mut sz = Vec::new();
        pb_f32(&mut sz, 1, 1920.0);
        pb_f32(&mut sz, 2, 1080.0);
        pb_bytes(&mut show, 4, &sz);
        pb_varint(&mut show, 8, u64::from(loop_show));
        s.extend_from_slice(&iwa_object(2, 2, &show));

        for (i, &(skipped, effect, dir)) in specs.iter().enumerate() {
            let sid = 100 + i as u64;
            s.extend_from_slice(&iwa_object(10 + i as u64, 4, &make_slide_node(sid, skipped, 1)));
            let mut sl = Vec::new();
            if let Some(eff) = effect {
                pb_bytes(&mut sl, 4, &pb_transition(eff, 1.0, dir, 0.0, false, None, None, None));
            }
            s.extend_from_slice(&iwa_object(sid, 5, &sl));
        }
        zip_files(&[("Index/Document.iwa", &pack_iwa(&s))])
    };

    // Слайд 1 (Push R) -> [слайд 2 пропущен, Wipe U] -> слайд 3 (Dissolve, последний).
    let specs = [(false, Some("apple:push"), 11), (true, Some("apple:wipe"), 14), (false, Some("apple:dissolve"), 0)];
    for loop_show in [false, true] {
        let (d, r) = import_keynote(&build(&specs, loop_show)).unwrap();
        let effects: Vec<Option<TransitionEffect>> = d.presentation.slides.iter().map(|s| s.transition.as_ref().map(|t| t.effect.clone())).collect();
        assert_eq!(
            effects,
            vec![
                Some(TransitionEffect::Push { direction: Direction::Right }),
                Some(TransitionEffect::Wipe { direction: Direction::Up }),
                Some(TransitionEffect::Dissolve),
            ]
        );
        assert!(!r.skipped.iter().any(|l| l.contains("переход")), "{:?}", r.skipped);
    }
}


// ============================================================ Срез 5: видео, аудио, медиа-сборки и саундтрек

fn sample_mp4_with_duration() -> Vec<u8> {
    // Минимальный валидный ISO BMFF с ftyp isom + mvhd (4000 мс) и vide-треком.
    let mut mvhd = Vec::new();
    mvhd.extend_from_slice(&[0, 0, 0, 0]); // version=0, flags=0
    mvhd.extend_from_slice(&0u32.to_be_bytes()); // creation
    mvhd.extend_from_slice(&0u32.to_be_bytes()); // modification
    mvhd.extend_from_slice(&1000u32.to_be_bytes()); // timescale = 1000
    mvhd.extend_from_slice(&4000u32.to_be_bytes()); // duration = 4000 ms
    let mvhd_box = mp4_box(b"mvhd", &mvhd);

    let mut hdlr = vec![0u8; 8];
    hdlr.extend_from_slice(b"vide");
    hdlr.extend_from_slice(&[0u8; 12]);
    let mdia_box = mp4_box(b"mdia", &mp4_box(b"hdlr", &hdlr));
    let trak_box = mp4_box(b"trak", &mdia_box);

    let mut moov_body = Vec::new();
    moov_body.extend_from_slice(&mvhd_box);
    moov_body.extend_from_slice(&trak_box);
    let moov_box = mp4_box(b"moov", &moov_body);

    let mut out = b"\x00\x00\x00\x14ftypisom\x00\x00\x00\x00isom".to_vec();
    out.extend_from_slice(&moov_box);
    out
}

fn mp4_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut b = ((body.len() + 8) as u32).to_be_bytes().to_vec();
    b.extend_from_slice(kind);
    b.extend_from_slice(body);
    b
}

fn sample_m4a_with_duration() -> Vec<u8> {
    let mut mvhd = Vec::new();
    mvhd.extend_from_slice(&[0, 0, 0, 0]);
    mvhd.extend_from_slice(&0u32.to_be_bytes());
    mvhd.extend_from_slice(&0u32.to_be_bytes());
    mvhd.extend_from_slice(&1000u32.to_be_bytes());
    mvhd.extend_from_slice(&4000u32.to_be_bytes());
    let mvhd_box = mp4_box(b"mvhd", &mvhd);

    let mut hdlr = vec![0u8; 8];
    hdlr.extend_from_slice(b"soun");
    hdlr.extend_from_slice(&[0u8; 12]);
    let trak_box = mp4_box(b"trak", &mp4_box(b"mdia", &mp4_box(b"hdlr", &hdlr)));

    let mut moov_body = Vec::new();
    moov_body.extend_from_slice(&mvhd_box);
    moov_body.extend_from_slice(&trak_box);

    let mut out = b"\x00\x00\x00\x14ftypM4A \x00\x00\x00\x00M4A ".to_vec();
    out.extend_from_slice(&mp4_box(b"moov", &moov_body));
    out
}

fn pb_data_info(out: &mut Vec<u8>, id: u64, preferred: &str, stored: &str) {
    let mut di = Vec::new();
    pb_varint(&mut di, 1, id);
    pb_str(&mut di, 3, preferred);
    pb_str(&mut di, 4, stored);
    pb_bytes(out, 4, &di);
}

fn pb_data_ref(out: &mut Vec<u8>, field: u32, id: u64) {
    let mut r = Vec::new();
    pb_varint(&mut r, 1, id);
    pb_bytes(out, field, &r);
}

fn pb_media_build(target_id: u64, ty: &str, effect: &str) -> Vec<u8> {
    let mut anim = Vec::new();
    pb_str(&mut anim, 1, ty);
    pb_str(&mut anim, 2, effect);
    pb_f64(&mut anim, 3, 1.0);
    let mut attrs = Vec::new();
    pb_bytes(&mut attrs, 18, &anim);
    let mut b = Vec::new();
    pb_ref(&mut b, 1, target_id);
    pb_str(&mut b, 2, "All at Once");
    pb_bytes(&mut b, 4, &attrs);
    b
}

#[test]
fn imports_video_audio_media_builds_and_reconciles_start_on_click() {
    use mk_model::{BuildEffect, BuildPhase, BuildTrigger, MediaRepeat, ObjectContent};

    let mp4 = sample_mp4_with_duration();
    let m4a = sample_m4a_with_duration();
    let poster_png = make_tiny_png();
    let audio_icon_png = make_tiny_png();

    // PackageMetadata (type 11006)
    let mut meta = Vec::new();
    pb_data_info(&mut meta, 15, "demo_video.mp4", "demo_video-15.mp4");
    pb_data_info(&mut meta, 17, "demo_audio.m4a", "demo_audio-17.m4a");
    pb_data_info(&mut meta, 18, "poster.png", "poster-18.png");
    pb_data_info(&mut meta, 19, "audio_icon.png", "audio_icon-19.png");

    // MediaStyleArchive (type 3016, id=90): синяя обводка 4 пт
    let mut stroke = Vec::new();
    pb_color_rgb(&mut stroke, 1, 0.145, 0.388, 0.922, 1.0);
    pb_f32(&mut stroke, 2, 4.0);
    let mut mprops = Vec::new();
    pb_bytes(&mut mprops, 1, &stroke);
    let mut mstyle = Vec::new();
    pb_bytes(&mut mstyle, 11, &mprops);

    // Slide 1 Video 1 (id=200): автостарт, обрезка 0.5..3.0с, постер 1.5с, громкость 0.65, повтор Loop, playsAcrossSlides=true
    let mut v1 = Vec::new();
    let mut v1_base = Vec::new();
    pb_geometry(&mut v1_base, 1, 140.0, 160.0, 640.0, 360.0, 0.0, 3);
    pb_str(&mut v1_base, 8, "Демо-ролик");
    pb_bytes(&mut v1, 1, &v1_base);
    pb_f32(&mut v1, 3, 0.5);
    pb_f32(&mut v1, 4, 3.0);
    pb_f32(&mut v1, 5, 1.5);
    pb_f32(&mut v1, 7, 0.65);
    pb_varint(&mut v1, 9, 0);
    pb_data_ref(&mut v1, 14, 15);
    pb_data_ref(&mut v1, 15, 18);
    pb_ref(&mut v1, 19, 90);
    pb_varint(&mut v1, 24, 1); // Loop
    pb_varint(&mut v1, 28, 1); // playsAcrossSlides

    // Slide 1 Audio 1 (id=201): старт по клику + остановка через 0.5с (Keynote 14: Out + apple:audio-start)
    let mut a1 = Vec::new();
    let mut a1_base = Vec::new();
    pb_geometry(&mut a1_base, 1, 820.0, 200.0, 64.0, 64.0, 0.0, 3);
    pb_str(&mut a1_base, 8, "Озвучка");
    pb_bytes(&mut a1, 1, &a1_base);
    pb_f32(&mut a1, 3, 0.4);
    pb_f32(&mut a1, 4, 2.8);
    pb_f32(&mut a1, 7, 0.45);
    pb_varint(&mut a1, 9, 1); // audioOnly
    pb_data_ref(&mut a1, 14, 17);
    pb_data_ref(&mut a1, 15, 19); // audio poster должен игнорироваться
    pb_varint(&mut a1, 24, 2); // LoopBackAndForth
    pb_varint(&mut a1, 28, 1);

    // Builds Slide 1:
    // b1 (id=301): v1 In apple:movie-start, chunk auto=1 referent=1 delay=0 (неявный автостарт)
    // b2 (id=302): a1 In apple:audio-start, chunk auto=0 (клик)
    // b3 (id=303): a1 Out apple:audio-start, chunk auto=1 referent=1 delay=0.5 (StopAudio)
    let b1 = pb_media_build(200, "In", "apple:movie-start");
    let b2 = pb_media_build(201, "In", "apple:audio-start");
    let b3 = pb_media_build(201, "Out", "apple:audio-start");
    let c1 = pb_build_chunk(301, 0.0, 1.0, true, true);
    let c2 = pb_build_chunk(302, 0.0, 1.0, false, true);
    let c3 = pb_build_chunk(303, 0.5, 1.0, true, true);

    let mut sl1 = Vec::new();
    for id in [200u64, 201] {
        pb_ref(&mut sl1, 7, id);
        pb_ref(&mut sl1, 42, id);
    }
    for bid in [301u64, 302, 303] {
        pb_ref(&mut sl1, 2, bid);
    }
    for cid in [401u64, 402, 403] {
        pb_ref(&mut sl1, 43, cid);
    }

    // Slide 2 Video 2 (id=210): без обрезки (endTime=4.0 == duration), BackAndForth, StartMovie+StopMovie по клику
    let mut v2 = Vec::new();
    pb_drawable(&mut v2, 1, 100.0, 100.0, 320.0, 180.0, 0.0, 3);
    pb_f32(&mut v2, 3, 0.0);
    pb_f32(&mut v2, 4, 4.0);
    pb_f32(&mut v2, 7, 0.8);
    pb_data_ref(&mut v2, 14, 15);
    pb_varint(&mut v2, 24, 2);

    // Slide 2 Audio 2 (id=211): без флага audioOnly (определяется по probe_audio), автостарт, endTime=3.975 (в допуске 60мс → без обрезки)
    let mut a2 = Vec::new();
    pb_drawable(&mut a2, 1, 500.0, 100.0, 64.0, 64.0, 0.0, 3);
    pb_f32(&mut a2, 3, 0.0);
    pb_f32(&mut a2, 4, 3.975);
    pb_f32(&mut a2, 7, 0.75);
    pb_data_ref(&mut a2, 14, 17);

    let b4 = pb_media_build(211, "In", "apple:audio-start");
    let b5 = pb_media_build(210, "In", "apple:movie-start");
    let b6 = pb_media_build(210, "Out", "apple:movie-start");
    let c4 = pb_build_chunk(311, 0.0, 1.0, true, true);
    let c5 = pb_build_chunk(312, 0.0, 1.0, false, true);
    let c6 = pb_build_chunk(313, 0.0, 1.0, false, true);

    let mut sl2 = Vec::new();
    for id in [210u64, 211] {
        pb_ref(&mut sl2, 7, id);
        pb_ref(&mut sl2, 42, id);
    }
    for bid in [311u64, 312, 313] {
        pb_ref(&mut sl2, 2, bid);
    }
    for cid in [411u64, 412, 413] {
        pb_ref(&mut sl2, 43, cid);
    }

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    pb_ref(&mut tree, 2, 11);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(3, 11006, &meta));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(11, 4, &make_slide_node(101, false, 1)));
    s.extend_from_slice(&iwa_object(90, 3016, &mstyle));
    s.extend_from_slice(&iwa_object(100, 5, &sl1));
    s.extend_from_slice(&iwa_object(101, 5, &sl2));
    s.extend_from_slice(&iwa_object(200, 3007, &v1));
    s.extend_from_slice(&iwa_object(201, 3007, &a1));
    s.extend_from_slice(&iwa_object(210, 3007, &v2));
    s.extend_from_slice(&iwa_object(211, 3007, &a2));
    for (id, b) in [(301, b1), (302, b2), (303, b3), (311, b4), (312, b5), (313, b6)] {
        s.extend_from_slice(&iwa_object(id, 8, &b));
    }
    for (id, c) in [(401, c1), (402, c2), (403, c3), (411, c4), (412, c5), (413, c6)] {
        s.extend_from_slice(&iwa_object(id, 153, &c));
    }

    let z = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&s)),
        ("Data/demo_video-15.mp4", &mp4),
        ("Data/demo_audio-17.m4a", &m4a),
        ("Data/poster-18.png", &poster_png),
        ("Data/audio_icon-19.png", &audio_icon_png),
    ]);

    let (imported, report) = import_keynote(&z).unwrap();
    assert!(report.skipped.is_empty(), "неожиданные пропуски: {:?}", report.skipped);
    // В медиатеке только mp4, m4a и постер видео (значок аудио не копируется).
    assert_eq!(imported.media.len(), 3);

    // Слайд 1: Video 1 + Audio 1
    let s1 = &imported.presentation.slides[0];
    assert_eq!(s1.objects.len(), 2);
    let ObjectContent::Video(vid1) = &s1.objects[0].content else { panic!("ожидали Video") };
    assert_eq!(imported.media.get(&vid1.media).unwrap().bytes.as_ref(), mp4.as_slice());
    assert!(vid1.poster.is_some());
    assert_eq!(vid1.poster_time_ms, 1500);
    assert_eq!(vid1.duration_ms, Some(4000));
    assert!((vid1.volume - 0.65).abs() < 0.01);
    assert!(!s1.media_starts_on_click(&s1.objects[0].id), "автостарт видео → сборка StartMovie (После перехода)");
    assert!(vid1.play_across_slides);
    assert_eq!(vid1.repeat, MediaRepeat::Loop);
    assert_eq!(vid1.trim_start_ms, 500);
    assert_eq!(vid1.trim_end_ms, Some(3000));
    assert!(vid1.stroke.is_some());
    assert_eq!(vid1.file_name.as_deref(), Some("demo_video.mp4"));
    assert_eq!(vid1.description, "Демо-ролик");

    let ObjectContent::Audio(aud1) = &s1.objects[1].content else { panic!("ожидали Audio") };
    assert_eq!(imported.media.get(&aud1.media).unwrap().bytes.as_ref(), m4a.as_slice());
    assert!((aud1.volume - 0.45).abs() < 0.01);
    assert!(s1.media_starts_on_click(&s1.objects[1].id));
    assert!(aud1.play_across_slides);
    assert_eq!(aud1.repeat, MediaRepeat::LoopBackAndForth);
    assert_eq!(aud1.trim_start_ms, 400);
    assert_eq!(aud1.trim_end_ms, Some(2800));
    assert_eq!(aud1.file_name.as_deref(), Some("demo_audio.m4a"));
    assert_eq!(aud1.description, "Озвучка");

    // Сборки слайда 1 (как в «Порядке» Keynote 14.5): StartMovie (После перехода) + StartAudio + StopAudio.
    assert_eq!(s1.builds.len(), 3, "{:?}", s1.builds);
    assert_eq!((s1.builds[0].phase, &s1.builds[0].effect, &s1.builds[0].trigger), (BuildPhase::In, &BuildEffect::StartMovie, &BuildTrigger::AfterPrevious { delay_ms: 0 }));
    assert_eq!((s1.builds[1].phase, &s1.builds[1].effect, &s1.builds[1].trigger), (BuildPhase::In, &BuildEffect::StartAudio, &BuildTrigger::OnClick));
    assert_eq!((s1.builds[2].phase, &s1.builds[2].effect, &s1.builds[2].trigger), (BuildPhase::Out, &BuildEffect::StopAudio, &BuildTrigger::AfterPrevious { delay_ms: 500 }));
    assert_eq!(s1.builds[0].duration_ms, 0);
    assert_eq!(s1.builds[1].duration_ms, 0);
    assert_eq!(s1.builds[2].duration_ms, 0);

    // Слайд 2: Video 2 (без обрезки, StartMovie+StopMovie) + Audio 2 (автостарт, автодетект)
    let s2 = &imported.presentation.slides[1];
    let ObjectContent::Video(vid2) = &s2.objects[0].content else { panic!("ожидали Video 2") };
    assert!(s2.media_starts_on_click(&s2.objects[0].id));
    assert_eq!(vid2.repeat, MediaRepeat::LoopBackAndForth);
    assert_eq!(vid2.trim_start_ms, 0);
    assert_eq!(vid2.trim_end_ms, None, "endTime == duration не должен считаться обрезкой");

    let ObjectContent::Audio(aud2) = &s2.objects[1].content else { panic!("ожидали Audio 2") };
    assert!(!s2.media_starts_on_click(&s2.objects[1].id));
    assert_eq!(aud2.trim_end_ms, None, "endTime в допуске 60мс от duration не должен считаться обрезкой");

    assert_eq!(s2.builds.len(), 3, "{:?}", s2.builds);
    assert_eq!((s2.builds[0].phase, &s2.builds[0].effect, &s2.builds[0].trigger), (BuildPhase::In, &BuildEffect::StartAudio, &BuildTrigger::AfterPrevious { delay_ms: 0 }));
    assert_eq!((s2.builds[1].phase, &s2.builds[1].effect, &s2.builds[1].trigger), (BuildPhase::In, &BuildEffect::StartMovie, &BuildTrigger::OnClick));
    assert_eq!((s2.builds[2].phase, &s2.builds[2].effect, &s2.builds[2].trigger), (BuildPhase::Out, &BuildEffect::StopMovie, &BuildTrigger::OnClick));
}

#[test]
fn imports_presentation_soundtrack_modes_volume_and_tracks() {
    use mk_model::SoundtrackMode;

    let m4a = sample_m4a_with_duration();
    let mp3 = b"ID3\x03\x00\x00\x00\x00\x00\x00\xff\xfb\x90\x00\x00\x00\x00\x00".to_vec();

    let make = |mode: u64, vol: f64| -> Vec<u8> {
        let mut meta = Vec::new();
        pb_data_info(&mut meta, 31, "Фон.m4a", "bg-31.m4a");
        pb_data_info(&mut meta, 32, "Финал.mp3", "outro-32.mp3");

        let mut st = Vec::new();
        pb_f64(&mut st, 1, vol);
        pb_varint(&mut st, 2, mode);
        pb_data_ref(&mut st, 3, 31);
        pb_data_ref(&mut st, 3, 32);

        let mut doc = Vec::new();
        pb_ref(&mut doc, 2, 2);
        let mut tree = Vec::new();
        pb_ref(&mut tree, 2, 10);
        let mut show = Vec::new();
        pb_bytes(&mut show, 3, &tree);
        pb_ref(&mut show, 17, 50);

        let mut s = Vec::new();
        s.extend_from_slice(&iwa_object(1, 1, &doc));
        s.extend_from_slice(&iwa_object(2, 2, &show));
        s.extend_from_slice(&iwa_object(3, 11006, &meta));
        s.extend_from_slice(&iwa_object(50, 21, &st));
        s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
        s.extend_from_slice(&iwa_object(100, 5, &[]));

        zip_files(&[
            ("Index/Document.iwa", &pack_iwa(&s)),
            ("Data/bg-31.m4a", &m4a),
            ("Data/outro-32.mp3", &mp3),
        ])
    };

    let (d_loop, r_loop) = import_keynote(&make(1, 0.55)).unwrap();
    assert!(r_loop.skipped.is_empty(), "{:?}", r_loop.skipped);
    let st = &d_loop.presentation.show.soundtrack;
    assert_eq!(st.mode, SoundtrackMode::Loop);
    assert!((st.volume - 0.55).abs() < 1e-6);
    assert_eq!(st.tracks.len(), 2);
    assert_eq!(st.tracks[0].name, "Фон.m4a");
    assert_eq!(st.tracks[1].name, "Финал.mp3");
    assert_eq!(d_loop.media.get(&st.tracks[0].media).unwrap().bytes.as_ref(), m4a.as_slice());
    assert_eq!(d_loop.media.get(&st.tracks[1].media).unwrap().bytes.as_ref(), mp3.as_slice());

    let (d_once, _) = import_keynote(&make(0, 1.5)).unwrap();
    assert_eq!(d_once.presentation.show.soundtrack.mode, SoundtrackMode::PlayOnce);
    assert!((d_once.presentation.show.soundtrack.volume - 1.0).abs() < 1e-6);

    let (d_off, _) = import_keynote(&make(2, -0.5)).unwrap();
    assert_eq!(d_off.presentation.show.soundtrack.mode, SoundtrackMode::Off);
    assert!((d_off.presentation.show.soundtrack.volume - 0.0).abs() < 1e-6);
}

#[test]
fn rejects_live_video_web_video_unsupported_media_and_blocks_template_placeholder_movie() {
    let mp4 = sample_mp4_with_duration();
    let png = make_tiny_png();

    let mut meta = Vec::new();
    pb_data_info(&mut meta, 11, "PlaceholderMovie.mov", "PlaceholderMovie-11.mov");
    pb_data_info(&mut meta, 14, "posterImage.png", "posterImage-14.png");
    pb_data_info(&mut meta, 25, "clip.avi", "clip-25.avi");

    // TemplateSlide (id=500) с PlaceholderMovie (id=501) → не должен попасть в MediaLibrary!
    let mut tpl_movie = Vec::new();
    pb_drawable(&mut tpl_movie, 1, 100.0, 100.0, 320.0, 180.0, 0.0, 3);
    pb_data_ref(&mut tpl_movie, 14, 11);
    pb_data_ref(&mut tpl_movie, 15, 14);
    let mut tpl = Vec::new();
    pb_ref(&mut tpl, 7, 501);
    pb_ref(&mut tpl, 42, 501);
    pb_str(&mut tpl, 18, "Пустой");

    let mut theme = Vec::new();
    pb_ref(&mut theme, 2, 500);

    // Слайд 1: 1) live video (is_live_video=true), 2) web video (movieRemoteURL),
    // 3) неподдерживаемый AVI, 4) ссылка на PlaceholderMovie темы (должна быть заблокирована!)
    let mut live = Vec::new();
    pb_drawable(&mut live, 1, 10.0, 10.0, 200.0, 120.0, 0.0, 3);
    pb_varint(&mut live, 30, 1);

    let mut web = Vec::new();
    pb_drawable(&mut web, 1, 10.0, 150.0, 200.0, 120.0, 0.0, 3);
    pb_str(&mut web, 17, "https://example.com/video.mp4");

    let mut avi = Vec::new();
    pb_drawable(&mut avi, 1, 10.0, 300.0, 200.0, 120.0, 0.0, 3);
    pb_data_ref(&mut avi, 14, 25);

    let mut stolen_tpl = Vec::new();
    pb_drawable(&mut stolen_tpl, 1, 250.0, 10.0, 200.0, 120.0, 0.0, 3);
    pb_data_ref(&mut stolen_tpl, 14, 11);

    let mut sl = Vec::new();
    for id in [601u64, 602, 603, 604] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_ref(&mut show, 2, 400);
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(3, 11006, &meta));
    s.extend_from_slice(&iwa_object(400, 10, &theme));
    s.extend_from_slice(&iwa_object(500, 6, &tpl));
    s.extend_from_slice(&iwa_object(501, 3007, &tpl_movie));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(601, 3007, &live));
    s.extend_from_slice(&iwa_object(602, 3007, &web));
    s.extend_from_slice(&iwa_object(603, 3007, &avi));
    s.extend_from_slice(&iwa_object(604, 3007, &stolen_tpl));

    let z = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&s)),
        ("Data/PlaceholderMovie-11.mov", &mp4),
        ("Data/posterImage-14.png", &png),
        ("Data/clip-25.avi", b"RIFF\x10\x00\x00\x00AVI LIST"),
    ]);

    let (imported, report) = import_keynote(&z).unwrap();
    assert!(imported.media.is_empty(), "ни один медиафайл темы или битый не должен попасть в MediaLibrary");
    assert_eq!(imported.presentation.slides[0].objects.len(), 1, "живое видео 601 переносится, остальные отбрасываются");
    assert!(matches!(imported.presentation.slides[0].objects[0].content, mk_model::ObjectContent::LiveVideo(_)));
    let joined = report.skipped.join("\n");
    assert!(!joined.contains("живое видео"), "{joined}");
    assert!(joined.contains("веб-видео"), "{joined}");
    assert!(joined.contains("AVI"), "{joined}");
}

#[test]
fn imports_live_video_masks_scale_background_style_and_sources() {
    use mk_model::{Color, DashStyle, Fill, LiveVideoMask, ObjectContent, PlaceholderKind};

    let make_lv_info = |src_uuid: Option<(u64, u64)>,
                        is_ph: bool,
                        scale: Option<f64>,
                        mask_kind: i32,
                        corner_r: Option<f64>,
                        bg_kind: Option<i32>,
                        bg_color: Option<(f32, f32, f32)>| {
        let mut info = Vec::new();
        if let Some((lo, hi)) = src_uuid {
            let mut u = Vec::new();
            pb_varint(&mut u, 1, lo);
            pb_varint(&mut u, 2, hi);
            pb_bytes(&mut info, 1, &u);
        }
        pb_varint(&mut info, 2, u64::from(is_ph));
        if let Some(sc) = scale {
            pb_f64(&mut info, 3, sc);
        }
        pb_varint(&mut info, 5, mask_kind as u64);
        if let Some(cr) = corner_r {
            pb_f64(&mut info, 6, cr);
        }
        if let Some(bk) = bg_kind {
            pb_varint(&mut info, 7, bk as u64);
        }
        if let Some((r, g, b)) = bg_color {
            let mut fill = Vec::new();
            pb_color_rgb(&mut fill, 1, r, g, b, 1.0);
            pb_bytes(&mut info, 8, &fill);
        }
        info
    };

    let make_lv_movie = |x: f32, y: f32, w: f32, h: f32, style_id: Option<u64>, info: &[u8]| {
        let mut m = Vec::new();
        pb_drawable(&mut m, 1, x, y, w, h, 0.0, 3);
        if let Some(sid) = style_id {
            pb_ref(&mut m, 19, sid);
        }
        pb_varint(&mut m, 30, 1);
        pb_bytes(&mut m, 100, info);
        m
    };

    // MediaStyle с обводкой 3 пт и тенью
    let mut stroke = Vec::new();
    pb_color_rgb(&mut stroke, 1, 0.0, 0.0, 0.0, 1.0);
    pb_f32(&mut stroke, 2, 3.0);
    let mut pat = Vec::new();
    pb_varint(&mut pat, 1, 1); // solid
    pb_bytes(&mut stroke, 6, &pat);
    let mut sh = Vec::new();
    pb_color_rgb(&mut sh, 1, 0.0, 0.0, 0.0, 1.0);
    pb_f32(&mut sh, 2, 90.0);
    pb_f32(&mut sh, 3, 2.0);
    pb_varint(&mut sh, 4, 5);
    pb_f32(&mut sh, 5, 0.5);
    pb_varint(&mut sh, 6, 1);
    let mut style_props = Vec::new();
    pb_bytes(&mut style_props, 1, &stroke);
    pb_f32(&mut style_props, 2, 0.85);
    pb_bytes(&mut style_props, 3, &sh);
    let mut media_style = Vec::new();
    pb_bytes(&mut media_style, 11, &style_props);

    // Источники камер: default (1472) и пользовательский (1473) с UUID в PackageMetadata
    let mut def_src = Vec::new();
    pb_str(&mut def_src, 1, "Камера по\u{00a0}умолчанию");
    pb_varint(&mut def_src, 8, 1);

    let mut custom_dev = Vec::new();
    pb_str(&mut custom_dev, 1, "cam-usb-4k");
    pb_str(&mut custom_dev, 4, "Sony 4K");
    let mut custom_src = Vec::new();
    pb_str(&mut custom_src, 1, "Студийная камера");
    pb_bytes(&mut custom_src, 2, &custom_dev);
    pb_varint(&mut custom_src, 8, 0);

    let mut col = Vec::new();
    pb_ref(&mut col, 1, 1473);
    pb_ref(&mut col, 2, 1472);

    let mut theme = Vec::new();
    pb_ref(&mut theme, 9, 1466);

    // TSP.PackageMetadata с ObjectUUIDMapEntry для 1473 -> (111, 222)
    let mut uuid_msg = Vec::new();
    pb_varint(&mut uuid_msg, 1, 111);
    pb_varint(&mut uuid_msg, 2, 222);
    let mut uuid_entry = Vec::new();
    pb_varint(&mut uuid_entry, 1, 1473);
    pb_bytes(&mut uuid_entry, 2, &uuid_msg);
    let mut comp = Vec::new();
    pb_bytes(&mut comp, 11, &uuid_entry);
    let mut meta = Vec::new();
    pb_bytes(&mut meta, 3, &comp);

    // 7 живых видео: все 6 масок + выключенный фон со старым f8 + клампинг/заполнитель
    let lv1 = make_lv_movie(80.0, 80.0, 460.0, 258.75, None, &make_lv_info(None, false, Some(1.0), 0, Some(0.0), None, None));
    let lv2 = make_lv_movie(640.0, 80.0, 400.0, 300.0, None, &make_lv_info(None, false, Some(1.5), 0, Some(0.0), None, None));
    let lv3 = make_lv_movie(1200.0, 80.0, 240.0, 360.0, None, &make_lv_info(None, false, Some(1.0), 0, Some(0.0), Some(0), Some((1.0, 0.0, 0.0))));
    let lv4 = make_lv_movie(80.0, 520.0, 360.0, 360.0, Some(501), &make_lv_info(None, false, Some(2.0), 0, Some(40.0), Some(1), None));
    let lv5 = make_lv_movie(640.0, 520.0, 360.0, 360.0, Some(501), &make_lv_info(None, false, Some(9.0), 1, Some(30.0), None, None));
    let lv6 = make_lv_movie(1160.0, 560.0, 520.0, 240.0, None, &make_lv_info(Some((111, 222)), false, Some(1.25), 0, Some(24.0), Some(1), Some((0.0, 0.5, 1.0))));
    let lv7 = make_lv_movie(100.0, 100.0, 320.0, 180.0, None, &make_lv_info(None, true, Some(f64::NAN), 0, Some(999.0), None, None));

    let ids = [601u64, 602, 603, 604, 605, 606, 607];
    let mut sl = Vec::new();
    for id in ids {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_ref(&mut show, 2, 400);
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(3, 11006, &meta));
    s.extend_from_slice(&iwa_object(400, 10, &theme));
    s.extend_from_slice(&iwa_object(1466, 185, &col));
    s.extend_from_slice(&iwa_object(1472, 184, &def_src));
    s.extend_from_slice(&iwa_object(1473, 184, &custom_src));
    s.extend_from_slice(&iwa_object(501, 3016, &media_style));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    for (id, payload) in ids.into_iter().zip([lv1, lv2, lv3, lv4, lv5, lv6, lv7]) {
        s.extend_from_slice(&iwa_object(id, 3007, &payload));
    }

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, report) = import_keynote(&z).unwrap();
    assert!(report.skipped.is_empty(), "не должно быть пропусков: {:?}", report.skipped);
    let objs = &imported.presentation.slides[0].objects;
    assert_eq!(objs.len(), 7);

    let lv_at = |i: usize| match &objs[i].content {
        ObjectContent::LiveVideo(lv) => lv,
        other => panic!("expected LiveVideo at {i}, got {other:?}"),
    };

    // 1) 16:9 default
    assert_eq!(lv_at(0).mask, LiveVideoMask::Ratio16x9);
    assert_eq!(lv_at(0).scale, 1.0);
    assert_eq!(lv_at(0).source_name, None);
    assert_eq!(lv_at(0).background, None);
    assert!(objs[0].lock_aspect);

    // 2) 4:3, scale 1.5
    assert_eq!(lv_at(1).mask, LiveVideoMask::Ratio4x3);
    assert!((lv_at(1).scale - 1.5).abs() < 1e-6);

    // 3) 2:3, background_kind=0 игнорирует старый background_fill
    assert_eq!(lv_at(2).mask, LiveVideoMask::Ratio2x3);
    assert_eq!(lv_at(2).background, None);

    // 4) Квадрат, r=40, scale=2.0, background_kind=1 без f8 -> серый #808080, обводка 3 пт и тень
    assert_eq!(lv_at(3).mask, LiveVideoMask::Square);
    assert_eq!(lv_at(3).corner_radius, 40.0);
    assert_eq!(lv_at(3).scale, 2.0);
    assert_eq!(lv_at(3).background, Some(Fill::solid(Color::rgb(128, 128, 128))));
    let st3 = lv_at(3).stroke.as_ref().expect("stroke");
    assert_eq!(st3.width, 3.0);
    assert_eq!(st3.dash, DashStyle::Solid);
    assert!(objs[3].shadow.is_some());
    assert!((objs[3].opacity - 0.85).abs() < 1e-3);

    // 5) Круг: corner_radius сбрасывается в 0, scale 9.0 зажимается до 4.0
    assert_eq!(lv_at(4).mask, LiveVideoMask::Circle);
    assert_eq!(lv_at(4).corner_radius, 0.0);
    assert_eq!(lv_at(4).scale, 4.0);
    assert!(objs[4].lock_aspect);

    // 6) Настроить: lock_aspect=false, r=24, свой цвет фона, свой источник по UUID
    assert_eq!(lv_at(5).mask, LiveVideoMask::Custom);
    assert!(!objs[5].lock_aspect);
    assert_eq!(lv_at(5).corner_radius, 24.0);
    assert_eq!(lv_at(5).source_name.as_deref(), Some("Студийная камера"));
    assert_eq!(lv_at(5).device_id.as_deref(), Some("cam-usb-4k"));
    assert!(matches!(lv_at(5).background, Some(Fill::Solid { .. })));

    // 7) Заполнитель + NaN scale -> 1.0, corner_radius 999 -> 500
    assert_eq!(objs[6].placeholder, Some(PlaceholderKind::LiveVideo));
    assert_eq!(lv_at(6).scale, 1.0);
    assert_eq!(lv_at(6).corner_radius, 500.0);
}

#[test]
fn live_video_missing_or_malformed_source_uuid_and_regular_video_with_f100() {
    use mk_model::ObjectContent;

    let mp4 = sample_mp4_with_duration();
    let mut meta = Vec::new();
    pb_data_info(&mut meta, 10, "clip.mp4", "clip-10.mp4");

    // 1) Живое видео со ссылкой на несуществующий UUID источника — без паники, source_name/device_id = None.
    let mut missing_uuid = Vec::new();
    pb_varint(&mut missing_uuid, 1, 999_999);
    pb_varint(&mut missing_uuid, 2, 888_888);
    let mut info_missing = Vec::new();
    pb_bytes(&mut info_missing, 1, &missing_uuid);
    pb_varint(&mut info_missing, 5, 0);
    let mut lv_missing = Vec::new();
    pb_drawable(&mut lv_missing, 1, 40.0, 40.0, 320.0, 180.0, 0.0, 3);
    pb_varint(&mut lv_missing, 30, 1);
    pb_bytes(&mut lv_missing, 100, &info_missing);

    // 2) Живое видео с битыми байтами в f100.f1 — без паники, source_name/device_id = None.
    let mut info_corrupt = Vec::new();
    pb_bytes(&mut info_corrupt, 1, &[0xff, 0xff, 0xff, 0xff]);
    pb_varint(&mut info_corrupt, 5, 1);
    let mut lv_corrupt = Vec::new();
    pb_drawable(&mut lv_corrupt, 1, 400.0, 40.0, 240.0, 240.0, 0.0, 3);
    pb_varint(&mut lv_corrupt, 30, 1);
    pb_bytes(&mut lv_corrupt, 100, &info_corrupt);

    // 3) Обычное встроенное видео с movieData (f14) и посторонним/пустым расширением f100 (без f30=true)
    // должно импортироваться как обычное Video, а не LiveVideo.
    let mut dummy_f100 = Vec::new();
    pb_varint(&mut dummy_f100, 5, 0);
    let mut regular_video = Vec::new();
    pb_drawable(&mut regular_video, 1, 40.0, 300.0, 400.0, 225.0, 0.0, 3);
    pb_data_ref(&mut regular_video, 14, 10);
    pb_bytes(&mut regular_video, 100, &dummy_f100);

    let mut sl = Vec::new();
    for id in [601u64, 602, 603] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(3, 11006, &meta));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(601, 3007, &lv_missing));
    s.extend_from_slice(&iwa_object(602, 3007, &lv_corrupt));
    s.extend_from_slice(&iwa_object(603, 3007, &regular_video));

    let z = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&s)),
        ("Data/clip-10.mp4", &mp4),
    ]);
    let (imported, report) = import_keynote(&z).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let objs = &imported.presentation.slides[0].objects;
    assert_eq!(objs.len(), 3);

    match &objs[0].content {
        ObjectContent::LiveVideo(lv) => {
            assert_eq!(lv.source_name, None);
            assert_eq!(lv.device_id, None);
        }
        other => panic!("expected LiveVideo for missing UUID, got {other:?}"),
    }
    match &objs[1].content {
        ObjectContent::LiveVideo(lv) => {
            assert_eq!(lv.source_name, None);
            assert_eq!(lv.device_id, None);
        }
        other => panic!("expected LiveVideo for corrupt UUID, got {other:?}"),
    }
    assert!(
        matches!(objs[2].content, ObjectContent::Video(_)),
        "обычное видео с movieData и f100 должно оставаться Video, получено: {:?}",
        objs[2].content
    );
}

#[test]
fn stops_media_and_soundtrack_repetition_bombs_and_malformed_numbers_fast() {
    use mk_model::{MediaRepeat, ObjectContent};

    let mp4 = sample_mp4_with_duration();
    let m4a = sample_m4a_with_duration();

    let mut meta = Vec::new();
    pb_data_info(&mut meta, 15, "v.mp4", "v-15.mp4");
    pb_data_info(&mut meta, 17, "a.m4a", "a-17.m4a");

    // 300 дорожек саундтрека → обрезается пределом 50 + предупреждение.
    let mut st = Vec::new();
    pb_f64(&mut st, 1, f64::NAN);
    pb_varint(&mut st, 2, 1);
    for _ in 0..300 {
        pb_data_ref(&mut st, 3, 17);
    }

    let mut sl = Vec::new();
    let mut s = Vec::new();

    // 300 видеообъектов, ссылающихся на один data_id + битые NaN/Inf/отрицательные числа.
    for i in 0..300u64 {
        let oid = 1000 + i;
        pb_ref(&mut sl, 7, oid);
        pb_ref(&mut sl, 42, oid);
        let mut mv = Vec::new();
        pb_drawable(&mut mv, 1, 10.0, 10.0, 200.0, 120.0, 0.0, 3);
        pb_f32(&mut mv, 3, if i == 0 { f32::NAN } else { -5.0 });
        pb_f32(&mut mv, 4, if i == 0 { f32::INFINITY } else { 1.0 });
        pb_f32(&mut mv, 5, 99999.0);
        pb_f32(&mut mv, 7, if i == 0 { f32::NAN } else { 9.0 });
        pb_data_ref(&mut mv, 14, 15);
        pb_varint(&mut mv, 24, 999);
        s.extend_from_slice(&iwa_object(oid, 3007, &mv));
    }

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    pb_ref(&mut show, 17, 50);

    let mut head = Vec::new();
    head.extend_from_slice(&iwa_object(1, 1, &doc));
    head.extend_from_slice(&iwa_object(2, 2, &show));
    head.extend_from_slice(&iwa_object(3, 11006, &meta));
    head.extend_from_slice(&iwa_object(50, 21, &st));
    head.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    head.extend_from_slice(&iwa_object(100, 5, &sl));
    head.extend_from_slice(&s);

    let z = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&head)),
        ("Data/v-15.mp4", &mp4),
        ("Data/a-17.m4a", &m4a),
    ]);

    let t0 = std::time::Instant::now();
    let (imported, report) = import_keynote(&z).unwrap();
    assert!(t0.elapsed().as_secs() < 2, "импорт должен быть мгновенным");
    assert_eq!(imported.media.len(), 2, "повторные ссылки дедуплицируются в MediaLibrary");
    assert_eq!(imported.presentation.show.soundtrack.tracks.len(), 50);
    assert!((imported.presentation.show.soundtrack.volume - 1.0).abs() < 1e-6);
    assert!(report.skipped.iter().any(|l| l.contains("дорожек саундтрека")));

    let ObjectContent::Video(v0) = &imported.presentation.slides[0].objects[0].content else { panic!("ожидали Video") };
    assert!((v0.volume - 1.0).abs() < 1e-6);
    assert_eq!(v0.trim_start_ms, 0);
    assert_eq!(v0.trim_end_ms, None);
    assert_eq!(v0.poster_time_ms, 4000, "poster_time_ms обрезан по duration_ms");
    assert_eq!(v0.repeat, MediaRepeat::None);
}

#[test]
fn keeps_media_start_after_previous_animation_in_build_order() {
    use mk_model::{BuildEffect, BuildTrigger, ObjectContent};

    let mp4 = sample_mp4_with_duration();
    let mut meta = Vec::new();
    pb_data_info(&mut meta, 15, "v.mp4", "v-15.mp4");

    // Фигура (id=200) появляется автоматически 1с, следом видео (id=201) стартует AfterPrevious 0ms.
    let mut sh = Vec::new();
    pb_drawable(&mut sh, 1, 40.0, 40.0, 200.0, 80.0, 0.0, 3);
    let mut mv = Vec::new();
    pb_drawable(&mut mv, 1, 40.0, 160.0, 320.0, 180.0, 0.0, 3);
    pb_data_ref(&mut mv, 14, 15);

    let b1 = pb_media_build(200, "In", "apple:dissolve");
    let b2 = pb_media_build(201, "In", "apple:movie-start");
    let c1 = pb_build_chunk(301, 0.0, 1.0, true, true);
    let c2 = pb_build_chunk(302, 0.0, 1.0, true, true);

    let mut sl = Vec::new();
    for id in [200u64, 201] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    pb_ref(&mut sl, 2, 301);
    pb_ref(&mut sl, 2, 302);
    pb_ref(&mut sl, 43, 401);
    pb_ref(&mut sl, 43, 402);

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(3, 11006, &meta));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(200, 3004, &sh));
    s.extend_from_slice(&iwa_object(201, 3007, &mv));
    s.extend_from_slice(&iwa_object(301, 8, &b1));
    s.extend_from_slice(&iwa_object(302, 8, &b2));
    s.extend_from_slice(&iwa_object(401, 153, &c1));
    s.extend_from_slice(&iwa_object(402, 153, &c2));

    let z = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&s)),
        ("Data/v-15.mp4", &mp4),
    ]);
    let (imported, report) = import_keynote(&z).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let slide = &imported.presentation.slides[0];
    assert!(matches!(slide.objects[1].content, ObjectContent::Video(_)));
    assert_eq!(slide.builds.len(), 2);
    assert_eq!(slide.builds[0].effect, BuildEffect::Dissolve);
    assert_eq!(slide.builds[1].effect, BuildEffect::StartMovie);
    assert_eq!(slide.builds[1].trigger, BuildTrigger::AfterPrevious { delay_ms: 0 });
}

#[test]
fn reports_movie_without_base_geometry_and_rejects_unknown_content_substring() {
    let mp4 = sample_mp4_with_duration();
    let mut meta = Vec::new();
    pb_data_info(&mut meta, 15, "v.mp4", "v-15.mp4");

    // 1) TSD.MovieArchive без базы (нет поля 1), но с movieData (14) → должен попасть в отчёт потерь.
    let mut no_base = Vec::new();
    pb_data_ref(&mut no_base, 14, 15);

    // 2) Нормальное видео + сборка type="content" с подстрокой "stop" в неизвестном имени эффекта →
    //    не должна случайно стать StopMovie, а должна попасть в отчёт потерь.
    let mut ok_mv = Vec::new();
    pb_drawable(&mut ok_mv, 1, 20.0, 20.0, 320.0, 180.0, 0.0, 3);
    pb_data_ref(&mut ok_mv, 14, 15);

    let bogus_build = pb_media_build(202, "content", "apple:custom-stopwatch");
    let bogus_chunk = pb_build_chunk(301, 0.0, 1.0, false, true);

    let mut sl = Vec::new();
    for id in [201u64, 202] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    pb_ref(&mut sl, 2, 301);
    pb_ref(&mut sl, 43, 401);

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(3, 11006, &meta));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(201, 3007, &no_base));
    s.extend_from_slice(&iwa_object(202, 3007, &ok_mv));
    s.extend_from_slice(&iwa_object(301, 8, &bogus_build));
    s.extend_from_slice(&iwa_object(401, 153, &bogus_chunk));

    let z = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&s)),
        ("Data/v-15.mp4", &mp4),
    ]);

    let (imported, report) = import_keynote(&z).unwrap();
    assert_eq!(imported.presentation.slides[0].objects.len(), 1);
    assert!(imported.presentation.slides[0].builds.is_empty());
    let joined = report.skipped.join("\n");
    assert!(joined.contains("без геометрии"), "{joined}");
    assert!(joined.contains("воспроизведения медиа"), "{joined}");
}

#[test]
fn imports_audio_only_autoplay_and_legacy_movie_archive_autoplay_field_8() {
    use mk_model::{BuildEffect, BuildPhase, BuildTrigger};

    let mp4 = sample_mp4_with_duration();
    let m4a = sample_m4a_with_duration();

    let mut meta = Vec::new();
    pb_data_info(&mut meta, 15, "clip.mp4", "clip-15.mp4");
    pb_data_info(&mut meta, 16, "voice.m4a", "voice-16.m4a");

    // Слайд 1 (как в живом Keynote 14.5): только аудио без других сборок —
    // Keynote пишет сборку apple:audio-start (auto=1, referent=1), поле 8 (autoPlay) не ставит.
    let mut a_live = Vec::new();
    pb_drawable(&mut a_live, 1, 200.0, 200.0, 90.0, 90.0, 0.0, 1);
    pb_varint(&mut a_live, 9, 1); // audioOnly
    pb_data_ref(&mut a_live, 14, 16);
    let b_live = pb_media_build(201, "In", "apple:audio-start");
    let ch_live = pb_build_chunk(301, 0.0, 1.0, true, true);
    let mut sl1 = Vec::new();
    pb_ref(&mut sl1, 7, 201);
    pb_ref(&mut sl1, 42, 201);
    pb_ref(&mut sl1, 2, 301);
    pb_ref(&mut sl1, 43, 401);

    // Слайд 2 (старый формат .key без сборок, но с устаревшим полем TSD.MovieArchive.autoPlay = 8):
    // оба объекта — и видео, и аудио — должны восстановиться как сборки StartMovie / StartAudio «После перехода».
    let mut v_legacy = Vec::new();
    pb_drawable(&mut v_legacy, 1, 50.0, 50.0, 640.0, 360.0, 0.0, 1);
    pb_varint(&mut v_legacy, 8, 1); // legacy autoPlay
    pb_data_ref(&mut v_legacy, 14, 15);

    let mut a_legacy = Vec::new();
    pb_drawable(&mut a_legacy, 1, 750.0, 100.0, 90.0, 90.0, 0.0, 2);
    pb_varint(&mut a_legacy, 8, 1); // legacy autoPlay
    pb_varint(&mut a_legacy, 9, 1); // audioOnly
    pb_data_ref(&mut a_legacy, 14, 16);

    let mut sl2 = Vec::new();
    for id in [202u64, 203] {
        pb_ref(&mut sl2, 7, id);
        pb_ref(&mut sl2, 42, id);
    }

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    pb_ref(&mut tree, 2, 11);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(3, 11006, &meta));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(11, 4, &make_slide_node(101, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl1));
    s.extend_from_slice(&iwa_object(101, 5, &sl2));
    s.extend_from_slice(&iwa_object(201, 3007, &a_live));
    s.extend_from_slice(&iwa_object(202, 3007, &v_legacy));
    s.extend_from_slice(&iwa_object(203, 3007, &a_legacy));
    s.extend_from_slice(&iwa_object(301, 8, &b_live));
    s.extend_from_slice(&iwa_object(401, 153, &ch_live));

    let z = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&s)),
        ("Data/clip-15.mp4", &mp4),
        ("Data/voice-16.m4a", &m4a),
    ]);

    let (imported, _report) = import_keynote(&z).unwrap();
    assert_eq!(imported.presentation.slides.len(), 2);

    // Слайд 1: живой формат Keynote 14.5 (только аудио, автостарт через сборку StartAudio).
    let s1 = &imported.presentation.slides[0];
    assert_eq!(s1.objects.len(), 1);
    assert!(!s1.media_starts_on_click(&s1.objects[0].id));
    assert_eq!(s1.builds.len(), 1);
    assert_eq!(
        (s1.builds[0].phase, &s1.builds[0].effect, &s1.builds[0].trigger),
        (BuildPhase::In, &BuildEffect::StartAudio, &BuildTrigger::AfterPrevious { delay_ms: 0 })
    );

    // Слайд 2: старый .key с полем 8 (autoPlay) без сборок — и видео, и аудио получили сборки автостарта.
    let s2 = &imported.presentation.slides[1];
    assert_eq!(s2.objects.len(), 2);
    assert!(!s2.media_starts_on_click(&s2.objects[0].id));
    assert!(!s2.media_starts_on_click(&s2.objects[1].id));
    assert_eq!(s2.builds.len(), 2);
    assert_eq!(
        (&s2.builds[0].object, &s2.builds[0].effect, &s2.builds[0].trigger),
        (&s2.objects[0].id, &BuildEffect::StartMovie, &BuildTrigger::AfterPrevious { delay_ms: 0 })
    );
    assert_eq!(
        (&s2.builds[1].object, &s2.builds[1].effect, &s2.builds[1].trigger),
        (&s2.objects[1].id, &BuildEffect::StartAudio, &BuildTrigger::AfterPrevious { delay_ms: 0 })
    );
}

fn pb_cocoa_date(cocoa_secs: f64) -> Vec<u8> {
    let mut d = Vec::new();
    pb_f64(&mut d, 1, cocoa_secs);
    d
}

fn pb_author(name: &str) -> Vec<u8> {
    let mut a = Vec::new();
    pb_str(&mut a, 1, name);
    a
}

fn pb_comment_storage(text: &str, cocoa_secs: Option<f64>, author_id: Option<u64>, replies: &[u64]) -> Vec<u8> {
    let mut c = Vec::new();
    if !text.is_empty() {
        pb_str(&mut c, 1, text);
    }
    if let Some(secs) = cocoa_secs {
        pb_bytes(&mut c, 2, &pb_cocoa_date(secs));
    }
    if let Some(aid) = author_id {
        pb_ref(&mut c, 3, aid);
    }
    for &rid in replies {
        pb_ref(&mut c, 4, rid);
    }
    c
}

fn pb_caption_or_title(storage_id: u64, pos_id: u64, kind: u32) -> Vec<u8> {
    let mut sh = Vec::new();
    pb_drawable(&mut sh, 1, 0.0, 0.0, 200.0, 36.0, 0.0, 1);
    let mut si = Vec::new();
    pb_bytes(&mut si, 1, &sh);
    pb_ref(&mut si, 2, storage_id);
    pb_ref(&mut si, 4, storage_id);
    let mut out = Vec::new();
    pb_bytes(&mut out, 1, &si);
    pb_ref(&mut out, 2, pos_id);
    pb_varint(&mut out, 3, kind as u64);
    out
}

fn pb_caption_pos(anchor_obj: u32, anchor_cap: u32) -> Vec<u8> {
    let mut p = Vec::new();
    pb_varint(&mut p, 1, anchor_obj as u64);
    pb_varint(&mut p, 2, anchor_cap as u64);
    p
}

#[test]
fn imports_free_and_object_comments_with_author_date_and_replies_warning() {
    let mut s = Vec::new();
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    // Автор id=14 ("Yury Kurilov")
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(14, 212, &pb_author("Yury Kurilov")));

    // Фигура id=201 с объектным комментарием id=301 (и ответом id=302 → предупреждение в отчёте).
    let mut d201 = Vec::new();
    let mut geom = Vec::new();
    let mut pos = Vec::new();
    pb_f32(&mut pos, 1, 160.0);
    pb_f32(&mut pos, 2, 180.0);
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, 400.0);
    pb_f32(&mut sz, 2, 240.0);
    pb_bytes(&mut geom, 1, &pos);
    pb_bytes(&mut geom, 2, &sz);
    pb_varint(&mut geom, 3, 3);
    pb_bytes(&mut d201, 1, &geom);
    pb_ref(&mut d201, 6, 301); // comment
    let mut sh201 = Vec::new();
    pb_bytes(&mut sh201, 1, &d201);
    s.extend_from_slice(&iwa_object(201, 3004, &sh201));

    // 817_777_488.6861 сек от 2001-01-01T00:00:00Z → 2026-12-01T00:24:48Z
    s.extend_from_slice(&iwa_object(
        301,
        3056,
        &pb_comment_storage("Проверить овал и подпись", Some(817_777_488.6861), Some(14), &[302]),
    ));
    s.extend_from_slice(&iwa_object(302, 3056, &pb_comment_storage("Ответ", None, Some(14), &[])));

    // Свободный жёлтый стикер id=202 (type=2014): pos=(735, 408.5), size=(450, 263) -> center=(960, 540).
    let mut free_sh = Vec::new();
    pb_drawable(&mut free_sh, 1, 735.0, 408.5, 450.0, 263.0, 0.0, 3);
    let mut free_si = Vec::new();
    pb_bytes(&mut free_si, 1, &free_sh);
    pb_ref(&mut free_si, 4, 303);
    let mut free_info = Vec::new();
    pb_bytes(&mut free_info, 1, &free_si);
    pb_ref(&mut free_info, 2, 304);
    s.extend_from_slice(&iwa_object(202, 2014, &free_info));

    let mut st303 = Vec::new();
    pb_str(&mut st303, 3, "Общая заметка по слайду 1");
    s.extend_from_slice(&iwa_object(303, 2001, &st303));
    s.extend_from_slice(&iwa_object(
        304,
        3056,
        &pb_comment_storage("", Some(817_777_488.6861), Some(14), &[]),
    ));

    let mut sl = Vec::new();
    for id in [201u64, 202] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    s.extend_from_slice(&iwa_object(100, 5, &sl));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, report) = import_keynote(&z).unwrap();
    let slide = &imported.presentation.slides[0];
    assert_eq!(slide.objects.len(), 1, "free comment must not become SlideObject");
    assert_eq!(slide.comments.len(), 2);

    let obj_c = slide.comments.iter().find(|c| c.object.is_some()).expect("object comment");
    assert_eq!(obj_c.object.as_ref(), Some(&slide.objects[0].id));
    assert_eq!(obj_c.author, "Yury Kurilov");
    assert_eq!(obj_c.created, "2026-12-01T00:24:48Z");
    assert_eq!(obj_c.text, "Проверить овал и подпись");
    assert!((obj_c.x - 160.0).abs() < 1e-3 && (obj_c.y - 180.0).abs() < 1e-3);

    let free_c = slide.comments.iter().find(|c| c.object.is_none()).expect("free comment");
    assert_eq!(free_c.author, "Yury Kurilov");
    assert_eq!(free_c.created, "2026-12-01T00:24:48Z");
    assert_eq!(free_c.text, "Общая заметка по слайду 1");
    assert!((free_c.x - 960.0).abs() < 1e-3 && (free_c.y - 540.0).abs() < 1e-3);

    assert!(
        report.skipped.iter().any(|l| l.contains("ответы на комментарии")),
        "expected replies warning, got {:?}",
        report.skipped
    );
    assert!(
        !report.skipped.iter().any(|l| l.contains("неподдерживаемые объекты")),
        "free comment must not emit unsupported drawable warning: {:?}",
        report.skipped
    );
}

#[test]
fn imports_image_mask_shape_without_crop_and_with_local_crop() {
    use mk_model::{ObjectContent, ShapeGeometry};

    let png = make_tiny_png();
    let mut meta = Vec::new();
    pb_data_info(&mut meta, 12, "photo.png", "photo-12.png");

    let mut s = Vec::new();
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(3, 11006, &meta));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));

    // Картинка 1 (id=201): (160, 180, 520, 390), овальная маска (id=251) в локальных координатах (parent=201, pos=0,0, size=520,390)
    // с нулевыми Line-сегментами и висячим Move после Close (как в живом Keynote 14.5 после PPTX).
    let mut img1 = Vec::new();
    pb_drawable(&mut img1, 1, 160.0, 180.0, 520.0, 390.0, 0.0, 3);
    pb_ref(&mut img1, 5, 251);
    pb_data_ref(&mut img1, 11, 12);
    s.extend_from_slice(&iwa_object(201, 3005, &img1));

    let pb_pt = |x: f32, y: f32| {
        let mut p = Vec::new();
        pb_f32(&mut p, 1, x);
        pb_f32(&mut p, 2, y);
        p
    };
    let pb_el = |ty: u32, pts: &[(f32, f32)]| {
        let mut e = Vec::new();
        pb_varint(&mut e, 1, ty as u64);
        for &(x, y) in pts {
            pb_bytes(&mut e, 2, &pb_pt(x, y));
        }
        e
    };
    let mut oval_path = Vec::new();
    for el in [
        pb_el(1, &[(0.0, 195.0)]),
        pb_el(2, &[(0.0, 195.0)]), // вырожденная нулевая линия
        pb_el(4, &[(0.0, 87.3), (116.41, 0.0), (260.0, 0.0)]),
        pb_el(2, &[(260.0, 0.0)]),
        pb_el(4, &[(403.59, 0.0), (520.0, 87.3), (520.0, 195.0)]),
        pb_el(2, &[(520.0, 195.0)]),
        pb_el(4, &[(520.0, 302.7), (403.59, 390.0), (260.0, 390.0)]),
        pb_el(2, &[(260.0, 390.0)]),
        pb_el(4, &[(116.41, 390.0), (0.0, 302.7), (0.0, 195.0)]),
        pb_el(5, &[]),
        pb_el(1, &[(0.0, 195.0)]), // висячий Move после Close
    ] {
        pb_bytes(&mut oval_path, 1, &el);
    }
    let mut bz = Vec::new();
    let mut nat = Vec::new();
    pb_f32(&mut nat, 1, 520.0);
    pb_f32(&mut nat, 2, 390.0);
    pb_bytes(&mut bz, 2, &nat);
    pb_bytes(&mut bz, 3, &oval_path);
    let mut ps1 = Vec::new();
    pb_bytes(&mut ps1, 5, &bz);

    let mut m1_d = Vec::new();
    let mut m1_g = Vec::new();
    pb_bytes(&mut m1_g, 1, &pb_pt(0.0, 0.0));
    pb_bytes(&mut m1_g, 2, &nat);
    pb_varint(&mut m1_g, 3, 3);
    pb_bytes(&mut m1_d, 1, &m1_g);
    pb_ref(&mut m1_d, 2, 201); // parent = img1!
    let mut mask1 = Vec::new();
    pb_bytes(&mut mask1, 1, &m1_d);
    pb_bytes(&mut mask1, 2, &ps1);
    s.extend_from_slice(&iwa_object(251, 3006, &mask1));

    // Картинка 2 (id=202): (800, 100, 500, 400), локальная маска с обрезкой (50, 25, 400, 300) и скруглённым прямоугольником r=24.
    let mut img2 = Vec::new();
    pb_drawable(&mut img2, 1, 800.0, 100.0, 500.0, 400.0, 0.0, 3);
    pb_ref(&mut img2, 5, 252);
    pb_data_ref(&mut img2, 11, 12);
    s.extend_from_slice(&iwa_object(202, 3005, &img2));

    let mut m2_d = Vec::new();
    let mut m2_g = Vec::new();
    pb_bytes(&mut m2_g, 1, &pb_pt(50.0, 25.0));
    pb_bytes(&mut m2_g, 2, &pb_pt(400.0, 300.0));
    pb_varint(&mut m2_g, 3, 3);
    pb_bytes(&mut m2_d, 1, &m2_g);
    pb_ref(&mut m2_d, 2, 202);
    let mut sc = Vec::new();
    pb_varint(&mut sc, 1, 0); // RoundedRectangle
    pb_f32(&mut sc, 2, 24.0);
    let mut ps2 = Vec::new();
    pb_bytes(&mut ps2, 4, &sc);
    let mut mask2 = Vec::new();
    pb_bytes(&mut mask2, 1, &m2_d);
    pb_bytes(&mut mask2, 2, &ps2);
    s.extend_from_slice(&iwa_object(252, 3006, &mask2));

    let mut sl = Vec::new();
    for id in [201u64, 202] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    s.extend_from_slice(&iwa_object(100, 5, &sl));

    let z = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&s)),
        ("Data/photo-12.png", &png),
    ]);
    let (imported, _) = import_keynote(&z).unwrap();
    let objs = &imported.presentation.slides[0].objects;
    assert_eq!(objs.len(), 2);

    // Картинка 1: позиция не сбилась, crop = None, mask_shape = Ellipse!
    assert!((objs[0].frame.x - 160.0).abs() < 1e-3 && (objs[0].frame.y - 180.0).abs() < 1e-3);
    assert!((objs[0].frame.width - 520.0).abs() < 1e-3 && (objs[0].frame.height - 390.0).abs() < 1e-3);
    let ObjectContent::Image(im1) = &objs[0].content else { panic!("expected image 1") };
    assert!(im1.crop.is_none(), "local zero-crop mask must not crop image: {:?}", im1.crop);
    assert_eq!(im1.mask_shape, Some(ShapeGeometry::Ellipse));

    // Картинка 2: локальный кроп сдвинул рамку в (850, 125, 400, 300) и поставил RoundedRectangle!
    assert!((objs[1].frame.x - 850.0).abs() < 1e-3 && (objs[1].frame.y - 125.0).abs() < 1e-3);
    assert!((objs[1].frame.width - 400.0).abs() < 1e-3 && (objs[1].frame.height - 300.0).abs() < 1e-3);
    let ObjectContent::Image(im2) = &objs[1].content else { panic!("expected image 2") };
    let crop = im2.crop.expect("expected crop");
    assert!((crop.left - 0.1).abs() < 1e-3);
    assert!((crop.top - 0.0625).abs() < 1e-3);
    assert!((crop.right - 0.1).abs() < 1e-3);
    assert!((crop.bottom - 0.1875).abs() < 1e-3);
    assert_eq!(im2.mask_shape, Some(ShapeGeometry::RoundedRectangle { corner_radius: 24.0 }));
}

#[test]
fn imports_object_title_and_caption_top_bottom_placeholder_hidden_and_group() {
    use mk_model::{ObjectContent, TitlePosition};

    let mut s = Vec::new();
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));

    // Позиции (634): top=(1=7,2=1), bottom=(1=1,2=7)
    s.extend_from_slice(&iwa_object(601, 634, &pb_caption_pos(7, 1)));
    s.extend_from_slice(&iwa_object(602, 634, &pb_caption_pos(1, 7)));
    // Пустая заглушка 3097 (подпись выключена)
    s.extend_from_slice(&iwa_object(603, 3097, &[]));

    // Тексты: пустой (плейсхолдер Keynote) и пользовательский
    s.extend_from_slice(&iwa_object(701, 2001, &[]));
    let mut st_custom = Vec::new();
    pb_str(&mut st_custom, 3, "Нижний заголовок");
    s.extend_from_slice(&iwa_object(702, 2001, &st_custom));
    let mut st_cap = Vec::new();
    pb_str(&mut st_cap, 3, "Подпись карточки");
    s.extend_from_slice(&iwa_object(703, 2001, &st_cap));

    s.extend_from_slice(&iwa_object(501, 633, &pb_caption_or_title(701, 601, 2))); // пустой title сверху
    s.extend_from_slice(&iwa_object(502, 633, &pb_caption_or_title(702, 602, 2))); // custom title снизу
    s.extend_from_slice(&iwa_object(503, 633, &pb_caption_or_title(703, 602, 1))); // custom caption

    // Объект 1 (фигура): пустой Title сверху + отключённый Caption (3097).
    let mut d1 = Vec::new();
    let mut g1 = Vec::new();
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, 200.0);
    pb_f32(&mut sz, 2, 120.0);
    pb_bytes(&mut g1, 2, &sz);
    pb_bytes(&mut d1, 1, &g1);
    pb_ref(&mut d1, 10, 501);
    pb_ref(&mut d1, 11, 603); // 3097
    let mut sh1 = Vec::new();
    pb_bytes(&mut sh1, 1, &d1);
    s.extend_from_slice(&iwa_object(201, 3004, &sh1));

    // Объект 2 (группа с дочерней фигурой): Title снизу + Caption, и скрытый child title_hidden=1.
    let mut d_child = Vec::new();
    pb_bytes(&mut d_child, 1, &g1);
    pb_ref(&mut d_child, 10, 501);
    pb_varint(&mut d_child, 12, 1); // title_hidden = true
    let mut sh_child = Vec::new();
    pb_bytes(&mut sh_child, 1, &d_child);
    s.extend_from_slice(&iwa_object(203, 3004, &sh_child));

    let mut d_grp = Vec::new();
    pb_bytes(&mut d_grp, 1, &g1);
    pb_ref(&mut d_grp, 10, 502);
    pb_ref(&mut d_grp, 11, 503);
    let mut grp = Vec::new();
    pb_bytes(&mut grp, 1, &d_grp);
    pb_ref(&mut grp, 2, 203);
    s.extend_from_slice(&iwa_object(202, 3008, &grp));

    let mut sl = Vec::new();
    for id in [201u64, 202] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    s.extend_from_slice(&iwa_object(100, 5, &sl));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let objs = &imported.presentation.slides[0].objects;
    assert_eq!(objs.len(), 2);

    let t1 = objs[0].title.as_ref().expect("obj 1 title");
    assert_eq!(t1.position, TitlePosition::Top);
    assert_eq!(t1.text.body.text(), "Заголовок");
    assert!(objs[0].caption.is_none(), "3097 placeholder must not create caption");

    let t2 = objs[1].title.as_ref().expect("group title");
    assert_eq!(t2.position, TitlePosition::Bottom);
    assert_eq!(t2.text.body.text(), "Нижний заголовок");
    let c2 = objs[1].caption.as_ref().expect("group caption");
    assert_eq!(c2.body.text(), "Подпись карточки");
    if let ObjectContent::Group(g) = &objs[1].content {
        assert!(g.objects[0].title.is_none(), "title_hidden=1 must suppress title");
    } else {
        panic!("expected group");
    }
}

#[test]
fn keynote_comments_handle_malformed_dates_and_slide_limit() {
    let mut s = Vec::new();
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));

    let mut sl = Vec::new();
    // 205 свободных комментариев (лимит 200 на слайд), первый с NaN и второй с датой +1e18.
    for i in 0u64..205 {
        let info_id = 1000 + i * 2;
        let st_id = info_id + 1;
        let mut free_sh = Vec::new();
        pb_drawable(&mut free_sh, 1, 10.0, 10.0, 100.0, 100.0, 0.0, 3);
        let mut free_si = Vec::new();
        pb_bytes(&mut free_si, 1, &free_sh);
        let mut free_info = Vec::new();
        pb_bytes(&mut free_info, 1, &free_si);
        pb_ref(&mut free_info, 2, st_id);
        s.extend_from_slice(&iwa_object(info_id, 2014, &free_info));

        let bad_date = if i == 0 {
            Some(f64::NAN)
        } else if i == 1 {
            Some(1e18)
        } else {
            None
        };
        s.extend_from_slice(&iwa_object(
            st_id,
            3056,
            &pb_comment_storage("hi", bad_date, Some(999_999), &[]),
        ));
        pb_ref(&mut sl, 7, info_id);
        pb_ref(&mut sl, 42, info_id);
    }
    s.extend_from_slice(&iwa_object(100, 5, &sl));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, report) = import_keynote(&z).unwrap();
    let slide = &imported.presentation.slides[0];
    assert_eq!(slide.comments.len(), 200);
    assert_eq!(slide.comments[0].created, "");
    assert_eq!(slide.comments[1].created, "");
    assert_eq!(slide.comments[0].author, "Автор");
    assert!(
        report.skipped.iter().any(|l| l.contains("превышен предел числа комментариев")),
        "expected comment limit warning, got {:?}",
        report.skipped
    );
}

#[test]
fn keynote_comments_cap_at_2000_per_document() {
    // 12 слайдов по 180 свободных комментариев = 2160 (меньше лимита 200 на слайд) →
    // срабатывает общий лимит 2000 комментариев на документ.
    let mut s = Vec::new();
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    for i in 0u64..12 {
        pb_ref(&mut tree, 2, 10 + i);
    }
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));

    let mut next_id = 10_000u64;
    for si in 0u64..12 {
        let slide_id = 100 + si;
        s.extend_from_slice(&iwa_object(10 + si, 4, &make_slide_node(slide_id, false, 1)));
        let mut sl = Vec::new();
        for _ in 0..180 {
            let info_id = next_id;
            let st_id = next_id + 1;
            next_id += 2;
            let mut free_sh = Vec::new();
            pb_drawable(&mut free_sh, 1, 10.0, 10.0, 100.0, 100.0, 0.0, 3);
            let mut free_si = Vec::new();
            pb_bytes(&mut free_si, 1, &free_sh);
            let mut free_info = Vec::new();
            pb_bytes(&mut free_info, 1, &free_si);
            pb_ref(&mut free_info, 2, st_id);
            s.extend_from_slice(&iwa_object(info_id, 2014, &free_info));
            s.extend_from_slice(&iwa_object(st_id, 3056, &pb_comment_storage("c", None, None, &[])));
            pb_ref(&mut sl, 7, info_id);
            pb_ref(&mut sl, 42, info_id);
        }
        s.extend_from_slice(&iwa_object(slide_id, 5, &sl));
    }

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, report) = import_keynote(&z).unwrap();
    let total: usize = imported.presentation.slides.iter().map(|sl| sl.comments.len()).sum();
    assert_eq!(total, 2_000);
    assert_eq!(imported.presentation.slides[10].comments.len(), 180);
    assert_eq!(imported.presentation.slides[11].comments.len(), 20);
    assert!(
        report
            .skipped
            .iter()
            .any(|l| l.contains("превышен предел числа комментариев документа")),
        "expected document comment limit warning, got {:?}",
        report.skipped
    );
}

#[test]
fn keynote_reports_comments_skipped_in_template_layouts() {
    // Макет темы содержит свободный комментарий (2014) и фигуру с объектным комментарием (field 6) →
    // в отчёте потерь должна быть явная строка «комментарии в макетах не поддерживаются и не перенесены».
    let mut s = Vec::new();
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_ref(&mut show, 2, 50); // theme = 50
    pb_bytes(&mut show, 3, &tree);

    let mut theme = Vec::new();
    pb_ref(&mut theme, 2, 60); // template slide = 60

    // Объект на макете с комментарием (field 6 -> 301)
    let mut d_sh = Vec::new();
    let mut g = Vec::new();
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, 200.0);
    pb_f32(&mut sz, 2, 100.0);
    pb_bytes(&mut g, 2, &sz);
    pb_bytes(&mut d_sh, 1, &g);
    pb_ref(&mut d_sh, 6, 301);
    let mut sh = Vec::new();
    pb_bytes(&mut sh, 1, &d_sh);

    // Свободный комментарий на макете (2014)
    let mut free_sh = Vec::new();
    pb_drawable(&mut free_sh, 1, 50.0, 50.0, 200.0, 120.0, 0.0, 3);
    let mut free_si = Vec::new();
    pb_bytes(&mut free_si, 1, &free_sh);
    let mut free_info = Vec::new();
    pb_bytes(&mut free_info, 1, &free_si);
    pb_ref(&mut free_info, 2, 301);

    let mut tmpl = Vec::new();
    pb_ref(&mut tmpl, 7, 201);
    pb_ref(&mut tmpl, 42, 201);
    pb_ref(&mut tmpl, 7, 202);
    pb_ref(&mut tmpl, 42, 202);
    pb_str(&mut tmpl, 10, "Макет с заметкой");

    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(50, 10, &theme));
    s.extend_from_slice(&iwa_object(60, 6, &tmpl));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &[]));
    s.extend_from_slice(&iwa_object(201, 3004, &sh));
    s.extend_from_slice(&iwa_object(202, 2014, &free_info));
    s.extend_from_slice(&iwa_object(301, 3056, &pb_comment_storage("в макете", None, None, &[])));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (_imported, report) = import_keynote(&z).unwrap();
    assert!(
        report.skipped.iter().any(|l| l.contains("комментарии в макетах")),
        "expected template comments warning, got {:?}",
        report.skipped
    );
}

#[test]
fn keynote_group_object_comment_uses_slide_coordinates_with_offset_and_rotation() {
    // 1) Смещённая группа (200, 100, 400, 200) без поворота: дочерняя фигура в локальных (50, 40, 100, 60) →
    //    комментарий должен получить координаты слайда (250, 140).
    // 2) Группа (200, 100, 400, 200) с поворотом 90° по часовой (в Keynote угол против часовой = -90°):
    //    центр группы = (400, 200); локальный центр дочерней (50, 40, 100, 60) = (250+50, 140+30) = (300, 170);
    //    dx = -100, dy = -30 → поворот +90° CW: rx = 400 - (-30) = 430, ry = 200 + (-100) = 100 →
    //    левый верхний угол объекта на слайде = (430 - 50, 100 - 30) = (380, 70)!
    let make_child = |comment_id: u64| -> Vec<u8> {
        let mut d = Vec::new();
        let mut g = Vec::new();
        let mut pos = Vec::new();
        pb_f32(&mut pos, 1, 50.0);
        pb_f32(&mut pos, 2, 40.0);
        let mut sz = Vec::new();
        pb_f32(&mut sz, 1, 100.0);
        pb_f32(&mut sz, 2, 60.0);
        pb_bytes(&mut g, 1, &pos);
        pb_bytes(&mut g, 2, &sz);
        pb_varint(&mut g, 3, 3);
        pb_bytes(&mut d, 1, &g);
        pb_ref(&mut d, 6, comment_id);
        let mut sh = Vec::new();
        pb_bytes(&mut sh, 1, &d);
        sh
    };
    let make_group = |child_id: u64, ccw_angle: f32| -> Vec<u8> {
        let mut grp = Vec::new();
        pb_drawable(&mut grp, 1, 200.0, 100.0, 400.0, 200.0, ccw_angle, 3);
        pb_ref(&mut grp, 2, child_id);
        grp
    };

    let mut s = Vec::new();
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));

    s.extend_from_slice(&iwa_object(301, 3056, &pb_comment_storage("plain", None, None, &[])));
    s.extend_from_slice(&iwa_object(302, 3056, &pb_comment_storage("rot90", None, None, &[])));
    s.extend_from_slice(&iwa_object(211, 3004, &make_child(301)));
    s.extend_from_slice(&iwa_object(212, 3004, &make_child(302)));
    s.extend_from_slice(&iwa_object(201, 3008, &make_group(211, 0.0)));
    s.extend_from_slice(&iwa_object(202, 3008, &make_group(212, -90.0)));

    let mut sl = Vec::new();
    for id in [201u64, 202] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    s.extend_from_slice(&iwa_object(100, 5, &sl));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let comments = &imported.presentation.slides[0].comments;
    assert_eq!(comments.len(), 2);

    let c_plain = comments.iter().find(|c| c.text == "plain").unwrap();
    assert!((c_plain.x - 250.0).abs() < 1e-3 && (c_plain.y - 140.0).abs() < 1e-3, "got ({}, {})", c_plain.x, c_plain.y);

    let c_rot = comments.iter().find(|c| c.text == "rot90").unwrap();
    assert!((c_rot.x - 380.0).abs() < 1e-3 && (c_rot.y - 70.0).abs() < 1e-3, "got ({}, {})", c_rot.x, c_rot.y);
}

#[test]
fn imports_text_outline_shadow_highlight_script_ligatures_and_font_weights() {
    use mk_model::{Ligatures, ObjectContent, TextScript};

    let pb_srgb = |r: f32, g: f32, b: f32, a: f32| {
        let mut c = Vec::new();
        pb_varint(&mut c, 1, 1);
        pb_f32(&mut c, 3, r);
        pb_f32(&mut c, 4, g);
        pb_f32(&mut c, 5, b);
        pb_f32(&mut c, 6, a);
        pb_varint(&mut c, 12, 1);
        c
    };
    let pb_stroke = |r: f32, g: f32, b: f32, width: f32, empty: bool| {
        let mut st = Vec::new();
        pb_bytes(&mut st, 1, &pb_srgb(r, g, b, 1.0));
        pb_f32(&mut st, 2, width);
        let mut pat = Vec::new();
        pb_varint(&mut pat, 1, if empty { 2 } else { 1 }); // 2 = TSDEmptyPattern, 1 = solid
        pb_bytes(&mut st, 6, &pat);
        st
    };
    let pb_shadow = |angle: f32, offset: f32, blur: u64, opacity: f32, enabled: bool| {
        let mut sh = Vec::new();
        pb_bytes(&mut sh, 1, &pb_srgb(0.0, 0.0, 0.0, 1.0));
        pb_f32(&mut sh, 2, angle);
        pb_f32(&mut sh, 3, offset);
        pb_varint(&mut sh, 4, blur);
        pb_f32(&mut sh, 5, opacity);
        pb_varint(&mut sh, 6, u64::from(enabled));
        sh
    };

    // Базовый стиль абзаца (id=501): Light 300 + контур 2.5pt + тень вправо-вниз (51.34°, dist=6.403).
    let mut cp_base = Vec::new();
    pb_f32(&mut cp_base, 3, 48.0);
    pb_str(&mut cp_base, 5, "HelveticaNeue-Light");
    pb_bytes(&mut cp_base, 21, &pb_shadow(51.34, 6.403, 6, 0.6274, true));
    pb_bytes(&mut cp_base, 44, &pb_stroke(0.1, 0.2, 0.6, 2.5, false));
    let mut ps_base = Vec::new();
    pb_bytes(&mut ps_base, 11, &cp_base);

    // Char styles (type=2021):
    // 511: сбрасывает контур и тень, ставит жёлтую подсветку (field 23) и Medium 500
    let mut cp1 = Vec::new();
    pb_str(&mut cp1, 5, "HelveticaNeue-Medium");
    pb_bytes(&mut cp1, 21, &pb_shadow(0.0, 0.0, 0, 1.0, false));
    pb_bytes(&mut cp1, 23, &pb_srgb(1.0, 0.9, 0.0, 1.0));
    pb_bytes(&mut cp1, 44, &pb_stroke(0.0, 0.0, 0.0, 1.0, true));
    let mut cs1 = Vec::new();
    pb_bytes(&mut cs1, 11, &cp1);

    // 512: superscript (10=1) + ligatures=None (16=1)
    let mut cp2 = Vec::new();
    pb_varint(&mut cp2, 10, 1);
    pb_varint(&mut cp2, 16, 1);
    let mut cs2 = Vec::new();
    pb_bytes(&mut cs2, 11, &cp2);

    // 513: subscript (10=2) + ligatures=All (16=2) + CondensedBlack (900)
    let mut cp3 = Vec::new();
    pb_str(&mut cp3, 5, "HelveticaNeue-CondensedBlack");
    pb_varint(&mut cp3, 10, 2);
    pb_varint(&mut cp3, 16, 2);
    let mut cs3 = Vec::new();
    pb_bytes(&mut cs3, 11, &cp3);

    // 514: явный bold=true поверх Light 300 → должен поднять font_weight до 700
    let mut cp4 = Vec::new();
    pb_varint(&mut cp4, 1, 1);
    let mut cs4 = Vec::new();
    pb_bytes(&mut cs4, 11, &cp4);

    // Текст: "AA" (0..2 base) + "BB" (2..4 cs1) + "2" (4..5 cs2) + "3" (5..6 cs3) + "CC" (6..8 cs4)
    let pb_attr_entry = |pos: u64, ref_id: Option<u64>| {
        let mut e = Vec::new();
        pb_varint(&mut e, 1, pos);
        if let Some(id) = ref_id {
            pb_ref(&mut e, 2, id);
        }
        e
    };
    let mut para_tbl = Vec::new();
    pb_bytes(&mut para_tbl, 1, &pb_attr_entry(0, Some(501)));
    let mut char_tbl = Vec::new();
    pb_bytes(&mut char_tbl, 1, &pb_attr_entry(0, None));
    pb_bytes(&mut char_tbl, 1, &pb_attr_entry(2, Some(511)));
    pb_bytes(&mut char_tbl, 1, &pb_attr_entry(4, Some(512)));
    pb_bytes(&mut char_tbl, 1, &pb_attr_entry(5, Some(513)));
    pb_bytes(&mut char_tbl, 1, &pb_attr_entry(6, Some(514)));

    let mut storage = Vec::new();
    pb_str(&mut storage, 3, "AABB23CC");
    pb_bytes(&mut storage, 5, &para_tbl);
    pb_bytes(&mut storage, 8, &char_tbl);

    let mut sh = Vec::new();
    pb_drawable(&mut sh, 1, 100.0, 100.0, 800.0, 200.0, 0.0, 3);
    let mut si = Vec::new();
    pb_bytes(&mut si, 1, &sh);
    pb_ref(&mut si, 4, 301);
    pb_varint(&mut si, 6, 1);

    let mut sl = Vec::new();
    pb_ref(&mut sl, 7, 201);
    pb_ref(&mut sl, 42, 201);

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(201, 2011, &si));
    s.extend_from_slice(&iwa_object(301, 2001, &storage));
    s.extend_from_slice(&iwa_object(501, 2022, &ps_base));
    s.extend_from_slice(&iwa_object(511, 2021, &cs1));
    s.extend_from_slice(&iwa_object(512, 2021, &cs2));
    s.extend_from_slice(&iwa_object(513, 2021, &cs3));
    s.extend_from_slice(&iwa_object(514, 2021, &cs4));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let ObjectContent::Text(tb) = &imported.presentation.slides[0].objects[0].content else {
        panic!("expected text object");
    };
    let runs = &tb.text.body.paragraphs[0].runs;
    assert_eq!(runs.len(), 5);

    // Run 0 ("AA"): Light 300, контур 2.5pt, тень (+4, +5, blur 6)
    assert_eq!(runs[0].style.font_weight, Some(300));
    let ol = runs[0].style.outline.as_ref().expect("outline");
    assert!(ol.on && (ol.width - 2.5).abs() < 1e-3);
    let sh0 = runs[0].style.text_shadow.as_ref().expect("text_shadow");
    assert!(sh0.on && (sh0.offset_x - 4.0).abs() < 0.05 && (sh0.offset_y - 5.0).abs() < 0.05 && (sh0.blur - 6.0).abs() < 1e-3);

    // Run 1 ("BB"): Medium 500, контур и тень сброшены в None, жёлтая подсветка включена
    assert_eq!(runs[1].style.font_weight, Some(500));
    assert!(runs[1].style.outline.is_none(), "empty pattern must clear inherited outline");
    assert!(runs[1].style.text_shadow.is_none(), "disabled shadow must clear inherited text_shadow");
    assert!(runs[1].style.highlight.is_some_and(|c| c.a == 255 && c.r > 200 && c.g > 200));

    // Run 2 ("2"): Superscript + Ligatures::None
    assert_eq!(runs[2].style.script, Some(TextScript::Superscript));
    assert_eq!(runs[2].style.ligatures, Some(Ligatures::None));

    // Run 3 ("3"): Subscript + Ligatures::All + Black 900
    assert_eq!(runs[3].style.script, Some(TextScript::Subscript));
    assert_eq!(runs[3].style.ligatures, Some(Ligatures::All));
    assert_eq!(runs[3].style.font_weight, Some(900));

    // Run 4 ("CC"): явный bold=true поверх Light 300 → 700
    assert_eq!(runs[4].style.bold, Some(true));
    assert_eq!(runs[4].style.font_weight, Some(700));
}

#[test]
fn imports_list_bullet_size_and_shift_and_collapsed_slide_groups() {
    use mk_model::ObjectContent;

    // ListStyleArchive (type=2023): уровень 0 — text_indents=1.35 em, уровень 1 — явный 0.0 em
    // (должен остаться Some(0.0), а не None, чтобы не наследовать отступ стиля).
    let mut ls = Vec::new();
    pb_varint(&mut ls, 11, 2); // kString (уровень 0)
    pb_varint(&mut ls, 11, 2); // kString (уровень 1)
    pb_f32(&mut ls, 12, 1.35);
    pb_f32(&mut ls, 12, 0.0);
    pb_str(&mut ls, 16, "●");
    pb_str(&mut ls, 16, "–");
    let mut lg = Vec::new();
    pb_f32(&mut lg, 1, 1.5);
    pb_f32(&mut lg, 2, 4.0);
    pb_varint(&mut lg, 3, 1);
    pb_bytes(&mut ls, 14, &lg);
    pb_bytes(&mut ls, 14, &lg);

    let mut cp = Vec::new();
    pb_f32(&mut cp, 3, 36.0);
    let mut ps_obj = Vec::new();
    pb_bytes(&mut ps_obj, 11, &cp);

    let mut para_tbl = Vec::new();
    let mut pe = Vec::new();
    pb_varint(&mut pe, 1, 0);
    pb_ref(&mut pe, 2, 602);
    pb_bytes(&mut para_tbl, 1, &pe);

    let mut list_tbl = Vec::new();
    let mut le = Vec::new();
    pb_varint(&mut le, 1, 0);
    pb_ref(&mut le, 2, 601);
    pb_bytes(&mut list_tbl, 1, &le);

    // Второй абзац (после "Пункт\n", 6 UTF-16 единиц) — уровень списка 1.
    let mut pdata_tbl = Vec::new();
    let mut pd0 = Vec::new();
    pb_varint(&mut pd0, 1, 0);
    pb_varint(&mut pd0, 2, 0);
    pb_bytes(&mut pdata_tbl, 1, &pd0);
    let mut pd1 = Vec::new();
    pb_varint(&mut pd1, 1, 6);
    pb_varint(&mut pd1, 2, 1);
    pb_bytes(&mut pdata_tbl, 1, &pd1);

    let mut storage = Vec::new();
    pb_str(&mut storage, 3, "Пункт\nВторой");
    pb_bytes(&mut storage, 5, &para_tbl);
    pb_bytes(&mut storage, 6, &pdata_tbl);
    pb_bytes(&mut storage, 7, &list_tbl);

    let mut sh = Vec::new();
    pb_drawable(&mut sh, 1, 100.0, 100.0, 500.0, 120.0, 0.0, 3);
    let mut si = Vec::new();
    pb_bytes(&mut si, 1, &sh);
    pb_ref(&mut si, 4, 301);
    pb_varint(&mut si, 6, 1);

    let mut sl1 = Vec::new();
    pb_ref(&mut sl1, 7, 201);
    pb_ref(&mut sl1, 42, 201);

    // 3 слайда: узел 10 (indent 0, без детей), узел 11 (indent 0), узел 12 (indent 1 — ребёнок узла 11).
    // UIStateArchive (type=3, field 19): помечены 10 и 11 → collapsed должен стать true только у 11!
    let mut ui_state = Vec::new();
    pb_ref(&mut ui_state, 19, 10);
    pb_ref(&mut ui_state, 19, 11);

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    for nid in [10u64, 11, 12] {
        pb_ref(&mut tree, 2, nid);
    }
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(11, 4, &make_slide_node(101, false, 1)));
    s.extend_from_slice(&iwa_object(12, 4, &make_slide_node(102, false, 2)));
    s.extend_from_slice(&iwa_object(100, 5, &sl1));
    s.extend_from_slice(&iwa_object(101, 5, &[]));
    s.extend_from_slice(&iwa_object(102, 5, &[]));
    s.extend_from_slice(&iwa_object(201, 2011, &si));
    s.extend_from_slice(&iwa_object(301, 2001, &storage));
    s.extend_from_slice(&iwa_object(601, 2023, &ls));
    s.extend_from_slice(&iwa_object(602, 2022, &ps_obj));

    let mut vs = Vec::new();
    vs.extend_from_slice(&iwa_object(900, 3, &ui_state));

    let z = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&s)),
        ("Index/ViewState.iwa", &pack_iwa(&vs)),
    ]);
    let (imported, _) = import_keynote(&z).unwrap();
    let slides = &imported.presentation.slides;
    assert_eq!(slides.len(), 3);
    assert!(!slides[0].collapsed, "slide without children must not stay collapsed");
    assert!(slides[1].collapsed, "parent slide in collapsed_slide_nodes must be collapsed");
    assert_eq!(slides[2].indent, 1);

    let ObjectContent::Text(tb) = &slides[0].objects[0].content else {
        panic!("expected text");
    };
    let ps = &tb.text.body.paragraphs[0].style;
    assert_eq!(ps.bullet_size, Some(1.5));
    assert_eq!(ps.bullet_shift, Some(4.0));
    assert!(
        ps.text_indent.is_some_and(|v| (v - 48.6).abs() < 0.05),
        "text_indent must be converted from em (1.35 * 36pt = 48.6pt), got {:?}",
        ps.text_indent
    );
    let ps1 = &tb.text.body.paragraphs[1].style;
    assert_eq!(
        ps1.text_indent,
        Some(0.0),
        "explicit 0.0 text_indent must be preserved as Some(0.0), not None"
    );
}

#[test]
fn imports_image_adjustments_picks_raw_data_and_falls_back_to_baked_on_enhance() {
    use mk_model::ObjectContent;

    let png_raw = make_tiny_png();
    // Второй валидный PNG (отличается байтами: добавим пустой tEXt/комментарий или 2x1, но проще —
    // отличим по display_name/file_name и байтам: в png_baked изменим цвет 1x1 пикселя? Сделаем другой валидный PNG).
    let mut png_baked = png_raw.clone();
    // Безопасно добавим вспомогательный chunk tEXt до IEND, чтобы hash/MediaId был строго другой!
    let iend_pos = png_baked.len() - 12;
    let mut chunk = Vec::new();
    chunk.extend_from_slice(&4u32.to_be_bytes());
    chunk.extend_from_slice(b"tEXt");
    chunk.extend_from_slice(b"k\x00v1");
    // CRC32 for b"tEXtk\x00v1"
    let crc = {
        let mut c = 0xffff_ffffu32;
        for &b in b"tEXtk\x00v1" {
            c ^= b as u32;
            for _ in 0..8 {
                c = if (c & 1) != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    };
    chunk.extend_from_slice(&crc.to_be_bytes());
    png_baked.splice(iend_pos..iend_pos, chunk);

    let mut meta = Vec::new();
    pb_data_info(&mut meta, 12, "raw.png", "raw-12.png");
    pb_data_info(&mut meta, 38, "baked.png", "baked-38.png");

    // Картинка 1 (id=201): живые ползунки (exposure=0.47, saturation=-0.60, contrast=0.25, temp=0.3, levels 0.05..0.95)
    let mut adj1 = Vec::new();
    pb_f32(&mut adj1, 1, 0.47);
    pb_f32(&mut adj1, 2, -0.60);
    pb_f32(&mut adj1, 3, 0.25);
    pb_f32(&mut adj1, 8, 0.30);
    pb_f32(&mut adj1, 10, 0.05);
    pb_f32(&mut adj1, 11, 0.95);
    let mut img1 = Vec::new();
    pb_drawable(&mut img1, 1, 100.0, 100.0, 400.0, 300.0, 0.0, 3);
    pb_data_ref(&mut img1, 11, 12);
    pb_bytes(&mut img1, 14, &adj1);
    pb_data_ref(&mut img1, 15, 38);

    // Картинка 2 (id=202): enhance=true → берём предзапечённый adjustedData (38), adjustments = None
    let mut adj2 = Vec::new();
    pb_f32(&mut adj2, 1, 0.4);
    pb_varint(&mut adj2, 13, 1); // enhance = true
    let mut img2 = Vec::new();
    pb_drawable(&mut img2, 1, 600.0, 100.0, 400.0, 300.0, 0.0, 3);
    pb_data_ref(&mut img2, 11, 12);
    pb_bytes(&mut img2, 14, &adj2);
    pb_data_ref(&mut img2, 15, 38);

    // Картинка 3 (id=203): невалидные/выходящие за диапазон числа (NaN, 5.0) → clamp без паники
    let mut adj3 = Vec::new();
    pb_f32(&mut adj3, 1, f32::NAN);
    pb_f32(&mut adj3, 2, 5.0);
    let mut img3 = Vec::new();
    pb_drawable(&mut img3, 1, 1100.0, 100.0, 400.0, 300.0, 0.0, 3);
    pb_data_ref(&mut img3, 11, 12);
    pb_bytes(&mut img3, 14, &adj3);

    // Картинка 4 (id=204): живые ползунки + instantAlphaPath (поле 8) → берём запечённый adjustedData (38),
    // чтобы не вернуть вырезанный «Мгновенной альфой» фон.
    let mut img4 = Vec::new();
    pb_drawable(&mut img4, 1, 100.0, 500.0, 400.0, 300.0, 0.0, 3);
    pb_bytes(&mut img4, 8, &[0x08, 0x01]);
    pb_data_ref(&mut img4, 11, 12);
    pb_bytes(&mut img4, 14, &adj1);
    pb_data_ref(&mut img4, 15, 38);

    let mut sl = Vec::new();
    for id in [201u64, 202, 203, 204] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(3, 11006, &meta));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(201, 3005, &img1));
    s.extend_from_slice(&iwa_object(202, 3005, &img2));
    s.extend_from_slice(&iwa_object(203, 3005, &img3));
    s.extend_from_slice(&iwa_object(204, 3005, &img4));

    let z = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&s)),
        ("Data/raw-12.png", &png_raw),
        ("Data/baked-38.png", &png_baked),
    ]);
    let (imported, _) = import_keynote(&z).unwrap();
    let objs = &imported.presentation.slides[0].objects;
    assert_eq!(objs.len(), 4);

    let ObjectContent::Image(im1) = &objs[0].content else { panic!("img1") };
    assert_eq!(im1.file_name.as_deref(), Some("raw.png"), "must pick raw data when adjustments are live");
    let a1 = im1.adjustments.as_ref().expect("live adjustments");
    assert!((a1.exposure - 0.47).abs() < 1e-3);
    assert!((a1.saturation - (-0.60)).abs() < 1e-3);
    assert!((a1.contrast - 0.25).abs() < 1e-3);
    assert!((a1.temperature - 0.30).abs() < 1e-3);
    assert!((a1.black_level - 0.05).abs() < 1e-3);
    assert!((a1.white_level - 0.95).abs() < 1e-3);

    let ObjectContent::Image(im2) = &objs[1].content else { panic!("img2") };
    assert_eq!(im2.file_name.as_deref(), Some("baked.png"), "must fall back to baked adjustedData on enhance");
    assert!(im2.adjustments.is_none());

    let ObjectContent::Image(im3) = &objs[2].content else { panic!("img3") };
    let a3 = im3.adjustments.as_ref().expect("clamped adjustments");
    assert_eq!(a3.exposure, 0.0);
    assert_eq!(a3.saturation, 1.0);

    let ObjectContent::Image(im4) = &objs[3].content else { panic!("img4") };
    assert_eq!(im4.file_name.as_deref(), Some("baked.png"), "instantAlphaPath must keep baked adjustedData");
    assert!(im4.adjustments.is_none());
}

/// Переход с флагом «Отскок» (поле 12 атрибутов перехода, замер K97 Keynote 14).
fn pb_transition_bounce(effect: &str, direction: u32, bounce: Option<bool>) -> Vec<u8> {
    let mut anim = Vec::new();
    pb_str(&mut anim, 1, "Transition");
    pb_str(&mut anim, 2, effect);
    pb_f64(&mut anim, 3, 1.0);
    if direction != 0 {
        pb_varint(&mut anim, 4, direction as u64);
    }
    pb_f64(&mut anim, 5, 0.0);
    pb_varint(&mut anim, 6, 0);
    let mut attrs = Vec::new();
    pb_bytes(&mut attrs, 8, &anim);
    if let Some(b) = bounce {
        pb_varint(&mut attrs, 12, u64::from(b));
    }
    let mut trans = Vec::new();
    pb_bytes(&mut trans, 2, &attrs);
    trans
}

#[test]
fn imports_bounce_iris_and_zoom_directions_from_key_fields() {
    use mk_model::{Direction, TransitionEffect, ZoomMotion};

    // Поля и коды — из файла Keynote 14 (K97): «Отскок» — поле 12, направление — поле 4;
    // «Диафрагма»: 41 — внутрь, без кода — наружу; «Масштаб»: без кода — вверх, 44 — вниз, 41 — внутрь, 42 — наружу.
    let cases: &[(&str, u32, Option<bool>, TransitionEffect)] = &[
        ("apple:3D-cube", 0, None, TransitionEffect::Cube { direction: Direction::Left, bounce: true }),
        ("apple:3D-cube", 0, Some(false), TransitionEffect::Cube { direction: Direction::Left, bounce: false }),
        ("com.apple.iWork.Keynote.BLTRevolvingDoor", 11, Some(false), TransitionEffect::RevolvingDoor { direction: Direction::Right, bounce: false }),
        ("apple:revolve", 0, Some(false), TransitionEffect::Flip { direction: Direction::Left, bounce: false }),
        ("apple:wipe-iris", 0, None, TransitionEffect::Iris { inward: false }),
        ("apple:wipe-iris", 41, None, TransitionEffect::Iris { inward: true }),
        ("apple:scale", 0, Some(false), TransitionEffect::Zoom { motion: ZoomMotion::Up, bounce: false }),
        ("apple:scale", 44, Some(true), TransitionEffect::Zoom { motion: ZoomMotion::Down, bounce: true }),
        ("apple:scale", 41, Some(false), TransitionEffect::Zoom { motion: ZoomMotion::In, bounce: false }),
        ("apple:scale", 42, Some(false), TransitionEffect::Zoom { motion: ZoomMotion::Out, bounce: false }),
        ("apple:scale", 0, None, TransitionEffect::Zoom { motion: ZoomMotion::Up, bounce: false }),
    ];
    let n = cases.len() as u64;
    let mut s = Vec::new();
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    let mut show = Vec::new();
    let mut tree = Vec::new();
    for nid in 10..10 + n {
        pb_ref(&mut tree, 2, nid);
    }
    pb_bytes(&mut show, 3, &tree);
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, 1920.0);
    pb_f32(&mut sz, 2, 1080.0);
    pb_bytes(&mut show, 4, &sz);
    s.extend_from_slice(&iwa_object(2, 2, &show));
    for (i, (effect, dir, bounce, _)) in cases.iter().enumerate() {
        s.extend_from_slice(&iwa_object(10 + i as u64, 4, &make_slide_node(100 + i as u64, false, 1)));
        let mut sl = Vec::new();
        pb_bytes(&mut sl, 4, &pb_transition_bounce(effect, *dir, *bounce));
        s.extend_from_slice(&iwa_object(100 + i as u64, 5, &sl));
    }
    let key = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (d, _) = import_keynote(&key).expect("import failed");
    let got: Vec<Option<TransitionEffect>> = d.presentation.slides.iter().map(|s| s.transition.as_ref().map(|t| t.effect.clone())).collect();
    let want: Vec<Option<TransitionEffect>> = cases.iter().map(|c| Some(c.3.clone())).collect();
    assert_eq!(got, want);
}

/// Переход с полем «Наклон» (поле 9 атрибутов перехода, float; замер K107 Keynote 14).
fn pb_transition_tilt(effect: &str, direction: u32, tilt: Option<f32>) -> Vec<u8> {
    let mut anim = Vec::new();
    pb_str(&mut anim, 1, "Transition");
    pb_str(&mut anim, 2, effect);
    pb_f64(&mut anim, 3, 2.0);
    if direction != 0 {
        pb_varint(&mut anim, 4, direction as u64);
    }
    pb_f64(&mut anim, 5, 0.5);
    pb_varint(&mut anim, 6, 0);
    let mut attrs = Vec::new();
    pb_bytes(&mut attrs, 8, &anim);
    if let Some(t) = tilt {
        pb_f32(&mut attrs, 9, t);
    }
    let mut trans = Vec::new();
    pb_bytes(&mut trans, 2, &attrs);
    trans
}

#[test]
fn imports_blinds_twist_doors_page_flip_with_real_keynote_codes() {
    use mk_model::{Direction, TransitionEffect};

    // Коды и поля — из файла Keynote 14 (K107): «Кручение» — BUKTwist, «Наклон» — поле 9 (float, 1–10, без поля — 3,3);
    // «Жалюзи» — BLTBlinds, «Сверху вниз» — 13; «Двери» — apple:doorway; «Перелистывание» — apple:pageflip, «Снизу вверх» — 14.
    let cases: &[(&str, u32, Option<f32>, TransitionEffect)] = &[
        ("com.apple.iWork.Keynote.BUKTwist", 0, Some(10.0), TransitionEffect::Twist { direction: Direction::Right, tilt: 10.0 }),
        ("com.apple.iWork.Keynote.BUKTwist", 0, Some(1.0), TransitionEffect::Twist { direction: Direction::Right, tilt: 1.0 }),
        ("com.apple.iWork.Keynote.BUKTwist", 12, Some(3.3), TransitionEffect::Twist { direction: Direction::Left, tilt: 3.3 }),
        ("com.apple.iWork.Keynote.BUKTwist", 0, None, TransitionEffect::Twist { direction: Direction::Right, tilt: 3.3 }),
        ("com.apple.iWork.Keynote.BLTBlinds", 13, None, TransitionEffect::Blinds { direction: Direction::Down }),
        ("com.apple.iWork.Keynote.BLTBlinds", 0, None, TransitionEffect::Blinds { direction: Direction::Left }),
        ("apple:doorway", 0, None, TransitionEffect::Doors),
        ("apple:pageflip", 14, None, TransitionEffect::PageFlip { direction: Direction::Up }),
        ("apple:pageflip", 0, None, TransitionEffect::PageFlip { direction: Direction::Left }),
    ];
    let n = cases.len() as u64;
    let mut s = Vec::new();
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    let mut show = Vec::new();
    let mut tree = Vec::new();
    for nid in 10..10 + n {
        pb_ref(&mut tree, 2, nid);
    }
    pb_bytes(&mut show, 3, &tree);
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, 1920.0);
    pb_f32(&mut sz, 2, 1080.0);
    pb_bytes(&mut show, 4, &sz);
    s.extend_from_slice(&iwa_object(2, 2, &show));
    for (i, (effect, dir, tilt, _)) in cases.iter().enumerate() {
        s.extend_from_slice(&iwa_object(10 + i as u64, 4, &make_slide_node(100 + i as u64, false, 1)));
        let mut sl = Vec::new();
        pb_bytes(&mut sl, 4, &pb_transition_tilt(effect, *dir, *tilt));
        s.extend_from_slice(&iwa_object(100 + i as u64, 5, &sl));
    }
    let key = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (d, _) = import_keynote(&key).expect("import failed");
    let got: Vec<Option<TransitionEffect>> = d.presentation.slides.iter().map(|s| s.transition.as_ref().map(|t| t.effect.clone())).collect();
    let want: Vec<Option<TransitionEffect>> = cases.iter().map(|c| Some(c.3.clone())).collect();
    assert_eq!(got, want);
}

/// Переходы слайдов 1…n из пар (код эффекта, поле 4 «направление») — как в файле Keynote 14.
fn imported_transitions(cases: &[(&str, u32)]) -> Vec<Option<mk_model::TransitionEffect>> {
    let (d, _) = import_transition_cases(cases);
    d.presentation.slides.iter().map(|s| s.transition.as_ref().map(|t| t.effect.clone())).collect()
}

fn import_transition_cases(cases: &[(&str, u32)]) -> (mk_model::Document, mk_interop::ImportReport) {
    let n = cases.len() as u64;
    let mut s = Vec::new();
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    let mut show = Vec::new();
    let mut tree = Vec::new();
    for nid in 10..10 + n {
        pb_ref(&mut tree, 2, nid);
    }
    pb_bytes(&mut show, 3, &tree);
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, 1920.0);
    pb_f32(&mut sz, 2, 1080.0);
    pb_bytes(&mut show, 4, &sz);
    s.extend_from_slice(&iwa_object(2, 2, &show));
    for (i, (effect, dir)) in cases.iter().enumerate() {
        s.extend_from_slice(&iwa_object(10 + i as u64, 4, &make_slide_node(100 + i as u64, false, 1)));
        let mut sl = Vec::new();
        pb_bytes(&mut sl, 4, &pb_transition_tilt(effect, *dir, None));
        s.extend_from_slice(&iwa_object(100 + i as u64, 5, &sl));
    }
    let key = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    import_keynote(&key).expect("import failed")
}

#[test]
fn swoosh_with_unknown_direction_code_imports_from_left_with_a_warning() {
    use mk_model::{SwooshFrom, TransitionEffect};
    let (d, report) = import_transition_cases(&[("com.apple.iWork.Keynote.BLTSwoosh", 0), ("com.apple.iWork.Keynote.BLTSwoosh", 77)]);
    for s in &d.presentation.slides {
        assert_eq!(s.transition.as_ref().map(|t| t.effect.clone()), Some(TransitionEffect::Swoosh { direction: SwooshFrom::Left }));
    }
    let lines: Vec<_> = report.skipped.iter().filter(|l| l.contains("Со свистом")).collect();
    assert_eq!(lines.len(), 1, "{:?}", report.skipped);
    assert!(lines[0].starts_with("Слайд 2:"), "{}", lines[0]);
}

#[test]
fn imports_revolving_door_flop_reflection_swoosh_with_real_keynote_codes() {
    use mk_model::{Direction, SwooshFrom, TransitionEffect};

    // Коды и поле 4 — из файла Keynote 14 (K109): без поля — направление Keynote по умолчанию.
    let cases: &[(&str, u32, TransitionEffect)] = &[
        ("com.apple.iWork.Keynote.BLTRevolvingDoor", 0, TransitionEffect::RevolvingDoor { direction: Direction::Left, bounce: true }),
        ("com.apple.iWork.Keynote.BLTRevolvingDoor", 11, TransitionEffect::RevolvingDoor { direction: Direction::Right, bounce: true }),
        ("com.apple.iWork.Keynote.BUKFlop", 0, TransitionEffect::Flop { direction: Direction::Down }),
        ("com.apple.iWork.Keynote.BUKFlop", 11, TransitionEffect::Flop { direction: Direction::Right }),
        ("com.apple.iWork.Keynote.BUKFlop", 12, TransitionEffect::Flop { direction: Direction::Left }),
        ("com.apple.iWork.Keynote.BUKFlop", 14, TransitionEffect::Flop { direction: Direction::Up }),
        ("com.apple.iWork.Keynote.BLTReflection", 0, TransitionEffect::Reflection { direction: Direction::Left }),
        ("com.apple.iWork.Keynote.BLTReflection", 12, TransitionEffect::Reflection { direction: Direction::Right }),
        ("com.apple.iWork.Keynote.BLTSwoosh", 0, TransitionEffect::Swoosh { direction: SwooshFrom::Left }),
        // K109C: «По центру» — 114, «Справа» — 12.
        ("com.apple.iWork.Keynote.BLTSwoosh", 114, TransitionEffect::Swoosh { direction: SwooshFrom::Center }),
        ("com.apple.iWork.Keynote.BLTSwoosh", 12, TransitionEffect::Swoosh { direction: SwooshFrom::Right }),
    ];
    let pairs: Vec<(&str, u32)> = cases.iter().map(|c| (c.0, c.1)).collect();
    let want: Vec<Option<TransitionEffect>> = cases.iter().map(|c| Some(c.2.clone())).collect();
    assert_eq!(imported_transitions(&pairs), want);
}

#[test]
fn imports_mosaic_and_color_planes_with_real_keynote_codes() {
    use mk_model::{Direction, TransitionEffect};

    // Коды плагинов сняты с живых .key-файлов Keynote 14.5 (`BLTMosaicFlip`, `KLNColorPlanes`).
    let cases: &[(&str, u32, TransitionEffect)] = &[
        ("com.apple.iWork.Keynote.BLTMosaicFlip", 0, TransitionEffect::Mosaic { direction: Direction::Left }),
        ("com.apple.iWork.Keynote.BLTMosaicFlip", 11, TransitionEffect::Mosaic { direction: Direction::Right }),
        ("com.apple.iWork.Keynote.BLTMosaicFlip", 12, TransitionEffect::Mosaic { direction: Direction::Left }),
        ("com.apple.iWork.Keynote.BLTMosaicFlip", 13, TransitionEffect::Mosaic { direction: Direction::Down }),
        ("com.apple.iWork.Keynote.BLTMosaicFlip", 14, TransitionEffect::Mosaic { direction: Direction::Up }),
        ("com.apple.iWork.Keynote.KLNColorPlanes", 0, TransitionEffect::ColorPlanes { direction: Direction::Right }),
        ("com.apple.iWork.Keynote.KLNColorPlanes", 11, TransitionEffect::ColorPlanes { direction: Direction::Right }),
        ("com.apple.iWork.Keynote.KLNColorPlanes", 12, TransitionEffect::ColorPlanes { direction: Direction::Left }),
        ("com.apple.iWork.Keynote.KLNColorPlanes", 13, TransitionEffect::ColorPlanes { direction: Direction::Down }),
        ("com.apple.iWork.Keynote.KLNColorPlanes", 14, TransitionEffect::ColorPlanes { direction: Direction::Up }),
    ];
    let pairs: Vec<(&str, u32)> = cases.iter().map(|c| (c.0, c.1)).collect();
    let want: Vec<Option<TransitionEffect>> = cases.iter().map(|c| Some(c.2.clone())).collect();
    assert_eq!(imported_transitions(&pairs), want);
}

#[test]
fn imports_move_in_build_bounce_from_key_field() {
    use mk_model::{BuildEffect, Direction};

    // «Смещение внутрь»: «Отскок» — поле 19 атрибутов сборки (K97); без поля — включён, как в Keynote.
    let mut s = Vec::new();
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    let mut show = Vec::new();
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    pb_bytes(&mut show, 3, &tree);
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, 1920.0);
    pb_f32(&mut sz, 2, 1080.0);
    pb_bytes(&mut show, 4, &sz);
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    for (i, oid) in [300u64, 301, 302].into_iter().enumerate() {
        let mut sh = Vec::new();
        pb_drawable(&mut sh, 1, 100.0 + 300.0 * i as f32, 100.0, 200.0, 200.0, 0.0, 3);
        let mut wrap = Vec::new();
        pb_bytes(&mut wrap, 1, &sh);
        s.extend_from_slice(&iwa_object(oid, 2011, &wrap));
    }
    let build = |drawable: u64, bounce: Option<bool>| {
        let mut anim = Vec::new();
        pb_str(&mut anim, 1, "In");
        pb_str(&mut anim, 2, "apple:move in character");
        pb_f64(&mut anim, 3, 1.0);
        pb_varint(&mut anim, 4, 11);
        let mut attrs = Vec::new();
        pb_bytes(&mut attrs, 18, &anim);
        if let Some(b) = bounce {
            pb_varint(&mut attrs, 19, u64::from(b));
        }
        let mut b = Vec::new();
        pb_ref(&mut b, 1, drawable);
        pb_str(&mut b, 2, "All at Once");
        pb_bytes(&mut b, 4, &attrs);
        b
    };
    s.extend_from_slice(&iwa_object(500, 8, &build(300, Some(true))));
    s.extend_from_slice(&iwa_object(501, 8, &build(301, Some(false))));
    s.extend_from_slice(&iwa_object(502, 8, &build(302, None)));
    let mut sl = Vec::new();
    for oid in [300, 301, 302] {
        pb_ref(&mut sl, 7, oid);
        pb_ref(&mut sl, 42, oid);
    }
    for bid in 500..=502 {
        pb_ref(&mut sl, 2, bid);
    }
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    let key = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (d, _) = import_keynote(&key).expect("import failed");
    let effects: Vec<BuildEffect> = d.presentation.slides[0].builds.iter().map(|b| b.effect.clone()).collect();
    assert_eq!(
        effects,
        vec![
            BuildEffect::MoveIn { direction: Direction::Right, bounce: true },
            BuildEffect::MoveIn { direction: Direction::Right, bounce: false },
            BuildEffect::MoveIn { direction: Direction::Right, bounce: true },
        ]
    );
}


#[test]
fn import_web_video_keynote14_and_legacy() {
    use mk_model::{ObjectContent, WebVideoProvider};
    let png = make_tiny_png();
    let mut meta = Vec::new();
    pb_data_info(&mut meta, 35, "poster.png", "poster-35.png");
    pb_data_info(&mut meta, 36, "tpl_poster.png", "tpl_poster-36.png");

    // Веб-видео в макете темы (не должно копировать постер и не должно попадать на слайд).
    let mut tpl_wv_ext = Vec::new();
    pb_str(&mut tpl_wv_ext, 1, "https://youtu.be/dQw4w9WgXcQ");
    pb_data_ref(&mut tpl_wv_ext, 2, 36);
    let mut tpl_img = Vec::new();
    pb_drawable(&mut tpl_img, 1, 0.0, 0.0, 640.0, 360.0, 0.0, 3);
    pb_data_ref(&mut tpl_img, 11, 36);
    pb_bytes(&mut tpl_img, 300, &tpl_wv_ext);
    let mut tpl = Vec::new();
    pb_ref(&mut tpl, 7, 501);
    pb_ref(&mut tpl, 42, 501);
    pb_str(&mut tpl, 18, "Пустой");
    let mut theme = Vec::new();
    pb_ref(&mut theme, 2, 500);

    // Объект 201: Keynote 14+ YouTube (TSD.ImageArchive f300) + сборка apple:web-video-start OnClick.
    let mut yt_meta = Vec::new();
    pb_str(&mut yt_meta, 1, "Rick Astley - Never Gonna Give You Up");
    pb_str(&mut yt_meta, 3, "https://youtube.com/watch?v=dQw4w9WgXcQ");
    pb_str(&mut yt_meta, 4, "Rick Astley");
    let mut yt_ext = Vec::new();
    pb_str(&mut yt_ext, 1, "https://www.youtube.com/watch?v=dQw4w9WgXcQ");
    pb_data_ref(&mut yt_ext, 2, 35);
    pb_bytes(&mut yt_ext, 3, &yt_meta);
    let mut img_yt = Vec::new();
    pb_drawable(&mut img_yt, 1, 620.0, 180.0, 1280.0, 720.0, 0.0, 3);
    pb_data_ref(&mut img_yt, 11, 35);
    pb_bytes(&mut img_yt, 300, &yt_ext);

    // Объект 202: Keynote 14+ Vimeo (TSD.ImageArchive f300) + автозапуск apple:web-video-start.
    let mut vm_ext = Vec::new();
    pb_str(&mut vm_ext, 1, "https://vimeo.com/123456789/abcdef12");
    let mut img_vm = Vec::new();
    pb_drawable(&mut img_vm, 1, 100.0, 100.0, 640.0, 360.0, 0.0, 3);
    pb_bytes(&mut img_vm, 300, &vm_ext);

    // Объект 203: Старый TSD.MovieArchive (3007) с YouTube-ссылкой в поле 17 и постером в поле 15.
    let mut legacy_wv = Vec::new();
    pb_drawable(&mut legacy_wv, 1, 100.0, 520.0, 480.0, 270.0, 0.0, 3);
    pb_data_ref(&mut legacy_wv, 15, 35);
    pb_str(&mut legacy_wv, 17, "https://youtu.be/dQw4w9WgXcQ?t=42");

    // Объект 204: Неподдерживаемая ссылка в TSD.ImageArchive f300 → пропуск с отчётом.
    let mut bad_ext = Vec::new();
    pb_str(&mut bad_ext, 1, "https://evil.example/video.mp4");
    let mut img_bad = Vec::new();
    pb_drawable(&mut img_bad, 1, 100.0, 820.0, 320.0, 180.0, 0.0, 3);
    pb_bytes(&mut img_bad, 300, &bad_ext);

    // Сборки apple:web-video-start: для 201 по клику, для 202 автоматически после перехода.
    let make_wv_build = |drawable_id: u64| {
        let mut anim = Vec::new();
        pb_str(&mut anim, 1, "In");
        pb_str(&mut anim, 2, "apple:web-video-start");
        let mut attrs = Vec::new();
        pb_bytes(&mut attrs, 18, &anim);
        let mut b = Vec::new();
        pb_ref(&mut b, 1, drawable_id);
        pb_bytes(&mut b, 4, &attrs);
        b
    };
    let build_yt = make_wv_build(201);
    let build_vm = make_wv_build(202);
    let mut chunk_yt = Vec::new();
    pb_ref(&mut chunk_yt, 1, 701);
    pb_varint(&mut chunk_yt, 5, 0); // automatic = false (OnClick)
    let mut chunk_vm = Vec::new();
    pb_ref(&mut chunk_vm, 1, 702);
    pb_varint(&mut chunk_vm, 5, 1); // automatic = true (AfterPrevious)
    pb_varint(&mut chunk_vm, 6, 1);

    let mut sl = Vec::new();
    for id in [201u64, 202, 203, 204] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    pb_ref(&mut sl, 2, 701);
    pb_ref(&mut sl, 2, 702);
    pb_ref(&mut sl, 43, 711);
    pb_ref(&mut sl, 43, 712);

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_ref(&mut show, 2, 400);
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(3, 11006, &meta));
    s.extend_from_slice(&iwa_object(400, 10, &theme));
    s.extend_from_slice(&iwa_object(500, 6, &tpl));
    s.extend_from_slice(&iwa_object(501, 3005, &tpl_img));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(201, 3005, &img_yt));
    s.extend_from_slice(&iwa_object(202, 3005, &img_vm));
    s.extend_from_slice(&iwa_object(203, 3007, &legacy_wv));
    s.extend_from_slice(&iwa_object(204, 3005, &img_bad));
    s.extend_from_slice(&iwa_object(701, 8, &build_yt));
    s.extend_from_slice(&iwa_object(702, 8, &build_vm));
    s.extend_from_slice(&iwa_object(711, 9, &chunk_yt));
    s.extend_from_slice(&iwa_object(712, 9, &chunk_vm));

    let z = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&s)),
        ("Data/poster-35.png", &png),
        ("Data/tpl_poster-36.png", &png),
    ]);

    let (imported, report) = import_keynote(&z).unwrap();
    let slide = &imported.presentation.slides[0];
    assert_eq!(slide.objects.len(), 3, "only valid YouTube/Vimeo web videos imported");
    assert!(slide.builds.is_empty(), "apple:web-video-start must not create bogus Dissolve builds");
    assert_eq!(imported.media.len(), 1, "only slide poster imported, template poster skipped");

    let ObjectContent::WebVideo(yt) = &slide.objects[0].content else { panic!("yt") };
    assert_eq!(yt.provider, WebVideoProvider::YouTube);
    assert_eq!(yt.video_id, "dQw4w9WgXcQ");
    assert_eq!(yt.title.as_deref(), Some("Rick Astley - Never Gonna Give You Up"));
    assert_eq!(yt.author.as_deref(), Some("Rick Astley"));
    assert!(yt.poster.is_some());
    assert!(yt.load_on_click, "OnClick web-video-start keeps load_on_click=true");

    let ObjectContent::WebVideo(vm) = &slide.objects[1].content else { panic!("vm") };
    assert_eq!(vm.provider, WebVideoProvider::Vimeo);
    assert_eq!(vm.video_id, "123456789");
    assert_eq!(vm.hash.as_deref(), Some("abcdef12"));
    assert!(!vm.load_on_click, "automatic web-video-start sets load_on_click=false");

    let ObjectContent::WebVideo(leg) = &slide.objects[2].content else { panic!("legacy") };
    assert_eq!(leg.provider, WebVideoProvider::YouTube);
    assert_eq!(leg.video_id, "dQw4w9WgXcQ");
    assert_eq!(leg.start_sec, Some(42));
    assert!(leg.poster.is_some());

    let joined = report.skipped.join("; ");
    assert!(joined.contains("веб-видео"), "bad url must be reported: {joined}");
    assert!(!joined.contains("web-video-start"), "web-video-start must not be reported as skipped: {joined}");
}

#[test]
fn import_callouts_double_arrow_and_right_triangle() {
    use mk_model::{ObjectContent, ShapeGeometry};
    let pb_pt = |out: &mut Vec<u8>, field: u32, x: f32, y: f32| {
        let mut p = Vec::new();
        pb_f32(&mut p, 1, x);
        pb_f32(&mut p, 2, y);
        pb_bytes(out, field, &p);
    };

    // 1) Облачко с цитатой: CalloutPathSourceArchive (f6) с tailAtCenter=true (f5=1).
    let mut co_quote = Vec::new();
    pb_pt(&mut co_quote, 1, 130.0, 64.0);
    pb_pt(&mut co_quote, 2, 0.8, 76.8);
    pb_f32(&mut co_quote, 3, 8.0);
    pb_f32(&mut co_quote, 4, 33.0);
    pb_varint(&mut co_quote, 5, 1);
    let mut ps_quote = Vec::new();
    pb_bytes(&mut ps_quote, 6, &co_quote);
    let mut sh_quote = Vec::new();
    pb_drawable(&mut sh_quote, 1, 100.0, 100.0, 130.0, 64.0, 0.0, 3);
    pb_bytes(&mut sh_quote, 3, &ps_quote);

    // 2) Прямоугольный комментарий: CalloutPathSourceArchive (f6) с tailAtCenter=false (f5=0).
    let mut co_rect = Vec::new();
    pb_pt(&mut co_rect, 1, 100.0, 100.0);
    pb_pt(&mut co_rect, 2, -20.0, 50.0);
    pb_f32(&mut co_rect, 3, 10.0);
    pb_f32(&mut co_rect, 4, 5.0);
    pb_varint(&mut co_rect, 5, 0);
    let mut ps_rect = Vec::new();
    pb_bytes(&mut ps_rect, 6, &co_rect);
    let mut sh_rect = Vec::new();
    pb_drawable(&mut sh_rect, 1, 300.0, 100.0, 100.0, 100.0, 0.0, 3);
    pb_bytes(&mut sh_rect, 3, &ps_rect);

    // 3) Двойная стрелка: PointPathSourceArchive (f3) с ptype=10.
    let mut pt_dbl = Vec::new();
    pb_varint(&mut pt_dbl, 1, 10);
    let mut ps_dbl = Vec::new();
    pb_bytes(&mut ps_dbl, 3, &pt_dbl);
    let mut sh_dbl = Vec::new();
    pb_drawable(&mut sh_dbl, 1, 500.0, 100.0, 110.0, 100.0, 0.0, 3);
    pb_bytes(&mut sh_dbl, 3, &ps_dbl);

    // 4) Прямоугольный треугольник: BezierPathSourceArchive (0,0)-(0,100)-(100,100)-Close.
    let make_el = |ty: u32, pts: &[(f32, f32)]| {
        let mut el = Vec::new();
        pb_varint(&mut el, 1, ty as u64);
        for &(x, y) in pts {
            pb_pt(&mut el, 2, x, y);
        }
        el
    };
    let mut rt_path = Vec::new();
    pb_bytes(&mut rt_path, 1, &make_el(1, &[(0.0, 0.0)]));
    pb_bytes(&mut rt_path, 1, &make_el(2, &[(0.0, 100.0)]));
    pb_bytes(&mut rt_path, 1, &make_el(2, &[(100.0, 100.0)]));
    pb_bytes(&mut rt_path, 1, &make_el(5, &[]));
    let mut rt_bz = Vec::new();
    pb_pt(&mut rt_bz, 2, 100.0, 100.0);
    pb_bytes(&mut rt_bz, 3, &rt_path);
    let mut ps_rt = Vec::new();
    pb_bytes(&mut ps_rt, 5, &rt_bz);
    let mut sh_rt = Vec::new();
    pb_drawable(&mut sh_rt, 1, 700.0, 100.0, 100.0, 100.0, 0.0, 3);
    pb_bytes(&mut sh_rt, 3, &ps_rt);

    let mut sl = Vec::new();
    for id in [201u64, 202, 203, 204] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(201, 3004, &sh_quote));
    s.extend_from_slice(&iwa_object(202, 3004, &sh_rect));
    s.extend_from_slice(&iwa_object(203, 3004, &sh_dbl));
    s.extend_from_slice(&iwa_object(204, 3004, &sh_rt));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let objs = &imported.presentation.slides[0].objects;
    assert_eq!(objs.len(), 4);

    let ObjectContent::Shape(q) = &objs[0].content else { panic!("quote") };
    assert_eq!(q.geometry, ShapeGeometry::QuoteBubble);

    let ObjectContent::Shape(c) = &objs[1].content else { panic!("callout") };
    assert_eq!(c.geometry, ShapeGeometry::Callout);

    let ObjectContent::Shape(d) = &objs[2].content else { panic!("double arrow") };
    assert_eq!(d.geometry, ShapeGeometry::DoubleArrow);

    let ObjectContent::Shape(rt) = &objs[3].content else { panic!("right triangle") };
    assert_eq!(rt.geometry, ShapeGeometry::RightTriangle);
}

#[test]
fn import_connection_lines_elbow_curved_and_offsets() {
    use mk_model::{ObjectContent, ShapeGeometry};
    let pb_pt = |out: &mut Vec<u8>, field: u32, x: f32, y: f32| {
        let mut p = Vec::new();
        pb_f32(&mut p, 1, x);
        pb_f32(&mut p, 2, y);
        pb_bytes(out, field, &p);
    };
    let make_el = |ty: u32, pts: &[(f32, f32)]| {
        let mut el = Vec::new();
        pb_varint(&mut el, 1, ty as u64);
        for &(x, y) in pts {
            pb_pt(&mut el, 2, x, y);
        }
        el
    };
    let make_conn_line = |x: f32,
                          y: f32,
                          w: f32,
                          h: f32,
                          conn_type: u32,
                          out_from: f32,
                          out_to: f32,
                          els: Vec<Vec<u8>>,
                          from_ref: Option<u64>,
                          to_ref: Option<u64>| {
        let mut path = Vec::new();
        for el in els {
            pb_bytes(&mut path, 1, &el);
        }
        let mut bz = Vec::new();
        pb_pt(&mut bz, 2, w, h);
        pb_bytes(&mut bz, 3, &path);
        let mut clps = Vec::new();
        pb_bytes(&mut clps, 1, &bz);
        pb_varint(&mut clps, 2, conn_type as u64);
        pb_f32(&mut clps, 3, out_from);
        pb_f32(&mut clps, 4, out_to);
        let mut ps = Vec::new();
        pb_bytes(&mut ps, 7, &clps);
        let mut sh = Vec::new();
        pb_drawable(&mut sh, 1, x, y, w, h, 0.0, 3);
        pb_bytes(&mut sh, 3, &ps);
        let mut conn = Vec::new();
        pb_bytes(&mut conn, 1, &sh);
        if let Some(a) = from_ref {
            pb_ref(&mut conn, 2, a);
        }
        if let Some(b) = to_ref {
            pb_ref(&mut conn, 3, b);
        }
        conn
    };

    // Два блока A (301) и B (302).
    let mut box_a = Vec::new();
    pb_drawable(&mut box_a, 1, 100.0, 100.0, 200.0, 100.0, 0.0, 3);
    let mut box_b = Vec::new();
    pb_drawable(&mut box_b, 1, 600.0, 300.0, 200.0, 100.0, 0.0, 3);

    // 303: свободная угловая L-линия (как в Keynote 14.5) со сдвигами 6 и 12.
    let conn_free_elbow = make_conn_line(
        910.0,
        490.0,
        100.0,
        100.0,
        1,
        6.0,
        12.0,
        vec![
            make_el(1, &[(0.0, 0.0)]),
            make_el(2, &[(0.0, 100.0)]),
            make_el(2, &[(100.0, 100.0)]),
        ],
        None,
        None,
    );

    // 304: привязанная угловая Z-линия A→B со сдвигами 8 и 10, колено на 40 %.
    let conn_z_elbow = make_conn_line(
        200.0,
        200.0,
        500.0,
        100.0,
        1,
        8.0,
        10.0,
        vec![
            make_el(1, &[(0.0, 0.0)]),
            make_el(2, &[(0.0, 40.0)]),
            make_el(2, &[(500.0, 40.0)]),
            make_el(2, &[(500.0, 100.0)]),
        ],
        Some(301),
        Some(302),
    );

    // 305: привязанная кривая соединительная линия A→B (кубическая запись квадратичной дуги, bend=+50).
    let conn_curved = make_conn_line(
        300.0,
        150.0,
        300.0,
        100.0,
        0,
        4.0,
        5.0,
        vec![
            make_el(1, &[(0.0, 50.0)]),
            make_el(4, &[(100.0, -16.6667), (200.0, -16.6667), (300.0, 50.0)]),
        ],
        Some(301),
        Some(302),
    );

    // 306: свободная прямая соединительная линия со сдвигом 7.
    let conn_free_straight = make_conn_line(
        100.0,
        600.0,
        200.0,
        100.0,
        0,
        7.0,
        0.0,
        vec![make_el(1, &[(0.0, 0.0)]), make_el(2, &[(200.0, 0.0)])],
        None,
        None,
    );

    let mut sl = Vec::new();
    for id in [301u64, 302, 303, 304, 305, 306] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(301, 3004, &box_a));
    s.extend_from_slice(&iwa_object(302, 3004, &box_b));
    s.extend_from_slice(&iwa_object(303, 3009, &conn_free_elbow));
    s.extend_from_slice(&iwa_object(304, 3009, &conn_z_elbow));
    s.extend_from_slice(&iwa_object(305, 3009, &conn_curved));
    s.extend_from_slice(&iwa_object(306, 3009, &conn_free_straight));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let objs = &imported.presentation.slides[0].objects;
    assert_eq!(objs.len(), 6);

    let id_a = objs[0].id.clone();
    let id_b = objs[1].id.clone();

    // 303: свободная угловая L-линия.
    let ObjectContent::Shape(s_free) = &objs[2].content else { panic!("free elbow") };
    assert!(s_free.connection.is_none());
    assert!((objs[2].frame.width - 100.0).abs() < 1e-3 && (objs[2].frame.height - 100.0).abs() < 1e-3);
    let ShapeGeometry::Line { elbow: Some(e_free), connector, offsets, .. } = &s_free.geometry else {
        panic!("expected elbow line, got {:?}", s_free.geometry);
    };
    assert!(*connector);
    assert_eq!(*offsets, [6.0, 12.0]);
    assert!(e_free.vertical && !e_free.start_right && !e_free.start_bottom);
    assert_eq!(e_free.route, vec![(0.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);

    // 304: привязанная угловая Z-линия.
    let ObjectContent::Shape(s_z) = &objs[3].content else { panic!("z elbow") };
    let conn_z = s_z.connection.as_ref().expect("z connection");
    assert_eq!(conn_z.start, id_a);
    assert_eq!(conn_z.end, id_b);
    assert_eq!((conn_z.start_offset, conn_z.end_offset), (8.0, 10.0));
    let ShapeGeometry::Line { elbow: Some(e_z), connector, offsets, .. } = &s_z.geometry else {
        panic!("expected z elbow, got {:?}", s_z.geometry);
    };
    assert!(*connector);
    assert_eq!(*offsets, [0.0, 0.0], "offsets moved into LineConnection");
    assert!(e_z.route.is_empty(), "clean 4-point Z-elbow has empty route");
    assert!(e_z.vertical && (e_z.middle - 0.4).abs() < 1e-3);

    // 305: привязанная кривая линия (bend ≈ +50).
    let ObjectContent::Shape(s_curv) = &objs[4].content else { panic!("curved") };
    let conn_c = s_curv.connection.as_ref().expect("curved connection");
    assert_eq!(conn_c.start, id_a);
    assert_eq!(conn_c.end, id_b);
    assert_eq!((conn_c.start_offset, conn_c.end_offset), (4.0, 5.0));
    let ShapeGeometry::Line { bend: Some(b), connector, .. } = &s_curv.geometry else {
        panic!("expected curved line, got {:?}", s_curv.geometry);
    };
    assert!(*connector);
    assert!((*b - 50.0).abs() < 0.5, "expected bend ~50, got {b}");

    // 306: свободная прямая соединительная со сдвигом.
    let ObjectContent::Shape(s_str) = &objs[5].content else { panic!("straight") };
    assert!(s_str.connection.is_none());
    let ShapeGeometry::Line { elbow: None, bend: None, connector, offsets, .. } = &s_str.geometry else {
        panic!("expected straight connector, got {:?}", s_str.geometry);
    };
    assert!(*connector);
    assert_eq!(*offsets, [7.0, 0.0]);
}

#[test]
fn keynote_table_without_grid_strokes_has_no_border_or_gridlines() {
    use mk_model::ObjectContent;
    // Родительский стиль таблицы (id=500): обычные сплошные линии (pattern.type=1) и флаги видимости 1.
    let mut solid_pat = Vec::new();
    pb_varint(&mut solid_pat, 1, 1);
    let mut solid_stroke = Vec::new();
    pb_color_rgb(&mut solid_stroke, 1, 0.2, 0.2, 0.2, 1.0);
    pb_f32(&mut solid_stroke, 2, 1.0);
    pb_bytes(&mut solid_stroke, 6, &solid_pat);
    let mut parent_props = Vec::new();
    for f in [33u32, 34, 35, 36, 37, 38] {
        pb_varint(&mut parent_props, f, 1);
    }
    for f in [46u32, 58, 60, 61] {
        pb_bytes(&mut parent_props, f, &solid_stroke);
    }
    let mut parent_style = Vec::new();
    pb_bytes(&mut parent_style, 1, &[]);
    pb_bytes(&mut parent_style, 11, &parent_props);

    // Дочерний стиль таблицы (id=501): явно обнуляет линии TSDEmptyPattern (pattern.type=2), как Keynote 14.5 для «чистой» таблицы.
    let mut empty_pat = Vec::new();
    pb_varint(&mut empty_pat, 1, 2);
    let mut empty_stroke = Vec::new();
    pb_f32(&mut empty_stroke, 2, 1.0);
    pb_bytes(&mut empty_stroke, 6, &empty_pat);
    let mut child_props = Vec::new();
    for f in [46u32, 58, 60, 61] {
        pb_bytes(&mut child_props, f, &empty_stroke);
    }
    let mut style_super = Vec::new();
    pb_ref(&mut style_super, 3, 500);
    let mut child_style = Vec::new();
    pb_bytes(&mut child_style, 1, &style_super);
    pb_bytes(&mut child_style, 11, &child_props);

    // Пустой StrokeSidecar (id=520): только размерность, без слоёв f4..f7.
    let mut empty_sidecar = Vec::new();
    pb_varint(&mut empty_sidecar, 1, 2);
    pb_varint(&mut empty_sidecar, 2, 2);
    pb_varint(&mut empty_sidecar, 3, 2);

    // Непустой StrokeSidecar (id=521) + StrokeLayer (id=522) с реальной линией — Keynote 14+ таблица С сеткой.
    let mut run = Vec::new();
    pb_bytes(&mut run, 3, &solid_stroke);
    let mut layer = Vec::new();
    pb_bytes(&mut layer, 2, &run);
    let mut filled_sidecar = Vec::new();
    pb_varint(&mut filled_sidecar, 1, 2);
    pb_varint(&mut filled_sidecar, 2, 2);
    pb_varint(&mut filled_sidecar, 3, 2);
    pb_ref(&mut filled_sidecar, 6, 522);

    let make_table = |model_id: u64, sidecar_id: u64| {
        let mut model = Vec::new();
        pb_ref(&mut model, 3, 501);
        pb_varint(&mut model, 6, 2); // rows
        pb_varint(&mut model, 7, 2); // cols
        pb_varint(&mut model, 9, 1); // header_rows
        pb_ref(&mut model, 49, sidecar_id);
        let mut info = Vec::new();
        pb_drawable(&mut info, 1, 100.0, 100.0, 300.0, 120.0, 0.0, 0);
        pb_ref(&mut info, 2, model_id);
        (model, info)
    };
    let (m_plain, i_plain) = make_table(601, 520);
    let (m_grid, i_grid) = make_table(602, 521);

    let mut sl = Vec::new();
    for id in [701u64, 702] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(500, 6003, &parent_style));
    s.extend_from_slice(&iwa_object(501, 6003, &child_style));
    s.extend_from_slice(&iwa_object(520, 6305, &empty_sidecar));
    s.extend_from_slice(&iwa_object(521, 6305, &filled_sidecar));
    s.extend_from_slice(&iwa_object(522, 6306, &layer));
    s.extend_from_slice(&iwa_object(601, 6001, &m_plain));
    s.extend_from_slice(&iwa_object(602, 6001, &m_grid));
    s.extend_from_slice(&iwa_object(701, 6000, &i_plain));
    s.extend_from_slice(&iwa_object(702, 6000, &i_grid));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let objs = &imported.presentation.slides[0].objects;
    assert_eq!(objs.len(), 2);

    // Таблица без линий в стиле и с пустым sidecar: ни сетки, ни рамки.
    let ObjectContent::Table(t_plain) = &objs[0].content else { panic!("plain table") };
    assert!(t_plain.border.is_none(), "expected no border, got {:?}", t_plain.border);
    assert!(t_plain.outline.is_none(), "expected no outline, got {:?}", t_plain.outline);
    let g = t_plain.gridlines();
    assert!(!g.body_horizontal && !g.body_vertical && !g.header_rows && !g.header_columns && !g.footer_rows);

    // Таблица с тем же пустым стилем, но с линией в StrokeSidecar: сетка сохраняется.
    let ObjectContent::Table(t_grid) = &objs[1].content else { panic!("grid table") };
    assert!(t_grid.border.is_some(), "sidecar stroke must keep gridlines");
    assert!(t_grid.gridlines().body_horizontal);
}

#[test]
fn keynote_web_video_ext300_without_geometry_reports_skip() {
    let mut wv_ext = Vec::new();
    pb_str(&mut wv_ext, 1, "https://www.youtube.com/watch?v=dQw4w9WgXcQ");
    // TSD.ImageArchive без поля 1 (геометрия DrawableArchive), но с расширением 300.
    let mut img = Vec::new();
    pb_bytes(&mut img, 300, &wv_ext);

    let mut sl = Vec::new();
    pb_ref(&mut sl, 7, 301);
    pb_ref(&mut sl, 42, 301);
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(301, 3005, &img));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, report) = import_keynote(&z).unwrap();
    assert!(imported.presentation.slides[0].objects.is_empty());
    assert!(
        report.skipped.iter().any(|m| m.contains("веб-видео")),
        "expected web-video skip entry, got {:?}",
        report.skipped
    );
}

#[test]
fn keynote_drop_cap_style_sets_drop_cap_lines_per_paragraph() {
    use mk_model::ObjectContent;

    // Родительский DropCapStyle (id=400): default 3 строки (DropCapArchive без явного f2).
    let mut dc_parent_inner = Vec::new();
    pb_varint(&mut dc_parent_inner, 1, 0); // TSWPDropCapTypeText
    let mut dc_parent_props = Vec::new();
    pb_bytes(&mut dc_parent_props, 1, &dc_parent_inner);
    let mut dc_parent = Vec::new();
    pb_bytes(&mut dc_parent, 1, &[]);
    pb_bytes(&mut dc_parent, 12, &dc_parent_props);

    // Дочерний DropCapStyle (id=401): 4 строки.
    let mut dc_child_inner = Vec::new();
    pb_varint(&mut dc_child_inner, 2, 4);
    let mut dc_child_props = Vec::new();
    pb_bytes(&mut dc_child_props, 1, &dc_child_inner);
    let mut dc_child_super = Vec::new();
    pb_ref(&mut dc_child_super, 3, 400);
    let mut dc_child = Vec::new();
    pb_bytes(&mut dc_child, 1, &dc_child_super);
    pb_bytes(&mut dc_child, 12, &dc_child_props);

    // Текст из 3 абзацев: "Первый\nВторой\nТретий" (UTF-16: 0..6, 7..13, 14..20).
    let text = "Первый\nВторой\nТретий";
    let mut dc_tbl = Vec::new();
    let mut e1 = Vec::new();
    pb_varint(&mut e1, 1, 0);
    pb_ref(&mut e1, 2, 400);
    pb_bytes(&mut dc_tbl, 1, &e1);
    let mut e2 = Vec::new();
    pb_varint(&mut e2, 1, 7); // сброс буквицы без ref_id
    pb_bytes(&mut dc_tbl, 1, &e2);
    let mut e3 = Vec::new();
    pb_varint(&mut e3, 1, 14);
    pb_ref(&mut e3, 2, 401);
    pb_bytes(&mut dc_tbl, 1, &e3);

    let mut storage = Vec::new();
    pb_str(&mut storage, 3, text);
    pb_bytes(&mut storage, 28, &dc_tbl);

    let mut shape = Vec::new();
    pb_drawable(&mut shape, 1, 80.0, 80.0, 600.0, 300.0, 0.0, 0);
    let mut info = Vec::new();
    pb_bytes(&mut info, 1, &shape);
    pb_ref(&mut info, 2, 310);

    let mut sl = Vec::new();
    pb_ref(&mut sl, 7, 301);
    pb_ref(&mut sl, 42, 301);
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(301, 2011, &info));
    s.extend_from_slice(&iwa_object(310, 2001, &storage));
    s.extend_from_slice(&iwa_object(400, 2046, &dc_parent));
    s.extend_from_slice(&iwa_object(401, 2046, &dc_child));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let ObjectContent::Text(tc) = &imported.presentation.slides[0].objects[0].content else {
        panic!("expected text object");
    };
    assert_eq!(tc.text.body.paragraphs.len(), 3);
    assert_eq!(tc.text.body.paragraphs[0].style.drop_cap_lines, Some(3));
    assert_eq!(tc.text.body.paragraphs[1].style.drop_cap_lines, None);
    assert_eq!(tc.text.body.paragraphs[2].style.drop_cap_lines, Some(4));
}

#[test]
fn keynote_table_cell_formats_controls_and_conditional_highlights() {
    use mk_model::{CellFormat, HighlightCondition, ObjectContent};

    // Помощник для сборки ячейки Storage v5 с double (bit 1) и произвольным набором 32-битных ID полей.
    let make_v5_cell = |cell_type: u8, double_val: Option<f64>, ids: &[(u32, u32)]| -> Vec<u8> {
        let mut mask = 0u32;
        if double_val.is_some() {
            mask |= 1 << 1;
        }
        for &(bit, _) in ids {
            mask |= 1 << bit;
        }
        let mut b = vec![5u8, cell_type, 0, 0, 0, 0, 0, 0];
        b.extend_from_slice(&mask.to_le_bytes());
        if let Some(v) = double_val {
            b.extend_from_slice(&v.to_le_bytes());
        }
        let mut sorted = ids.to_vec();
        sorted.sort_by_key(|&(bit, _)| bit);
        for (_, val) in sorted {
            b.extend_from_slice(&val.to_le_bytes());
        }
        b
    };

    // Таблица строк (id=510): key=1 → "Готово"
    let mut str_entry = Vec::new();
    pb_varint(&mut str_entry, 1, 1);
    pb_varint(&mut str_entry, 2, 1);
    pb_str(&mut str_entry, 3, "Готово");
    let mut str_list = Vec::new();
    pb_varint(&mut str_list, 1, 1);
    pb_varint(&mut str_list, 2, 2);
    pb_bytes(&mut str_list, 3, &str_entry);

    // Таблица форматов (id=511):
    // key=1: Currency RUB, 2 decimals, thousands=true
    // key=2: Percent, 1 decimal
    // key=3: Decimal, 2 decimals, thousands=true
    let mut fmt_list = Vec::new();
    pb_varint(&mut fmt_list, 1, 4);
    pb_varint(&mut fmt_list, 2, 4);
    for (k, ftype, dec, cur, thou) in [
        (1u64, 257u64, 2u64, Some("RUB"), true),
        (2, 258, 1, None, false),
        (3, 256, 2, None, true),
    ] {
        let mut fs = Vec::new();
        pb_varint(&mut fs, 1, ftype);
        pb_varint(&mut fs, 2, dec);
        if let Some(c) = cur {
            pb_str(&mut fs, 3, c);
        }
        pb_varint(&mut fs, 5, u64::from(thou));
        let mut e = Vec::new();
        pb_varint(&mut e, 1, k);
        pb_varint(&mut e, 2, 1);
        pb_bytes(&mut e, 6, &fs);
        pb_bytes(&mut fmt_list, 3, &e);
    }

    // PopUpMenuModel (id=515): пункты "В работе", "Готово"
    let mut popup_model = Vec::new();
    for label in ["В работе", "Готово"] {
        let mut sv = Vec::new();
        pb_str(&mut sv, 1, label);
        pb_bytes(&mut sv, 2, &[]);
        let mut cv = Vec::new();
        pb_varint(&mut cv, 1, 5); // STRING_TYPE
        pb_bytes(&mut cv, 5, &sv);
        pb_bytes(&mut popup_model, 2, &cv);
    }

    // Control cell specs (id=512): key=1 StarRating (6), key=2 PopupMenu (7)
    let mut ctrl_list = Vec::new();
    pb_varint(&mut ctrl_list, 1, 12);
    pb_varint(&mut ctrl_list, 2, 3);
    {
        let mut spec = Vec::new();
        pb_varint(&mut spec, 1, 6); // RATING
        let mut e = Vec::new();
        pb_varint(&mut e, 1, 1);
        pb_varint(&mut e, 2, 1);
        pb_bytes(&mut e, 12, &spec);
        pb_bytes(&mut ctrl_list, 3, &e);
    }
    {
        let mut spec = Vec::new();
        pb_varint(&mut spec, 1, 7); // POPUP
        pb_ref(&mut spec, 6, 515);
        pb_varint(&mut spec, 7, 0); // start_blank = true
        let mut e = Vec::new();
        pb_varint(&mut e, 1, 2);
        pb_varint(&mut e, 2, 1);
        pb_bytes(&mut e, 12, &spec);
        pb_bytes(&mut ctrl_list, 3, &e);
    }

    // Условное выделение (id=530) в таблице cond_style_table (id=513):
    // Правило 1: GreaterThan 1000 → зелёная заливка (cs id=531) + жирный текст (ts id=532)
    let mut cs_fill = Vec::new();
    pb_color_rgb(&mut cs_fill, 1, 0.8, 0.96, 0.82, 1.0);
    let mut cs_props = Vec::new();
    pb_bytes(&mut cs_props, 1, &cs_fill);
    let mut cs_obj = Vec::new();
    pb_bytes(&mut cs_obj, 1, &[]);
    pb_bytes(&mut cs_obj, 11, &cs_props);

    let mut ts_cprops = Vec::new();
    pb_varint(&mut ts_cprops, 1, 1); // bold = true
    pb_color_rgb(&mut ts_cprops, 7, 0.05, 0.45, 0.12, 1.0);
    let mut ts_obj = Vec::new();
    pb_bytes(&mut ts_obj, 1, &[]);
    pb_bytes(&mut ts_obj, 11, &ts_cprops);

    let mut pred_data = Vec::new();
    pb_f64(&mut pred_data, 1, 1000.0);
    let mut pred_arg = Vec::new();
    pb_varint(&mut pred_arg, 1, 1);
    pb_bytes(&mut pred_arg, 2, &pred_data);
    let mut pred = Vec::new();
    pb_varint(&mut pred, 1, 7); // GreaterThan (TSCE AST GREATER_THAN_NODE = 7 в Keynote 14.5)
    pb_varint(&mut pred, 2, 0);
    pb_varint(&mut pred, 3, 0);
    pb_bytes(&mut pred, 5, &pred_arg); // param_value1 (param_value0 = ссылка на ячейку)
    let mut cond_rule = Vec::new();
    pb_bytes(&mut cond_rule, 1, &pred);
    pb_ref(&mut cond_rule, 2, 531);
    pb_ref(&mut cond_rule, 3, 532);
    let mut rules_wrap = Vec::new();
    pb_bytes(&mut rules_wrap, 1, &cond_rule);
    let mut cond_set = Vec::new();
    pb_varint(&mut cond_set, 1, 1);
    pb_bytes(&mut cond_set, 3, &rules_wrap);

    let mut cond_entry = Vec::new();
    pb_varint(&mut cond_entry, 1, 1);
    pb_varint(&mut cond_entry, 2, 1);
    pb_ref(&mut cond_entry, 4, 530);
    let mut cond_list = Vec::new();
    pb_varint(&mut cond_list, 1, 9);
    pb_varint(&mut cond_list, 2, 2);
    pb_bytes(&mut cond_list, 3, &cond_entry);

    // Одна строка из 5 ячеек: Currency+Highlight, Percent, Number, StarRating, PopupMenu.
    let cells_raw = [
        make_v5_cell(10, Some(12500.5), &[(7, 1), (14, 1)]),
        make_v5_cell(2, Some(0.452), &[(13, 2)]),
        make_v5_cell(2, Some(9876.54), &[(13, 3)]),
        make_v5_cell(2, Some(4.0), &[(10, 1)]),
        make_v5_cell(3, None, &[(3, 1), (10, 2)]),
    ];
    let mut buf = Vec::new();
    let mut offsets = Vec::new();
    for c in &cells_raw {
        offsets.extend_from_slice(&(buf.len() as u16).to_le_bytes());
        buf.extend_from_slice(c);
    }
    let mut row_info = Vec::new();
    pb_varint(&mut row_info, 1, 0); // tile_row_index = 0
    pb_varint(&mut row_info, 2, 5); // cell_count = 5
    pb_bytes(&mut row_info, 6, &buf);
    pb_bytes(&mut row_info, 7, &offsets);
    pb_varint(&mut row_info, 8, 0); // has_wide_offsets = false
    let mut tile = Vec::new();
    pb_varint(&mut tile, 1, 5);
    pb_varint(&mut tile, 2, 1);
    pb_bytes(&mut tile, 5, &row_info);
    pb_varint(&mut tile, 7, 1); // last_saved_in_BNC
    let mut tile_entry = Vec::new();
    pb_varint(&mut tile_entry, 1, 0);
    pb_ref(&mut tile_entry, 2, 540);
    let mut tiles = Vec::new();
    pb_bytes(&mut tiles, 1, &tile_entry);
    pb_varint(&mut tiles, 2, 256);

    let mut ds = Vec::new();
    pb_bytes(&mut ds, 3, &tiles);
    pb_ref(&mut ds, 4, 510);
    pb_ref(&mut ds, 18, 513);
    pb_ref(&mut ds, 21, 512);
    pb_ref(&mut ds, 22, 511);

    let mut model = Vec::new();
    pb_bytes(&mut model, 4, &ds);
    pb_varint(&mut model, 6, 1); // rows
    pb_varint(&mut model, 7, 5); // cols
    let mut info = Vec::new();
    pb_drawable(&mut info, 1, 80.0, 80.0, 600.0, 60.0, 0.0, 0);
    pb_ref(&mut info, 2, 601);

    let mut sl = Vec::new();
    pb_ref(&mut sl, 7, 701);
    pb_ref(&mut sl, 42, 701);
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(510, 6005, &str_list));
    s.extend_from_slice(&iwa_object(511, 6005, &fmt_list));
    s.extend_from_slice(&iwa_object(512, 6005, &ctrl_list));
    s.extend_from_slice(&iwa_object(513, 6005, &cond_list));
    s.extend_from_slice(&iwa_object(515, 6235, &popup_model));
    s.extend_from_slice(&iwa_object(530, 6201, &cond_set));
    s.extend_from_slice(&iwa_object(531, 6004, &cs_obj));
    s.extend_from_slice(&iwa_object(532, 2021, &ts_obj));
    s.extend_from_slice(&iwa_object(540, 6002, &tile));
    s.extend_from_slice(&iwa_object(601, 6001, &model));
    s.extend_from_slice(&iwa_object(701, 6000, &info));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let ObjectContent::Table(t) = &imported.presentation.slides[0].objects[0].content else {
        panic!("expected table");
    };
    let row = &t.rows[0].cells;
    assert_eq!(
        row[0].format,
        Some(CellFormat::Currency { symbol: "₽".into(), decimals: 2, thousands: true })
    );
    assert_eq!(row[0].highlights.len(), 1);
    assert_eq!(row[0].highlights[0].condition, HighlightCondition::GreaterThan { value: 1000.0 });
    assert!(row[0].highlights[0].bold && row[0].highlights[0].fill.is_some());
    assert_eq!(row[1].format, Some(CellFormat::Percent { decimals: Some(1) }));
    assert_eq!(row[2].format, Some(CellFormat::Number { decimals: Some(2), thousands: true }));
    assert_eq!(row[3].format, Some(CellFormat::StarRating));
    assert_eq!(
        row[4].format,
        Some(CellFormat::PopupMenu {
            items: vec!["В работе".into(), "Готово".into()],
            start_blank: true,
        })
    );
}

#[test]
fn keynote_chart_series_symbols_trend_error_bars_and_pie_leaders() {
    use mk_model::{
        ConnectLine, DataSymbol, ErrorAmount, ErrorBars, LeaderKind, NumberFormat, ObjectContent,
        TrendLine,
    };

    // Простая 2x2 сетка данных для линейной диаграммы.
    let mut row_val1 = Vec::new();
    pb_f64(&mut row_val1, 1, 10.0);
    let mut row_val2 = Vec::new();
    pb_f64(&mut row_val2, 1, 25.0);
    let mut grid_row = Vec::new();
    pb_bytes(&mut grid_row, 1, &row_val1);
    pb_bytes(&mut grid_row, 1, &row_val2);
    let mut grid = Vec::new();
    pb_str(&mut grid, 1, "Серия 1");
    pb_str(&mut grid, 2, "Янв");
    pb_str(&mut grid, 2, "Фев");
    pb_bytes(&mut grid, 3, &grid_row);

    // Стиль серии (id=410): symbol_size (f71) = 12.0, linestroke (f48) = 1.5 pt, trendlinestroke (f86) = black 1.75 pt.
    let mut line_stroke = Vec::new();
    pb_color_rgb(&mut line_stroke, 1, 0.0, 0.54, 0.93, 1.0);
    pb_f32(&mut line_stroke, 2, 1.5);
    let mut trend_stroke = Vec::new();
    pb_color_rgb(&mut trend_stroke, 1, 0.0, 0.0, 0.0, 1.0);
    pb_f32(&mut trend_stroke, 2, 1.75);
    let mut ss_ext = Vec::new();
    pb_bytes(&mut ss_ext, 48, &line_stroke);
    pb_f32(&mut ss_ext, 71, 12.0);
    pb_bytes(&mut ss_ext, 86, &trend_stroke);
    let mut ss_obj = Vec::new();
    pb_bytes(&mut ss_obj, 1, &[]);
    pb_bytes(&mut ss_obj, 10000, &ss_ext);

    // Non-style серии (id=411): символ Diamond (5), кривая линия (2), тренд Polynomial (3, order=3, eq+r2+label),
    // погрешности Both (f10=1), Percent (f14=1), 15% (0.15), формат значений Percent (258).
    let mut num_fmt = Vec::new();
    pb_varint(&mut num_fmt, 1, 258);
    pb_varint(&mut num_fmt, 2, 1);
    let mut sns_ext = Vec::new();
    pb_varint(&mut sns_ext, 33, 1); // line show symbol
    pb_varint(&mut sns_ext, 48, 5); // Diamond
    pb_varint(&mut sns_ext, 18, 2); // Curved (1 = Straight, 2 = Curved in Keynote 14.5)
    pb_varint(&mut sns_ext, 37, 1); // show trendline
    pb_varint(&mut sns_ext, 62, 3); // Polynomial (1 = Linear, 2 = Log, 3 = Polynomial)
    pb_varint(&mut sns_ext, 55, 3); // order 3
    pb_varint(&mut sns_ext, 59, 1); // show equation
    pb_varint(&mut sns_ext, 61, 1); // show r2
    pb_varint(&mut sns_ext, 60, 1); // show label
    pb_str(&mut sns_ext, 54, "Тренд");
    pb_varint(&mut sns_ext, 27, 1); // show error bar
    pb_varint(&mut sns_ext, 10, 1); // defaulterrorbarsetting: 1 = Both
    pb_varint(&mut sns_ext, 14, 1); // defaulterrorbartype: 1 = Percent
    pb_f32(&mut sns_ext, 8, 0.15); // 15%
    pb_bytes(&mut sns_ext, 98, &num_fmt);
    let mut sns_obj = Vec::new();
    pb_bytes(&mut sns_obj, 1, &[]);
    pb_bytes(&mut sns_obj, 10000, &sns_ext);

    let make_sparse = |idx: u64, oid: u64| {
        let mut e = Vec::new();
        pb_varint(&mut e, 1, idx);
        pb_ref(&mut e, 2, oid);
        let mut arr = Vec::new();
        pb_bytes(&mut arr, 2, &e);
        arr
    };

    let mut unity_line = Vec::new();
    pb_varint(&mut unity_line, 1, 3); // lineChartType2D
    pb_varint(&mut unity_line, 5, 1); // by_row
    pb_bytes(&mut unity_line, 7, &grid);
    pb_bytes(&mut unity_line, 18, &make_sparse(0, 410));
    pb_bytes(&mut unity_line, 19, &make_sparse(0, 411));
    let mut chart_line = Vec::new();
    pb_drawable(&mut chart_line, 1, 50.0, 50.0, 700.0, 400.0, 0.0, 0);
    pb_bytes(&mut chart_line, 10000, &unity_line);

    // Круговая диаграмма с косыми линиями выноски, расстоянием 115 %, форматом процентов
    // и раздельными стилями подписей (внутри 24 pt жирный, снаружи 18 pt обычный).
    let mut pie_cns_ext = Vec::new();
    pb_varint(&mut pie_cns_ext, 111, 1); // Angled callout line
    let mut pie_cns = Vec::new();
    pb_bytes(&mut pie_cns, 1, &[]);
    pb_bytes(&mut pie_cns, 10000, &pie_cns_ext);

    let mut pie_p0_char = Vec::new();
    pb_varint(&mut pie_p0_char, 1, 1); // bold
    pb_f32(&mut pie_p0_char, 3, 24.0);
    pb_str(&mut pie_p0_char, 5, "HelveticaNeue-Bold");
    let mut pie_p0 = Vec::new();
    pb_bytes(&mut pie_p0, 1, &[]);
    pb_bytes(&mut pie_p0, 11, &pie_p0_char);

    let mut pie_p1_char = Vec::new();
    pb_varint(&mut pie_p1_char, 1, 0); // regular
    pb_f32(&mut pie_p1_char, 3, 18.0);
    pb_str(&mut pie_p1_char, 5, "HelveticaNeue");
    let mut pie_p1 = Vec::new();
    pb_bytes(&mut pie_p1, 1, &[]);
    pb_bytes(&mut pie_p1, 11, &pie_p1_char);

    let mut pie_ss_ext = Vec::new();
    pb_varint(&mut pie_ss_ext, 23, 0); // inside label pstyle index 0
    pb_varint(&mut pie_ss_ext, 29, 1); // outside label pstyle index 1
    let mut pie_ss = Vec::new();
    pb_bytes(&mut pie_ss, 1, &[]);
    pb_bytes(&mut pie_ss, 10000, &pie_ss_ext);

    let mut pie_sns_ext = Vec::new();
    pb_varint(&mut pie_sns_ext, 44, 1); // pie show values
    pb_varint(&mut pie_sns_ext, 102, 1); // enable callout line
    pb_f32(&mut pie_sns_ext, 147, 115.0); // label distance 115% (снаружи)
    pb_bytes(&mut pie_sns_ext, 99, &num_fmt); // Percent
    let mut pie_sns = Vec::new();
    pb_bytes(&mut pie_sns, 1, &[]);
    pb_bytes(&mut pie_sns, 10000, &pie_sns_ext);

    let mut unity_pie = Vec::new();
    pb_varint(&mut unity_pie, 1, 5); // pieChartType2D
    pb_varint(&mut unity_pie, 5, 1);
    pb_bytes(&mut unity_pie, 7, &grid);
    pb_ref(&mut unity_pie, 10, 420);
    pb_bytes(&mut unity_pie, 18, &make_sparse(0, 424));
    pb_bytes(&mut unity_pie, 19, &make_sparse(0, 421));
    pb_ref(&mut unity_pie, 20, 422);
    pb_ref(&mut unity_pie, 20, 423);
    let mut chart_pie = Vec::new();
    pb_drawable(&mut chart_pie, 1, 800.0, 50.0, 500.0, 400.0, 0.0, 0);
    pb_bytes(&mut chart_pie, 10000, &unity_pie);

    let mut sl = Vec::new();
    for id in [301u64, 302] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(410, 5010, &ss_obj));
    s.extend_from_slice(&iwa_object(411, 5011, &sns_obj));
    s.extend_from_slice(&iwa_object(420, 5003, &pie_cns));
    s.extend_from_slice(&iwa_object(421, 5011, &pie_sns));
    s.extend_from_slice(&iwa_object(422, 2022, &pie_p0));
    s.extend_from_slice(&iwa_object(423, 2022, &pie_p1));
    s.extend_from_slice(&iwa_object(424, 5010, &pie_ss));
    s.extend_from_slice(&iwa_object(301, 5021, &chart_line));
    s.extend_from_slice(&iwa_object(302, 5021, &chart_pie));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let objs = &imported.presentation.slides[0].objects;
    assert_eq!(objs.len(), 2);

    let ObjectContent::Chart(c_line) = &objs[0].content else { panic!("line chart") };
    let ser = &c_line.series[0];
    assert_eq!(ser.symbol, Some(DataSymbol::Diamond));
    assert_eq!(ser.symbol_size, Some(12.0));
    assert_eq!(ser.line_width, Some(1.5));
    assert_eq!(ser.connect, Some(ConnectLine::Curved));
    assert_eq!(ser.trend, Some(TrendLine::Polynomial));
    assert_eq!(ser.trend_options.order, 3);
    assert!(ser.trend_options.equation && ser.trend_options.r_squared);
    assert_eq!(ser.trend_options.name.as_deref(), Some("Тренд"));
    assert_eq!(ser.trend_options.color, Some(mk_model::Color::rgb(0, 0, 0)));
    assert_eq!(ser.trend_options.width, Some(1.75));
    assert_eq!(ser.error_bars, Some(ErrorBars::Both));
    assert_eq!(ser.error_options.amount_from, ErrorAmount::Percent);
    assert!((ser.error_options.amount - 15.0).abs() < 1e-3);
    assert_eq!(ser.label_format, NumberFormat::Percent);
    assert_eq!(ser.label_number.decimals, Some(1));

    let ObjectContent::Chart(c_pie) = &objs[1].content else { panic!("pie chart") };
    let seg = c_pie.segments.as_ref().expect("pie segments");
    assert!(seg.values && seg.leader.show);
    assert_eq!(seg.leader.kind, LeaderKind::Angled);
    assert_eq!(seg.format, NumberFormat::Percent);
    assert!((seg.label_distance - 115.0).abs() < 1e-3);
    assert!(!c_pie.look.bold, "снаружи должен браться pstyle[1] (обычный, не жирный)");
    assert_eq!(c_pie.look.font_weight, Some(400));
    assert!(
        (c_pie.look.font_scale - 18.0 / 34.0).abs() < 1e-3,
        "общий look.font_scale круговой (легенда/оси) должен масштабироваться от LABEL_SIZE=34, получили {}",
        c_pie.look.font_scale
    );
    assert!(
        (seg.label_font_scale.unwrap_or(0.0) - 18.0 / 50.0).abs() < 1e-3,
        "кегль подписей долей круговой 18 pt должен масштабироваться от VALUE_LABEL_SIZE=50, получили {:?}",
        seg.label_font_scale
    );
}

#[test]
fn keynote_table_sidecar_header_separator_overrides_thin_style_stroke() {
    use mk_model::{Color, ObjectContent};

    // StrokeSidecar (id=550): у строки 0 снизу (f7) чёрная 3.0 pt, у строки 1 снизу 1.0 pt.
    let make_layer = |row: u64, width: f32| {
        let mut st = Vec::new();
        pb_color_rgb(&mut st, 1, 0.0, 0.0, 0.0, 1.0);
        pb_f32(&mut st, 2, width);
        let mut run = Vec::new();
        pb_varint(&mut run, 1, 0);
        pb_varint(&mut run, 2, 2);
        pb_bytes(&mut run, 3, &st);
        let mut layer = Vec::new();
        pb_varint(&mut layer, 1, row);
        pb_bytes(&mut layer, 2, &run);
        layer
    };
    let l_bot0 = make_layer(0, 3.0);
    let l_bot1 = make_layer(1, 1.0);
    let l_top1 = make_layer(1, 3.0);
    let mut sidecar = Vec::new();
    pb_varint(&mut sidecar, 2, 2); // cols
    pb_varint(&mut sidecar, 3, 2); // rows
    pb_ref(&mut sidecar, 6, 553); // top row 1 = 3.0 pt
    pb_ref(&mut sidecar, 7, 551); // bottom row 0 = 3.0 pt
    pb_ref(&mut sidecar, 7, 552); // bottom row 1 = 1.0 pt

    let mut ds = Vec::new();
    let mut tile = Vec::new();
    pb_varint(&mut tile, 1, 2);
    let mut ts_entry = Vec::new();
    pb_varint(&mut ts_entry, 1, 0);
    pb_ref(&mut ts_entry, 2, 540);
    let mut tile_st = Vec::new();
    pb_bytes(&mut tile_st, 1, &ts_entry);
    pb_bytes(&mut ds, 3, &tile_st);

    let mut model = Vec::new();
    pb_bytes(&mut model, 4, &ds);
    pb_varint(&mut model, 6, 2); // rows
    pb_varint(&mut model, 7, 2); // cols
    pb_varint(&mut model, 9, 1); // header_rows = 1
    pb_ref(&mut model, 49, 550); // stroke_sidecar

    let mut info = Vec::new();
    pb_drawable(&mut info, 1, 50.0, 50.0, 400.0, 120.0, 0.0, 0);
    pb_ref(&mut info, 2, 601);

    let mut sl = Vec::new();
    pb_ref(&mut sl, 7, 701);
    pb_ref(&mut sl, 42, 701);
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(540, 6002, &tile));
    s.extend_from_slice(&iwa_object(550, 6305, &sidecar));
    s.extend_from_slice(&iwa_object(551, 6204, &l_bot0));
    s.extend_from_slice(&iwa_object(552, 6204, &l_bot1));
    s.extend_from_slice(&iwa_object(553, 6204, &l_top1));
    s.extend_from_slice(&iwa_object(601, 6001, &model));
    s.extend_from_slice(&iwa_object(701, 6000, &info));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let ObjectContent::Table(t) = &imported.presentation.slides[0].objects[0].content else {
        panic!("expected table");
    };
    let sep = t.look.as_ref().and_then(|l| l.separator.as_ref()).expect("header separator");
    assert_eq!(sep.color, Color::BLACK);
    assert!((sep.width - 3.0).abs() < 1e-3, "expected 3.0, got {}", sep.width);
}

#[test]
fn keynote_table_unsupported_conditional_rule_is_reported_and_format_tables_do_not_collide() {
    use mk_model::{CellFormat, ObjectContent};

    // Две таблицы форматов: ds.f11 (legacy: key 1 = Percent, key 2 = Percent) и ds.f22 (v5: только key 1 = Number).
    let make_fmt_list = |entries: &[(u64, u64, u64)]| {
        let mut list = Vec::new();
        pb_varint(&mut list, 1, 2);
        pb_varint(&mut list, 2, (entries.len() + 1) as u64);
        for &(key, ftype, dec) in entries {
            let mut fs = Vec::new();
            pb_varint(&mut fs, 1, ftype);
            pb_varint(&mut fs, 2, dec);
            let mut e = Vec::new();
            pb_varint(&mut e, 1, key);
            pb_varint(&mut e, 2, 1);
            pb_bytes(&mut e, 6, &fs);
            pb_bytes(&mut list, 3, &e);
        }
        list
    };
    let legacy_fmt_list = make_fmt_list(&[(1, 258, 1), (2, 258, 1)]); // Percent
    let v5_fmt_list = make_fmt_list(&[(1, 256, 2)]); // Number

    // Набор правил условного выделения (id=530):
    // 1) неизвестный predicate_type = 99; 2) известный predicate_type = 7 без стиля;
    // 3) всего 65 правил (>64), чтобы обрезание сверх 64 тоже попало в report.skipped.
    let mut bad_pred = Vec::new();
    pb_varint(&mut bad_pred, 1, 99);
    pb_varint(&mut bad_pred, 2, 0);
    pb_varint(&mut bad_pred, 3, 0);
    let mut bad_rule = Vec::new();
    pb_bytes(&mut bad_rule, 1, &bad_pred);

    let mut pd = Vec::new();
    pb_f64(&mut pd, 1, 5.0);
    let mut pa = Vec::new();
    pb_varint(&mut pa, 1, 1);
    pb_bytes(&mut pa, 2, &pd);
    let mut empty_pred = Vec::new();
    pb_varint(&mut empty_pred, 1, 7);
    pb_varint(&mut empty_pred, 2, 0);
    pb_varint(&mut empty_pred, 3, 0);
    pb_bytes(&mut empty_pred, 5, &pa);
    let mut empty_style_rule = Vec::new();
    pb_bytes(&mut empty_style_rule, 1, &empty_pred);

    let mut rules_wrap = Vec::new();
    pb_bytes(&mut rules_wrap, 1, &bad_rule);
    for _ in 0..64 {
        pb_bytes(&mut rules_wrap, 1, &empty_style_rule);
    }
    let mut cond_set = Vec::new();
    pb_varint(&mut cond_set, 1, 65);
    pb_bytes(&mut cond_set, 3, &rules_wrap);

    let mut cond_entry = Vec::new();
    pb_varint(&mut cond_entry, 1, 1);
    pb_varint(&mut cond_entry, 2, 1);
    pb_ref(&mut cond_entry, 4, 530);
    let mut cond_list = Vec::new();
    pb_varint(&mut cond_list, 1, 9);
    pb_varint(&mut cond_list, 2, 2);
    pb_bytes(&mut cond_list, 3, &cond_entry);

    // Ячейка 0 (v5): число 42.0, cond_style_id=1, num_format_id=1 (должен взять ds.f22 Number).
    let make_v5_num_cell = |val: f64, cond_id: Option<u32>, fmt_id: u32| {
        let mut cell = Vec::new();
        cell.push(5);
        cell.push(2);
        cell.extend_from_slice(&[0u8; 6]);
        let mut mask: u32 = (1 << 1) | (1 << 13);
        if cond_id.is_some() {
            mask |= 1 << 7;
        }
        cell.extend_from_slice(&mask.to_le_bytes());
        cell.extend_from_slice(&val.to_le_bytes());
        if let Some(cid) = cond_id {
            cell.extend_from_slice(&cid.to_le_bytes());
        }
        cell.extend_from_slice(&fmt_id.to_le_bytes());
        cell
    };
    let cell0 = make_v5_num_cell(42.0, Some(1), 1);
    // Ячейка 1 (v5): num_format_id=2 (есть только в ds.f11, в ds.f22 нет — отката в чужую карту быть не должно).
    let cell1 = make_v5_num_cell(7.0, None, 2);
    let mut cell_buf = cell0.clone();
    let off1 = cell_buf.len() as u16;
    cell_buf.extend_from_slice(&cell1);
    let mut offsets = Vec::new();
    offsets.extend_from_slice(&0u16.to_le_bytes());
    offsets.extend_from_slice(&off1.to_le_bytes());

    let mut row_info = Vec::new();
    pb_varint(&mut row_info, 1, 0);
    pb_varint(&mut row_info, 2, 2);
    pb_bytes(&mut row_info, 6, &cell_buf);
    pb_bytes(&mut row_info, 7, &offsets);
    let mut tile = Vec::new();
    pb_varint(&mut tile, 1, 1);
    pb_bytes(&mut tile, 5, &row_info);
    let mut ts_entry = Vec::new();
    pb_varint(&mut ts_entry, 1, 0);
    pb_ref(&mut ts_entry, 2, 540);
    let mut tile_st = Vec::new();
    pb_bytes(&mut tile_st, 1, &ts_entry);

    let mut ds = Vec::new();
    pb_bytes(&mut ds, 3, &tile_st);
    pb_ref(&mut ds, 11, 510); // legacy format_table (key 1, 2 = Percent)
    pb_ref(&mut ds, 22, 511); // v5 format_table (key 1 = Number)
    pb_ref(&mut ds, 18, 513); // cond_style_table

    let mut model = Vec::new();
    pb_bytes(&mut model, 4, &ds);
    pb_varint(&mut model, 6, 1);
    pb_varint(&mut model, 7, 2);
    let mut info = Vec::new();
    pb_drawable(&mut info, 1, 40.0, 40.0, 200.0, 60.0, 0.0, 0);
    pb_ref(&mut info, 2, 601);

    let mut sl = Vec::new();
    pb_ref(&mut sl, 7, 701);
    pb_ref(&mut sl, 42, 701);
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(510, 6005, &legacy_fmt_list));
    s.extend_from_slice(&iwa_object(511, 6005, &v5_fmt_list));
    s.extend_from_slice(&iwa_object(513, 6005, &cond_list));
    s.extend_from_slice(&iwa_object(530, 6010, &cond_set));
    s.extend_from_slice(&iwa_object(540, 6002, &tile));
    s.extend_from_slice(&iwa_object(601, 6001, &model));
    s.extend_from_slice(&iwa_object(701, 6000, &info));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, report) = import_keynote(&z).unwrap();
    let ObjectContent::Table(t) = &imported.presentation.slides[0].objects[0].content else {
        panic!("expected table");
    };
    assert_eq!(
        t.rows[0].cells[0].format,
        Some(CellFormat::Number { decimals: Some(2), thousands: false }),
        "ячейка v5 должна брать формат из ds.f22, а не из ds.f11 при совпадении ключей"
    );
    assert_eq!(
        t.rows[0].cells[1].format, None,
        "ячейка v5 не должна откатываться в чужую карту ds.f11 при отсутствии ключа в ds.f22"
    );
    assert!(t.rows[0].cells[0].highlights.is_empty());
    assert!(
        report.skipped.iter().any(|m| m.contains("часть правил условного выделения")),
        "неподдерживаемые правила условного выделения должны попасть в report.skipped: {:?}",
        report.skipped
    );
    assert!(
        report.skipped.iter().any(|m| m.contains("больше 64 правил")),
        "обрезанные сверх 64 правила условного выделения должны попасть в report.skipped: {:?}",
        report.skipped
    );
}

#[test]
fn keynote_pie_default_values_without_f44_and_hidden_on_f44_false() {
    use mk_model::ObjectContent;

    let mut v1 = Vec::new();
    pb_f64(&mut v1, 1, 35.0);
    let mut v2 = Vec::new();
    pb_f64(&mut v2, 1, 65.0);
    let mut gr = Vec::new();
    pb_bytes(&mut gr, 1, &v1);
    pb_bytes(&mut gr, 1, &v2);
    let mut grid = Vec::new();
    pb_str(&mut grid, 1, "Доли");
    pb_str(&mut grid, 2, "А");
    pb_str(&mut grid, 2, "Б");
    pb_bytes(&mut grid, 3, &gr);

    let make_sparse = |idx: u64, oid: u64| {
        let mut e = Vec::new();
        pb_varint(&mut e, 1, idx);
        pb_ref(&mut e, 2, oid);
        let mut arr = Vec::new();
        pb_bytes(&mut arr, 2, &e);
        arr
    };

    // Диаграмма 1 (id=301): без поля f44 в SeriesNonStyle — значения должны быть видны по умолчанию (как Keynote 14.5).
    let mut sns_default = Vec::new();
    pb_bytes(&mut sns_default, 1, &[]);
    pb_bytes(&mut sns_default, 10000, &[]);
    let mut unity1 = Vec::new();
    pb_varint(&mut unity1, 1, 5); // pieChartType2D
    pb_varint(&mut unity1, 5, 1);
    pb_bytes(&mut unity1, 7, &grid);
    pb_bytes(&mut unity1, 19, &make_sparse(0, 411));
    let mut chart1 = Vec::new();
    pb_drawable(&mut chart1, 1, 40.0, 40.0, 400.0, 400.0, 0.0, 0);
    pb_bytes(&mut chart1, 10000, &unity1);

    // Диаграмма 2 (id=302): явное f44 = false (0) — значения должны быть скрыты.
    let mut sns_hidden_ext = Vec::new();
    pb_varint(&mut sns_hidden_ext, 44, 0);
    let mut sns_hidden = Vec::new();
    pb_bytes(&mut sns_hidden, 1, &[]);
    pb_bytes(&mut sns_hidden, 10000, &sns_hidden_ext);
    let mut unity2 = Vec::new();
    pb_varint(&mut unity2, 1, 5); // pieChartType2D
    pb_varint(&mut unity2, 5, 1);
    pb_bytes(&mut unity2, 7, &grid);
    pb_bytes(&mut unity2, 19, &make_sparse(0, 412));
    let mut chart2 = Vec::new();
    pb_drawable(&mut chart2, 1, 500.0, 40.0, 400.0, 400.0, 0.0, 0);
    pb_bytes(&mut chart2, 10000, &unity2);

    let mut sl = Vec::new();
    for id in [301u64, 302] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(411, 5011, &sns_default));
    s.extend_from_slice(&iwa_object(412, 5011, &sns_hidden));
    s.extend_from_slice(&iwa_object(301, 5021, &chart1));
    s.extend_from_slice(&iwa_object(302, 5021, &chart2));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let objs = &imported.presentation.slides[0].objects;
    let ObjectContent::Chart(c1) = &objs[0].content else { panic!("pie 1") };
    let ObjectContent::Chart(c2) = &objs[1].content else { panic!("pie 2") };
    assert!(
        c1.segments.as_ref().expect("pie 1 segments").values,
        "при отсутствии f44 подписи значений долей должны быть включены по умолчанию"
    );
    assert!(
        !c2.segments.as_ref().expect("pie 2 segments").values,
        "при f44=false подписи значений долей должны быть выключены"
    );
}

#[test]
fn keynote_pie_inside_and_donut_default_pick_matching_pstyle_indices() {
    use mk_model::ObjectContent;

    let mut v1 = Vec::new();
    pb_f64(&mut v1, 1, 60.0);
    let mut v2 = Vec::new();
    pb_f64(&mut v2, 1, 40.0);
    let mut gr = Vec::new();
    pb_bytes(&mut gr, 1, &v1);
    pb_bytes(&mut gr, 1, &v2);
    let mut grid = Vec::new();
    pb_str(&mut grid, 1, "Доли");
    pb_str(&mut grid, 2, "А");
    pb_str(&mut grid, 2, "Б");
    pb_bytes(&mut grid, 3, &gr);

    let make_sparse = |idx: u64, oid: u64| {
        let mut e = Vec::new();
        pb_varint(&mut e, 1, idx);
        pb_ref(&mut e, 2, oid);
        let mut arr = Vec::new();
        pb_bytes(&mut arr, 2, &e);
        arr
    };
    let make_pstyle = |bold: bool, size: f32, font: &str| {
        let mut ch = Vec::new();
        pb_varint(&mut ch, 1, u64::from(bold));
        pb_f32(&mut ch, 3, size);
        pb_str(&mut ch, 5, font);
        let mut p = Vec::new();
        pb_bytes(&mut p, 1, &[]);
        pb_bytes(&mut p, 11, &ch);
        p
    };

    // Стили абзацев: 400 (24 pt жирный), 401 (18 pt обычный), 402 (22 pt жирный), 403 (16 pt обычный).
    let ps_24_bold = make_pstyle(true, 24.0, "HelveticaNeue-Bold");
    let ps_18_reg = make_pstyle(false, 18.0, "HelveticaNeue");
    let ps_22_bold = make_pstyle(true, 22.0, "HelveticaNeue-Bold");
    let ps_16_reg = make_pstyle(false, 16.0, "HelveticaNeue");

    // 1) Круговая с подписями ВНУТРИ (label_distance по умолчанию 67% < 100%): должен взяться f23 = index 0 (24 pt жирный).
    let mut pie_ss_ext = Vec::new();
    pb_varint(&mut pie_ss_ext, 23, 0); // inside
    pb_varint(&mut pie_ss_ext, 29, 1); // outside
    let mut pie_ss = Vec::new();
    pb_bytes(&mut pie_ss, 1, &[]);
    pb_bytes(&mut pie_ss, 10000, &pie_ss_ext);
    let mut unity_pie_in = Vec::new();
    pb_varint(&mut unity_pie_in, 1, 5); // pieChartType2D
    pb_varint(&mut unity_pie_in, 5, 1);
    pb_bytes(&mut unity_pie_in, 7, &grid);
    pb_bytes(&mut unity_pie_in, 18, &make_sparse(0, 410));
    pb_ref(&mut unity_pie_in, 20, 400);
    pb_ref(&mut unity_pie_in, 20, 401);
    let mut chart_pie_in = Vec::new();
    pb_drawable(&mut chart_pie_in, 1, 40.0, 40.0, 400.0, 400.0, 0.0, 0);
    pb_bytes(&mut chart_pie_in, 10000, &unity_pie_in);

    // 2) Кольцевая по умолчанию (внутри, 67%): f152 = index 0 (22 pt жирный), f153 = index 1 (16 pt обычный).
    let mut donut_ss_ext = Vec::new();
    pb_varint(&mut donut_ss_ext, 152, 0); // donut inside
    pb_varint(&mut donut_ss_ext, 153, 1); // donut outside
    let mut donut_ss = Vec::new();
    pb_bytes(&mut donut_ss, 1, &[]);
    pb_bytes(&mut donut_ss, 10000, &donut_ss_ext);
    let mut unity_donut_in = Vec::new();
    pb_varint(&mut unity_donut_in, 1, 25); // donutChartType2D
    pb_varint(&mut unity_donut_in, 5, 1);
    pb_bytes(&mut unity_donut_in, 7, &grid);
    pb_bytes(&mut unity_donut_in, 18, &make_sparse(0, 411));
    pb_ref(&mut unity_donut_in, 20, 402);
    pb_ref(&mut unity_donut_in, 20, 403);
    let mut chart_donut_in = Vec::new();
    pb_drawable(&mut chart_donut_in, 1, 480.0, 40.0, 400.0, 400.0, 0.0, 0);
    pb_bytes(&mut chart_donut_in, 10000, &unity_donut_in);

    // 3) Кольцевая снаружи (f147 = 115% >= 100%): должен взяться f153 = index 1 (16 pt обычный).
    let mut donut_sns_out_ext = Vec::new();
    pb_f32(&mut donut_sns_out_ext, 147, 115.0);
    let mut donut_sns_out = Vec::new();
    pb_bytes(&mut donut_sns_out, 1, &[]);
    pb_bytes(&mut donut_sns_out, 10000, &donut_sns_out_ext);
    let mut unity_donut_out = Vec::new();
    pb_varint(&mut unity_donut_out, 1, 25); // donutChartType2D
    pb_varint(&mut unity_donut_out, 5, 1);
    pb_bytes(&mut unity_donut_out, 7, &grid);
    pb_bytes(&mut unity_donut_out, 18, &make_sparse(0, 411));
    pb_bytes(&mut unity_donut_out, 19, &make_sparse(0, 412));
    pb_ref(&mut unity_donut_out, 20, 402);
    pb_ref(&mut unity_donut_out, 20, 403);
    let mut chart_donut_out = Vec::new();
    pb_drawable(&mut chart_donut_out, 1, 920.0, 40.0, 400.0, 400.0, 0.0, 0);
    pb_bytes(&mut chart_donut_out, 10000, &unity_donut_out);

    let mut sl = Vec::new();
    for id in [301u64, 302, 303] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(400, 2022, &ps_24_bold));
    s.extend_from_slice(&iwa_object(401, 2022, &ps_18_reg));
    s.extend_from_slice(&iwa_object(402, 2022, &ps_22_bold));
    s.extend_from_slice(&iwa_object(403, 2022, &ps_16_reg));
    s.extend_from_slice(&iwa_object(410, 5010, &pie_ss));
    s.extend_from_slice(&iwa_object(411, 5010, &donut_ss));
    s.extend_from_slice(&iwa_object(412, 5011, &donut_sns_out));
    s.extend_from_slice(&iwa_object(301, 5021, &chart_pie_in));
    s.extend_from_slice(&iwa_object(302, 5021, &chart_donut_in));
    s.extend_from_slice(&iwa_object(303, 5021, &chart_donut_out));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let objs = &imported.presentation.slides[0].objects;

    let ObjectContent::Chart(c_pie_in) = &objs[0].content else { panic!("pie inside") };
    assert!(c_pie_in.look.bold);
    assert_eq!(c_pie_in.look.font_weight, Some(700));
    assert!((c_pie_in.segments.as_ref().unwrap().label_font_scale.unwrap() - 24.0 / 50.0).abs() < 1e-3);
    assert!((c_pie_in.look.font_scale - 24.0 / 34.0).abs() < 1e-3);

    let ObjectContent::Chart(c_donut_in) = &objs[1].content else { panic!("donut inside") };
    assert!(c_donut_in.look.bold);
    assert_eq!(c_donut_in.look.font_weight, Some(700));
    assert!((c_donut_in.segments.as_ref().unwrap().label_font_scale.unwrap() - 22.0 / 50.0).abs() < 1e-3);

    let ObjectContent::Chart(c_donut_out) = &objs[2].content else { panic!("donut outside") };
    assert!(!c_donut_out.look.bold);
    assert_eq!(c_donut_out.look.font_weight, Some(400));
    assert!((c_donut_out.segments.as_ref().unwrap().label_font_scale.unwrap() - 16.0 / 50.0).abs() < 1e-3);
}

#[test]
fn keynote_table_live_formulas_custom_formats_and_unsupported_fallback() {
    use mk_model::{CellFormat, CellValue, CustomKind, CustomToken, ObjectContent, ScaleUnit};

    fn zigzag(v: i32) -> u64 {
        (((v << 1) ^ (v >> 31)) as u32) as u64
    }
    fn pb_ast_node(nodes: &mut Vec<u8>, body: &[u8]) {
        pb_bytes(nodes, 1, body);
    }
    fn make_formula(nodes: &[u8]) -> Vec<u8> {
        let mut f = Vec::new();
        pb_bytes(&mut f, 1, nodes);
        f
    }
    fn ast_rel_cell(dc: i32, dr: i32) -> Vec<u8> {
        let mut cm = Vec::new();
        pb_varint(&mut cm, 1, zigzag(dc));
        pb_varint(&mut cm, 2, 0);
        let mut rm = Vec::new();
        pb_varint(&mut rm, 1, zigzag(dr));
        pb_varint(&mut rm, 2, 0);
        let mut n = Vec::new();
        pb_varint(&mut n, 1, 36); // CELL_REFERENCE_NODE
        pb_bytes(&mut n, 26, &cm);
        pb_bytes(&mut n, 27, &rm);
        n
    }
    fn ast_int(v: u64) -> Vec<u8> {
        let mut n = Vec::new();
        pb_varint(&mut n, 1, 17); // NUMBER_NODE
        pb_varint(&mut n, 42, v);
        pb_varint(&mut n, 43, 0x3040_0000_0000_0000);
        n
    }
    fn ast_op(op: u64) -> Vec<u8> {
        let mut n = Vec::new();
        pb_varint(&mut n, 1, op);
        n
    }
    fn ast_fn(idx: u64, argc: u64) -> Vec<u8> {
        let mut n = Vec::new();
        pb_varint(&mut n, 1, 16); // FUNCTION_NODE
        pb_varint(&mut n, 2, idx);
        pb_varint(&mut n, 3, argc);
        n
    }
    fn ast_colon_tract_rel(c0: i32, c1: i32, r0: i32, r1: i32) -> Vec<u8> {
        let mut rc = Vec::new();
        pb_varint(&mut rc, 1, c0 as u32 as u64);
        pb_varint(&mut rc, 2, c1 as u32 as u64);
        let mut rr = Vec::new();
        pb_varint(&mut rr, 1, r0 as u32 as u64);
        pb_varint(&mut rr, 2, r1 as u32 as u64);
        let mut tract = Vec::new();
        pb_bytes(&mut tract, 1, &rc);
        pb_bytes(&mut tract, 2, &rr);
        let mut n = Vec::new();
        pb_varint(&mut n, 1, 67); // COLON_TRACT_NODE
        pb_bytes(&mut n, 40, &tract);
        n
    }

    // Формула 1 (в C1 = (0, 2)): `=B1*2` → rel(-1, 0) * 2
    let mut f1_nodes = Vec::new();
    pb_ast_node(&mut f1_nodes, &ast_rel_cell(-1, 0));
    pb_ast_node(&mut f1_nodes, &ast_int(2));
    pb_ast_node(&mut f1_nodes, &ast_op(3)); // *
    let f1 = make_formula(&f1_nodes);

    // Формула 2 (в B3 = (2, 1)): `=(B1+B2)/2` — проверка приоритета скобок без LIST_NODE
    let mut f2_nodes = Vec::new();
    pb_ast_node(&mut f2_nodes, &ast_rel_cell(0, -2));
    pb_ast_node(&mut f2_nodes, &ast_rel_cell(0, -1));
    pb_ast_node(&mut f2_nodes, &ast_op(1)); // +
    pb_ast_node(&mut f2_nodes, &ast_int(2));
    pb_ast_node(&mut f2_nodes, &ast_op(4)); // /
    let f2 = make_formula(&f2_nodes);

    // Формула 3 (в C3 = (2, 2)): `=SUM(C1:C2)` — COLON_TRACT_NODE + FUNCTION_NODE(168)
    let mut f3_nodes = Vec::new();
    pb_ast_node(&mut f3_nodes, &ast_colon_tract_rel(0, 0, -2, -1));
    pb_ast_node(&mut f3_nodes, &ast_fn(168, 1));
    let f3 = make_formula(&f3_nodes);

    // Формула 4 (в A3 = (2, 0)): неподдерживаемая функция STOCK(298) — должна откатиться к кэшу "999" + imp.skip.
    let mut f4_nodes = Vec::new();
    pb_ast_node(&mut f4_nodes, &ast_int(1));
    pb_ast_node(&mut f4_nodes, &ast_fn(298, 1));
    let f4 = make_formula(&f4_nodes);

    let mut formula_list = Vec::new();
    pb_varint(&mut formula_list, 1, 3); // FORMULA
    pb_varint(&mut formula_list, 2, 5);
    for (k, fm) in [(1u64, &f1), (2, &f2), (3, &f3), (4, &f4)] {
        let mut e = Vec::new();
        pb_varint(&mut e, 1, k);
        pb_varint(&mut e, 2, 1);
        pb_bytes(&mut e, 5, fm);
        pb_bytes(&mut formula_list, 3, &e);
    }

    // Пользовательские форматы документа (`TSK.CustomFormatListArchive`, тип 222):
    // UUID (11, 22) = числовой «Тысячи» (`#,##0.00' тыс.'`, scale=1e-3);
    // UUID (33, 44) = текстовый «Номер» (`'№ '\u{e421}' (шт)'`).
    let make_uuid = |lo: u64, hi: u64| {
        let mut u = Vec::new();
        pb_varint(&mut u, 1, lo);
        pb_varint(&mut u, 2, hi);
        u
    };
    let mut cf_num_def = Vec::new();
    pb_varint(&mut cf_num_def, 1, 270);
    pb_str(&mut cf_num_def, 18, "#,##0.00' тыс.'");
    pb_f64(&mut cf_num_def, 19, 1e-3);
    let mut cf_num = Vec::new();
    pb_str(&mut cf_num, 1, "Тысячи");
    pb_bytes(&mut cf_num, 3, &cf_num_def);
    pb_varint(&mut cf_num, 5, 270);

    let mut cf_txt_def = Vec::new();
    pb_varint(&mut cf_txt_def, 1, 271);
    pb_str(&mut cf_txt_def, 18, "'№ '\u{e421}' (шт)'");
    let mut cf_txt = Vec::new();
    pb_str(&mut cf_txt, 1, "Номер");
    pb_bytes(&mut cf_txt, 3, &cf_txt_def);
    pb_varint(&mut cf_txt, 5, 271);

    let mut cf_list = Vec::new();
    pb_bytes(&mut cf_list, 1, &make_uuid(11, 22));
    pb_bytes(&mut cf_list, 1, &make_uuid(33, 44));
    pb_bytes(&mut cf_list, 2, &cf_num);
    pb_bytes(&mut cf_list, 2, &cf_txt);

    // Таблица форматов v5 (`ds.f22`): key 1 -> custom_uid(11, 22), key 2 -> custom_uid(33, 44).
    let mut fs1 = Vec::new();
    pb_varint(&mut fs1, 1, 270);
    pb_bytes(&mut fs1, 41, &make_uuid(11, 22));
    let mut fs2 = Vec::new();
    pb_varint(&mut fs2, 1, 271);
    pb_bytes(&mut fs2, 41, &make_uuid(33, 44));
    let mut v5_fmt_list = Vec::new();
    pb_varint(&mut v5_fmt_list, 1, 2);
    pb_varint(&mut v5_fmt_list, 2, 3);
    for (k, fs) in [(1u64, &fs1), (2, &fs2)] {
        let mut e = Vec::new();
        pb_varint(&mut e, 1, k);
        pb_varint(&mut e, 2, 1);
        pb_bytes(&mut e, 6, fs);
        pb_bytes(&mut v5_fmt_list, 3, &e);
    }

    // Строковая таблица: key 1 = "42", key 2 = "999".
    let mut str_list = Vec::new();
    pb_varint(&mut str_list, 1, 1);
    pb_varint(&mut str_list, 2, 3);
    for (k, s) in [(1u64, "42"), (2, "999")] {
        let mut e = Vec::new();
        pb_varint(&mut e, 1, k);
        pb_varint(&mut e, 2, 1);
        pb_str(&mut e, 3, s);
        pb_bytes(&mut str_list, 3, &e);
    }

    let make_v5_num = |val: f64, fid: Option<u32>, fmt_id: Option<u32>| {
        let mut cell = vec![5u8, 2u8, 0, 0, 0, 0, 0, 0];
        let mut mask: u32 = 1 << 1;
        if fid.is_some() { mask |= 1 << 9; }
        if fmt_id.is_some() { mask |= 1 << 13; }
        cell.extend_from_slice(&mask.to_le_bytes());
        cell.extend_from_slice(&val.to_le_bytes());
        if let Some(f) = fid { cell.extend_from_slice(&f.to_le_bytes()); }
        if let Some(m) = fmt_id { cell.extend_from_slice(&m.to_le_bytes()); }
        cell
    };
    let make_v5_str = |sid: u32, fid: Option<u32>, txt_fmt_id: Option<u32>| {
        let mut cell = vec![5u8, 3u8, 0, 0, 0, 0, 0, 0];
        let mut mask: u32 = 1 << 3;
        if fid.is_some() { mask |= 1 << 9; }
        if txt_fmt_id.is_some() { mask |= 1 << 17; }
        cell.extend_from_slice(&mask.to_le_bytes());
        cell.extend_from_slice(&sid.to_le_bytes());
        if let Some(f) = fid { cell.extend_from_slice(&f.to_le_bytes()); }
        if let Some(m) = txt_fmt_id { cell.extend_from_slice(&m.to_le_bytes()); }
        cell
    };
    let make_row = |row_idx: u64, cells: &[Vec<u8>]| {
        let mut buf = Vec::new();
        let mut offs = Vec::new();
        for c in cells {
            offs.extend_from_slice(&(buf.len() as u16).to_le_bytes());
            buf.extend_from_slice(c);
        }
        let mut ri = Vec::new();
        pb_varint(&mut ri, 1, row_idx);
        pb_varint(&mut ri, 2, cells.len() as u64);
        pb_bytes(&mut ri, 6, &buf);
        pb_bytes(&mut ri, 7, &offs);
        ri
    };

    // Таблица 3×3:
    // r0: A1="42" (custom text), B1=1500 (custom number), C1=formula1 (=B1*2 -> 3000)
    // r1: A2="42",               B2=2500,                 C2=formula1 (=B2*2 -> 5000)
    // r2: A3=formula4 (STOCK->fallback "999"), B3=formula2 (=(B1+B2)/2 -> 2000), C3=formula3 (=SUM(C1:C2) -> 8000)
    let mut tile = Vec::new();
    pb_varint(&mut tile, 1, 3);
    pb_bytes(&mut tile, 5, &make_row(0, &[make_v5_str(1, None, Some(2)), make_v5_num(1500.0, None, Some(1)), make_v5_num(3000.0, Some(1), None)]));
    pb_bytes(&mut tile, 5, &make_row(1, &[make_v5_str(1, None, None), make_v5_num(2500.0, None, None), make_v5_num(5000.0, Some(1), None)]));
    pb_bytes(&mut tile, 5, &make_row(2, &[make_v5_str(2, Some(4), None), make_v5_num(2000.0, Some(2), None), make_v5_num(8000.0, Some(3), None)]));

    let mut ts_entry = Vec::new();
    pb_varint(&mut ts_entry, 1, 0);
    pb_ref(&mut ts_entry, 2, 540);
    let mut tile_st = Vec::new();
    pb_bytes(&mut tile_st, 1, &ts_entry);

    let mut ds = Vec::new();
    pb_bytes(&mut ds, 3, &tile_st);
    pb_ref(&mut ds, 4, 510);  // strings
    pb_ref(&mut ds, 6, 512);  // formula_table
    pb_ref(&mut ds, 22, 511); // v5_formats

    let mut model = Vec::new();
    pb_bytes(&mut model, 4, &ds);
    pb_varint(&mut model, 6, 3);
    pb_varint(&mut model, 7, 3);
    let mut info = Vec::new();
    pb_drawable(&mut info, 1, 40.0, 40.0, 600.0, 200.0, 0.0, 0);
    pb_ref(&mut info, 2, 601);

    let mut sl = Vec::new();
    pb_ref(&mut sl, 7, 701);
    pb_ref(&mut sl, 42, 701);
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(222, 222, &cf_list));
    s.extend_from_slice(&iwa_object(510, 6005, &str_list));
    s.extend_from_slice(&iwa_object(511, 6005, &v5_fmt_list));
    s.extend_from_slice(&iwa_object(512, 6005, &formula_list));
    s.extend_from_slice(&iwa_object(540, 6002, &tile));
    s.extend_from_slice(&iwa_object(601, 6001, &model));
    s.extend_from_slice(&iwa_object(701, 6000, &info));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, report) = import_keynote(&z).unwrap();
    let ObjectContent::Table(mut t) = imported.presentation.slides[0].objects[0].content.clone() else {
        panic!("expected table");
    };

    // Живые формулы перенесены и вычисляются движком mk-model.
    assert_eq!(t.rows[0].cells[2].raw_text(), "=B1*2");
    assert_eq!(t.rows[1].cells[2].raw_text(), "=B2*2");
    assert_eq!(t.rows[2].cells[1].raw_text(), "=(B1+B2)/2");
    assert_eq!(t.rows[2].cells[2].raw_text(), "=SUM(C1:C2)");
    assert_eq!(t.value_text(0, 2), "3000");
    assert_eq!(t.value_text(2, 1), "2000");
    assert_eq!(t.value_text(2, 2), "8000");

    // Меняем B1 (1500 → 2000) — формулы C1 и C3 пересчитываются вживую!
    t.rows[0].cells[1].text.body.paragraphs[0].runs[0].text = "2000".into();
    assert_eq!(t.value_text(0, 2), "4000");
    assert_eq!(t.value_text(2, 2), "9000");

    // Неподдерживаемая формула STOCK откатилась к кэшу "999" и попала в report.skipped.
    assert_eq!(t.rows[2].cells[0].raw_text(), "999");
    assert!(
        report.skipped.iter().any(|m| m.contains("часть формул таблицы Keynote не поддерживается")),
        "{:?}",
        report.skipped
    );

    // Пользовательский числовой и текстовый форматы (`CellFormat::Custom`).
    let expected_num = CellFormat::Custom {
        name: "Тысячи".into(),
        kind: CustomKind::Number,
        tokens: vec![
            CustomToken::Integer { thousands: true, digits: 1 },
            CustomToken::Decimals { places: 2, zeros: true },
            CustomToken::Scale { unit: ScaleUnit::Thousands },
            CustomToken::Literal { text: " тыс.".into() },
        ],
    };
    assert_eq!(t.rows[0].cells[1].format, Some(expected_num));
    let txt_fmt = t.rows[0].cells[0].format.as_ref().expect("custom text format");
    assert_eq!(txt_fmt.display("42"), CellValue::Text("№ 42 (шт)".into()));
}

#[test]
fn keynote_paragraph_border_and_background_inherit_and_clear_via_null_flags() {
    use mk_model::{Color, ObjectContent};

    // Родительский стиль абзаца (id=50): фон светло-жёлтый (f6), обводка синяя 3 pt (f32).
    let mut p_stroke = Vec::new();
    pb_color_rgb(&mut p_stroke, 1, 0.0, 0.4, 0.9, 1.0);
    pb_f32(&mut p_stroke, 2, 3.0);
    let mut p_para = Vec::new();
    pb_color_rgb(&mut p_para, 6, 1.0, 0.95, 0.7, 1.0);
    pb_bytes(&mut p_para, 32, &p_stroke);
    let mut parent_ps = Vec::new();
    pb_bytes(&mut parent_ps, 1, &[]);
    pb_bytes(&mut parent_ps, 12, &p_para);

    // Дочерний стиль 1 (id=51): наследует фон и обводку, задаёт все 4 стороны (f45 = 1|2|4|8 = 15),
    // скруглённые углы (f46=true) и сдвиг 10 pt (f17=(4, 4) от базовых 6 pt Keynote 14.5).
    let mut c1_super = Vec::new();
    pb_ref(&mut c1_super, 3, 50);
    let mut pt = Vec::new();
    pb_f32(&mut pt, 1, 4.0);
    pb_f32(&mut pt, 2, 4.0);
    let mut c1_para = Vec::new();
    pb_bytes(&mut c1_para, 17, &pt);
    pb_varint(&mut c1_para, 45, 15);
    pb_varint(&mut c1_para, 46, 1);
    let mut child1_ps = Vec::new();
    pb_bytes(&mut child1_ps, 1, &c1_super);
    pb_bytes(&mut child1_ps, 12, &c1_para);

    // Дочерний стиль 2 (id=52): сбрасывает фон (`fill_null` f5=true) и обводку (`stroke_null` f31=true).
    let mut c2_super = Vec::new();
    pb_ref(&mut c2_super, 3, 51);
    let mut c2_para = Vec::new();
    pb_varint(&mut c2_para, 5, 1);
    pb_varint(&mut c2_para, 31, 1);
    let mut child2_ps = Vec::new();
    pb_bytes(&mut child2_ps, 1, &c2_super);
    pb_bytes(&mut child2_ps, 12, &c2_para);

    // Текстовое хранилище из двух абзацев (id=301): абзац 0 -> стиль 51, абзац 1 -> стиль 52.
    let text = "С рамкой и фоном\nЧистый абзац";
    let mut para_tbl = Vec::new();
    for (pos, sid) in [(0u64, 51u64), (17u64, 52u64)] {
        let mut e = Vec::new();
        pb_varint(&mut e, 1, pos);
        pb_ref(&mut e, 2, sid);
        pb_bytes(&mut para_tbl, 1, &e);
    }
    let mut storage = Vec::new();
    pb_str(&mut storage, 3, text);
    pb_bytes(&mut storage, 5, &para_tbl);

    let mut sh_info = Vec::new();
    pb_drawable(&mut sh_info, 1, 80.0, 80.0, 600.0, 240.0, 0.0, 0);
    let mut wp_shape = Vec::new();
    pb_bytes(&mut wp_shape, 1, &sh_info);
    pb_ref(&mut wp_shape, 4, 301);

    let mut sl = Vec::new();
    pb_ref(&mut sl, 7, 300);
    pb_ref(&mut sl, 42, 300);
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(50, 2022, &parent_ps));
    s.extend_from_slice(&iwa_object(51, 2022, &child1_ps));
    s.extend_from_slice(&iwa_object(52, 2022, &child2_ps));
    s.extend_from_slice(&iwa_object(300, 2011, &wp_shape));
    s.extend_from_slice(&iwa_object(301, 2001, &storage));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let ObjectContent::Text(tc) = &imported.presentation.slides[0].objects[0].content else {
        panic!("expected text");
    };
    let p0 = &tc.text.body.paragraphs[0].style;
    let p1 = &tc.text.body.paragraphs[1].style;
    assert_eq!(p0.background, Some(mk_render::srgb_to_p3(Color::rgb(255, 242, 179))));
    let b = p0.border.as_ref().expect("paragraph border");
    assert!(b.top && b.bottom && b.left && b.right && b.rounded);
    assert!((b.offset - 10.0).abs() < 1e-3);
    assert!((b.stroke.width - 3.0).abs() < 1e-3);
    assert_eq!(p1.background, None, "fill_null должен сбрасывать унаследованный фон");
    assert_eq!(p1.border, None, "stroke_null должен сбрасывать унаследованную границу");
}

#[test]
fn keynote_chart_reference_lines_average_custom_and_hidden() {
    use mk_model::{ObjectContent, ReferenceKind};

    let mut v1 = Vec::new();
    pb_f64(&mut v1, 1, 30.0);
    let mut v2 = Vec::new();
    pb_f64(&mut v2, 1, 80.0);
    let mut gr = Vec::new();
    pb_bytes(&mut gr, 1, &v1);
    pb_bytes(&mut gr, 1, &v2);
    let mut grid = Vec::new();
    pb_str(&mut grid, 1, "Факт");
    pb_str(&mut grid, 2, "Апр");
    pb_str(&mut grid, 2, "Май");
    pb_bytes(&mut grid, 3, &gr);

    let make_rl_ns = |rtype: u64, show_line: bool, show_label: bool, show_val: bool, label: Option<&str>, custom: Option<f64>| {
        let mut ext = Vec::new();
        pb_varint(&mut ext, 1, rtype);
        pb_varint(&mut ext, 2, u64::from(show_line));
        pb_varint(&mut ext, 3, u64::from(show_label));
        pb_varint(&mut ext, 4, u64::from(show_val));
        if let Some(l) = label {
            pb_str(&mut ext, 5, l);
        }
        if let Some(cv) = custom {
            let mut dbl = Vec::new();
            pb_f64(&mut dbl, 1, cv);
            pb_bytes(&mut ext, 6, &dbl);
        }
        let mut obj = Vec::new();
        pb_bytes(&mut obj, 1, &[]);
        pb_bytes(&mut obj, 10000, &ext);
        obj
    };
    let rl_avg = make_rl_ns(3, true, true, true, None, None); // 3 = Average в Keynote 14.5
    let rl_med = make_rl_ns(4, true, true, false, None, None); // 4 = Median
    let rl_min = make_rl_ns(1, true, false, true, None, None); // 1 = Minimum
    let rl_max = make_rl_ns(2, true, true, false, None, None); // 2 = Maximum
    let rl_custom = make_rl_ns(5, true, true, true, Some("План"), Some(65.0)); // 5 = Custom в Keynote 14.5
    let rl_hidden = make_rl_ns(2, false, true, false, Some("Скрытая"), None);
    let rl_unknown = make_rl_ns(99, true, true, false, Some("Неизвестная"), None);
    // Опорная линия вообще без поля f1 (нет типа в цепочке стилей) — должна пропускаться.
    let mut rl_notype_ext = Vec::new();
    pb_varint(&mut rl_notype_ext, 2, 1);
    pb_varint(&mut rl_notype_ext, 3, 1);
    pb_str(&mut rl_notype_ext, 5, "Без типа");
    let mut rl_notype = Vec::new();
    pb_bytes(&mut rl_notype, 1, &[]);
    pb_bytes(&mut rl_notype, 10000, &rl_notype_ext);

    // Базовый стиль опорной линии (`TSCH.ReferenceLineStyleArchive`, type=5030, ext 10000 f1 = stroke, f2 = shadow).
    let mut rl_stroke = Vec::new();
    pb_color_rgb(&mut rl_stroke, 1, 0.0, 0.0, 0.0, 1.0);
    pb_f32(&mut rl_stroke, 2, 1.75);
    let mut rl_st_ext = Vec::new();
    pb_bytes(&mut rl_st_ext, 1, &rl_stroke);
    pb_bytes(&mut rl_st_ext, 2, &[]); // пустой TSD.ShadowArchive = тень выключена
    let mut rl_style = Vec::new();
    pb_bytes(&mut rl_style, 1, &[]);
    pb_bytes(&mut rl_style, 10000, &rl_st_ext);

    // Переопределение стиля для конкретной опорной линии (434 = Maximum): красный пунктир 3 пт и включённая тень.
    let mut rl_ov_pat = Vec::new();
    pb_varint(&mut rl_ov_pat, 1, 0); // dashed
    pb_varint(&mut rl_ov_pat, 3, 2);
    pb_f32(&mut rl_ov_pat, 4, 2.0);
    pb_f32(&mut rl_ov_pat, 4, 2.0);
    let mut rl_ov_stroke = Vec::new();
    pb_color_rgb(&mut rl_ov_stroke, 1, 0.85, 0.1, 0.1, 1.0);
    pb_f32(&mut rl_ov_stroke, 2, 3.0);
    pb_varint(&mut rl_ov_stroke, 3, 0);
    pb_bytes(&mut rl_ov_stroke, 6, &rl_ov_pat);
    let mut rl_ov_shadow = Vec::new();
    pb_color_rgb(&mut rl_ov_shadow, 1, 0.0, 0.0, 0.0, 1.0);
    pb_f32(&mut rl_ov_shadow, 2, 315.0);
    pb_f32(&mut rl_ov_shadow, 3, 6.0);
    pb_varint(&mut rl_ov_shadow, 4, 10);
    pb_f32(&mut rl_ov_shadow, 5, 0.75);
    pb_varint(&mut rl_ov_shadow, 6, 1);
    let mut rl_ov_ext = Vec::new();
    pb_bytes(&mut rl_ov_ext, 1, &rl_ov_stroke);
    pb_bytes(&mut rl_ov_ext, 2, &rl_ov_shadow);
    let mut rl_ov_style = Vec::new();
    pb_bytes(&mut rl_ov_style, 1, &[]);
    pb_bytes(&mut rl_ov_style, 10000, &rl_ov_ext);

    // Переопределение для 432 (Median): тень с нулевой непрозрачностью (невидима → shadow=false).
    let mut rl_zero_op_sh = Vec::new();
    pb_color_rgb(&mut rl_zero_op_sh, 1, 0.0, 0.0, 0.0, 1.0);
    pb_f32(&mut rl_zero_op_sh, 3, 2.0);
    pb_varint(&mut rl_zero_op_sh, 4, 5);
    pb_f32(&mut rl_zero_op_sh, 5, 0.0);
    pb_varint(&mut rl_zero_op_sh, 6, 1);
    let mut rl_zero_op_ext = Vec::new();
    pb_bytes(&mut rl_zero_op_ext, 2, &rl_zero_op_sh);
    let mut rl_zero_op_style = Vec::new();
    pb_bytes(&mut rl_zero_op_style, 1, &[]);
    pb_bytes(&mut rl_zero_op_style, 10000, &rl_zero_op_ext);

    // Переопределение для 433 (Minimum): тень с нулевым размытием и нулевым сдвигом (невидима → shadow=false).
    let mut rl_zero_blur_sh = Vec::new();
    pb_color_rgb(&mut rl_zero_blur_sh, 1, 0.0, 0.0, 0.0, 1.0);
    pb_f32(&mut rl_zero_blur_sh, 3, 0.0);
    pb_varint(&mut rl_zero_blur_sh, 4, 0);
    pb_f32(&mut rl_zero_blur_sh, 5, 0.5);
    pb_varint(&mut rl_zero_blur_sh, 6, 1);
    let mut rl_zero_blur_ext = Vec::new();
    pb_bytes(&mut rl_zero_blur_ext, 2, &rl_zero_blur_sh);
    let mut rl_zero_blur_style = Vec::new();
    pb_bytes(&mut rl_zero_blur_style, 1, &[]);
    pb_bytes(&mut rl_zero_blur_style, 10000, &rl_zero_blur_ext);

    let mut aid_y = Vec::new();
    pb_varint(&mut aid_y, 1, 2); // axis_type_y
    pb_varint(&mut aid_y, 2, 0); // primary
    let mut axis_map = Vec::new();
    pb_bytes(&mut axis_map, 1, &aid_y);
    for (idx, oid) in [431u64, 432, 433, 434, 435, 436, 437, 438].iter().enumerate() {
        let mut item = Vec::new();
        pb_ref(&mut item, 1, *oid);
        let mut uuid = Vec::new();
        pb_varint(&mut uuid, 1, 100 + idx as u64);
        pb_varint(&mut uuid, 2, 200);
        pb_bytes(&mut item, 2, &uuid);
        pb_bytes(&mut axis_map, 2, &item);
    }
    // Живой формат Keynote 14.5: `f2` — `SparseReferenceArrayArchive` по 0-based индексу линии.
    let mut sparse = Vec::new();
    pb_varint(&mut sparse, 1, 4);
    for (idx, sid) in [(1u64, 427u64), (2, 428), (3, 429)] {
        let mut entry = Vec::new();
        pb_varint(&mut entry, 1, idx);
        pb_ref(&mut entry, 2, sid);
        pb_bytes(&mut sparse, 2, &entry);
    }
    let mut style_map = Vec::new();
    pb_bytes(&mut style_map, 1, &aid_y);
    pb_bytes(&mut style_map, 2, &sparse);

    let mut ref_lines = Vec::new();
    pb_bytes(&mut ref_lines, 1, &axis_map);
    pb_bytes(&mut ref_lines, 2, &style_map);
    pb_ref(&mut ref_lines, 3, 430);

    let mut unity = Vec::new();
    pb_varint(&mut unity, 1, 1); // columnChartType2D
    pb_varint(&mut unity, 5, 1);
    pb_bytes(&mut unity, 7, &grid);
    pb_bytes(&mut unity, 10005, &ref_lines);
    let mut chart_obj = Vec::new();
    pb_drawable(&mut chart_obj, 1, 60.0, 60.0, 700.0, 420.0, 0.0, 0);
    pb_bytes(&mut chart_obj, 10000, &unity);

    let mut sl = Vec::new();
    pb_ref(&mut sl, 7, 301);
    pb_ref(&mut sl, 42, 301);
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(427, 5030, &rl_zero_op_style));
    s.extend_from_slice(&iwa_object(428, 5030, &rl_zero_blur_style));
    s.extend_from_slice(&iwa_object(429, 5030, &rl_ov_style));
    s.extend_from_slice(&iwa_object(430, 5030, &rl_style));
    s.extend_from_slice(&iwa_object(431, 5031, &rl_avg));
    s.extend_from_slice(&iwa_object(432, 5031, &rl_med));
    s.extend_from_slice(&iwa_object(433, 5031, &rl_min));
    s.extend_from_slice(&iwa_object(434, 5031, &rl_max));
    s.extend_from_slice(&iwa_object(435, 5031, &rl_custom));
    s.extend_from_slice(&iwa_object(436, 5031, &rl_hidden));
    s.extend_from_slice(&iwa_object(437, 5031, &rl_unknown));
    s.extend_from_slice(&iwa_object(438, 5031, &rl_notype));
    s.extend_from_slice(&iwa_object(301, 5021, &chart_obj));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let ObjectContent::Chart(c) = &imported.presentation.slides[0].objects[0].content else {
        panic!("expected chart");
    };
    let rls = &c.axes.value.reference_lines;
    assert_eq!(rls.len(), 5, "скрытая и неизвестная линии должны пропускаться: {rls:?}");
    assert_eq!(rls[0].kind, ReferenceKind::Average);
    assert_eq!(rls[0].name, "Среднее");
    assert!(rls[0].show_name && rls[0].show_value);
    assert!(!rls[0].shadow, "пустой ShadowArchive в базовом стиле не включает тень");
    assert!(
        rls[0].stroke.as_ref().is_some_and(|st| (st.width - 1.75).abs() < 1e-3),
        "стиль опорной линии из f3 (5030) должен переноситься: {:?}",
        rls[0].stroke
    );
    assert_eq!(rls[1].kind, ReferenceKind::Median);
    assert!(!rls[1].shadow, "тень с нулевой непрозрачностью не должна включать shadow");
    assert_eq!(rls[2].kind, ReferenceKind::Minimum);
    assert!(!rls[2].shadow, "тень с нулевыми размытием и сдвигом не должна включать shadow");
    assert_eq!(rls[3].kind, ReferenceKind::Maximum);
    assert!(rls[3].shadow, "переопределение стиля с ShadowArchive включает тень базовой линии");
    assert!(
        rls[3].stroke.as_ref().is_some_and(|st| (st.width - 3.0).abs() < 1e-3 && st.color.r > 180 && st.color.g < 80 && st.dash == mk_model::DashStyle::Dash),
        "переопределение обводки по индексу (SparseReferenceArrayArchive f2) должно применяться: {:?}",
        rls[3].stroke
    );
    assert_eq!(rls[4].kind, ReferenceKind::Custom);
    assert_eq!(rls[4].name, "План");
    assert!((rls[4].value - 65.0).abs() < 1e-6);
    assert!(rls[4].show_name && rls[4].show_value);
}

#[test]
fn keynote_line_and_shape_border_dash_multiples_and_empty_shadow() {
    use mk_model::{DashStyle, ObjectContent};

    let make_stroke_style = |width: f32, cap: u64, pat_vals: &[f32], shadow_bytes: Option<&[u8]>| {
        let mut pat = Vec::new();
        pb_varint(&mut pat, 1, 0); // dashed
        pb_varint(&mut pat, 3, pat_vals.len() as u64);
        for &v in pat_vals {
            pb_f32(&mut pat, 4, v);
        }
        let mut stroke = Vec::new();
        pb_color_rgb(&mut stroke, 1, 0.1, 0.2, 0.3, 1.0);
        pb_f32(&mut stroke, 2, width);
        pb_varint(&mut stroke, 3, cap);
        pb_bytes(&mut stroke, 6, &pat);
        let mut props = Vec::new();
        pb_bytes(&mut props, 2, &stroke);
        if let Some(sh) = shadow_bytes {
            pb_bytes(&mut props, 4, sh);
        }
        let mut style = Vec::new();
        pb_bytes(&mut style, 1, &[]);
        pb_bytes(&mut style, 11, &props);
        style
    };

    // Невидимая тень (blur=0, offset=0) и тень с opacity=0 при ненулевом сдвиге на фигуре отбрасываются parse_shadow.
    let mut invisible_sh = Vec::new();
    pb_color_rgb(&mut invisible_sh, 1, 0.0, 0.0, 0.0, 1.0);
    pb_f32(&mut invisible_sh, 3, 0.0);
    pb_varint(&mut invisible_sh, 4, 0);
    pb_f32(&mut invisible_sh, 5, 0.5);
    pb_varint(&mut invisible_sh, 6, 1);

    let mut zero_opacity_sh = Vec::new();
    pb_color_rgb(&mut zero_opacity_sh, 1, 0.0, 0.0, 0.0, 1.0);
    pb_f32(&mut zero_opacity_sh, 3, 8.0);
    pb_varint(&mut zero_opacity_sh, 4, 6);
    pb_f32(&mut zero_opacity_sh, 5, 0.0);
    pb_varint(&mut zero_opacity_sh, 6, 1);

    let st_line_3 = make_stroke_style(3.0, 0, &[2.0, 2.0], None);
    let st_rect_round = make_stroke_style(6.0, 1, &[0.001, 2.0], Some(&invisible_sh));
    let st_rect_long = make_stroke_style(3.0, 0, &[6.0, 3.0], Some(&zero_opacity_sh));
    let st_line_1 = make_stroke_style(1.0, 0, &[2.0, 2.0], None);

    let mut line_ps = Vec::new();
    let mut ls = Vec::new();
    pb_f32(&mut ls, 1, 0.0);
    pb_f32(&mut ls, 2, 0.0);
    pb_f32(&mut ls, 3, 200.0);
    pb_f32(&mut ls, 4, 0.0);
    pb_bytes(&mut line_ps, 1, &ls);

    let make_line = |sid: u64, y: f32| {
        let mut a = Vec::new();
        pb_drawable(&mut a, 1, 100.0, y, 200.0, 0.0, 0.0, 3);
        pb_ref(&mut a, 2, sid);
        pb_bytes(&mut a, 3, &line_ps);
        a
    };
    let make_rect = |sid: u64, x: f32| {
        let mut a = Vec::new();
        pb_drawable(&mut a, 1, x, 300.0, 200.0, 120.0, 0.0, 3);
        pb_ref(&mut a, 2, sid);
        a
    };

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &make_slide(None, &[301, 302, 303, 304], None, &[])));
    s.extend_from_slice(&iwa_object(61, 3015, &st_line_3));
    s.extend_from_slice(&iwa_object(62, 3015, &st_rect_round));
    s.extend_from_slice(&iwa_object(63, 3015, &st_rect_long));
    s.extend_from_slice(&iwa_object(64, 3015, &st_line_1));
    s.extend_from_slice(&iwa_object(301, 3004, &make_line(61, 120.0)));
    s.extend_from_slice(&iwa_object(302, 3004, &make_rect(62, 100.0)));
    s.extend_from_slice(&iwa_object(303, 3004, &make_rect(63, 360.0)));
    s.extend_from_slice(&iwa_object(304, 3004, &make_line(64, 180.0)));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let objs = &imported.presentation.slides[0].objects;
    assert_eq!(objs.len(), 4);

    let dash_of = |idx: usize| match &objs[idx].content {
        ObjectContent::Shape(sh) => sh.stroke.as_ref().expect("stroke").dash,
        other => panic!("expected shape/line at {idx}: {other:?}"),
    };
    assert_eq!(dash_of(0), DashStyle::Dash, "линия 3 пт [2,2] → Dash");
    assert_eq!(dash_of(1), DashStyle::RoundDot, "рамка фигуры 6 пт cap=1 [0.001,2] → RoundDot");
    assert!(objs[1].shadow.is_none(), "пустая/невидимая тень (blur=0, offset=0) у фигуры отбрасывается");
    assert_eq!(dash_of(2), DashStyle::LongDash, "рамка фигуры 3 пт [6,3] → LongDash");
    assert!(objs[2].shadow.is_none(), "тень с непрозрачностью 0 при ненулевом сдвиге отбрасывается");
    assert_eq!(dash_of(3), DashStyle::Dash, "линия 1 пт [2,2] → Dash");
}

#[test]
fn keynote_autosized_text_box_zero_size_estimates_readable_frame() {
    use mk_model::ObjectContent;

    let mut cp = Vec::new();
    pb_f32(&mut cp, 3, 32.0);
    let mut ps = Vec::new();
    pb_bytes(&mut ps, 1, &[]);
    pb_bytes(&mut ps, 11, &cp);

    let mut stor = Vec::new();
    pb_str(&mut stor, 3, "Абзац с рамкой и фоном\nВторой абзац с подсветкой");
    let mut ps_tbl = Vec::new();
    let mut ps_e = Vec::new();
    pb_varint(&mut ps_e, 1, 0);
    pb_ref(&mut ps_e, 2, 200);
    pb_bytes(&mut ps_tbl, 1, &ps_e);
    pb_bytes(&mut stor, 5, &ps_tbl);

    // TSD.GeometryArchive: position=(913.7, 517.8), size=(0, 0), flags=0 (widthValid=0, heightValid=0).
    let mut pos = Vec::new();
    pb_f32(&mut pos, 1, 913.7);
    pb_f32(&mut pos, 2, 517.8);
    let mut sz = Vec::new();
    pb_f32(&mut sz, 1, 0.0);
    pb_f32(&mut sz, 2, 0.0);
    let mut geom = Vec::new();
    pb_bytes(&mut geom, 1, &pos);
    pb_bytes(&mut geom, 2, &sz);
    pb_varint(&mut geom, 3, 0);
    let mut dr = Vec::new();
    pb_bytes(&mut dr, 1, &geom);
    let mut tsd = Vec::new();
    pb_bytes(&mut tsd, 1, &dr);
    let mut shape = Vec::new();
    pb_bytes(&mut shape, 1, &tsd);
    pb_ref(&mut shape, 4, 302);
    pb_varint(&mut shape, 6, 1); // is_text_box = true

    let mut sl = Vec::new();
    pb_ref(&mut sl, 7, 301);
    pb_ref(&mut sl, 42, 301);
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(200, 2021, &ps));
    s.extend_from_slice(&iwa_object(301, 2011, &shape));
    s.extend_from_slice(&iwa_object(302, 2001, &stor));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let obj = &imported.presentation.slides[0].objects[0];
    assert!(matches!(obj.content, ObjectContent::Text(_)));
    assert!(
        obj.frame.width >= 350.0 && obj.frame.width <= 600.0,
        "авто-ширина должна вмещать строку без переноса по буквам, а получили {}",
        obj.frame.width
    );
    assert!(
        obj.frame.height >= 70.0 && obj.frame.height <= 160.0,
        "авто-высота для 2 абзацев 32 пт: {}",
        obj.frame.height
    );
}

#[test]
fn keynote_table_clamps_header_and_footer_rows_via_max_edge_rows() {
    use mk_model::ObjectContent;

    let make_table = |id: u64, model_id: u64, rows: u64, hdr: u64, ftr: u64| {
        let mut tm = Vec::new();
        pb_varint(&mut tm, 6, rows);
        pb_varint(&mut tm, 7, 2);
        pb_varint(&mut tm, 9, hdr);
        pb_varint(&mut tm, 11, ftr);
        let mut ti = Vec::new();
        pb_drawable(&mut ti, 1, 40.0, 40.0, 300.0, 120.0, 0.0, 0);
        pb_ref(&mut ti, 2, model_id);
        (iwa_object(id, 6000, &ti), iwa_object(model_id, 6001, &tm))
    };

    // Таблица 1: 1 строка с header=1, footer=1 → (0, 0).
    // Таблица 2: 2 строки с header=2, footer=1 → (1, 0), остаётся 1 строка тела.
    // Таблица 3: 3 строки с header=1, footer=2 → (1, 1), остаётся 1 строка тела.
    let (ti1, tm1) = make_table(301, 311, 1, 1, 1);
    let (ti2, tm2) = make_table(302, 312, 2, 2, 1);
    let (ti3, tm3) = make_table(303, 313, 3, 1, 2);

    let mut sl = Vec::new();
    for id in [301u64, 302, 303] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    for chunk in [&ti1, &tm1, &ti2, &tm2, &ti3, &tm3] {
        s.extend_from_slice(chunk);
    }

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, _) = import_keynote(&z).unwrap();
    let objs = &imported.presentation.slides[0].objects;
    assert_eq!(objs.len(), 3);

    let expected = [(1usize, 0u32, 0u32), (2, 1, 0), (3, 1, 1)];
    for (i, &(rows, exp_h, exp_f)) in expected.iter().enumerate() {
        let ObjectContent::Table(t) = &objs[i].content else { panic!("expected table {i}") };
        assert_eq!(t.rows.len(), rows);
        assert_eq!(
            (t.header_rows, t.footer_rows),
            (exp_h, exp_f),
            "таблица {i} ({rows} строк) должна зажиматься через max_edge_rows"
        );
    }
}

#[test]
fn keynote_formula_oversized_literal_and_concat_fall_back_and_para_border_clamps_extremes() {
    use mk_model::ObjectContent;

    // 1) Формула с раздутым строковым литералом (>8 КБ) и формула, перерастающая 8 КБ склейкой —
    //    обе должны быстро вернуть None и откатиться к кэшу с записью в report.skipped.
    let big_str = "A".repeat(9_000);
    let mut n_big = Vec::new();
    pb_varint(&mut n_big, 1, 19); // STRING_NODE
    pb_str(&mut n_big, 6, &big_str);
    let mut f_big_nodes = Vec::new();
    pb_bytes(&mut f_big_nodes, 1, &n_big);
    let mut f_big = Vec::new();
    pb_bytes(&mut f_big, 1, &f_big_nodes);

    let chunk = "B".repeat(2_500);
    let mut n_chunk = Vec::new();
    pb_varint(&mut n_chunk, 1, 19);
    pb_str(&mut n_chunk, 6, &chunk);
    let mut n_concat = Vec::new();
    pb_varint(&mut n_concat, 1, 6); // &
    let mut f_cat_nodes = Vec::new();
    pb_bytes(&mut f_cat_nodes, 1, &n_chunk);
    for _ in 0..4 {
        pb_bytes(&mut f_cat_nodes, 1, &n_chunk);
        pb_bytes(&mut f_cat_nodes, 1, &n_concat);
    }
    let mut f_cat = Vec::new();
    pb_bytes(&mut f_cat, 1, &f_cat_nodes);

    let mut fl = Vec::new();
    pb_varint(&mut fl, 1, 3);
    for (k, fm) in [(1u64, &f_big), (2, &f_cat)] {
        let mut e = Vec::new();
        pb_varint(&mut e, 1, k);
        pb_varint(&mut e, 2, 1);
        pb_bytes(&mut e, 5, fm);
        pb_bytes(&mut fl, 3, &e);
    }
    let mut str_tbl = Vec::new();
    pb_varint(&mut str_tbl, 1, 1);
    for (k, txt) in [(1u64, "кэш1"), (2, "кэш2")] {
        let mut e = Vec::new();
        pb_varint(&mut e, 1, k);
        pb_varint(&mut e, 2, 1);
        pb_str(&mut e, 3, txt);
        pb_bytes(&mut str_tbl, 3, &e);
    }
    // v5 ячейки (строка 0, кол 0 и кол 1): строковый тип (3) + string_id (bit 3) + formula_id (bit 9).
    let make_v5_cell = |str_id: u32, fm_id: u32| -> Vec<u8> {
        let mut b = vec![5u8, 3u8, 0, 0, 0, 0, 0, 0];
        let mask: u32 = (1 << 3) | (1 << 9);
        b.extend_from_slice(&mask.to_le_bytes());
        b.extend_from_slice(&str_id.to_le_bytes());
        b.extend_from_slice(&fm_id.to_le_bytes());
        b
    };
    let c0 = make_v5_cell(1, 1);
    let c1 = make_v5_cell(2, 2);
    let mut cell_data = Vec::new();
    cell_data.extend_from_slice(&c0);
    let off1 = cell_data.len() as u16;
    cell_data.extend_from_slice(&c1);
    let mut offsets = Vec::new();
    offsets.extend_from_slice(&0u16.to_le_bytes());
    offsets.extend_from_slice(&off1.to_le_bytes());
    let mut row_info = Vec::new();
    pb_varint(&mut row_info, 1, 0);
    pb_varint(&mut row_info, 2, 2);
    pb_bytes(&mut row_info, 6, &cell_data);
    pb_bytes(&mut row_info, 7, &offsets);
    let mut tile = Vec::new();
    pb_varint(&mut tile, 1, 2);
    pb_varint(&mut tile, 2, 1);
    pb_varint(&mut tile, 3, 1);
    pb_bytes(&mut tile, 5, &row_info);
    let mut tile_entry = Vec::new();
    pb_varint(&mut tile_entry, 1, 0);
    pb_ref(&mut tile_entry, 2, 405);
    let mut tile_list = Vec::new();
    pb_bytes(&mut tile_list, 1, &tile_entry);
    let mut ds = Vec::new();
    pb_bytes(&mut ds, 3, &tile_list);
    pb_ref(&mut ds, 4, 402);
    pb_ref(&mut ds, 6, 401);
    let mut tm = Vec::new();
    pb_bytes(&mut tm, 4, &ds);
    pb_varint(&mut tm, 6, 1);
    pb_varint(&mut tm, 7, 2);
    let mut ti = Vec::new();
    pb_drawable(&mut ti, 1, 40.0, 40.0, 300.0, 80.0, 0.0, 0);
    pb_ref(&mut ti, 2, 400);

    // 2) Граница абзаца с экстремальным сдвигом (1e9 / -1e9) и толщиной обводки (1e9) → зажато в 0..200.
    let make_para_style = |dx: f32, sw: f32| {
        let mut st = Vec::new();
        pb_color_rgb(&mut st, 1, 0.0, 0.0, 0.0, 1.0);
        pb_f32(&mut st, 2, sw);
        let mut pt = Vec::new();
        pb_f32(&mut pt, 1, dx);
        pb_f32(&mut pt, 2, dx);
        let mut pp = Vec::new();
        pb_bytes(&mut pp, 17, &pt);
        pb_bytes(&mut pp, 32, &st);
        pb_varint(&mut pp, 45, 15);
        let mut ps = Vec::new();
        pb_bytes(&mut ps, 1, &[]);
        pb_bytes(&mut ps, 12, &pp);
        ps
    };
    let ps_hi = make_para_style(1e9, 1e9);
    let ps_lo = make_para_style(-1e9, 2.0);
    let mut para_tbl = Vec::new();
    for (pos, sid) in [(0u64, 510u64), (2u64, 511u64)] {
        let mut e = Vec::new();
        pb_varint(&mut e, 1, pos);
        pb_ref(&mut e, 2, sid);
        pb_bytes(&mut para_tbl, 1, &e);
    }
    let mut storage = Vec::new();
    pb_str(&mut storage, 3, "A\nB");
    pb_bytes(&mut storage, 5, &para_tbl);
    let mut sh_info = Vec::new();
    pb_drawable(&mut sh_info, 1, 40.0, 160.0, 400.0, 120.0, 0.0, 0);
    let mut wp_shape = Vec::new();
    pb_bytes(&mut wp_shape, 1, &sh_info);
    pb_ref(&mut wp_shape, 4, 501);

    let mut sl = Vec::new();
    for id in [301u64, 500] {
        pb_ref(&mut sl, 7, id);
        pb_ref(&mut sl, 42, id);
    }
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(301, 6000, &ti));
    s.extend_from_slice(&iwa_object(400, 6001, &tm));
    s.extend_from_slice(&iwa_object(401, 6005, &fl));
    s.extend_from_slice(&iwa_object(402, 6005, &str_tbl));
    s.extend_from_slice(&iwa_object(405, 6002, &tile));
    s.extend_from_slice(&iwa_object(500, 2011, &wp_shape));
    s.extend_from_slice(&iwa_object(501, 2001, &storage));
    s.extend_from_slice(&iwa_object(510, 2022, &ps_hi));
    s.extend_from_slice(&iwa_object(511, 2022, &ps_lo));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, report) = import_keynote(&z).unwrap();
    let objs = &imported.presentation.slides[0].objects;
    let ObjectContent::Table(t) = &objs[0].content else { panic!("expected table") };
    assert_eq!(t.rows[0].cells[0].raw_text(), "кэш1");
    assert_eq!(t.rows[0].cells[1].raw_text(), "кэш2");
    assert!(report.skipped.iter().any(|m| m.contains("часть формул таблицы Keynote не поддерживается")));

    let ObjectContent::Text(tc) = &objs[1].content else { panic!("expected text") };
    let b0 = tc.text.body.paragraphs[0].style.border.as_ref().expect("b0");
    let b1 = tc.text.body.paragraphs[1].style.border.as_ref().expect("b1");
    assert!((b0.offset - 200.0).abs() < 1e-3, "верхний предел сдвига 200 пт: {}", b0.offset);
    assert!((b0.stroke.width - 200.0).abs() < 1e-3, "верхний предел толщины 200 пт: {}", b0.stroke.width);
    assert!(b1.offset.abs() < 1e-3, "нижний предел сдвига 0 пт: {}", b1.offset);
}

#[test]
fn keynote_formula_verified_keynote145_function_codes_sum_average_if_min_max_count() {
    use mk_model::ObjectContent;

    // Коды функций сверены на живых `.key` файлах Keynote 14.5 (замер 02.12):
    // 15 = AVERAGE, 30 = COUNT, 62 = IF (с узлами thunk 34/35 вокруг веток), 84 = MAX, 88 = MIN, 168 = SUM.
    fn ast_node(nodes: &mut Vec<u8>, body: &[u8]) {
        pb_bytes(nodes, 1, body);
    }
    fn ast_int(v: u64) -> Vec<u8> {
        let mut n = Vec::new();
        pb_varint(&mut n, 1, 17);
        pb_varint(&mut n, 42, v);
        pb_varint(&mut n, 43, 0x3040_0000_0000_0000);
        n
    }
    fn ast_op(op: u64) -> Vec<u8> {
        let mut n = Vec::new();
        pb_varint(&mut n, 1, op);
        n
    }
    fn ast_fn(idx: u64, argc: u64) -> Vec<u8> {
        let mut n = Vec::new();
        pb_varint(&mut n, 1, 16);
        pb_varint(&mut n, 2, idx);
        pb_varint(&mut n, 3, argc);
        n
    }
    fn ast_tract_rel(c0: i32, c1: i32, r0: i32, r1: i32) -> Vec<u8> {
        let mut rc = Vec::new();
        pb_varint(&mut rc, 1, c0 as u32 as u64);
        pb_varint(&mut rc, 2, c1 as u32 as u64);
        let mut rr = Vec::new();
        pb_varint(&mut rr, 1, r0 as u32 as u64);
        pb_varint(&mut rr, 2, r1 as u32 as u64);
        let mut tr = Vec::new();
        pb_bytes(&mut tr, 1, &rc);
        pb_bytes(&mut tr, 2, &rr);
        let mut n = Vec::new();
        pb_varint(&mut n, 1, 67);
        pb_bytes(&mut n, 40, &tr);
        n
    }
    fn zigzag(v: i32) -> u64 {
        (((v << 1) ^ (v >> 31)) as u32) as u64
    }
    fn ast_rel_cell(dc: i32, dr: i32) -> Vec<u8> {
        let mut cm = Vec::new();
        pb_varint(&mut cm, 1, zigzag(dc));
        pb_varint(&mut cm, 2, 0);
        let mut rm = Vec::new();
        pb_varint(&mut rm, 1, zigzag(dr));
        pb_varint(&mut rm, 2, 0);
        let mut n = Vec::new();
        pb_varint(&mut n, 1, 36);
        pb_bytes(&mut n, 26, &cm);
        pb_bytes(&mut n, 27, &rm);
        n
    }
    fn wrap_formula(nodes: &[u8]) -> Vec<u8> {
        let mut f = Vec::new();
        pb_bytes(&mut f, 1, nodes);
        f
    }

    // В строке 2 (индекс 2) над колонкой A (индекс 0: A1=1500, A2=2500):
    // B1 (0,1): =SUM(A1:A2) -> 4000 (idx 168)
    // B2 (1,1): =AVERAGE(A1:A2) -> 2000 (idx 15)
    // B3 (2,1): =MIN(A1:A2) -> 1500 (idx 88)
    // C1 (0,2): =MAX(A1:A2) -> 2500 (idx 84)
    // C2 (1,2): =COUNT(A1:A2) -> 2 (idx 30)
    // C3 (2,2): =IF(A1>1000,1,0) -> 1 (idx 62 с узлами thunk 34/35 как в живом Keynote 14.5)
    let make_range_fn = |dc: i32, dr0: i32, dr1: i32, idx: u64| {
        let mut ns = Vec::new();
        ast_node(&mut ns, &ast_tract_rel(dc, dc, dr0, dr1));
        ast_node(&mut ns, &ast_fn(idx, 1));
        wrap_formula(&ns)
    };
    let f_sum = make_range_fn(-1, 0, 1, 168);
    let f_avg = make_range_fn(-1, -1, 0, 15);
    let f_min = make_range_fn(-1, -2, -1, 88);
    let f_max = make_range_fn(-2, 0, 1, 84);
    let f_cnt = make_range_fn(-2, -1, 0, 30);
    let mut if_ns = Vec::new();
    ast_node(&mut if_ns, &ast_rel_cell(-2, -2)); // A1
    ast_node(&mut if_ns, &ast_int(1000));
    ast_node(&mut if_ns, &ast_op(7));  // >
    ast_node(&mut if_ns, &ast_op(34)); // BEGIN_THUNK_NODE
    ast_node(&mut if_ns, &ast_int(1));
    ast_node(&mut if_ns, &ast_op(35)); // END_THUNK_NODE
    ast_node(&mut if_ns, &ast_op(34)); // BEGIN_THUNK_NODE
    ast_node(&mut if_ns, &ast_int(0));
    ast_node(&mut if_ns, &ast_op(35)); // END_THUNK_NODE
    ast_node(&mut if_ns, &ast_fn(62, 3));
    let f_if = wrap_formula(&if_ns);

    let mut fl = Vec::new();
    pb_varint(&mut fl, 1, 3);
    for (k, fm) in [(1u64, &f_sum), (2, &f_avg), (3, &f_min), (4, &f_max), (5, &f_cnt), (6, &f_if)] {
        let mut e = Vec::new();
        pb_varint(&mut e, 1, k);
        pb_varint(&mut e, 2, 1);
        pb_bytes(&mut e, 5, fm);
        pb_bytes(&mut fl, 3, &e);
    }

    let make_v5_num = |val: f64, fid: Option<u32>| {
        let mut cell = vec![5u8, 2u8, 0, 0, 0, 0, 0, 0];
        let mut mask: u32 = 1 << 1;
        if fid.is_some() { mask |= 1 << 9; }
        cell.extend_from_slice(&mask.to_le_bytes());
        cell.extend_from_slice(&val.to_le_bytes());
        if let Some(f) = fid { cell.extend_from_slice(&f.to_le_bytes()); }
        cell
    };
    let make_row = |row_idx: u64, cells: &[Vec<u8>]| {
        let mut buf = Vec::new();
        let mut offs = Vec::new();
        for c in cells {
            offs.extend_from_slice(&(buf.len() as u16).to_le_bytes());
            buf.extend_from_slice(c);
        }
        let mut ri = Vec::new();
        pb_varint(&mut ri, 1, row_idx);
        pb_varint(&mut ri, 2, cells.len() as u64);
        pb_bytes(&mut ri, 6, &buf);
        pb_bytes(&mut ri, 7, &offs);
        ri
    };
    let mut tile = Vec::new();
    pb_varint(&mut tile, 1, 3);
    pb_bytes(&mut tile, 5, &make_row(0, &[make_v5_num(1500.0, None), make_v5_num(4000.0, Some(1)), make_v5_num(2500.0, Some(4))]));
    pb_bytes(&mut tile, 5, &make_row(1, &[make_v5_num(2500.0, None), make_v5_num(2000.0, Some(2)), make_v5_num(2.0, Some(5))]));
    pb_bytes(&mut tile, 5, &make_row(2, &[make_v5_num(0.0, None), make_v5_num(1500.0, Some(3)), make_v5_num(1.0, Some(6))]));

    let mut ts_entry = Vec::new();
    pb_varint(&mut ts_entry, 1, 0);
    pb_ref(&mut ts_entry, 2, 405);
    let mut tile_st = Vec::new();
    pb_bytes(&mut tile_st, 1, &ts_entry);
    let mut ds = Vec::new();
    pb_bytes(&mut ds, 3, &tile_st);
    pb_ref(&mut ds, 6, 401);
    let mut tm = Vec::new();
    pb_bytes(&mut tm, 4, &ds);
    pb_varint(&mut tm, 6, 3);
    pb_varint(&mut tm, 7, 3);
    let mut ti = Vec::new();
    pb_drawable(&mut ti, 1, 40.0, 40.0, 400.0, 150.0, 0.0, 0);
    pb_ref(&mut ti, 2, 400);

    let mut sl = Vec::new();
    pb_ref(&mut sl, 7, 301);
    pb_ref(&mut sl, 42, 301);
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    let mut s = Vec::new();
    s.extend_from_slice(&iwa_object(1, 1, &doc));
    s.extend_from_slice(&iwa_object(2, 2, &show));
    s.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    s.extend_from_slice(&iwa_object(100, 5, &sl));
    s.extend_from_slice(&iwa_object(301, 6000, &ti));
    s.extend_from_slice(&iwa_object(400, 6001, &tm));
    s.extend_from_slice(&iwa_object(401, 6005, &fl));
    s.extend_from_slice(&iwa_object(405, 6002, &tile));

    let z = zip_files(&[("Index/Document.iwa", &pack_iwa(&s))]);
    let (imported, report) = import_keynote(&z).unwrap();
    assert!(report.skipped.is_empty(), "все 6 функций должны импортироваться чисто: {:?}", report.skipped);
    let ObjectContent::Table(t) = &imported.presentation.slides[0].objects[0].content else {
        panic!("expected table");
    };
    assert_eq!(t.rows[0].cells[1].raw_text(), "=SUM(A1:A2)");
    assert_eq!(t.rows[1].cells[1].raw_text(), "=AVERAGE(A1:A2)");
    assert_eq!(t.rows[2].cells[1].raw_text(), "=MIN(A1:A2)");
    assert_eq!(t.rows[0].cells[2].raw_text(), "=MAX(A1:A2)");
    assert_eq!(t.rows[1].cells[2].raw_text(), "=COUNT(A1:A2)");
    assert_eq!(t.rows[2].cells[2].raw_text(), "=IF(A1>1000;1;0)");
    assert_eq!(t.value_text(0, 1), "4000");
    assert_eq!(t.value_text(1, 1), "2000");
    assert_eq!(t.value_text(2, 1), "1500");
    assert_eq!(t.value_text(0, 2), "2500");
    assert_eq!(t.value_text(1, 2), "2");
    assert_eq!(t.value_text(2, 2), "1");
}

#[test]
fn password_protected_key_zip_index_zip_package_and_errors() {
    use mk_interop::keynote::encrypt_keynote_zip_for_test;
    use mk_interop::{import_keynote_path_with_password, import_keynote_with_password};

    // Минимальный .key с текстом на слайде и картинкой Data/data-1.png (как сохраняет Keynote 14.5).
    let png_bytes = make_tiny_png();
    let mut di = Vec::new();
    pb_varint(&mut di, 1, 77);
    pb_str(&mut di, 3, "photo.png");
    pb_str(&mut di, 4, "data-77.png");
    let mut meta = Vec::new();
    pb_bytes(&mut meta, 4, &di);

    let mut img_info = Vec::new();
    pb_drawable(&mut img_info, 1, 100.0, 100.0, 200.0, 200.0, 0.0, 3);
    let mut data_ref = Vec::new();
    pb_varint(&mut data_ref, 1, 77);
    pb_bytes(&mut img_info, 11, &data_ref);

    let mut storage = Vec::new();
    pb_str(&mut storage, 3, "Секретный слайд");
    let mut tsd_shape = Vec::new();
    pb_drawable(&mut tsd_shape, 1, 100.0, 360.0, 500.0, 80.0, 0.0, 3);
    let mut shape = Vec::new();
    pb_bytes(&mut shape, 1, &tsd_shape);
    pb_ref(&mut shape, 4, 201);

    let mut doc_stream = Vec::new();
    let sl = make_slide(None, &[300, 301], None, &[]);
    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_bytes(&mut show, 3, &tree);

    doc_stream.extend_from_slice(&iwa_object(1, 1, &doc));
    doc_stream.extend_from_slice(&iwa_object(2, 2, &show));
    doc_stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    doc_stream.extend_from_slice(&iwa_object(100, 5, &sl));
    doc_stream.extend_from_slice(&iwa_object(201, 2001, &storage));
    doc_stream.extend_from_slice(&iwa_object(300, 3005, &img_info));
    doc_stream.extend_from_slice(&iwa_object(301, 2011, &shape));
    let meta_stream = iwa_object(999, 11006, &meta);

    let plain_zip = zip_files(&[
        ("Index/Document.iwa", &pack_iwa(&doc_stream)),
        ("Index/Metadata.iwa", &pack_iwa(&meta_stream)),
        ("Data/data-77.png", &png_bytes),
    ]);

    const NO_PASSWORD_CARRIED: &str =
        "Пароль не перенесён: документ открыт без защиты. Задайте пароль заново (Файл › Задать пароль)";

    // Обычный (незашифрованный) .key НЕ содержит предупреждения о пароле.
    let (_, plain_report) = import_keynote(&plain_zip).expect("обычный .key");
    assert!(
        !plain_report.skipped.iter().any(|s| s == NO_PASSWORD_CARRIED),
        "у обычного .key не должно быть строки про пароль: {:?}",
        plain_report.skipped
    );

    // 1) Одиночный ZIP Keynote 14.5 с IV[0] == 0x00 (проверяем, что 0x00 в IV не сбивает расшифровку).
    let enc_zip = encrypt_keynote_zip_for_test(&plain_zip, "test123", Some("тест"), 0x00);
    assert!(matches!(
        import_keynote_with_password(&enc_zip, None),
        Err(InteropError::PasswordRequired { hint: Some(ref h) }) if h == "тест"
    ));
    assert!(matches!(
        import_keynote_with_password(&enc_zip, Some("wrong")),
        Err(InteropError::WrongPassword { hint: Some(ref h) }) if h == "тест"
    ));
    let (imported, enc_report) = import_keynote_with_password(&enc_zip, Some("test123")).expect("расшифровка ZIP");
    assert!(
        enc_report.skipped.iter().any(|s| s == NO_PASSWORD_CARRIED),
        "у защищённого .key должна быть строка про неперенесённый пароль: {:?}",
        enc_report.skipped
    );
    assert_eq!(imported.presentation.slides.len(), 1);
    assert_eq!(imported.presentation.slides[0].objects.len(), 2);
    assert!(
        imported.media.iter().any(|entry| entry.bytes.starts_with(b"\x89PNG\r\n\x1a\n")),
        "картинка Data/data-1.png должна расшифроваться в валидный PNG"
    );

    // 2) Формат с вложенным зашифрованным Index.zip.
    let inner_index_zip = zip_files(&[
        ("Document.iwa", &pack_iwa(&doc_stream)),
        ("Metadata.iwa", &pack_iwa(&meta_stream)),
    ]);
    let nested_plain = zip_files(&[
        ("Index.zip", &inner_index_zip),
        ("Data/data-77.png", &png_bytes),
    ]);
    let enc_nested = encrypt_keynote_zip_for_test(&nested_plain, "test123", Some("архив"), 0x77);
    assert!(matches!(
        import_keynote_with_password(&enc_nested, None),
        Err(InteropError::PasswordRequired { hint: Some(ref h) }) if h == "архив"
    ));
    let (imp_nested, _) = import_keynote_with_password(&enc_nested, Some("test123")).expect("расшифровка Index.zip");
    assert_eq!(imp_nested.presentation.slides[0].objects.len(), 2);

    // 3) Пакет-папка macOS (.key/).
    let dir = tempfile::tempdir().unwrap();
    let pkg = dir.path().join("secret.key");
    std::fs::create_dir_all(pkg.join("Index")).unwrap();
    std::fs::create_dir_all(pkg.join("Data")).unwrap();
    let mut zin = zip::ZipArchive::new(std::io::Cursor::new(&enc_zip)).unwrap();
    for i in 0..zin.len() {
        let mut e = zin.by_index(i).unwrap();
        let target = pkg.join(e.name().unwrap().as_ref());
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let mut buf = Vec::new();
        std::io::Read::read_to_end(&mut e, &mut buf).unwrap();
        std::fs::write(&target, &buf).unwrap();
    }
    assert!(matches!(
        import_keynote_path_with_password(&pkg, None),
        Err(InteropError::PasswordRequired { hint: Some(ref h) }) if h == "тест"
    ));
    assert!(matches!(
        import_keynote_path_with_password(&pkg, Some("bad")),
        Err(InteropError::WrongPassword { hint: Some(ref h) }) if h == "тест"
    ));
    let (imp_pkg, pkg_report) = import_keynote_path_with_password(&pkg, Some("test123")).expect("расшифровка пакета");
    assert_eq!(imp_pkg.presentation.slides[0].objects.len(), 2);
    assert!(pkg_report.skipped.iter().any(|s| s == NO_PASSWORD_CARRIED));

    // Битый (broken.png) и усечённый (truncated.png, <52 байт) потоки Data/* не попадают в медиатеку
    // и дают строки «не удалось расшифровать» в отчёте без паники.
    std::fs::write(pkg.join("Data").join("broken.png"), &[0xABu8; 64]).unwrap();
    std::fs::write(pkg.join("Data").join("truncated.png"), &[0xCDu8; 20]).unwrap();
    let (imp_broken, broken_report) = import_keynote_path_with_password(&pkg, Some("test123")).expect("импорт с битым/усечённым медиа");
    assert!(
        !imp_broken.media.iter().any(|e| e.bytes.as_ref() == [0xABu8; 64].as_slice() || e.bytes.as_ref() == [0xCDu8; 20].as_slice()),
        "сырой шифротекст не должен попадать в медиатеку"
    );
    assert!(
        broken_report.skipped.iter().any(|s| s.contains("broken.png") && s.contains("не удалось расшифровать")),
        "пропуск битого Data/* должен содержать «не удалось расшифровать»: {:?}",
        broken_report.skipped
    );
    assert!(
        broken_report.skipped.iter().any(|s| s.contains("truncated.png") && s.contains("не удалось расшифровать")),
        "пропуск усечённого Data/* должен содержать «не удалось расшифровать»: {:?}",
        broken_report.skipped
    );

    // Подсказка из 500 символов с переносами обрезается до 100 символов + «…» без переносов.
    let long_hint = (0..50).map(|i| format!("подсказка{i:02}\n")).collect::<String>();
    assert!(long_hint.chars().count() >= 500);
    let enc_long_hint = encrypt_keynote_zip_for_test(&plain_zip, "test123", Some(&long_hint), 0x12);
    match import_keynote_with_password(&enc_long_hint, None) {
        Err(InteropError::PasswordRequired { hint: Some(h) }) => {
            assert_eq!(h.chars().count(), 101);
            assert!(h.ends_with('…'));
            assert!(!h.contains('\n') && !h.contains('\r'));
        }
        other => panic!("ожидали PasswordRequired с обрезанной подсказкой, получили {other:?}"),
    }

    // Идентификатор связки ключей совпадает для ZIP и пакета с тем же .iwpv2, а у обычного .key — None.
    let zip_path = dir.path().join("secret_zip.key");
    let plain_path = dir.path().join("plain.key");
    std::fs::write(&zip_path, &enc_zip).unwrap();
    std::fs::write(&plain_path, &plain_zip).unwrap();
    let id_zip = mk_interop::keynote_keychain_id(&zip_path);
    let id_pkg = mk_interop::keynote_keychain_id(&pkg);
    assert!(id_zip.as_deref().is_some_and(|s| s.starts_with("key-") && s.len() == 36));
    assert_eq!(id_zip, id_pkg);
    assert_eq!(mk_interop::keynote_keychain_id(&plain_path), None);

    // 4) Битый .iwpv2 (короткий / неверная версия / 0 итераций) → BadFile без паники.
    let bad_short = zip_files(&[(".iwpv2", b"too short"), ("Index/Document.iwa", b"xxxx")]);
    assert!(matches!(import_keynote_with_password(&bad_short, Some("test123")), Err(InteropError::BadFile(_))));
    let mut bad_ver = vec![0u8; 104];
    bad_ver[0] = 99;
    bad_ver[2] = 1;
    bad_ver[4] = 10;
    let bad_ver_zip = zip_files(&[(".iwpv2", &bad_ver), ("Index/Document.iwa", b"xxxx")]);
    assert!(matches!(import_keynote_with_password(&bad_ver_zip, Some("test123")), Err(InteropError::BadFile(_))));
}

/// Свои направляющие Keynote 14.5: `KN.SlideArchive.userDefinedGuideStorage` (поле 36) →
/// `TSD.GuideStorageArchive` (тип 3047) со списком `userDefinedGuides` (поле 1: тип 0 — горизонтальная,
/// 1 — вертикальная; поле 2 — место в пунктах). Так же у шаблона-макета. Вид — `KN.UIStateArchive`
/// (тип 3): `show_slide_guides` (16), `show_template_guides` (17).
fn guide_storage(guides: &[(u64, f32)]) -> Vec<u8> {
    let mut p = Vec::new();
    for &(kind, position) in guides {
        let mut g = Vec::new();
        pb_varint(&mut g, 1, kind);
        pb_f32(&mut g, 2, position);
        pb_bytes(&mut p, 1, &g);
    }
    p
}

fn key_with_guides(ui_state: Option<&[(u32, u64)]>, slide_guides: &[(u64, f32)]) -> Vec<u8> {
    let mut template = Vec::new();
    pb_str(&mut template, 10, "Пустой");
    pb_ref(&mut template, 36, 601);
    let mut slide = make_slide(None, &[], None, &[]);
    pb_ref(&mut slide, 17, 500);
    pb_ref(&mut slide, 36, 600);

    let mut doc = Vec::new();
    pb_ref(&mut doc, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show = Vec::new();
    pb_ref(&mut show, 2, 50); // theme
    pb_bytes(&mut show, 3, &tree);
    let mut theme = Vec::new();
    pb_ref(&mut theme, 2, 500); // templates

    let mut stream = Vec::new();
    stream.extend_from_slice(&iwa_object(1, 1, &doc));
    stream.extend_from_slice(&iwa_object(2, 2, &show));
    stream.extend_from_slice(&iwa_object(50, 10, &theme));
    stream.extend_from_slice(&iwa_object(10, 4, &make_slide_node(100, false, 1)));
    stream.extend_from_slice(&iwa_object(500, 5, &template));
    stream.extend_from_slice(&iwa_object(100, 5, &slide));
    stream.extend_from_slice(&iwa_object(600, 3047, &guide_storage(slide_guides)));
    stream.extend_from_slice(&iwa_object(601, 3047, &guide_storage(&[(1, 960.0)])));
    if let Some(fields) = ui_state {
        let mut ui = Vec::new();
        for &(f, v) in fields {
            pb_varint(&mut ui, f, v);
        }
        stream.extend_from_slice(&iwa_object(3, 3, &ui));
    }
    zip_files(&[("Index/Document.iwa", &pack_iwa(&stream))])
}

#[test]
fn imports_own_guides_of_slides_and_layouts_and_their_view_flags() {
    use mk_model::{GuideAxis, SlideGuide};

    let key = key_with_guides(Some(&[(16, 0), (17, 1)]), &[(1, 701.0), (0, 329.5)]);
    let (doc, report) = import_keynote(&key).unwrap();
    let p = &doc.presentation;
    assert_eq!(
        p.slides[0].guides,
        vec![
            SlideGuide { axis: GuideAxis::Vertical, position: 701.0 },
            SlideGuide { axis: GuideAxis::Horizontal, position: 329.5 },
        ]
    );
    let layout = p.theme.layout(&p.slides[0].layout).expect("макет слайда");
    assert_eq!(layout.guides, vec![SlideGuide { axis: GuideAxis::Vertical, position: 960.0 }]);
    // «Скрыть направляющие» и «Показать направляющие на макете слайда» — как оставили в Keynote.
    assert!(p.view.guides_hidden);
    assert!(p.view.layout_guides_shown);
    assert!(!report.skipped.join("\n").contains("направляющ"), "{:?}", report.skipped);
}

#[test]
fn guides_view_flags_default_to_keynote_new_document_and_bad_positions_are_dropped() {
    let key = key_with_guides(None, &[(1, f32::NAN), (1, f32::INFINITY), (0, 100.0)]);
    let (doc, _) = import_keynote(&key).unwrap();
    let p = &doc.presentation;
    assert_eq!(p.slides[0].guides.len(), 1);
    assert_eq!(p.slides[0].guides[0].position, 100.0);
    // Без записанного вида — как у нового документа Keynote: свои видны, макета — нет.
    assert!(!p.view.guides_hidden);
    assert!(!p.view.layout_guides_shown);
}
