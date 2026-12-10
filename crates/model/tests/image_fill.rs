// Заливка изображением: «Исходный размер», «Мозаика» и масштаб.
use mk_model::*;
use serde_json::json;

#[test]
fn tile_and_original_fit_with_scale_in_json() {
    let media = MediaId("m1".into());
    let tile = Fill::Image { media: media.clone(), fit: ImageFit::Tile, scale: Some(0.5), tint: None };
    assert_eq!(serde_json::to_value(&tile).unwrap(), json!({ "type": "image", "media": "m1", "fit": "tile", "scale": 0.5 }));
    let original = Fill::Image { media: media.clone(), fit: ImageFit::Original, scale: None, tint: None };
    assert_eq!(serde_json::to_value(&original).unwrap(), json!({ "type": "image", "media": "m1", "fit": "original" }));
    // Старые файлы без масштаба читаются как 100%.
    let old: Fill = serde_json::from_value(json!({ "type": "image", "media": "m1", "fit": "cover" })).unwrap();
    assert_eq!(old, Fill::Image { media, fit: ImageFit::Cover, scale: None, tint: None });
}

#[test]
fn placement_of_original_and_tiles() {
    // Исходный размер: картинка 100×50 px по центру рамки 400×300, масштаб 2.
    let r = image_placement(ImageFit::Original, Some(2.0), (100, 50), 400.0, 300.0);
    assert_eq!(r, ImagePlacement::Single { x: 100.0, y: 100.0, width: 200.0, height: 100.0 });
    // Мозаика: плитка — исходный размер с масштабом, от левого верхнего угла.
    let r = image_placement(ImageFit::Tile, Some(0.5), (100, 50), 400.0, 300.0);
    assert_eq!(r, ImagePlacement::Tile { width: 50.0, height: 25.0 });
    // Слишком мелкий масштаб не даёт плиток меньше точки.
    let r = image_placement(ImageFit::Tile, Some(0.0001), (100, 50), 400.0, 300.0);
    assert!(matches!(r, ImagePlacement::Tile { width, height } if width >= 1.0 && height >= 1.0), "{r:?}");
    // Остальные способы — рамка целиком (вписывание решает отрисовка).
    assert_eq!(image_placement(ImageFit::Cover, Some(3.0), (100, 50), 400.0, 300.0), ImagePlacement::Frame);
}

#[test]
fn advanced_image_fill_keeps_tint_color() {
    let fill = Fill::Image { media: MediaId("m1".into()), fit: ImageFit::Cover, scale: None, tint: Some(Color::rgba(0, 0, 255, 128)) };
    let v = serde_json::to_value(&fill).unwrap();
    assert_eq!(v["tint"], json!("#0000ff80"));
    assert_eq!(serde_json::from_value::<Fill>(v).unwrap(), fill);
}

#[test]
fn radial_gradient_in_json() {
    let fill = Fill::RadialGradient { stops: vec![GradientStop { midpoint: None, offset: 0.0, color: Color::rgb(255, 0, 0) }, GradientStop { midpoint: None, offset: 1.0, color: Color::rgb(0, 0, 255) }] };
    let v = serde_json::to_value(&fill).unwrap();
    assert_eq!(v, json!({ "type": "radialGradient", "stops": [{ "offset": 0.0, "color": "#ff0000" }, { "offset": 1.0, "color": "#0000ff" }] }));
    assert_eq!(serde_json::from_value::<Fill>(v).unwrap(), fill);
}
