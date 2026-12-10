//! Настройки панели Keynote 14: «Отскок» у переходов «Куб» и «Зеркально» и у сборки «Смещение внутрь»,
//! «Внутрь/Наружу» у «Диафрагмы». Файлы, сохранённые до этих полей, открываются с прежним видом.
use mk_model::{BuildEffect, Direction, TransitionEffect};

fn transition(json: &str) -> TransitionEffect {
    serde_json::from_str(json).unwrap()
}

#[test]
fn old_files_keep_their_look() {
    assert_eq!(transition(r#"{"type":"cube","direction":"left"}"#), TransitionEffect::Cube { direction: Direction::Left, bounce: false });
    assert_eq!(transition(r#"{"type":"flip","direction":"up"}"#), TransitionEffect::Flip { direction: Direction::Up, bounce: false });
    assert_eq!(transition(r#"{"type":"iris"}"#), TransitionEffect::Iris { inward: false });
    let build: BuildEffect = serde_json::from_str(r#"{"type":"moveIn","direction":"right"}"#).unwrap();
    assert_eq!(build, BuildEffect::MoveIn { direction: Direction::Right, bounce: false });
}

#[test]
fn options_survive_a_round_trip() {
    for e in [
        TransitionEffect::Cube { direction: Direction::Right, bounce: true },
        TransitionEffect::Flip { direction: Direction::Down, bounce: true },
        TransitionEffect::Iris { inward: true },
    ] {
        assert_eq!(transition(&serde_json::to_string(&e).unwrap()), e);
    }
    let b = BuildEffect::MoveIn { direction: Direction::Left, bounce: true };
    assert_eq!(serde_json::from_str::<BuildEffect>(&serde_json::to_string(&b).unwrap()).unwrap(), b);
}
