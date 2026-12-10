# Сторонние лицензии

## Привязки к системным фреймворкам macOS (`objc2-*`)

- **Крейты:** `objc2`, `objc2-foundation`, `objc2-core-foundation`, `objc2-core-graphics`, `objc2-core-media`, `objc2-core-audio`, `objc2-core-audio-types`, `objc2-core-video`, `objc2-av-foundation`
- **Назначение:** вызов системных фреймворков macOS (`AVFoundation` / `AVAssetImageGenerator`) для извлечения кадра-заставки и длительности видео/аудио без сторонних кодеков.
- **Лицензия:** `Zlib OR Apache-2.0 OR MIT`

## Данные CLDR и ICU4X (Unicode-3.0)

Даты, числа и порядок сортировки в таблицах и диаграммах по языку документа берутся из крейтов ICU4X
версии 2.4.0 вместе с их встроенными данными Unicode CLDR: `icu_datetime`, `icu_decimal`, `icu_collator`,
`icu_locale_core` и зависимости (`icu_calendar`, `icu_time`, `icu_plurals`, `icu_properties`, `icu_normalizer`,
`icu_collections`, `icu_locale_fallback`, `icu_provider`, `icu_pattern` и их `*_data`).

Таблица `crates/model/src/locale_formats.rs` — замер форматов macOS (`tools/locale-formats`), не копия данных CLDR.

Текст лицензии (LICENSE крейтов ICU4X 2.4.0, одинаковый у всех):

```
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 2020-2024 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, sublicense,
and/or sell copies of the Data Files or Software, and to permit persons
to whom the Data Files or Software are furnished to do so, provided that
either (a) this copyright and permission notice appear with all copies of
the Data Files or Software, or (b) this copyright and permission notice
appear in associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.

SPDX-License-Identifier: Unicode-3.0

—

Portions of ICU4X may have been adapted from ICU4C and/or ICU4J.
ICU 1.8.1 to ICU 57.1 © 1995-2016 International Business Machines Corporation and others.
```

## Описания формата Apple iWork / Keynote (.key, .iwa)

Для независимой реализации чтения файлов Keynote (`.key`, `Index/*.iwa`) использованы открытые сведения о номерах полей и типов сообщений Protobuf:

### iWorkFileFormat

- **Репозиторий:** https://github.com/obriensp/iWorkFileFormat
- **Лицензия:** MIT License (файл `LICENSE` в репозитории)

```
The MIT License (MIT)

Copyright (c) 2013 Sean Patrick O'Brien (http://obriensp.com)

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

### keynote-parser

- **Репозиторий:** https://github.com/psobot/keynote-parser
- **Лицензия:** файла `LICENSE` в репозитории нет; лицензия MIT заявлена только в `pyproject.toml` (`license = { text = "MIT License" }`, автор Peter Sobot).
- Схемы этого проекта извлечены из Keynote, поэтому мы берём только номера полей и типов как факты; файлы `.proto` и `registry.json` в репозиторий не кладём.

## Крейт snap (BSD-3-Clause)

Распаковка Snappy-блоков в `Index/*.iwa` использует крейт `snap` (`https://github.com/BurntSushi/rust-snappy`).

Текст лицензии (файл `COPYING` крейта `snap` 1.1.2):

```
Copyright 2011, The Snappy-Rust Authors. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

    * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
    * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
    * Neither the name of the copyright holder nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## Phosphor Icons — значки окна «Фигура»

Контуры фигур разделов «Предметы», «Животные» и далее (кроме «Основных» и «Геометрии») взяты из набора Phosphor Fill, пакет `@phosphor-icons/core` 2.1.1: https://github.com/phosphor-icons/core. В приложение попадают только используемые контуры, пересчитанные в доли рамки (`app/src/editor/data/shapeLibrary.json`, собирает `tools/shape-library/build.py`).

```
MIT License

Copyright (c) 2023 Phosphor Icons

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Шрифты

### Inter

- **Путь:** `assets/fonts/Inter/OFL.txt`
- **Лицензия:** SIL Open Font License 1.1
