use std::sync::Arc;

use serde_json::json;

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_render::FontLibrary;

fn make_console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    c
}

#[test]
fn agent_export_movie_validates_arguments() {
    let dir = tempfile::tempdir().unwrap();
    let c = make_console();

    let bad_ext = c.call(&ToolCall::new(
        "export",
        json!({ "path": dir.path().join("out.avi").to_string_lossy(), "format": "movie" }),
    ));
    assert!(bad_ext.is_error && bad_ext.text().contains(".m4v"), "expected bad extension error: {}", bad_ext.text());

    let mismatch = c.call(&ToolCall::new(
        "export",
        json!({ "path": dir.path().join("out.mov").to_string_lossy(), "format": "m4v" }),
    ));
    assert!(mismatch.is_error && mismatch.text().contains(".m4v"), "expected format/ext mismatch error: {}", mismatch.text());

    let bad_custom = c.call(&ToolCall::new(
        "export",
        json!({ "path": dir.path().join("out.m4v").to_string_lossy(), "resolution": "custom", "width": 640 }),
    ));
    assert!(bad_custom.is_error && bad_custom.text().contains("height"), "expected missing height error: {}", bad_custom.text());

    let bad_fps = c.call(&ToolCall::new(
        "export",
        json!({ "path": dir.path().join("out.m4v").to_string_lossy(), "fps": "99" }),
    ));
    assert!(bad_fps.is_error && bad_fps.text().contains("unsupported fps"), "expected unsupported fps error: {}", bad_fps.text());

    let bad_delay = c.call(&ToolCall::new(
        "export",
        json!({ "path": dir.path().join("out.m4v").to_string_lossy(), "slideDelay": -1 }),
    ));
    assert!(bad_delay.is_error && bad_delay.text().contains("non-negative"), "expected negative slideDelay error: {}", bad_delay.text());

    let no_recording = c.call(&ToolCall::new(
        "export",
        json!({ "path": dir.path().join("out.m4v").to_string_lossy(), "playback": "recording" }),
    ));
    assert!(no_recording.is_error && no_recording.text().contains("запис"), "expected missing recording error: {}", no_recording.text());

    let bad_range = c.call(&ToolCall::new(
        "export",
        json!({ "path": dir.path().join("out.m4v").to_string_lossy(), "fromSlide": 5, "toSlide": 6 }),
    ));
    assert!(bad_range.is_error && bad_range.text().contains("диапазон"), "expected bad range error: {}", bad_range.text());

    let bad_prores_ext = c.call(&ToolCall::new(
        "export",
        json!({ "path": dir.path().join("out.m4v").to_string_lossy(), "codec": "proRes422" }),
    ));
    assert!(bad_prores_ext.is_error && bad_prores_ext.text().contains(".mov"), "expected .mov required error: {}", bad_prores_ext.text());

    let bad_cs = c.call(&ToolCall::new(
        "export",
        json!({ "path": dir.path().join("out.m4v").to_string_lossy(), "colorSpace": "xyz" }),
    ));
    assert!(bad_cs.is_error && bad_cs.text().contains("colorSpace"), "expected bad colorSpace error: {}", bad_cs.text());

    let hdr_h264 = c.call(&ToolCall::new(
        "export",
        json!({ "path": dir.path().join("out.m4v").to_string_lossy(), "codec": "h264", "colorSpace": "hdrPq" }),
    ));
    assert!(
        hdr_h264.is_error && hdr_h264.text().contains("h264") && hdr_h264.text().contains("HDR"),
        "expected HDR + h264 error: {}",
        hdr_h264.text()
    );

    let dv_prores = c.call(&ToolCall::new(
        "export",
        json!({ "path": dir.path().join("out.mov").to_string_lossy(), "codec": "proRes422", "colorSpace": "hdrHlg" }),
    ));
    assert!(
        dv_prores.is_error && dv_prores.text().contains("hevc"),
        "expected Dolby Vision + ProRes error: {}",
        dv_prores.text()
    );

    let hdr_alpha = c.call(&ToolCall::new(
        "export",
        json!({ "path": dir.path().join("out.mov").to_string_lossy(), "codec": "hevc", "colorSpace": "hdrPq", "transparentBackground": true }),
    ));
    assert!(
        hdr_alpha.is_error && hdr_alpha.text().contains("transparentBackground") && hdr_alpha.text().contains("HDR"),
        "expected HDR + transparentBackground error: {}",
        hdr_alpha.text()
    );
}

#[cfg(target_os = "macos")]
#[test]
fn agent_export_movie_writes_playable_m4v() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("deck.m4v");
    let c = make_console();

    // Проверяем числовой fps (15) и colorSpace "sdr".
    let res = c.call(&ToolCall::new(
        "export",
        json!({
            "path": out.to_string_lossy(),
            "playback": "selfPlaying",
            "slideDelay": 0.4,
            "buildDelay": 0.2,
            "resolution": "custom",
            "width": 320,
            "height": 180,
            "fps": 15,
            "codec": "h264",
            "colorSpace": "sdr"
        }),
    ));
    assert!(!res.is_error, "movie export failed: {:?}", res.text());
    assert!(res.text().contains("320×180"), "unexpected output: {}", res.text());
    assert!(out.exists(), "output movie file missing");
    assert!(std::fs::metadata(&out).unwrap().len() > 1000, "movie file too small");
}
