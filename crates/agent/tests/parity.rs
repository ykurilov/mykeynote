//! Паритет пульта с окном: всё, что человек меняет в окне, агент меняет
//! через пульт. Три проверки ловят дыру сами, без списка «что уже есть»:
//!
//! 1. **Модель.** Схема документа берётся из типов ядра (ts-rs, всегда
//!    свежая). Каждое поле и каждый вариант, достижимые из `Presentation`,
//!    агент должен суметь задать: сценарий `edit` ниже даёт этому полю новое
//!    значение. Новое поле в модели без операции в пульте — красный тест.
//! 2. **Команды ядра.** Каждый вариант `Command` агент порождает через `edit`
//!    или он в списке `COMMAND_EQUIVALENTS` с объяснением.
//! 3. **Команды окна.** Каждая команда Tauri приложения отображена на
//!    инструмент пульта или помечена как служебная для окна.
//!
//! Исключения допустимы только с причиной, и их мало: каждое читается как
//! «агенту это не нужно, потому что…».
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;

use serde_json::{json, Value};
use ts_rs::TS;

use mk_agent::{tool_specs, Console, ToolCall};
use mk_core::Workspace;
use mk_render::FontLibrary;

// ============================================================ схема из ts-rs

#[derive(Clone, Debug)]
enum Ty {
    Prim,
    Ref(String),
    Array(Box<Ty>),
    Tuple(Vec<Ty>),
    Lit(String),
    Obj(Vec<(String, bool, Ty)>),
    Union(Vec<Ty>),
    Inter(Vec<Ty>),
}

struct Parser {
    toks: Vec<String>,
    pos: usize,
}

impl Parser {
    fn new(src: &str) -> Self {
        let mut toks = Vec::new();
        let cs: Vec<char> = src.chars().collect();
        let mut i = 0;
        while i < cs.len() {
            let c = cs[i];
            if c.is_whitespace() {
                i += 1;
            } else if c == '"' {
                let start = i;
                i += 1;
                while cs[i] != '"' {
                    i += 1;
                }
                i += 1;
                toks.push(cs[start..i].iter().collect());
            } else if c.is_alphanumeric() || c == '_' || c == '-' || c == '.' {
                let start = i;
                while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_' || cs[i] == '-' || cs[i] == '.') {
                    i += 1;
                }
                toks.push(cs[start..i].iter().collect());
            } else {
                toks.push(c.to_string());
                i += 1;
            }
        }
        Self { toks, pos: 0 }
    }
    fn peek(&self) -> &str {
        self.toks.get(self.pos).map(String::as_str).unwrap_or("")
    }
    fn next(&mut self) -> String {
        let t = self.peek().to_string();
        self.pos += 1;
        t
    }
    fn eat(&mut self, t: &str) {
        assert_eq!(self.next(), t, "разбор ts-rs: ожидался {t} около {:?}", &self.toks[self.pos.saturating_sub(5)..self.pos.min(self.toks.len())]);
    }
    fn ty(&mut self) -> Ty {
        let mut alts = vec![self.inter()];
        while self.peek() == "|" {
            self.next();
            alts.push(self.inter());
        }
        if alts.len() == 1 { alts.pop().unwrap() } else { Ty::Union(alts) }
    }
    fn inter(&mut self) -> Ty {
        let mut parts = vec![self.prim()];
        while self.peek() == "&" {
            self.next();
            parts.push(self.prim());
        }
        if parts.len() == 1 { parts.pop().unwrap() } else { Ty::Inter(parts) }
    }
    fn prim(&mut self) -> Ty {
        let t = self.next();
        match t.as_str() {
            "{" => {
                let mut fields = Vec::new();
                while self.peek() != "}" {
                    let key = self.next().trim_matches('"').to_string();
                    let optional = self.peek() == "?";
                    if optional {
                        self.next();
                    }
                    self.eat(":");
                    fields.push((key, optional, self.ty()));
                    if self.peek() == "," {
                        self.next();
                    }
                }
                self.eat("}");
                Ty::Obj(fields)
            }
            "[" => {
                let mut items = vec![self.ty()];
                while self.peek() == "," {
                    self.next();
                    items.push(self.ty());
                }
                self.eat("]");
                Ty::Tuple(items)
            }
            "Array" => {
                self.eat("<");
                let inner = self.ty();
                self.eat(">");
                Ty::Array(Box::new(inner))
            }
            "number" | "string" | "boolean" | "null" | "bigint" | "unknown" => Ty::Prim,
            s if s.starts_with('"') => Ty::Lit(s.trim_matches('"').to_string()),
            s if s.chars().next().is_some_and(|c| c.is_ascii_digit()) => Ty::Prim,
            s => Ty::Ref(s.to_string()),
        }
    }
}

/// Все типы, достижимые из `Presentation` и `Command`, по свежему экспорту ts-rs.
fn schema() -> HashMap<String, Ty> {
    let dir = tempfile::tempdir().unwrap();
    let cfg = ts_rs::Config::new().with_out_dir(dir.path());
    mk_model::Presentation::export_all(&cfg).unwrap();
    mk_core::Command::export_all(&cfg).unwrap();
    let mut out = HashMap::new();
    for e in std::fs::read_dir(dir.path()).unwrap() {
        let path = e.unwrap().path();
        let src = std::fs::read_to_string(&path).unwrap();
        let mut clean = String::new();
        let mut rest = src.as_str();
        while let Some(i) = rest.find("/*") {
            clean.push_str(&rest[..i]);
            rest = &rest[rest[i..].find("*/").unwrap() + i + 2..];
        }
        clean.push_str(rest);
        let clean: String = clean.lines().filter(|l| !l.trim_start().starts_with("//") && !l.trim_start().starts_with("import")).collect::<Vec<_>>().join("\n");
        let decl = clean.trim().strip_prefix("export type ").unwrap_or_else(|| panic!("{}: {clean}", path.display()));
        let (name, body) = decl.split_once('=').unwrap();
        let body = body.trim().trim_end_matches(';');
        let mut p = Parser::new(body);
        let ty = p.ty();
        assert_eq!(p.peek(), "", "{}: не разобран хвост", name.trim());
        out.insert(name.trim().to_string(), ty);
    }
    out
}

// ============================================================ грани модели

/// «Грань» — то, что можно задать: `Тип.поле`, `Тип#вариант`,
/// `Тип#вариант.поле` или `Тип=значение` для простых перечислений.
struct Walker<'a> {
    schema: &'a HashMap<String, Ty>,
    /// Грань → набор увиденных значений (JSON-строкой).
    seen: BTreeMap<String, BTreeSet<String>>,
}

impl<'a> Walker<'a> {
    fn resolve(&self, t: &'a Ty) -> &'a Ty {
        match t {
            Ty::Ref(n) => self.schema.get(n).map(|t| self.resolve(t)).unwrap_or(t),
            t => t,
        }
    }

    /// Все грани типа (без значений).
    fn facets(&self, ty: &Ty, ctx: &str, visited: &mut BTreeSet<String>, out: &mut BTreeSet<String>) {
        match ty {
            Ty::Prim | Ty::Lit(_) => {}
            Ty::Ref(n) => {
                if let Some(t) = self.schema.get(n) {
                    if visited.insert(n.clone()) {
                        self.facets(t, n, visited, out);
                    }
                }
            }
            Ty::Array(t) => self.facets(t, ctx, visited, out),
            Ty::Tuple(ts) => ts.iter().for_each(|t| self.facets(t, ctx, visited, out)),
            Ty::Obj(fields) => {
                for (k, _, t) in fields {
                    if k == "type" {
                        continue;
                    }
                    out.insert(format!("{ctx}.{k}"));
                    let inner = if matches!(t, Ty::Ref(_)) { ctx.to_string() } else { format!("{ctx}.{k}") };
                    self.facets(t, &inner, visited, out);
                }
            }
            Ty::Inter(parts) => parts.iter().for_each(|p| self.facets(p, ctx, visited, out)),
            Ty::Union(alts) => {
                for a in alts {
                    match a {
                        Ty::Lit(l) => {
                            out.insert(format!("{ctx}={l}"));
                        }
                        Ty::Prim => {}
                        other => match tag_of(other, self) {
                            Some(tag) => {
                                out.insert(format!("{ctx}#{tag}"));
                                self.facets(other, &format!("{ctx}#{tag}"), visited, out);
                            }
                            None => self.facets(other, ctx, visited, out),
                        },
                    }
                }
            }
        }
    }

    /// Грань → «путь=значение». Путь идёт по id объектов, где они есть:
    /// вставка в начало списка не выдаёт себя за правку всех полей.
    fn record(&mut self, facet: String, path: &str, v: &Value) {
        self.seen.entry(facet).or_default().insert(format!("{path}={v}"));
    }

    fn walk(&mut self, v: &Value, ty: &'a Ty, ctx: &str, path: &str) {
        match ty {
            Ty::Prim | Ty::Lit(_) => {}
            Ty::Ref(n) => {
                if let Some(t) = self.schema.get(n) {
                    self.walk(v, t, n, path);
                }
            }
            Ty::Array(t) => {
                for (i, item) in v.as_array().into_iter().flatten().enumerate() {
                    let step = item.get("id").and_then(Value::as_str).map_or_else(|| i.to_string(), str::to_string);
                    self.walk(item, t, ctx, &format!("{path}/{step}"));
                }
            }
            Ty::Tuple(ts) => {
                for (i, (item, t)) in v.as_array().into_iter().flatten().zip(ts).enumerate() {
                    self.walk(item, t, ctx, &format!("{path}/{i}"));
                }
            }
            Ty::Obj(fields) => {
                for (k, _, t) in fields {
                    if k == "type" {
                        continue;
                    }
                    let Some(fv) = v.get(k).filter(|x| !x.is_null()) else { continue };
                    let p = format!("{path}.{k}");
                    self.record(format!("{ctx}.{k}"), &p, fv);
                    let inner = if matches!(t, Ty::Ref(_)) { ctx.to_string() } else { format!("{ctx}.{k}") };
                    self.walk(fv, t, &inner, &p);
                }
            }
            Ty::Inter(parts) => {
                for p in parts {
                    self.walk(v, p, ctx, path);
                }
            }
            Ty::Union(alts) => {
                if let Some(s) = v.as_str() {
                    if alts.iter().any(|a| matches!(a, Ty::Lit(l) if l == s)) {
                        self.record(format!("{ctx}={s}"), path, v);
                    }
                    return;
                }
                let tag = v.get("type").and_then(Value::as_str);
                for a in alts {
                    match (tag_of(a, self), tag) {
                        (Some(t), Some(vt)) if t == vt => {
                            self.record(format!("{ctx}#{t}"), path, v);
                            self.walk(v, a, &format!("{ctx}#{t}"), path);
                        }
                        (None, _) if !matches!(a, Ty::Prim | Ty::Lit(_)) => self.walk(v, a, ctx, path),
                        _ => {}
                    }
                }
            }
        }
    }
}

/// Значение поля `"type"` варианта (у `{ "type": "x" } & Obj` — тоже).
fn tag_of(t: &Ty, w: &Walker) -> Option<String> {
    match w.resolve(t) {
        Ty::Obj(fields) => fields.iter().find(|(k, _, _)| k == "type").and_then(|(_, _, t)| match t {
            Ty::Lit(l) => Some(l.clone()),
            _ => None,
        }),
        Ty::Inter(parts) => parts.iter().find_map(|p| tag_of(p, w)),
        _ => None,
    }
}

// ============================================================ сценарий агента

fn console() -> Console {
    stand_in_subject_finder_without_vision();
    Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()))
}

/// «Удалить фон» ищет предмет системным Vision, а его нет на Linux общего прогона. Там операция идёт тем же
/// путём, но предмет — середина картинки. На macOS остаётся настоящий Vision.
fn stand_in_subject_finder_without_vision() {
    #[cfg(not(target_os = "macos"))]
    mk_interop::use_stand_in_subject_finder(|_, w, h| {
        (0..h).flat_map(|y| (0..w).map(move |x| if (w / 4..w - w / 4).contains(&x) && (h / 4..h - h / 4).contains(&y) { 255 } else { 0 })).collect()
    });
}

/// Ссылки `$имя` живут внутри одного вызова `edit`; созданное раньше
/// подставляется по ответу «created $имя=id».
#[derive(Default)]
struct Refs(BTreeMap<String, String>);

impl Refs {
    fn resolve(&self, v: &Value) -> Value {
        match v {
            Value::String(s) => {
                let (prefix, name) = s.strip_prefix("layout:").map_or(("", s.as_str()), |n| ("layout:", n));
                match name.strip_prefix('$').and_then(|n| self.0.get(n)) {
                    // Ответ уже называет макет как `layout:ID`.
                    Some(id) if id.starts_with("layout:") => Value::String(id.clone()),
                    Some(id) => Value::String(format!("{prefix}{id}")),
                    None => v.clone(),
                }
            }
            Value::Array(a) => Value::Array(a.iter().map(|x| self.resolve(x)).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), self.resolve(x))).collect()),
            other => other.clone(),
        }
    }

    fn learn(&mut self, out: &str) {
        for word in out.split_whitespace() {
            if let Some((name, id)) = word.strip_prefix('$').and_then(|w| w.split_once('=')) {
                self.0.insert(name.to_string(), id.to_string());
            }
        }
    }
}

fn run(c: &Console, refs: &mut Refs, ops: Value) -> Value {
    let ops = refs.resolve(&ops);
    let out = c.call(&ToolCall::new("edit", json!({ "ops": ops.clone() })));
    assert!(!out.is_error, "edit: {}", out.text());
    refs.learn(&out.text());
    ops
}

fn png(dir: &Path, name: &str, w: u32, h: u32, rgb: [u8; 3]) -> String {
    let p = dir.join(name);
    image::RgbaImage::from_pixel(w, h, image::Rgba([rgb[0], rgb[1], rgb[2], 255])).save(&p).unwrap();
    p.to_string_lossy().into_owned()
}

fn mp4_file(dir: &Path, name: &str, width: u32, height: u32, duration_ms: u32) -> String {
    fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + body.len());
        out.extend_from_slice(&((8 + body.len()) as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out
    }
    let mut mvhd = vec![0u8; 100];
    mvhd[12..16].copy_from_slice(&1000u32.to_be_bytes());
    mvhd[16..20].copy_from_slice(&duration_ms.to_be_bytes());
    let mut tkhd = vec![0u8; 84];
    tkhd[76..80].copy_from_slice(&(width << 16).to_be_bytes());
    tkhd[80..84].copy_from_slice(&(height << 16).to_be_bytes());
    let mut hdlr = vec![0u8; 25];
    hdlr[8..12].copy_from_slice(b"vide");
    let mut trak = bx(b"tkhd", &tkhd);
    trak.extend_from_slice(&bx(b"mdia", &bx(b"hdlr", &hdlr)));
    let mut moov = bx(b"mvhd", &mvhd);
    moov.extend_from_slice(&bx(b"trak", &trak));
    let mut bytes = bx(b"ftyp", b"isom\0\0\0\0isom");
    bytes.extend_from_slice(&bx(b"moov", &moov));
    let p = dir.join(name);
    std::fs::write(&p, bytes).unwrap();
    p.to_string_lossy().into_owned()
}

fn wav_file(dir: &Path, name: &str, duration_ms: u32) -> String {
    let byte_rate = 16000u32;
    let data_len = (byte_rate as u64 * duration_ms as u64 / 1000) as u32;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&8000u32.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.resize(out.len() + data_len as usize, 0);
    let p = dir.join(name);
    std::fs::write(&p, out).unwrap();
    p.to_string_lossy().into_owned()
}

/// Создание: по объекту каждого вида с параметрами по умолчанию.
fn base_ops(img: &str) -> Value {
    let dir = Path::new(img).parent().unwrap();
    let vid1 = mp4_file(dir, "v1.mp4", 640, 360, 4000);
    let aud1 = wav_file(dir, "a1.wav", 3000);
    let mut ops = vec![
        json!({ "op": "addSlide", "layout": "title-body", "title": "A", "body": "B" }),
        json!({ "op": "addSlide", "layout": "blank", "ref": "s" }),
        json!({ "op": "addText", "slide": "$s", "text": "t", "ref": "t" }),
        json!({ "op": "addImage", "slide": "$s", "path": img, "frame": [0, 0, 100, 100], "ref": "img" }),
        json!({ "op": "addVideo", "slide": "$s", "path": vid1, "frame": [10, 10, 320, 180], "ref": "vid" }),
        json!({ "op": "addAudio", "slide": "$s", "path": aud1, "frame": [20, 20], "ref": "aud" }),
        json!({ "op": "addTable", "slide": "$s", "rows": [["a", "b"], ["c", "d"]], "ref": "tab" }),
        json!({ "op": "addChart", "slide": "$s", "kind": "column", "ref": "chart" }),
        json!({ "op": "addLayout", "name": "L", "ref": "lay" }),
    ];
    for (i, shape) in ["rectangle", "roundedRectangle", "ellipse", "triangle", "diamond", "polygon", "star", "arrow", "line", "rightTriangle", "doubleArrow", "quoteBubble", "callout"].iter().enumerate() {
        ops.push(json!({ "op": "addShape", "slide": "$s", "shape": shape, "frame": [10 * i, 10, 100, 100], "ref": format!("sh{i}") }));
    }
    ops.push(json!({ "op": "addShape", "slide": "$s", "shape": { "type": "path", "d": "M0 0 L10 10" }, "frame": [0, 0, 50, 50], "ref": "path" }));
    ops.push(json!({ "op": "group", "objects": ["$sh0", "$sh1"], "ref": "g" }));
    Value::Array(ops)
}

/// Изменения: всё, что человек может поменять в окне.
fn modify_ops(img: &str, img2: &str) -> Value {
    let dir = Path::new(img2).parent().unwrap();
    let vid2 = mp4_file(dir, "v2.mp4", 1280, 720, 6500);
    let aud2 = wav_file(dir, "a2.wav", 5200);
    let song = img2.replace("b.png", "song.mp3");
    std::fs::write(&song, b"ID3\x04\x00\x00\x00\x00music").unwrap();
    let all_char = json!({ "font": "Georgia", "size": 33, "bold": true, "italic": true, "underline": true, "strike": true, "color": "#123456",
        "spacing": 2, "weight": 300, "baseline": 3, "caps": "small" });
    let all_para = json!({ "align": "justify", "direction": "rtl", "lineSpacing": 1.7, "lineRule": "atLeast", "spaceBefore": 5, "spaceAfter": 7, "bullet": "•",
        "firstIndent": 3, "leftIndent": 4, "rightIndent": 5, "bulletIndent": 6, "textIndent": 7, "bulletColor": "#123456", "bulletSize": 150, "bulletShift": -3, "dropCap": 2, "indent": 11,
        "paragraphBorder": { "sides": "all", "color": "#123456", "width": 2, "dash": "dash", "offset": 8, "rounded": true }, "paragraphBackground": "#654321" });
    let mut builds = Vec::new();
    // $sh0 и $sh1 в группе $g: анимация — у группы целиком.
    for (o, e) in [("$g", "appear"), ("$sh2", "dissolve"), ("$sh8", "scale")] {
        builds.push(json!({ "object": o, "effect": e, "trigger": "withPrevious", "duration": 700 }));
    }
    builds.push(json!({ "object": "$sh3", "effect": "moveIn", "direction": "up", "trigger": "afterPrevious", "delay": 300, "byParagraph": true }));
    builds.push(json!({ "object": "$sh3", "effect": "dissolve", "byParagraph": "groups", "range": [1, 2] }));
    builds.push(json!({ "object": "$sh3", "effect": "dissolve", "phase": "out", "text": "word", "textDelay": 80 }));
    builds.push(json!({ "object": "$sh3", "effect": "scale", "text": "character" }));
    for e in ["expand", "drop", "twirl", "fadeAndScale", "iris", "pivot", "blur", "bounceIn", "spin", "compress", "squish", "flash", "scaleBig", "orbital"] {
        builds.push(json!({ "object": "$sh2", "effect": e }));
    }
    for e in ["keyboard", "shimmer", "sparkle"] {
        builds.push(json!({ "object": "$t", "effect": e }));
    }
    builds.push(json!({ "object": "$t", "effect": "keyboard", "order": "backward", "cursor": false }));
    builds.push(json!({ "object": "$sh2", "effect": "blinds", "direction": "up" }));
    builds.push(json!({ "object": "$sh2", "effect": "mirror", "direction": "left", "bounce": false }));
    builds.push(json!({ "object": "$sh2", "effect": "spinAndScale", "clockwise": false }));
    builds.push(json!({ "object": "$sh2", "effect": "lineDraw", "direction": "startToEnd", "includeEndpoints": true, "ease": "inOut" }));
    builds.push(json!({ "object": "$sh2", "effect": "lineDraw", "direction": "endToStart", "includeEndpoints": false, "ease": "in" }));
    builds.push(json!({ "object": "$sh2", "effect": "lineDraw", "direction": "fromCenter", "phase": "out", "ease": "out" }));
    builds.push(json!({ "object": "$sh2", "effect": "lineDraw", "direction": "clockwise", "ease": "none" }));
    builds.push(json!({ "object": "$sh2", "effect": "lineDraw", "direction": "counterClockwise", "phase": "out" }));
    builds.push(json!({ "object": "$sh2", "effect": "cube", "direction": "down", "bounce": false }));
    for e in ["fadeAndMove", "skid", "driftAndScale", "flyIn", "swoosh", "drift"] {
        builds.push(json!({ "object": "$sh2", "effect": e, "direction": "down" }));
    }
    builds.push(json!({ "object": "$vid", "effect": "startMovie" }));
    builds.push(json!({ "object": "$vid", "effect": "stopMovie" }));
    builds.push(json!({ "object": "$aud", "effect": "startAudio" }));
    builds.push(json!({ "object": "$aud", "effect": "stopAudio" }));
    builds.push(json!({ "object": "$sh3", "effect": "dissolve", "byParagraph": "highlighted" }));
    builds.push(json!({ "object": "$sh3", "effect": "dissolve", "byTable": "rows" }));
    builds.push(json!({ "object": "$sh3", "effect": "dissolve", "byTable": "columns" }));
    builds.push(json!({ "object": "$sh3", "effect": "dissolve", "phase": "out", "byTable": "cells" }));
    for by in ["background", "series", "sets", "seriesElements", "setElements", "segments"] {
        builds.push(json!({ "object": "$sh3", "effect": "dissolve", "byChart": by }));
    }
    builds.push(json!({ "object": "$sh4", "effect": "wipe", "direction": "down", "phase": "out" }));
    builds.push(json!({ "object": "$sh5", "effect": "move", "path": [[1, 2], [3, 4]], "curved": true, "alignToPath": true, "ease": "out" }));
    builds.push(json!({ "object": "$sh5", "effect": "rotate", "degrees": 45, "ease": "none" }));
    builds.push(json!({ "object": "$sh6", "effect": "resize", "percent": 150, "ease": "inOut" }));
    builds.push(json!({ "object": "$sh6", "effect": "opacity", "opacity": 0.3, "ease": "in" }));
    for e in ["blink", "bounce", "flip", "jiggle", "pop", "pulse"] {
        builds.push(json!({ "object": "$sh7", "effect": e }));
    }
    let mut ops = vec![
        json!({ "op": "setLocale", "language": "de", "region": "AT" }),
        json!({ "op": "setTitle", "title": "Другое" }),
        json!({ "op": "setTheme", "theme": "black" }),
        json!({ "op": "setColors", "colors": { "gold": "#F5B83D" } }),
        json!({ "op": "setColors", "colors": { "Gold": "#FFD700" } }),
        // У «Чёрной», как у Keynote, нет стилей изображений с тенью: тень в стиль — с картинки.
        json!({ "op": "update", "object": "$img", "shadow": { "color": "#445566", "x": 2, "y": 3, "blur": 4 } }),
        json!({ "op": "addImageStyle", "object": "$img" }),
        json!({ "op": "addLineStyle", "object": "$sh8" }),
        json!({ "op": "updateImageStyle", "preset": 7, "object": "$img" }),
        json!({ "op": "updateLineStyle", "preset": 7, "object": "$sh8" }),
        json!({ "op": "addStyle", "object": "$sh0" }),
        json!({ "op": "addStyle", "object": "$t" }),
        json!({ "op": "redefineStyle", "object": "$sh8", "preset": 1 }),
        json!({ "op": "redefineStyle", "object": "$sh0", "preset": 1 }),
        json!({ "op": "deleteStyle", "object": "$img", "preset": 1 }),
        // Смена темы заменяет макеты, свой макет — заново.
        json!({ "op": "addLayout", "name": "L", "ref": "lay3" }),
        json!({ "op": "setShow", "autoplay": true, "loop": true, "restartAfterIdle": 30, "kind": "selfPlaying", "transitionDelay": 1234, "buildDelay": 567 }),
        json!({ "op": "setShow", "kind": "linksOnly" }),
        json!({ "op": "setShow", "kind": "normal" }),
        json!({ "op": "setShow", "soundtrack": "once", "volume": 0.7, "soundtrackFiles": [song] }),
        json!({ "op": "setShow", "soundtrack": "loop" }),
        json!({ "op": "setShow", "soundtrack": "off" }),
        json!({ "op": "setView", "navigatorWidth": 250, "navigatorHidden": true, "commentsHidden": true, "guidesHidden": true, "layoutGuidesShown": true, "zoom": 150, "notesShown": true, "notesHeight": 180, "objectListShown": true, "lightTable": true, "lightTableScale": 150, "skippedHidden": true }),
        json!({ "op": "setView", "outline": true, "outlineWidth": 300 }),
        json!({ "op": "setSlide", "slide": 1, "notes": "заметки", "skipped": true, "background": { "gradient": ["#ff0000", "#00ff00", "#0000ff"], "angle": 30 }, "slideNumber": true }),
        json!({ "op": "setSlide", "slide": 1, "background": { "gradient": ["#ffffff", "#000000"], "radial": true } }),
        json!({ "op": "setSlide", "slide": 1, "background": { "dynamic": "rainbow", "angle": 120, "scale": 2, "speed": 70, "colors": ["#ff0000", "#0000ff"] } }),
        json!({ "op": "setSlide", "slide": 1, "background": { "dynamic": "greenMountains" } }),
        json!({ "op": "setSlide", "slide": 1, "background": { "dynamic": "greenWaves", "amplitude": 5, "wavelength": 6, "background": "#102030" } }),
        json!({ "op": "setSlide", "slide": 1, "background": { "dynamic": "seaBlue", "complexity": 5, "frequency": 4 } }),
        json!({ "op": "setSlide", "slide": 1, "background": { "dynamic": "greenDrops", "complexity": 2, "pattern": 7 } }),
        json!({ "op": "setSlide", "slide": 1, "background": { "gradient": ["#ff0000", "#00ff00", "#0000ff"], "angle": 30 } }),
        json!({ "op": "setSlide", "slide": "$s", "background": { "image": img2, "fit": "contain" }, "transition": { "effect": "wipe", "direction": "left" } }),
        json!({ "op": "setSlide", "slide": "$s", "background": { "image": img2, "fit": "cover" } }),
        json!({ "op": "setSlide", "slide": "$s", "indent": 1 }),
        json!({ "op": "setSlide", "slide": 1, "collapsed": true }),
        json!({ "op": "setSlide", "slide": "$s", "background": { "image": img2, "fit": "original", "scale": 150 } }),
        json!({ "op": "setSlide", "slide": "$s", "background": { "image": img2, "fit": "tile", "scale": 50, "tint": "#ff000040" } }),
        json!({ "op": "setSlide", "slide": "$s", "background": { "image": img2, "fit": "cover" } }),
        json!({ "op": "setLayout", "layout": "$lay3", "name": "L2" }),
        json!({ "op": "addText", "slide": "layout:$lay3", "text": "на макете" }),
        json!({ "op": "setSlide", "slide": "layout:$lay3", "background": "#abcdef" }),
        json!({ "op": "addGuide", "slide": 1, "axis": "horizontal", "position": 270 }),
        json!({ "op": "addGuide", "slide": 1, "axis": "vertical", "position": 480 }),
        json!({ "op": "addGuide", "slide": "layout:$lay3", "axis": "vertical", "position": 960 }),
        json!({ "op": "update", "object": "$t", "text": [
            { "runs": [{ "text": "a", "style": all_char }, { "text": "b", "style": { "charStyle": "none" } }], "level": 2, "style": all_para },
            { "text": "c", "style": { "bullet": "numbered", "numberFormat": "(i)", "startAt": 4, "tieredNumbers": true, "restartNumbering": true } },
            { "text": "d", "style": { "bullet": "image:ring" } },
            { "text": "e", "style": { "bulletImage": img } }
        ], "style": { "valign": "bottom", "autofit": "grow", "columns": 2, "columnGap": 20, "autoWidth": true } }),
        json!({ "op": "setSlide", "slide": 1, "notes": [
            { "runs": [{ "text": "a", "style": all_char }, { "text": "b", "style": { "charStyle": "none" } }], "level": 2, "style": all_para },
            { "text": "c", "style": { "bullet": "numbered" } }
        ] }),
        // Все 15 видов номера «Цифры» Keynote — по очереди на весь объект.
        json!({ "op": "update", "object": "$t", "style": { "numberFormat": "1." } }),
        json!({ "op": "update", "object": "$t", "style": { "numberFormat": "(1)" } }),
        json!({ "op": "update", "object": "$t", "style": { "numberFormat": "1)" } }),
        json!({ "op": "update", "object": "$t", "style": { "numberFormat": "I." } }),
        json!({ "op": "update", "object": "$t", "style": { "numberFormat": "A." } }),
        json!({ "op": "update", "object": "$t", "style": { "numberFormat": "a)" } }),
        // «Стили списков»: ссылка по имени, новый, «Обновить», переименовать, удалить с заменой.
        json!({ "op": "update", "object": "$t", "style": { "listStyle": "С числами" } }),
        json!({ "op": "addListStyle", "name": "Свой", "object": "$t" }),
        json!({ "op": "updateListStyle", "object": "$t" }),
        json!({ "op": "renameListStyle", "name": "Свой", "to": "Свой 2" }),
        json!({ "op": "deleteListStyle", "name": "Свой 2", "replaceWith": "Пункт" }),
        // «Сочетание клавиш» стилей всех трёх видов.
        json!({ "op": "setStyleShortcut", "kind": "paragraph", "style": "Заголовок", "key": "F1" }),
        json!({ "op": "setStyleShortcut", "kind": "char", "style": "Жирный", "key": "F2" }),
        json!({ "op": "setStyleShortcut", "kind": "list", "style": "Пункт", "key": "F3" }),
        json!({ "op": "setStyleShortcut", "kind": "paragraph", "style": "Заголовок", "key": "F4" }),
        json!({ "op": "setStyleShortcut", "kind": "list", "style": "Пункт", "key": "none" }),
        json!({ "op": "setStyleShortcut", "kind": "paragraph", "style": "Основной текст", "key": "F3" }),
        // «Стили абзацев» и «Стили символов»: ссылка по имени, «+», «Обновить», переименовать, удалить с заменой.
        json!({ "op": "update", "object": "$t", "style": { "paragraphStyle": "Цитата" } }),
        json!({ "op": "addParagraphStyle", "name": "Мой", "object": "$t" }),
        json!({ "op": "updateParagraphStyle", "object": "$t" }),
        json!({ "op": "renameParagraphStyle", "name": "Мой", "to": "Мой 2" }),
        json!({ "op": "renameParagraphStyle", "name": "Заголовок", "to": "Шапка" }),
        json!({ "op": "deleteParagraphStyle", "name": "Мой 2", "replaceWith": "Цитата" }),
        json!({ "op": "addCharStyle", "name": "Знак", "object": "$t" }),
        json!({ "op": "updateCharStyle", "object": "$t" }),
        json!({ "op": "renameCharStyle", "name": "Знак", "to": "Знак 2" }),
        json!({ "op": "deleteCharStyle", "name": "Знак 2" }),
        json!({ "op": "update", "object": "$t", "fill": "#ff00ff", "stroke": { "color": "#00ffff", "width": 3, "dash": "dot" },
            "frame": [11, 12, 333, 444], "rotation": 15, "opacity": 0.5, "name": "имя", "locked": true, "lockAspect": true, "flipH": true, "flipV": true, "reflection": 0.4 }),
        json!({ "op": "update", "object": "$sh8", "stroke": { "dash": "longDash" }, "shape": { "type": "line", "startHead": "circle", "endHead": "openArrow" } }),
        json!({ "op": "update", "object": "$sh8", "stroke": { "dash": "roundDot" }, "shape": { "type": "line", "startHead": "diamond", "endHead": "barbedArrow" } }),
        json!({ "op": "update", "object": "$sh8", "stroke": { "dash": "chalk" } }),
        json!({ "op": "update", "object": "$sh8", "stroke": { "dash": "brush" } }),
        json!({ "op": "update", "object": "$sh8", "stroke": { "dash": "calligraphy" } }),
        json!({ "op": "update", "object": "$sh8", "stroke": { "dash": "dryBrush" } }),
        json!({ "op": "update", "object": "$sh8", "stroke": { "dash": "pen" } }),
        json!({ "op": "update", "object": "$sh8", "shape": { "type": "line", "startHead": "square", "endHead": "openSquare" } }),
        json!({ "op": "update", "object": "$sh8", "shape": { "type": "line", "startHead": "openCircle", "endHead": "invertedArrow" } }),
        json!({ "op": "update", "object": "$sh8", "shape": { "type": "line", "startHead": "bar", "endHead": "bar" } }),
        json!({ "op": "update", "object": "$sh8", "stroke": { "color": "#00ff00", "width": 5, "dash": "dash" }, "shape": { "type": "line", "arrowStart": true, "arrowEnd": true, "bend": 40 }, "connect": ["$sh2", "$sh3"] }),
        json!({ "op": "addShape", "slide": 1, "shape": { "type": "elbow", "startRight": true, "startBottom": true, "vertical": true, "middle": 0.3 }, "frame": [10, 10, 100, 100] }),
        // Свободная соединительная со «Сдвигом» (Keynote хранит его и без соединения, k25).
        json!({ "op": "addShape", "slide": 1, "shape": { "type": "line", "connector": true }, "frame": [10, 200, 100, 40], "connectOffset": [3, 4] }),
        // Контур из сброшенного скруглённого прямоугольника (у Keynote остаётся «Радиус угла 0 пт», k24).
        json!({ "op": "addShape", "slide": 1, "shape": "roundedRectangle", "frame": [300, 300, 100, 100], "ref": "rrReset" }),
        json!({ "op": "resetHandles", "objects": ["$rrReset"] }),
        // Соединительная угловая с точкой прохода: путь обхода (route) ставит ядро.
        json!({ "op": "update", "object": "$sh8", "shape": { "type": "elbow", "via": [900, 700] }, "connectOffset": [5, 8] }),
        json!({ "op": "update", "object": "$sh8", "shape": { "type": "line", "arrowStart": true, "arrowEnd": true, "bend": 40 } }),
        json!({ "op": "update", "object": "$sh1", "shape": { "type": "roundedRectangle", "cornerRadius": 33 }, "text": "в фигуре", "style": { "align": "right", "direction": "ltr" } }),
        json!({ "op": "update", "object": "$sh5", "shape": { "type": "polygon", "sides": 7 } }),
        json!({ "op": "update", "object": "$sh6", "shape": { "type": "star", "points": 7, "innerRatio": 0.3 } }),
        json!({ "op": "update", "object": "$path", "shape": { "type": "path", "d": "M0 0 L20 5", "startHead": "circle", "endHead": "arrow" } }),
        json!({ "op": "update", "object": "$path", "shape": { "type": "path", "d": "M0 0 L20 5 Z" } }),
        json!({ "op": "update", "object": "$sh2", "preset": 3 }),
        json!({ "op": "update", "object": "$img", "description": "описание", "stroke": "#ff0000" }),
        json!({ "op": "replaceImage", "object": "$img", "path": img2 }),
        // Видео и аудио на слайде (вкладки «Фильм» и «Аудио»).
        json!({ "op": "update", "object": "$vid", "video": vid2, "poster": img, "posterTimeMs": 1200, "volume": 0.4, "startOnClick": false, "playAcrossSlides": true, "repeat": "loop", "trimStartMs": 500, "trimEndMs": 4500, "stroke": "#0000ff", "description": "ролик" }),
        json!({ "op": "update", "object": "$vid", "repeat": "loopBackAndForth", "poster": img2 }),
        json!({ "op": "update", "object": "$aud", "audio": aud2, "volume": 0.3, "startOnClick": false, "playAcrossSlides": true, "repeat": "loop", "trimStartMs": 200, "trimEndMs": 3200, "description": "звук" }),
        json!({ "op": "update", "object": "$aud", "repeat": "loopBackAndForth" }),
        json!({ "op": "addSlide", "layout": "photo-3up", "images": [img, img2] }),
        json!({ "op": "update", "object": "$sh3", "fill": { "image": img, "fit": "stretch" } }),
        json!({ "op": "update", "object": "$tab", "cells": [{ "row": 0, "col": 1, "text": "x", "fill": "#ffff00" }], "stroke": { "color": "#333333", "width": 4 } }),
        json!({ "op": "addTable", "slide": "$s", "rows": [["h1", "h2"], ["1", "2"]], "header": 1, "columns": [100, 300], "frame": [0, 500, 400, 120] }),
        json!({ "op": "addWebVideo", "slide": "$s", "url": "https://youtu.be/dQw4w9WgXcQ?t=45", "webTitle": "Ролик", "webAuthor": "Автор", "loadOnClick": false, "poster": img, "stroke": { "color": "#ffffff", "width": 6 }, "description": "Веб-видео YouTube", "frame": [0, 0, 320, 180] }),
        json!({ "op": "addWebVideo", "slide": "$s", "url": "https://vimeo.com/76979871/abcdef1234", "frame": [340, 0, 320, 180] }),
        json!({ "op": "addLiveVideo", "slide": "$s", "sourceName": "Камера докладчика", "deviceId": "cam-facetime", "mask": "circle", "scale": 1.5, "background": "#224466", "stroke": { "color": "#ffffff", "width": 4 }, "description": "Камера спикера", "frame": [680, 0, 220, 220], "ref": "lv" }),
        json!({ "op": "update", "object": "$lv", "mask": "4:3", "cornerRadius": 18, "scale": 2.0, "background": "none" }),
        json!({ "op": "addLiveVideo", "slide": "$s", "mask": "16:9", "frame": [0, 200, 160, 90] }),
        json!({ "op": "addLiveVideo", "slide": "$s", "mask": "2:3", "frame": [170, 200, 100, 150] }),
        json!({ "op": "addLiveVideo", "slide": "$s", "mask": "square", "frame": [280, 200, 120, 120] }),
        json!({ "op": "addLiveVideo", "slide": "$s", "mask": "custom", "frame": [410, 200, 150, 100] }),
        json!({ "op": "addGallery", "slide": "$s", "images": [img, { "path": img2, "description": "второй", "caption": "Закат" }], "captionPerImage": true, "frame": [0, 400, 400], "ref": "gal" }),
        json!({ "op": "update", "object": "$gal", "addImages": [img], "current": 1, "imageCaption": { "image": 2, "text": "Утро" }, "imageDescription": { "image": 1, "text": "лес" } }),
        json!({ "op": "update", "object": "$gal", "removeImage": 3, "moveImage": [1, 2] }),
        json!({ "op": "update", "object": "$gal", "captionPerImage": false }),
        json!({ "op": "update", "object": "$gal", "transition": "none" }),
        json!({ "op": "update", "object": "$gal", "transition": { "type": "dissolve", "durationMs": 700 } }),
        json!({ "op": "update", "object": "$gal", "transition": { "type": "moveIn", "durationMs": 600, "direction": "right" } }),
        json!({ "op": "update", "object": "$gal", "transition": { "type": "fadeAndMove", "durationMs": 800, "direction": "left", "travelDistance": 65 } }),
        json!({ "op": "update", "object": "$gal", "transition": "appear" }),
        json!({ "op": "setBuilds", "slide": "$s", "builds": builds }),
        json!({ "op": "addComment", "slide": "$s", "text": "к объекту", "object": "$sh3", "author": "Анна" }),
        json!({ "op": "addComment", "slide": "$s", "text": "в точке", "at": [10, 20] }),
        json!({ "op": "setAuthorColor", "color": "green", "author": "автор green" }),
        json!({ "op": "setAuthorColor", "color": "blue", "author": "автор blue" }),
        json!({ "op": "setAuthorColor", "color": "pink", "author": "автор pink" }),
        json!({ "op": "setAuthorColor", "color": "purple", "author": "автор purple" }),
        json!({ "op": "setAuthorColor", "color": "turquoise", "author": "автор turquoise" }),
        json!({ "op": "setAuthorColor", "color": "orange", "author": "автор orange" }),
        json!({ "op": "setAuthorColor", "color": "red", "author": "автор red" }),
        json!({ "op": "setAuthorColor", "color": "brown", "author": "автор brown" }),
        json!({ "op": "setAuthorColor", "color": "blueGray", "author": "автор blueGray" }),
        json!({ "op": "addText", "slide": "$s", "text": "подпись", "role": "caption" }),
        json!({ "op": "addText", "slide": "$s", "text": "метка", "role": "label" }),
        json!({ "op": "addText", "slide": "$s", "text": "блок", "role": "textBox" }),
        json!({ "op": "arrange", "object": "$t", "to": "back" }),
        json!({ "op": "setSize", "width": 1024, "height": 768 }),
        json!({ "op": "update", "object": "$t", "style": { "caps": "all", "autofit": "shrink", "lineRule": "exactly", "lineSpacing": 30, "bullet": "–" } }),
        json!({ "op": "update", "object": "$t", "style": { "caps": "title", "lineRule": "multiple", "bold": false, "italic": false, "underline": false, "strike": false } }),
        json!({ "op": "update", "object": "$t", "style": { "caps": "none", "charStyle": "Жирный" } }),
        // Шестерёнка «Дополнительные параметры текста».
        json!({ "op": "update", "object": "$t", "style": { "caps": "start", "script": "super", "ligatures": "none", "outline": { "color": "#aa0000", "width": 2, "dash": "dash" }, "textShadow": { "color": "#0000aa", "blur": 3, "distance": 6, "angle": 30 }, "highlight": "#ffee00" } }),
        json!({ "op": "update", "object": "$t", "style": { "script": "sub", "ligatures": "all", "outline": false, "textShadow": false } }),
        json!({ "op": "update", "object": "$t", "style": { "script": "none", "ligatures": "default", "highlight": "none" } }),
        json!({ "op": "setSlide", "slide": "layout:$lay3", "title": true, "body": true, "slideNumber": true }),
        json!({ "op": "update", "object": "$sh0", "shadow": { "color": "#112233", "x": 3, "y": 4, "blur": 5 } }),
        json!({ "op": "update", "object": "$sh4", "shadow": true }),
        json!({ "op": "update", "object": "$sh4", "shadow": { "kind": "contact", "perspective": 20 } }),
        json!({ "op": "update", "object": "$sh0", "shadow": { "kind": "curved", "curve": 0.3 } }),
        json!({ "op": "update", "object": "$sh0", "title": "заголовок", "caption": "подпись" }),
        json!({ "op": "setLink", "objects": ["$sh5"], "to": "next" }),
        json!({ "op": "setLink", "objects": ["$sh5"], "to": "previous" }),
        json!({ "op": "setLink", "objects": ["$sh5"], "to": "first" }),
        json!({ "op": "setLink", "objects": ["$sh5"], "to": "last" }),
        json!({ "op": "setLink", "objects": ["$sh5"], "to": "lastViewed" }),
        json!({ "op": "setLink", "objects": ["$sh5"], "to": "endShow" }),
        json!({ "op": "setLink", "objects": ["$sh5"], "to": { "slide": 1 } }),
        json!({ "op": "setLink", "objects": ["$sh5"], "to": { "url": "example.com" } }),
        json!({ "op": "setLink", "objects": ["$sh5"], "to": { "email": "a@b.ru", "subject": "Тема" } }),
        json!({ "op": "setLink", "objects": ["$sh5"], "to": { "phone": "8-123" } }),
        json!({ "op": "update", "object": "$img", "title": { "text": "внизу", "position": "bottom" } }),
        json!({ "op": "update", "object": "$img", "crop": { "left": 0.1, "top": 0.2, "right": 0.05, "bottom": 0.1 } }),
        json!({ "op": "update", "object": "$img", "image": img2 }),
        json!({ "op": "update", "object": "$img", "adjustments": { "exposure": 0.1, "contrast": 0.2, "saturation": -0.3, "highlights": 0.4, "shadows": 0.5, "sharpness": 0.6, "denoise": 0.7, "temperature": 0.8, "tint": -0.9, "blackLevel": 0.1, "whiteLevel": 0.9 } }),
        json!({ "op": "update", "object": "$img", "instantAlpha": [{ "x": 0.5, "y": 0.5, "tolerance": 0.2, "everywhere": true }] }),
        json!({ "op": "update", "object": "$img", "instantAlpha": [{ "x": 0.1, "y": 0.9, "tolerance": 0.3, "everywhere": false }] }),
        json!({ "op": "update", "object": "$img", "maskShape": "ellipse" }),
        // «Удалить фон» (Vision): нужен снимок с предметом, однотонная картинка не подходит.
        json!({ "op": "update", "object": "$img", "image": concat!(env!("CARGO_MANIFEST_DIR"), "/../themes/photos/avocado.jpg") }),
        json!({ "op": "update", "object": "$img", "removeBackground": true }),
        json!({ "op": "update", "object": "$sh7", "fill": { "gradient": [{ "color": "#000000", "offset": 0.2, "midpoint": 0.3 }, { "color": "#ffffff", "offset": 0.7 }], "angle": 10 } }),
        json!({ "op": "update", "object": "$t", "style": { "insets": [1, 2, 3, 4] } }),
        json!({ "op": "update", "object": "$chart", "categories": ["x", "y"], "series": [{ "name": "n", "values": [1, null] }], "colors": ["#ff0000"], "legend": true, "look": { "border": true, "font": "Georgia", "bold": true, "italic": true, "fontWeight": 500, "fontScale": 1.2, "cornerRadius": 0.5, "outerCornersOnly": true, "barGap": 0.2, "setGap": 0.5, "background": "#ffffee", "stroke": { "color": "#000000", "width": 2 } } , "axes": { "value": { "title": "Y", "labels": false, "gridlines": false, "axisLine": true, "min": 0, "max": 10, "steps": 5, "decimals": 1, "thousands": true, "prefix": "$", "suffix": "%", "showMin": false, "minorSteps": 2, "minorGridlines": true, "scale": "logarithmic" }, "category": { "title": "X", "labels": false, "gridlines": true, "axisLine": false, "seriesNames": true } }, "valueLabels": "outside" }),
        json!({ "op": "update", "object": "$chart", "axes": { "value": { "scale": "linear" } } }),
        json!({ "op": "update", "object": "$chart", "axes": { "value": { "format": "number", "negativeParens": true, "labelAngle": "leftVertical", "ticks": "inside", "grid": { "style": "dash", "color": "#ff0000", "width": 2, "shadow": true }, "minorGrid": { "style": "roundDash" } }, "category": { "labelAngle": "leftDiagonal", "ticks": "center", "labelMode": "all", "grid": { "style": "solid" } } } }),
        json!({ "op": "update", "object": "$chart", "axes": { "value": { "format": "currency", "labelAngle": "rightDiagonal", "ticks": "outside" }, "category": { "labelAngle": "rightVertical", "labelMode": "last" } } }),
        json!({ "op": "update", "object": "$chart", "axes": { "value": { "format": "percent", "labelAngle": "horizontal", "ticks": "none" }, "category": { "labelMode": "auto" } } }),
        json!({ "op": "update", "object": "$chart", "axes": { "value": { "format": "fraction" } } }),
        json!({ "op": "update", "object": "$chart", "axes": { "value": { "format": "scientific" } } }),
        json!({ "op": "update", "object": "$chart", "axes": { "value": { "referenceLines": [{ "kind": "average", "stroke": { "color": "#000000", "width": 1.75 }, "shadow": true }, { "kind": "median", "showValue": true }, { "kind": "minimum", "showName": false }, { "kind": "maximum" }, { "kind": "custom", "value": 5, "name": "План" }] } } }),
        json!({ "op": "update", "object": "$chart", "valueLabels": "inside" }),
        json!({ "op": "update", "object": "$chart", "valueLabelFormat": "currency", "trendLines": "linear", "errorBars": "both" }),
        json!({ "op": "update", "object": "$chart", "valueLabelFormat": ["percent"], "trendLines": ["logarithmic"], "errorBars": ["positive"] }),
        json!({ "op": "update", "object": "$chart", "valueLabelFormat": "fraction", "trendLines": "polynomial", "errorBars": "negative" }),
        json!({ "op": "update", "object": "$chart", "valueLabelFormat": "scientific", "trendLines": "power" }),
        json!({ "op": "update", "object": "$chart", "trendLines": "exponential" }),
        json!({ "op": "update", "object": "$chart", "errorOptions": { "use": "percent", "amount": 5, "autofit": false } }),
        json!({ "op": "update", "object": "$chart", "errorOptions": { "use": "standardDeviation" } }),
        json!({ "op": "update", "object": "$chart", "errorOptions": { "use": "standardError" } }),
        json!({ "op": "update", "object": "$chart", "errorOptions": { "use": "fixed" } }),
        json!({ "op": "update", "object": "$chart", "trendOptions": { "name": "Т", "order": 3, "period": 3, "equation": true, "rSquared": true, "color": "#000000", "width": 1.5 } }),
        json!({ "op": "update", "object": "$chart", "valueLabelFormat": "number", "trendLines": "movingAverage", "errorBars": "none" }),
        json!({ "op": "update", "object": "$chart", "valueLabels": ["center"] }),
        json!({ "op": "update", "object": "$chart", "valueLabels": "bottom", "valueLabelNumber": { "decimals": 2, "thousands": false, "negativeParens": true, "prefix": "$", "suffix": "%", "autofit": false } }),
        json!({ "op": "update", "object": "$chart", "seriesIn": "columns" }),
        json!({ "op": "update", "object": "$chart", "kind": "bar" }),
        json!({ "op": "update", "object": "$chart", "kind": "line" }),
        json!({ "op": "update", "object": "$chart", "kind": "area" }),
        json!({ "op": "update", "object": "$chart", "kind": "pie" }),
        json!({ "op": "update", "object": "$chart", "segments": { "names": true, "values": false, "format": "number", "number": { "decimals": 1, "suffix": " шт" }, "labelDistance": 40, "explode": 10, "rotation": 45, "leader": { "show": true, "kind": "angled", "color": "#ff0000", "width": 1, "dash": "dash", "start": "circle", "end": "arrow" }, "labelFontScale": 0.36 } }),
        json!({ "op": "update", "object": "$chart", "segments": { "names": false, "values": true, "format": "percent", "leader": { "show": false, "kind": "straight", "dash": "solid", "start": "none", "end": "none" } } }),
        json!({ "op": "update", "object": "$chart", "kind": "donut" }),
        json!({ "op": "update", "object": "$chart", "kind": "stackedColumn" }),
        json!({ "op": "update", "object": "$chart", "kind": "stackedBar" }),
        json!({ "op": "update", "object": "$chart", "kind": "stackedArea" }),
        json!({ "op": "update", "object": "$chart", "kind": "scatter", "series": [{ "name": "a", "values": [1, 2], "x": [3, 4] }] }),
        json!({ "op": "update", "object": "$chart", "symbol": "triangle", "symbolSize": 20, "connect": "straight", "lineWidth": 1.5, "xErrorBars": "both", "xErrorOptions": { "use": "percent", "amount": 5 } }),
        json!({ "op": "update", "object": "$chart", "symbol": ["triangleDown"], "connect": "curved", "xErrorBars": "positive", "xErrorOptions": { "use": "standardDeviation" } }),
        json!({ "op": "update", "object": "$chart", "symbol": "square", "xErrorBars": "negative", "xErrorOptions": { "use": "standardError" } }),
        json!({ "op": "update", "object": "$chart", "symbol": "diamond", "xErrorOptions": { "use": "fixed" } }),
        json!({ "op": "update", "object": "$chart", "symbol": "cross" }),
        json!({ "op": "update", "object": "$chart", "symbol": "plus", "connect": "none" }),
        json!({ "op": "update", "object": "$chart", "symbol": "none", "symbolSize": null, "xErrorBars": "none" }),
        json!({ "op": "update", "object": "$chart", "symbol": "circle" }),
        json!({ "op": "update", "object": "$chart", "kind": "bubble", "series": [{ "name": "a", "values": [1, 2], "x": [3, 4], "sizes": [5, 6] }] }),
        json!({ "op": "update", "object": "$chart", "nameLabels": true, "look": { "bubbleSize": "diameter", "negativeBubbles": true } }),
        json!({ "op": "update", "object": "$chart", "nameLabels": [false], "look": { "bubbleSize": "area", "negativeBubbles": false } }),
        json!({ "op": "update", "object": "$chart", "kind": "mixed", "seriesKind": "column" }),
        json!({ "op": "update", "object": "$chart", "seriesKind": "line" }),
        json!({ "op": "update", "object": "$chart", "seriesKind": "area" }),
        json!({ "op": "update", "object": "$chart", "kind": "twoAxis", "seriesAxis": "secondary" }),
        json!({ "op": "update", "object": "$chart", "seriesAxis": "primary" }),
        json!({ "op": "update", "object": "$tab", "insertRow": 1, "insertColumn": 2 }),
        json!({ "op": "update", "object": "$tab", "deleteRow": 0, "deleteColumn": 0 }),
        json!({ "op": "update", "object": "$tab", "columns": [120, 140], "rowHeights": [50, 60], "header": 1 }),
        json!({ "op": "update", "object": "$tab", "cells": [{ "row": 0, "col": 0, "colSpan": 2, "rowSpan": 2, "style": { "bold": true, "valign": "bottom", "align": "auto" } }] }),
        // Вкладки «Таблица» и «Ячейка».
        json!({ "op": "addTable", "slide": "$s", "rows": [["a", "b", "c", "d"], ["1", "2", "3", "4"], ["5", "6", "7", "8"], ["9", "10", "11", "12"]], "ref": "tab2" }),
        json!({ "op": "update", "object": "$tab2", "preset": 4 }),
        json!({ "op": "update", "object": "$tab2", "headerColumns": 1, "footer": 1, "titleInOutline": true, "alternatingRows": "#eeeeee", "outline": { "color": "#123456", "width": 3, "dash": "dash" } }),
        json!({ "op": "update", "object": "$tab2", "gridlines": { "horizontal": false, "vertical": false, "headerRows": false, "headerColumns": false, "footer": false } }),
        json!({ "op": "update", "object": "$tab2", "look": { "bodyFill": "#fafafa", "headerFill": "#101010", "headerColumnFill": "#202020", "footerFill": "#303030", "headerText": "#ffffff", "bodyText": "#111111", "separator": { "color": "#ff0000", "width": 5 } } }),
        json!({ "op": "update", "object": "$tab2", "cells": [
            { "row": 0, "col": 0, "format": { "type": "number", "decimals": 2, "thousands": true }, "borders": { "top": "#ff0000", "right": { "color": "#00ff00", "width": 3 }, "bottom": "none", "left": { "color": "#0000ff", "width": 1, "dash": "dot" } } },
            { "row": 0, "col": 1, "format": { "type": "currency", "symbol": "$", "decimals": 0, "thousands": false } },
            { "row": 0, "col": 2, "format": { "type": "percent", "decimals": 1 } },
            { "row": 0, "col": 3, "format": { "type": "fraction", "denominator": 4 } },
            { "row": 1, "col": 0, "format": { "type": "scientific", "decimals": 3 } },
            { "row": 1, "col": 1, "format": "text", "wrap": false },
            { "row": 1, "col": 2, "format": "checkbox" },
            { "row": 1, "col": 3, "format": "stars" },
            { "row": 2, "col": 0, "highlights": [
                { "if": "=", "value": 1, "fill": "#ff0000", "textColor": "#ffffff", "bold": true, "italic": true },
                { "if": "!=", "value": 2 }, { "if": ">", "value": 3 }, { "if": ">=", "value": 4 }, { "if": "<", "value": 5 }, { "if": "<=", "value": 6 },
                { "if": "between", "from": 1, "to": 9 }, { "if": "notBetween", "from": 2, "to": 8 },
                { "if": "textIs", "text": "a" }, { "if": "textIsNot", "text": "b" }, { "if": "startsWith", "text": "c" }, { "if": "endsWith", "text": "d" },
                { "if": "contains", "text": "e" }, { "if": "notContains", "text": "f" }, { "if": "blank" }, { "if": "notBlank" }
            ] }
        ] }),
        // Ползунок, степпер, меню, дата и время, длительность.
        json!({ "op": "update", "object": "$tab2", "cells": [
            { "row": 3, "col": 0, "format": { "type": "slider", "min": 0, "max": 50, "step": 5, "decimals": 1 } },
            { "row": 3, "col": 1, "format": { "type": "stepper", "min": 1, "max": 9, "step": 2, "decimals": 0 } },
            { "row": 3, "col": 2, "format": { "type": "popupMenu", "items": ["Да", "Нет"], "startBlank": true } },
            { "row": 3, "col": 3, "format": { "type": "dateTime", "date": "none", "time": "medium" } },
            { "row": 2, "col": 1, "format": { "type": "dateTime", "date": "short", "time": "short" } },
            { "row": 2, "col": 2, "format": { "type": "dateTime", "date": "numeric", "time": "none" } },
            { "row": 2, "col": 3, "format": { "type": "dateTime", "date": "medium" } },
            { "row": 0, "col": 0, "format": { "type": "dateTime", "date": "long" } },
            { "row": 0, "col": 1, "format": { "type": "dateTime", "date": "full" } },
            { "row": 0, "col": 2, "format": { "type": "duration", "style": "compact", "largest": "weeks", "smallest": "seconds" } },
            { "row": 0, "col": 3, "format": { "type": "duration", "style": "short", "largest": "days", "smallest": "hours" } },
            { "row": 1, "col": 0, "format": { "type": "duration", "style": "full", "largest": "minutes", "smallest": "minutes" } }
        ] }),
        // Пользовательский формат: все плашки и разряды.
        json!({ "op": "update", "object": "$tab2", "cells": [
            { "row": 1, "col": 1, "format": { "type": "custom", "name": "Тысячи", "tokens": [{ "type": "literal", "text": "≈" }, { "type": "integer", "thousands": false, "digits": 3 }, { "type": "decimals", "places": 1, "zeros": true }, "space", { "type": "scale", "unit": "thousands" }, { "type": "currency", "symbol": "$" }] } },
            { "row": 1, "col": 2, "format": { "type": "custom", "tokens": ["integer", { "type": "scale", "unit": "millions" }] } },
            { "row": 1, "col": 3, "format": { "type": "custom", "tokens": ["integer", { "type": "scale", "unit": "billions" }] } },
            { "row": 3, "col": 0, "format": { "type": "custom", "tokens": ["integer", { "type": "scale", "unit": "trillions" }] } },
            { "row": 3, "col": 1, "format": { "type": "custom", "kind": "text", "tokens": ["cellText"] } }
        ] }),
        json!({ "op": "update", "object": "$tab2", "cells": [
            { "row": 0, "col": 0, "format": { "type": "number", "decimals": 1, "thousands": false } },
            { "row": 0, "col": 1, "format": { "type": "currency", "symbol": "€", "decimals": 2, "thousands": true } },
            { "row": 0, "col": 2, "format": { "type": "percent", "decimals": 0 } },
            { "row": 0, "col": 3, "format": { "type": "fraction", "denominator": 99 } },
            { "row": 1, "col": 0, "format": { "type": "scientific", "decimals": 1 } },
            { "row": 1, "col": 1, "wrap": true },
            { "row": 2, "col": 0, "highlights": [
                { "if": "=", "value": 7, "fill": "#00ff00", "textColor": "#000000", "bold": false, "italic": false },
                { "if": "!=", "value": 8 }, { "if": ">", "value": 9 }, { "if": ">=", "value": 10 }, { "if": "<", "value": 11 }, { "if": "<=", "value": 12 },
                { "if": "between", "from": 3, "to": 4 }, { "if": "notBetween", "from": 5, "to": 6 },
                { "if": "textIs", "text": "g" }, { "if": "textIsNot", "text": "h" }, { "if": "startsWith", "text": "i" }, { "if": "endsWith", "text": "j" },
                { "if": "contains", "text": "k" }, { "if": "notContains", "text": "l" }, { "if": "notBlank" }, { "if": "blank" }
            ] }
        ] }),
    ];
    for (i, t) in [
        json!("dissolve"),
        json!({ "effect": "push", "direction": "left", "duration": 900 }),
        json!({ "effect": "moveIn", "direction": "right" }),
        json!({ "effect": "reveal", "direction": "up", "delay": 2000 }),
        json!({ "effect": "wipe", "direction": "down" }),
        json!({ "effect": "fadeThroughColor", "color": "#ff0000" }),
        json!("zoom"),
        json!({ "effect": "zoom", "motion": "down", "bounce": true }),
        json!({ "effect": "zoom", "motion": "in" }),
        json!({ "effect": "zoom", "motion": "out" }),
        json!({ "effect": "cube", "direction": "up" }),
        json!({ "effect": "flip", "direction": "left" }),
        json!("iris"),
        json!("swing"),
        json!({ "effect": "revolve", "direction": "right" }),
        json!({ "effect": "revolve", "direction": "topLeft" }),
        json!({ "effect": "revolve", "direction": "bottomLeft" }),
        json!({ "effect": "revolve", "direction": "bottomRight" }),
        json!("fall"),
        json!("drop"),
        json!("twirl"),
        json!("switch"),
        json!("swap"),
        json!({ "effect": "clothesline", "direction": "right" }),
        json!("droplet"),
        json!({ "effect": "confetti", "gravity": true }),
        json!({ "effect": "grid", "direction": "down" }),
        json!({ "effect": "blinds", "direction": "up" }),
        json!({ "effect": "twist", "direction": "left", "tilt": 7.5 }),
        json!("doors"),
        json!({ "effect": "pageFlip", "direction": "right" }),
        json!({ "effect": "revolvingDoor", "direction": "right" }),
        json!({ "effect": "flop", "direction": "up" }),
        json!({ "effect": "reflection", "direction": "right" }),
        json!({ "effect": "swoosh", "direction": "center" }),
        json!("swoosh"),
        json!({ "effect": "swoosh", "direction": "right" }),
        json!("mosaic"),
        json!({ "effect": "mosaic", "direction": "down" }),
        json!("colorPlanes"),
        json!({ "effect": "colorPlanes", "direction": "up" }),
        json!({ "effect": "fadeAndMove", "direction": "down" }),
        json!("magicMove"),
        json!({ "effect": "magicMove", "matching": "word" }),
    ]
    .into_iter()
    .enumerate()
    {
        ops.push(json!({ "op": "addSlide", "layout": "title-only", "title": format!("T{i}"), "transition": t }));
    }
    ops.push(json!({ "op": "addSlide", "layout": "$lay3", "notes": "на своём макете" }));
    Value::Array(ops)
}

fn presentation_json(c: &Console) -> Value {
    let doc = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&doc, |s| serde_json::to_value(s.presentation()).unwrap()).unwrap()
}

/// Грани модели, которые агент не задаёт, — с причиной.
const MODEL_EXCEPTIONS: &[(&str, &str)] = &[
    ("CommentColor=yellow", "жёлтый — исходный авторский цвет: setAuthorColor yellow снимает запись, в файле не хранится"),
    ("TextUnit=object", "«пообъектно» — это отсутствие textAnimation (text: \"object\" её снимает), в файле не хранится"),
    ("Presentation.recording", "запись показа делает человек, выступая с голосом; агент её только смотрит (read) и очищает (clearRecording)"),
    ("Theme.themeLineStyles", "стили линий самой темы ставит тема (setTheme); агент меняет стили документа addLineStyle/deleteLineStyle и видит их через read"),
    ("Theme.newShapeShadow", "тень новой фигуры ставит тема (setTheme), как у Keynote 14.5; агент задаёт тень фигуры через shadow в update и видит её через read"),
    ("Theme.custom", "метка импорта: тему из чужого PPTX ставит импорт, смена темы (setTheme) её снимает; агент видит имя темы через read"),
    ("ShowRecording.audio", "то же: голос записывает человек"),
    ("ShowRecording.durationMs", "то же: длина — по записи человека"),
    ("ShowRecording.events", "то же: ход показа — по записи человека"),
    ("RecordingEvent.atMs", "то же: ход показа — по записи человека"),
    ("RecordingEvent.slide", "то же: ход показа — по записи человека"),
    ("RecordingEvent.step", "то же: ход показа — по записи человека"),
    ("ChartDataOrientation=rows", "«серии в строках» — это отсутствие dataOrientation (seriesIn: \"rows\" его снимает), в файле не хранится"),
    ("GalleryTransition#appear", "«Появление» — значение по умолчанию (transition: \"appear\" снимает поле), в файле не хранится"),
    ("TableStyle.gridlines", "готовые стили таблиц (preset) — часть темы, окно их не правит"),
    ("ThemePalette.chartColors", "цвета диаграмм — часть темы (setTheme), окно их не правит"),
];

/// Грань-вариант (`Тип=значение` или `Тип#тег` без поля), а не поле.
fn is_variant(facet: &str) -> bool {
    facet.contains('=') || (facet.contains('#') && !facet.rsplit('#').next().unwrap().contains('.'))
}

#[test]
fn agent_can_set_every_part_of_the_model() {
    let schema = schema();
    let dir = tempfile::tempdir().unwrap();
    let img = png(dir.path(), "a.png", 40, 20, [200, 30, 30]);
    let img2 = png(dir.path(), "b.png", 20, 40, [30, 30, 200]);

    let c = console();
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    let mut refs = Refs::default();
    run(&c, &mut refs, base_ops(&img));
    let root = Ty::Ref("Presentation".into());
    let snapshot = |c: &Console| {
        let mut w = Walker { schema: &schema, seen: BTreeMap::new() };
        w.walk(&presentation_json(c), &root, "Presentation", "");
        w.seen
    };
    // По одной операции и снимок после каждой: грань покрыта, если операция
    // изменила её значение хоть у одного объекта (вариант — если он появился).
    let mut prev = snapshot(&c);
    // Варианты, созданные ещё при создании объектов, — тоже работа агента.
    let mut changed: BTreeSet<String> = prev.keys().filter(|f| is_variant(f)).cloned().collect();
    let Value::Array(ops) = modify_ops(&img, &img2) else { unreachable!() };
    for op in ops {
        run(&c, &mut refs, json!([op]));
        let now = snapshot(&c);
        for (facet, entries) in &now {
            let before = prev.get(facet);
            if entries.iter().any(|e| before.is_none_or(|b| !b.contains(e))) {
                changed.insert(facet.clone());
            }
        }
        prev = now;
    }

    let mut all = BTreeSet::new();
    Walker { schema: &schema, seen: BTreeMap::new() }.facets(&root, "Presentation", &mut BTreeSet::new(), &mut all);
    let covered = |facet: &str| changed.contains(facet);
    let exceptions: BTreeMap<&str, &str> = MODEL_EXCEPTIONS.iter().copied().collect();
    let missing: Vec<&String> = all.iter().filter(|f| !covered(f) && !exceptions.contains_key(f.as_str())).collect();
    let stale: Vec<&&str> = exceptions.keys().filter(|f| !all.contains(**f) || covered(f)).collect();
    assert!(
        missing.is_empty() && stale.is_empty(),
        "агент не может задать {} частей модели (добавьте операцию в edit или исключение с причиной):\n  {}\nлишние исключения: {stale:?}",
        missing.len(),
        missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n  ")
    );
}

// ============================================================ команды ядра

/// Команды ядра, которые `edit` не порождает: чем агент делает то же самое.
const COMMAND_EQUIVALENTS: &[(&str, &str)] = &[
    ("insertSlide", "addSlide собирает готовый слайд из макета (addSlide ядра)"),
    ("setObjectFrames", "update frame меняет рамку через updateObjects"),
    ("batch", "edit сам заворачивает все операции в один batch"),
];

fn command_tags(cmds: &[mk_core::Command], out: &mut BTreeSet<String>) {
    for c in cmds {
        let v = serde_json::to_value(c).unwrap();
        out.insert(v["type"].as_str().unwrap().to_string());
        match c {
            mk_core::Command::Batch { commands, .. } | mk_core::Command::EditLayout { commands, .. } => command_tags(commands, out),
            _ => {}
        }
    }
}

#[test]
fn every_core_command_is_reachable_from_edit() {
    let schema = schema();
    let Ty::Union(alts) = &schema["Command"] else { panic!("Command — не объединение") };
    let w = Walker { schema: &schema, seen: BTreeMap::new() };
    let all: BTreeSet<String> = alts.iter().filter_map(|a| tag_of(a, &w)).collect();
    assert!(all.len() > 20, "{all:?}");

    let dir = tempfile::tempdir().unwrap();
    let img = png(dir.path(), "a.png", 40, 20, [200, 30, 30]);
    let img2 = png(dir.path(), "b.png", 20, 40, [30, 30, 200]);
    let c = console();
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    // Запись показа делает человек; агенту остаётся её очистить.
    let doc = c.workspace().documents().last().unwrap().id.clone();
    let first = c.workspace().read(&doc, |s| s.presentation().slides[0].id.clone()).unwrap();
    let rec = mk_model::ShowRecording { audio: None, duration_ms: 1000, events: vec![mk_model::RecordingEvent { at_ms: 0, slide: first, step: 0 }] };
    c.workspace().execute(&doc, mk_core::Command::SetRecording { recording: Some(rec) }, &mk_core::ExecOptions::new(mk_core::Origin::User)).unwrap();
    let mut produced = BTreeSet::new();
    let mut refs = Refs::default();
    for ops in [base_ops(&img), modify_ops(&img, &img2), extra_command_ops()] {
        let call = ToolCall::new("edit", json!({ "ops": refs.resolve(&ops) }));
        command_tags(&c.plan_edit(&call).unwrap_or_else(|e| panic!("{e}")), &mut produced);
        run(&c, &mut refs, ops);
    }
    let eq: BTreeMap<&str, &str> = COMMAND_EQUIVALENTS.iter().copied().collect();
    let missing: Vec<&String> = all.iter().filter(|t| !produced.contains(*t) && !eq.contains_key(t.as_str())).collect();
    assert!(missing.is_empty(), "команды ядра без операции edit: {missing:?}");
}

/// Команды, которые не меняют новых полей модели, но которые человек делает в окне.
fn extra_command_ops() -> Value {
    json!([
        { "op": "duplicateSlide", "slide": 2 },
        { "op": "moveSlide", "slide": 3, "to": 1 },
        { "op": "addShape", "slide": 2, "shape": "rectangle", "frame": [0, 0, 10, 10], "ref": "a" },
        { "op": "addShape", "slide": 2, "shape": "rectangle", "frame": [50, 50, 10, 10], "ref": "b" },
        { "op": "addShape", "slide": 2, "shape": "rectangle", "frame": [90, 90, 10, 10], "ref": "c" },
        { "op": "align", "objects": ["$a", "$b"], "edge": "left" },
        { "op": "pasteStyle", "from": "$a", "objects": ["$b"] },
        { "op": "setBuilds", "slide": 2, "builds": [{ "object": "$a", "effect": "appear" }] },
        { "op": "pasteAnimation", "from": "$a", "objects": ["$b", "$c"] },
        { "op": "distribute", "objects": ["$a", "$b", "$c"], "axis": "horizontal" },
        { "op": "group", "objects": ["$a", "$b"], "ref": "g2" },
        { "op": "ungroup", "objects": ["$g2"] },
        { "op": "deleteObjects", "objects": ["$c"] },
        { "op": "addLayout", "name": "X", "from": "blank", "ref": "x" },
        { "op": "setLayout", "layout": "$x", "to": 1 },
        { "op": "setSlide", "slide": 2, "layout": "title-only" },
        { "op": "setSlide", "slide": 2, "reapplyLayout": true },
        { "op": "deleteLayout", "layout": "$x", "replacement": "blank" },
        { "op": "deleteSlides", "slides": [1] },
        { "op": "replaceFont", "from": { "font": "Inter" }, "to": { "font": "Georgia", "weight": 700 } },
        { "op": "replaceColor", "from": "#FF0000", "to": "#00AA00" },
        { "op": "clearRecording" },
        { "op": "addGuide", "slide": 1, "axis": "vertical", "position": 10 },
        { "op": "moveGuide", "slide": 1, "guide": 1, "position": 20 },
        { "op": "removeGuide", "slide": 1, "guide": 1 },
        { "op": "clearGuides", "slide": 1 },
        { "op": "addSlide", "layout": "title-body", "title": "Итоги", "body": "Рост\nДалее", "ref": "o1" },
        { "op": "demoteItem", "slide": "$o1", "paragraph": 2 },
        { "op": "promoteItem", "slide": "$o1", "paragraph": 2 },
        { "op": "moveItem", "slide": "$o1", "paragraph": 2, "to": 1, "level": 0 },
        { "op": "addSlide", "layout": "title-body", "title": "Хвост", "ref": "o2" },
        { "op": "demoteSlide", "slide": "$o2" }
    ])
}

// ============================================================ команды окна

/// Команда Tauri → инструмент пульта, который делает то же, или `ui:` с причиной.
const WINDOW_COMMANDS: &[(&str, &str)] = &[
    ("doc_list", "list_documents"),
    ("window_right_to_left_languages", "ui: показывать ли кнопку и пункт «Изменить направление текста», как у Keynote; агент задаёт direction в стиле абзаца"),
    ("window_open_folder", "ui: папка, с которой начинается окно «Открыть…»; агент открывает файл по пути (open_document, recent)"),
    ("doc_new", "new_document"),
    ("window_duplicate_document", "duplicate_document"),
    ("window_new_theme_create", "new_document"),
    ("window_locale_sheet", "ui: названия и образец листа «Язык и регион»; язык и регион агент задаёт правкой setLocale"),
    ("window_document_currency", "ui: валюта региона для панели «Ячейка»; агенту формат currency без symbol сам берёт валюту региона документа"),
    ("editor_theme_catalog", "ui: разделы окна «Выбрать тему»; агент видит id всех тем в read и в описании new_document"),
    ("window_new_theme_cancel", "ui: «Отменить» в окне «Выбрать тему» ничего не создаёт"),
    ("window_new_theme_memory", "ui: недавние темы и размер слайда окна «Выбрать тему»; агент задаёт тему в new_document, размер — правкой"),
    ("window_file_action", "move_document"),
    ("doc_open", "open_document"),
    ("doc_save", "save_document"),
    ("doc_close", "close_document"),
    ("doc_summary", "list_documents"),
    ("doc_set_file_kind", "set_file_type"),
    ("doc_presentation", "read"),
    ("doc_execute", "edit"),
    ("doc_undo", "undo"),
    ("doc_redo", "redo"),
    ("doc_versions", "list_versions"),
    ("version_preview_open", "ui: версия целым окном редактора в окне версий; агент смотрит версию через list_versions и restore_version"),
    ("version_preview_close", "ui: окно версий больше не показывает версию"),
    ("versions_backdrop", "ui: обои рабочего стола фоном окна версий"),
    ("doc_restore_version", "restore_version"),
    ("doc_seal", "ui: склейка шагов отмены при вводе; у агента один edit — один шаг"),
    ("doc_add_media", "edit"),
    ("doc_add_video", "edit"),
    ("doc_add_slide_audio", "edit"),
    ("doc_extract_video_poster", "edit"),
    ("doc_optimize_movies", "optimize_movies"),
    ("doc_cancel_media_transcode", "ui: отмена перекодирования медиафайла кнопкой «Отменить» в окне прогресса; у агента синхронный вызов"),
    ("render_slide_svg", "snapshot"),
    ("dynamic_backgrounds_list", "edit"),
    ("dynamic_background_svg", "ui: картинка своего фона на странице «Свои»; агент задаёт фон через edit"),
    ("fonts_list", "fonts"),
    ("doc_used_fonts", "fonts"),
    ("doc_find", "read"),
    ("window_find_target", "ui: в какой презентации ищет панель поиска"),
    ("window_find_show", "ui: переход к найденному в окне; агент меняет текст через replaceText"),
    ("window_find_use", "ui: выделенный текст в поле панели поиска"),
    ("window_find_open", "ui: открыта ли панель поиска"),
    ("window_find_pending", "ui: текст для панели поиска, пока она загружается"),
    ("doc_replace", "edit"),
    ("window_font_panel_show", "ui: системная панель шрифтов; шрифт выделения агент ставит через style (font, size, weight, italic)"),
    ("window_font_panel_select", "ui: шрифт выделения в системной панели шрифтов"),
    ("fonts_faces", "fonts"),
    ("editor_available", "ui: проверка, что окно собрано с редактором"),
    ("editor_themes", "read"),
    ("editor_text_directions", "ui: направление абзаца без своего в поле ввода по ядру (TextDirection::of_text); агент задаёт direction в стиле, вёрстка берёт ту же функцию"),
    ("editor_line_boxes", "ui: высота и база строк поля ввода по ядру (mk_render::line_box); агент получает те же строки в вёрстке, read и измерении текста"),
    ("editor_theme_previews", "ui: миниатюры тем в окне «Выберите тему»; агент видит темы через read"),
    ("editor_custom_theme_preview", "ui: миниатюра «Пользовательской темы» в панели «Документ»; агент видит имя темы через read"),
    ("editor_measure_text", "ui: агенту высоту текста подбирает addText без высоты рамки"),
    ("editor_text_fit_scale", "ui: поле ввода повторяет кегль слайда"),
    ("editor_combine_shapes", "edit"),
    ("editor_break_apart", "edit"),
    ("editor_add_media_bytes", "edit"),
    ("editor_user_shapes", "shapes"),
    ("editor_save_user_shape", "edit"),
    ("editor_rename_user_shape", "edit"),
    ("editor_delete_user_shape", "edit"),
    ("editor_prepare_user_shape", "edit"),
    ("editor_add_slide_audio_bytes", "edit"),
    ("editor_media_info", "ui: размер файла в строке «Файл»; агенту имя файла показывает read"),
    ("editor_image_histogram", "ui: гистограмма под ползунками «Уровней»"),
    ("editor_user_name", "ui: имя автора для комментариев окна; агент подписывается сам (author)"),
    ("editor_shortcuts", "ui: список сочетаний клавиш строки меню для окна «Сочетания клавиш»"),
    ("editor_auto_capitalize", "ui: системная настройка «Автоматически писать с заглавной» для ввода в окне"),
    ("editor_image_enhance", "edit"),
    ("editor_background_removal_available", "ui: пункт «Удалить фон» серый на macOS ниже 14; агенту edit removeBackground отвечает той же ошибкой"),
    ("editor_image_remove_background", "edit"),
    ("editor_table_values", "ui: значения формул для копирования ячейки наружу; агент видит значения через read"),
    ("editor_grow_formula_rows", "ui: строки формул дорастают после ввода и прихода котировок; у агента — сам edit таблицы"),
    ("editor_format_preview", "ui: образец в окне «Пользовательский формат»; агент видит показанное значение через read"),
    ("agent_available", "ui: состояние самого пульта"),
    ("agent_status", "ui: состояние самого пульта"),
    ("show_at_slide", "ui: окно показа сообщает, на каком слайде стоит, чтобы редактор встал на него после выхода"),
    ("show_frame_log_enabled", "ui: отладочный журнал кадров показа"),
    ("show_frame_log", "ui: отладочный журнал кадров показа"),
    ("show_export_pdf", "export"),
    ("show_export_pptx", "export"),
    ("show_export_movie", "export"),
    ("show_export_images", "export"),
    ("show_cancel_export_movie", "ui: отмена экспорта фильма"),
    ("show_import_pptx", "import"),
    ("show_import_keynote", "import"),
    ("show_available", "ui: проверка, что окно собрано с показом"),
    ("show_start", "play"),
    ("show_swap_displays", "play"),
    ("show_open_display_settings", "ui: открывает раздел «Дисплеи» Системных настроек macOS — окно для человека; экраны показа агент меняет play swapDisplays, экран докладчика — play start presenter"),
    ("show_stop", "play"),
    ("show_window_painted", "ui: окно документа после показа и окно докладчика «В окне» сообщают, что нарисовали слайд, — тогда их видно без пустых кадров; агент показ запускает и останавливает play start / play stop"),
    ("show_menu_state", "ui: доступность пунктов меню записи"),
    ("show_add_recording_audio", "ui: голос записывает человек; агент запись только видит (read) и очищает (edit clearRecording)"),
    ("show_ack_close", "ui: подтверждение закрытия окна студии"),
    ("password_open_file", "open_document"),
    ("password_submit", "open_document"),
    ("password_cancel", "ui: окно ввода пароля"),
    ("password_set", "set_password"),
    ("password_protect_pdf", "export"),
    ("password_menu_state", "ui: подпись пункта меню"),
    ("window_focus_doc", "ui: фокус окна"),
    ("window_slideshow_prefs_get", "preferences"),
    ("window_slideshow_prefs_set", "preferences"),
    ("window_toolbar_get", "toolbar"),
    ("window_toolbar_set", "toolbar"),
    ("window_menu_run", "ui: кнопка панели запускает пункт меню; агенту — те же операции напрямую"),
    ("window_menu_state", "ui: доступность и подписи пунктов меню"),
    ("window_text_action", "ui: «Вставить в текущем стиле» полю ввода; текст агент правит через edit"),
    ("doc_copy_clipboard_media", "ui: «Скопировать» человека запоминает медиа слайдов и объектов для вставки в другое окно; агент берёт файлы по пути через edit addImage/addVideo/addAudio и фон setSlide background"),
    ("doc_execute_paste", "ui: «Вставить» человека из другого окна переносит медиа из буфера; агент собирает слайд правкой edit (addSlide, addImage/addVideo/addAudio)"),
    ("window_clipboard_add_picture", "ui: картинка скопированного рядом со своим типом в системном буфере для TextEdit и Заметок; агент снимает слайд через snapshot"),
    ("window_clipboard_has_content", "ui: серые пункты «Вставить» в меню ячеек при пустом буфере; агент вставляет через edit"),
    ("show_window_chrome", "ui: рамка окна показа"),
    ("show_focus_presenter", "play"),
    ("show_hide_app", "ui: спрятать приложение"),
    ("show_shortcuts_toggle", "ui: окно «Сочетания клавиш» в показе в окне"),
    ("window_system_accent", "ui: акцентный цвет системы для оформления окна"),
    ("window_titlebar_cover", "ui: высота строки заголовка macOS над страницей в полноэкранном режиме"),
    ("window_color_panel_show", "ui: системная панель «Цвета» у колодца; агент задаёт цвет через edit"),
    ("window_color_panel_toggle", "ui: ⇧⌘C прячет и снова показывает панель «Цвета»; агент задаёт цвет через edit"),
    ("window_haptic_alignment", "ui: щелчок трекпада при прилипании к направляющей; агенту без трекпада нечего чувствовать"),
    ("window_file_size_estimate", "reduce_file_size"),
    ("window_reduce_file_size", "reduce_file_size"),
    ("window_write_reduced_copy", "reduce_file_size"),
    ("window_save_theme_ask", "ui: вопрос «Создать пользовательскую тему?» для человека; агент сохраняет тему через save_theme"),
    ("window_add_user_theme", "save_theme"),
    ("window_write_theme_file", "save_theme"),
    ("window_user_themes", "ui: раздел «Мои темы» в окнах выбора темы; агент видит свои темы в описании new_document и edit setTheme"),
    ("editor_change_theme", "edit"),
    ("window_print", "ui: системное окно печати для человека; агент получает те же страницы через export (PDF)"),
    ("window_choose_save_path", "ui: системное окно «Сохранить» для человека; агент сохраняет через save_document"),
    ("window_share_copy_path", "ui: место временной копии для «Отправить копию»; агент экспортирует через export"),
    ("window_share_document", "ui: системное меню «Поделиться…» для человека; агент отдаёт файл через save_document или export"),
    ("window_share_file", "ui: системное меню «Отправить копию» для человека; агент экспортирует через export"),
    ("window_navigator_material", "ui: системный материал под лентой слайдов, только оформление окна"),
    ("window_popover_place", "ui: место и форма всплывающего окна инспектора; агенту окно не нужно, правка через edit"),
    ("window_popover_reveal", "ui: всплывающее окно проявляется, когда его содержимое нарисовано"),
    ("window_popover_focus", "ui: всплывающее окно принимает клавиатуру для своего поля"),
    ("window_popover_close", "ui: страница закрыла всплывающее окно"),
    ("window_popover_area", "ui: рабочая область экрана для места всплывающего окна"),
    ("doc_prepare_web_video", "edit"),
    ("doc_preview_web_video", "ui: предпросмотр ссылки в окне добавления видео из интернета; агент вставляет через edit addWebVideo"),
    ("window_media_menu", "ui: выпадающее меню кнопки «Медиа» с Continuity Camera; агент вставляет медиа через edit addImage/addVideo/addAudio/addGallery/addWebVideo/addLiveVideo"),
    ("window_open_link", "ui: открыть ссылку объекта в браузере, Почте или звонком — действие человека; агент задаёт ссылку через edit setLink"),
    ("window_open_photos_picker", "ui: системный выбор фото и видео из медиатеки «Фото» (PHPickerViewController); агент вставляет файлы через edit addImage/addVideo"),
];

fn tauri_commands(dir: &Path, out: &mut BTreeSet<String>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            tauri_commands(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            let src = std::fs::read_to_string(&p).unwrap();
            let mut rest = src.as_str();
            while let Some(i) = rest.find("#[tauri::command]") {
                rest = &rest[i + 17..];
                let f = rest.find("fn ").unwrap();
                let name: String = rest[f + 3..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                out.insert(name);
            }
        }
    }
}

#[test]
fn every_window_command_has_an_agent_tool() {
    let mut found = BTreeSet::new();
    tauri_commands(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src-tauri/src"), &mut found);
    assert!(found.len() > 20, "{found:?}");
    let map: BTreeMap<&str, &str> = WINDOW_COMMANDS.iter().copied().collect();
    let tools: BTreeSet<&str> = tool_specs().iter().map(|s| s.name).collect();
    let unmapped: Vec<&String> = found.iter().filter(|n| !map.contains_key(n.as_str())).collect();
    assert!(unmapped.is_empty(), "команды окна без пары в пульте (добавьте инструмент или ui: с причиной): {unmapped:?}");
    let broken: Vec<(&str, &str)> = map.iter().filter(|(_, t)| !t.starts_with("ui: ") && !tools.contains(**t)).map(|(k, v)| (*k, *v)).collect();
    assert!(broken.is_empty(), "команды окна ведут на несуществующие инструменты: {broken:?}");
    let stale: Vec<&&str> = map.keys().filter(|k| !found.contains(**k)).collect();
    assert!(stale.is_empty(), "этих команд в окне уже нет: {stale:?}");
}

/// Ходы показа из окна (клавиши, щелчок, докладчик) и пункты меню режима показа
/// должны быть у `play`: иначе агент не может провести показ, как человек.
#[test]
fn every_show_move_has_a_play_action() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app");
    let nav = std::fs::read_to_string(root.join("src/show/navigation.ts")).unwrap();
    let keys = std::fs::read_to_string(root.join("src/show/keys.ts")).unwrap();
    let menu = std::fs::read_to_string(root.join("src-tauri/src/menu.rs")).unwrap();
    let union = |src: &str, decl: &str| -> Vec<String> {
        let line = src.lines().find(|l| l.contains(decl)).unwrap_or_else(|| panic!("нет {decl}"));
        let mut out = Vec::new();
        let mut rest = line;
        while let Some(i) = rest.find('"') {
            let tail = &rest[i + 1..];
            let j = tail.find('"').unwrap();
            out.push(tail[..j].to_string());
            rest = &tail[j + 1..];
        }
        if line.contains("goTo") {
            out.push("goTo".into());
        }
        out
    };
    let spec = tool_specs().into_iter().find(|s| s.name == "play").expect("нет инструмента play");
    let actions: Vec<String> = spec.input_schema["properties"]["action"]["enum"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    let screens: Vec<String> = spec.input_schema["properties"]["screen"]["enum"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    let modes: Vec<String> = spec.input_schema["properties"]["mode"]["enum"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    // Ход окна → действие play.
    let as_action = |m: &str| match m {
        "goTo" => "goto".to_string(),
        "end" => "stop".to_string(),
        other => other.to_string(),
    };
    let mut moves = union(&nav, "export type KeyAction =");
    moves.extend(union(&nav, "export type NavAction ="));
    let missing: Vec<String> = moves.iter().map(|m| as_action(m)).filter(|a| !actions.contains(a)).collect();
    assert!(missing.is_empty(), "ходы показа без действия play: {missing:?}");
    let pauses = union(&keys, "{ pause: \"black\" | \"white\" | \"freeze\" }");
    assert!(pauses.iter().all(|p| screens.contains(p)), "паузы показа без play pause: {pauses:?} против {screens:?}");
    assert!(keys.contains("\"resume\"") && actions.contains(&"resume".to_string()));
    for (item, mode) in [("MODE_FULLSCREEN", "fullscreen"), ("MODE_WINDOW", "window")] {
        assert!(menu.contains(item), "в меню нет {item}");
        assert!(modes.iter().any(|m| m == mode), "нет режима play {mode}");
    }
    for menu_item in ["play.start"] {
        let ts = std::fs::read_to_string(root.join("src/show/index.ts")).unwrap();
        assert!(ts.contains(menu_item), "пункт {menu_item} пропал из окна: обновите проверку");
    }
}

/// Пункты «Формат › Фигуры и линии» → операция `edit` агента (или причина, почему её нет).
const SHAPE_MENU_OPS: &[(&str, &str)] = &[
    ("format.editPoints", "update: shape {type: path, nodes} задаёт точки сразу; режим правки — только окно"),
    ("format.resetHandles", "resetHandles"),
    ("format.breakApart", "breakApart"),
    ("format.combine.unite", "combineShapes"),
    ("format.combine.intersect", "combineShapes"),
    ("format.combine.subtract", "combineShapes"),
    ("format.combine.exclude", "combineShapes"),
    ("format.pointSharp", "update: shape {type: path, nodes} — простая точка острая"),
    ("format.pointRound", "update: shape {type: path, nodes} — точка \"round\""),
    ("format.pointBezier", "update: shape {type: path, d} — кривые Безье"),
    ("format.toggleLineType", "toggleLineType"),
    ("format.saveToMyShapes", "saveMyShape"),
];

#[test]
fn every_shape_menu_item_has_an_agent_op() {
    let menu = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src-tauri/src/menu.rs")).unwrap();
    let start = menu.find("\"Фигуры и линии\",").expect("нет подменю «Фигуры и линии»");
    let block = &menu[start..start + menu[start..].find("],").unwrap()];
    let items: Vec<&str> = block.split("On(\"").skip(1).map(|s| &s[..s.find('"').unwrap()]).collect();
    let spec = tool_specs().into_iter().find(|s| s.name == "edit").expect("нет инструмента edit");
    let ops: Vec<String> = spec.input_schema.to_string().split('"').map(str::to_string).collect();
    for item in &items {
        let (_, op) = SHAPE_MENU_OPS.iter().find(|(i, _)| i == item).unwrap_or_else(|| panic!("пункт {item} без операции агента: добавьте её в SHAPE_MENU_OPS"));
        let name = op.split(':').next().unwrap();
        assert!(ops.iter().any(|o| o == name), "{item}: у агента нет операции {name}");
    }
    assert_eq!(items.len(), SHAPE_MENU_OPS.len(), "в SHAPE_MENU_OPS лишние пункты: {items:?}");
}

/// Каждая операция, которую разбирает `edit`, должна быть в перечне схемы:
/// клиенты MCP проверяют `op` по нему и отклоняют операцию, которой там нет.
#[test]
fn every_edit_op_is_listed_in_the_schema() {
    let src = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/edit.rs")).unwrap();
    let start = src.find("let name = f.str(\"op\")").expect("нет разбора op");
    let end = start + src[start..].find("unknown op").expect("нет ветки unknown op");
    let mut handled = BTreeSet::new();
    for line in src[start..end].lines() {
        let t = line.trim();
        if !t.starts_with('"') || !t.contains("=>") {
            continue;
        }
        for part in t[..t.find("=>").unwrap()].split('|') {
            let name = part.trim().trim_matches('"');
            if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric()) {
                handled.insert(name.to_string());
            }
        }
    }
    assert!(handled.len() > 40, "{handled:?}");
    let spec = tool_specs().into_iter().find(|s| s.name == "edit").expect("нет инструмента edit");
    let listed: BTreeSet<String> = spec.input_schema["properties"]["ops"]["items"]["properties"]["op"]["enum"]
        .as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    let missing: Vec<&String> = handled.iter().filter(|n| !listed.contains(*n)).collect();
    assert!(missing.is_empty(), "операции edit без места в перечне схемы: {missing:?}");
}
