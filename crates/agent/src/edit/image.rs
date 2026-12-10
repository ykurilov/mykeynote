//! Поля операции `update` для картинки — вкладка «Изображение» в Keynote:
//! замена файла, «Настройки изображения», «Улучшить», «Мгновенная альфа».
use serde_json::Value;

use mk_model::*;

use super::EditCtx;
use crate::output::{AResult, AgentError};
use crate::values::{Fields, MediaSink};

/// Поля `update`, которые разбирает этот модуль.
const IMAGE_FIELDS: &[&str] = &["image", "adjustments", "enhance", "instantAlpha", "removeBackground", "maskShape"];

impl EditCtx<'_> {
    pub(super) fn update_image_fields(&mut self, f: &Fields, o: &mut SlideObject) -> AResult<()> {
        if !IMAGE_FIELDS.iter().any(|k| f.has(k)) {
            return Ok(());
        }
        let ObjectContent::Image(img) = &mut o.content else {
            return Err(AgentError::new("'image', 'adjustments', 'enhance', 'instantAlpha', 'removeBackground' and 'maskShape' apply only to image objects"));
        };
        if let Some(path) = f.str("image")? {
            // «Заменить»: рамка, маска (crop), обводка и регулировки остаются;
            // Мгновенная альфа относилась к цветам прежнего файла — сбрасывается.
            let info = self.add_image(path)?;
            img.media = info.id;
            img.file_name = file_name(path);
            img.alpha_cuts.clear();
            img.original_media = None;
        }
        if f.has("adjustments") {
            img.adjustments = parse_adjustments(f.get("adjustments"), img.adjustments.clone().unwrap_or_default())?;
        }
        if let Some(true) = f.bool("enhance")? {
            let entry = self.scratch.document().media.get(&img.media).ok_or_else(|| AgentError::new("the image file is missing"))?;
            let auto = mk_render::auto_enhance(entry).ok_or_else(|| AgentError::new("'enhance' needs a raster image (PNG, JPEG, GIF or WebP)"))?;
            let mut a = img.adjustments.clone().unwrap_or_default();
            (a.black_level, a.white_level, a.shadows, a.saturation) = (auto.black_level, auto.white_level, auto.shadows, auto.saturation);
            img.adjustments = (!a.is_neutral()).then_some(a);
        }
        if let Some(v) = f.get("maskShape") {
            // «Маска с фигурой»; "none" или прямоугольник — обычная маска.
            img.mask_shape = match v {
                Value::String(s) if s == "none" => None,
                v => Some(crate::values::parse_shape(v)?).filter(|g| *g != ShapeGeometry::Rectangle),
            };
            if matches!(img.mask_shape, Some(ShapeGeometry::Line { .. })) {
                return Err(AgentError::new("maskShape cannot be a line"));
            }
        }
        if f.has("instantAlpha") {
            img.alpha_cuts = parse_alpha(f.get("instantAlpha"))?;
        }
        match f.get("removeBackground") {
            None => {}
            // «Удалить фон»: вырез всегда из исходного файла, исходный помнится для «Сбросить фон».
            Some(Value::Bool(true)) => {
                let original = img.original_media.clone().unwrap_or_else(|| img.media.clone());
                let entry = self.scratch.document().media.get(&original).ok_or_else(|| AgentError::new("the image file is missing"))?;
                let cut = mk_interop::remove_background(&entry.bytes).map_err(|e| AgentError::new(format!("removeBackground: {e}")))?;
                img.media = self.add_image_bytes(cut)?.id;
                img.original_media = Some(original);
            }
            // «Сбросить фон».
            Some(Value::Bool(false)) => {
                if let Some(original) = img.original_media.take() {
                    img.media = original;
                }
            }
            Some(_) => return Err(AgentError::new("'removeBackground' must be true (remove) or false (reset)")),
        }
        Ok(())
    }
}

pub(super) fn file_name(path: &str) -> Option<String> {
    std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned())
}

/// Регулировки: доли (−1..1 или 0..1), не названные остаются прежними;
/// `"none"` — сбросить все («Сбросить изображение»).
fn parse_adjustments(v: Option<&Value>, mut a: ImageAdjustments) -> AResult<Option<ImageAdjustments>> {
    match v {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(s)) if s == "none" => return Ok(None),
        _ => {}
    }
    let f = Fields::of(v.unwrap(), "adjustments")?;
    f.allow(&["exposure", "contrast", "saturation", "highlights", "shadows", "sharpness", "denoise", "temperature", "tint", "blackLevel", "whiteLevel"])?;
    for (key, min, slot) in [
        ("exposure", -1.0, &mut a.exposure),
        ("contrast", -1.0, &mut a.contrast),
        ("saturation", -1.0, &mut a.saturation),
        ("temperature", -1.0, &mut a.temperature),
        ("tint", -1.0, &mut a.tint),
        ("highlights", 0.0, &mut a.highlights),
        ("shadows", 0.0, &mut a.shadows),
        ("sharpness", 0.0, &mut a.sharpness),
        ("denoise", 0.0, &mut a.denoise),
        ("blackLevel", 0.0, &mut a.black_level),
        ("whiteLevel", 0.0, &mut a.white_level),
    ] {
        if let Some(n) = f.num_in(key, min, 1.0)? {
            *slot = n;
        }
    }
    if a.white_level <= a.black_level {
        return Err(AgentError::new("adjustments: whiteLevel must be above blackLevel (0..1)"));
    }
    Ok((!a.is_neutral()).then_some(a))
}

/// Щелчки Мгновенной альфы: `[{x, y, tolerance, everywhere}]` (доли картинки)
/// или `"none"` — вернуть убранное.
fn parse_alpha(v: Option<&Value>) -> AResult<Vec<AlphaCut>> {
    match v {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::String(s)) if s == "none" => Ok(Vec::new()),
        Some(Value::Array(list)) => list
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let f = Fields::of(c, "instantAlpha item")?;
                f.allow(&["x", "y", "tolerance", "everywhere"]).map_err(|e| e.context(format!("instantAlpha[{i}]")))?;
                let req = |k: &str| -> AResult<f64> { f.num_in(k, 0.0, 1.0)?.ok_or_else(|| AgentError::new(format!("instantAlpha[{i}].{k} is required (0..1)"))) };
                Ok(AlphaCut { x: req("x")?, y: req("y")?, tolerance: f.num_in("tolerance", 0.0, 1.0)?.unwrap_or(0.15), everywhere: f.bool("everywhere")?.unwrap_or(false) })
            })
            .collect(),
        Some(_) => Err(AgentError::new("'instantAlpha' must be a list of {x, y, tolerance, everywhere} or \"none\"")),
    }
}
