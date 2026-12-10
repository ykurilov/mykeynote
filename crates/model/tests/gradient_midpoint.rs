use mk_model::{resolved_gradient_stops, Color, GradientStop};

fn stop(offset: f64, color: Color, midpoint: Option<f64>) -> GradientStop {
    GradientStop { offset, color, midpoint }
}

#[test]
fn без_середины_точки_не_меняются() {
    let stops = vec![stop(0.0, Color::rgb(0, 0, 0), None), stop(1.0, Color::rgb(255, 255, 255), None)];
    assert_eq!(resolved_gradient_stops(&stops), stops);
}

#[test]
fn середина_ровно_посередине_ничего_не_добавляет() {
    let stops = vec![stop(0.0, Color::rgb(0, 0, 0), Some(0.5)), stop(1.0, Color::rgb(255, 255, 255), None)];
    assert_eq!(resolved_gradient_stops(&stops).len(), 2);
}

#[test]
fn смещённая_середина_даёт_половину_цвета_в_своём_месте() {
    // Отрезок 0.2..0.6, середина на четверти отрезка — точка 0.3.
    let stops = vec![stop(0.2, Color::rgb(0, 0, 0), Some(0.25)), stop(0.6, Color::rgb(200, 100, 0), None)];
    let out = resolved_gradient_stops(&stops);
    assert!(out.len() > 2);
    assert_eq!(out.first().unwrap().offset, 0.2);
    assert_eq!(out.last().unwrap().offset, 0.6);
    assert!(out.windows(2).all(|w| w[0].offset < w[1].offset));
    assert!(out.iter().all(|s| s.midpoint.is_none()));
    let half = out.iter().find(|s| (s.offset - 0.3).abs() < 1e-9).expect("точка на середине");
    assert_eq!((half.color.r, half.color.g), (100, 50));
}

#[test]
fn середина_у_последней_точки_не_учитывается_и_порядок_по_смещению() {
    let stops = vec![stop(1.0, Color::rgb(255, 255, 255), Some(0.2)), stop(0.0, Color::rgb(0, 0, 0), None)];
    let out = resolved_gradient_stops(&stops);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].offset, 0.0);
}

#[test]
fn середина_в_json_необязательна() {
    let s: GradientStop = serde_json::from_str(r##"{"offset":0.5,"color":"#ff0000"}"##).unwrap();
    assert_eq!(s.midpoint, None);
    assert!(!serde_json::to_string(&s).unwrap().contains("midpoint"));
    let m: GradientStop = serde_json::from_str(r##"{"offset":0,"color":"#ff0000","midpoint":0.3}"##).unwrap();
    assert_eq!(m.midpoint, Some(0.3));
}
