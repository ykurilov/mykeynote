//! Агент: `export` с `format: "images"` — как «Файл › Экспортировать в › Изображения…».
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use serde_json::json;

use mk_agent::movie_frames::{MovieCaptureRequest, MovieFramesHost};
use mk_agent::{Console, ToolCall};
use mk_core::{DocId, Workspace};
use mk_interop::ShowFrameSource;
use mk_model::{Document, SlideId};
use mk_render::{BuildStage, FontLibrary};

/// Два слайда; на первом — прямоугольник, который появляется по щелчку.
fn deck() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    let out = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 100, 200, 100], "ref": "r" },
            { "op": "setBuilds", "slide": 1, "builds": [{ "object": "$r", "effect": "appear" }] },
            { "op": "addSlide", "layout": "blank" }
        ]}),
    ));
    assert!(!out.is_error, "{}", out.text());
    c
}

fn listing(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn images_go_to_a_folder_named_like_keynote() {
    let dir = tempfile::tempdir().unwrap();
    let c = deck();
    let folder = dir.path().join("Слайды");
    let out = c.call(&ToolCall::new("export", json!({ "path": folder.to_string_lossy(), "format": "images" })));
    assert!(!out.is_error, "{}", out.text());
    assert_eq!(listing(&folder), ["Слайды.001.jpeg", "Слайды.002.jpeg"]);
    assert!(out.text().contains("2 images"), "{}", out.text());
}

/// Программа-заглушка: стадии отдаёт «окно показа», здесь — три стадии первого слайда.
#[derive(Default)]
struct FakeApp {
    asked: AtomicUsize,
}

impl MovieFramesHost for FakeApp {
    fn open(&self, _request: MovieCaptureRequest<'_>) -> Result<Box<dyn ShowFrameSource>, String> {
        Err("фильм тут не нужен".into())
    }
    fn build_stages(&self, _doc: &DocId, document: &Document) -> Result<HashMap<SlideId, Vec<BuildStage>>, String> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        let first = &document.presentation.slides[0];
        let rect = first.objects.last().unwrap().id.0.clone();
        Ok([(first.id.clone(), vec![BuildStage { hidden: vec![rect], ..Default::default() }, BuildStage::default(), BuildStage::default()])].into())
    }
}

#[test]
fn stages_come_from_the_app_like_the_export_window() {
    let dir = tempfile::tempdir().unwrap();
    let args = |p: &std::path::Path| json!({ "path": p.to_string_lossy(), "format": "images", "imageFormat": "png", "eachBuildStage": true, "fromSlide": 1, "toSlide": 1 });

    // Без программы стадии взять неоткуда: прямая ошибка, а не картинки, отличные от окна экспорта.
    let alone = deck().call(&ToolCall::new("export", args(&dir.path().join("a"))));
    assert!(alone.is_error && alone.text().contains("open the presentation in MyKeynote"), "{}", alone.text());
    assert!(!dir.path().join("a").exists());

    let c = deck().with_movie_frames(Arc::new(FakeApp::default()));
    let staged = dir.path().join("png");
    let out = c.call(&ToolCall::new("export", args(&staged)));
    assert!(!out.is_error, "{}", out.text());
    assert_eq!(listing(&staged), ["png.001.png", "png.002.png", "png.003.png"], "стадии — ровно те, что дала программа");
}

#[test]
fn slides_without_builds_need_no_app_for_stages() {
    let dir = tempfile::tempdir().unwrap();
    let args = |p: &std::path::Path| json!({ "path": p.to_string_lossy(), "format": "images", "eachBuildStage": true });
    let plain = || {
        let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
        assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
        c
    };
    let out = plain().call(&ToolCall::new("export", args(&dir.path().join("s"))));
    assert!(!out.is_error, "{}", out.text());
    assert_eq!(listing(&dir.path().join("s")), ["s.001.jpeg"]);

    // С программой — тоже без скрытого окна: щелчков нет, стадии спрашивать не о чем.
    let app = Arc::new(FakeApp::default());
    let out = plain().with_movie_frames(app.clone()).call(&ToolCall::new("export", args(&dir.path().join("w"))));
    assert!(!out.is_error, "{}", out.text());
    assert_eq!(listing(&dir.path().join("w")), ["w.001.jpeg"]);
    assert_eq!(app.asked.load(Ordering::Relaxed), 0);
}

#[test]
fn images_arguments_are_checked() {
    let dir = tempfile::tempdir().unwrap();
    let c = deck();
    let with_ext = c.call(&ToolCall::new("export", json!({ "path": dir.path().join("a.png").to_string_lossy(), "format": "images" })));
    assert!(with_ext.is_error && with_ext.text().contains("folder"), "{}", with_ext.text());
    let bad_format = c.call(&ToolCall::new("export", json!({ "path": dir.path().join("b").to_string_lossy(), "format": "images", "imageFormat": "jpegBest" })));
    assert!(bad_format.is_error && bad_format.text().contains("heic, jpegHigh, jpegSmaller, png or tiff"), "{}", bad_format.text());
    let bad_range = c.call(&ToolCall::new("export", json!({ "path": dir.path().join("c").to_string_lossy(), "format": "images", "fromSlide": 2, "toSlide": 5 })));
    assert!(bad_range.is_error && bad_range.text().contains("диапазон"), "{}", bad_range.text());
    let foreign = c.call(&ToolCall::new("export", json!({ "path": dir.path().join("d.pdf").to_string_lossy(), "imageFormat": "png" })));
    assert!(foreign.is_error && foreign.text().contains("imageFormat"), "{}", foreign.text());
}
