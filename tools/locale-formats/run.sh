#!/bin/bash
# Пересобрать crates/model/src/locale_formats.rs и locale_currency_signs.rs из замера форматов этого Mac.
# Запускать на macOS; версия macOS попадает в шапку таблицы.
set -euo pipefail
cd "$(dirname "$0")"; OUT=../../crates/model/src/locale_formats.rs; W=$(mktemp -d)
swiftc -O fmt.swift -o "$W/fmt" && swiftc -O cur.swift -o "$W/cur" && swiftc -O signs.swift -o "$W/signs" && swiftc -O placement.swift -o "$W/placement"
"$W/fmt" langs.txt regions.txt "$W/fmt.json"
"$W/cur" regions.txt > "$W/cur.txt"
python3 formats.py "$W/fmt.json" "$OUT" "$W/cur.txt" "$(sw_vers -productVersion)"
"$W/signs" langs.txt regions.txt > "$W/signs.txt"
"$W/placement" langs.txt regions.txt > "$W/placement.txt"
python3 signs.py "$W/signs.txt" ../../crates/model/src/locale_currency_signs.rs "$(sw_vers -productVersion)" "$W/placement.txt"
rm -rf "$W"; echo "готово: $OUT"
