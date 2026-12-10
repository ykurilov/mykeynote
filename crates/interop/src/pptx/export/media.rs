//! Картинки документа → части ppt/media. PowerPoint понимает PNG, JPEG, GIF;
//! WebP переводится в PNG, у SVG рядом кладётся PNG-замена (svgBlip).
use std::collections::HashMap;
use std::sync::Arc;

use mk_model::{Document, MediaId};
use mk_render::ImageEdit;

use super::super::package::PackageWriter;

#[derive(Clone)]
pub(crate) struct ExportedMedia {
    /// Путь растровой картинки внутри пакета (`ppt/media/image1.png`).
    pub raster: String,
    /// Путь исходного SVG, если картинка векторная.
    pub svg: Option<String>,
    pub pixel_size: Option<(u32, u32)>,
}

#[derive(Default)]
pub(crate) struct MediaStore {
    done: HashMap<(MediaId, Option<String>), Option<ExportedMedia>>,
    av_done: HashMap<MediaId, Option<String>>,
    parts: Vec<(String, String, Arc<[u8]>)>,
    drawn: HashMap<String, Option<ExportedMedia>>,
    /// Части диаграмм `ppt/charts/chartN.xml` по порядку, у каждой своя книга с данными.
    charts: Vec<(String, Vec<u8>)>,
}

impl MediaStore {
    /// Картинка для связи; `None` — файла нет или формат не прочитать.
    /// С `edit` — после регулировок и Мгновенной альфы: PNG с теми же
    /// пикселями, что в окне (PowerPoint таких регулировок не повторит).
    pub fn get_edited(&mut self, doc: &Document, id: &MediaId, edit: Option<&ImageEdit>) -> Option<ExportedMedia> {
        let key = (id.clone(), edit.map(ImageEdit::key));
        if let Some(e) = self.done.get(&key) {
            return e.clone();
        }
        let exported = match edit.and_then(|e| doc.media.get(id).and_then(|entry| mk_render::processed_image(entry, e, None))) {
            Some(p) => {
                let path = format!("ppt/media/image{}.png", self.done.len() + 1);
                self.parts.push((path.clone(), "image/png".into(), Arc::clone(&p.png)));
                Some(ExportedMedia { raster: path, svg: None, pixel_size: Some((p.width, p.height)) })
            }
            None => self.export(doc, id),
        };
        self.done.insert(key, exported.clone());
        exported
    }

    fn export(&mut self, doc: &Document, id: &MediaId) -> Option<ExportedMedia> {
        let entry = doc.media.get(id)?;
        let n = self.done.len() + 1;
        let bytes = Arc::clone(&entry.bytes);
        let mime = entry.info.mime.as_str();
        let size = entry.info.pixel_size.or_else(|| pixel_size(&bytes));
        match mime {
            // Повёрнутый по EXIF JPEG — перекодируем прямым: PowerPoint растянул бы его в прямую рамку.
            "image/jpeg" if mk_model::jpeg_needs_turning(&bytes) => {
                let out = mk_model::encode_upright_jpeg(&bytes, 92)?;
                let size = mk_model::picture_pixel_size(&out, "image/jpeg");
                let path = format!("ppt/media/image{n}.jpg");
                self.parts.push((path.clone(), "image/jpeg".into(), out.into()));
                Some(ExportedMedia { raster: path, svg: None, pixel_size: size })
            }
            "image/png" | "image/jpeg" | "image/gif" => {
                let ext = mk_model::extension_for_mime(mime);
                let path = format!("ppt/media/image{n}.{ext}");
                self.parts.push((path.clone(), mime.to_string(), bytes));
                Some(ExportedMedia { raster: path, svg: None, pixel_size: size })
            }
            "image/svg+xml" => {
                let (png, size) = rasterize_svg(&bytes)?;
                let raster = format!("ppt/media/image{n}.png");
                let svg = format!("ppt/media/image{n}.svg");
                self.parts.push((raster.clone(), "image/png".into(), png.into()));
                self.parts.push((svg.clone(), "image/svg+xml".into(), bytes));
                Some(ExportedMedia { raster, svg: Some(svg), pixel_size: Some(size) })
            }
            _ => {
                let mk_model::UprightPicture { image: img, icc_profile } = mk_model::decode_upright_with_profile(&bytes)?;
                let out = mk_model::encode_png(&img, icc_profile)?;
                let path = format!("ppt/media/image{n}.png");
                self.parts.push((path.clone(), "image/png".into(), out.into()));
                Some(ExportedMedia { raster: path, svg: None, pixel_size: Some((img.width(), img.height())) })
            }
        }
    }

    /// Видео- или аудиофайл документа → часть `ppt/media/mediaN.<ext>`.
    /// Повторное обращение к тому же `MediaId` переиспользует ту же часть пакета.
    pub fn get_av(&mut self, doc: &Document, id: &MediaId) -> Option<String> {
        if let Some(cached) = self.av_done.get(id) {
            return cached.clone();
        }
        let exported = doc.media.get(id).map(|entry| {
            let n = self.av_done.len() + 1;
            let mime = entry.info.mime.as_str();
            let ext = match mk_model::extension_for_mime(mime) {
                "bin" if mime.starts_with("video/") => "mp4",
                "bin" if mime.starts_with("audio/") => "m4a",
                e => e,
            };
            let path = format!("ppt/media/media{n}.{ext}");
            self.parts.push((path.clone(), mime.to_string(), Arc::clone(&entry.bytes)));
            path
        });
        self.av_done.insert(id.clone(), exported.clone());
        exported
    }

    /// Нарисованная нами картинка (PNG) под ключом `key`: одинаковые — одной частью пакета.
    pub fn drawn(&mut self, key: String, png: impl FnOnce() -> Option<(Vec<u8>, (u32, u32))>) -> Option<ExportedMedia> {
        if let Some(e) = self.drawn.get(&key) {
            return e.clone();
        }
        let exported = png().map(|(bytes, size)| {
            let path = format!("ppt/media/drawn{}.png", self.drawn.len() + 1);
            self.parts.push((path.clone(), "image/png".into(), bytes.into()));
            ExportedMedia { raster: path, svg: None, pixel_size: Some(size) }
        });
        self.drawn.insert(key, exported.clone());
        exported
    }

    /// Часть диаграммы; возвращает путь цели от слайда (`../charts/chartN.xml`).
    pub fn add_chart(&mut self, chart: &mk_model::ChartObject, palette: &mk_model::ThemePalette) -> String {
        let (chart, theme_from) = crate::pptx::chart::with_theme_colors(chart, palette);
        self.charts.push((crate::pptx::chart::chart_xml_marked(&chart, theme_from), crate::pptx::chart_workbook::chart_workbook(&chart)));
        format!("../charts/chart{}.xml", self.charts.len())
    }

    pub fn write(self, pkg: &mut PackageWriter) {
        for (path, mime, bytes) in self.parts {
            pkg.add_shared_binary(&path, &mime, bytes);
        }
        for (i, (xml, workbook)) in self.charts.into_iter().enumerate() {
            let part = format!("ppt/charts/chart{}.xml", i + 1);
            let book = format!("ppt/embeddings/Microsoft_Excel_Sheet{}.xlsx", i + 1);
            pkg.add_xml(&part, crate::pptx::chart::CHART_CT, xml);
            pkg.add_binary(&book, crate::pptx::chart_workbook::WORKBOOK_CT, workbook);
            let mut rels = crate::pptx::package::Rels::default();
            // Id совпадает с `externalData r:id` в chart_xml.
            rels.add(crate::pptx::chart_workbook::PACKAGE_REL, &format!("../embeddings/Microsoft_Excel_Sheet{}.xlsx", i + 1));
            pkg.add_rels(&part, &rels);
        }
    }
}

/// Размер картинки, каким его показывает окно (JPEG — с EXIF-поворотом).
pub(crate) fn pixel_size(bytes: &[u8]) -> Option<(u32, u32)> {
    mk_model::sniff_mime(bytes).and_then(|mime| mk_model::picture_pixel_size(bytes, mime)).or_else(|| {
        image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok()
    })
}

fn rasterize_svg(bytes: &[u8]) -> Option<(Vec<u8>, (u32, u32))> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default()).ok()?;
    let size = tree.size();
    // Не меньше 1024 точек по длинной стороне: замена должна быть чёткой.
    let scale = (1024.0 / size.width().max(size.height())).max(1.0);
    let (w, h) = ((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32);
    let mut pixmap = tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Some((pixmap.encode_png().ok()?, (w, h)))
}
