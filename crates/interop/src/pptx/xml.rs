//! Запись XML (простым построителем строк) и разбор в маленькое дерево.
use std::fmt::Write as _;

use quick_xml::events::Event;
use quick_xml::Reader;

pub(crate) const XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

pub(crate) fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // Управляющие символы XML 1.0 не допускает.
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' && c != '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// Построитель XML. Атрибуты — пары (имя, значение), значение экранируется.
#[derive(Default)]
pub(crate) struct Xml {
    out: String,
}

pub(crate) type Attrs<'a> = &'a [(&'a str, String)];

impl Xml {
    pub fn new() -> Self {
        Self { out: String::from(XML_DECL) }
    }

    /// Без объявления XML: для вставки фрагмента в другой документ.
    pub fn fragment() -> Self {
        Self::default()
    }

    fn start(&mut self, tag: &str, attrs: Attrs) {
        self.out.push('<');
        self.out.push_str(tag);
        for (k, v) in attrs {
            let _ = write!(self.out, " {k}=\"{}\"", escape(v));
        }
    }

    pub fn open(&mut self, tag: &str, attrs: Attrs) {
        self.start(tag, attrs);
        self.out.push('>');
    }

    pub fn close(&mut self, tag: &str) {
        let _ = write!(self.out, "</{tag}>");
    }

    pub fn empty(&mut self, tag: &str, attrs: Attrs) {
        self.start(tag, attrs);
        self.out.push_str("/>");
    }

    /// Элемент с вложенным содержимым.
    pub fn el(&mut self, tag: &str, attrs: Attrs, body: impl FnOnce(&mut Xml)) {
        self.open(tag, attrs);
        body(self);
        self.close(tag);
    }

    /// Элемент с текстом.
    pub fn text_el(&mut self, tag: &str, attrs: Attrs, text: &str) {
        self.open(tag, attrs);
        self.out.push_str(&escape(text));
        self.close(tag);
    }

    /// Готовый XML как есть.
    pub fn raw(&mut self, xml: &str) {
        self.out.push_str(xml);
    }

    pub fn finish(self) -> String {
        self.out
    }
}

/// Узел дерева разобранного XML. Имена элементов и атрибутов — без префикса
/// пространства имён, кроме атрибутов связей (`r:id`, `r:embed`...): им
/// всегда ставится префикс `r:`, чтобы не путать с обычным `id`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct El {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<El>,
    /// Текст непосредственно внутри элемента.
    pub text: String,
}

const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

impl El {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    pub fn attr_i64(&self, name: &str) -> Option<i64> {
        self.attr(name).and_then(|v| v.trim().parse::<f64>().ok()).map(|v| v.round() as i64)
    }

    pub fn attr_f64(&self, name: &str) -> Option<f64> {
        self.attr(name).and_then(|v| v.trim().parse::<f64>().ok())
    }

    /// `"1"`/`"true"` — истина, `"0"`/`"false"` — ложь.
    pub fn attr_bool(&self, name: &str) -> Option<bool> {
        match self.attr(name)? {
            "1" | "true" | "on" => Some(true),
            "0" | "false" | "off" => Some(false),
            _ => None,
        }
    }

    pub fn child(&self, name: &str) -> Option<&El> {
        self.children.iter().find(|c| c.name == name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a El> + 'a {
        self.children.iter().filter(move |c| c.name == name)
    }

    /// Путь по первым детям: `el.path(&["spPr", "xfrm"])`.
    pub fn path(&self, names: &[&str]) -> Option<&El> {
        let mut cur = self;
        for n in names {
            cur = cur.child(n)?;
        }
        Some(cur)
    }

    /// Все потомки с этим именем (в глубину, по порядку документа).
    pub fn descendants<'a>(&'a self, name: &str, out: &mut Vec<&'a El>) {
        for c in &self.children {
            if c.name == name {
                out.push(c);
            }
            c.descendants(name, out);
        }
    }
}

/// Разобрать XML в дерево. Возвращает корневой элемент.
pub(crate) fn parse(xml: &[u8]) -> Result<El, String> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<El> = vec![El::default()];
    let mut rel_prefixes: Vec<String> = vec!["r".to_string()];
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) => {
                let el = element(&e, &mut rel_prefixes)?;
                stack.push(el);
            }
            Event::Empty(e) => {
                let el = element(&e, &mut rel_prefixes)?;
                stack.last_mut().expect("корень").children.push(el);
            }
            Event::End(_) => {
                let el = stack.pop().ok_or("лишний закрывающий тег")?;
                stack.last_mut().ok_or("лишний закрывающий тег")?.children.push(el);
            }
            Event::Text(t) => {
                let s = t.decode().map_err(|e| e.to_string())?;
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&s);
                }
            }
            Event::CData(t) => {
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&String::from_utf8_lossy(&t));
                }
            }
            Event::GeneralRef(r) => {
                let resolved = if r.is_char_ref() {
                    r.resolve_char_ref().map_err(|e| e.to_string())?.map(String::from)
                } else {
                    match r.decode().map_err(|e| e.to_string())?.as_ref() {
                        "amp" => Some("&".into()),
                        "lt" => Some("<".into()),
                        "gt" => Some(">".into()),
                        "quot" => Some("\"".into()),
                        "apos" => Some("'".into()),
                        _ => None,
                    }
                };
                if let (Some(s), Some(top)) = (resolved, stack.last_mut()) {
                    top.text.push_str(&s);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        return Err("XML оборван".into());
    }
    stack.pop().unwrap().children.into_iter().next().ok_or_else(|| "пустой XML".to_string())
}

fn local(name: &[u8]) -> (String, String) {
    let s = String::from_utf8_lossy(name);
    match s.split_once(':') {
        Some((p, l)) => (p.to_string(), l.to_string()),
        None => (String::new(), s.to_string()),
    }
}

fn element(e: &quick_xml::events::BytesStart, rel_prefixes: &mut Vec<String>) -> Result<El, String> {
    let (_, name) = local(e.name().as_ref());
    let mut raw = Vec::new();
    for a in e.attributes().with_checks(false) {
        let a = a.map_err(|e| e.to_string())?;
        let key = String::from_utf8_lossy(a.key.as_ref()).to_string();
        let value = a.unescape_value().map_err(|e| e.to_string())?.to_string();
        if let Some(p) = key.strip_prefix("xmlns:") {
            if value == REL_NS && !rel_prefixes.iter().any(|x| x == p) {
                rel_prefixes.push(p.to_string());
            }
        }
        raw.push((key, value));
    }
    let attrs = raw
        .into_iter()
        .filter(|(k, _)| k != "xmlns" && !k.starts_with("xmlns:"))
        .map(|(k, v)| {
            let (p, l) = local(k.as_bytes());
            if !p.is_empty() && rel_prefixes.contains(&p) {
                (format!("r:{l}"), v)
            } else {
                (l, v)
            }
        })
        .collect();
    Ok(El { name, attrs, children: Vec::new(), text: String::new() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writer_escapes_text_and_attributes() {
        let mut x = Xml::fragment();
        x.text_el("a:t", &[("x", "a\"<b>".into())], "Том & Джерри <3");
        assert_eq!(x.finish(), "<a:t x=\"a&quot;&lt;b&gt;\">Том &amp; Джерри &lt;3</a:t>");
    }

    #[test]
    fn parser_strips_prefixes_but_keeps_relationship_attrs() {
        let xml = br#"<?xml version="1.0"?>
<p:sldId xmlns:p="urn:p" xmlns:rel="http://schemas.openxmlformats.org/officeDocument/2006/relationships" id="256" rel:id="rId2"><a:t xml:space="preserve"> A &amp; B &#1046;</a:t></p:sldId>"#;
        let el = parse(xml).unwrap();
        assert_eq!(el.name, "sldId");
        assert_eq!(el.attr("id"), Some("256"));
        assert_eq!(el.attr("r:id"), Some("rId2"));
        assert_eq!(el.child("t").unwrap().text, " A & B Ж");
    }

    #[test]
    fn parser_rejects_broken_xml() {
        assert!(parse(b"<a><b></a>").is_err() || parse(b"<a><b>").is_err());
        assert!(parse(b"<a><b>").is_err());
    }
}
