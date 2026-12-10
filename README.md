# MyKeynote

Редактор презентаций для macOS в духе Apple Keynote, которым удобно управлять и человеку, и ИИ-агенту.

> Независимый проект. Он не связан с Apple и не одобрен ею. Keynote — товарный знак Apple Inc. Все картинки и тексты в репозитории сделаны для этого проекта.

## Что умеет

- Слайды, макеты, темы, текст, фигуры, картинки, таблицы с формулами, диаграммы.
- Анимации объектов и переходы между слайдами, показ на весь экран и режим докладчика.
- Экспорт в PDF, PPTX, картинки и видео. Импорт PPTX и файлов Keynote (`.key`).
- Свой формат файла `.mykey`.
- Пульт для ИИ-агентов: агент правит презентацию через MCP или командой `mykeynote`, снимает слайды картинками, экспортирует. Подробности в [docs/AGENT.md](docs/AGENT.md).

## Как устроен

- `crates/*` — ядро на Rust: модель документа, команды с отменой, отрисовка, импорт и экспорт, пульт агента.
- `app/src-tauri` — оболочка на Tauri.
- `app` — интерфейс на React и TypeScript.

Подробнее: [docs/SPEC.md](docs/SPEC.md), [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Как собрать и запустить

Нужны macOS, Rust (stable), Node.js и pnpm.

```bash
# тесты ядра (заодно создают типы для интерфейса)
cargo test --workspace --locked

# интерфейс
cd app
pnpm install --frozen-lockfile
pnpm exec tsc --noEmit
pnpm exec vitest run

# запуск в режиме разработки
pnpm tauri dev

# сборка приложения MyKeynote.app
pnpm tauri build
```

## Подключение ИИ-агента

Команда `mykeynote` лежит внутри приложения. Поставить её в `~/.local/bin`:

```bash
scripts/install-cli.sh                       # приложение в /Applications
scripts/install-cli.sh /путь/к/MyKeynote.app
```

Подключить агента (создаёт папку с настройками MCP для Claude Code и Codex):

```bash
mykeynote install-agent
```

Инструкция для агентов по работе с приложением: [skills/mykeynote/SKILL.md](skills/mykeynote/SKILL.md).

## Лицензия

[MIT](LICENSE). Сторонние лицензии: [docs/THIRD_PARTY_LICENSES.md](docs/THIRD_PARTY_LICENSES.md), шрифт Inter — SIL OFL (`assets/fonts/Inter/OFL.txt`).
