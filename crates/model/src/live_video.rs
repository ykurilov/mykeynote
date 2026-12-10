//! Объект «Видеотрансляция» (живое видео с камеры в слайде, как в Keynote 14.5).
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Fill, Stroke};

/// Соотношение сторон или форма маски объекта «Видеотрансляция» (точные 6 пунктов Keynote 14.5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LiveVideoMask {
    /// `16:9` (по умолчанию в Keynote 14.5).
    #[default]
    Ratio16x9,
    /// `4:3`.
    Ratio4x3,
    /// `2:3`.
    Ratio2x3,
    /// `Квадрат` (`1:1`).
    Square,
    /// `Круг` (`1:1`, эллиптическая маска; радиус угла не применяется).
    Circle,
    /// `Настроить` (свободное соотношение сторон).
    Custom,
}

impl LiveVideoMask {
    /// Фиксированное соотношение сторон (`width / height`) или `None` для «Настроить».
    pub fn aspect_ratio(self) -> Option<f64> {
        match self {
            Self::Ratio16x9 => Some(16.0 / 9.0),
            Self::Ratio4x3 => Some(4.0 / 3.0),
            Self::Ratio2x3 => Some(2.0 / 3.0),
            Self::Square | Self::Circle => Some(1.0),
            Self::Custom => None,
        }
    }

    /// Короткое имя для агента и отладки.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ratio16x9 => "16:9",
            Self::Ratio4x3 => "4:3",
            Self::Ratio2x3 => "2:3",
            Self::Square => "square",
            Self::Circle => "circle",
            Self::Custom => "custom",
        }
    }

    /// Разобрать строку маски от агента.
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "16:9" | "ratio16x9" => Some(Self::Ratio16x9),
            "4:3" | "ratio4x3" => Some(Self::Ratio4x3),
            "2:3" | "ratio2x3" => Some(Self::Ratio2x3),
            "square" | "1:1" | "квадрат" => Some(Self::Square),
            "circle" | "круг" => Some(Self::Circle),
            "custom" | "настроить" => Some(Self::Custom),
            _ => None,
        }
    }
}

/// Допустимый диапазон масштаба кадра камеры (100 % .. 400 %, как в Keynote 14.5).
pub const MIN_LIVE_VIDEO_SCALE: f64 = 1.0;
pub const MAX_LIVE_VIDEO_SCALE: f64 = 4.0;

fn default_scale() -> f64 {
    1.0
}

fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}

/// Ограничить масштаб кадра камеры в допустимых пределах.
pub fn clamp_live_video_scale(scale: f64) -> f64 {
    if !scale.is_finite() {
        return 1.0;
    }
    scale.clamp(MIN_LIVE_VIDEO_SCALE, MAX_LIVE_VIDEO_SCALE)
}

/// Ограничить радиус угла неотрицательным конечным числом.
pub fn clamp_live_video_corner_radius(radius: f64) -> f64 {
    if !radius.is_finite() || radius < 0.0 {
        0.0
    } else {
        radius.min(500.0)
    }
}

/// Объект «Видеотрансляция» (живая камера на слайде, как в Keynote 14.5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LiveVideoObject {
    /// Идентификатор устройства камеры (`None` — камера по умолчанию).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device_id: Option<String>,
    /// Имя источника (по умолчанию в интерфейсе «Камера по умолчанию»).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source_name: Option<String>,
    /// Масштаб кадра камеры (`1.0` = 100 %, диапазон `1.0..=4.0`).
    #[serde(default = "default_scale")]
    pub scale: f64,
    /// Форма или соотношение сторон маски.
    #[serde(default)]
    pub mask: LiveVideoMask,
    /// Радиус скругления углов в пунктах (`0` по умолчанию; для круга игнорируется).
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub corner_radius: f64,
    /// Заливка фона (если включён флажок «Фон»).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub background: Option<Fill>,
    /// Обводка (вкладка «Стиль»).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stroke: Option<Stroke>,
    /// Описание для доступности.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

impl Default for LiveVideoObject {
    fn default() -> Self {
        Self::new()
    }
}

impl LiveVideoObject {
    pub fn new() -> Self {
        Self {
            device_id: None,
            source_name: None,
            scale: 1.0,
            mask: LiveVideoMask::Ratio16x9,
            corner_radius: 0.0,
            background: None,
            stroke: None,
            description: String::new(),
        }
    }
}
