//! Подсказки пустых заполнителей («Заголовок слайда»…), как в Keynote:
//! видны только на холсте редактора, а миниатюры, показ, PDF и PPTX их не рисуют.
use std::sync::{Arc, OnceLock};

use mk_model::*;
use mk_render::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn fonts() -> &'static FontLibrary {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    FONTS.get_or_init(FontLibrary::bundled_only)
}

/// Презентация с одним слайдом «Заголовок и текст», только что добавленным.
fn fresh_title_body() -> Presentation {
    let mut p = new_presentation(default_theme());
    let layout = p.theme.layout(&layout_ids::TITLE_BODY.into()).unwrap().clone();
    p.slides = vec![Arc::new(Slide::from_layout(&layout))];
    p
}

fn texts(nodes: &[Node], out: &mut Vec<String>) {
    for n in nodes {
        match n {
            Node::Group(g) => texts(&g.children, out),
            Node::Glyphs(r) => out.push(r.text.clone()),
            _ => {}
        }
    }
}

fn scene_texts(scene: &Scene) -> Vec<String> {
    let mut out = Vec::new();
    texts(&scene.nodes, &mut out);
    out
}

fn layout_text(p: &Presentation, kind: PlaceholderKind) -> String {
    let layout = p.layout_for(&p.slides[0]).unwrap();
    let o = layout.placeholders().find(|o| o.placeholder == Some(kind)).unwrap();
    o.text_content().unwrap().body.text()
}

#[test]
fn new_slide_placeholders_are_empty_but_keep_their_kind() {
    let p = fresh_title_body();
    let slide = &p.slides[0];
    let kinds: Vec<_> = slide.objects.iter().filter_map(|o| o.placeholder).collect();
    assert!(kinds.contains(&PlaceholderKind::Title) && kinds.contains(&PlaceholderKind::Body), "{kinds:?}");
    for o in &slide.objects {
        assert!(o.text_content().unwrap().body.is_empty(), "заполнитель {:?} должен быть пустым", o.placeholder);
    }
}

#[test]
fn picture_of_slide_has_no_prompts() {
    let p = fresh_title_body();
    let scene = slide_scene(&p, &p.slides[0], fonts(), &SceneOptions::default());
    assert!(scene_texts(&scene).is_empty(), "{:?}", scene_texts(&scene));
}

#[test]
fn editor_canvas_shows_layout_prompts_marked_as_prompts() {
    let p = fresh_title_body();
    let options = SceneOptions { prompts: true, ..Default::default() };
    let scene = slide_scene(&p, &p.slides[0], fonts(), &options);
    let all = scene_texts(&scene).join(" ");
    for kind in [PlaceholderKind::Title, PlaceholderKind::Body] {
        let prompt = layout_text(&p, kind);
        assert!(!prompt.is_empty());
        assert!(all.contains(prompt.split_whitespace().next().unwrap()), "нет подсказки «{prompt}» в «{all}»");
    }
    let groups: Vec<&GroupNode> = scene.nodes.iter().filter_map(|n| if let Node::Group(g) = n { Some(g) } else { None }).collect();
    for o in &p.slides[0].objects {
        let g = groups.iter().find(|g| g.object.as_ref() == Some(&o.id)).expect("группа объекта");
        assert!(g.prompt, "подсказка {:?} должна быть помечена", o.placeholder);
    }
    let svg = scene_to_svg(&scene, &MediaLibrary::default(), fonts(), &SvgOptions::default());
    assert!(svg.contains("data-prompt"), "в SVG подсказка помечена для холста");
}

/// На «Пустом» заголовок, включённый галочкой, показывает подсказку «Заголовка и пунктов».
#[test]
fn blank_layout_title_shows_prompt_of_title_body() {
    let mut p = new_presentation(default_theme());
    let blank = p.theme.layout(&layout_ids::BLANK.into()).unwrap().clone();
    let model = p.theme.layout(&layout_ids::TITLE_BODY.into()).unwrap().clone();
    let mut slide = Slide::from_layout(&blank);
    slide.objects.push(model.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap().placeholder_copy());
    p.slides = vec![Arc::new(slide)];
    let scene = slide_scene(&p, &p.slides[0], fonts(), &SceneOptions { prompts: true, ..Default::default() });
    let prompt = model.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap().text_content().unwrap().body.text();
    let all = scene_texts(&scene).join(" ");
    assert!(all.contains(prompt.split_whitespace().next().unwrap()), "нет подсказки «{prompt}» в «{all}»");
}

#[test]
fn typed_text_replaces_prompt_everywhere() {
    let mut p = fresh_title_body();
    let slide = Arc::make_mut(&mut p.slides[0]);
    let title = slide.objects.iter_mut().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap();
    title.text_content_mut().unwrap().body = TextBody::plain("Мой заголовок");
    let title_id = title.id.clone();
    let prompt = layout_text(&p, PlaceholderKind::Title);
    for prompts in [false, true] {
        let scene = slide_scene(&p, &p.slides[0], fonts(), &SceneOptions { prompts, ..Default::default() });
        let all = scene_texts(&scene).join(" ");
        assert!(all.contains("Мой заголовок"));
        assert!(!all.contains(&prompt), "подсказка заголовка не нужна, когда текст введён: {all}");
        let g = scene.nodes.iter().find_map(|n| match n { Node::Group(g) if g.object.as_ref() == Some(&title_id) => Some(g), _ => None }).unwrap();
        assert!(!g.prompt);
    }
}

/// Старый документ: в заполнителях слайда лежит копия текста макета. При открытии
/// копии очищаются, а введённый человеком текст остаётся.
#[test]
fn old_documents_lose_copied_layout_texts_but_keep_typed_ones() {
    let mut p = fresh_title_body();
    let title_prompt = layout_text(&p, PlaceholderKind::Title);
    let slide = Arc::make_mut(&mut p.slides[0]);
    for o in slide.objects.iter_mut() {
        let text = if o.placeholder == Some(PlaceholderKind::Body) { "Мой пункт".to_string() } else { title_prompt.clone() };
        if o.placeholder == Some(PlaceholderKind::Title) || o.placeholder == Some(PlaceholderKind::Body) {
            o.text_content_mut().unwrap().body = TextBody::plain(&text);
        }
    }
    assert_eq!(p.clear_layout_prompt_copies(), 1);
    let text_of = |k| p.slides[0].objects.iter().find(|o| o.placeholder == Some(k)).unwrap().text_content().unwrap().body.text();
    assert_eq!(text_of(PlaceholderKind::Title), "");
    assert_eq!(text_of(PlaceholderKind::Body), "Мой пункт");
}

#[test]
fn camera_placeholder_of_video_layouts_shows_default_camera_card_everywhere() {
    // Как в Keynote: «Камера по умолчанию / Видео выключено» — и на холсте, и в миниатюрах.
    let mut p = new_presentation(default_theme());
    let layout = p.theme.layout(&layout_ids::TITLE_BULLETS_VIDEO_SMALL.into()).unwrap().clone();
    p.slides = vec![Arc::new(Slide::from_layout(&layout))];
    let picture = scene_texts(&slide_scene(&p, &p.slides[0], fonts(), &SceneOptions::default()));
    assert_eq!(picture, ["Камера по умолчанию", "Видео выключено"]);
}

#[test]
fn live_video_off_camera_card_keeps_text_above_badge_and_uses_dark_fill_even_with_background() {
    // Как в Keynote 14.5: при выключенной камере «Фон» не перекрывает тёмную карточку
    // с градиентом `#232323 → #181818`, а в узких 2:3 и круге 360×360 низ строки подписи
    // (базовая линия + спуск букв) лежит строго выше верха кружка камеры (`360 - 70 - 32 = 258`).
    let mut p = new_presentation(default_theme());
    let mut slide = Slide::new(layout_ids::BLANK.into());
    let mut lv_narrow = LiveVideoObject::default();
    lv_narrow.mask = LiveVideoMask::Ratio2x3;
    let mut lv_bg = LiveVideoObject::default();
    lv_bg.mask = LiveVideoMask::Square;
    lv_bg.background = Some(Fill::solid(Color::rgb(128, 128, 128)));
    let mut lv_circle = LiveVideoObject::default();
    lv_circle.mask = LiveVideoMask::Circle;
    slide.objects.push(SlideObject::new(Frame::new(0.0, 0.0, 240.0, 360.0), ObjectContent::LiveVideo(lv_narrow)));
    slide.objects.push(SlideObject::new(Frame::new(300.0, 0.0, 360.0, 360.0), ObjectContent::LiveVideo(lv_bg)));
    slide.objects.push(SlideObject::new(Frame::new(720.0, 0.0, 360.0, 360.0), ObjectContent::LiveVideo(lv_circle)));
    p.slides = vec![Arc::new(slide)];

    let scene = slide_scene(&p, &p.slides[0], fonts(), &SceneOptions::default());

    fn collect_glyph_bottom_and_fills(nodes: &[Node], max_bottom: &mut f32, solid_fills: &mut Vec<Color>, has_dark_grad: &mut bool) {
        for n in nodes {
            match n {
                Node::Group(g) => collect_glyph_bottom_and_fills(&g.children, max_bottom, solid_fills, has_dark_grad),
                Node::Glyphs(r) => {
                    // Низ строки = базовая линия + спуск букв (~0.25 от кегля).
                    let descent = r.size * 0.25;
                    for g in &r.glyphs {
                        *max_bottom = max_bottom.max(g.y + descent);
                    }
                }
                Node::Path(p) => match &p.fill {
                    Some(Paint::Solid(c)) => solid_fills.push(*c),
                    Some(Paint::LinearGradient { stops, .. })
                        if stops.len() == 2
                            && stops[0].1 == Color::rgb(35, 35, 35)
                            && stops[1].1 == Color::rgb(24, 24, 24) =>
                    {
                        *has_dark_grad = true;
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }

    const BADGE_TOP: f32 = 360.0 - 70.0 - 32.0; // 258.0

    // Узкий 2:3 (высота 360): низ последней строки подписи строго выше верха кружка (258),
    // и «Камера по умолчанию» переносится в 3 строки «Камера / по / умолчанию», как в Keynote 14.5.
    let g_narrow = scene
        .nodes
        .iter()
        .find_map(|n| match n {
            Node::Group(g) if g.object.as_ref() == Some(&p.slides[0].objects[0].id) => Some(g),
            _ => None,
        })
        .expect("группа 2:3");
    let mut max_bottom = 0.0_f32;
    let mut fills = Vec::new();
    let mut has_grad = false;
    collect_glyph_bottom_and_fills(&g_narrow.children, &mut max_bottom, &mut fills, &mut has_grad);
    assert!(
        max_bottom > 0.0 && max_bottom < BADGE_TOP,
        "низ строки подписи на узкой карточке 2:3 зашёл на кружок камеры ({BADGE_TOP}): max_bottom={max_bottom}"
    );
    let mut narrow_lines = Vec::new();
    texts(&g_narrow.children, &mut narrow_lines);
    let joined_narrow: Vec<&str> = narrow_lines.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    assert_eq!(
        joined_narrow,
        ["Камера", "по", "умолчанию", "Видео", "выключено"],
        "перенос 2:3 должен совпадать с Keynote: {joined_narrow:?}"
    );

    // Квадрат с включённым `background = #808080`: карточка выключенной камеры рисуется тёмным градиентом `#232323 → #181818`.
    let g_bg = scene
        .nodes
        .iter()
        .find_map(|n| match n {
            Node::Group(g) if g.object.as_ref() == Some(&p.slides[0].objects[1].id) => Some(g),
            _ => None,
        })
        .expect("группа квадрата с фоном");
    let mut max_bottom2 = 0.0_f32;
    let mut fills2 = Vec::new();
    let mut has_grad2 = false;
    collect_glyph_bottom_and_fills(&g_bg.children, &mut max_bottom2, &mut fills2, &mut has_grad2);
    assert!(has_grad2, "ожидался тёмный градиент карточки #232323 → #181818");
    assert!(!fills2.contains(&Color::rgb(128, 128, 128)), "фон #808080 не должен рисоваться при выключенной камере: {fills2:?}");

    // Круг 360×360 (`LiveVideoMask::Circle`): подпись «Камера / по умолчанию» и «Видео выключено» строго выше кружка (258).
    let g_circle = scene
        .nodes
        .iter()
        .find_map(|n| match n {
            Node::Group(g) if g.object.as_ref() == Some(&p.slides[0].objects[2].id) => Some(g),
            _ => None,
        })
        .expect("группа круга 360×360");
    let mut max_bottom3 = 0.0_f32;
    let mut fills3 = Vec::new();
    let mut has_grad3 = false;
    collect_glyph_bottom_and_fills(&g_circle.children, &mut max_bottom3, &mut fills3, &mut has_grad3);
    assert!(has_grad3, "круг должен рисоваться тем же тёмным градиентом");
    assert!(
        max_bottom3 > 0.0 && max_bottom3 < BADGE_TOP,
        "низ строки подписи на круге 360×360 зашёл на кружок камеры ({BADGE_TOP}): max_bottom={max_bottom3}"
    );
    let mut circle_lines = Vec::new();
    texts(&g_circle.children, &mut circle_lines);
    let joined_circle: Vec<&str> = circle_lines.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    assert_eq!(joined_circle, ["Камера", "по умолчанию", "Видео выключено"], "перенос круга 360×360: {joined_circle:?}");

    // Плавный тёмный градиент с тенью (фильтр в sRGB, без ступеней 8-битного квантования linearRGB):
    // проверяем карточку LiveVideo (#232323 → #181818) и тёмный градиент фигуры (#1E1E1E → #080808),
    // где linearRGB рвётся сильнее всего.
    let mut lv_shadowed = LiveVideoObject::default();
    lv_shadowed.mask = LiveVideoMask::Square;
    lv_shadowed.corner_radius = 40.0;
    let mut obj_sh = SlideObject::new(Frame::new(80.0, 520.0, 360.0, 360.0), ObjectContent::LiveVideo(lv_shadowed));
    obj_sh.shadow = Some(Shadow { color: Color::rgba(0, 0, 0, 128), offset_x: 0.0, offset_y: 2.0, blur: 5.0, kind: None });
    let mut dark_rect = SlideObject::shape(
        Frame::new(520.0, 520.0, 360.0, 360.0),
        ShapeGeometry::Rectangle,
        Fill::LinearGradient {
            angle: 90.0,
            stops: vec![
                GradientStop { offset: 0.0, color: Color::rgb(30, 30, 30), midpoint: None },
                GradientStop { offset: 1.0, color: Color::rgb(8, 8, 8), midpoint: None },
            ],
        },
    );
    dark_rect.shadow = Some(Shadow { color: Color::rgba(0, 0, 0, 128), offset_x: 0.0, offset_y: 4.0, blur: 10.0, kind: None });
    let mut p_sh = new_presentation(default_theme());
    let mut sl_sh = Slide::new(layout_ids::BLANK.into());
    sl_sh.objects.push(obj_sh);
    sl_sh.objects.push(dark_rect);
    p_sh.slides = vec![Arc::new(sl_sh)];
    let sh_scene = slide_scene(&p_sh, &p_sh.slides[0], fonts(), &SceneOptions::default());
    let rgba = rasterize_rgba(&sh_scene, &MediaLibrary::default(), fonts(), 1920, 1080, true).unwrap();
    for (label, x, min_distinct) in [("карточка LiveVideo", 130u32, 10usize), ("тёмный градиент #1E→#08", 700u32, 18usize)] {
        let sample_r = |y: u32| rgba[((y * 1920 + x) * 4) as usize] as i32;
        let mut max_step = 0;
        let mut seen = std::collections::BTreeSet::new();
        for y in 540..860 {
            let a = sample_r(y);
            let b = sample_r(y + 1);
            seen.insert(a);
            max_step = max_step.max((a - b).abs());
        }
        assert!(max_step <= 1, "{label}: градиент с тенью не должен идти ступенями: max_step={max_step}");
        assert!(seen.len() >= min_distinct, "{label}: слишком мало уровней градиента ({} < {min_distinct})", seen.len());
    }

    // Цветная падающая тень #0066FF 50% не должна получать двойную гамму (баг resvg 0.50.0 в feDropShadow).
    let mut blue_sh_rect = SlideObject::shape(
        Frame::new(1000.0, 100.0, 440.0, 340.0),
        ShapeGeometry::RoundedRectangle { corner_radius: 20.0 },
        Fill::solid(Color::WHITE),
    );
    blue_sh_rect.shadow = Some(Shadow { color: Color::rgba(0, 102, 255, 128), offset_x: 0.0, offset_y: 16.0, blur: 20.0, kind: None });
    let mut p_cs = new_presentation(default_theme());
    let mut sl_cs = Slide::new(layout_ids::BLANK.into());
    sl_cs.objects.push(blue_sh_rect);
    p_cs.slides = vec![Arc::new(sl_cs)];
    let cs_scene = slide_scene(&p_cs, &p_cs.slides[0], fonts(), &SceneOptions::default());
    let cs_rgba = rasterize_rgba(&cs_scene, &MediaLibrary::default(), fonts(), 1920, 1080, true).unwrap();
    let idx = ((444 * 1920 + 1220) * 4) as usize;
    let (r, g, b) = (cs_rgba[idx], cs_rgba[idx + 1], cs_rgba[idx + 2]);
    assert!(
        (135..=155).contains(&r) && (178..=198).contains(&g) && b >= 250,
        "цветная тень #0066FF 50% на белом (ожидался честный sRGB ~(142,187,255), без двойной гаммы G≈217): ({r},{g},{b})"
    );

    // Жёсткая тень с blur = 0, offset = (4, 4): ровно 4 пикселя чёткой тени под объектом и чистый белый дальше.
    let mut hard_rect = SlideObject::shape(
        Frame::new(200.0, 200.0, 400.0, 240.0),
        ShapeGeometry::Rectangle,
        Fill::solid(Color::rgb(60, 136, 230)),
    );
    hard_rect.shadow = Some(Shadow { color: Color::rgba(0, 0, 0, 128), offset_x: 4.0, offset_y: 4.0, blur: 0.0, kind: None });
    let mut p_hard = new_presentation(default_theme());
    let mut sl_hard = Slide::new(layout_ids::BLANK.into());
    sl_hard.objects.push(hard_rect);
    p_hard.slides = vec![Arc::new(sl_hard)];
    let hard_scene = slide_scene(&p_hard, &p_hard.slides[0], fonts(), &SceneOptions::default());
    let hard_rgba = rasterize_rgba(&hard_scene, &MediaLibrary::default(), fonts(), 1920, 1080, true).unwrap();
    let px = |y: u32| {
        let i = ((y * 1920 + 400) * 4) as usize;
        (hard_rgba[i], hard_rgba[i + 1], hard_rgba[i + 2])
    };
    for y in 440..444 {
        let (r, g, b) = px(y);
        assert!((120..=135).contains(&r) && r == g && g == b, "жёсткая тень blur=0 на y={y}: ({r},{g},{b})");
    }
    assert_eq!(px(444), (255, 255, 255), "за пределами сдвига 4 пт при blur=0 должен быть чистый фон");

    // Граница ширины около text_w ≈ 195 на квадрате и круге: число строк «Видео выключено»
    // меняется монотонно (не прыгает 2→1→2) и текст не наезжает на значок камеры.
    for (mask, widths) in [(LiveVideoMask::Square, 248u32..=284), (LiveVideoMask::Circle, 276u32..=320)] {
        let mut prev_sub_lines: Option<usize> = None;
        for side in widths {
            let side_f = side as f32;
            let mut lv = LiveVideoObject::default();
            lv.mask = mask;
            let obj = SlideObject::new(Frame::new(0.0, 0.0, side_f as f64, side_f as f64), ObjectContent::LiveVideo(lv));
            let mut pm = new_presentation(default_theme());
            let mut slm = Slide::new(layout_ids::BLANK.into());
            slm.objects.push(obj);
            pm.slides = vec![Arc::new(slm)];
            let sc = slide_scene(&pm, &pm.slides[0], fonts(), &SceneOptions::default());
            let g = sc.nodes.iter().find_map(|n| match n {
                Node::Group(g) if g.object.as_ref() == Some(&pm.slides[0].objects[0].id) => Some(g),
                _ => None,
            }).expect("группа карточки");
            let mut lines = Vec::new();
            texts(&g.children, &mut lines);
            let sub_lines = lines.iter().filter(|s| s.contains("Видео") || s.contains("выключено")).count();
            assert!((1..=2).contains(&sub_lines), "{mask:?} {side}×{side}: неожиданный перенос {lines:?}");
            if let Some(prev) = prev_sub_lines {
                assert!(sub_lines <= prev, "{mask:?} {side}×{side}: число строк «Видео выключено» прыгнуло вверх ({prev} → {sub_lines})");
            }
            prev_sub_lines = Some(sub_lines);
            let mut bot = 0.0_f32;
            let mut dummy_fills = Vec::new();
            let mut dummy_grad = false;
            collect_glyph_bottom_and_fills(&g.children, &mut bot, &mut dummy_fills, &mut dummy_grad);
            let badge_top = side_f - 70.0 - 32.0;
            assert!(bot < badge_top, "{mask:?} {side}×{side}: текст ({bot}) наехал на кружок ({badge_top})");
        }
    }
}

/// Пустой текстовый блок, как у Keynote: «Текст» на холсте подсказкой, на миниатюре пусто;
/// набранный текст — везде.
#[test]
fn empty_text_box_shows_prompt_only_on_canvas() {
    let slide_with = |body: &str| {
        let mut p = new_presentation(default_theme());
        let mut slide = Slide::new(layout_ids::BLANK.into());
        slide.objects.push(SlideObject::text(Frame::new(100.0, 100.0, 400.0, 80.0), TextContent::new(TextRole::TextBox, body)));
        p.slides = vec![Arc::new(slide)];
        p
    };
    let canvas_options = SceneOptions { prompts: true, ..Default::default() };
    let p = slide_with("");
    let canvas = slide_scene(&p, &p.slides[0], fonts(), &canvas_options);
    assert_eq!(scene_texts(&canvas).join(""), TEXT_BOX_PROMPT);
    let id = &p.slides[0].objects[0].id;
    let group = canvas.nodes.iter().find_map(|n| match n { Node::Group(g) if g.object.as_ref() == Some(id) => Some(g), _ => None }).expect("группа блока");
    assert!(group.prompt, "«Текст» пустого блока — подсказка");
    let picture = slide_scene(&p, &p.slides[0], fonts(), &SceneOptions::default());
    assert!(scene_texts(&picture).is_empty(), "{:?}", scene_texts(&picture));
    let p = slide_with("Раз");
    let typed = slide_scene(&p, &p.slides[0], fonts(), &canvas_options);
    assert_eq!(scene_texts(&typed).join(""), "Раз");
}
