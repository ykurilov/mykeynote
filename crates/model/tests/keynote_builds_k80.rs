//! Эффекты сборки Keynote из замера K80: «Жалюзи», «Зеркально», «Куб», «Кручение и масштабирование».
use mk_model::{BuildEffect, Direction, TextUnit};

fn read(json: &str) -> BuildEffect {
    serde_json::from_str(json).unwrap()
}

/// Без параметров — как у Keynote по умолчанию: «Жалюзи» справа налево, «Зеркально»
/// слева направо с «Отскоком», «Кручение и масштабирование» по часовой стрелке.
#[test]
fn defaults_match_keynote() {
    assert_eq!(read(r#"{"type":"blinds"}"#), BuildEffect::Blinds { direction: Direction::Left });
    assert_eq!(read(r#"{"type":"mirror"}"#), BuildEffect::Mirror { direction: Direction::Right, bounce: true });
    assert_eq!(read(r#"{"type":"cube"}"#), BuildEffect::Cube { direction: Direction::Right, bounce: true });
    assert_eq!(read(r#"{"type":"spinAndScale"}"#), BuildEffect::SpinAndScale { clockwise: true });
}

/// Длительность новой сборки у Keynote (замер K100): «Кручение и масштабирование» 2,5 с, «Жалюзи» 1 с, «Зеркально» 1,5 с.
#[test]
fn spin_and_scale_lasts_two_and_a_half_seconds() {
    assert_eq!(BuildEffect::SpinAndScale { clockwise: true }.keynote_default_ms(), Some(2500));
    assert_eq!(BuildEffect::Blinds { direction: Direction::Left }.keynote_default_ms(), Some(1000));
    assert_eq!(BuildEffect::Mirror { direction: Direction::Right, bounce: true }.keynote_default_ms(), Some(1500));
}

/// У «Жалюзи» и «Кручения и масштабирования» выбора «Анимация текста» у Keynote нет: «Кручение и
/// масштабирование» идёт по буквам, а «Жалюзи» — полосами по всему тексту, как по фигуре (видео K80).
/// У «Зеркально» выбор есть («Пообъектно» по умолчанию). Все — и для фигур.
#[test]
fn letters_and_objects() {
    let blinds = BuildEffect::Blinds { direction: Direction::Left };
    assert_eq!(blinds.text_unit(), None);
    assert!(!blinds.has_text_animation_choice());
    assert!(!BuildEffect::SpinAndScale { clockwise: true }.has_text_animation_choice());
    assert!(BuildEffect::Mirror { direction: Direction::Right, bounce: true }.has_text_animation_choice());
    assert_eq!(BuildEffect::SpinAndScale { clockwise: true }.text_unit(), Some(TextUnit::Character));
    assert_eq!(BuildEffect::Mirror { direction: Direction::Right, bounce: true }.text_unit(), None);
    assert_eq!(BuildEffect::Cube { direction: Direction::Right, bounce: true }.text_unit(), None);
    for e in [BuildEffect::Cube { direction: Direction::Left, bounce: false }, BuildEffect::Blinds { direction: Direction::Left }, BuildEffect::SpinAndScale { clockwise: true }, BuildEffect::Mirror { direction: Direction::Right, bounce: true }] {
        assert!(!e.text_only());
        assert!(!e.is_action());
    }
}

/// Туда и обратно через JSON без потерь.
#[test]
fn round_trip() {
    for e in [BuildEffect::Blinds { direction: Direction::Up }, BuildEffect::Mirror { direction: Direction::Down, bounce: false }, BuildEffect::SpinAndScale { clockwise: false }, BuildEffect::Cube { direction: Direction::Up, bounce: false }] {
        let back: BuildEffect = serde_json::from_str(&serde_json::to_string(&e).unwrap()).unwrap();
        assert_eq!(back, e);
    }
}

/// Сохранённая подача по буквам у «Жалюзи» не действует: текст идёт объектом (видео K80).
#[test]
fn blinds_text_goes_as_object() {
    let b: mk_model::Build = serde_json::from_value(serde_json::json!({
        "id": "b", "object": "t", "phase": "in", "effect": { "type": "blinds" },
        "trigger": { "type": "onClick" }, "durationMs": 4000, "delivery": "allAtOnce",
        "textAnimation": { "unit": "character" }
    }))
    .unwrap();
    assert_eq!(b.effective_text_animation(), None);
}
