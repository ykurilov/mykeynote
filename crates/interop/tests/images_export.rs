//! «Файл › Экспортировать в › Изображения…»: папка картинок слайдов, как у Keynote.
use std::sync::Arc;

use mk_interop::{export_images, ImagesFormat, ImagesOptions, SlideRange};
use mk_model::*;
use mk_render::FontLibrary;
use mk_themes::{default_theme, new_presentation};

fn colored_slide(id: &str, bg: Color) -> Slide {
    let mut s = Slide::new(LayoutId("blank".into()));
    s.id = SlideId(id.into());
    s.background = Some(Fill::solid(bg));
    s.objects = vec![SlideObject::shape(Frame::new(300.0, 200.0, 600.0, 400.0), ShapeGeometry::Rectangle, Fill::solid(Color::WHITE))];
    s
}

fn appear(s: &mut Slide, id: &str) {
    let object = s.objects[0].id.clone();
    s.builds.push(Build {
        id: BuildId(id.into()),
        object,
        phase: BuildPhase::In,
        effect: BuildEffect::Appear,
        trigger: BuildTrigger::OnClick,
        duration_ms: 300,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    });
}

/// Три слайда: красный, зелёный (пропущенный), синий.
fn deck() -> Document {
    let mut p = new_presentation(default_theme());
    let s1 = colored_slide("s1", Color::rgb(220, 30, 30));
    let mut s2 = colored_slide("s2", Color::rgb(30, 200, 30));
    s2.skipped = true;
    let s3 = colored_slide("s3", Color::rgb(30, 30, 220));
    p.slides = vec![Arc::new(s1), Arc::new(s2), Arc::new(s3)];
    Document { presentation: p, media: MediaLibrary::default() }
}

fn names(files: &[std::path::PathBuf]) -> Vec<String> {
    files.iter().map(|f| f.file_name().unwrap().to_string_lossy().into_owned()).collect()
}

#[test]
fn every_shown_slide_becomes_a_numbered_image_of_slide_size_in_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Отчёт");
    let fonts = FontLibrary::bundled_only();
    let done = export_images(&deck(), &fonts, &ImagesOptions::default(), &folder, "Отчёт").unwrap();
    // Пропущенный слайд не выгружается; имена — «Имя.001.jpeg», как у Keynote.
    assert_eq!(names(&done.files), ["Отчёт.001.jpeg", "Отчёт.002.jpeg"]);
    assert_eq!((done.width, done.height), (1920, 1080));
    for f in &done.files {
        assert_eq!(f.parent().unwrap(), folder);
    }
    let first = image::open(&done.files[0]).unwrap().to_rgb8();
    assert_eq!(first.dimensions(), (1920, 1080));
    let corner = first.get_pixel(10, 10);
    assert!(corner[0] > 150 && corner[1] < 90 && corner[2] < 90, "первый — красный слайд: {corner:?}");
    let last = image::open(&done.files[1]).unwrap().to_rgb8();
    let corner = last.get_pixel(10, 10);
    assert!(corner[2] > 150 && corner[0] < 90, "второй — синий слайд: {corner:?}");
}

#[test]
fn range_takes_only_the_chosen_slides() {
    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();
    let options = ImagesOptions { slides: SlideRange::Range { from: 3, to: 3 }, ..Default::default() };
    let done = export_images(&deck(), &fonts, &options, dir.path(), "D").unwrap();
    assert_eq!(done.files.len(), 1);
    let only = image::open(&done.files[0]).unwrap().to_rgb8();
    assert!(only.get_pixel(10, 10)[2] > 150, "слайд 3 — синий");

    let bad = ImagesOptions { slides: SlideRange::Range { from: 2, to: 5 }, ..Default::default() };
    assert!(export_images(&deck(), &fonts, &bad, dir.path(), "D").is_err());
    let skipped_only = ImagesOptions { slides: SlideRange::Range { from: 2, to: 2 }, ..Default::default() };
    assert!(export_images(&deck(), &fonts, &skipped_only, dir.path(), "D").is_err(), "в диапазоне только пропущенный слайд");
}

#[test]
fn each_build_stage_gives_its_own_image() {
    let mut doc = deck();
    let mut s1 = (*doc.presentation.slides[0]).clone();
    appear(&mut s1, "b1");
    doc.presentation.slides[0] = Arc::new(s1);
    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();

    let plain = export_images(&doc, &fonts, &ImagesOptions::default(), &dir.path().join("a"), "D").unwrap();
    assert_eq!(plain.files.len(), 2, "без галочки — одна картинка на слайд");

    // Стадии даёт окно показа (`pdfBuildStages`): до щелчка прямоугольник скрыт, после — виден.
    let rect = doc.presentation.slides[0].objects[0].id.0.clone();
    let mut options = ImagesOptions { each_build_stage: true, ..Default::default() };
    options.build_stages.insert(SlideId("s1".into()), vec![mk_render::BuildStage { hidden: vec![rect], ..Default::default() }, mk_render::BuildStage::default()]);
    let staged = export_images(&doc, &fonts, &options, &dir.path().join("b"), "D").unwrap();
    assert_eq!(names(&staged.files), ["D.001.jpeg", "D.002.jpeg", "D.003.jpeg"]);
    // До щелчка белого прямоугольника нет, после — есть.
    let before = image::open(&staged.files[0]).unwrap().to_rgb8();
    let after = image::open(&staged.files[1]).unwrap().to_rgb8();
    assert!(before.get_pixel(600, 400)[1] < 90, "до сборки — фон слайда");
    assert!(after.get_pixel(600, 400)[1] > 200, "после сборки — белый прямоугольник");
}

#[test]
fn formats_like_keynote_heic_jpeg_png_tiff() {
    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();
    let doc = deck();
    let mut sizes = Vec::new();
    for (format, ext) in [
        (ImagesFormat::JpegSmaller, "jpeg"),
        (ImagesFormat::JpegHigh, "jpeg"),
        (ImagesFormat::Png, "png"),
        (ImagesFormat::Tiff, "tiff"),
    ] {
        let folder = dir.path().join(format!("{format:?}"));
        let done = export_images(&doc, &fonts, &ImagesOptions { format, ..Default::default() }, &folder, "D").unwrap();
        assert_eq!(done.files[0].extension().unwrap(), ext);
        let decoded = image::open(&done.files[0]).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (1920, 1080));
        sizes.push(std::fs::metadata(&done.files[0]).unwrap().len());
    }
    assert!(sizes[0] < sizes[1], "JPEG: меньший размер файла < более высокое качество: {sizes:?}");

    // HEIC — первый пункт меню Keynote 14.5; кодирует macOS.
    let heic = export_images(&doc, &fonts, &ImagesOptions { format: ImagesFormat::Heic, ..Default::default() }, &dir.path().join("heic"), "D");
    if cfg!(target_os = "macos") {
        let done = heic.unwrap();
        assert_eq!(done.files[0].extension().unwrap(), "heic");
        let bytes = std::fs::read(&done.files[0]).unwrap();
        assert_eq!(&bytes[4..12], b"ftypheic", "контейнер HEIC");
    } else {
        assert!(heic.unwrap_err().to_string().contains("HEIC"));
    }
}

#[test]
fn too_large_slides_and_too_many_files_are_refused_before_writing() {
    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();
    let cases = [(20_000.0, 1_000.0, "16384"), (12_000.0, 9_000.0, "Мпикс")];
    for (w, h, needle) in cases {
        let mut doc = deck();
        doc.presentation.slide_size.width = w;
        doc.presentation.slide_size.height = h;
        let folder = dir.path().join(format!("big{w}"));
        let err = export_images(&doc, &fonts, &ImagesOptions::default(), &folder, "D").unwrap_err().to_string();
        assert!(err.contains(needle), "{w}×{h}: {err}");
        assert!(!folder.exists(), "при отказе папка не создаётся");
    }

    // «Каждая стадия»: не больше 5000 файлов за раз.
    let doc = deck();
    let mut options = ImagesOptions { each_build_stage: true, ..Default::default() };
    options.build_stages.insert(SlideId("s1".into()), vec![mk_render::BuildStage::default(); 5_001]);
    let folder = dir.path().join("many");
    let err = export_images(&doc, &fonts, &options, &folder, "D").unwrap_err().to_string();
    assert!(err.contains("5000"), "{err}");
    assert!(!folder.exists());
}

#[test]
fn replacing_a_folder_works_like_keynote_and_keeps_the_old_one_on_failure() {
    use mk_interop::{export_images_replacing, FolderReplace};
    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();
    let doc = deck();
    let folder = dir.path().join("Слайды");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("Слайды.009.png"), b"old").unwrap();
    std::fs::write(folder.join("чужой.txt"), b"x").unwrap();

    // Агент: в папке чужой файл — не трогаем.
    let err = export_images_replacing(&doc, &fonts, &ImagesOptions::default(), &folder, FolderReplace::OnlyPreviousExport).unwrap_err().to_string();
    assert!(err.contains("чужой.txt"), "{err}");
    assert!(folder.join("чужой.txt").exists());

    // Сбой экспорта — старая папка цела, временной нет.
    let bad = ImagesOptions { slides: SlideRange::Range { from: 2, to: 9 }, ..Default::default() };
    assert!(export_images_replacing(&doc, &fonts, &bad, &folder, FolderReplace::Always).is_err());
    assert!(folder.join("чужой.txt").exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1, "временная папка убрана");

    // «Заменить» в окне сохранения — папка целиком новая, как у Keynote.
    let done = export_images_replacing(&doc, &fonts, &ImagesOptions::default(), &folder, FolderReplace::Always).unwrap();
    assert_eq!(done.files.len(), 2);
    let mut names: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names, ["Слайды.001.jpeg", "Слайды.002.jpeg"]);
    assert_eq!(done.files[0], folder.join("Слайды.001.jpeg"));

    // Агент: в папке только картинки прошлого экспорта — заменяет.
    let done = export_images_replacing(&doc, &fonts, &ImagesOptions { format: ImagesFormat::Png, ..Default::default() }, &folder, FolderReplace::OnlyPreviousExport).unwrap();
    assert_eq!(done.files.len(), 2);
    assert!(!folder.join("Слайды.001.jpeg").exists());
}

#[test]
fn agent_ignores_ds_store_and_stale_temporary_folders_are_cleaned_or_restored() {
    use mk_interop::{export_images_replacing, FolderReplace};
    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();
    let doc = deck();
    let folder = dir.path().join("Слайды");
    let names = |p: &std::path::Path| {
        let mut v: Vec<String> = std::fs::read_dir(p).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        v
    };

    // Брошенная прошлым сбоем «.Слайды.old-…» при пропавшей папке — это и есть прежняя папка: вернуть её.
    let stale_old = dir.path().join(".Слайды.old-99998");
    std::fs::create_dir_all(&stale_old).unwrap();
    std::fs::write(stale_old.join("чужой.txt"), b"x").unwrap();
    let stale_tmp = dir.path().join(".Слайды.mk-export-99999");
    std::fs::create_dir_all(&stale_tmp).unwrap();
    std::fs::write(stale_tmp.join("Слайды.001.jpeg"), b"half").unwrap();
    make_old(&stale_old);
    make_old(&stale_tmp);
    let err = export_images_replacing(&doc, &fonts, &ImagesOptions::default(), &folder, FolderReplace::OnlyPreviousExport).unwrap_err().to_string();
    assert!(err.contains("чужой.txt"), "{err}");
    assert_eq!(names(dir.path()), ["Слайды"], "прежняя папка вернулась, брошенная временная убрана");
    assert!(folder.join("чужой.txt").exists());

    // «.DS_Store» в папке прошлого экспорта не мешает агенту.
    std::fs::remove_file(folder.join("чужой.txt")).unwrap();
    std::fs::write(folder.join("Слайды.001.jpeg"), b"old").unwrap();
    std::fs::write(folder.join(".DS_Store"), b"finder").unwrap();
    export_images_replacing(&doc, &fonts, &ImagesOptions::default(), &folder, FolderReplace::OnlyPreviousExport).unwrap();
    assert_eq!(names(&folder), ["Слайды.001.jpeg", "Слайды.002.jpeg"]);
    assert_eq!(names(dir.path()), ["Слайды"], "рядом ни временной, ни прежней папки");
}

/// Папка, последняя запись в которую была час назад.
fn make_old(dir: &std::path::Path) {
    let hour_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    std::fs::File::open(dir).unwrap().set_modified(hour_ago).unwrap();
}

#[test]
fn fresh_temporary_folder_of_another_running_export_is_left_alone() {
    use mk_interop::{export_images_replacing, FolderReplace};
    let dir = tempfile::tempdir().unwrap();
    let fonts = FontLibrary::bundled_only();
    let folder = dir.path().join("Слайды");
    // Другой экземпляр прямо сейчас пишет ту же папку: его временная и отложенная прежняя свежие.
    let busy_tmp = dir.path().join(".Слайды.mk-export-99999");
    let busy_old = dir.path().join(".Слайды.old-99999");
    for d in [&busy_tmp, &busy_old] {
        std::fs::create_dir_all(d).unwrap();
        std::fs::write(d.join("Слайды.001.jpeg"), b"x").unwrap();
    }
    export_images_replacing(&deck(), &fonts, &ImagesOptions::default(), &folder, FolderReplace::Always).unwrap();
    assert!(busy_tmp.join("Слайды.001.jpeg").exists(), "чужая свежая временная папка цела");
    assert!(busy_old.join("Слайды.001.jpeg").exists(), "чужая свежая прежняя папка не забрана");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
}

#[test]
fn slide_without_given_stages_is_one_image_even_with_builds() {
    // Один расчёт стадий — у окна показа: нет стадий слайда — нет щелчков, своего запасного расчёта нет.
    let mut doc = deck();
    let mut s1 = (*doc.presentation.slides[0]).clone();
    appear(&mut s1, "b1");
    doc.presentation.slides[0] = Arc::new(s1);
    let dir = tempfile::tempdir().unwrap();
    let options = ImagesOptions { each_build_stage: true, ..Default::default() };
    let done = export_images(&doc, &FontLibrary::bundled_only(), &options, dir.path(), "D").unwrap();
    assert_eq!(done.files.len(), 2);
}
