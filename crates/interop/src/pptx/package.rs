//! Упаковка Open XML: части в ZIP, [Content_Types].xml, связи (.rels).
use std::collections::{BTreeMap, HashMap};
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::xml::{escape, parse, El, XML_DECL};
use crate::InteropError;

pub(crate) mod rel {
    const BASE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    pub fn ty(name: &str) -> String {
        format!("{BASE}/{name}")
    }
    pub const CORE: &str = "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
}

pub(crate) mod ct {
    pub const PRESENTATION: &str = "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml";
    pub const SLIDE: &str = "application/vnd.openxmlformats-officedocument.presentationml.slide+xml";
    pub const LAYOUT: &str = "application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml";
    pub const MASTER: &str = "application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml";
    pub const NOTES_MASTER: &str = "application/vnd.openxmlformats-officedocument.presentationml.notesMaster+xml";
    pub const NOTES_SLIDE: &str = "application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml";
    pub const THEME: &str = "application/vnd.openxmlformats-officedocument.theme+xml";
    pub const PRES_PROPS: &str = "application/vnd.openxmlformats-officedocument.presentationml.presProps+xml";
    pub const VIEW_PROPS: &str = "application/vnd.openxmlformats-officedocument.presentationml.viewProps+xml";
    pub const TABLE_STYLES: &str = "application/vnd.openxmlformats-officedocument.presentationml.tableStyles+xml";
    pub const CORE: &str = "application/vnd.openxmlformats-package.core-properties+xml";
    pub const APP: &str = "application/vnd.openxmlformats-officedocument.extended-properties+xml";
    pub const RELS: &str = "application/vnd.openxmlformats-package.relationships+xml";
}

/// Связи одной части.
#[derive(Default)]
pub(crate) struct Rels {
    items: Vec<(String, String, String, bool)>,
}

impl Rels {
    /// Добавить внутреннюю связь, вернуть её id (`rId1`, `rId2`...).
    pub fn add(&mut self, ty: &str, target: &str) -> String {
        self.add_with_mode(ty, target, false)
    }

    /// Добавить внешнюю связь (`TargetMode="External"`, например гиперссылку).
    pub fn add_external(&mut self, ty: &str, target: &str) -> String {
        self.add_with_mode(ty, target, true)
    }

    fn add_with_mode(&mut self, ty: &str, target: &str, external: bool) -> String {
        if let Some((id, _, _, _)) = self.items.iter().find(|(_, t, tg, ext)| t == ty && tg == target && *ext == external) {
            return id.clone();
        }
        let id = format!("rId{}", self.items.len() + 1);
        self.items.push((id.clone(), ty.to_string(), target.to_string(), external));
        id
    }

    pub fn to_xml(&self) -> String {
        let mut s = String::from(XML_DECL);
        s.push_str("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
        for (id, ty, target, external) in &self.items {
            let mode = if *external { " TargetMode=\"External\"" } else { "" };
            s.push_str(&format!("<Relationship Id=\"{id}\" Type=\"{}\" Target=\"{}\"{mode}/>", escape(ty), escape(target)));
        }
        s.push_str("</Relationships>");
        s
    }
}

/// Путь к файлу связей части: `ppt/slides/slide1.xml` → `ppt/slides/_rels/slide1.xml.rels`.
pub(crate) fn rels_path(part: &str) -> String {
    match part.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None => format!("_rels/{part}.rels"),
    }
}

/// Собирает пакет. Части пишутся в порядке добавления, [Content_Types].xml — первым.
#[derive(Default)]
pub(crate) struct PackageWriter {
    parts: Vec<(String, Arc<[u8]>)>,
    defaults: BTreeMap<String, String>,
    overrides: Vec<(String, String)>,
}

impl PackageWriter {
    pub fn new() -> Self {
        let mut p = Self::default();
        p.defaults.insert("rels".into(), ct::RELS.into());
        p.defaults.insert("xml".into(), "application/xml".into());
        p
    }

    /// XML-часть со своим типом содержимого.
    pub fn add_xml(&mut self, path: &str, content_type: &str, xml: String) {
        self.overrides.push((path.to_string(), content_type.to_string()));
        self.parts.push((path.to_string(), xml.into_bytes().into()));
    }

    pub fn add_rels(&mut self, part: &str, rels: &Rels) {
        self.parts.push((rels_path(part), rels.to_xml().into_bytes().into()));
    }

    /// Двоичная часть: тип задаётся по расширению.
    pub fn add_binary(&mut self, path: &str, mime: &str, bytes: Vec<u8>) {
        self.add_shared_binary(path, mime, bytes.into());
    }

    /// Двоичная часть без копирования буфера (`Arc<[u8]>`).
    pub fn add_shared_binary(&mut self, path: &str, mime: &str, bytes: Arc<[u8]>) {
        if let Some((_, ext)) = path.rsplit_once('.') {
            self.defaults.entry(ext.to_lowercase()).or_insert_with(|| mime.to_string());
        }
        self.parts.push((path.to_string(), bytes));
    }

    fn content_types(&self) -> String {
        let mut s = String::from(XML_DECL);
        s.push_str("<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">");
        for (ext, ty) in &self.defaults {
            s.push_str(&format!("<Default Extension=\"{}\" ContentType=\"{}\"/>", escape(ext), escape(ty)));
        }
        for (path, ty) in &self.overrides {
            s.push_str(&format!("<Override PartName=\"/{}\" ContentType=\"{}\"/>", escape(path), escape(ty)));
        }
        s.push_str("</Types>");
        s
    }

    pub fn finish(self) -> Result<Vec<u8>, InteropError> {
        let err = |e: zip::result::ZipError| InteropError::Write(e.to_string());
        let io = |e: std::io::Error| InteropError::Write(e.to_string());
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.start_file("[Content_Types].xml", deflated).map_err(err)?;
        zip.write_all(self.content_types().as_bytes()).map_err(io)?;
        for (path, bytes) in self.parts {
            let compressed = path.ends_with(".xml") || path.ends_with(".rels") || path.ends_with(".svg");
            zip.start_file(path, if compressed { deflated } else { stored }).map_err(err)?;
            zip.write_all(&bytes).map_err(io)?;
        }
        Ok(zip.finish().map_err(err)?.into_inner())
    }
}

/// Открытый пакет для чтения.
pub(crate) struct Package {
    files: HashMap<String, Arc<[u8]>>,
}

/// Предел распакованного размера презентации.
const MAX_UNPACKED_BYTES: u64 = 1024 * 1024 * 1024;

/// Связь, прочитанная из .rels.
#[derive(Clone, Debug)]
pub(crate) struct Rel {
    pub ty: String,
    /// Полный путь цели внутри пакета (или внешний адрес).
    pub target: String,
    pub external: bool,
}

impl Package {
    pub fn open(bytes: &[u8]) -> Result<Self, InteropError> {
        Self::open_with_limit(bytes, MAX_UNPACKED_BYTES)
    }

    /// Распаковка с пределом общего размера: «ZIP-бомба» не съест память.
    /// Размеры из заголовков ZIP не проверяем — считаем реально прочитанное.
    pub(crate) fn open_with_limit(bytes: &[u8], max_total: u64) -> Result<Self, InteropError> {
        let bad = |e: String| InteropError::BadFile(e);
        let too_large = || bad(format!("распакованный файл слишком большой (больше {} МБ)", max_total / (1024 * 1024)));
        let mut left = max_total;
        let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| bad(e.to_string()))?;
        let mut files = HashMap::new();
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).map_err(|e| bad(e.to_string()))?;
            if f.is_dir() {
                continue;
            }
            let name = f.name().map_err(|e| bad(e.to_string()))?.trim_start_matches('/').to_string();
            let mut buf = Vec::new();
            (&mut f).take(left + 1).read_to_end(&mut buf).map_err(|e| bad(e.to_string()))?;
            if buf.len() as u64 > left {
                return Err(too_large());
            }
            left -= buf.len() as u64;
            files.insert(name, buf.into());
        }
        Ok(Self { files })
    }

    pub fn bytes(&self, path: &str) -> Option<&[u8]> {
        self.files.get(path.trim_start_matches('/')).map(|v| v.as_ref()).or_else(|| {
            // Имена в ZIP иногда отличаются регистром.
            let lower = path.trim_start_matches('/').to_lowercase();
            self.files.iter().find(|(k, _)| k.to_lowercase() == lower).map(|(_, v)| v.as_ref())
        })
    }

    /// Содержимое части без копирования буфера (`Arc<[u8]>`).
    pub fn shared_bytes(&self, path: &str) -> Option<Arc<[u8]>> {
        self.files.get(path.trim_start_matches('/')).cloned().or_else(|| {
            let lower = path.trim_start_matches('/').to_lowercase();
            self.files.iter().find(|(k, _)| k.to_lowercase() == lower).map(|(_, v)| Arc::clone(v))
        })
    }

    pub fn xml(&self, path: &str) -> Result<El, InteropError> {
        let bytes = self.bytes(path).ok_or_else(|| InteropError::BadFile(format!("нет части {path}")))?;
        parse(bytes).map_err(|e| InteropError::BadFile(format!("{path}: {e}")))
    }

    /// Связи части; нет файла связей — пусто.
    pub fn rels(&self, part: &str) -> HashMap<String, Rel> {
        let mut out = HashMap::new();
        let Some(bytes) = self.bytes(&rels_path(part)) else { return out };
        let Ok(root) = parse(bytes) else { return out };
        let base = part.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        for r in root.children_named("Relationship") {
            let (Some(id), Some(ty), Some(target)) = (r.attr("Id"), r.attr("Type"), r.attr("Target")) else { continue };
            let external = r.attr("TargetMode") == Some("External");
            let target = if external { target.to_string() } else { resolve(base, target) };
            out.insert(id.to_string(), Rel { ty: ty.to_string(), target, external });
        }
        out
    }
}

/// Относительный путь цели связи → путь в пакете.
pub(crate) fn resolve(base_dir: &str, target: &str) -> String {
    let target = target.split('#').next().unwrap_or(target);
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_string();
    }
    let mut parts: Vec<&str> = if base_dir.is_empty() { Vec::new() } else { base_dir.split('/').collect() };
    for seg in target.split('/') {
        match seg {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacking_stops_at_size_limit() {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("big.xml", SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)).unwrap();
        zip.write_all(&vec![b'a'; 4096]).unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        let err = Package::open_with_limit(&bytes, 1024).err().expect("слишком большой распакованный размер");
        assert!(err.to_string().contains("слишком"), "{err}");
        assert!(Package::open_with_limit(&bytes, 8192).is_ok());
    }

    #[test]
    fn rels_path_and_resolve() {
        assert_eq!(rels_path("ppt/slides/slide1.xml"), "ppt/slides/_rels/slide1.xml.rels");
        assert_eq!(rels_path("[Content_Types].xml"), "_rels/[Content_Types].xml.rels");
        assert_eq!(resolve("ppt/slides", "../media/image1.png"), "ppt/media/image1.png");
        assert_eq!(resolve("ppt", "slides/slide1.xml"), "ppt/slides/slide1.xml");
        assert_eq!(resolve("ppt/slides", "/ppt/media/a.png"), "ppt/media/a.png");
    }

    #[test]
    fn written_package_reads_back() {
        let mut p = PackageWriter::new();
        let mut rels = Rels::default();
        let id = rels.add(&rel::ty("image"), "../media/image1.png");
        assert_eq!(rels.add(&rel::ty("image"), "../media/image1.png"), id, "одна цель — одна связь");
        p.add_xml("ppt/slides/slide1.xml", ct::SLIDE, "<a/>".into());
        p.add_rels("ppt/slides/slide1.xml", &rels);
        p.add_binary("ppt/media/image1.png", "image/png", vec![1, 2, 3]);
        let bytes = p.finish().unwrap();
        let pkg = Package::open(&bytes).unwrap();
        let types = String::from_utf8(pkg.bytes("[Content_Types].xml").unwrap().to_vec()).unwrap();
        assert!(types.contains("Extension=\"png\""));
        assert!(types.contains("PartName=\"/ppt/slides/slide1.xml\""));
        let r = pkg.rels("ppt/slides/slide1.xml");
        assert_eq!(r[&id].target, "ppt/media/image1.png");
        assert_eq!(pkg.bytes("ppt/media/image1.png").unwrap(), &[1, 2, 3]);
    }
}
