//! Комментарии к слайду, как в Keynote: стикер с автором, временем и текстом.
use mk_model::*;

fn comment(text: &str) -> SlideComment {
    SlideComment { id: CommentId::random(), author: "Анна".into(), created: "2026-11-28T10:00:00Z".into(), text: text.into(), object: None, x: 40.0, y: 60.0 }
}

#[test]
fn slide_without_comments_keeps_old_json() {
    let s = Slide::new(LayoutId::from("blank"));
    let v = serde_json::to_value(&s).unwrap();
    assert!(v.get("comments").is_none(), "пустой список не пишется: {v}");
    let back: Slide = serde_json::from_value(v).unwrap();
    assert!(back.comments.is_empty());
}

#[test]
fn comments_round_trip_with_slide() {
    let mut s = Slide::new(LayoutId::from("blank"));
    s.comments.push(comment("Проверить цифры"));
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(v["comments"][0]["text"], "Проверить цифры");
    assert!(v["comments"][0]["id"].as_str().unwrap().starts_with("c_"));
    let back: Slide = serde_json::from_value(v).unwrap();
    assert_eq!(back, s);
}

#[test]
fn comments_hidden_is_a_view_setting() {
    let v: ViewSettings = serde_json::from_value(serde_json::json!({ "commentsHidden": true })).unwrap();
    assert!(v.comments_hidden);
    let old: ViewSettings = serde_json::from_value(serde_json::json!({})).unwrap();
    assert!(!old.comments_hidden);
}
