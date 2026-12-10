//! Покадровая математика смены кадра в «Галерее изображений» (Keynote 14.5):
//! «Наплыв», «Выцветание и перемещение» (`GalleryFadeAndMove.parameterGroup`:
//! `cubic-bezier(0.4, 0.2, 0.2, 1)` + дистанция перемещения), «Смещение внутрь»
//! (`GalleryMove.parameterGroup`: `cubic-bezier(0.5, 0, 0.5, 1)`).
//!
//! Формулы совпадают 1:1 с `app/src/show/galleryTransition.ts` и сверяются по
//! общему эталону `app/src/show/fixtures/galleryTransitionCases.json`.
use std::collections::{HashMap, HashSet};

use mk_model::{GalleryDirection, GalleryTransition, ObjectId};

use crate::build_stage::{stage_scene, BuildStage};
use crate::scene::{ChartPart, Node, Scene, Transform};

/// Состояние уходящего (`from`) и входящего (`to`) кадра галереи в момент `progress ∈ [0, 1]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GalleryTransitionFrame {
    pub out_dx: f32,
    pub out_opacity: f32,
    pub in_dx: f32,
    pub in_opacity: f32,
    pub out_caption_opacity: f32,
    pub in_caption_opacity: f32,
}

/// Один активный переход кадра галереи на текущем кадре экспорта фильма.
#[derive(Clone, Debug, PartialEq)]
pub struct GalleryTransitionOverlay {
    pub object: ObjectId,
    pub from_index: u32,
    pub to_index: u32,
    pub frame_x: f32,
    pub width: f32,
    pub slide_width: f32,
    pub transition: GalleryTransition,
    pub progress: f32,
}

/// Пробег уходящего и входящего кадра до края слайда (замер живого экспорта .mov Keynote 14.5:
/// уходящий кадр уходит за противоположный край слайда, входящий выезжает из-за своего края).
pub fn gallery_travel_spans(direction: GalleryDirection, frame_x: f32, frame_width: f32, slide_width: f32) -> (f32, f32) {
    let w = frame_width.max(0.0);
    let to_left = (frame_x + w).max(w);
    let to_right = (slide_width - frame_x).max(w);
    match direction {
        GalleryDirection::Left => (to_left, to_right),
        GalleryDirection::Right => (to_right, to_left),
    }
}

fn cubic_bezier_y(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for _ in 0..48 {
        let t = 0.5 * (lo + hi);
        let mt = 1.0 - t;
        let bx = 3.0 * mt * mt * t * x1 + 3.0 * mt * t * t * x2 + t * t * t;
        if bx < x {
            lo = t;
        } else {
            hi = t;
        }
    }
    let t = 0.5 * (lo + hi);
    let mt = 1.0 - t;
    3.0 * mt * mt * t * y1 + 3.0 * mt * t * t * y2 + t * t * t
}

/// Посчитать смещение и прозрачность уходящего и входящего кадра галереи на прогрессе `0..=1`
/// с равным пробегом `span` для обеих сторон.
pub fn gallery_transition_frame(transition: &GalleryTransition, span: f32, progress: f32) -> GalleryTransitionFrame {
    gallery_transition_frame_spans(transition, span, span, progress)
}

/// Посчитать смещение и прозрачность уходящего (`out_span`) и входящего (`in_span`) кадра галереи.
pub fn gallery_transition_frame_spans(
    transition: &GalleryTransition,
    out_span: f32,
    in_span: f32,
    progress: f32,
) -> GalleryTransitionFrame {
    let p = (progress as f64).clamp(0.0, 1.0);
    let os = (out_span as f64).max(0.0);
    let is = (in_span as f64).max(0.0);
    match *transition {
        GalleryTransition::None => GalleryTransitionFrame {
            out_dx: 0.0,
            out_opacity: 1.0,
            in_dx: 0.0,
            in_opacity: 0.0,
            out_caption_opacity: 1.0,
            in_caption_opacity: 0.0,
        },
        GalleryTransition::Appear => {
            let done = if p >= 1.0 { 1.0 } else { 0.0 };
            GalleryTransitionFrame {
                out_dx: 0.0,
                out_opacity: 1.0 - done,
                in_dx: 0.0,
                in_opacity: done,
                out_caption_opacity: 1.0 - done,
                in_caption_opacity: done,
            }
        }
        GalleryTransition::Dissolve { .. } => {
            // В сцене кадр `from` (k) лежит поверх `to` (k+1), поэтому при `in_opacity = 1.0`
            // и `out_opacity = 1 - e` цвета смешиваются чисто без просвечивания белого фона слайда (Keynote 14.5).
            let e = cubic_bezier_y(0.42, 0.0, 0.58, 1.0, p) as f32;
            GalleryTransitionFrame {
                out_dx: 0.0,
                out_opacity: 1.0 - e,
                in_dx: 0.0,
                in_opacity: 1.0,
                out_caption_opacity: 1.0 - e,
                in_caption_opacity: e,
            }
        }
        GalleryTransition::MoveIn { direction, .. } => {
            let sign = match direction {
                GalleryDirection::Left => 1.0,
                GalleryDirection::Right => -1.0,
            };
            let e = cubic_bezier_y(0.5, 0.0, 0.5, 1.0, p);
            GalleryTransitionFrame {
                out_dx: (-sign * os * e) as f32,
                out_opacity: 1.0,
                in_dx: (sign * is * (1.0 - e)) as f32,
                in_opacity: 1.0,
                out_caption_opacity: (1.0 - e) as f32,
                in_caption_opacity: e as f32,
            }
        }
        GalleryTransition::FadeAndMove { direction, travel_distance, .. } => {
            let sign = match direction {
                GalleryDirection::Left => 1.0,
                GalleryDirection::Right => -1.0,
            };
            let frac = travel_distance.clamp(0.0, 100.0) / 100.0;
            let e = cubic_bezier_y(0.4, 0.2, 0.2, 1.0, p);
            GalleryTransitionFrame {
                out_dx: (-sign * os * frac * e) as f32,
                out_opacity: (1.0 - e) as f32,
                in_dx: (sign * is * frac * (1.0 - e)) as f32,
                in_opacity: e as f32,
                out_caption_opacity: (1.0 - e) as f32,
                in_caption_opacity: e as f32,
            }
        }
    }
}

/// Применить активные переходы кадров галерей поверх `base` сцены и стадии `stage`
/// (для покадрового экспорта фильма). В `stage.hidden` временно открываются оба участвующих кадра
/// `i{from}` и `i{to}`, после чего картинки сдвигаются внутри обрезки рамки, а подписи плавно сменяются.
pub fn apply_gallery_transition_to_scene(
    base: &Scene,
    stage: &BuildStage,
    overlays: &[GalleryTransitionOverlay],
) -> Scene {
    if overlays.is_empty() {
        return stage_scene(base, stage);
    }
    let mut reveal: HashSet<String> = HashSet::new();
    let mut by_obj: HashMap<&str, (&GalleryTransitionOverlay, GalleryTransitionFrame)> = HashMap::new();
    for ov in overlays {
        reveal.insert(format!("{}$i{}", ov.object.as_str(), ov.from_index));
        reveal.insert(format!("{}$i{}", ov.object.as_str(), ov.to_index));
        let (out_span, in_span) = match ov.transition {
            GalleryTransition::MoveIn { direction, .. } | GalleryTransition::FadeAndMove { direction, .. } => {
                gallery_travel_spans(direction, ov.frame_x, ov.width, ov.slide_width)
            }
            _ => (ov.width, ov.width),
        };
        by_obj.insert(
            ov.object.as_str(),
            (ov, gallery_transition_frame_spans(&ov.transition, out_span, in_span, ov.progress)),
        );
    }
    let adjusted_stage = BuildStage {
        hidden: stage.hidden.iter().filter(|k| !reveal.contains(k.as_str())).cloned().collect(),
        dimmed: stage.dimmed.clone(),
        poses: stage.poses.clone(),
    };
    let staged = stage_scene(base, &adjusted_stage);
    Scene {
        size: staged.size,
        fonts: staged.fonts,
        nodes: patch_nodes(&staged.nodes, None, &by_obj),
    }
}

fn patch_nodes(
    nodes: &[Node],
    object: Option<&str>,
    by_obj: &HashMap<&str, (&GalleryTransitionOverlay, GalleryTransitionFrame)>,
) -> Vec<Node> {
    nodes
        .iter()
        .map(|n| match n {
            Node::Group(g) => {
                let own = g.object.as_ref().map(ObjectId::as_str);
                let cur_obj = own.or(object);
                if let (Some(oid), Some(ChartPart::GalleryImage(idx))) = (cur_obj, g.chart_part) {
                    if let Some(&(ov, frame)) = by_obj.get(oid) {
                        if idx == ov.from_index || idx == ov.to_index {
                            let is_in = idx == ov.to_index;
                            let is_image = g.clip.is_some();
                            let (dx, op) = if is_image {
                                if is_in { (frame.in_dx, frame.in_opacity) } else { (frame.out_dx, frame.out_opacity) }
                            } else if is_in {
                                (0.0, frame.in_caption_opacity)
                            } else {
                                (0.0, frame.out_caption_opacity)
                            };
                            let mut out = g.clone();
                            out.opacity *= op.clamp(0.0, 1.0);
                            if dx.abs() > 1e-4 {
                                out.transform = out.transform.then(&Transform::translate(dx, 0.0));
                            }
                            return Node::Group(out);
                        }
                    }
                }
                let mut out = g.clone();
                out.children = patch_nodes(&g.children, cur_obj, by_obj);
                Node::Group(out)
            }
            other => other.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct GoldenFile {
        cases: Vec<GoldenCase>,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct GoldenCase {
        effect: String,
        direction: GalleryDirection,
        travel_distance: f64,
        width: f32,
        progress: f32,
        expected: GoldenExpected,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct GoldenExpected {
        out_dx: f32,
        out_opacity: f32,
        in_dx: f32,
        in_opacity: f32,
        out_caption_opacity: f32,
        in_caption_opacity: f32,
    }

    #[test]
    fn gallery_transition_frame_matches_shared_golden_cases() {
        let raw = include_str!("../../../app/src/show/fixtures/galleryTransitionCases.json");
        let file: GoldenFile = serde_json::from_str(raw).expect("валидный эталон galleryTransitionCases.json");
        assert!(file.cases.len() >= 25);
        for (idx, c) in file.cases.iter().enumerate() {
            let tr = match c.effect.as_str() {
                "dissolve" => GalleryTransition::Dissolve { duration_ms: 500 },
                "moveIn" => GalleryTransition::MoveIn { duration_ms: 500, direction: c.direction },
                "fadeAndMove" => GalleryTransition::FadeAndMove {
                    duration_ms: 500,
                    direction: c.direction,
                    travel_distance: c.travel_distance,
                },
                other => panic!("неизвестный эффект в эталоне: {other}"),
            };
            let got = gallery_transition_frame(&tr, c.width, c.progress);
            let e = &c.expected;
            assert!((got.out_dx - e.out_dx).abs() < 1e-3, "case {idx} out_dx: {} vs {}", got.out_dx, e.out_dx);
            assert!((got.out_opacity - e.out_opacity).abs() < 1e-4, "case {idx} out_opacity: {} vs {}", got.out_opacity, e.out_opacity);
            assert!((got.in_dx - e.in_dx).abs() < 1e-3, "case {idx} in_dx: {} vs {}", got.in_dx, e.in_dx);
            assert!((got.in_opacity - e.in_opacity).abs() < 1e-4, "case {idx} in_opacity: {} vs {}", got.in_opacity, e.in_opacity);
            assert!((got.out_caption_opacity - e.out_caption_opacity).abs() < 1e-4, "case {idx} out_cap");
            assert!((got.in_caption_opacity - e.in_caption_opacity).abs() < 1e-4, "case {idx} in_cap");
        }
    }

    fn solid_png(rgb: [u8; 3]) -> Vec<u8> {
        let mut buf = Vec::new();
        let img = image::RgbImage::from_pixel(32, 32, image::Rgb(rgb));
        img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png).unwrap();
        buf
    }

    #[test]
    fn apply_gallery_transition_slides_to_edges_and_crossfades_captions() {
        use std::sync::Arc;
        use mk_model::{
            gallery_caption_text, Color, Fill, Frame, GalleryImage, GalleryObject, LayoutId,
            MediaLibrary, Slide, SlideObject,
        };
        let mut media = MediaLibrary::default();
        let red_id = media.insert(solid_png([230, 30, 30]), "image/png", Some((32, 32)));
        let blue_id = media.insert(solid_png([30, 60, 230]), "image/png", Some((32, 32)));

        let mut g = GalleryObject::new();
        g.transition = GalleryTransition::MoveIn { duration_ms: 500, direction: GalleryDirection::Left };
        let img0 = GalleryImage::new(red_id);
        let mut img1 = GalleryImage::new(blue_id);
        img1.caption = Some(gallery_caption_text("Второй кадр"));
        g.images = vec![img0, img1];

        let mut obj = SlideObject::gallery(Frame::new(200.0, 100.0, 400.0, 200.0), g);
        obj.caption = Some(gallery_caption_text("Первый кадр"));
        let oid = obj.id.clone();

        let mut slide = Slide::new(LayoutId::from("blank"));
        slide.background = Some(Fill::Solid { color: Color::rgb(255, 255, 255) });
        slide.objects.push(obj);
        let mut p = mk_themes::new_presentation(mk_themes::default_theme());
        p.slide_size = mk_model::Size::new(800.0, 400.0);
        p.slides = vec![Arc::new(slide)];

        let fonts = crate::FontLibrary::bundled_only();
        let base = crate::slide_scene(&p, &p.slides[0], &fonts, &crate::SceneOptions::default());
        let stage = BuildStage { hidden: vec![format!("{}$i1", oid.as_str())], dimmed: vec![], poses: vec![] };
        let ov = GalleryTransitionOverlay {
            object: oid.clone(),
            from_index: 0,
            to_index: 1,
            frame_x: 200.0,
            width: 400.0,
            slide_width: 800.0,
            transition: GalleryTransition::MoveIn { duration_ms: 500, direction: GalleryDirection::Left },
            progress: 0.5,
        };
        let scene = apply_gallery_transition_to_scene(&base, &stage, &[ov]);
        let rgba = crate::rasterize_rgba(&scene, &media, &fonts, 800, 400, true).unwrap();
        let px = |x: u32, y: u32| -> [u8; 3] {
            let i = ((y * 800 + x) * 4) as usize;
            [rgba[i], rgba[i + 1], rgba[i + 2]]
        };
        // Пробег до края слайда (Keynote 14.5): out_span = 200+400 = 600, in_span = 800-200 = 600.
        // На 50 %: красный сдвинут на -300 (x ∈ [-100, 300]), синий на +300 (x ∈ [500, 900]), зазор [300, 500] белый.
        let left_edge = px(100, 200);
        let gap = px(400, 200);
        let right_edge = px(700, 200);
        assert!(left_edge[0] > 180 && left_edge[2] < 80, "уходящий красный выезжает за рамку к левому краю: {left_edge:?}");
        assert_eq!(gap, [255, 255, 255], "между уходящим и входящим кадром виден фон слайда");
        assert!(right_edge[2] > 180 && right_edge[0] < 80, "входящий синий въезжает от правого края слайда: {right_edge:?}");

        // Наплыв (Dissolve) на 50 %: входящий снизу непрозрачен (1.0), белый фон не просвечивает.
        let ov_dis = GalleryTransitionOverlay {
            object: oid.clone(),
            from_index: 0,
            to_index: 1,
            frame_x: 200.0,
            width: 400.0,
            slide_width: 800.0,
            transition: GalleryTransition::Dissolve { duration_ms: 500 },
            progress: 0.5,
        };
        let scene_dis = apply_gallery_transition_to_scene(&base, &stage, &[ov_dis]);
        let rgba_dis = crate::rasterize_rgba(&scene_dis, &media, &fonts, 800, 400, true).unwrap();
        let mid_i = ((200 * 800 + 400) * 4) as usize;
        let mid = [rgba_dis[mid_i], rgba_dis[mid_i + 1], rgba_dis[mid_i + 2]];
        assert!(mid[0] > 110 && mid[0] < 150 && mid[2] > 110 && mid[2] < 150 && mid[1] < 70,
            "наплыв должен смешивать красный и синий без белёсого просвечивания фона: {mid:?}");

        // Подписи (группы GalleryImage без clip): без горизонтального сдвига, с промежуточной непрозрачностью ~0.5.
        let mut caption_groups = Vec::new();
        fn find_captions(nodes: &[Node], out: &mut Vec<(f32, f32)>) {
            for n in nodes {
                if let Node::Group(g) = n {
                    if g.clip.is_none() && matches!(g.chart_part, Some(ChartPart::GalleryImage(_))) {
                        out.push((g.transform.e, g.opacity));
                    }
                    find_captions(&g.children, out);
                }
            }
        }
        find_captions(&scene.nodes, &mut caption_groups);
        assert_eq!(caption_groups.len(), 2, "обе подписи видны в кроссфейде");
        for (tx, op) in caption_groups {
            assert!(tx.abs() < 1e-4, "подпись не должна ехать по X: tx={tx}");
            assert!((op - 0.5).abs() < 0.05, "непрозрачность подписи на 50%: op={op}");
        }
    }

    #[test]
    fn gallery_transition_none_renders_static_current_frame() {
        use std::sync::Arc;
        use mk_model::{Frame, GalleryImage, GalleryObject, LayoutId, MediaId, Slide, SlideObject};
        let mut g = GalleryObject::new();
        g.transition = GalleryTransition::None;
        g.images = vec![GalleryImage::new(MediaId("m0".into())), GalleryImage::new(MediaId("m1".into()))];
        g.current = 1;
        let obj = SlideObject::gallery(Frame::new(100.0, 100.0, 400.0, 200.0), g);
        let mut slide = Slide::new(LayoutId::from("blank"));
        slide.objects.push(obj);
        let mut p = mk_themes::new_presentation(mk_themes::default_theme());
        p.slides = vec![Arc::new(slide)];
        let fonts = crate::FontLibrary::bundled_only();
        let scene = crate::slide_scene(&p, &p.slides[0], &fonts, &crate::SceneOptions::default());
        fn has_gallery_part(nodes: &[Node]) -> bool {
            nodes.iter().any(|n| match n {
                Node::Group(g) => matches!(g.chart_part, Some(ChartPart::GalleryImage(_))) || has_gallery_part(&g.children),
                _ => false,
            })
        }
        assert!(!has_gallery_part(&scene.nodes), "при transition=None галерея статична и не раскладывается на шаги iK");
    }
}
