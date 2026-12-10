# Архитектура MyKeynote

Ядро на Rust — единственный источник правды. Окно (Tauri + React) и агентский
пульт только читают документ и шлют ядру команды. Картинку слайда везде рисует
один и тот же код.

```
            ┌───────────── mk-core: Workspace ─────────────┐
 окно ──────┤ execute(Command) → Session (отмена/повтор)   ├──► события WorkspaceEvent
 агент ─────┤ open / save (.mykey через mk-format)         │      ├─► окно (Tauri event)
 импорт ────┤                                              │      └─► агентский пульт
            └──────────────────────────────────────────────┘
 mk-render: Presentation + Slide → Scene → SVG (окно, показ) / PNG (агент) / PDF (экспорт)
```

## Модули

| Путь | Что внутри |
|---|---|
| `crates/model` (`mk-model`) | Типы документа: презентация, слайды, объекты, тема, макеты, анимации (только данные), медиа, каскад стилей текста |
| `crates/themes` (`mk-themes`) | Встроенные темы, макеты, новая презентация |
| `crates/core` (`mk-core`) | Команды, применение, история, рабочее пространство, события |
| `crates/format` (`mk-format`) | Файл `.mykey` |
| `crates/render` (`mk-render`) | Вёрстка текста, сцена, SVG, PNG |
| `crates/interop` (`mk-interop`) | Экспорт PDF, PPTX, картинок и видео; импорт PPTX и Keynote |
| `crates/agent` (`mk-agent`) | MCP-сервер, снимок слайда |
| `crates/cli` (`mykeynote-cli`, команда `mykeynote`) | Команда для терминала |
| `app/src-tauri` (`mykeynote-app`, файл приложения `mykeynote-app`) | Окно: мост к ядру, меню, протокол картинок, окна показа |
| `app/src` | Интерфейс (React, TypeScript, zustand) |
| `assets/fonts/Inter` | Встроенный шрифт Inter (лицензия OFL) |

## Модель документа (`mk-model`)

- `Document { presentation, media }`. `Presentation { title, slideSize, theme, slides }`, размер слайда по умолчанию 1920×1080 точек.
- `Slide { id, layout, background?, objects, notes, transition?, builds, skipped }`. Объекты лежат снизу вверх: последний рисуется сверху.
- `SlideObject { id, name?, frame, opacity, locked, shadow?, placeholder?, content }`. Рамка — левый верхний угол, размер и поворот по часовой вокруг центра.
- Содержимое: `text` (форматированный текст), `shape` (фигура, может содержать текст), `image`, `table`.
- Текст: абзацы → куски с `CharStyle`. Все поля стиля необязательны. Итоговый стиль собирает `TextStyleCascade`: тема → роль текста → объект → абзац → кусок. Его же должны использовать экспорт и импорт.
- Тема: палитра, фон, стили текста по ролям, макеты. Id макетов одинаковы во всех темах: `title`, `title-photo`, `title-photo-alt`, `title-body`, `bullets`, `title-bullets-photo`, `title-bullets-video-small`, `title-bullets-video-large`, `section`, `title-only`, `agenda`, `statement`, `big-fact`, `quote`, `photo-3up`, `photo`, `blank` (набор «Базовой белой» Keynote). В макетах с фото и видео — заполнители-картинки (`media`): пустой — серый прямоугольник, картинка встаёт в его рамку командой `ReplaceImage`. Поэтому смена темы не ломает слайды.
- Анимации пока только данные: `Transition` у слайда, `Build` у объектов.
- Медиа: id файла — SHA-256 содержимого. Одинаковые картинки хранятся один раз.
- Id: `s_…` слайд, `o_…` объект, `b_…` появление объекта. Создаёт тот, кто добавляет объект: окно или агент.
- JSON: поля camelCase, варианты перечислений — с полем `"type"`, цвета — `"#rrggbb"` или `"#rrggbbaa"`.
- Типы для TypeScript генерирует ts-rs в `app/src/bindings` при `cargo test`: в каждом из `mk-model`, `mk-core`, `mk-interop`, `mk-render` один тест `export_bindings` со списком типов. Файлы пишутся целиком через переименование (`mk_model::ts_bindings`), поэтому параллельные прогоны не оставляют пустых или недописанных. Новый тип для фронтенда — добавить в этот список. Руками эти файлы не правят, а после изменения типов коммитят заново.

## Контракт: команды ядра (`mk-core`)

Любое изменение документа — `Command`. Его шлёт окно (`doc_execute`), агент и импорт:

| Команда | Что делает |
|---|---|
| `setTitle`, `setSlideSize`, `setTheme` | Документ |
| `insertSlide { index?, layout }` | Новый слайд из макета (с заполнителями) |
| `addSlide { slide, index? }` | Готовый слайд (вставка, импорт, агент) |
| `duplicateSlides`, `deleteSlides`, `moveSlides { slides, toIndex }` | Слайды |
| `setSlideLayout`, `setSlideBackground`, `setNotes`, `setTransition`, `setBuilds`, `setSlideSkipped` | Свойства слайда |
| `setGuides { slide, guides }` | Свои направляющие слайда; на `layout:ID` в `editLayout` — направляющие макета |
| `insertObjects { slide, objects, index? }`, `updateObjects`, `setObjectFrames`, `deleteObjects`, `moveObjects { toIndex }` | Объекты |
| `batch { label, commands }` | Несколько команд — один шаг отмены. Применяется всё или ничего |

Правила:
- `Workspace::execute(doc, cmd, ExecOptions { origin, coalesceKey? })` → `CommandResult { revision, createdSlides, createdObjects }` или `CoreError { code, message }`.
- Неверная команда не меняет документ: нет слайда или объекта, повтор id, неверный индекс, ссылка на отсутствующий медиафайл.
- Отмена и повтор: `undo` / `redo`. История общая для окна и агента, до 500 шагов.
- Склейка правок: команды с одинаковым `coalesceKey` подряд — один шаг отмены. Так делают перетаскивание и ввод текста. Склейку закрывает `seal_coalescing` (`doc_seal`): например, когда отпустили мышь.
- `origin`: `user` — окно, `agent` — пульт, `system` — служебное. Происхождение приходит в событии: окно может подсветить правку агента.
- Новая команда добавляется в `crates/core/src/command.rs` и `apply.rs` вместе с тестом. Других путей изменения документа нет: и окно, и агент, и импорт идут через команды.

## Контракт: события

`Workspace::subscribe(fn(&WorkspaceEvent))`. Слушатель вызывается после изменения, когда документ уже не заблокирован: внутри можно читать документ.

| Событие | Когда |
|---|---|
| `documentChanged { doc, revision, origin, change, history, dirty }` | После команды, отмены, повтора |
| `documentOpened { doc, origin, path? }` | Открыт или создан документ |
| `documentSaved { doc, origin, path }` | Сохранён |
| `documentClosed { doc }` | Закрыт |
| `mediaAdded { doc, media }` | Добавлена картинка |

`change` (`ChangeSummary`) говорит, что перерисовать:
- `documentChanged` — тема, размер или название, перерисовать всё;
- `slideOrderChanged`;
- `changedSlides`;
- `removedSlides`.

В окно события приходят как событие Tauri `workspace-event` (`app/src/core/events.ts`).

## Контракт: файл `.mykey`

ZIP-архив:

```
mimetype                 "application/x-mykeynote", первым и без сжатия
manifest.json            { format: "mykeynote", schemaVersion, generator, media: [MediaInfo] }
presentation.json        Presentation (JSON модели)
media/<sha256>.<ext>     только картинки, на которые есть ссылки
```

- Сохранение атомарное: сначала временный файл рядом, потом переименование. Сбой не портит прежний файл.
- `schemaVersion` = `mk_model::SCHEMA_VERSION`. Файл новее программы не открывается: ошибка `NewerVersion`. Старые версии поднимает `migrate()` в `mk-format`.
- Изменение формата: поднять `SCHEMA_VERSION`, добавить шаг в `migrate()` и тест на старый файл.

## Контракт: отрисовка (`mk-render`)

Одна цепочка для всех выводов:

```
slide_scene(presentation, slide, fonts, SceneOptions { hiddenObjects }) → Scene
  Scene { size, fonts: [SceneFont { family, data, index, weight }], nodes }
  Node = Group { object?, paragraph?, transform, opacity, clip?, shadow?, children }
       | Path { path, fill?, stroke? } | Image { media, x, y, w, h, fit }
       | Glyphs { font, size, color, text, glyphs: [{ id, x, y, advance, textRange }] }
```

- Порядок узлов:
  1. фон — первый `Path` на весь слайд;
  2. украшения макета;
  3. объекты слайда.
- У каждого объекта своя группа с `object` = id. У каждого абзаца текста — вложенная группа с `paragraph` = номер. По ним показ анимирует появление объектов и абзацев.
- Текст раскладывается один раз здесь, библиотекой cosmic-text: перенос строк, выравнивание, маркеры списков, автоуменьшение кегля. Координаты глифов — точки базовой линии в системе объекта, от левого верхнего угла рамки. Поэтому перенос и положение букв совпадают во всех выводах.
- Выводы:
  - `scene_to_svg` — окно, миниатюры, показ. Буквы — контурами глифов: картинка не зависит от шрифтов браузера. Атрибуты `data-object-id` и `data-paragraph` помогают редактору находить объекты.
  - `rasterize_png` — снимок для агента: тот же SVG через resvg.
  - PDF — из той же `Scene`. Глифы пишутся настоящим текстом, шрифт встраивается из `Scene::fonts` библиотекой krilla. Текст в PDF можно выделять и искать.
- Шрифты: `FontLibrary::with_system_fonts()` в приложении, `bundled_only()` в тестах. Нет нужного шрифта — подставляется встроенный Inter.
- `measure_text(theme, content, width, fonts)` — высота текста. Нужна редактору для автоподбора рамки.

**Почему так.** Рисовать HTML-текстом в окне, а PDF и PNG отдельным движком — получить разный перенос строк в каждом выводе. С одной вёрсткой в Rust и одной сценой окно, показ, PDF и снимок агента совпадают до точки. За это платим тем, что текст в окне — картинка из контуров. Редактор на время ввода прячет объект (`hiddenObjects`) и показывает поверх своё поле ввода. Готовый текст снова рисует ядро.

## Окно: Tauri (`app/src-tauri`)

- Одно `AppState { workspace, fonts }` на процесс. События ядра уходят в окна как `workspace-event`.
- Каждая открытая презентация — в своём окне `editor-N` (`index.html?doc=<id>`), как в Keynote (`src/windows/`). Окно появляется на `documentOpened` (окно, агент, импорт) и убирается на `documentClosed`. Закрытие окна и ⌘Q при несохранённых правках спрашивают «Сохранить / Не сохранять / Отменить». Пункт меню получает только окно в фокусе.
- Команды Tauri разведены по областям префиксом имени. `lib.rs` отдаёт команду обработчику области по префиксу:

| Префикс | Файл | Область |
|---|---|---|
| `doc_*`, `render_*`, `fonts_*` | `src/core_commands.rs` | документ, отрисовка, шрифты |
| `editor_*` | `src/editor/` | редактор |
| `show_*` | `src/show/` | показ |
| `agent_*` | `src/agent/` | пульт агента |
| `window_*` | `src/windows/` | окна редактора |

  Новая команда регистрируется в `handler()` своей папки. Службы (например, MCP-сервер) запускаются в её `setup()`. `lib.rs` при этом не правится.
- Меню описано в `src/menu.rs`. Пункт шлёт событие `menu` с id, а обработчик каждая область регистрирует у себя: `registerMenuHandler(id, fn)`.
- Картинки документа отдаёт протокол `mkmedia://localhost/<doc>/<media>`. Ядро ставит эти адреса в SVG окна.
- Окна показа: тот же фронтенд с `?view=show` или `?view=presenter`. Права окон `show-*` и `presenter-*` уже в `capabilities/default.json`.

## Интерфейс (`app/src`)

| Путь | Что |
|---|---|
| `main.tsx` | Выбор вида, подключение меню и событий |
| `core/` | `api.ts` (команды ядра), `store.ts` (документ и SVG слайдов), `events.ts`, `menu.ts`, `files.ts`, `SlideSvg.tsx`, `sync.ts` |
| `bindings/` | Типы из Rust (генерируются) |
| `editor/` | Главное окно редактора |
| `show/` | Показ и режим докладчика |
| `interop/` | Экспорт и импорт: меню и диалоги |
| `styles.css` | Общие стили окна; стили областей лежат в их папках |

- Окно ничего не меняет у себя: шлёт `core.execute(...)` и перерисовывается по событию. Правка агента появляется в окне так же, как своя.
- `main.tsx` вызывает `registerEditorMenu`, `registerShowMenu`, `registerInteropMenu` и рендерит `EditorWindow` / `ShowWindow`. Содержимое этих функций и компонентов лежит в папках своих областей.

## Зависимости и общие файлы

- `Cargo.toml` (корень): внешние зависимости объявлены один раз в `[workspace.dependencies]`, крейты подключают их у себя. Новая зависимость — строка там.
- `Cargo.lock`, `app/pnpm-lock.yaml`: руками не правятся. При конфликте слияния взять любую сторону и пересобрать (`cargo metadata` / `pnpm install`).
- `app/package.json`: пакеты добавлять через `pnpm add`.
- Новое поле модели или новая команда — правка в `mk-model` / `mk-core` с тестом. После неё меняются `app/src/bindings`, их надо закоммитить.

## Тесты и запуск

- Ядро: `cargo test -p mk-model -p mk-themes -p mk-core -p mk-format -p mk-render`. Заодно обновляет `app/src/bindings`.
- Интерфейс: `cd app && pnpm test` (vitest), `pnpm typecheck`.
- Окно: `cd app && pnpm tauri dev`. Сборка: `pnpm tauri build`.
