use mk_model::*;
use mk_render::*;
use mk_themes::{default_theme, new_presentation};

fn png_bytes() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06,
        0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D,
        0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}

#[test]
fn video_renders_poster_and_audio_renders_editor_icon_only_with_prompts() {
    let mut p = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let vid_id = media.insert(b"\x00\x00\x00\x14ftypisom\x00\x00\x00\x00isom".to_vec(), "video/mp4", Some((640, 360)));
    let poster_id = media.insert(png_bytes(), "image/png", Some((1, 1)));
    let aud_id = media.insert(b"ID3\x03\x00\x00\x00\x00\x00\x00".to_vec(), "audio/mpeg", None);

    let mut v_with_poster = VideoObject::new(vid_id.clone());
    v_with_poster.poster = Some(poster_id.clone());
    let vo1 = SlideObject::video(Frame::new(100.0, 100.0, 640.0, 360.0), v_with_poster);
    let vo2 = SlideObject::video(Frame::new(800.0, 100.0, 640.0, 360.0), VideoObject::new(vid_id));
    let ao = SlideObject::audio(Frame::new(915.0, 495.0, 90.0, 90.0), AudioObject::new(aud_id));

    let slide = std::sync::Arc::make_mut(&mut p.slides[0]);
    slide.objects = vec![vo1.clone(), vo2.clone(), ao.clone()];

    let fonts = FontLibrary::bundled_only();
    let svg_opts = SvgOptions { media: MediaHref::UrlPrefix("mkmedia://localhost/d/".into()), id_prefix: "s-".into(), colors: SvgColors::Srgb, screen_font_smoothing: false };

    // С prompts=true (редактор): видны постер первого видео, заглушка второго, и значок аудио с data-prompt.
    let editor_scene = slide_scene(&p, &p.slides[0], &fonts, &SceneOptions { prompts: true, ..Default::default() });
    let editor_svg = scene_to_svg(&editor_scene, &media, &fonts, &svg_opts);
    assert!(editor_svg.contains(&format!("mkmedia://localhost/d/{poster_id}")), "постер видео должен рисоваться");
    assert!(editor_svg.contains(&format!("data-object-id=\"{}\"", vo2.id)), "видео без постера рисуется заглушкой");
    assert!(editor_svg.contains(&format!("data-object-id=\"{}\"", ao.id)), "значок аудио виден на холсте редактора");
    assert!(editor_svg.contains("data-prompt=\"\""), "значок аудио помечен data-prompt чтобы скрываться на миниатюрах");

    // Круг значка аудио строго вписан в рамку 90×90 (центр 45, 45, радиус 45, без ухода в минус).
    let audio_group = editor_scene
        .nodes
        .iter()
        .find_map(|n| match n {
            Node::Group(g) if g.object.as_ref() == Some(&ao.id) => Some(g),
            _ => None,
        })
        .expect("группа аудио должна присутствовать в сцене редактора");
    let first_path = match &audio_group.children[0] {
        Node::Path(p) => &p.path.0,
        other => panic!("первый узел значка аудио должен быть кругом, а не {other:?}"),
    };
    for el in first_path {
        let pts: Vec<(f32, f32)> = match *el {
            PathEl::MoveTo(x, y) | PathEl::LineTo(x, y) => vec![(x, y)],
            PathEl::QuadTo(x1, y1, x, y) => vec![(x1, y1), (x, y)],
            PathEl::CubicTo(x1, y1, x2, y2, x, y) => vec![(x1, y1), (x2, y2), (x, y)],
            PathEl::Close => vec![],
        };
        for (x, y) in pts {
            assert!(x >= -0.01 && x <= 90.01 && y >= -0.01 && y <= 90.01, "точка круга аудио вне 0..90: ({x}, {y})");
        }
    }

    // С prompts=false (показ, PDF, снимок): видео (и с постером, и без постера-заглушкой) на месте, значок аудио скрыт.
    let show_scene = slide_scene(&p, &p.slides[0], &fonts, &SceneOptions { prompts: false, ..Default::default() });
    let show_svg = scene_to_svg(&show_scene, &media, &fonts, &svg_opts);
    assert!(show_svg.contains(&format!("mkmedia://localhost/d/{poster_id}")));
    assert!(show_svg.contains(&format!("data-object-id=\"{}\"", vo2.id)), "видео без постера показывает заглушку и вне редактора (миниатюры, показ, PDF)");
    assert!(!show_svg.contains(&format!("data-object-id=\"{}\"", ao.id)), "значок аудио скрыт вне редактора");
}

#[test]
fn rasterize_rgba_keeps_alpha_for_fill_none_when_transparent_background_enabled() {
    let mut p = new_presentation(default_theme());
    let media = MediaLibrary::default();
    let fonts = FontLibrary::bundled_only();

    let rect = SlideObject::shape(
        Frame::new(400.0, 200.0, 400.0, 400.0),
        ShapeGeometry::Rectangle,
        Fill::solid(Color::rgb(220, 40, 40)),
    );
    let slide = std::sync::Arc::make_mut(&mut p.slides[0]);
    slide.background = Some(Fill::None);
    slide.objects = vec![rect];

    let scene = slide_scene(&p, &p.slides[0], &fonts, &SceneOptions { transparent_background: true, ..Default::default() });
    let rgba = rasterize_rgba(&scene, &media, &fonts, 320, 180, false).expect("rgba");
    assert_eq!(rgba.len(), 320 * 180 * 4);
    // Левый верхний угол (5, 5) — фон без заливки → полностью прозрачный.
    let corner_alpha = rgba[(5 * 320 + 5) * 4 + 3];
    assert_eq!(corner_alpha, 0, "угол слайда без заливки должен быть прозрачным");
    // Центр фигуры (x ≈ 600/1920 * 320 = 100, y ≈ 400/1080 * 180 = 67) → непрозрачный красный.
    let idx = (67 * 320 + 100) * 4;
    assert_eq!(rgba[idx + 3], 255, "фигура должна оставаться непрозрачной");
    assert!(rgba[idx] > 180 && rgba[idx + 1] < 80, "цвет фигуры должен быть красным");
}
