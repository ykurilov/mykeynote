use mk_model::*;

fn stop(offset: f64, hex: u32) -> GradientStop {
    GradientStop { midpoint: None, offset, color: Color::rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8) }
}

#[test]
fn dynamic_background_survives_json_with_keynote_parameters() {
    let fill = Fill::Dynamic {
        style: DynamicStyle::Blur,
        stops: vec![stop(0.0, 0x6ff0fc), stop(1.0, 0xb42ef6)],
        angle: 33.7,
        scale: 1.42,
        speed: 41.57,
        motion: None,
        height: None,
        peaks: None,
        amplitude: None,
        wavelength: None,
        complexity: None,
        frequency: None,
        pattern: None,
        background: None,
    };
    let json = serde_json::to_value(&fill).unwrap();
    assert_eq!(json["type"], "dynamic");
    assert_eq!(json["style"], "blur");
    assert_eq!(json["speed"], 41.57);
    assert!(json.get("height").is_none() && json.get("background").is_none(), "пустые ручки не пишутся: {json}");
    assert_eq!(serde_json::from_value::<Fill>(json).unwrap(), fill);
}

/// Файл, сохранённый до ручек видов, читается: ручек нет — значения вида по умолчанию.
#[test]
fn old_file_without_kind_knobs_still_reads() {
    let old = serde_json::json!({"type": "dynamic", "style": "mountains", "stops": [{"offset": 0.0, "color": "#0b0b12"}, {"offset": 1.0, "color": "#0c0c78"}], "angle": 33.7, "scale": 1.42, "speed": 41.57});
    let Fill::Dynamic { style, height, peaks, motion, .. } = serde_json::from_value::<Fill>(old).unwrap() else { panic!() };
    assert_eq!(style, DynamicStyle::Mountains);
    assert_eq!((height, peaks, motion), (None, None, None));
}

#[test]
fn waves_keep_their_knobs_and_background_color() {
    let json = serde_json::json!({"type": "dynamic", "style": "waves", "stops": [{"offset": 0.0, "color": "#5daa9e"}, {"offset": 1.0, "color": "#8d9f9a"}], "angle": 0.0, "scale": 1.0, "speed": 45.0, "amplitude": 0.94, "wavelength": 3.93, "background": "#1d3a4a"});
    let fill: Fill = serde_json::from_value(json.clone()).unwrap();
    let Fill::Dynamic { style, amplitude, wavelength, background, .. } = &fill else { panic!() };
    assert_eq!(*style, DynamicStyle::Waves);
    assert_eq!((*amplitude, *wavelength), (Some(0.94), Some(3.93)));
    assert_eq!(*background, Some(Color::rgb(0x1d, 0x3a, 0x4a)));
    assert_eq!(serde_json::to_value(&fill).unwrap(), json);
    for kind in ["flow", "drops"] {
        let v = serde_json::json!({"type": "dynamic", "style": kind, "stops": [], "angle": 0.0, "scale": 1.0, "speed": 1.0, "complexity": 3.0});
        assert!(serde_json::from_value::<Fill>(v).is_ok(), "{kind}");
    }
}
