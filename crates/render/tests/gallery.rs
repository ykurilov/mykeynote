//! «Галерея изображений» на слайде, как в Keynote 14.5: в рамке виден один кадр (заполняет рамку),
//! под рамкой — подпись кадра и точки кадров; пустая галерея — серая рамка с подсказкой.
use std::sync::{Arc, OnceLock};

use mk_model::*;
use mk_render::*;
use mk_themes::{default_theme, new_presentation};

fn fonts() -> &'static FontLibrary {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    FONTS.get_or_init(FontLibrary::bundled_only)
}

fn walk<'a>(nodes: &'a [Node], out: &mut Vec<&'a Node>) {
    for n in nodes {
        out.push(n);
        if let Node::Group(g) = n {
            walk(&g.children, out);
        }
    }
}

fn all(scene: &Scene) -> Vec<&Node> {
    let mut out = Vec::new();
    walk(&scene.nodes, &mut out);
    out
}

fn texts(scene: &Scene) -> String {
    all(scene).into_iter().filter_map(|n| if let Node::Glyphs(r) = n { Some(r.text.clone()) } else { None }).collect::<Vec<_>>().join("|")
}

fn images(scene: &Scene) -> Vec<&ImageNode> {
    all(scene).into_iter().filter_map(|n| if let Node::Image(i) = n { Some(i) } else { None }).collect()
}

fn filled(scene: &Scene, color: Color) -> usize {
    all(scene).into_iter().filter(|n| matches!(n, Node::Path(p) if p.fill == Some(Paint::Solid(color)))).count()
}

fn slide_with(g: GalleryObject, caption: Option<&str>) -> (Presentation, ObjectId) {
    let mut p = new_presentation(default_theme());
    let mut o = SlideObject::gallery(Frame::new(94.0, 215.0, 1731.0, 609.0), g);
    o.caption = caption.map(gallery_caption_text);
    let id = o.id.clone();
    Arc::make_mut(&mut p.slides[0]).objects = vec![o];
    (p, id)
}

fn scene(p: &Presentation, prompts: bool) -> Scene {
    slide_scene(p, &p.slides[0], fonts(), &SceneOptions { prompts, ..Default::default() })
}

fn three() -> GalleryObject {
    let mut g = GalleryObject::new();
    g.images = ["a", "b", "c"].map(|m| GalleryImage::new(MediaId(m.into()))).to_vec();
    g
}

#[test]
fn виден_один_текущий_кадр_и_он_заполняет_рамку() {
    let mut g = three();
    g.current = 1;
    let (p, _) = slide_with(g, None);
    let s = scene(&p, true);
    let imgs = images(&s);
    assert_eq!(imgs.len(), 1, "в рамке виден только текущий кадр");
    let i = imgs[0];
    assert_eq!(i.media.0, "b");
    assert_eq!(i.fit, ImageFit::Cover, "кадр заполняет рамку с обрезкой, как у Keynote");
    assert_eq!((i.x, i.y, i.width, i.height), (0.0, 0.0, 1731.0, 609.0));
}

#[test]
fn у_каждого_кадра_своя_подпись_она_меняется_вместе_с_кадром() {
    let mut g = three();
    g.images[2].caption = Some(gallery_caption_text("Закат"));
    let (mut p, id) = slide_with(g, Some("Утро"));
    let t = texts(&scene(&p, true));
    assert!(t.contains("Утро") && !t.contains("Закат"), "{t}");
    let o = Arc::make_mut(&mut p.slides[0]).objects.iter_mut().find(|o| o.id == id).unwrap();
    o.show_gallery_image(2);
    let t = texts(&scene(&p, true));
    assert!(t.contains("Закат") && !t.contains("Утро"), "видна подпись нового кадра: {t}");
    let o = &p.slides[0].objects[0];
    let ObjectContent::Gallery(g) = &o.content else { unreachable!() };
    assert_eq!(g.images[0].caption.as_ref().map(|c| c.body.text()), Some("Утро".to_string()), "подпись прежнего кадра сохранена в нём");
    // Кадр без своей подписи показывает «Подпись».
    let o = &mut Arc::make_mut(&mut p.slides[0]).objects[0];
    o.show_gallery_image(1);
    assert!(texts(&scene(&p, true)).contains("Подпись"));
}

#[test]
fn единая_подпись_не_меняется_при_смене_кадра() {
    let mut g = three();
    g.caption_per_image = false;
    g.images[2].caption = Some(gallery_caption_text("Закат"));
    let (mut p, _) = slide_with(g, Some("Отпуск"));
    Arc::make_mut(&mut p.slides[0]).objects[0].show_gallery_image(2);
    let t = texts(&scene(&p, false));
    assert!(t.contains("Отпуск") && !t.contains("Закат"), "{t}");
}

#[test]
fn точки_кадров_под_подписью_только_в_редакторе() {
    let mut g = three();
    g.current = 1;
    let (p, _) = slide_with(g, Some("Подпись"));
    // Точки: текущая тёмная, остальные светлые — по одной на кадр.
    let dark = filled(&scene(&p, true), GALLERY_DOT_CURRENT);
    let light = filled(&scene(&p, true), GALLERY_DOT_OTHER);
    assert_eq!((dark, light), (1, 2));
    assert_eq!(filled(&scene(&p, false), GALLERY_DOT_CURRENT) + filled(&scene(&p, false), GALLERY_DOT_OTHER), 0, "на показе и в PDF точек нет");
}

#[test]
fn пустая_галерея_серая_с_подсказкой_в_редакторе() {
    let (p, _) = slide_with(GalleryObject::new(), Some("Подпись"));
    let editor = scene(&p, true);
    assert_eq!(filled(&editor, GALLERY_EMPTY_FILL), 1, "серая рамка #EEEEF3, замер Keynote 14.5");
    assert!(texts(&editor).contains("Перетащите изображения сюда"), "{}", texts(&editor));
    let show = scene(&p, false);
    assert!(!texts(&show).contains("Перетащите"), "подсказка только в редакторе");
}

/// Группы кадра `k` на показе (кадр и его подпись), ключ стадии — `объект$iK`.
fn frame_parts(scene: &Scene, k: u32) -> Vec<&GroupNode> {
    all(scene).into_iter().filter_map(|n| if let Node::Group(g) = n { (g.chart_part == Some(ChartPart::GalleryImage(k))).then_some(g) } else { None }).collect()
}

fn group_texts(g: &GroupNode) -> String {
    let mut out = Vec::new();
    walk(&g.children, &mut out);
    out.into_iter().filter_map(|n| if let Node::Glyphs(r) = n { Some(r.text.clone()) } else { None }).collect::<Vec<_>>().join("|")
}

fn group_images(g: &GroupNode) -> Vec<String> {
    let mut out = Vec::new();
    walk(&g.children, &mut out);
    out.into_iter().filter_map(|n| if let Node::Image(i) = n { Some(i.media.0.clone()) } else { None }).collect()
}

#[test]
fn на_показе_галерея_начинается_с_первого_кадра_остальные_ждут_щелчков() {
    // Keynote 14.5 (k61, k62): в редакторе виден третий кадр, а показ открывает галерею на первом;
    // щелчок показывает следующий кадр с его подписью.
    let mut g = three();
    g.images[0].caption = Some(gallery_caption_text("Утро"));
    let (mut p, id) = slide_with(g, Some("Закат"));
    let o = &mut Arc::make_mut(&mut p.slides[0]).objects[0];
    let ObjectContent::Gallery(g) = &mut o.content else { unreachable!() };
    g.current = 2;
    let show = scene(&p, false);
    let order: Vec<String> = images(&show).iter().map(|i| i.media.0.clone()).collect();
    assert_eq!(order, ["c", "b", "a"], "все кадры на месте, первый — сверху");
    for (k, m) in ["a", "b", "c"].iter().enumerate() {
        let parts = frame_parts(&show, k as u32);
        assert_eq!(parts.iter().flat_map(|g| group_images(g)).collect::<Vec<_>>(), [m.to_string()], "кадр {k}");
    }
    let caption = |k: u32| frame_parts(&show, k).iter().map(|g| group_texts(g)).collect::<String>();
    assert!(caption(0).contains("Утро") && caption(2).contains("Закат") && caption(1).is_empty(), "{} / {} / {}", caption(0), caption(1), caption(2));
    // Стадия «после первого щелчка» прячет первый кадр.
    let stage = BuildStage { hidden: vec![format!("{}$i0", id.as_str())], ..BuildStage::default() };
    let next: Vec<String> = images(&stage_scene(&show, &stage)).iter().map(|i| i.media.0.clone()).collect();
    assert_eq!(next, ["c", "b"]);
    assert!(!texts(&stage_scene(&show, &stage)).contains("Утро"));
    let editor = scene(&p, true);
    assert_eq!(images(&editor).iter().map(|i| i.media.0.as_str()).collect::<Vec<_>>(), ["c"], "в редакторе — только выбранный кадр");
    assert!(frame_parts(&editor, 0).is_empty());
}

#[test]
fn заготовка_подпись_только_в_редакторе_а_написанная_человеком_видна_на_показе() {
    // Keynote 14.5 (k61, k62): нетронутая заготовка «Подпись» видна только в редакторе.
    let placeholder = |per_image: bool| {
        let mut g = three();
        g.caption_per_image = per_image;
        let (mut p, _) = slide_with(g, None);
        Arc::make_mut(&mut p.slides[0]).objects[0].caption = Some(gallery_caption_placeholder());
        p
    };
    for per_image in [true, false] {
        let p = placeholder(per_image);
        assert!(texts(&scene(&p, true)).contains("Подпись"), "в редакторе заготовка видна");
        assert!(!texts(&scene(&p, false)).contains("Подпись"), "на показе нет: {}", texts(&scene(&p, false)));
    }
    // Кадр без своей подписи получает заготовку, а не текст «Подпись».
    let (mut p, _) = slide_with(three(), Some("Утро"));
    Arc::make_mut(&mut p.slides[0]).objects[0].show_gallery_image(1);
    assert!(texts(&scene(&p, true)).contains("Подпись") && !texts(&scene(&p, false)).contains("Подпись"));
    // Человек сам написал ровно «Подпись» — это его текст, на показе он есть.
    let (p, _) = slide_with(three(), Some("Подпись"));
    assert!(texts(&scene(&p, false)).contains("Подпись"), "{}", texts(&scene(&p, false)));
}
