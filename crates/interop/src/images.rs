//! «Файл › Экспортировать в › Изображения…»: каждый показываемый слайд — картинка
//! размером со слайд в папке, имена «Имя.001.jpeg», как у Keynote.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mk_model::{Document, SlideId};
use image::{ExtendedColorType, ImageEncoder};
use mk_render::{display_p3_icc, rasterize_rgba, slide_scene, stage_scene, BuildStage, FontLibrary, Scene, SceneOptions};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::movie::SlideRange;
use crate::InteropError;

/// «Формат» вкладки «Изображения» в порядке меню Keynote 14.5.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ImagesFormat {
    /// HEIC — кодирует macOS (`sips`).
    Heic,
    /// «JPEG (более высокое качество)» — выбран у Keynote по умолчанию.
    #[default]
    JpegHigh,
    /// «JPEG (меньший размер файла)».
    JpegSmaller,
    Png,
    Tiff,
}

/// Параметры экспорта картинок.
#[derive(Clone, Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ImagesOptions {
    pub slides: SlideRange,
    pub format: ImagesFormat,
    /// «Создать изображение для каждой стадии анимации».
    pub each_build_stage: bool,
    /// Стадии сборок (`pdfBuildStages` окна показа — один расчёт для окна экспорта и агента);
    /// слайда нет — у него нет щелчков, он одна картинка.
    pub build_stages: HashMap<SlideId, Vec<BuildStage>>,
}

/// Что записано.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImagesExport {
    pub files: Vec<PathBuf>,
    pub width: u32,
    pub height: u32,
}

impl ImagesFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Heic => "heic",
            Self::JpegSmaller | Self::JpegHigh => "jpeg",
            Self::Png => "png",
            Self::Tiff => "tiff",
        }
    }

    fn jpeg_quality(self) -> Option<u8> {
        match self {
            Self::JpegSmaller => Some(50),
            Self::JpegHigh => Some(85),
            Self::Heic | Self::Png | Self::Tiff => None,
        }
    }
}

/// Предел стороны картинки, пикселей.
pub const MAX_IMAGE_SIDE: u32 = 16_384;
/// Предел площади картинки, пикселей (~100 Мпикс).
pub const MAX_IMAGE_PIXELS: u64 = 100_000_000;
/// Предел числа картинок за один экспорт (с «каждой стадией анимации»).
pub const MAX_IMAGE_FILES: usize = 5_000;

/// Записать картинки в `folder` (создаётся при нужде); файлы с теми же именами заменяются.
pub fn export_images(doc: &Document, fonts: &FontLibrary, options: &ImagesOptions, folder: &Path, base_name: &str) -> Result<ImagesExport, InteropError> {
    let p = &doc.presentation;
    let total = p.slides.len();
    let (first, last) = match options.slides {
        SlideRange::All if total > 0 => (0, total - 1),
        SlideRange::All => return Err(InteropError::Write("в презентации нет слайдов".into())),
        SlideRange::Range { from, to } => {
            if from == 0 || from > to || to as usize > total {
                return Err(InteropError::Write(format!("неверный диапазон слайдов: с {from} по {to} (всего слайдов: {total})")));
            }
            (from as usize - 1, to as usize - 1)
        }
    };
    let shown: Vec<_> = p.slides[first..=last].iter().filter(|s| !s.skipped).collect();
    if shown.is_empty() {
        return Err(InteropError::Write("в выбранном диапазоне нет показываемых слайдов".into()));
    }
    let width = (p.slide_size.width.round() as u32).max(1);
    let height = (p.slide_size.height.round() as u32).max(1);
    if width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE {
        return Err(InteropError::Write(format!("слайд {width}×{height}: сторона картинки больше {MAX_IMAGE_SIDE} пикселей")));
    }
    if u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS {
        let mp = u64::from(width) * u64::from(height) / 1_000_000;
        return Err(InteropError::Write(format!("слайд {width}×{height} — {mp} Мпикс, картинка больше {} Мпикс", MAX_IMAGE_PIXELS / 1_000_000)));
    }
    let plan: Vec<_> = shown
        .into_iter()
        .map(|slide| {
            let stages = if options.each_build_stage {
                options.build_stages.get(&slide.id).cloned().unwrap_or_default()
            } else {
                Vec::new()
            };
            (slide, stages)
        })
        .collect();
    let count: usize = plan.iter().map(|(_, stages)| stages.len().max(1)).sum();
    if count > MAX_IMAGE_FILES {
        return Err(InteropError::Write(format!("получится {count} картинок — больше {MAX_IMAGE_FILES} за один экспорт; сузьте диапазон слайдов")));
    }
    std::fs::create_dir_all(folder).map_err(|e| InteropError::Write(format!("{}: {e}", folder.display())))?;
    let mut files = Vec::new();
    for (slide, stages) in plan {
        let scene = slide_scene(p, slide, fonts, &SceneOptions::default());
        let scenes: Vec<Scene> = if stages.is_empty() { vec![scene] } else { stages.iter().map(|st| stage_scene(&scene, st)).collect() };
        for scene in &scenes {
            let rgba = rasterize_rgba(scene, &doc.media, fonts, width, height, true).map_err(|e| InteropError::Write(e.to_string()))?;
            let path = folder.join(format!("{base_name}.{:03}.{}", files.len() + 1, options.format.extension()));
            if options.format == ImagesFormat::Heic {
                let png = encode(&rgba, width, height, ImagesFormat::Png)?;
                write_heic(&png, &path)?;
            } else {
                let bytes = encode(&rgba, width, height, options.format)?;
                std::fs::write(&path, bytes).map_err(|e| InteropError::Write(format!("{}: {e}", path.display())))?;
            }
            files.push(path);
        }
    }
    Ok(ImagesExport { files, width, height })
}

/// Что делать с уже существующей папкой.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderReplace {
    /// «Заменить» подтвердили в окне сохранения — как у Keynote, папка целиком новая.
    Always,
    /// Агент: заменять, только если в папке лишь картинки прошлого такого экспорта.
    OnlyPreviousExport,
}

/// Экспорт в папку `folder` (картинки названы по её имени) с заменой прежней папки.
/// Картинки пишутся во временную папку рядом; прежняя отходит в сторону и удаляется только после успеха.
pub fn export_images_replacing(doc: &Document, fonts: &FontLibrary, options: &ImagesOptions, folder: &Path, mode: FolderReplace) -> Result<ImagesExport, InteropError> {
    let fail = |m: String| InteropError::Write(m);
    let base = folder.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or_else(|| fail(format!("{}: нет имени папки", folder.display())))?;
    let parent = folder.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    clean_stale_siblings(parent, &base, folder);
    if folder.exists() {
        if !folder.is_dir() {
            return Err(fail(format!("{}: это не папка", folder.display())));
        }
        if mode == FolderReplace::OnlyPreviousExport {
            let entries = std::fs::read_dir(folder).map_err(|e| fail(format!("{}: {e}", folder.display())))?;
            for entry in entries {
                let name = entry.map_err(|e| fail(e.to_string()))?.file_name().to_string_lossy().into_owned();
                if name != ".DS_Store" && !is_exported_image_name(&name, &base) {
                    return Err(fail(format!("в папке {} есть другие файлы ({name}) — выберите новую папку", folder.display())));
                }
            }
        }
    }
    let tmp = parent.join(format!(".{base}.mk-export-{}", std::process::id()));
    let old = parent.join(format!(".{base}.old-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let done = match export_images(doc, fonts, options, &tmp, &base) {
        Ok(done) => done,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(e);
        }
    };
    match swap_folders(&tmp, folder, &old, |a: &Path, b: &Path| std::fs::rename(a, b)) {
        // Как у Keynote: прежнее содержимое перезаписано, в Корзину не уходит.
        Ok(true) => {
            let _ = std::fs::remove_dir_all(&old);
        }
        Ok(false) => {}
        Err(e) => {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(fail(format!("{}: {e}", folder.display())));
        }
    }
    let files = done.files.iter().filter_map(|f| f.file_name()).map(|n| folder.join(n)).collect();
    Ok(ImagesExport { files, ..done })
}

/// Прежняя папка отходит в сторону (`old`), новая (`tmp`) встаёт на её место.
/// Не встала — прежняя возвращается. Ответ: была ли прежняя (её убирают после успеха).
fn swap_folders(tmp: &Path, folder: &Path, old: &Path, rename: impl Fn(&Path, &Path) -> std::io::Result<()>) -> std::io::Result<bool> {
    let had_previous = folder.exists();
    if had_previous {
        rename(folder, old)?;
    }
    if let Err(e) = rename(tmp, folder) {
        if had_previous {
            let _ = std::fs::rename(old, folder);
        }
        return Err(e);
    }
    Ok(had_previous)
}

/// Сколько временная папка должна простоять без записи, чтобы считаться брошенной:
/// свежую, возможно, прямо сейчас пишет другой экземпляр в ту же папку.
const ABANDONED_AFTER: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// Брошенное прошлыми сбоями рядом с папкой: недописанные «.Имя.mk-export-*» удаляются;
/// «.Имя.old-*» — прежняя папка: нет папки — возвращается на место, есть — удаляется.
fn clean_stale_siblings(parent: &Path, base: &str, folder: &Path) {
    let Ok(entries) = std::fs::read_dir(parent) else { return };
    let (unfinished, previous) = (format!(".{base}.mk-export-"), format!(".{base}.old-"));
    let abandoned = |entry: &std::fs::DirEntry| {
        let idle = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        idle.is_some_and(|idle| idle >= ABANDONED_AFTER)
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !(name.starts_with(&unfinished) || name.starts_with(&previous)) || !abandoned(&entry) {
            continue;
        }
        if name.starts_with(&unfinished) {
            let _ = std::fs::remove_dir_all(entry.path());
        } else if name.starts_with(&previous) {
            if folder.exists() {
                let _ = std::fs::remove_dir_all(entry.path());
            } else {
                let _ = std::fs::rename(entry.path(), folder);
            }
        }
    }
}

/// «Имя.001.jpeg» и подобные — картинка прошлого экспорта в папку «Имя».
fn is_exported_image_name(name: &str, base: &str) -> bool {
    let Some(rest) = name.strip_prefix(base).and_then(|r| r.strip_prefix('.')) else { return false };
    let Some((number, ext)) = rest.split_once('.') else { return false };
    number.len() >= 3 && number.bytes().all(|b| b.is_ascii_digit()) && matches!(ext, "jpeg" | "png" | "tiff" | "heic")
}

/// HEIC пишет macOS: PNG с профилем P3 рядом во временном файле → `sips -s format heic`.
#[cfg(target_os = "macos")]
fn write_heic(png: &[u8], path: &Path) -> Result<(), InteropError> {
    let tmp = path.with_extension("heic-src.png");
    let result = (|| {
        std::fs::write(&tmp, png).map_err(|e| e.to_string())?;
        let out = std::process::Command::new("/usr/bin/sips").args(["-s", "format", "heic"]).arg(&tmp).arg("--out").arg(path).output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        // Код возврата у sips не всегда честный: файл проверяем отдельно.
        let written = std::fs::read(path).map_err(|e| e.to_string())?;
        if written.get(4..8) != Some(b"ftyp") {
            return Err("sips не записал HEIC".into());
        }
        Ok(())
    })();
    let _ = std::fs::remove_file(&tmp);
    result.map_err(|e| {
        let _ = std::fs::remove_file(path);
        InteropError::Write(format!("HEIC {}: {e}", path.display()))
    })
}

#[cfg(not(target_os = "macos"))]
fn write_heic(_png: &[u8], _path: &Path) -> Result<(), InteropError> {
    Err(InteropError::Write("HEIC пишется только на macOS".into()))
}

/// Непрозрачные пиксели слайда в файл формата с профилем Display P3 — цвета как на холсте.
fn encode(premultiplied: &[u8], width: u32, height: u32, format: ImagesFormat) -> Result<Vec<u8>, InteropError> {
    let rgb: Vec<u8> = premultiplied.chunks_exact(4).flat_map(|px| [px[0], px[1], px[2]]).collect();
    let mut out = Vec::new();
    let fail = |e: image::ImageError| InteropError::Write(e.to_string());
    let icc = display_p3_icc();
    match format.jpeg_quality() {
        Some(quality) => {
            let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
            encoder.set_icc_profile(icc).map_err(|e| InteropError::Write(e.to_string()))?;
            encoder.write_image(&rgb, width, height, ExtendedColorType::Rgb8).map_err(fail)?;
        }
        None if format == ImagesFormat::Png => {
            let mut encoder = image::codecs::png::PngEncoder::new(&mut out);
            encoder.set_icc_profile(icc).map_err(|e| InteropError::Write(e.to_string()))?;
            encoder.write_image(&rgb, width, height, ExtendedColorType::Rgb8).map_err(fail)?;
        }
        None => {
            let mut encoder = image::codecs::tiff::TiffEncoder::new(std::io::Cursor::new(&mut out));
            // TIFF-кодировщик `image` профиль может не принять — тогда без него.
            let _ = encoder.set_icc_profile(icc);
            encoder.write_image(&rgb, width, height, ExtendedColorType::Rgb8).map_err(fail)?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::swap_folders;
    use std::cell::Cell;
    use std::path::Path;

    fn setup() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("Слайды");
        let tmp = dir.path().join(".Слайды.mk-export-1");
        let old = dir.path().join(".Слайды.old-1");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("прежний.txt"), b"a").unwrap();
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("новый.txt"), b"b").unwrap();
        (dir, folder, tmp, old)
    }

    #[test]
    fn new_folder_takes_the_place_and_the_previous_one_waits_aside() {
        let (_dir, folder, tmp, old) = setup();
        assert!(swap_folders(&tmp, &folder, &old, |a: &Path, b: &Path| std::fs::rename(a, b)).unwrap(), "прежняя была — её надо убрать");
        assert!(folder.join("новый.txt").exists());
        assert!(old.join("прежний.txt").exists(), "прежняя убирается только после успеха, не здесь");
        assert!(!tmp.exists());
    }

    #[test]
    fn failed_swap_brings_the_previous_folder_back() {
        let (_dir, folder, tmp, old) = setup();
        let calls = Cell::new(0);
        let rename = |a: &Path, b: &Path| {
            calls.set(calls.get() + 1);
            if calls.get() == 2 { Err(std::io::Error::other("диск отвалился")) } else { std::fs::rename(a, b) }
        };
        assert!(swap_folders(&tmp, &folder, &old, rename).is_err());
        assert!(folder.join("прежний.txt").exists(), "прежняя папка вернулась на место");
        assert!(!old.exists());
    }
}
