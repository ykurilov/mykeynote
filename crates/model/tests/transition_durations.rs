//! Длительность нового перехода — своя у каждого эффекта, как у Keynote 14 (замер K100);
//! одна таблица с редактором.
use std::collections::BTreeMap;

use mk_model::TransitionEffect;

#[test]
fn keynote_default_durations_match_the_editor_table() {
    let shared: BTreeMap<String, u32> = serde_json::from_str(include_str!("../../../app/src/editor/logic/fixtures/transitionDurations.json")).unwrap();
    assert_eq!(shared.len(), 33);
    for (name, ms) in &shared {
        let effect: TransitionEffect = serde_json::from_value(serde_json::json!({ "type": name, "direction": "left", "color": "#000000", "inward": false, "motion": "up", "bounce": false, "gravity": false })).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(effect.keynote_default_ms(), *ms, "{name}");
    }
}

/// «Вращение» хранит угол с петлёй; файлы до K102 хранили сторону — она читается как ближайший угол.
#[test]
fn revolve_corner_reads_legacy_sides() {
    use mk_model::{RevolveCorner as R, TransitionEffect as E};
    let read = |d: &str| serde_json::from_value::<E>(serde_json::json!({ "type": "revolve", "direction": d })).unwrap();
    assert_eq!(read("bottomRight"), E::Revolve { direction: R::BottomRight });
    assert_eq!(read("left"), E::Revolve { direction: R::TopLeft });
    assert_eq!(read("right"), E::Revolve { direction: R::TopRight });
    assert_eq!(read("up"), E::Revolve { direction: R::BottomLeft });
    assert_eq!(read("down"), E::Revolve { direction: R::BottomRight });
    assert_eq!(serde_json::to_value(E::Revolve { direction: R::TopLeft }).unwrap()["direction"], "topLeft");
    assert_eq!(R::default(), R::TopLeft);
}

/// Четыре перехода Keynote 14 по видео K101: длительности и настройки нового перехода.
#[test]
fn clothesline_droplet_confetti_grid_like_keynote() {
    use mk_model::{Direction as D, TransitionEffect as E};
    let read = |v: serde_json::Value| serde_json::from_value::<E>(v).unwrap();
    assert_eq!(read(serde_json::json!({ "type": "confetti" })), E::Confetti { gravity: false });
    assert_eq!(read(serde_json::json!({ "type": "confetti", "gravity": true })), E::Confetti { gravity: true });
    assert_eq!(read(serde_json::json!({ "type": "droplet" })), E::Droplet);
    assert_eq!(E::Clothesline { direction: D::Left }.keynote_default_ms(), 3000);
    assert_eq!(E::Droplet.keynote_default_ms(), 1000);
    assert_eq!(E::Confetti { gravity: false }.keynote_default_ms(), 1500);
    assert_eq!(E::Grid { direction: D::Right }.keynote_default_ms(), 1000);
}

/// Четыре перехода Keynote 14 по видео K105: длительности по умолчанию.
#[test]
fn blinds_twist_doors_page_flip_like_keynote() {
    use mk_model::{Direction as D, TransitionEffect as E};
    let read = |v: serde_json::Value| serde_json::from_value::<E>(v).unwrap();
    assert_eq!(read(serde_json::json!({ "type": "doors" })), E::Doors);
    assert_eq!(read(serde_json::json!({ "type": "pageFlip", "direction": "left" })), E::PageFlip { direction: D::Left });
    assert_eq!(E::Blinds { direction: D::Left }.keynote_default_ms(), 1000);
    assert_eq!(E::Twist { direction: D::Right, tilt: 3.3 }.keynote_default_ms(), 1500);
    assert_eq!(E::Doors.keynote_default_ms(), 1500);
    // «Наклон» у Keynote 14 — от 1 до 10, по умолчанию 3,3 (K106); старые файлы без поля получают 3,3.
    assert_eq!(read(serde_json::json!({ "type": "twist", "direction": "right" })), E::Twist { direction: D::Right, tilt: 3.3 });
    assert_eq!(read(serde_json::json!({ "type": "twist", "direction": "left", "tilt": 10.0 })), E::Twist { direction: D::Left, tilt: 10.0 });
    assert_eq!(E::PageFlip { direction: D::Left }.keynote_default_ms(), 1000);
}

/// Четыре перехода Keynote 14 по видео K108: длительности по умолчанию и направления.
#[test]
fn revolving_door_flop_reflection_swoosh_like_keynote() {
    use mk_model::{Direction as D, SwooshFrom as S, TransitionEffect as E};
    let read = |v: serde_json::Value| serde_json::from_value::<E>(v).unwrap();
    // «Отскок» у Keynote 14 включён; старые файлы без поля — с отскоком, как было.
    assert_eq!(read(serde_json::json!({ "type": "revolvingDoor", "direction": "left" })), E::RevolvingDoor { direction: D::Left, bounce: true });
    assert_eq!(read(serde_json::json!({ "type": "revolvingDoor", "direction": "right", "bounce": false })), E::RevolvingDoor { direction: D::Right, bounce: false });
    assert_eq!(read(serde_json::json!({ "type": "flop", "direction": "down" })), E::Flop { direction: D::Down });
    assert_eq!(read(serde_json::json!({ "type": "reflection", "direction": "right" })), E::Reflection { direction: D::Right });
    assert_eq!(read(serde_json::json!({ "type": "swoosh", "direction": "center" })), E::Swoosh { direction: S::Center });
    assert_eq!(S::default(), S::Left);
    assert_eq!(E::RevolvingDoor { direction: D::Left, bounce: true }.keynote_default_ms(), 2000);
    assert_eq!(E::Flop { direction: D::Down }.keynote_default_ms(), 1000);
    assert_eq!(E::Reflection { direction: D::Right }.keynote_default_ms(), 1500);
    assert_eq!(E::Swoosh { direction: S::Left }.keynote_default_ms(), 1000);
}

/// «Мозаика» и «Цветовые плоскости» (замер Keynote 14.5): длительности по умолчанию 1 с и направления.
#[test]
fn mosaic_and_color_planes_like_keynote() {
    use mk_model::{Direction as D, TransitionEffect as E};
    let read = |v: serde_json::Value| serde_json::from_value::<E>(v).unwrap();
    assert_eq!(read(serde_json::json!({ "type": "mosaic", "direction": "left" })), E::Mosaic { direction: D::Left });
    assert_eq!(read(serde_json::json!({ "type": "colorPlanes", "direction": "right" })), E::ColorPlanes { direction: D::Right });
    assert_eq!(E::Mosaic { direction: D::Left }.keynote_default_ms(), 1000);
    assert_eq!(E::ColorPlanes { direction: D::Right }.keynote_default_ms(), 1000);
}
