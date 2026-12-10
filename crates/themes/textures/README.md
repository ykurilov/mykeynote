# Картинки встроенных тем

Все картинки в этой папке сделаны для MyKeynote. Чужих снимков и картинок здесь нет.

## Фактуры фонов

- Модель: Seedream 5.5 (`bytedance:seedream@5.5`) через Runware, скрипт `generate.py` из skill `image-generation-apis`.
- Дата: 2026-12-04.
- Запрос: `--aspect 16:9 --resolution 2k --format JPG`.
- Сжатие: `magick <файл> -resize 1600x900^ -gravity center -extent 1600x900 -strip -sampling-factor 4:2:0 -quality 62`.

| Файл | Тема | Точный промпт |
|---|---|---|
| `parchment.jpg` | Пергамент | Aged parchment paper surface, warm cream and light honey tones, soft mottled stains, faint fibers, slightly darker toward the edges. Seamless-looking flat top-down texture photo filling the whole frame, evenly lit, no objects, no text, no letters, no logos, no frame, no vignette, low contrast, calm and uniform so text placed on top stays readable. |
| `fresco.jpg` | Ренессанс (полоса под фото) | Faded Italian Renaissance fresco plaster wall, warm ochre and pale terracotta pigment, soft brush patina, hairline cracks, very light overall so dark text is readable. Seamless-looking flat top-down texture photo filling the whole frame, evenly lit, no objects, no text, no letters, no logos, no frame, no vignette, low contrast, calm and uniform so text placed on top stays readable. |
| `linen.jpg` | Марокко | Deep navy blue woven linen book cloth, fine visible crosshatch weave, slight natural slubs, dark and even. Seamless-looking flat top-down texture photo filling the whole frame, evenly lit, no objects, no text, no letters, no logos, no frame, no vignette, low contrast, calm and uniform so text placed on top stays readable. |
| `marble.jpg` | Мрамор (паспарту фото) | Polished white Carrara marble slab, very soft pale grey veins, mostly white, bright and clean. Seamless-looking flat top-down texture photo filling the whole frame, evenly lit, no objects, no text, no letters, no logos, no frame, no vignette, low contrast, calm and uniform so text placed on top stays readable. |
| `concrete.jpg` | Бетон | Smooth light grey architectural concrete wall, fine pores, soft tonal clouds, mid-light grey. Seamless-looking flat top-down texture photo filling the whole frame, evenly lit, no objects, no text, no letters, no logos, no frame, no vignette, low contrast, calm and uniform so text placed on top stays readable. |
| `chalkboard.jpg` | Классная доска | Dark green-black school slate chalkboard, faint erased chalk dust smudges, matte. Seamless-looking flat top-down texture photo filling the whole frame, evenly lit, no objects, no text, no letters, no logos, no frame, no vignette, low contrast, calm and uniform so text placed on top stays readable. |
| `leather.jpg` | Кожаный переплет | Rich dark brown full-grain leather book cover, fine natural pebble grain, subtle warm sheen, dark and even. Seamless-looking flat top-down texture photo filling the whole frame, evenly lit, no objects, no text, no letters, no logos, no frame, no vignette, low contrast, calm and uniform so text placed on top stays readable. |
| `sketch.jpg` | Эскиз | White heavy cold-press drawing paper from a sketchbook, fine tooth grain, almost white with the faintest warm tint. Seamless-looking flat top-down texture photo filling the whole frame, evenly lit, no objects, no text, no letters, no logos, no frame, no vignette, low contrast, calm and uniform so text placed on top stays readable. |
| `washi.jpg` | Киото (кайма фото) | Japanese washi paper, pale ivory with long soft kozo fibers embedded, very light and delicate. Seamless-looking flat top-down texture photo filling the whole frame, evenly lit, no objects, no text, no letters, no logos, no frame, no vignette, low contrast, calm and uniform so text placed on top stays readable. |
| `felt.jpg` | Ворсистое полотно | Dense wool felt fabric, muted dusty teal color, soft fuzzy fibers, matte and even. Seamless-looking flat top-down texture photo filling the whole frame, evenly lit, no objects, no text, no letters, no logos, no frame, no vignette, low contrast, calm and uniform so text placed on top stays readable. |
| `burlap.jpg` | Типография | Natural jute burlap canvas, light warm beige, coarse but even weave seen up close. Seamless-looking flat top-down texture photo filling the whole frame, evenly lit, no objects, no text, no letters, no logos, no frame, no vignette, low contrast, calm and uniform so text placed on top stays readable. |

### `graph.png`

Плитка клетчатой бумаги 300×300 для темы «Клетчатая бумага». Нарисована программой, без нейросети: скрипт [`graph.sh`](graph.sh), ImageMagick 7, 2026-12-04.

## Фото тем (`photos/`)

Фото на титульном слайде тем: фон или картинка в рамке. Сюжет придуман для роли и настроения темы.

- Модель: Seedream 5.5 (`bytedance:seedream@5.5`) через Runware, скрипт `generate.py` из skill `image-generation-apis`.
- Дата: 2026-12-04.
- Запрос: `--model seedream --width 1344 --height 756 --format JPG`.
- Сжатие: `magick <файл> -resize 1280x720^ -gravity center -extent 1280x720 -strip -sampling-factor 4:2:0 -quality 58`. Чёрно-белые (`editorial`, `improv`, `photo-portfolio`) — ещё и `-colorspace Gray`. Светлое фото `salon` ещё и осветлено: `-level 0%,76%`.

| Файл | Seed | Точный промпт |
|---|---|---|
| `photos/salon.jpg` | 460300569 | Minimal still life photograph for a calm light presentation background: a single white ceramic vase and a folded linen cloth on a pale grey table against a pale grey wall, soft diffused daylight, lots of empty space in the lower half, airy, muted light grey tones, no text. |
| `photos/portfolio.jpg` | 19538373 | Architectural detail photograph: sharp afternoon shadow of a window frame and a leafy plant falling on a clean white plaster wall, minimal, bright, calm, neutral tones, no text. |
| `photos/photo-review.jpg` | 2141357428 | Dramatic landscape photograph for a dark title background: rocky sea coast at dusk under heavy storm clouds, waves breaking on black rocks, moody blue-grey light, wide composition with darker sky at the top, no text. |
| `photos/multicolor.jpg` | 29191621 | Energetic lifestyle photograph with a strong cyan colour cast: a group of young friends laughing and jumping on a city rooftop against the sky, motion and joy, bright cyan and turquoise tones, wide composition, no text. |
| `photos/showcase.jpg` | 199921368 | Bright high-key photograph: a dancer in a white outfit mid-leap on the right third against a smooth bright turquoise painted wall, even soft daylight, light airy turquoise background, large empty bright space on the left, no text. |
| `photos/academic.jpg` | 345189464 | Background photograph in deep blue: calm deep blue ocean seen from just below the surface, soft light rays and tiny bubbles, dark navy at the bottom, serene and focused mood, no text, no animals. |
| `photos/feature-story.jpg` | 677863071 | Cinematic night photograph: a lone lighthouse on a cliff at blue hour, deep navy sky with first stars, calm sea, cool blue tones, dark lower third, no text. |
| `photos/fashion-album.jpg` | 714957022 | Moody low-key portrait photograph: a woman in a dark wool coat turning away into soft shadow, dark charcoal background, film grain, elegant and quiet, no text. |
| `photos/classic.jpg` | 1547576456 | Muted grey-toned photograph: an old library reading room with tall wooden shelves and long tables, soft window light, desaturated warm grey palette, calm and scholarly, no text. |
| `photos/editorial.jpg` | 594580393 | Black and white street photograph: a bicycle leaning against an old stone wall in a narrow cobbled lane, strong contrast, documentary style, no text. |
| `photos/paper.jpg` | 698293044 | Soft pastel photograph: early morning beach with sand dunes and dry grass, pale sky, gentle sea in the distance, warm cream and soft blue tones, quiet and fresh, no text. |
| `photos/technical.jpg` | 610712821 | Dark technical close-up photograph: brass gears and springs of an open mechanical watch movement on black, precise rim light, near-black background, no text, no logos. |
| `photos/project.jpg` | 76872217 | Dark workspace photograph: an architect's desk at night with rolled blueprints, a ruler, a compass and a desk lamp casting a warm pool of light, dark slate tones, no text. |
| `photos/graph-paper.jpg` | 349037005 | Bright top-down photograph: an open sketchbook with pencil drawings of simple shapes, coloured pencils and an eraser on a light grey desk, clean, creative, no readable text. |
| `photos/chalkboard.jpg` | 1054950586 | Warm classroom photograph: a folded white paper airplane resting on an old wooden school desk next to a pencil, soft window light, nostalgic, no text. |
| `photos/photo-portfolio.jpg` | 1521748126 | Black and white architectural photograph: a spiral staircase seen from above, graphic curves, strong light and shadow, fine grain, no text. |
| `photos/handmade.jpg` | 1546657866 | Warm handmade crafts photograph: balls of natural wool yarn and wooden knitting needles in a woven basket on a rustic table, soft daylight, beige and earthy tones, shallow depth of field, no text. |
| `photos/improv.jpg` | 1890516398 | Black and white concert photograph: a saxophone player on a small stage under a single spotlight, smoke in the air, motion and energy, high contrast, no text. |
| `photos/kyoto.jpg` | 1186999914 | Calm photograph: a path through a tall green bamboo grove in soft morning mist, muted olive and green tones, peaceful, no text, no people. |
| `photos/felt.jpg` | 1567194320 | Cosy photograph: freshly baked rustic bread loaves and a linen towel on a wooden board, flour dust, warm morning light, soft brown and cream tones, no text. |
| `photos/craft.jpg` | 723286863 | Floral close-up photograph: soft pink and violet tulips in full bloom, petals filling the frame, gentle light, vivid but delicate colours, no text. |
| `photos/renaissance.jpg` | 1389390205 | Still life photograph in the manner of an old oil painting: grapes, figs, a broken loaf of bread and a clay jug on a wooden table, warm side light, deep shadows, muted green-brown palette, no text. |
| `photos/morocco.jpg` | 1820459845 | Warm travel photograph: a desert village of terracotta clay houses among palm trees at golden hour, low sun, dusty sky, wide landscape, no text, no people. |
| `photos/book-cloth.jpg` | 2039345146 | Warm still life photograph: a vintage typewriter with a blank sheet of paper on a wooden desk, soft lamp light, sage green wall behind, subject in the centre, no text. |
| `photos/retro.jpg` | 1771914188 | Sepia vintage-style photograph: a young woman in a 1950s summer dress standing next to an old bicycle on a country road, faded sepia tones, film grain, no text. |
| `photos/typography.jpg` | 302949828 | Close-up photograph: rows of old wooden letterpress type blocks in a printer's drawer, warm brown wood, ink stains, shallow depth of field, no readable words. |
| `photos/harmony.jpg` | 1381123585 | Delicate macro photograph: a dandelion seed head with tiny seeds drifting away, soft pale teal background, airy and calm, no text. |
| `photos/marble.jpg` | 1085586164 | Warm golden photograph: an autumn park alley lined with trees covered in golden leaves, low sun, soft haze, gold and brown tones, no text, no people. |

## Образцы фото в заполнителях (`../photos/`)

Фото в пустых заполнителях-картинках макетов. Сюжеты как у тех же тем Keynote 14.5 (по описанию, файлы Keynote не брались); у остальных тем — еда, как у «Простой белой».

- Модель: Seedream 5.5 (`bytedance:seedream@5.5`) через Runware, скрипт `generate.py` из skill `image-generation-apis`.
- Дата: 2026-12-05.
- Запрос: `--model seedream --aspect 16:9` или `--aspect 4:3`, `--resolution 2k --format JPG`.
- Сжатие: `magick <файл> -resize 1280x720^ -gravity center -extent 1280x720 -strip -sampling-factor 4:2:0 -quality 58` (для 4:3 — 960x720).

| Файл | Где | Seed | Точный промпт |
|---|---|---|---|
| `../photos/black-highlands.jpg` | Простая черная: титул с фото | 1683302753 | Moody highland landscape photograph: moss-covered green volcanic mountains around a wide winding valley with a small river, heavy dark grey clouds, deep shadows, darker lower third, wide composition, no text, no people. |
| `../photos/black-coast.jpg` | Простая черная: «Заголовок и фото (вариант)», фото (3 шт.) | 695776595 | Moody coastal landscape photograph: dark basalt sea stacks rising from a black sand beach, low grey clouds, cold muted tones, dark foreground, no text, no people. |
| `../photos/black-mountain.jpg` | Простая черная: половинные макеты с фото | 826730705 | Dramatic landscape photograph: a lone flat-topped rocky mountain with white clouds spilling over its summit, green grassy slopes below, a gravel road in the foreground, deep blue-grey sky, no text, no people. |
| `../photos/black-waterfall.jpg` | Простая черная: «Фото», фото (3 шт.) | 862624349 | Landscape photograph: a wide powerful waterfall plunging into a misty canyon between mossy green cliffs, long exposure silky water, overcast sky with patches of blue, no text, no people. |
| `../photos/gradient-lake.jpg` | Градиент: титул с фото, «Фото», «Фото — горизонтально» | 562752975 | Bright calm landscape photograph: a still mountain lake mirroring snow-capped peaks and a dark green pine forest, soft white overcast sky, a tiny rowing boat with two people on the right, pale blue and green tones, no text. |
| `../photos/gradient-pier.jpg` | Градиент: «Заголовок и фото (вариант)», половинные, «Фото — вертикально» | 1314247883 | Calm lake photograph: a weathered wooden pier stretching into clear blue-green water, a small red and white rowing boat tied beside it, a rocky island with pine trees and a little house in the distance, mountains and white clouds, no text. |
| `../photos/briefing-clocks.jpg` | Брифинг: титул с фото | 1954970169 | Playful studio photograph: a row of seven identical round white alarm clocks standing on a mint-turquoise shelf along the bottom of the frame, smooth bright saturated lemon-yellow wall filling the rest of the frame, large empty yellow space above, even soft light, no text, no logos. |
| `../photos/briefing-tvs.jpg` | Брифинг: «Фото», фото (3 шт.) | 1119196890 | Studio photograph: four retro television sets on thin legs standing in a row, painted pastel pink, blue, orange and lime green, against a pale grey concrete wall on a light tiled floor, centred, soft even light, no text, no logos. |
| `../photos/briefing-tv.jpg` | Брифинг: «Заголовок и фото (вариант)», половинные | 928171946 | Retro interior photograph: a single vintage wooden television set on slim legs standing on a honey wooden floor in front of mustard-yellow wallpaper with a small repeating ornamental pattern, warm soft light, no text, no logos. |
