---
name: mykeynote
description: Create and edit presentations in MyKeynote (.mykey files) through its MCP server or the mykeynote command — slides, layouts, text, images, tables, shapes, animations, transitions, notes, snapshots, PDF and PPTX export, PPTX import. Use when asked to make, change, check or export a MyKeynote presentation or slide deck.
---

# MyKeynote

MyKeynote is a presentation app for macOS. An agent drives it through tools: the same edits a person makes in the window.

## Connect

The command is `mykeynote` (installed to `~/.local/bin`; inside the app it is `MyKeynote.app/Contents/MacOS/mykeynote`). Check with `mykeynote tools`.

Connect MCP only in the project folder, never in global settings:

- Claude Code: `.mcp.json` → `{"mcpServers":{"mykeynote":{"type":"stdio","command":"mykeynote","args":["mcp"]}}}`
- Codex: `.codex/config.toml` → `[mcp_servers.mykeynote]` with `command = "mykeynote"` and `args = ["mcp"]`

If `mykeynote` is not on the agent's PATH, use the full path `~/.local/bin/mykeynote` (expanded). A new MCP server is picked up when the agent session starts; without restarting, use the terminal command — it has the same tools: `mykeynote <tool> [JSON] [--key value] [--file deck.mykey]`. A `--key` value is read as JSON when it parses, so arrays and objects go in quotes: `--slides '[2,3]'`. Long arguments: one JSON object from a file, `mykeynote edit --file deck.mykey - < ops.json` (the file holds `{"ops": [...]}`).

## Modes

- App running: edits appear live in its window and share its undo history.
- App closed: work on a file. In MCP, `open_document`/`new_document` keep it in memory until `save_document`. In the terminal, `--file deck.mykey` opens, runs and saves on every command, so `rev` counts from 0 in each command.

## Work loop

1. `list_documents`, then `open_document`, `new_document {path}` or `import {path, saveAs}`. A new presentation already has one title slide: fill it with `setSlide`.
2. `read` — themes, layouts and their ids, slides, objects with ids and frames. Read before editing existing slides. In a long deck, first `find {query}` the slides you need (text, notes, tables, alt; `regex: true` for patterns), then `read` and `snapshot` only those slides.
3. `edit {ops}` — many ops in one call; one undo step; all or nothing. On error nothing changed, and the message names the op and how to fix it. After `ok rev …` the reply may list `check: …` lines: a layout problem in what you just added or changed (bullet too small or too close to the text, uneven text margins inside a plaque — top vs bottom, left vs right for centred text, all text on the plaque together; a shape over 70% of the slide counts as background, hidden lines, text past its box or the slide edge, text running into another object), with numbers. They only warn: fix it, or keep it if intended. A bullet turned on without your own size and indents takes them from the theme list style.
4. `snapshot` — look at the slides you changed; fix overlaps, overflow, contrast and size. Placeholder text that does not fit is shrunk: `read` shows `shrunk to N%`; when the text looks small, shorten it or pick a layout with a wider box. Theme accents may be light, and theme text in shapes and tables is small (32 pt): set `style` where it matters.
5. `save_document` (a new presentation: with `path`, otherwise it stays an unnamed draft), then `export` to `.pdf` (`withNotes` optional) or `.pptx`.
6. To present (app running only): `play` — start, move, pause, stop; it reports the slide on screen.

## Contracts

- Points from the top-left; default slide 1920×1080; `frame: [x, y, w, h]`.
- Slides: number from 1, id, or `"layout:ID"` to edit a layout. Placeholders: `title`, `subtitle`, `body` with `slide`.
- Objects: id, a unique `name`, or `title`/`subtitle`/`body` with `slide`. `ref: "n"` on a creating op; `"$n"` later in the same call.
- Text: a string, one line per paragraph, leading tabs for list levels.
- Photos: `images` in `addSlide`/`setSlide` fill the layout's image placeholders in order. An empty image placeholder shows the theme's sample photo: fill it or pick a layout without one.
- The `edit` description lists every op and field; `help {topic}` (text, shapes, fill, builds, transitions, tables, layouts, show) has the details; in the terminal `mykeynote help tables`, and `mykeynote <tool> --help` shows one tool. `fonts` lists font families.
- `new_document`, `save_document` and `import` replace an existing file only with `overwrite: true`; `export` and `snapshot` replace their outputs. `close_document` refuses unsaved changes and an edited unnamed draft (closing deletes it) without `discard: true`.
