//! Экспорт PDF: страницы, настоящий текст, пропущенные слайды, заметки.
use std::sync::{Arc, OnceLock};

use mk_interop::{export_pdf, ImageQuality, PdfOptions, PrintSheet};
use mk_model::*;
use mk_render::FontLibrary;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn fonts() -> &'static FontLibrary {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    FONTS.get_or_init(FontLibrary::bundled_only)
}

fn text_box(text: &str, frame: Frame) -> SlideObject {
    let mut c = TextContent::new(TextRole::Body, text);
    c.paragraph_style.bullet = Some(Bullet::None);
    SlideObject::text(frame, c)
}

fn slide_with(objects: Vec<SlideObject>) -> Arc<Slide> {
    let mut s = Slide::new(layout_ids::BLANK.into());
    s.objects = objects;
    Arc::new(s)
}

fn doc(slides: Vec<Arc<Slide>>) -> Document {
    let mut p = new_presentation(default_theme());
    p.title = "Проверка PDF".into();
    p.slides = slides;
    Document { presentation: p, media: MediaLibrary::default() }
}

fn pages(pdf: &[u8]) -> (lopdf::Document, Vec<u32>) {
    let d = lopdf::Document::load_mem(pdf).expect("PDF читается");
    let nums: Vec<u32> = d.get_pages().keys().copied().collect();
    (d, nums)
}

fn media_box(d: &lopdf::Document, page: u32) -> (f32, f32) {
    let id = d.get_pages()[&page];
    let dict = d.get_dictionary(id).unwrap();
    let mb = dict.get(b"MediaBox").unwrap().as_array().unwrap();
    let n = |o: &lopdf::Object| o.as_float().or_else(|_| o.as_i64().map(|v| v as f32)).unwrap();
    (n(&mb[2]) - n(&mb[0]), n(&mb[3]) - n(&mb[1]))
}

#[test]
fn one_page_per_shown_slide_with_slide_size() {
    let mut skipped = Slide::new(layout_ids::BLANK.into());
    skipped.skipped = true;
    let d = doc(vec![slide_with(vec![]), Arc::new(skipped), slide_with(vec![])]);
    let pdf = export_pdf(&d, fonts(), &PdfOptions::default()).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    let (lp, nums) = pages(&pdf);
    assert_eq!(nums.len(), 2, "пропущенный слайд не попадает в PDF");
    assert_eq!(media_box(&lp, nums[0]), (1920.0, 1080.0));

    let all = export_pdf(&d, fonts(), &PdfOptions { include_skipped: true, ..Default::default() }).unwrap();
    assert_eq!(pages(&all).1.len(), 3);
}

#[test]
fn text_is_real_selectable_text_with_embedded_font() {
    let d = doc(vec![
        slide_with(vec![text_box("Привет, мир", Frame::new(100.0, 100.0, 1200.0, 200.0))]),
        slide_with(vec![text_box("Второй слайд", Frame::new(100.0, 100.0, 1200.0, 200.0))]),
    ]);
    let pdf = export_pdf(&d, fonts(), &PdfOptions::default()).unwrap();
    let (lp, nums) = pages(&pdf);
    let first = lp.extract_text(&[nums[0]]).unwrap();
    let second = lp.extract_text(&[nums[1]]).unwrap();
    assert!(first.contains("Привет, мир"), "текст первой страницы: {first:?}");
    assert!(second.contains("Второй слайд"), "текст второй страницы: {second:?}");
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("/FontFile2") || raw.contains("/FontFile3"), "шрифт встроен");
}

#[test]
fn notes_option_adds_notes_text_under_slide() {
    let mut s = Slide::new(layout_ids::BLANK.into());
    s.notes = "Сказать про бюджет".into();
    let d = doc(vec![Arc::new(s)]);
    let pdf = export_pdf(&d, fonts(), &PdfOptions { with_notes: true, ..Default::default() }).unwrap();
    let (lp, nums) = pages(&pdf);
    let (w, h) = media_box(&lp, nums[0]);
    assert_eq!(w, 1920.0);
    assert!(h > 1080.0, "страница выше слайда: {h}");
    assert!(lp.extract_text(&[nums[0]]).unwrap().contains("Сказать про бюджет"));

    let plain = export_pdf(&d, fonts(), &PdfOptions::default()).unwrap();
    let (lp, nums) = pages(&plain);
    assert!(!lp.extract_text(&[nums[0]]).unwrap().contains("бюджет"), "без опции заметок нет");
}

#[test]
fn shapes_images_gradients_and_shadows_export_without_errors() {
    let png = {
        let mut buf = Vec::new();
        let img = image::RgbaImage::from_pixel(4, 2, image::Rgba([200, 30, 30, 255]));
        image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png).unwrap();
        buf
    };
    let mut d = doc(vec![]);
    let media = d.media.insert(png, "image/png", Some((4, 2)));
    let mut shape = SlideObject::shape(Frame::new(100.0, 100.0, 400.0, 300.0), ShapeGeometry::Ellipse, Fill::LinearGradient {
        angle: 45.0,
        stops: vec![GradientStop { midpoint: None, offset: 0.0, color: Color::rgb(255, 0, 0) }, GradientStop { midpoint: None, offset: 1.0, color: Color::rgba(0, 0, 255, 128) }],
    });
    shape.shadow = Some(Shadow::drop(Color::rgba(0, 0, 0, 128), 10.0, 10.0, 20.0));
    shape.frame.rotation = 30.0;
    shape.opacity = 0.7;
    if let ObjectContent::Shape(s) = &mut shape.content {
        s.stroke = Some(Stroke { color: Color::BLACK, width: 4.0, dash: DashStyle::Dash });
    }
    let mut image = SlideObject::image(Frame::new(600.0, 100.0, 300.0, 300.0), media.clone());
    if let ObjectContent::Image(i) = &mut image.content {
        i.crop = Some(Crop { left: 0.1, top: 0.0, right: 0.1, bottom: 0.0 });
    }
    let mut bg = Slide::new(layout_ids::BLANK.into());
    bg.background = Some(Fill::Image { media, fit: ImageFit::Cover, scale: None, tint: None });
    d.presentation.slides = vec![slide_with(vec![shape, image]), Arc::new(bg)];
    let pdf = export_pdf(&d, fonts(), &PdfOptions::default()).unwrap();
    let (lp, nums) = pages(&pdf);
    assert_eq!(nums.len(), 2);
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("/Image"), "картинка встроена");
    drop(lp);
}

/// Ширины встроенных картинок PDF.
fn image_widths(pdf: &[u8]) -> Vec<i64> {
    let d = lopdf::Document::load_mem(pdf).unwrap();
    d.objects
        .values()
        .filter_map(|o| o.as_stream().ok())
        .filter(|s| s.dict.get(b"Subtype").and_then(|v| v.as_name()).map(|n| n == b"Image").unwrap_or(false))
        .filter_map(|s| s.dict.get(b"Width").ok()?.as_i64().ok())
        .collect()
}

#[test]
fn image_quality_like_keynote_good_shrinks_big_pictures_best_keeps_them() {
    let jpeg = {
        let mut buf = Vec::new();
        let img = image::RgbImage::from_fn(2000, 1000, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 90]));
        image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Jpeg).unwrap();
        buf
    };
    let mut d = doc(vec![]);
    let media = d.media.insert(jpeg, "image/jpeg", Some((2000, 1000)));
    d.presentation.slides = vec![slide_with(vec![SlideObject::image(Frame::new(100.0, 100.0, 400.0, 200.0), media)])];
    let export = |quality| export_pdf(&d, fonts(), &PdfOptions { quality, ..Default::default() }).unwrap();

    assert_eq!(PdfOptions::default().quality, ImageQuality::Good, "по умолчанию «Хорошее», как у Keynote");
    let good = image_widths(&export(ImageQuality::Good));
    let better = image_widths(&export(ImageQuality::Better));
    let best = image_widths(&export(ImageQuality::Best));
    assert_eq!(good, vec![400], "«Хорошее»: пиксель на точку слайда");
    assert_eq!(better, vec![800], "«Лучшее»: два пикселя на точку");
    assert_eq!(best, vec![2000], "«Наилучшее»: картинка как есть");
    // Маленькая картинка не растягивается.
    let mut small = doc(vec![]);
    let png = {
        let mut buf = Vec::new();
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(50, 25, image::Rgb([1, 2, 3]))).write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png).unwrap();
        buf
    };
    let m = small.media.insert(png, "image/png", Some((50, 25)));
    small.presentation.slides = vec![slide_with(vec![SlideObject::image(Frame::new(0.0, 0.0, 400.0, 200.0), m)])];
    assert_eq!(image_widths(&export_pdf(&small, fonts(), &PdfOptions::default()).unwrap()), vec![50]);
}

/// Образец для сверки «PDF совпадает с окном»: пишет sample.pdf и sample.png
/// (картинка окна) в папку из `MK_PDF_OUT`. Запуск вручную: `--ignored`.
#[test]
#[ignore]
fn write_visual_sample() {
    let Ok(out) = std::env::var("MK_PDF_OUT") else { return };
    let mut title = TextContent::new(TextRole::Title, "Квартальный отчёт");
    title.char_style.bold = Some(true);
    title.paragraph_style.bullet = Some(Bullet::None);
    let mut body = TextContent::new(TextRole::Body, "Выручка выросла на 12%\nКлиентов стало больше\nКурсив и обычный текст");
    body.char_style.italic = Some(true);
    let mut shape = SlideObject::shape(Frame::new(1250.0, 420.0, 450.0, 320.0), ShapeGeometry::Ellipse, Fill::LinearGradient {
        angle: 45.0,
        stops: vec![GradientStop { midpoint: None, offset: 0.0, color: Color::rgb(255, 120, 0) }, GradientStop { midpoint: None, offset: 1.0, color: Color::rgb(40, 60, 220) }],
    });
    shape.shadow = Some(Shadow::drop(Color::rgba(0, 0, 0, 120), 12.0, 16.0, 24.0));
    shape.frame.rotation = 15.0;
    if let ObjectContent::Shape(s) = &mut shape.content {
        s.stroke = Some(Stroke { color: Color::BLACK, width: 6.0, dash: DashStyle::Dash });
    }
    let d = doc(vec![slide_with(vec![
        SlideObject::text(Frame::new(120.0, 80.0, 1680.0, 200.0), title),
        SlideObject::text(Frame::new(120.0, 360.0, 1000.0, 500.0), body),
        shape,
    ])]);
    let pdf = export_pdf(&d, fonts(), &PdfOptions::default()).unwrap();
    std::fs::write(format!("{out}/sample.pdf"), pdf).unwrap();
    let p = &d.presentation;
    let scene = mk_render::slide_scene(p, &p.slides[0], fonts(), &Default::default());
    let png = mk_render::rasterize_png(&scene, &d.media, fonts(), 1920).unwrap();
    std::fs::write(format!("{out}/sample.png"), png).unwrap();
}

/// Все потоки (страница и её XObject): тройки чисел перед sc/scn/rg.
fn fill_colors(lp: &lopdf::Document) -> Vec<Vec<f32>> {
    let mut colors: Vec<Vec<f32>> = Vec::new();
    for obj in lp.objects.values() {
        let Ok(stream) = obj.as_stream() else { continue };
        let bytes = stream.decompressed_content().unwrap_or_else(|_| stream.content.clone());
        let text = String::from_utf8_lossy(&bytes).to_string();
        let tokens: Vec<&str> = text.split_whitespace().collect();
        for (i, t) in tokens.iter().enumerate() {
            if i >= 3 && matches!(*t, "sc" | "scn" | "rg") {
                if let Ok(c) = tokens[i - 3..i].iter().map(|v| v.parse::<f32>()).collect::<Result<Vec<_>, _>>() {
                    colors.push(c);
                }
            }
        }
    }
    colors
}

fn near(c: &[f32], want: [f32; 3]) -> bool {
    c.len() == 3 && c.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.006)
}

#[test]
fn document_p3_colors_go_to_pdf_as_srgb_like_keynote() {
    // Keynote пишет синий темы 71,159,248 (P3) в PDF как sRGB ≈ 0 0.634 1.
    let shape = SlideObject::shape(Frame::new(100.0, 100.0, 400.0, 300.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(71, 159, 248)));
    let pdf = export_pdf(&doc(vec![slide_with(vec![shape])]), fonts(), &PdfOptions::default()).unwrap();
    let (lp, _) = pages(&pdf);
    let colors = fill_colors(&lp);
    assert!(colors.iter().any(|c| near(c, [0.0, 0.635, 1.0])), "синий в sRGB: {colors:?}");
    assert!(!colors.iter().any(|c| near(c, [0.278, 0.624, 0.973])), "числа P3 без пересчёта не пишем: {colors:?}");
}

#[test]
fn each_build_stage_is_its_own_page() {
    let first = text_box("Первый", Frame::new(100.0, 100.0, 1200.0, 200.0));
    let second = text_box("Второй", Frame::new(100.0, 400.0, 1200.0, 200.0));
    let (a, b) = (first.id.clone(), second.id.clone());
    let staged = slide_with(vec![first, second]);
    let d = doc(vec![staged.clone(), slide_with(vec![])]);
    let stage = |hidden: &[&ObjectId]| mk_render::BuildStage { hidden: hidden.iter().map(|o| o.as_str().to_string()).collect(), ..Default::default() };
    let options = PdfOptions { build_stages: [(staged.id.clone(), vec![stage(&[&a, &b]), stage(&[&b]), stage(&[])])].into(), ..Default::default() };
    let pdf = export_pdf(&d, fonts(), &options).unwrap();
    let (lp, nums) = pages(&pdf);
    assert_eq!(nums.len(), 4, "три стадии слайда и слайд без анимаций");
    let text = |i: usize| lp.extract_text(&[nums[i]]).unwrap();
    assert!(!text(0).contains("Первый") && !text(0).contains("Второй"));
    assert!(text(1).contains("Первый") && !text(1).contains("Второй"));
    assert!(text(2).contains("Первый") && text(2).contains("Второй"));
}

#[test]
fn accessibility_tags_text_paragraphs_and_image_descriptions() {
    let png = {
        let mut buf = Vec::new();
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(50, 25, image::Rgb([1, 2, 3]))).write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png).unwrap();
        buf
    };
    let mut d = doc(vec![]);
    let media = d.media.insert(png, "image/png", Some((50, 25)));
    let mut picture = SlideObject::image(Frame::new(100.0, 500.0, 400.0, 200.0), media);
    if let ObjectContent::Image(i) = &mut picture.content {
        i.description = "Кот на окне".into();
    }
    d.presentation.slides = vec![slide_with(vec![text_box("Привет, мир", Frame::new(100.0, 100.0, 1200.0, 200.0)), picture])];

    let tagged = lopdf::Document::load_mem(&export_pdf(&d, fonts(), &PdfOptions { tagged: true, ..Default::default() }).unwrap()).unwrap();
    assert!(tagged.catalog().unwrap().get(b"StructTreeRoot").is_ok(), "есть дерево разметки");
    let elements: Vec<(String, Option<String>)> = tagged
        .objects
        .values()
        .filter_map(|o| o.as_dict().ok())
        .filter(|dict| dict.get(b"Type").and_then(|t| t.as_name()).ok() == Some(&b"StructElem"[..]))
        .map(|dict| {
            let kind = String::from_utf8_lossy(dict.get(b"S").unwrap().as_name().unwrap()).into_owned();
            let alt = dict.get(b"Alt").ok().and_then(|a| lopdf::decode_text_string(a).ok());
            (kind, alt)
        })
        .collect();
    assert!(elements.iter().any(|(k, _)| k == "P"), "текст — абзацем: {elements:?}");
    assert!(elements.contains(&("Figure".into(), Some("Кот на окне".into()))), "картинка с описанием: {elements:?}");

    let plain = lopdf::Document::load_mem(&export_pdf(&d, fonts(), &PdfOptions::default()).unwrap()).unwrap();
    assert!(plain.catalog().unwrap().get(b"StructTreeRoot").is_err(), "без «Универсального доступа» разметки нет");
}

/// Описания фигур (`Alt` у `Figure`) в размеченном PDF.
fn figure_alts(pdf: &[u8]) -> Vec<String> {
    let d = lopdf::Document::load_mem(pdf).unwrap();
    d.objects
        .values()
        .filter_map(|o| o.as_dict().ok())
        .filter(|dict| dict.get(b"Type").and_then(|t| t.as_name()).ok() == Some(&b"StructElem"[..]) && dict.get(b"S").and_then(|s| s.as_name()).ok() == Some(&b"Figure"[..]))
        .filter_map(|dict| dict.get(b"Alt").ok().and_then(|a| lopdf::decode_text_string(a).ok()))
        .collect()
}

#[test]
fn gallery_in_pdf_describes_the_first_image_it_shows() {
    // В PDF галерея — с первого кадра, как начинает показ Keynote; описание тоже его, а не кадра из редактора.
    let png = {
        let mut buf = Vec::new();
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(50, 25, image::Rgb([1, 2, 3]))).write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png).unwrap();
        buf
    };
    let mut d = doc(vec![]);
    let media = d.media.insert(png, "image/png", Some((50, 25)));
    let mut g = GalleryObject::new();
    g.images = ["Утро", "Закат"]
        .iter()
        .map(|t| {
            let mut i = GalleryImage::new(media.clone());
            i.description = t.to_string();
            i
        })
        .collect();
    g.current = 1;
    d.presentation.slides = vec![slide_with(vec![SlideObject::gallery(Frame::new(100.0, 200.0, 800.0, 400.0), g)])];
    let alts = figure_alts(&export_pdf(&d, fonts(), &PdfOptions { tagged: true, ..Default::default() }).unwrap());
    assert!(alts.contains(&"Утро".to_string()) && !alts.contains(&"Закат".to_string()), "{alts:?}");
}

#[test]
fn formatted_notes_keep_their_size_in_pdf() {
    let page_height = |body: Option<TextBody>| {
        let mut s = Slide::new(layout_ids::BLANK.into());
        s.notes = "Сказать про бюджет".into();
        s.notes_body = body;
        let pdf = export_pdf(&doc(vec![Arc::new(s)]), fonts(), &PdfOptions { with_notes: true, ..Default::default() }).unwrap();
        let (lp, nums) = pages(&pdf);
        assert!(lp.extract_text(&[nums[0]]).unwrap().contains("бюджет"));
        media_box(&lp, nums[0]).1
    };
    let mut big = TextBody::plain("Сказать про бюджет");
    big.paragraphs[0].runs[0].style.font_size = Some(66.0);
    big.paragraphs[0].runs[0].style.bold = Some(true);
    assert!(page_height(Some(big)) > page_height(None) + 40.0, "крупный кегль заметок виден и в PDF");
}

#[test]
fn contact_shadow_goes_into_pdf_as_picture() {
    let mut d = doc(vec![]);
    let mut shape = SlideObject::shape(Frame::new(100.0, 100.0, 400.0, 300.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(60, 130, 246)));
    shape.shadow = Some(Shadow::keynote(Some(ShadowKind::Contact { perspective: 10.0 })));
    d.presentation.slides = vec![slide_with(vec![shape])];
    let with = image_widths(&export_pdf(&d, fonts(), &PdfOptions::default()).unwrap()).len();
    let mut plain = d.clone();
    Arc::make_mut(&mut plain.presentation.slides[0]).objects[0].shadow = None;
    let without = image_widths(&export_pdf(&plain, fonts(), &PdfOptions::default()).unwrap()).len();
    assert!(with > without, "размытое пятно — картинкой: {with} против {without}");
}

#[test]
fn print_without_slide_background_leaves_the_page_white() {
    let mut s = Slide::new(layout_ids::BLANK.into());
    s.background = Some(Fill::solid(Color::rgb(255, 0, 0)));
    let d = doc(vec![Arc::new(s)]);
    let red = |options: &PdfOptions| {
        let pdf = export_pdf(&d, fonts(), options).unwrap();
        let (file, nums) = pages(&pdf);
        let content = String::from_utf8_lossy(&file.get_page_content(file.get_pages()[&nums[0]])).into_owned();
        content.contains("1 0 0 sc") || content.contains("1 0 0 rg")
    };
    assert!(red(&PdfOptions::default()), "фон слайда в PDF");
    assert!(!red(&PdfOptions { without_background: true, ..Default::default() }), "без фона — белая страница");
}

#[test]
fn print_without_background_turns_light_text_black_like_keynote() {
    // Keynote печатает белый текст тёмной темы без фона чёрным: иначе на белом листе его не видно.
    let coloured = |text: &str, y: f64, color: Color| {
        let mut c = TextContent::new(TextRole::Body, text);
        c.paragraph_style.bullet = Some(Bullet::None);
        c.char_style.color = Some(color);
        SlideObject::text(Frame::new(100.0, y, 1200.0, 200.0), c)
    };
    let mut s = Slide::new(layout_ids::BLANK.into());
    s.background = Some(Fill::solid(Color::BLACK));
    let mut lined = coloured("Подчёркнуто и зачёркнуто", 700.0, Color::rgb(255, 255, 0));
    if let ObjectContent::Text(t) = &mut lined.content {
        t.text.char_style.underline = Some(true);
        t.text.char_style.strikethrough = Some(true);
    }
    s.objects = vec![coloured("Итоги года", 100.0, Color::rgb(255, 255, 0)), coloured("Выручка", 400.0, Color::rgb(128, 0, 0)), lined];
    let d = doc(vec![Arc::new(s)]);
    let colors = |options: &PdfOptions| fill_colors(&pages(&export_pdf(&d, fonts(), options).unwrap()).0);
    let yellow = |c: &Vec<f32>| c.len() == 3 && c[0] > 0.9 && c[1] > 0.9 && c[2] < 0.2;
    assert!(colors(&PdfOptions::default()).iter().any(yellow), "с фоном текст своим цветом");
    let plain = colors(&PdfOptions { without_background: true, ..Default::default() });
    assert!(!plain.iter().any(yellow), "светлый текст, подчёркивание и зачёркивание без фона не остаются светлыми: {plain:?}");
    assert!(plain.iter().any(|c| near(c, [0.0, 0.0, 0.0])), "он чёрный: {plain:?}");
    assert!(plain.iter().any(|c| c.len() == 3 && c[0] > 0.4 && c[1] < 0.1), "тёмный текст своим цветом: {plain:?}");
}

#[test]
fn print_without_background_inks_light_text_outline_black() {
    // Контур букв — тем же правилом, что сами буквы: светлый на белом листе становится чёрным.
    let mut c = TextContent::new(TextRole::Body, "Контур");
    c.paragraph_style.bullet = Some(Bullet::None);
    c.char_style.color = Some(Color::rgb(255, 255, 0));
    c.char_style.outline = Some(TextOutline { on: true, color: Color::rgb(0, 255, 255), width: 3.0, dash: DashStyle::Solid });
    let mut s = Slide::new(layout_ids::BLANK.into());
    s.background = Some(Fill::solid(Color::BLACK));
    s.objects = vec![SlideObject::text(Frame::new(100.0, 100.0, 1200.0, 300.0), c)];
    let d = doc(vec![Arc::new(s)]);
    let colors = |without_background: bool| paint_colors(&pages(&export_pdf(&d, fonts(), &PdfOptions { without_background, ..Default::default() }).unwrap()).0);
    let cyan = |c: &Vec<f32>| c.len() == 3 && c[0] < 0.3 && c[1] > 0.8 && c[2] > 0.8;
    assert!(colors(false).iter().any(cyan), "с фоном контур своим цветом");
    let plain = colors(true);
    assert!(!plain.iter().any(cyan), "без фона светлого контура нет: {plain:?}");
    assert!(plain.iter().any(|c| near(c, [0.0, 0.0, 0.0])), "он чёрный: {plain:?}");
}

/// Цвета заливки и обводки страниц PDF.
fn paint_colors(lp: &lopdf::Document) -> Vec<Vec<f32>> {
    let mut colors = Vec::new();
    for obj in lp.objects.values() {
        let Ok(stream) = obj.as_stream() else { continue };
        let bytes = stream.decompressed_content().unwrap_or_else(|_| stream.content.clone());
        let text = String::from_utf8_lossy(&bytes).to_string();
        let tokens: Vec<&str> = text.split_whitespace().collect();
        for (i, t) in tokens.iter().enumerate() {
            if i >= 3 && matches!(*t, "sc" | "scn" | "rg" | "SC" | "SCN" | "RG") {
                if let Ok(c) = tokens[i - 3..i].iter().map(|v| v.parse::<f32>()).collect::<Result<Vec<_>, _>>() {
                    colors.push(c);
                }
            }
        }
    }
    colors
}

#[test]
fn print_without_background_drops_shape_fills_and_inks_outlines_black_like_keynote() {
    // Keynote 14 без фона (замер kf2, 30.11): у фигур пропадает любая заливка —
    // сплошная, градиент, картинка, светлая и тёмная; обводка остаётся, но чёрная.
    let mut s = Slide::new(layout_ids::BLANK.into());
    s.background = Some(Fill::solid(Color::BLACK));
    let mut solid = SlideObject::shape(Frame::new(80.0, 260.0, 400.0, 300.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(250, 200, 0)));
    if let ObjectContent::Shape(sh) = &mut solid.content {
        sh.stroke = Some(Stroke { color: Color::rgb(230, 10, 10), width: 8.0, dash: DashStyle::Solid });
    }
    let gradient = SlideObject::shape(Frame::new(540.0, 260.0, 400.0, 300.0), ShapeGeometry::Rectangle, Fill::LinearGradient {
        angle: 90.0,
        stops: vec![GradientStop { midpoint: None, offset: 0.0, color: Color::rgb(20, 200, 20) }, GradientStop { midpoint: None, offset: 1.0, color: Color::rgb(20, 20, 200) }],
    });
    s.objects = vec![solid, gradient];
    let d = doc(vec![Arc::new(s)]);
    let print = |without_background: bool| export_pdf(&d, fonts(), &PdfOptions { without_background, ..Default::default() }).unwrap();
    // Цвета документа идут в PDF пересчитанными в sRGB: сверяем по оттенку.
    let yellow = |c: &Vec<f32>| c.len() == 3 && c[0] > 0.9 && (0.65..0.9).contains(&c[1]) && c[2] < 0.15;
    let red = |c: &Vec<f32>| c.len() == 3 && c[0] > 0.8 && c[1] < 0.15 && c[2] < 0.15;
    let with = print(false);
    let colors = paint_colors(&pages(&with).0);
    assert!(colors.iter().any(yellow) && colors.iter().any(red), "с фоном фигуры как есть: {colors:?}");
    assert!(String::from_utf8_lossy(&with).contains("/ShadingType"), "с фоном градиент есть");
    let without = print(true);
    let colors = paint_colors(&pages(&without).0);
    assert!(!colors.iter().any(yellow), "заливки фигуры нет: {colors:?}");
    assert!(!colors.iter().any(red), "обводка не красная: {colors:?}");
    assert!(colors.iter().any(|c| near(c, [0.0, 0.0, 0.0])), "обводка чёрная: {colors:?}");
    assert!(!String::from_utf8_lossy(&without).contains("/ShadingType"), "градиентной заливки нет");
}

#[test]
fn print_without_background_drops_table_cell_fills_and_inks_borders_black_like_keynote() {
    // Keynote 14 без фона (замер kh2, 30.11): жёлтая шапка и синее тело таблицы
    // пропадают, красные и синие границы ячеек печатаются чёрными.
    let red = Stroke { color: Color::rgb(230, 10, 10), width: 4.0, dash: DashStyle::Solid };
    let cell = |text: &str, fill: Color| {
        let mut c = TableCell::new(text);
        c.fill = Fill::solid(fill);
        c.borders = Some(CellBorders { top: Some(red.clone()), right: Some(red.clone()), bottom: Some(red.clone()), left: Some(red.clone()) });
        c
    };
    let rows = vec![
        TableRow { height: 100.0, cells: vec![cell("Год", Color::rgb(250, 200, 0)), cell("План", Color::rgb(250, 200, 0))] },
        TableRow { height: 100.0, cells: vec![cell("2026", Color::rgb(250, 200, 0)), cell("14", Color::rgb(250, 200, 0))] },
    ];
    // Заливка «Выделения по условию» — тоже заливка ячейки (замечание R2): без фона пропадает.
    let mut rows = rows;
    let ruled = &mut rows[1].cells[1];
    ruled.fill = Fill::None;
    ruled.highlights = vec![HighlightRule { condition: HighlightCondition::GreaterThan { value: 5.0 }, fill: Some(Color::rgb(20, 200, 60)), text_color: None, bold: false, italic: false }];
    let table = SlideObject::new(Frame::new(100.0, 100.0, 600.0, 200.0), ObjectContent::Table(TableObject { header_rows: 1, ..TableObject::new(vec![300.0, 300.0], rows) }));
    let mut s = Slide::new(layout_ids::BLANK.into());
    s.background = Some(Fill::solid(Color::BLACK));
    s.objects = vec![table];
    let d = doc(vec![Arc::new(s)]);
    let colors = |without_background: bool| paint_colors(&pages(&export_pdf(&d, fonts(), &PdfOptions { without_background, ..Default::default() }).unwrap()).0);
    let yellow = |c: &Vec<f32>| c.len() == 3 && c[0] > 0.9 && (0.65..0.9).contains(&c[1]) && c[2] < 0.15;
    let red = |c: &Vec<f32>| c.len() == 3 && c[0] > 0.8 && c[1] < 0.15 && c[2] < 0.15;
    let green = |c: &Vec<f32>| c.len() == 3 && c[0] < 0.3 && c[1] > 0.6 && c[2] < 0.4;
    let with = colors(false);
    assert!(with.iter().any(yellow) && with.iter().any(red) && with.iter().any(green), "с фоном таблица как есть: {with:?}");
    let without = colors(true);
    assert!(!without.iter().any(yellow), "заливки ячеек нет: {without:?}");
    assert!(!without.iter().any(green), "заливки выделения по условию нет: {without:?}");
    assert!(!without.iter().any(red), "границы не красные: {without:?}");
    assert!(without.iter().any(|c| near(c, [0.0, 0.0, 0.0])), "границы чёрные: {without:?}");
}

/// Цвета заливок (`fill`) или обводок (`!fill`) на страницах.
fn paint_colors_of(lp: &lopdf::Document, fill: bool) -> Vec<Vec<f32>> {
    let mut colors = Vec::new();
    for obj in lp.objects.values() {
        let Ok(stream) = obj.as_stream() else { continue };
        let bytes = stream.decompressed_content().unwrap_or_else(|_| stream.content.clone());
        let text = String::from_utf8_lossy(&bytes).to_string();
        let tokens: Vec<&str> = text.split_whitespace().collect();
        let ops: &[&str] = if fill { &["sc", "scn", "rg"] } else { &["SC", "SCN", "RG"] };
        for (i, t) in tokens.iter().enumerate() {
            if i >= 3 && ops.contains(t) {
                if let Ok(c) = tokens[i - 3..i].iter().map(|v| v.parse::<f32>()).collect::<Result<Vec<_>, _>>() {
                    colors.push(c);
                }
            }
        }
    }
    colors
}

#[test]
fn print_without_background_keeps_only_bar_fills_in_charts_like_keynote() {
    // Keynote 14 без фона (замер kc3/kc4, 30.11): столбцы и полосы (и с накоплением, и в смешанной)
    // остаются своим цветом с тонкой чёрной обводкой; линии — тонкие чёрные; у областей, долей
    // круговой и кольцевой, точек и пузырей заливки нет — только тонкий чёрный контур.
    let yellow_c = Color::rgb(250, 200, 0);
    let blue_c = Color::rgb(30, 40, 130);
    let chart = |kind: ChartKind| {
        let mut c = ChartObject::sample(kind);
        c.colors = vec![yellow_c, blue_c, yellow_c, blue_c, yellow_c, blue_c];
        c.legend = false;
        let mut s = Slide::new(layout_ids::BLANK.into());
        s.background = Some(Fill::solid(Color::BLACK));
        s.objects = vec![SlideObject::new(Frame::new(100.0, 100.0, 1200.0, 600.0), ObjectContent::Chart(c))];
        doc(vec![Arc::new(s)])
    };
    let yellow = |c: &Vec<f32>| c.len() == 3 && c[0] > 0.9 && (0.65..0.9).contains(&c[1]) && c[2] < 0.15;
    let blue = |c: &Vec<f32>| c.len() == 3 && c[0] < 0.25 && c[1] < 0.3 && c[2] > 0.4;
    let black = |c: &Vec<f32>| near(c, [0.0, 0.0, 0.0]);
    let printed = |d: &Document, without_background: bool, fill: bool| {
        paint_colors_of(&pages(&export_pdf(d, fonts(), &PdfOptions { without_background, ..Default::default() }).unwrap()).0, fill)
    };
    for kind in [ChartKind::Column, ChartKind::StackedBar] {
        let d = chart(kind);
        let fills = printed(&d, true, true);
        assert!(fills.iter().any(yellow) && fills.iter().any(blue), "{kind:?}: столбцы своим цветом: {fills:?}");
        let strokes = printed(&d, true, false).into_iter().filter(|c| black(c)).count();
        let before = printed(&d, false, false).into_iter().filter(|c| black(c)).count();
        assert!(strokes > before, "{kind:?}: у столбцов чёрная обводка: {strokes} против {before}");
    }
    for kind in [ChartKind::Line, ChartKind::Area, ChartKind::Pie, ChartKind::Donut, ChartKind::Scatter, ChartKind::Bubble] {
        let d = chart(kind);
        let with = [printed(&d, false, true), printed(&d, false, false)].concat();
        assert!(with.iter().any(yellow), "{kind:?}: с фоном серия своим цветом: {with:?}");
        let without = [printed(&d, true, true), printed(&d, true, false)].concat();
        assert!(!without.iter().any(yellow) && !without.iter().any(blue), "{kind:?}: без фона серия не цветная: {without:?}");
        assert!(printed(&d, true, false).iter().any(black), "{kind:?}: контур чёрный: {without:?}");
    }
    // Сетка и оси тёмной темы — цвет её светлого текста; на белом листе Keynote оставляет их видимыми.
    let mut d = chart(ChartKind::Column);
    Arc::make_mut(&mut d.presentation.theme).palette.text = Color::WHITE;
    let white = |c: &Vec<f32>| c.len() == 3 && c.iter().all(|v| *v > 0.9);
    assert!(printed(&d, false, false).iter().any(white), "с фоном сетка и оси светлые");
    let without = printed(&d, true, false);
    assert!(!without.iter().any(white), "без фона светлых линий нет: {without:?}");
}

fn a4_sheet(margins: bool, numbers: bool, name_date: Option<&str>) -> PdfOptions {
    PdfOptions { sheet: Some(PrintSheet { paper: Size::new(842.0, 595.0), margins, slide_numbers: numbers, name_date: name_date.map(str::to_string) }), ..Default::default() }
}

#[test]
fn print_sheet_page_is_paper_with_slide_number_and_name_date_like_keynote() {
    let d = doc(vec![slide_with(vec![]), slide_with(vec![])]);
    let pdf = export_pdf(&d, fonts(), &a4_sheet(true, true, Some("Проверка PDF - 30 ноября 2026 г."))).unwrap();
    let (lp, nums) = pages(&pdf);
    assert_eq!(media_box(&lp, nums[0]), (842.0, 595.0), "страница — лист бумаги");
    let second = lp.extract_text(&[nums[1]]).unwrap();
    assert!(second.contains('2'), "номер второго слайда: {second:?}");
    assert!(second.contains("30 ноября 2026"), "имя и дата: {second:?}");
    // Без полей, номеров и подписи — страница по слайду, как раньше.
    let plain = export_pdf(&d, fonts(), &a4_sheet(false, false, None)).unwrap();
    let (lp, nums) = pages(&plain);
    assert_eq!(media_box(&lp, nums[0]), (1920.0, 1080.0));
}

#[test]
fn print_comments_draw_stickies_with_comment_text_only_when_asked() {
    let mut s = Slide::new(layout_ids::BLANK.into());
    s.comments.push(SlideComment { id: CommentId::random(), author: "Анна".into(), created: "2026-11-30T10:00:00Z".into(), text: "Поправить заголовок".into(), object: None, x: 960.0, y: 540.0 });
    let d = doc(vec![Arc::new(s)]);
    let text = |comments: bool| {
        let pdf = export_pdf(&d, fonts(), &PdfOptions { comments, ..Default::default() }).unwrap();
        let (lp, nums) = pages(&pdf);
        lp.extract_text(&[nums[0]]).unwrap()
    };
    assert!(text(true).contains("Поправить заголовок"), "текст стикера в PDF");
    assert!(!text(false).contains("Поправить"), "без галочки стикеров нет");
}

#[test]
fn selected_slides_print_alone_with_their_own_numbers_skipped_too_like_keynote() {
    let mut skipped = Slide::new(layout_ids::BLANK.into());
    skipped.skipped = true;
    skipped.objects = vec![text_box("Пропущенный", Frame::new(100.0, 100.0, 1200.0, 200.0))];
    let skipped = Arc::new(skipped);
    let first = slide_with(vec![text_box("Первый", Frame::new(100.0, 100.0, 1200.0, 200.0))]);
    let third = slide_with(vec![text_box("Третий", Frame::new(100.0, 100.0, 1200.0, 200.0))]);
    let d = doc(vec![first, skipped.clone(), third.clone()]);
    let options = PdfOptions { only_slides: Some([skipped.id.clone(), third.id.clone()].into()), ..a4_sheet(false, true, None) };
    let pdf = export_pdf(&d, fonts(), &options).unwrap();
    let (lp, nums) = pages(&pdf);
    assert_eq!(nums.len(), 2, "только выбранные, пропущенный среди них тоже");
    let a = lp.extract_text(&[nums[0]]).unwrap();
    let b = lp.extract_text(&[nums[1]]).unwrap();
    assert!(a.contains("Пропущенный") && a.contains('2'), "второй слайд с номером 2: {a:?}");
    assert!(b.contains("Третий") && b.contains('3') && !b.contains("Первый"), "третий с номером 3: {b:?}");
    let gone = PdfOptions { only_slides: Some([SlideId::from("нет-такого")].into()), ..Default::default() };
    assert_eq!(pages(&export_pdf(&d, fonts(), &gone).unwrap()).1.len(), 2, "выбранных уже нет — все показываемые слайды");
}
