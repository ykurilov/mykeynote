//! Текстовые эффекты Keynote («Клавиатура», «Мерцание», «Сверкание»): свои длительности
//! по умолчанию — одна таблица с редактором.
use std::collections::BTreeMap;

use mk_model::BuildEffect;

#[test]
fn keynote_default_durations_match_the_editor_table() {
    let shared: BTreeMap<String, u32> = serde_json::from_str(include_str!("../../../app/src/editor/logic/fixtures/buildDurations.json")).unwrap();
    for (name, ms) in &shared {
        let val = if name == "lineDraw" {
            serde_json::json!({ "type": name })
        } else {
            serde_json::json!({ "type": name, "direction": "left" })
        };
        let effect: BuildEffect = serde_json::from_value(val).unwrap();
        assert_eq!(effect.keynote_default_ms(), Some(*ms), "{name}");
        assert_eq!(effect.text_only(), ["keyboard", "shimmer", "sparkle"].contains(&name.as_str()), "{name}");
    }
    // Все эффекты списка Keynote 14 (замер K100 + Прорисовка линии); «Наплыв» — 1 с, не 0,5.
    assert_eq!(shared.len(), 30);
    assert_eq!(BuildEffect::Dissolve.keynote_default_ms(), Some(1000));
    assert_eq!(BuildEffect::Appear.keynote_default_ms(), None);
    assert!(!BuildEffect::Dissolve.text_only());
}

/// Старые файлы без направления у «Сверкания» открываются «Слева направо», как у Keynote.
#[test]
fn sparkle_without_direction_reads_as_left_to_right() {
    let effect: BuildEffect = serde_json::from_str(r#"{"type":"sparkle"}"#).unwrap();
    assert_eq!(effect, BuildEffect::Sparkle { direction: mk_model::Direction::Right });
}

/// «Прилет» у Keynote летит по буквам и на тексте, и на других объектах (тогда целиком);
/// «Масштаб (крупно)» — обычная сборка объекта. Направление по умолчанию — «Слева направо».
#[test]
fn fly_in_goes_by_letters_but_is_not_text_only() {
    let fly: BuildEffect = serde_json::from_str(r#"{"type":"flyIn"}"#).unwrap();
    assert_eq!(fly, BuildEffect::FlyIn { direction: mk_model::Direction::Right });
    assert_eq!(fly.text_unit(), Some(mk_model::TextUnit::Character));
    assert!(!fly.text_only());
    let swoosh: BuildEffect = serde_json::from_str(r#"{"type":"swoosh"}"#).unwrap();
    assert_eq!(swoosh, BuildEffect::Swoosh { direction: mk_model::Direction::Right });
    assert_eq!(swoosh.text_unit(), None);
    let big: BuildEffect = serde_json::from_str(r#"{"type":"scaleBig"}"#).unwrap();
    assert_eq!(big, BuildEffect::ScaleBig);
    assert_eq!(big.text_unit(), None);
    let drift: BuildEffect = serde_json::from_str(r#"{"type":"drift"}"#).unwrap();
    assert_eq!(drift, BuildEffect::Drift { direction: mk_model::Direction::Right });
    assert_eq!(drift.text_unit(), None);
    let orbital: BuildEffect = serde_json::from_str(r#"{"type":"orbital"}"#).unwrap();
    assert_eq!(orbital, BuildEffect::Orbital);
    assert_eq!(orbital.text_unit(), Some(mk_model::TextUnit::Character));
    assert!(!orbital.text_only());
}
