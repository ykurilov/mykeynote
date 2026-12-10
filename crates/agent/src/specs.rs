//! Описания инструментов для MCP и `mykeynote tools`. Коротко и точно:
//! описания каждый раз попадают в контекст агента.
use serde_json::{json, Value};

pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

const DOC: &str = "Document id from list_documents, or its file path. Optional when exactly one presentation is open.";

fn doc() -> Value {
    json!({ "type": "string", "description": DOC })
}

/// Слайд: номер с 1, id `s_…` или ссылка `$ref` из того же edit.
fn slide_ref() -> Value {
    json!({ "type": ["integer", "string"], "description": "Slide number (1-based) or slide id" })
}

pub const EDIT_DESCRIPTION: &str = r##"Ops = ONE undo step, atomic. Field details: help {topic}.
pt from top-left (1920x1080 default), frame=[x,y,w,h]. Slides: number (1-based), id, or "layout:ID" (edits that layout; its slides follow). Objects: id, unique name, or title|subtitle|body with slide. Creating ops may set ref:"n", used later in this call as "$n".
Colors: "#rrggbb[aa]", accent1..6, text, background, white, black. fill: color|"none"|{gradient:[color|{color,offset}],angle|radial:true}|{image:path,fit}. stroke: color|"none"|{color,width,dash}.
text: string (line=paragraph, leading tabs=list level) or [{text|runs:[{text,style}],level,style}].
style (help text): font,size,bold,italic,underline,strike,color,spacing,weight,baseline,caps,charStyle | align,direction,valign,lineSpacing,lineRule,space{Before,After},bullet,numberFormat…,bullet{Color,Size,Shift},indent,{first,left,right,bullet,text}Indent,dropCap,paragraph{Border,Background} | autofit,autoWidth,columns,columnGap,insets.
Ops:
addSlide {layout?,title?,body?,...}; setSlide {slide,...} (help slides); duplicateSlide {slide}; deleteSlides {slides}; moveSlide {slide,to}; demoteSlide, demoteItem, promoteItem, moveItem (help slides)
setBuilds {slide,builds:[{object,effect,...}]} replaces all (help builds)
addText {slide,text,frame?,role?:title|subtitle|body|caption|label,style?,name?} (no height: fits text)
addShape {slide,shape,frame? (default Keynote size mid-slide; not lines),fill?,stroke?,text?,style?,rotation?,opacity?,name?} (help shapes)
addImage {slide,path,frame?,fit?,description?,name?}; replaceImage (help images); add{Video,WebVideo,LiveVideo,Audio,Gallery} (help media)
addTable {slide,rows:[[cell text]],frame?,header?,columns?,style?,preset?} (help tables); addChart (help charts)
update {object,slide?, any of: text,style,frame ([x,y,w,h]|{x,y,w,h} partial),rotation,opacity,fill,stroke,shadow,reflection,flipH,flipV,lockAspect,locked,name,description,shape,crop,preset,title,caption,image,adjustments,enhance,instantAlpha,maskShape (help images); table, chart fields (help tables, charts)}
deleteObjects {objects,slide?}; setLink (help links); fitHeight (help shapes); copyStyle {from,to,slide?} (help tables); arrange {object,slide?,to:front|back|forward|backward|N (layer number, 0 = bottom)}
align {objects,edge:left|center|right|top|middle|bottom}; distribute {objects,axis:horizontal|vertical}; group {objects,ref?}; ungroup {objects}
setShow {...} (help show); clearRecording; setView {...} (help view) not undoable; setTheme {theme}; setColors (help show); {add,delete}ImageStyle (help images); *ListStyle (help text); setTitle {title}; setSize {width,height}; setLocale (help tables); replace{Font,Color} {from,to}; replaceText {find,with,...} (help text)
{add,update,delete}Comment, setAuthorColor (help comments); {add,move,remove}Guide, clearGuides (help guides)
addLayout {name,from?,at?,ref?}; setLayout {layout,name?,to?}; deleteLayout {layout,replacement} (help layouts)
Reply may add "check:" layout warnings (help text)."##;

/// Темы для `new_document` по разделам окна «Выбрать тему», как в окне: «Раздел: id (Название), …».
fn theme_choice() -> String {
    let names: std::collections::HashMap<String, String> = mk_themes::builtin_themes().into_iter().map(|t| (t.id.0, t.name)).collect();
    let sections: Vec<String> = mk_themes::theme_catalog()
        .into_iter()
        .filter(|(_, ids)| !ids.is_empty())
        .map(|(section, ids)| format!("{section}: {}", ids.iter().map(|id| format!("{id} ({})", names.get(*id).map_or("", String::as_str))).collect::<Vec<_>>().join(", ")))
        .collect();
    format!("Theme id, by section of the theme chooser. {}. Or user:Name from save_theme. Default white.", sections.join(". "))
}

pub fn tool_specs() -> Vec<ToolSpec> {
    vec![
        ToolSpec {
            name: "list_documents",
            description: "List open presentations (id, title, slides, unsaved, file) and the mode: live (MyKeynote app is running, edits show in its window; names the answering copy: version, .app path, pid) or file mode (no app; edits stay in memory until save_document).",
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "open_document",
            description: "Open a .mykey file (.pptx and Keynote .key files are imported as a new presentation with a loss report, like File › Open). In live mode it opens in the app window. Password-protected .mykey and .key files need password.",
            input_schema: json!({ "type": "object", "properties": { "path": { "type": "string" }, "password": { "type": "string" } }, "required": ["path"] }),
        },
        ToolSpec {
            name: "new_document",
            description: "Create a presentation with one title slide, like File › New › Choose a Theme › Create. With path it is saved there right away; an existing file is replaced only with overwrite:true.",
            input_schema: json!({ "type": "object", "properties": {
                "title": { "type": "string", "description": "Presentation title: the document title and the title of slide 1." },
                "theme": { "type": "string", "description": theme_choice() },
                "size": { "type": "string", "enum": ["wide", "standard"], "description": "Slide size: wide 16:9 1920x1080 (default), standard 4:3 1024x768. A user: theme keeps its own size." },
                "language": { "type": "string", "description": "Language of the presentation for numbers, dates and sorting (BCP 47: en, ru, zh-Hans). Default: the computer's language and region." },
                "region": { "type": "string", "description": "Two-letter region with language: US, DE." },
                "path": { "type": "string" },
                "overwrite": { "type": "boolean" }
            }}),
        },
        ToolSpec {
            name: "save_document",
            description: "Save to the document's file, or to path (save as). Without path, a new unnamed presentation (draft) is saved in place but stays a draft: closing it asks the user to keep or delete it. Pass path to give it a name and a place. Another existing file is replaced only with overwrite:true.",
            input_schema: json!({ "type": "object", "properties": { "doc": doc(), "path": { "type": "string" }, "overwrite": { "type": "boolean" } } }),
        },
        ToolSpec {
            name: "move_document",
            description: "Rename and/or move the presentation's file on disk, like the name popover in the window title. name: new file name (no extension); folder: destination folder. Unsaved changes stay unsaved. Fails if the name is taken. New documents have no file: use save_document with path.",
            input_schema: json!({ "type": "object", "properties": { "doc": doc(), "name": { "type": "string" }, "folder": { "type": "string" } } }),
        },
        ToolSpec {
            name: "duplicate_document",
            description: "Duplicate the presentation with all changes, like File › Duplicate: the copy opens as a new unnamed draft \"Копия <name>\" (then \"<name> — копия 2\"…). Save it with save_document path to keep it.",
            input_schema: json!({ "type": "object", "properties": { "doc": doc() } }),
        },
        ToolSpec {
            name: "list_versions",
            description: "Saved versions of the presentation's file, newest first, like File › Revert To: each save with changes and each opening keeps one. Lines: \"<version id> <local time>\". New unnamed drafts have none.",
            input_schema: json!({ "type": "object", "properties": { "doc": doc() } }),
        },
        ToolSpec {
            name: "restore_version",
            description: "Bring a version from list_versions back into the presentation and its file. The current state is kept as a version first, and the restore is one undo step.",
            input_schema: json!({ "type": "object", "properties": { "doc": doc(), "version": { "type": "string" } }, "required": ["version"] }),
        },
        ToolSpec {
            name: "reduce_file_size",
            description: "File › Reduce File Size: shrink large images, trim unused movie/audio parts, and optionally re-encode movies (H.264/HEVC, 720p–2160p). One undo step on this presentation (save to write); copyPath writes a copy; estimateOnly previews size. Re-encoding long/4K movies can take minutes.",
            input_schema: json!({ "type": "object", "properties": {
                "doc": doc(),
                "copyPath": { "type": "string" },
                "estimateOnly": { "type": "boolean" },
                "shrinkImages": { "type": "boolean", "description": "scale down large images (default true)" },
                "trimMedia": { "type": "boolean", "description": "delete trimmed parts of movies and audio (default true)" },
                "movieFormat": { "type": "string", "enum": ["h264", "hevc", "original"], "description": "target movie codec (default h264)" },
                "movieQuality": { "type": "string", "enum": ["720p", "1080p", "2160p"], "description": "max movie resolution when movieFormat is h264 or hevc (default 1080p)" }
            } }),
        },
        ToolSpec {
            name: "optimize_movies",
            description: "Format › Movie › Optimize for iPhone and iPad: re-encode selected (or all) HEVC/ProRes/HDR/>1080p movies to compatible H.264 ≤1080p SDR. One undo step.",
            input_schema: json!({ "type": "object", "properties": {
                "doc": doc(),
                "objects": { "type": "array", "items": { "type": "string" }, "description": "video object IDs (omit to optimize all movies in the presentation)" }
            } }),
        },
        ToolSpec {
            name: "save_theme",
            description: "File › Save Theme: the whole presentation (theme, layouts, slides, images) becomes a theme \"user:<name>\" in the theme chooser (name defaults to the file name or title). path instead writes a .mykeytheme file.",
            input_schema: json!({ "type": "object", "properties": { "doc": doc(), "name": { "type": "string" }, "path": { "type": "string" } } }),
        },
        ToolSpec {
            name: "set_password",
            description: "Require a password to open the file (applies on save). password \"\" removes it. Changing or removing an existing password needs oldPassword.",
            input_schema: json!({ "type": "object", "properties": { "doc": doc(), "password": { "type": "string" }, "oldPassword": { "type": "string" }, "hint": { "type": "string" } }, "required": ["password"] }),
        },
        ToolSpec {
            name: "set_file_type",
            description: "File › Advanced › Change File Type: type \"package\" saves the presentation as a folder that Finder shows as one file, \"singleFile\" as one file (default). Applies on save_document.",
            input_schema: json!({ "type": "object", "properties": { "doc": doc(), "type": { "type": "string", "enum": ["singleFile", "package"] } }, "required": ["type"] }),
        },
        ToolSpec {
            name: "close_document",
            description: "Close a presentation. Refuses unsaved changes, and an edited new unnamed presentation (closing deletes it), unless discard is true.",
            input_schema: json!({ "type": "object", "properties": { "doc": doc(), "discard": { "type": "boolean" } } }),
        },
        ToolSpec {
            name: "read",
            description: "Read a presentation: themes, layouts (slides may list \"layout:ID\"), slides with objects (id, kind, frame [x,y,w,h], text, then \"text N lines, bottom Y[, overflows D]\": lines, slide y of last line, no rotation), notes, transitions, builds. detail: outline (default, long text cut), style (+ main text style: font, weight, size pt, color, align, bullet color), text (full text), full (exact JSON).",
            input_schema: json!({ "type": "object", "properties": {
                "doc": doc(),
                "slides": { "type": "array", "items": slide_ref(), "description": "Only these slides" },
                "detail": { "type": "string", "enum": ["outline", "style", "text", "full"] }
            }}),
        },
        ToolSpec {
            name: "find",
            description: "Find slides by text in titles, body, notes, table cells, shape text, image alt text (hidden slides too, marked skipped); charts with their titles and axis labels are skipped. Plain text ignores case and ё/е; a list finds any word. regex:true: Rust regex, case-sensitive (flag i, write [её]). Reply: slide, object, @paragraph:char, text around each match.",
            input_schema: json!({ "type": "object", "properties": {
                "doc": doc(),
                "query": { "oneOf": [{ "type": "string" }, { "type": "array", "items": { "type": "string" } }], "description": "Text to find; a list finds any of them" },
                "regex": { "type": "boolean", "description": "query is a Rust regex" },
                "flags": { "type": "string", "description": "regex flags: i ignore case, m ^/$ at line ends, s . matches newline" },
                "slides": { "oneOf": [{ "type": "string", "description": "Range \"10-40\" or \"10-\"" }, { "type": "array", "items": slide_ref() }] },
                "where": { "oneOf": [{ "type": "string", "enum": ["title", "body", "notes", "table", "shape", "alt"] }, { "type": "array", "items": { "type": "string", "enum": ["title", "body", "notes", "table", "shape", "alt"] } }], "description": "Where to look; default everywhere" },
                "limit": { "type": "integer", "minimum": 1, "maximum": 500, "description": "Matches listed (default 50); the reply says how many more" }
            }, "required": ["query"] }),
        },
        ToolSpec {
            name: "edit",
            description: EDIT_DESCRIPTION,
            input_schema: json!({ "type": "object", "properties": {
                "doc": doc(),
                "label": { "type": "string", "description": "Undo step name, shown as \"Отменить <label>\": a Russian noun phrase that fits after the verb" },
                "ops": { "type": "array", "items": { "type": "object", "properties": {
                    "op": { "type": "string", "enum": crate::edit::OP_NAMES }
                }, "required": ["op"] } }
            }, "required": ["ops"] }),
        },
        ToolSpec {
            name: "undo",
            description: "Undo the last steps (shared history with the app window: undoes user edits too).",
            input_schema: json!({ "type": "object", "properties": { "doc": doc(), "steps": { "type": "integer", "minimum": 1 } } }),
        },
        ToolSpec {
            name: "redo",
            description: "Redo undone steps.",
            input_schema: json!({ "type": "object", "properties": { "doc": doc(), "steps": { "type": "integer", "minimum": 1 } } }),
        },
        ToolSpec {
            name: "history",
            description: "Undo and redo steps as the Edit menu names them (\"Отменить …\", \"Повторить …\"), newest first. Shared with the app window.",
            input_schema: json!({ "type": "object", "properties": { "doc": doc(), "limit": { "type": "integer", "minimum": 1, "description": "Steps listed per side (default 20)" } } }),
        },
        ToolSpec {
            name: "snapshot",
            description: "Render slides to PNG exactly as the app draws them, to check your work. Returns images, or writes files when path is given (a .png file for one slide, otherwise a folder with slide-N.png; existing files there are replaced). slides takes a list or a range \"10-24\". contactSheet: up to 20 slides on one image — for long decks go range by range.",
            input_schema: json!({ "type": "object", "properties": {
                "doc": doc(),
                "slide": slide_ref(),
                "slides": { "description": "List of slides, or a range \"10-24\" (\"10-\" = to the end)", "oneOf": [{ "type": "array", "items": slide_ref() }, { "type": "string" }] },
                "from": { "type": "integer", "minimum": 1, "description": "First slide of a range (with or without to)" },
                "to": { "type": "integer", "minimum": 1, "description": "Last slide of a range" },
                "width": { "type": "integer", "minimum": 64, "maximum": 3840, "description": "Pixels, default 960" },
                "path": { "type": "string" },
                "contactSheet": { "type": "boolean", "description": "Up to 20 slides as one image: a grid of small numbered slides; width is the sheet width (default 1600). Without an end (no slides, from without to, \"10-\") it takes the first 20 and the reply names the next range; more than 20 asked is an error. Over 16 megapixels needs path (.png)" },
                "columns": { "type": "integer", "minimum": 1, "maximum": 12, "description": "Contact sheet columns, default by slide count" },
                "prompts": { "type": "boolean", "description": "Draw prompts of empty placeholders (\"Заголовок слайда\"…) as the editor canvas does. Default false: as in show, thumbnails and export, where empty placeholders are invisible" }
            }}),
        },
        ToolSpec {
            name: "export",
            description: "Export to PDF, PowerPoint, movie (.m4v/.mov/.mp4) or images; path extension must match format; outputs are replaced. PDF options follow Keynote's Print; pptx returns warnings; movie: playback, range, resolution, fps, codec, transparentBackground; builds need the app running. images: a folder at path (no extension), one slide-size picture per shown slide named <folder>.001.jpeg, as Keynote does",
            input_schema: json!({ "type": "object", "properties": {
                "doc": doc(),
                "path": { "type": "string" },
                "format": { "type": "string", "enum": ["pdf", "pptx", "movie", "m4v", "mov", "mp4", "images"], "description": "must match the path extension; images takes a folder path" },
                "withNotes": { "type": "boolean", "description": "speaker notes under each slide" },
                "withoutBackground": { "type": "boolean" },
                "withComments": { "type": "boolean", "description": "comment stickies on the slides" },
                "pageMargins": { "type": "boolean", "description": "sheet of paper with 0.6 in margins and a frame" },
                "slideNumbers": { "type": "boolean", "description": "slide number on the sheet" },
                "nameAndDate": { "type": "boolean", "description": "file name and today's date on the sheet" },
                "paper": { "type": "string", "enum": ["a4", "letter"], "description": "turned like the slide; needs pageMargins, slideNumbers or nameAndDate" },
                "slides": { "type": "array", "items": slide_ref(), "description": "PDF of only these slides, skipped ones too, with their own numbers, like printing the navigator selection" },
                "playback": { "type": "string", "enum": ["selfPlaying", "recording"], "description": "movie playback mode" },
                "fromSlide": { "type": "integer", "minimum": 1, "description": "first slide for movie or images range" },
                "toSlide": { "type": "integer", "minimum": 1, "description": "last slide for movie or images range" },
                "imageFormat": { "type": "string", "enum": ["heic", "jpegHigh", "jpegSmaller", "png", "tiff"], "description": "images: HEIC, JPEG higher quality (default) / smaller file, PNG or TIFF" },
                "eachBuildStage": { "type": "boolean", "description": "images: one picture per build stage, like Keynote's \"Create an image for each stage of builds\"; stages of slides with builds need the app running" },
                "slideDelay": { "type": "number", "minimum": 0, "description": "seconds before next slide in selfPlaying movie (default 5)" },
                "buildDelay": { "type": "number", "minimum": 0, "description": "seconds before next build in selfPlaying movie (default 2)" },
                "resolution": { "type": "string", "enum": ["720p", "1080p", "4k", "custom"] },
                "width": { "type": "integer", "minimum": 16, "maximum": 7680 },
                "height": { "type": "integer", "minimum": 16, "maximum": 7680 },
                "fps": { "description": "frame rate as string or number", "oneOf": [
                    { "type": "string", "enum": ["12", "15", "23.98", "24", "25", "29.97", "30", "50", "59.94", "60"] },
                    { "type": "number", "enum": [12, 15, 23.98, 24, 25, 29.97, 30, 50, 59.94, 60] }
                ] },
                "codec": { "type": "string", "enum": ["h264", "hevc", "proRes422", "proRes4444"] },
                "colorSpace": { "type": "string", "enum": ["sdr", "hdrHlg", "hdrPq"], "description": "color space (SDR, Dolby Vision 8.4 / HLG, or PQ HDR; HDR requires HEVC or ProRes)" },
                "transparentBackground": { "type": "boolean", "description": "export transparent background (ProRes 4444 or HEVC, requires .mov)" }
            }, "required": ["path"] }),
        },
        ToolSpec {
            name: "play",
            description: "Run the slideshow in the app window, like Play menu and show keys. start {slide?, mode?, presenter?}, next/prev (click), nextSlide/prevSlide, skipNext (no animation), first, last, back, goto {slide}, pause {screen}, resume, presenter (focus the presenter window; hidden at first in window mode), swapDisplays (key X; replies before the windows finish moving), stop, status. Needs the app running.",
            input_schema: json!({ "type": "object", "properties": {
                "action": { "type": "string", "enum": ["start", "stop", "status", "next", "prev", "nextSlide", "prevSlide", "skipNext", "first", "last", "back", "goto", "pause", "resume", "presenter", "swapDisplays"], "description": "swapDisplays: swap the slideshow and presenter screens; two screens, full screen only" },
                "doc": doc(),
                "slide": slide_ref(),
                "mode": { "type": "string", "enum": ["window", "fullscreen"] },
                "presenter": { "type": "boolean", "description": "start only: false = full screen without the presenter display on two screens (Settings > Slideshow); default from the app setting; no effect on one screen" },
                "screen": { "type": "string", "enum": ["black", "white", "freeze"] }
            }, "required": ["action"] }),
        },
        ToolSpec {
            name: "toolbar",
            description: "The app's window toolbar, like View > Customize Toolbar: one set for the whole app. get (default) lists items and display; set {items?, display?} replaces the items in order and/or the display; reset restores the default set. inspector = Format/Animate/Document tabs; space and flexSpace may repeat, other items once. Needs the app running.",
            input_schema: json!({ "type": "object", "properties": {
                "action": { "type": "string", "enum": ["get", "set", "reset"] },
                "items": { "type": "array", "items": { "type": "string", "enum": crate::toolbar::TOOLBAR_ITEMS.as_slice() } },
                "display": { "type": "string", "enum": ["iconAndText", "icon"] }
            } }),
        },
        ToolSpec {
            name: "preferences",
            description: "MyKeynote > Settings, Slideshow tab: app-wide show settings. get (default) lists them; set changes the given ones. Needs the app running.",
            input_schema: json!({ "type": "object", "properties": {
                "action": { "type": "string", "enum": ["get", "set"] },
                "scaleSlidesToFit": { "type": "boolean", "description": "Full-screen show stretches the slide to the screen (default true). false: slide at its own size in points, centred on black; a slide bigger than the screen is still fitted." },
                "motionBlur": { "type": "boolean", "description": "Moving objects in builds, actions, transitions and Magic Move are blurred along their path, in the show and in exported movies (default false, like Keynote)." },
                "presenterVisibleToOtherApps": { "type": "boolean", "description": "The presenter display window shows up in screen sharing, recordings and screenshots of other apps (default false, like Keynote: notes stay off the stream). Applies to open presenter windows at once." },
                "exitAfterLastSlide": { "type": "boolean", "description": "After the black end screen the next click or key ends the show (Keynote's default; off here so a live show never closes by itself)." }
            } }),
        },
        ToolSpec {
            name: "recent",
            description: "File > Open Recent of the app: the last opened or saved presentations, newest first (up to 10, missing files left out). list (default) shows them numbered with paths; open {index (1-based) | path} opens one like the menu item; clear empties the list like Clear Menu. Needs the app running.",
            input_schema: json!({ "type": "object", "properties": {
                "action": { "type": "string", "enum": ["list", "open", "clear"] },
                "index": { "type": "integer", "minimum": 1 },
                "path": { "type": "string" }
            } }),
        },
        ToolSpec {
            name: "import",
            description: "Import a PowerPoint .pptx or Keynote .key as a new presentation (in live mode it opens in the app). saveAs saves it as .mykey right away. Password-protected .key files take password. Lists what could not be carried over.",
            input_schema: json!({ "type": "object", "properties": {
                "path": { "type": "string" },
                "password": { "type": "string" },
                "saveAs": { "type": "string" },
                "overwrite": { "type": "boolean" }
            }, "required": ["path"] }),
        },
        ToolSpec {
            name: "fonts",
            description: "Font families available for style.font; with family, its faces (weights, italics); with doc, the faces used in that document.",
            input_schema: json!({ "type": "object", "properties": { "family": { "type": "string" }, "doc": { "type": "string" } } }),
        },
        ToolSpec {
            name: "shapes",
            description: "Keynote's Shape window: without arguments its categories (last: the user's My Shapes, if any); with category, the shapes in it; with query, the search of that window (by names and keywords). A name goes into edit as shape: \"<name>\" or {type: \"library\", name, category} when names repeat; aspect is the drawing's width:height for the frame.",
            input_schema: json!({ "type": "object", "properties": { "category": { "type": "string" }, "query": { "type": "string" } } }),
        },
        ToolSpec {
            name: "help",
            description: "Details for edit fields that do not fit its description. Topics: slides, text, shapes, fill, builds, transitions, tables, charts, images, media, layouts, show, comments, links.",
            input_schema: json!({ "type": "object", "properties": { "topic": { "type": "string", "enum": HELP_TOPICS.iter().map(|(t, _)| *t).collect::<Vec<_>>() } } }),
        },
    ]
}

/// Справка `help`: подробности полей `edit`, которые не влезли в его описание.
pub(crate) const HELP_TOPICS: &[(&str, &str)] = &[
    ("slides", HELP_SLIDES),
    ("text", HELP_TEXT),
    ("shapes", HELP_SHAPES),
    ("fill", HELP_FILL),
    ("builds", HELP_BUILDS),
    ("transitions", HELP_TRANSITIONS),
    ("tables", HELP_TABLES),
    ("charts", HELP_CHARTS),
    ("images", HELP_IMAGES),
    ("media", HELP_MEDIA),
    ("layouts", HELP_LAYOUTS),
    ("show", HELP_SHOW),
    ("comments", HELP_COMMENTS),
    ("guides", HELP_GUIDES),
    ("links", HELP_LINKS),
    ("view", HELP_VIEW),
];

pub(crate) fn help(topic: Option<&str>) -> Result<String, crate::AgentError> {
    let topics = || HELP_TOPICS.iter().map(|(t, _)| *t).collect::<Vec<_>>().join(", ");
    match topic {
        None => Ok(format!("help topics: {}", topics())),
        Some(t) => HELP_TOPICS
            .iter()
            .find(|(name, _)| *name == t)
            .map(|(_, text)| text.to_string())
            .ok_or_else(|| crate::AgentError::new(format!("no help topic '{t}': {}", topics()))),
    }
}

const HELP_SLIDES: &str = r##"Slides.
addSlide {layout?=title-body,at?,title?,subtitle?,body?,images?:[path] (into image placeholders),notes? (string, or paragraphs like text for bold/italic/font),background?,transition?}: like a new Keynote slide, all layout placeholders stay; unfilled ones are empty (prompt in editor, invisible in show/export); title/subtitle/body: false leaves that one out. Fields differ by layout: read lists them in [] — statement [body=statement] (one short sentence), big-fact [subtitle=fact-info body=fact] (body: a number like 75 %), quote [subtitle=attribution body=quote]; a field the layout lacks is an error, except on blank and photo, where title/body add the title-body ones
setSlide {slide,layout?,reapplyLayout?:true|[ids] (placeholders back to layout),background?,notes? (as addSlide),skipped?,indent?:0..5 (slide group, max 1 deeper than previous),collapsed?:bool (fold group),title?,subtitle?,body? (text, or bool: show/remove placeholder; title and body work on any layout, a layout without them gets the title-body ones),images?:[path] (into the slide's image placeholders, in order),slideNumber?:bool,transition?,allSlides?:true (transition/slideNumber on every slide)} (help transitions)
setSlide changes only the given fields.
Outline (Keynote View › Outline, Tab / Shift-Tab on a row; one undo step: «ввод текста» for demoteSlide, «перемещение пунктов» for the rest): demoteSlide {slide}: the slide becomes items of the previous slide's body — its title a top-level item, its body items one level deeper; the slide is removed together with everything else on it (other objects, notes, comments, background, transition, builds), as in Keynote — undo brings it all back (refused if slides are nested under it; a previous slide without a body gets its layout's body). demoteItem {slide,paragraph} (1-based paragraph of the body): one level deeper, at most one deeper than the paragraph above. promoteItem {slide,paragraph,ref?}: one level up; a top-level item becomes a new slide right after (its layout as this slide's, title-body after a title slide), the items below it move to the new slide, its own sub-items one level up. moveItem {slide,paragraph,to?,before?,level?}: drag an item with its sub-items (the paragraphs after it that are deeper) into the body of slide `to` (default: the same slide), before its paragraph `before` (1-based, counted before the move; omitted = at the end); `level` (0 = top) for the item, default its own, at most one deeper than the paragraph above; the sub-items keep their depth under it; a slide without a body gets its layout's body; the last item leaves an empty body; asSlide: true (Keynote: dropped left of the top level) — the item becomes a new slide right after slide `to` (ref? names it), the items of `to` from `before` on move under it, its own sub-items one level up."##;

const HELP_TEXT: &str = r##"Text and style.
text: "line 1\nline 2" (each line a paragraph; leading tabs = list level 0..8) or [{text, level?, style?} | {runs:[{text, style?}], level?, style?}]. Paragraph style applies to the whole paragraph, run style to that run. In the array form "\n" inside text is a line break within the paragraph (Insert › Line Break).
Character: font (family, see fonts), size (pt), bold, italic, underline, strike, color, spacing (letter spacing, pt), weight (100..900, wins over bold), baseline (shift, pt, up>0), caps: none|all|small|title (English title case)|start (every word capitalized), script: none|super|sub, ligatures: default|none|all, outline: true|false|{color?=black,width?=1,dash?} (letter outline over the fill; dash as stroke), textShadow: true|false|{color?=black,opacity?,blur?=1,distance?=5,angle?=45 (0 right, 90 up)}, highlight: color behind the text or "none" (Keynote gear «Дополнительные параметры текста»), charStyle: a theme character style name or "none".
Paragraph: align: left|center|right|justify|auto (numbers right, text left); direction: ltr|rtl|auto (Keynote Reverse Text Direction: rtl = lines, bullet and indents start at the right edge, left/right indents count from the line start/end; align stays physical, Keynote's command also swaps left/right align; auto = by the first letter, Hebrew/Arabic → rtl); lineSpacing (multiplier, or pt with lineRule: exactly|atLeast; multiple = default); spaceBefore, spaceAfter (pt); bullet: "none"|"numbered"|any character|"image" (Keynote Image bullets, first gallery picture)|"image:square|squareWhite|squareGray|ring|ringWhite|diamond"; bulletImage: image file path = Keynote «Custom Image…» bullet (an image bullet starts at bulletSize 80 = % of the font line height); numberFormat: "1."|"(1)"|"1)"|"I."|"(I)"|"I)"|"i."|"(i)"|"i)"|"A."|"(A)"|"A)"|"a."|"(a)"|"a)" (Keynote Numbers type); startAt: first number (0..9999, Keynote «Start at»); tieredNumbers: true = "1.1." style labels from the ancestors (Keynote Tiered numbers); restartNumbering: true = this paragraph starts from startAt again, false = continue from previous (any number key makes the bullet numbered, unnamed ones keep their value); bulletColor: marker color apart from the text ("none" = as the text, Keynote Bullets › color); bulletSize: marker size, % of the text size (100 = same, 10..400); bulletShift: marker raise above the baseline, pt (negative = down); indent (per list level, pt); firstIndent, leftIndent, rightIndent, bulletIndent, textIndent (pt); dropCap (lines, 0 = off). paragraphBorder: "none" | {sides: "top bottom left right" (any) | "all" | "" (empty = no lines), color, width (pt, 1), dash: solid|dash|dot|longDash|roundDot|chalk|brush|calligraphy|dryBrush|pen, offset (pt between text and line, 6), rounded (only with all four)} = Keynote Paragraph Borders (a top or bottom line adds offset + width of space; with a side line, neighbours with the same border join into one box; lines outside the object are cut); paragraphBackground: color | "none" = Keynote paragraph Background (behind the paragraph's lines).
List styles (Keynote «Стили списков», theme-wide; Keynote's 5: Нет, Пункт, Изображение, С буквами, С числами; read lists own ones): listStyle: name in style = that style's bullet, indents, size, color, shift; list keys given beside it or later override it (read shows the name with *). addListStyle {name, object} saves the object's first paragraph list as a new style and applies it; updateListStyle {object, name?=its style} redefines the style from it and drops the object's overrides; renameListStyle {name, to}; deleteListStyle {name, replaceWith} (its paragraphs take replaceWith); Нет can't be renamed or deleted. List keys on text without a style keep the shown style (Нет → Нет*).
Bullets: one turned on where there was none, without your own bulletSize/indent/bulletIndent/textIndent/bulletShift, takes them from the theme list style of its kind (Пункт, Изображение, С числами…); changing a bullet keeps indents you set (size too if the same kind), while indents from the layout give way to the theme list style when the kind changes; yours win.
Layout check: after "ok rev …" edit lists "check: slide N id "name": …" for objects this call added or changed — bullet under 25% of the capital letter height, bullet-to-text gap under 0.3 em, uneven text margins inside a plaque (a filled shape with its own text and the text boxes on it, measured together by the letters: bottom noticeably smaller than top, or top smaller than bottom unless the text is pinned to the top of a taller card with the top margin like the sides; left vs right when all text is centred; reported as "top N pt, bottom M pt"; a shape over 70% of the slide is a background, not a plaque), lines hidden in a shape, letters past the box or the slide edge, text running into another object. Bullets and indents from the theme or a list style are not checked. Checks only warn and change nothing: fix it, or keep it if intended.
Paragraph styles (Keynote «Стили абзацев», theme-wide; Keynote's 13: Заголовок, Заголовок, мелкий, Подзаголовок, Подзаголовок (вариант), Основной текст, Подпись, Цитата, Авторство, Рубрика, Повестка дня, Информационное сообщение, Раздел, Факт; shape text shows Надпись, which is not in the list): paragraphStyle: name in style (object or paragraph) = that style's font and paragraph, the text's own font and paragraph keys are dropped, "none" = the text's theme style; keys given beside it override it (read shows paragraphStyle with *). Text without a name shows its theme style (title Заголовок, body and textBox Основной текст, caption Подпись). addParagraphStyle {object, name?="<its style> 1"} saves the object's first paragraph as a new style after its style and applies it; updateParagraphStyle {object, name?=its style} redefines the style from it (placeholders of that style follow) and drops the object's overrides; renameParagraphStyle {name, to}; deleteParagraphStyle {name, replaceWith?} — replaceWith is required while the style is used.
Character styles (Keynote «Стили символов»): charStyle in style; addCharStyle {object, name?} saves the own font of the object's first run as a new style and applies it to the object's runs; updateCharStyle {object, name?=its first run's style}; renameCharStyle {name, to}; deleteCharStyle {name, replaceWith?="none"} — without a replacement the style is taken off the text.
Style shortcuts (Keynote «Сочетание клавиш» in a style's menu): setStyleShortcut {kind: paragraph|char|list, style, key: "F1".."F8"|"none"}; for kind paragraph, style is a paragraph style name (Заголовок, Основной текст…). A key belongs to one style of any kind: a key held by another style is an error, take it off there first. Renaming a style keeps its key, deleting drops it. read shows them as style shortcuts.
Box (whole object only): valign: top|middle|bottom; autofit: none|shrink|grow; autoWidth: true — width follows the text (as a new Keynote text box; setting a frame width turns it off); columns (1..16), columnGap (pt); insets: pt for all sides or [top,right,bottom,left] (addText boxes start at 4, as in Keynote).
Theme sizes by role (pt, 1920x1080): title 96, subtitle 48, body 44, label 32 (shape and table text), caption 24; color is the theme text color everywhere, also on dark fills.
update {object, style} restyles the object's main text: only the given fields change, runs that differ from the first run in that field (a smaller note, a bold accent) keep theirs; color paints all the text, run colors included (Keynote: select all and recolor). update {object, text} replaces the text and keeps its look: each paragraph takes the paragraph style and first-run style of the old paragraph with the same number (extra ones — of the last); style given in the new text wins.
replaceFont {from:{font,weight?=400,italic?}, to:{font,weight?,italic?}}: every text run in slides and layouts with exactly that face gets the new one; other faces of the family stay. fonts {doc} lists the faces in use.
replaceColor {from: color, to: color}: that color becomes the new one everywhere — text runs (their final color, also one coming from the theme), fills and gradient stops, image tints, strokes, shadows, table lines and alternating rows, slide, layout and theme backgrounds. Without alpha in from, any transparency of that color matches and each place keeps its own; alpha in to sets it. Untouched: object and table style presets, the theme palette, FadeThroughColor transitions. Text whose color came from the theme gets an explicit color.
replaceText {find,with,matchCase?=false,wholeWords?=false}: like Find & Replace › Replace All: every match on slides (text, shapes, tables, groups, object titles and captions) and in presenter notes; the replacement keeps the style of the run where the match starts. A match stays within one paragraph. No match is an error."##;
const HELP_SHAPES: &str = r##"Shapes and object look.
My Shapes (the app's own library, shared by all documents; shapes {category:"Мои фигуры"} lists it; changes apply after the edit succeeds, not undoable): addMyShape {slide,shape (its name),frame? (default: saved size, mid-slide),name?,rotation?,opacity?}; saveMyShape {object,name?} (shapes only); renameMyShape {shape,name}; deleteMyShape {shape}.
shape: rectangle | roundedRectangle | ellipse | triangle | rightTriangle | diamond | polygon | star | arrow | doubleArrow | quoteBubble | callout | line | arrowLine | curve | elbow | a name from the shapes tool (Keynote's Shape window), or an object {type, name, category (type library: a shapes-tool name; category when the name repeats), cornerRadius (roundedRectangle, pt, default 15 like Keynote), sides (polygon, 3+, default 5), points (star, 3+, default 5), innerRatio (star, 0..1, default 0.38), arrowStart, arrowEnd (line, arrowLine, curve: true = arrow), startHead, endHead (line ends like Keynote: none, arrow, circle, diamond, openArrow, barbedArrow, square, openSquare, openCircle, invertedArrow, bar; wins over arrowStart/arrowEnd), bend (line/curve: pt the middle moves sideways, + is up; 0 makes it straight), d (type path: SVG path in 0..1 units of the frame; an open path — no Z — takes startHead/endHead too), or instead of d nodes: [[x, y], [x, y, "round"], …] in 0..1 units (-10..10 allowed, at least two) with closed: true|false — like Keynote's point editing: plain points are sharp corners, "round" ones get Keynote's smooth curve from their neighbours}.
Lines run through the middle of the frame, left to right (rotation turns them); frame [x,y,w] or height 0 puts the line exactly at y (read shows a 40pt box around it). Default stroke is the text color, no fill.
Elbow line (Keynote «Углом»): right-angle path between opposite corners of its frame; free one goes down then right. {type:"elbow", startRight, startBottom (start corner; end is the opposite one), vertical (first and last segments vertical, default true), middle (0..1: where it turns, share of the way along the first direction, default 1; a connected one defaults to 0.5), via ([x, y] pt: a connected one goes round both objects through this point with the fewest right-angle segments, like Keynote's green handle; default 50 pt left of and below the slide centre on a 960 pt slide; giving middle instead keeps the plain three-segment path)}. read shows "elbow" or "elbow(via x y)".
Line styles (Keynote «Стили линии»): on a line or an open pen path, preset N picks a style tile: tiles 1..6 are solid 1 pt lines in accent1..6 (styles only; a new line is still 2 pt in the text color), then the document's own; addLineStyle {object} saves that line's stroke (color, width, dash), shadow, reflection and line ends (startHead, endHead) as the next style; applying it sets those ends too. Kept in the document and in the theme switch; updateLineStyle {preset, object} redefines an own style in place from a line (Keynote «Вновь определить стиль из выбранного»); deleteLineStyle {preset} removes an own style. read lists them as "lines 6 Keynote + N own" (after deleteStyle/redefineStyle on a Keynote style: "N theme + M own").
Style grids (the style tiles of a shape, text box, image or line, Keynote's tile menu): addStyle {object} saves the object's look as a new own style at the end of its grid (shapes and text boxes: fill, stroke, shadow, reflection, text color). redefineStyle {object, preset} makes style N of that object's grid look like the object; deleteStyle {object, preset} removes style N. Both work on the theme's styles too, like Keynote; own styles survive a theme switch, theme styles come from the new theme. A layout placeholder (title, body) uses the shape grid.
Connection line: addShape line/curve/elbow with connect:[from, to] (two objects of the slide, no frame needed) — its ends sit on the objects' edges and follow them when they move; update connect:null makes it a plain line (a connection line keeps its middle bend handle, a plain one has none, like Keynote); connectOffset:[start, end] (pt, Keynote «Сдвиг») keeps the ends that far from the objects. A free connection line (Keynote «Соединительная …» with nothing selected): shape {type:"line", connector:true} — it has the middle handle and keeps its connectOffset until it is connected, like Keynote; a connection line let go of its objects stays one. read shows "connects A → B" or "connector" (and "offset s e").
Any object (update): rotation (degrees, clockwise), opacity 0..1, flipH, flipV, lockAspect, locked, name, shadow: true|"none"|{kind?: drop|contact|curved (Keynote «Тень», «Контактная тень», «Искривленная тень»; a new kind starts from Keynote's numbers), color?, opacity? 0..1, angle? (degrees, 270 = down), distance?, blur? (not for curved), perspective? (contact, degrees), curve? (curved, -1 concave..1 convex), x?, y?} (pt; true = Keynote's «Тень»: blur 5, distance 2, 50 %, 270°), reflection: 0..1|"none", preset: N (1-based tile of the object's style grid: the theme's styles, then the document's own; a layout placeholder uses the shape grid; read shows the counts, they change after addStyle/redefineStyle/deleteStyle; applied first, explicit fields win).
Images: description (alt text), stroke, crop: {left,top,right,bottom} fractions of the image cut off (negative = empty margin, image smaller than its frame) or "none". addImage fit with a full frame: cover (default, crops), contain, stretch.
Layers: arrange to front|back|forward|backward or a layer number N, as {"to": 1} (0 = bottom). Groups: group {objects, ref}, ungroup {objects:[group]}.
Combine shapes (Keynote «Объединить», «Пересечение», «Вычесть», «Исключить»): combineShapes {objects, combine: unite|intersect|subtract|exclude} — closed shapes of one slide become one path shape: the bottom one (by layer) keeps its id and style (shapes with text inside do not combine, as in Keynote), the others are deleted; subtract = the bottom minus the others; the frame fits the new outline, rotation 0. breakApart {object} (Keynote «Разъединить»): a shape of separate parts becomes one shape per part, same style. resetHandles {objects} (Keynote «Сбросить манипуляторы текста и объекта»): shapes with handles (rounded corner, star points, arrow head…) become plain outlines of the same look in the same frame. toggleLineType {objects} (Keynote «Переключить тип линии»): a connection line flips elbow → straight, straight or curved → elbow through its middle.
Align (Arrange › Align): align {objects, slide?, edge: left|center|right|top|middle|bottom} — objects on one slide line up on that edge of their common bounding box; one object aligns to the slide (edge center = centered horizontally, middle = vertically).
Distribute (Arrange › Distribute): distribute {objects, slide?, axis: horizontal|vertical} — 3+ objects; the span from the leftmost (topmost) edge to the farthest right (bottom) edge stays, objects are laid out in it in order of their left (top) edge with equal gaps (sizes kept), so an object that sticks out may move. align and distribute use unrotated frames and work only on top-level objects of a slide (not inside groups).
fitHeight {objects|object,slide?,padding?,mode?}: height = laid-out text + insets (padding sets both), top stays, groups ok; mode:"max": all as tall as the tallest text on their slide (card rows). It measures the unrotated frame: on a rotated box the height is set as if it were not rotated."##;
const HELP_FILL: &str = r##"Colors and fills.
Color: "#rrggbb" or "#rrggbbaa", or theme names accent1..6, text, background, plus white, black, transparent. Theme names follow the theme only at the moment of the edit. Accents differ per theme (some are light): check text contrast on fills with snapshot.
fill: color | "none" | {gradient:[color | {color, offset 0..1, midpoint? 0..1 (where the two colors are mixed half and half, as a share of the way to the next stop; default 0.5)}], angle (degrees, default 90) | radial: true (centre to corners, no angle)} | {image: file path, fit: cover|contain|stretch|original (own size, centred)|tile, scale? (percent, for original and tile), tint? (color laid over the image, e.g. "#0000ff80")}. Applies to shapes, text boxes, table cells, slide and layout backgrounds (setSlide background; null resets a slide to the layout background). Backgrounds only: {dynamic: preset, speed? 0..100 (0 stands still), colors?: [color, …], plus knobs of the preset's kind} — Keynote's moving background.
Dynamic kinds and knobs: blur — angle, scale 0.1..10; mountains — height, peaks 0..10, motion -100..100 (only presets that have it; sign = direction); waves — amplitude, wavelength 0..10, background color; flow — complexity, frequency 0..10; drops — complexity, pattern 0..10.
Presets (kind): rainbow, pink, peach (blur); blueMountains, whiteMountains, greenMountains, purpleMountains, greyLandscape, orangeMountains, violetMountains (mountains); greenWaves, orangeWaves, greyWaves, colorWaves (waves); blue, seaBlue (flow); greenDrops, pinkDrops (drops).
stroke: color | "none" | {color, width (pt), dash: solid|dash|dot|longDash|roundDot or a Keynote brush chalk|brush|calligraphy|dryBrush|pen (in PowerPoint a brush is a solid line)}. On tables it is the border."##;
const HELP_BUILDS: &str = r##"Builds (object animations) — setBuilds {slide, builds:[...]} replaces the slide's whole list, in play order.
Each build: {object, effect, phase?, trigger?: click (default)|withPrevious|afterPrevious, delay? (ms, for with/afterPrevious), duration? (ms), byParagraph?: true (text appears paragraph by paragraph) | "groups" (a point with its subpoints) | "highlighted" (point by point, earlier points dim), byTable?: rows|columns|cells (a table appears row by row, column by column or cell by cell), byChart?: background|series|sets|seriesElements|setElements (a chart: axes and grid first, then all data, series by series, set by set, or element by element) | segments (a pie or donut slice by slice), range?: [first, last] (only these steps, 1-based; the rest stays visible), text?: object (default)|word|character (text appears word by word or letter by letter), textDelay? (ms between units; without it units spread over the duration)}.
in/out effects (phase in default, or out): appear, dissolve, scale, expand, drop, twirl, fadeAndScale, iris, pivot, blur, bounceIn, spin, compress, squish, flash, scaleBig, orbital, moveIn / wipe / fadeAndMove / skid / driftAndScale / flyIn / swoosh / drift + direction (flyIn, swoosh, drift and sparkle default to right; flyIn flies text by letters; orbital whirls all letters around the text centre; drift passes across the slide and leaves the object hidden); moveIn bounce? (default true: overshoots its place and settles back); direction: left|right|up|down.
blinds + direction (default left: strips turn to face you; text by letters); mirror + direction (default right), bounce? (default true: the object turns from its mirrored back and rocks to rest); cube + direction (default right), bounce? (default true: a cube face turns in from the side); spinAndScale + clockwise? (default true; text by letters, 2.5 s by default); lineDraw (lines, pen paths and shapes only, 2 s by default) + direction (startToEnd|endToStart|fromCenter for lines/open paths; clockwise|counterClockwise for shapes), includeEndpoints? (default true), ease? (none|in|out|inOut, default inOut).
text effects (always letter by letter, text ignored; only for text boxes and shapes with text): keyboard + order?: forward (default)|backward, cursor? (default true); shimmer; sparkle + direction (default right).
action effects (phase action, set automatically): move + path:[[dx,dy],...] from the start point, curved?, alignToPath?; rotate + degrees (cw>0); resize + percent; opacity + opacity 0..1; emphasis: pulse|blink|bounce|flip|jiggle|pop (on an object already visible; it does not make it appear). Actions take ease: none|in|out|inOut.
media playback builds (phase set automatically): startMovie (in) / stopMovie (out) for video; startAudio (in) / stopAudio (out) for audio. They trigger or stop playback without hiding the object.
An object may have several builds (in, actions, out)."##;
const HELP_TRANSITIONS: &str = r##"Transitions between slides — setSlide {slide, transition} or addSlide {transition}; setSlide {transition, allSlides:true} puts it on every slide.
A slide's transition plays when the show leaves it for the next slide, as in Keynote; on the last slide only with loopShow. Going back plays no transition.
transition: null (none) | effect name | {effect, direction?, color?, bounce?, inward?, motion?, duration? (ms; default as in Keynote, per effect: zoom 500, push/iris/reveal/wipe 750, switch/revolve/fall/magicMove/blinds/pageFlip/flop/swoosh/mosaic/colorPlanes 1000, swing/revolvingDoor 2000, others 1500), delay? (ms: advance automatically after this delay; omitted = on click)}.
effects: dissolve, push, moveIn, reveal, wipe, cube, flip, fadeAndMove (+ direction left|right|up|down), revolve (+ direction topLeft|topRight|bottomLeft|bottomRight: the corner the new slide swings in on, default topLeft), zoom, iris, swing, fall, drop, twirl, switch, swap, droplet, fadeThroughColor (+ color); clothesline (+ direction left|right, default left: Keynote «Справа налево»); grid (+ direction left|right|up|down, default right: the new slide comes from the left); blinds (+ direction left|right|up|down, default left: left/right — vertical slats, up/down — horizontal); twist (+ direction left|right, default right: Keynote «Слева направо»; tilt? 1..10, default 3.3: Keynote «Наклон», higher — the far edge lags more); doors; pageFlip (+ direction left|right|up|down, default left: the bottom right corner curls first); revolvingDoor (+ direction left|right, default left: the new slide comes in from the left, Keynote «Справа налево»); flop (+ direction left|right|up|down: where a half of the slide folds over, default down: the top half folds down onto the bottom); reflection (+ direction left|right, default left: seen from inside a box, the new wall comes from the left); swoosh (+ direction left|center|right, default left: the new slide flies in from far away, tumbling); mosaic (+ direction left|right|up|down, default left: 8×5 tiles flip in a wave to reveal the next slide); colorPlanes (+ direction left|right|up|down, default right: additive RGB color planes separate and flip 180° to reveal the next slide); confetti gravity? (default false: pieces float apart; true: they fall); cube, flip and revolvingDoor bounce? (default true: the turn overshoots and settles back); zoom motion? up|down|in|out (default up) and bounce? (default false); iris inward? (default false: the new slide opens as a circle from the centre; true: the old slide closes into the centre); magicMove — objects shared with the next slide (same id, same content or same placeholder; duplicate the slide and move/resize them) glide into place; fadeUnmatched:false — unmatched objects switch instantly instead of fading; matching:word|character — same words or letters of text glide to their new places, the rest fade."##;
const HELP_MEDIA: &str = r##"Video and audio on slides (like Keynote Movie and Audio tabs).
Formats playable in macOS WebView: video MP4 (H.264), MOV, M4V; audio MP3, M4A, AAC, WAV.
addVideo {slide, path, frame? ([x,y,w] keeps aspect), poster?: image path, posterTimeMs?, volume?: 0..1, startOnClick?: bool (default true), playAcrossSlides?: bool, repeat?: none|loop|loopBackAndForth, trimStartMs?, trimEndMs?, stroke?, description?, name?, rotation?, opacity?, ref?}
addWebVideo {slide, url (YouTube or Vimeo URL only), frame? ([x,y,w] keeps aspect), webTitle?, webAuthor?, loadOnClick?: bool (default true), poster?: image path|"none", fetchPoster?: bool (default false), stroke?, description?, name?, rotation?, opacity?, ref?}
addLiveVideo {slide, frame? ([x,y,w] keeps mask aspect), sourceName?, deviceId?, scale?: 1..4 (default 1), mask?: 16:9|4:3|2:3|square|circle|custom (default 16:9), cornerRadius?: 0..500 (pt, default 0), background?: fill|"none", stroke?, preset?, description?, name?, rotation?, opacity?, ref?}
addAudio {slide, path, frame? ([x,y] or [x,y,w,h]), volume?: 0..1, startOnClick?: bool (default true), playAcrossSlides?: bool, repeat?: none|loop|loopBackAndForth, trimStartMs?, trimEndMs?, description?, name?, ref?}
addGallery {slide, images?: [path | {path, description?, caption?}], frame? ([x,y,w] keeps 1731:609; default like Keynote: 1731×609 centred, top at 215 on 1920×1080), captionPerImage?: bool (default true: each image has its own caption; false: one caption for all), transition?: "none"|"appear"|"dissolve"|"fadeAndMove"|"moveIn"|{type, durationMs?: 100..60000 (default 500), direction?: "left"|"right" (default "left": right-to-left), travelDistance?: 0..100 (%, default 100, fadeAndMove only)} (default "appear"), title?, caption?, name?, rotation?, opacity?, ref?} — Image Gallery: one object, one image shown at a time (fills the frame, cropped), the caption under it; dots and arrows only in the editor.
update on a gallery: addImages: [path | {path, description?, caption?}] (appended, the last becomes current), removeImage: N, moveImage: [from, to], current: N (shown image), captionPerImage: bool, transition: as in addGallery (null resets to default "appear"), imageCaption: {image: N, text: string|null}, imageDescription: {image: N, text} (alt); image numbers start at 1. caption/title/description/rotation/opacity work as usual (caption and description apply to the shown image).
update on a video, webVideo, liveVideo or audio object: video (replace movie file), audio (replace audio file), url (replace YouTube/Vimeo URL on webVideo), webTitle (string|null on webVideo), webAuthor (string|null on webVideo), loadOnClick (bool on webVideo), sourceName (string on liveVideo), deviceId (string|null on liveVideo), scale (1..4 on liveVideo), mask (16:9|4:3|2:3|square|circle|custom on liveVideo), cornerRadius (0..500 on liveVideo), background (fill|"none" on liveVideo), poster (image path|"none"), posterTimeMs (updates poster frame), volume (0..1), startOnClick (bool), playAcrossSlides (bool), repeat (none|loop|loopBackAndForth), trimStartMs (ms), trimEndMs (ms|null), description (alt); video, webVideo and liveVideo also accept stroke, preset (movie styles), shadow, reflection, title, caption, rotation, flipH, flipV, lockAspect."##;
const HELP_IMAGES: &str = r##"Images (addImage, replaceImage, and update on an image object).
Files: PNG, JPEG, GIF, WebP, SVG as they are; TIFF becomes PNG; HEIC (JPEG or PNG) and PDF (first page, PNG with 3× pixels, original size in points) are converted on macOS.
addImage {slide, path, frame? ([x,y,w] keeps aspect), fit?, description?, name?} — adds an image to the slide.
replaceImage {object, path, slide?, description?} — into an image placeholder or instead of an image: same frame, cover crop.
image: path — replace the file; frame, crop and style stay.
Image styles: preset 1..6 are the theme's six Keynote styles (each theme has its own set, like Keynote; «Простая белая»: none, reflection, shadow, black line, white line with shadow, white frame); addImageStyle {object} saves that image's stroke, shadow and reflection as the next style (7, 8, …), kept in the document and in the theme switch; updateImageStyle {preset, object} redefines an own style in place from an image (Keynote «Вновь определить стиль из выбранного»); deleteImageStyle {preset} removes an own style. read lists them as "images 6 Keynote + N own" (after deleteStyle/redefineStyle on a Keynote style: "N theme + M own").
adjustments: {exposure, contrast, saturation, temperature, tint: -1..1; highlights, shadows, sharpness, denoise, blackLevel, whiteLevel: 0..1} | "none" (reset).
enhance: true — auto levels, shadows and saturation.
instantAlpha: [{x, y (0..1 of the image), tolerance?: 0..1, everywhere?: bool}] — make that color transparent; "none" removes it.
removeBackground: true — Remove Background (macOS 14+): the subject stays, the rest becomes transparent; the original file is kept, read shows "backgroundRemoved"; false — Reset Background.
maskShape: shape (as in update shape, not a line) — Mask with Shape: the image shows only inside that shape fitted to the frame, the stroke follows it; crop still positions the image; "none" — rectangular mask.
title: text | {text, position: top|bottom} | "none" — line above (or below) the object, also on shapes. caption: text | "none" — line below it."##;

const HELP_TABLES: &str = r##"Tables.
copyStyle (Format › Copy/Paste Style): from object id to id|[ids] — fill, stroke, shadow, reflection, text color (not the bullet color); from {object, cell:[row,col]} to {object, cells?:[[row,col]] (default all)} — cell fill, font style and alignment, text kept. Text style (copy while typing): from {object, text:[paragraph, offset]} (the letter before offset, the first one at 0; 0-based, in characters) to {object, text:[paragraph, start, end]} — that stretch takes the whole font look and character style, or to {object, paragraphs:[i]} — they take the paragraph style.
addTable {slide, rows:[["a","b"],["c","d"]], frame?, header?: true|false|row count, columns?: [widths], style?, preset?: N (theme table style, 1-based; default 1 — like the Table button in Keynote, with a thick line under the header row)} — rows split the frame height evenly.
Keynote Table-button kinds (headerColumns, footer — via update): headers = header:true + headerColumns:1; basic = header:true; plain = no header (default); sums = header:true + headerColumns:1 + footer:1 (footer row stays empty, no formulas).
update {object, ...}: cells:[{row, col (0-based grid position; a cell covered by a merged one addresses that merged cell), text? (the row grows to fit it), fill?, style?, colSpan?, rowSpan? (Merge Cells: that many cells to the right/below become one; texts kept as in Keynote: cells of a row joined by tabs, one paragraph per row, left-aligned; colSpan:1 + rowSpan:1 = Unmerge, text stays top-left)}]; columns:[widths]; rowHeights:[heights]; distributeRows / distributeColumns: true | [first, last] (0-based) — these rows or columns share their total size evenly (Format › Table › Distribute); toText: true turns the table into a text box in its place (cells joined by tabs, one paragraph per row; Format › Table › Convert to Text); header: N; sortRows: {column, descending?} sorts body rows (not header/footer) by that column, whole rows move: numbers before text, blanks last (Sort Ascending/Descending; refused if body cells are merged vertically); moveRows / moveColumns: {from, count?: 1, to} moves whole rows or columns (with size, look and formulas) to before row/column to (numbered before the move; to = row count puts them last), like dragging a row number or column letter in Keynote; they stay within the header, body or footer and must not cut merged cells; formula references here and in other tables follow the cells; Row and column arrow menus (within one update they run after insertRow/deleteRow/insertColumn/deleteColumn, header and sortRows, so their row and column numbers refer to the table as already changed by those): copyCells: {from: [row, col, rowEnd, colEnd], to: [row, col], cut?, matchStyle?} copies a block of cells with their look (cut empties the source; matchStyle keeps the look of the cells it lands on; the table grows if the block runs past the edge); clearCells: [row, col, rowEnd, colEnd] empties text and look (Clear All); wrapCells: {cells: [row, col, rowEnd, colEnd], wrap} turns word wrap on or off; autofill: {cells: [row, col, rowEnd, colEnd], down: N | right: N} drags the yellow fill dot N rows down or columns right (not past the edge): one source cell copies numbers and dates, counts up a trailing number in text, continues weekdays and months, moves formula references without $; several cells continue their step or repeat; the look travels too; fitColumns / fitRows: true | [first, last] sizes columns or rows to their text (rows may shrink); addHeaderRowAbove: row (the first body row, right under the headers) adds an empty header row above it; convertToHeaderRow: row (the first body row; not a footer row or inside a vertically merged cell) makes it a header row in place; addHeaderRowBelow: row (a header row) adds an empty header row under it (at most 5 header rows); a new header row is one text line tall and the other rows shrink, so the table keeps its height, as in Keynote; insertRow: index (before it; row count appends); deleteRow: index; insertColumn / deleteColumn the same; style restyles every cell; stroke sets the gridline stroke. The frame follows the table size.
extractRows / extractColumns: {object, from, count?: 1, at?: [x, y] | into?: table, to?, ref?} pulls whole rows or columns (0-based, not all of them, not cutting merged cells) out into a new table, like dragging a row number or column letter off the table in Keynote: same column widths (row heights), look, header and footer roles; the new table goes on top of the slide's objects at at (its top-left) or, without at, 24 pt under the table in line with where the rows/columns were; formula references inside the moved part follow it, references between the two tables become #REF!. With into (another table on the slide) they are dropped into that table before its row/column to (default: at the end), as when releasing them over it in Keynote: they keep their look and height (width), the receiving table grows empty cells to fit them, and ref points to it. Tables can't be rotated or flipped (as in Keynote); a rotated table from an older file keeps its angle until update sets rotation: 0.
Table look (update): preset: N (theme table styles, 1-based; resets cell fills and borders); headerColumns: N (0..5, fewer than the columns); footer: N (last rows); gridlines: true|false|{horizontal, vertical (body), headerRows, headerColumns, footer}; outline: stroke|"none" (around the table); titleInOutline: bool; alternatingRows: color|"none"; look: {bodyFill, headerFill, headerColumnFill, footerFill, headerText, bodyText: color|"none", separator: stroke|"none" (line between headers/footer and body)}.
cellStyle (update): {rows?, cols?, fill?, style?, borders?, format?, highlights?, wrap?} or a list of them — style many cells in one edit (select a row, column, range or the whole table in Keynote); rows/cols: index | [first, last] (0-based, inclusive) | "all" (default) | "header" | "body" | "footer" (rows only), counted on the grid — a merged cell touched by the range is styled whole; texts are kept, rows grow to fit a bigger font. Borders of one cell do not change its neighbor along the shared edge. Example: cellStyle:[{rows:"header", fill:"#1F3A5F", style:{color:"#FFFFFF", bold:true, align:"center"}}, {cols:[1,3], rows:"body", style:{align:"right"}}].
Cells also take: format: "auto"|"text"|"checkbox"|"stars"|{type: number (decimals?, thousands?) | currency (symbol and decimals default to the document region currency, e.g. "₽" and 2; thousands=true) | percent (decimals?) | fraction (denominator: 2,4,8,10,16,100, or 9/99/999 = up to 1/2/3 digits) | scientific (decimals=2) | slider | stepper (min=0, max=100, step=1, decimals?) | popupMenu (items: [string], startBlank=false) | dateTime (date: none|short|numeric|medium|long=long, time: none|short|medium=none; text like 2026-11-28 14:30 or 28.11.2026) | duration (style: compact|short|full=short, largest?, smallest?: weeks|days|hours|minutes|seconds — no range means by value; text like 1:30:00, 1ч 30м, 90 мин, a bare number is in the smallest unit or minutes) | custom (name="Пользовательский формат", kind: number|text=number, tokens: in order — "integer" {thousands=true, digits=1 min digits}, "decimals" {places=2, zeros=false keeps trailing zeros}, {type:"scale", unit: thousands|millions|billions|trillions} divides and prints K/M/B/T, {type:"currency", symbol}, "space", "cellText" (text kind), {type:"literal", text}; a bare name is a token with defaults)} — the typed text stays, the cell shows it formatted (Russian notation: 1 500,50); borders: "default"|{top, right, bottom, left, all: stroke|"none"|"default"}; highlights: "none"|[{if: = | != | > | >= | < | <= (value) | between | notBetween (from, to) | textIs | textIsNot | startsWith | endsWith | contains | notContains (text) | blank | notBlank, fill?, textColor?, bold?, italic?}] — the first matching rule restyles the cell; wrap: false = no line wrap in the cell (default true).
Formulas: a cell text starting with "=" is a formula; the cell shows its result (format and highlights apply to the result), read shows "=A2*B2 → 30". References A1, $A$1, ranges A1:C3 (0-based row/col in ops, but A1 = first row and column here); a cell of another table on the same slide — "Name::B2", "Name::A1:B3", where Name is the table title or "Таблица N" by order on the slide (read shows it after "table"); + - * / ^ %, & joins text, comparisons = <> < > <= >=; numbers with "," or "." decimals; arguments split by ";" (or ","). Functions — about 270, English (Excel) or Russian (Keynote) names, in Keynote sections: numbers (RAND СЛЧИС, RANDBETWEEN СЛУЧМЕЖДУ, SUM СУММ, SUMIF СУММЕСЛИ, ROUND ОКРУГЛ, SUBTOTAL ПОДЫТОГ…), statistics (AVERAGE СРЗНАЧ, COUNT СЧЕТ, COUNTIF СЧЕТЕСЛИ, MEDIAN, STDEV, PERCENTILE, CORREL, NORMDIST, TTEST…), logic (IF ЕСЛИ, IFS ЕСЛИМН, SWITCH ПЕРЕКЛЮЧ, IFERROR ЕСЛИОШИБКА, AND, OR, NOT, ISBLANK ЕПУСТО…), text (CONCATENATE СЦЕПИТЬ, TEXTJOIN СОЕДТЕКСТ, LEFT ЛЕВСИМВ, MID ПСТР, FIND НАЙТИ, SUBSTITUTE ПОДСТАВИТЬ, VALUE ЗНАЧЕН, REGEX РЕГВЫРАЖЕН, COUNTMATCHES СЧЕТСООТВ, REGEX.EXTRACT РЕГВЫРАЖЕН.ИЗВЛЕЧ…), date and time (TODAY СЕГОДНЯ, NOW ТДАТА, DAYS360 ДНЕЙ360, YEARFRAC ДОЛЯГОДА, DATE ДАТА, TIME ВРЕМЯ, DATEVALUE ДАТАЗНАЧ, YEAR ГОД, EDATE ДАТАМЕС, DATEDIF РАЗНДАТ, NETWORKDAYS ЧИСТРАБДНИ, WORKDAY РАБДЕНЬ…), durations (DURATION ДЛИТ, DUR2HOURS ДЛИТ.В.ЧАС…), trigonometry (SIN, COS, DEGREES ГРАДУСЫ…), engineering (DEC2BIN ДЕС.В.ДВ, HEX2DEC ШЕСТН.В.ДЕС, BITAND БИТИ, ERF ФОШ, BESSELJ БЕССЕЛЬ.J, BESSELY БЕССЕЛЬ.Y…), finance (PMT ППЛАТ, PV ПС, FV БС, NPER КПЕР, RATE СТАВКА, NPV ЧПС, IRR ВНДОХ, XIRR НЕРЕГ.ВНДОХ, SLN АПЛ, DDB ДДОБ…), lookup (OFFSET СМЕЩ, INDIRECT ДВССЫЛ, TRANSPOSE ТРАНСП, VLOOKUP ВПР, HLOOKUP ГПР, INDEX ИНДЕКС, MATCH ПОИСКПОЗ, XLOOKUP ПОИСКВСТРОКЕ, LOOKUP ПРОСМОТР, CHOOSE ВЫБОР, ROW СТРОКА, COLUMN СТОЛБЕЦ, ADDRESS АДРЕС, FORMULATEXT ТЕКСТФОРМУЛЫ…); TRUE/FALSE. Dates show as "29.11.2026" (with time "29.11.2026 14:30"), durations as "1нед 2д 3ч"; date − date is a duration, date ± number adds days. TODAY, NOW, RAND and RANDBETWEEN take the moment the document was opened: they hold while it is open and change on the next open. Not supported: regex inside other functions, bond functions; STOCK АКЦИЯ and STOCKH АКЦИЯП take quotes from the internet (open chart data, no keys; the last values are kept in the document): while loading the cell is an error "загружается" — read again a moment later; without internet the error says so; prices are money in the stock currency, change % (3) a percent, volume (8) with thousands; attributes as in Keynote: 0 close, 1 name, 2 change, 4 open, 5 high, 6 low, 11/12 52-week high/low, 19 currency, 22 exchange, 24 last close, 25 symbol; market cap (7), dividend yield (9), average price (10), average volume (15), beta (16), dividend (20), EPS (21) and P/E (23) are not in the open data — error; STOCKH: only trading days, a weekend or future date is an error. Text and blanks in ranges are skipped. A broken formula, division by zero or a circular reference is an error: the cell shows a red warning sign, read shows "=1/0 → Ошибка (reason)".
Language & region (Keynote «Язык и регион», whole document): setLocale {language:"system" (default, the computer's)|en|de|fr|zh-Hans|… (read shows it unless system), region?:"US"|"AT"|…}: numbers, dates and text sorting in tables and charts follow it; undoable."##;
const HELP_CHARTS: &str = r##"Charts (flat kinds of Keynote).
addChart {slide, kind: column|bar|line|area|pie|donut|stackedColumn|stackedBar|stackedArea|scatter|bubble|mixed|twoAxis (default column), categories: [labels], series: [{name, values: [number|null per category], x?: [number|null] (scatter, bubble: X of each point; default 1, 2, 3…), sizes?: [number|null] (bubble: area of each bubble; default all equal)}], frame?, colors?: [color], colorSet?: 1–6 (addChart: colors of page N of the toolbar Chart window, one per series, pie and donut per slice — 1 theme chart colors, 2 shades of the first, 3 greens, 4 warm, 5 purples, 6 greys; colors wins), legend?: bool (default false for every kind, like a new Keynote chart), look?: {border?, font?, bold?, italic?, fontWeight? (100–900; null theme default), fontScale? (0.25–4), cornerRadius? (0–1, of half a bar), outerCornersOnly?, barGap?, setGap? (share of bar width; default 0.1, 0.4), background?: color|none, stroke?, bubbleSize?: area|diameter (bubble; default area), negativeBubbles? (bubble: show sizes below 0 as outlines)}, axes?: {value?: {title?, labels?, gridlines?, axisLine?, min?, max?, steps?, decimals?, thousands?, prefix?, suffix?, showMin?, minorSteps? (1–10), minorGridlines?, scale?: linear|logarithmic, format?: number|currency|percent|fraction|scientific, negativeParens?, labelAngle?, ticks?, grid?, minorGrid?, referenceLines?: [{kind: average|median|minimum|maximum|custom (each once except custom), name?, showName? (default true), showValue?, value (custom only), stroke?, shadow?}] (whole list; null clears)}, category?: {title?, labels?, gridlines?, axisLine?, seriesNames?, labelMode?: auto|all|last, labelAngle?, ticks?, grid?}; labelAngle: horizontal|leftVertical|leftDiagonal|rightDiagonal|rightVertical, ticks: none|inside|center|outside, grid: {style?: solid|dash|roundDash, color?, width?, shadow?}} (null resets a number or title), valueLabels?: outside|inside|center|bottom|none (Keynote «Снаружи», «Сверху», «По середине», «Снизу»; Keynote default inside) or one per series (also series[i].labels), valueLabelFormat?: number|currency|percent|fraction|scientific, valueLabelNumber?: {decimals? (0–10; null auto), thousands? (default true), negativeParens?, prefix?, suffix?, autofit? (default true: shrink numbers wider than the bar)}, trendLines?: linear|logarithmic|polynomial|power|exponential|movingAverage|none, trendOptions?: {name? (label; null removes), order? (2–6, polynomial), period? (points, movingAverage), equation?, rSquared?, color? (null series color), width? (0.25–24; null default)}, errorBars?: both|positive|negative|none, seriesKind?: column|line|area (mixed, twoAxis; default first line, rest column), seriesAxis?: primary|secondary (twoAxis: left Y1 or right Y2; default first primary, rest secondary), errorOptions?: {use?: fixed|percent|standardDeviation|standardError (default fixed), amount? (default 10), autofit?}, symbol?: none|circle|triangle|triangleDown|square|diamond|cross|plus (cross, plus — scatter only; scatter default circle; line, area default none, drawn hollow), symbolSize? (1–100; null auto), connect?: straight|curved (line, scatter; line default straight; scatter also none), lineWidth? (0.25–24; null default), xErrorBars?, xErrorOptions?: {use?, amount?} (like errorBars); scatter, bubble: nameLabels? (series name at each point; valueLabels show Y, at bubbles the size) — each one value or one per series; pie, donut: segments?: {names? (category name), values?, format?: number|currency|percent|fraction|scientific (percent = share of the total), number?: {like valueLabelNumber}, labelDistance? (30–200, % of radius; default 67), explode? (0–100, % of radius), rotation? (0–360°, counterclockwise), leader?: {show? (default true), kind?: straight|angled, color?, width? (default 0.5), dash?: solid|dash|dot|longDash|roundDot, start?, end? (line ends)} (leader lines to labels outside the pie), labelFontScale? (0.15–4; null use look.fontScale)} (null — no labels; a new pie shows white percents inside the slices like Keynote), name?, ref?} — without data: Keynote's sample (2 series × 4 months; pie, donut: 1 series × 6 months, square frame in the middle). Axis labels and legend sit outside the frame, like Keynote.
update {object, kind?, categories?, series?, colors?: [color]|"none" (theme accents), legend?, seriesIn?: rows|columns (data window switch: swaps categories and series, like Keynote)}. colors go per series; pie/donut: per slice. Pie and donut show the first series by category."##;
const HELP_LAYOUTS: &str = r##"Slide layouts (master slides). Ids title, title-photo, title-photo-alt, title-body, bullets, title-bullets-photo, title-bullets-video-small, title-bullets-video-large, section, title-only, agenda, statement, big-fact, quote, photo-3up, photo, blank exist in every theme (Keynote «Basic White» set); read lists each with its fields in [] (title, subtitle, body=meaning where it is not a slide title or bullets, images): statement — body is one short centred sentence; big-fact — body the fact (a number), subtitle what it means; quote — body the quote, subtitle who said it; title — body author and date.
addLayout {name, from?: layout to copy, at?, ref?} — with ref, "$ref" or "layout:$ref" names it later in the call.
Edit a layout like a slide: addText/addShape/addImage/addTable/update/deleteObjects/arrange/align/group with slide:"layout:ID"; setSlide {slide:"layout:ID", background?, title?, body?, slideNumber?} (bool: show or remove that placeholder). Slides on that layout follow, except what was changed on the slide itself.
setLayout {layout, name?, to? (position, 1-based)}; deleteLayout {layout, replacement} moves its slides to replacement. setSlide {slide, layout} switches a slide's layout. read {slides:["layout:ID"]} shows a layout's objects."##;
const HELP_COMMENTS: &str = r##"Slide comments (sticky notes, as in Keynote; not shown in the slideshow or exports). read lists them as: comment ID object|[x,y] "author" "text".
addComment {slide, text, object? (sticks to its top-left corner), at?: [x,y] (slide point, default the slide centre), author? (default "Агент")}.
updateComment {comment, text}; deleteComment {comment}.
setAuthorColor {color, author? (default "Агент")} — Keynote View › Comments › Author Color: the colour of that author's stickies (yellow, green, blue, pink, purple, turquoise, orange, red, brown, blueGray; yellow by default); one undo step. read lists non-yellow authors as `comment colors:`.
setView {commentsHidden: bool} hides or shows all comments (not undoable)."##;

const HELP_GUIDES: &str = r##"Own guides, as in Keynote (pulled from the rulers; objects snap to them; not shown in the slideshow or exports). Slide: number, id, or "layout:ID" for the layout's guides. read lists them as: guides: h281 v483.5 (h — horizontal line at y, v — vertical at x, in order).
addGuide {slide, axis: horizontal|vertical, position (pt from the top edge for horizontal, the left edge for vertical)}.
moveGuide {slide, guide (1-based, as in read), position}; removeGuide {slide, guide}; clearGuides {slide} («Очистить все направляющие на слайде»).
setView {guidesHidden?: bool, layoutGuidesShown?: bool} — View › Guides › Hide Guides / Show Guides on Slide Layout (not undoable)."##;

const HELP_VIEW: &str = r##"Document window view (Keynote View menu) — setView, only the given fields change; not undoable. read prints it on the "view" line.
navigatorWidth?: 140..302 | null (default), navigatorHidden?: bool ("Slide Only").
zoom?: 25..400 (%) | "fit"; notesShown?: bool, notesHeight?: 40..2000 | null; objectListShown?: bool; commentsHidden?: bool; guidesHidden?: bool, layoutGuidesShown?: bool.
lightTable?: bool — "Light Table": a grid of slide thumbnails instead of the navigator and slide; false returns to the navigator or "Slide Only" (navigatorHidden).
lightTableScale?: 50..200 (%) | null (100) — thumbnail size on the light table; skippedHidden?: bool — light table "Hide skipped slides".
outline?: bool — "Outline": a column of slide titles and bullet points (title and body placeholders) instead of the thumbnails; edit that text with update {object, text}. Turning it on turns lightTable off and vice versa; navigatorHidden: true collapses the column ("Slide Only").
outlineWidth?: 271..460 | null (default) — width of the outline column."##;

const HELP_SHOW: &str = r##"Slideshow settings — setShow, only the given fields change.
autoplay (start the show when the file opens), loop, restartAfterIdle (seconds, null = off), kind: normal | linksOnly | selfPlaying (+ transitionDelay, buildDelay in ms; defaults 3000 and 1000).
Soundtrack (music for the whole show): soundtrack: off | once | loop, volume 0..1, soundtrackFiles: [paths to MP3/M4A/WAV/AIFF] replaces the song list ([] clears).
setSize {width, height}: slide size in points (1920x1080 default; 1024x768 for 4:3); like Keynote, the theme gets layouts of the new size and all slide content scales ×k around the centre. setTitle {title}: document title. setTheme {theme}: a theme id from read. setColors {colors: {name: color | null}}: the document palette — after gold:"#F5B83D" the name gold works in any color field (fill, stroke, style.color, cellStyle, ...); null removes a name; a name becomes its color when used, so redefining gold later does not repaint objects; a color may refer only to names already defined; read lists them as colors:; the palette stays when the theme changes.
Password: tool set_password. File type (one file or package): set_file_type. Files: save_document, export (pdf with withNotes, pptx), import (pptx)."##;

const HELP_LINKS: &str = r##"Object links (Keynote Format > Add Link): a click on the object in the slideshow follows the link.
setLink {objects,slide?,to}: to = next|previous|first|last|lastViewed|endShow | {slide} | {url} (web page) | {email,subject?} | {phone} | "none" (removes). Locked objects are refused, as in Keynote. read shows: link …"##;
