//! «Сбросить манипуляторы текста и объекта»: одно поведение у агента (Rust) и
//! редактора (TS, resetHandles.test.ts) — общие случаи в fixtures/handles_reset.json.
//! Рамка остаётся прежней, контур — тот же, каждая часть замкнута.
use mk_model::*;

#[derive(serde::Deserialize)]
struct Case {
    name: String,
    geometry: ShapeGeometry,
    width: f64,
    height: f64,
    bounds: Option<[f64; 4]>,
    subpaths: usize,
}

/// Точки на контуре (доли рамки): концы отрезков и кривые через каждую четверть.
fn samples(d: &str) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut cur = (0.0, 0.0);
    let re: Vec<(char, Vec<f64>)> = {
        let mut v = Vec::new();
        let mut cmd = None;
        let mut nums = String::new();
        for ch in d.chars().chain(std::iter::once('M')) {
            if "MLQCZ".contains(ch) {
                if let Some(c) = cmd {
                    v.push((c, nums.split(|x: char| x == ' ' || x == ',').filter(|s| !s.is_empty()).map(|s| s.parse().unwrap()).collect()));
                }
                cmd = Some(ch);
                nums.clear();
            } else {
                nums.push(ch);
            }
        }
        v
    };
    for (c, n) in re {
        let pts: Vec<(f64, f64)> = n.chunks(2).map(|p| (p[0], p[1])).collect();
        match c {
            'M' | 'L' => {
                cur = pts[0];
                out.push(cur);
            }
            'Q' => {
                for t in [0.25, 0.5, 0.75, 1.0] {
                    let u = 1.0 - t;
                    out.push((u * u * cur.0 + 2.0 * u * t * pts[0].0 + t * t * pts[1].0, u * u * cur.1 + 2.0 * u * t * pts[0].1 + t * t * pts[1].1));
                }
                cur = pts[1];
            }
            'C' => {
                for t in [0.25, 0.5, 0.75, 1.0] {
                    let u = 1.0 - t;
                    let f = |a: f64, b: f64, c: f64, e: f64| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * e;
                    out.push((f(cur.0, pts[0].0, pts[1].0, pts[2].0), f(cur.1, pts[0].1, pts[1].1, pts[2].1)));
                }
                cur = pts[2];
            }
            _ => {}
        }
    }
    out
}

#[test]
fn reset_keeps_the_frame_and_the_outline_closed_like_the_editor() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("fixtures/handles_reset.json")).unwrap();
    let mut found = Vec::new();
    for c in &cases {
        let d = mk_render::handles_reset_d(&c.geometry, c.width, c.height).unwrap_or_else(|| panic!("{}: нет контура", c.name));
        assert_eq!(d.matches('M').count(), c.subpaths, "{}: {d}", c.name);
        assert_eq!(d.matches('Z').count(), c.subpaths, "{}: каждая часть замкнута: {d}", c.name);
        let s = samples(&d);
        let b = s.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
        let b = b.map(|v| (v * 1000.0).round() / 1000.0);
        found.push(format!("{}: {:?}", c.name, b));
        if let Some(want) = c.bounds {
            assert!(want.iter().zip(b).all(|(w, g)| (w - g).abs() < 0.005), "{}: контур {b:?}, а ждали {want:?}", c.name);
        }
    }
    assert!(cases.iter().all(|c| c.bounds.is_some()), "заполни bounds: {found:#?}");
}
