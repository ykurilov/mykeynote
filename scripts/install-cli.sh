#!/bin/sh
# Ставит команду `mykeynote` в PATH: ссылка ~/.local/bin/mykeynote на команду
# внутри MyKeynote.app. После обновления приложения ссылка остаётся верной.
#   scripts/install-cli.sh [путь к MyKeynote.app]   (по умолчанию /Applications/MyKeynote.app)
# Другая папка для ссылки — переменная MYKEYNOTE_BIN_DIR.
set -eu
app="${1:-/Applications/MyKeynote.app}"
bin="$app/Contents/MacOS/mykeynote"
if [ ! -x "$bin" ]; then
  echo "нет $bin: соберите приложение (cd app && pnpm tauri build) или передайте путь к MyKeynote.app" >&2
  exit 1
fi
# Скачанное приложение macOS помечает карантином. Подпись у сборки своя (adhoc),
# и с такой меткой macOS держит запуск бесконечно: окно не открывается,
# команда висит. Метку снимаем; не вышло — говорим, как снять.
if xattr -p com.apple.quarantine "$app" >/dev/null 2>&1; then
  if xattr -dr com.apple.quarantine "$app" 2>/dev/null && ! xattr -p com.apple.quarantine "$app" >/dev/null 2>&1; then
    echo "снята метка карантина macOS с $app"
  else
    echo "на $app метка карантина macOS: приложение и команда не запустятся. Снимите её: xattr -dr com.apple.quarantine \"$app\"" >&2
    exit 1
  fi
fi
dest="${MYKEYNOTE_BIN_DIR:-$HOME/.local/bin}"
mkdir -p "$dest"
ln -sfn "$bin" "$dest/mykeynote"
"$dest/mykeynote" tools >/dev/null
echo "mykeynote → $bin"
case ":$PATH:" in
  *":$dest:"*) ;;
  *) echo "папки $dest нет в PATH: добавьте её, например export PATH=\"$dest:\$PATH\" в ~/.zshrc" ;;
esac
