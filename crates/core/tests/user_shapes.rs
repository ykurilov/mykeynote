//! «Мои фигуры», как у Keynote: личная библиотека фигур программы, а не документа.
//! Сохранённая фигура есть в любом документе; вставленная живёт в документе как обычная,
//! поэтому файл открывается и без библиотеки.
use std::sync::Arc;

use mk_core::*;
use mk_model::*;

fn workspace(folder: &std::path::Path) -> Arc<Workspace> {
    let ws = Workspace::new();
    ws.set_shapes_folder(Some(folder.to_path_buf()));
    ws
}

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn first_slide(ws: &Workspace, doc: &DocId) -> SlideId {
    ws.read(doc, |s| s.presentation().slides[0].id.clone()).unwrap()
}

fn insert(ws: &Workspace, doc: &DocId, slide: &SlideId, o: SlideObject) -> ObjectId {
    let id = o.id.clone();
    ws.execute(doc, Command::InsertObjects { slide: slide.clone(), objects: vec![o], index: None }, &user()).unwrap();
    id
}

fn object(ws: &Workspace, doc: &DocId, slide: &SlideId, id: &ObjectId) -> SlideObject {
    ws.read(doc, |s| s.presentation().slide(slide).unwrap().object(id).unwrap().clone()).unwrap()
}

/// Красная звезда 300×200 с синей обводкой, тенью и полупрозрачностью.
fn styled_star() -> SlideObject {
    let mut o = SlideObject::shape(Frame::new(40.0, 60.0, 300.0, 200.0), ShapeGeometry::Star { points: 6, inner_ratio: 0.5 }, Fill::solid(Color::rgb(200, 10, 10)));
    if let ObjectContent::Shape(s) = &mut o.content {
        s.stroke = Some(Stroke { color: Color::rgb(0, 0, 200), width: 4.0, dash: DashStyle::Dash });
    }
    o.shadow = Some(Shadow::drop(Color::rgb(0, 0, 0), 3.0, 4.0, 6.0));
    o.opacity = 0.5;
    o
}

fn look(o: &SlideObject) -> (ObjectContent, Option<Shadow>, f64, f64, f64) {
    (o.content.clone(), o.shadow.clone(), o.opacity, o.frame.width, o.frame.height)
}

#[test]
fn saved_shape_is_in_every_document_and_inserts_with_its_look_in_the_middle_of_the_slide() {
    let dir = tempfile::tempdir().unwrap();
    let ws = workspace(dir.path());
    let doc = ws.create_document(None);
    let slide = first_slide(&ws, &doc);
    let star = insert(&ws, &doc, &slide, styled_star());
    assert!(ws.user_shapes().is_empty());
    let saved = ws.save_user_shape(&doc, &slide, &star, Some("Звезда отчёта")).unwrap();
    assert_eq!(saved.name, "Звезда отчёта");

    // Другой запуск программы, другой документ — фигура на месте.
    let ws2 = workspace(dir.path());
    assert_eq!(ws2.user_shapes().iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Звезда отчёта"]);
    let other = ws2.create_document(None);
    let other_slide = first_slide(&ws2, &other);
    let placed = ws2.insert_user_shape(&other, &other_slide, &saved.id, &user()).unwrap();
    let o = object(&ws2, &other, &other_slide, &placed);
    assert_ne!(placed, star, "у вставленной фигуры свой id");
    assert_eq!(look(&o), look(&styled_star()), "вид и размер как у сохранённой");
    let size = ws2.read(&other, |s| s.presentation().slide_size).unwrap();
    assert_eq!((o.frame.x + o.frame.width / 2.0, o.frame.y + o.frame.height / 2.0), (size.width / 2.0, size.height / 2.0), "посередине слайда");
    ws2.undo(&other, Origin::User).unwrap();
    assert!(ws2.read(&other, |s| s.presentation().slide(&other_slide).unwrap().object(&placed).is_none()).unwrap(), "вставка отменяется одним шагом");
}

#[test]
fn inserted_shape_with_a_picture_fill_lives_in_the_document_without_the_library() {
    let dir = tempfile::tempdir().unwrap();
    let ws = workspace(dir.path());
    let doc = ws.create_document(None);
    let slide = first_slide(&ws, &doc);
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(4, 4, image::Rgb([10, 200, 10])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let info = ws.add_media(&doc, png.into_inner()).unwrap();
    let pictured = SlideObject::shape(Frame::new(0.0, 0.0, 120.0, 80.0), ShapeGeometry::Ellipse, Fill::Image { media: info.id.clone(), fit: ImageFit::Cover, scale: None, tint: None });
    let id = insert(&ws, &doc, &slide, pictured);
    let saved = ws.save_user_shape(&doc, &slide, &id, Some("Овал с картинкой")).unwrap();

    let ws2 = workspace(dir.path());
    let other = ws2.create_document(None);
    let other_slide = first_slide(&ws2, &other);
    let placed = ws2.insert_user_shape(&other, &other_slide, &saved.id, &user()).unwrap();
    ws2.delete_user_shape(&saved.id).unwrap();
    assert!(ws2.user_shapes().is_empty());
    let fill_media = match &object(&ws2, &other, &other_slide, &placed).content {
        ObjectContent::Shape(s) => match &s.fill {
            Fill::Image { media, .. } => media.clone(),
            f => panic!("заливка не картинка: {f:?}"),
        },
        c => panic!("не фигура: {c:?}"),
    };
    assert_eq!(fill_media, info.id);
    assert!(ws2.read(&other, |s| s.document().media.get(&info.id).is_some()).unwrap(), "картинка заливки вошла в документ");
}

#[test]
fn rename_and_delete_change_only_the_library() {
    let dir = tempfile::tempdir().unwrap();
    let ws = workspace(dir.path());
    let doc = ws.create_document(None);
    let slide = first_slide(&ws, &doc);
    let star = insert(&ws, &doc, &slide, styled_star());
    let a = ws.save_user_shape(&doc, &slide, &star, Some("А")).unwrap();
    let b = ws.save_user_shape(&doc, &slide, &star, Some("Б")).unwrap();
    assert_ne!(a.id, b.id, "одна фигура дважды — две записи");
    let renamed = ws.rename_user_shape(&a.id, "Новое имя").unwrap();
    assert_eq!(renamed.id, a.id);
    ws.delete_user_shape(&b.id).unwrap();
    assert_eq!(workspace(dir.path()).user_shapes().iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Новое имя"]);
    assert!(ws.delete_user_shape(&b.id).is_err(), "нет такой фигуры");
    assert!(ws.rename_user_shape("нет", "x").is_err());
    assert!(ws.read(&doc, |s| s.presentation().slide(&slide).unwrap().object(&star).is_some()).unwrap(), "фигура на слайде остаётся");
}

#[test]
fn only_shapes_go_to_my_shapes() {
    let dir = tempfile::tempdir().unwrap();
    let ws = workspace(dir.path());
    let doc = ws.create_document(None);
    let slide = first_slide(&ws, &doc);
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(2, 2, image::Rgb([1, 2, 3])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let info = ws.add_media(&doc, png.into_inner()).unwrap();
    let picture = insert(&ws, &doc, &slide, SlideObject::image(Frame::new(0.0, 0.0, 20.0, 20.0), info.id));
    assert!(ws.save_user_shape(&doc, &slide, &picture, None).is_err());
    assert!(ws.user_shapes().is_empty());
}

#[test]
fn without_a_folder_there_is_no_library() {
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let slide = first_slide(&ws, &doc);
    let star = insert(&ws, &doc, &slide, styled_star());
    assert!(ws.user_shapes().is_empty());
    assert!(ws.save_user_shape(&doc, &slide, &star, None).is_err());
}

#[test]
fn saves_at_the_same_time_are_all_kept() {
    // Окно и агент сохраняют подряд: каждый читает и переписывает shapes.json — ни одна фигура не теряется.
    let dir = tempfile::tempdir().unwrap();
    let ws = workspace(dir.path());
    let doc = ws.create_document(None);
    let slide = first_slide(&ws, &doc);
    let star = insert(&ws, &doc, &slide, styled_star());
    let object = object(&ws, &doc, &slide, &star);
    std::thread::scope(|s| {
        for t in 0..8 {
            let other = workspace(dir.path());
            let object = object.clone();
            s.spawn(move || {
                for i in 0..10 {
                    other.add_user_shape(&object, &[], Some(&format!("{t}-{i}"))).unwrap();
                }
            });
        }
    });
    assert_eq!(ws.user_shapes().len(), 80);
}

#[test]
fn a_damaged_list_is_set_aside_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let ws = workspace(dir.path());
    std::fs::write(dir.path().join("shapes.json"), b"{\"shapes\": [ oops").unwrap();
    assert!(ws.user_shapes().is_empty());
    let doc = ws.create_document(None);
    let slide = first_slide(&ws, &doc);
    let star = insert(&ws, &doc, &slide, styled_star());
    ws.save_user_shape(&doc, &slide, &star, Some("Новая")).unwrap();
    assert_eq!(ws.user_shapes().iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Новая"]);
    let kept: Vec<_> = std::fs::read_dir(dir.path()).unwrap().filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().starts_with("shapes.json.broken")).collect();
    assert_eq!(kept.len(), 1, "испорченный список отложен рядом");
    assert_eq!(std::fs::read(kept[0].path()).unwrap(), b"{\"shapes\": [ oops", "и не тронут");
}

#[test]
fn the_library_has_limits_with_clear_errors() {
    let dir = tempfile::tempdir().unwrap();
    let ws = workspace(dir.path());
    let doc = ws.create_document(None);
    let slide = first_slide(&ws, &doc);
    let star = insert(&ws, &doc, &slide, styled_star());
    let long = "я".repeat(user_shapes::MAX_SHAPE_NAME_CHARS + 1);
    let err = ws.save_user_shape(&doc, &slide, &star, Some(&long)).unwrap_err().to_string();
    assert!(err.contains("имя"), "{err}");
    let saved = ws.save_user_shape(&doc, &slide, &star, Some("А")).unwrap();
    assert!(ws.rename_user_shape(&saved.id, &long).is_err());

    // Полная библиотека: список из MAX_USER_SHAPES записей.
    let path = dir.path().join("shapes.json");
    let mut list: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let one = list["shapes"][0].clone();
    list["shapes"] = serde_json::Value::Array((0..user_shapes::MAX_USER_SHAPES).map(|i| { let mut s = one.clone(); s["id"] = format!("u{i}").into(); s }).collect());
    std::fs::write(&path, serde_json::to_vec(&list).unwrap()).unwrap();
    let err = ws.save_user_shape(&doc, &slide, &star, None).unwrap_err().to_string();
    assert!(err.contains("полна"), "{err}");
    assert_eq!(ws.user_shapes().len(), user_shapes::MAX_USER_SHAPES);
}

#[test]
fn too_big_fill_pictures_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let ws = workspace(dir.path());
    let doc = ws.create_document(None);
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(2, 2, image::Rgb([1, 2, 3])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let info = ws.add_media(&doc, png.into_inner()).unwrap();
    let pictured = SlideObject::shape(Frame::new(0.0, 0.0, 120.0, 80.0), ShapeGeometry::Ellipse, Fill::Image { media: info.id.clone(), fit: ImageFit::Cover, scale: None, tint: None });
    let huge = MediaEntry::new(info, vec![0u8; user_shapes::MAX_SHAPE_MEDIA_BYTES + 1].into());
    let err = ws.add_user_shape(&pictured, &[huge], Some("Большая")).unwrap_err().to_string();
    assert!(err.contains("картин"), "{err}");
    assert!(ws.user_shapes().is_empty());
    assert!(!dir.path().join("media").read_dir().map(|mut d| d.next().is_some()).unwrap_or(false), "файл картинки не записан");
}

#[test]
fn fill_pictures_are_written_whole() {
    // Картинка пишется во временный файл и переименовывается: в media/ нет недописанных файлов под именем картинки.
    let dir = tempfile::tempdir().unwrap();
    let ws = workspace(dir.path());
    let doc = ws.create_document(None);
    let slide = first_slide(&ws, &doc);
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(4, 4, image::Rgb([10, 200, 10])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let bytes = png.into_inner();
    let info = ws.add_media(&doc, bytes.clone()).unwrap();
    // Оборванная прежняя запись: под именем картинки лежит обрывок.
    std::fs::create_dir_all(dir.path().join("media")).unwrap();
    std::fs::write(dir.path().join("media").join(info.id.as_str()), &bytes[..3]).unwrap();
    let id = insert(&ws, &doc, &slide, SlideObject::shape(Frame::new(0.0, 0.0, 50.0, 50.0), ShapeGeometry::Ellipse, Fill::Image { media: info.id.clone(), fit: ImageFit::Cover, scale: None, tint: None }));
    ws.save_user_shape(&doc, &slide, &id, None).unwrap();
    assert_eq!(std::fs::read(dir.path().join("media").join(info.id.as_str())).unwrap(), bytes, "обрывок заменён целой картинкой");
    let names: Vec<String> = std::fs::read_dir(dir.path().join("media")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, [info.id.as_str().to_string()], "временных файлов не осталось");
}

#[cfg(unix)]
#[test]
fn removed_shape_keeps_its_picture_until_the_list_is_written() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let ws = workspace(dir.path());
    let doc = ws.create_document(None);
    let slide = first_slide(&ws, &doc);
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(4, 4, image::Rgb([10, 200, 10])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let info = ws.add_media(&doc, png.into_inner()).unwrap();
    let id = insert(&ws, &doc, &slide, SlideObject::shape(Frame::new(0.0, 0.0, 50.0, 50.0), ShapeGeometry::Ellipse, Fill::Image { media: info.id.clone(), fit: ImageFit::Cover, scale: None, tint: None }));
    let saved = ws.save_user_shape(&doc, &slide, &id, None).unwrap();
    let picture = dir.path().join("media").join(info.id.as_str());

    // Список записать нельзя (папка только для чтения), а картинки в media/ удалить можно.
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
    if std::fs::write(dir.path().join("probe"), b"").is_ok() {
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        eprintln!("права не действуют (root) — проверка пропущена");
        return;
    }
    let result = ws.delete_user_shape(&saved.id);
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(result.is_err(), "список не записан — ошибка");
    assert!(picture.exists(), "картинка цела: список по-прежнему на неё ссылается");
    assert_eq!(ws.user_shapes().len(), 1);
}
