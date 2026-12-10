#!/bin/bash
# Рисует graph.png — плитку клетчатой бумаги 300×300 (клетка 30 px, крупная клетка 150 px).
# Нужен ImageMagick 7. Запуск: ./graph.sh [путь] (по умолчанию graph.png рядом).
set -e
out=${1:-"$(dirname "$0")/graph.png"}
cmd=(magick -size 300x300 xc:'#fbfbf6' -stroke '#d3e2ef' -strokewidth 1)
for i in 0 30 60 90 120 150 180 210 240 270; do
  cmd+=(-draw "line $i,0 $i,299" -draw "line 0,$i 299,$i")
done
cmd+=(-stroke '#abc8e0' -strokewidth 2 -draw "line 0,0 0,299" -draw "line 150,0 150,299" -draw "line 0,0 299,0" -draw "line 0,150 299,150" -colors 16 "PNG8:$out")
"${cmd[@]}"
