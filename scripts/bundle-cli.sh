#!/bin/sh
# Шаг сборки MyKeynote.app (beforeBundleCommand в tauri.conf.json): собирает
# команду `mykeynote` и кладёт её в app/src-tauri/binaries/. Оттуда бандлер
# Tauri копирует её в MyKeynote.app/Contents/MacOS/mykeynote.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
cargo build --release -p mykeynote-cli
target_dir=$(cargo metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')
mkdir -p app/src-tauri/binaries
cp "$target_dir/release/mykeynote" app/src-tauri/binaries/mykeynote
echo "mykeynote → app/src-tauri/binaries/mykeynote"
