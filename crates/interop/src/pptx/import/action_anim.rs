//! Эффекты PowerPoint «выделение» и «траектория» → действия объекта.
use mk_model::*;

use super::super::xml::El;

fn first<'a>(ctn: &'a El, name: &str) -> Option<&'a El> {
    let mut out = Vec::new();
    ctn.descendants(name, &mut out);
    out.into_iter().next()
}

fn acceleration(ctn: &El) -> Acceleration {
    let accel = ctn.attr_i64("accel").unwrap_or(0) > 0;
    let decel = ctn.attr_i64("decel").unwrap_or(0) > 0;
    match (accel, decel) {
        (true, true) => Acceleration::EaseInOut,
        (true, false) => Acceleration::EaseIn,
        (false, true) => Acceleration::EaseOut,
        (false, false) => Acceleration::None,
    }
}

/// Путь p:animMotion (доли слайда от места объекта) → точки в пунктах.
/// Кривые Безье (C) — кривой путь через концы отрезков.
pub(crate) fn motion_points(path: &str, size: Size) -> (Vec<PathPoint>, bool) {
    let mut points = Vec::new();
    let mut curved = false;
    let mut nums: Vec<f64> = Vec::new();
    let mut cmd = ' ';
    let flush = |cmd: char, nums: &mut Vec<f64>, points: &mut Vec<PathPoint>| {
        let per = if cmd == 'C' { 6 } else { 2 };
        if matches!(cmd, 'L' | 'C') {
            for chunk in nums.chunks_exact(per) {
                let (x, y) = (chunk[per - 2], chunk[per - 1]);
                points.push(PathPoint { x: x * size.width, y: y * size.height });
            }
        }
        nums.clear();
    };
    for tok in path.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()) {
        match tok {
            "M" | "L" | "C" | "E" | "Z" | "m" | "l" | "c" => {
                flush(cmd, &mut nums, &mut points);
                cmd = tok.chars().next().unwrap().to_ascii_uppercase();
                curved |= cmd == 'C';
            }
            n => {
                if let Ok(v) = n.parse::<f64>() {
                    nums.push(v);
                }
            }
        }
    }
    flush(cmd, &mut nums, &mut points);
    (points, curved)
}

/// Действие из эффекта класса `emph` или `path`; `None` — такого у нас нет.
pub(crate) fn action_effect(ctn: &El, class: &str, size: Size) -> Option<BuildEffect> {
    let acceleration = acceleration(ctn);
    if class == "path" {
        let motion = first(ctn, "animMotion")?;
        let (points, curved) = motion_points(motion.attr("path")?, size);
        if points.is_empty() {
            return None;
        }
        return Some(BuildEffect::Move { points, curved, align_to_path: motion.attr("rAng").is_some(), acceleration });
    }
    let sub = ctn.attr_i64("presetSubtype").unwrap_or(0);
    Some(match ctn.attr_i64("presetID").unwrap_or(0) {
        8 => BuildEffect::Rotate { degrees: first(ctn, "animRot")?.attr_f64("by")? / 60000.0, acceleration },
        6 => BuildEffect::Resize { percent: first(ctn, "animScale")?.child("by")?.attr_f64("x")? / 1000.0, acceleration },
        9 => {
            let opacity = first(ctn, "strVal").and_then(|v| v.attr_f64("val")).unwrap_or(0.5);
            BuildEffect::Opacity { opacity: opacity.clamp(0.0, 1.0), acceleration }
        }
        26 => BuildEffect::Emphasis {
            kind: match sub {
                1 => Emphasis::Bounce,
                2 => Emphasis::Flip,
                3 => Emphasis::Pop,
                _ => Emphasis::Pulse,
            },
        },
        35 => BuildEffect::Emphasis { kind: Emphasis::Blink },
        32 => BuildEffect::Emphasis { kind: Emphasis::Jiggle },
        _ => return None,
    })
}
