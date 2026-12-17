import { describe, expect, it } from "vitest";
import { build, shapeObject, slide } from "../../show/testSlides";
import {
  EXPORT_TABS,
  IMAGES_FORMAT_OPTIONS,
  MOVIE_COLOR_SPACE_OPTIONS,
  canSave,
  canTrySave,
  exportDirectory,
  exportExtension,
  exportFileName,
  formatMovieDelay,
  imagesRequest,
  initialExport,
  movieColorSpaceOptions,
  movieRequest,
  movieSupportsAlpha,
  movieSupportsHdr,
  passwordProblem,
  pdfRequest,
  pptxRequest,
  type ExportState,
} from "./logic";

const withPassword = (s: ExportState, password: string, confirm: string): ExportState => ({ ...s, password: { ...s.password, on: true, password, confirm } });

describe("лист «Экспорт презентации», как у Keynote", () => {
  it("семь вкладок в порядке Keynote", () => {
    expect(EXPORT_TABS.map((t) => t.label)).toEqual(["PDF", "PowerPoint", "Фильм", "GIF-анимация", "Изображения", "HTML", "Keynote ’09"]);
  });

  it("по умолчанию: всё выключено, качество «Хорошее», универсальный доступ «По умолчанию»", () => {
    const s = initialExport("pdf");
    expect(s.tab).toBe("pdf");
    expect(s.pdf).toEqual({ notes: false, builds: false, skipped: false, comments: false, quality: "good", accessibility: "default" });
    expect(s.password.on).toBe(false);
    expect(s.moreOpen).toBe(false);
  });

  it("имя файла — имя документа с расширением формата", () => {
    expect(exportFileName({ path: "/Users/me/Без названия 60.mykey", title: "Отчёт" }, "pdf")).toBe("Без названия 60.pdf");
    expect(exportFileName({ path: null, title: "Отчёт" }, "pptx")).toBe("Отчёт.pptx");
    expect(exportFileName({ path: null, title: "  " }, "pdf")).toBe("Презентация.pdf");
  });

  it("пароль: нужен и должен совпасть с подтверждением", () => {
    const s = initialExport("pdf");
    expect(canSave(s)).toBe(true);
    expect(canSave(withPassword(s, "", ""))).toBe(false);
    expect(canSave(withPassword(s, "abc", "abd"))).toBe(false);
    expect(canSave(withPassword(s, "abc", "abc"))).toBe(true);
  });

  it("кнопки не гаснут при пустом пароле, как у Keynote: ошибка — по нажатию, под полем «Пароль» (fz23)", () => {
    const s = initialExport("pdf");
    expect(canTrySave(withPassword(s, "", ""))).toBe(true);
    expect(canTrySave(withPassword(s, "abc", "abd"))).toBe(true);
    expect(canTrySave(initialExport("gif"))).toBe(false);
    expect(canTrySave(initialExport("movie"))).toBe(true);
    expect(passwordProblem(s)).toBeNull();
    expect(passwordProblem(withPassword(s, "", ""))).toEqual({ field: "password", message: "Введите пароль." });
    expect(passwordProblem(withPassword(s, "", "abc"))).toEqual({ field: "password", message: "Введите пароль." });
    expect(passwordProblem(withPassword(s, "abc", ""))).toEqual({ field: "password", message: "Пароли не совпадают." });
    expect(passwordProblem(withPassword(s, "abc", "abd"))).toEqual({ field: "password", message: "Пароли не совпадают." });
    expect(passwordProblem(withPassword(s, "abc", "abc"))).toBeNull();
  });

  it("сохранять можно из PDF, PowerPoint, Фильма и Изображений; остальные вкладки — следующие этапы", () => {
    expect(canSave(initialExport("pptx"))).toBe(true);
    expect(canSave(initialExport("movie"))).toBe(true);
    const pptx = initialExport("pptx");
    expect(canSave(withPassword(pptx, "abc", "abc"))).toBe(true);
    expect(pptxRequest(pptx)).toEqual({ password: null });
    expect(pptxRequest(withPassword(pptx, "abc", "abc"))).toEqual({ password: "abc" });
    for (const tab of ["gif", "html", "keynote09"] as const) expect(canSave(initialExport(tab))).toBe(false);
  });

  it("вкладка «Фильм»: автовоспроизведение, запись слайд-шоу, диапазон, расширение .m4v/.mov и прозрачный фон", () => {
    const s = initialExport("movie", { slideCount: 5, slideSize: { width: 1920, height: 1080 }, hasRecording: false });
    expect(s.movie.playback).toBe("selfPlaying");
    expect(s.movie.toSlide).toBe(5);
    expect(exportExtension(s)).toBe("m4v");
    expect(movieSupportsAlpha("h264")).toBe(false);
    expect(movieSupportsAlpha("proRes422")).toBe(false);
    expect(movieSupportsAlpha("proRes4444")).toBe(true);
    expect(movieSupportsAlpha("hevc")).toBe(true);

    // С записью показа по умолчанию выбирается «Запись слайд-шоу».
    const rec = initialExport("movie", { slideCount: 3, hasRecording: true });
    expect(rec.movie.playback).toBe("recording");
    expect(movieRequest(rec).playback).toEqual({ type: "recording" });

    // ProRes 4444 + прозрачный фон → .mov и transparentBackground: true.
    const alpha: ExportState = {
      ...s,
      movie: {
        ...s.movie,
        slideScope: "range",
        fromSlide: 2,
        toSlide: 4,
        resolution: "custom",
        customWidth: 1280,
        customHeight: 720,
        fps: "24",
        codec: "proRes4444",
        transparentBackground: true,
      },
    };
    expect(exportExtension(alpha)).toBe("mov");
    const req = movieRequest(alpha);
    expect(req.slides).toEqual({ type: "range", from: 2, to: 4 });
    expect(req.resolution).toEqual({ type: "custom", width: 1280, height: 720 });
    expect(req.frameRate).toBe("24");
    expect(req.codec).toBe("proRes4444");
    expect(req.transparentBackground).toBe(true);

    // HEVC с прозрачным фоном тоже .mov, без прозрачного — .m4v.
    expect(exportExtension({ ...s, movie: { ...s.movie, codec: "hevc", transparentBackground: false } })).toBe("m4v");
    expect(exportExtension({ ...s, movie: { ...s.movie, codec: "hevc", transparentBackground: true } })).toBe("mov");

    // Цветовое пространство HDR доступно для HEVC (SDR, PQ, Dolby Vision 8.4) и ProRes (SDR, PQ),
    // сбрасывается в SDR для H.264; HDR отключает прозрачный фон.
    expect(MOVIE_COLOR_SPACE_OPTIONS.map((o) => o.label)).toEqual(["SDR", "PQ (HDR)", "Dolby Vision 8.4 (HDR)"]);
    expect(movieColorSpaceOptions("hevc").map((o) => o.label)).toEqual(["SDR", "PQ (HDR)", "Dolby Vision 8.4 (HDR)"]);
    expect(movieColorSpaceOptions("proRes422").map((o) => o.label)).toEqual(["SDR", "PQ (HDR)"]);
    expect(movieColorSpaceOptions("h264").map((o) => o.label)).toEqual(["SDR"]);
    expect(movieSupportsHdr("h264")).toBe(false);
    expect(movieSupportsHdr("hevc")).toBe(true);
    expect(movieSupportsHdr("proRes422")).toBe(true);
    expect(movieSupportsHdr("proRes4444")).toBe(true);
    expect(movieSupportsAlpha("hevc", "hdrPq")).toBe(false);
    expect(movieSupportsAlpha("proRes4444", "hdrPq")).toBe(false);
    expect(movieRequest({ ...s, movie: { ...s.movie, codec: "h264", colorSpace: "hdrHlg" } }).colorSpace).toBe("sdr");
    expect(movieRequest({ ...s, movie: { ...s.movie, codec: "proRes422", colorSpace: "hdrHlg" } }).colorSpace).toBe("sdr");
    expect(movieRequest({ ...s, movie: { ...s.movie, codec: "hevc", colorSpace: "hdrHlg" } }).colorSpace).toBe("hdrHlg");
    expect(
      movieRequest({ ...s, movie: { ...s.movie, codec: "hevc", colorSpace: "hdrPq", transparentBackground: true } })
        .transparentBackground,
    ).toBe(false);
    expect(formatMovieDelay(5)).toBe("5,0");
    expect(formatMovieDelay(2.5)).toBe("2,5");

    // Неверный диапазон (включая > slideCount) или размер блокирует сохранение.
    expect(canSave({ ...s, movie: { ...s.movie, slideScope: "range", fromSlide: 4, toSlide: 2 } })).toBe(false);
    expect(canSave({ ...s, movie: { ...s.movie, slideScope: "range", fromSlide: 6, toSlide: 6 } })).toBe(false);
    expect(canSave({ ...s, movie: { ...s.movie, resolution: "custom", customWidth: 8, customHeight: 720 } })).toBe(false);
  });

  it("запрос PDF: параметры листа и пароль только при включённом флажке", () => {
    const s: ExportState = { ...initialExport("pdf"), pdf: { notes: true, builds: false, skipped: true, comments: false, quality: "better", accessibility: "default" } };
    expect(pdfRequest(s)).toEqual({ withNotes: true, includeSkipped: true, quality: "better", password: null, buildStages: {}, tagged: true });
    expect(pdfRequest(withPassword(s, "abc", "abc")).password).toBe("abc");
    const slides = [slide("s", { objects: [shapeObject("a")], builds: [build("a")] })];
    expect(pdfRequest(s, slides).buildStages).toEqual({});
    expect(pdfRequest({ ...s, pdf: { ...s.pdf, accessibility: "off" } }).tagged).toBe(false);
    expect(pdfRequest({ ...s, pdf: { ...s.pdf, accessibility: "on" } }).tagged).toBe(true);
    expect(Object.keys(pdfRequest({ ...s, pdf: { ...s.pdf, builds: true } }, slides).buildStages)).toEqual(["s"]);
    expect(pdfRequest({ ...withPassword(s, "abc", "abc"), password: { on: false, password: "abc", confirm: "abc", hint: "" } }).password).toBeNull();
  });
});

describe("вкладка «Изображения», как у Keynote", () => {
  const slides = [slide("s", { objects: [shapeObject("a")], builds: [build("a")] })];

  it("по умолчанию: все слайды, без стадий, «JPEG (более высокое качество)»; сохранять можно", () => {
    const s = initialExport("images", { slideCount: 4 });
    expect(s.images).toEqual({ slideScope: "all", fromSlide: 1, toSlide: 4, eachBuildStage: false, format: "jpegHigh" });
    expect(canTrySave(s)).toBe(true);
    expect(canSave(s)).toBe(true);
  });

  it("форматы в порядке Keynote", () => {
    expect(IMAGES_FORMAT_OPTIONS.map((o) => o.value)).toEqual(["heic", "jpegHigh", "jpegSmaller", "png", "tiff"]);
  });

  it("сохраняется папка: без расширения, с именем документа", () => {
    const s = initialExport("images");
    expect(exportExtension(s)).toBe("");
    expect(exportFileName({ path: "/x/Отчёт.mykey", title: null }, "")).toBe("Отчёт");
  });

  it("диапазон «С … по …» проверяется, пароль вкладку не касается", () => {
    const s = initialExport("images", { slideCount: 3 });
    expect(canSave({ ...s, images: { ...s.images, slideScope: "range", fromSlide: 3, toSlide: 2 } })).toBe(false);
    expect(canSave({ ...s, images: { ...s.images, slideScope: "range", fromSlide: 2, toSlide: 4 } })).toBe(false);
    expect(canSave({ ...s, images: { ...s.images, slideScope: "range", fromSlide: 2, toSlide: 3 } })).toBe(true);
    expect(passwordProblem(withPassword(s, "", ""))).toBeNull();
  });

  it("аргументы `show_export_images`: диапазон, формат и стадии анимаций", () => {
    const s = initialExport("images", { slideCount: 3 });
    expect(imagesRequest(s, slides)).toEqual({ slides: { type: "all" }, format: "jpegHigh", eachBuildStage: false, buildStages: {} });
    const staged = imagesRequest({ ...s, images: { ...s.images, eachBuildStage: true, format: "png", slideScope: "range", fromSlide: 2, toSlide: 3 } }, slides);
    expect(staged.slides).toEqual({ type: "range", from: 2, to: 3 });
    expect(staged.format).toBe("png");
    expect(staged.eachBuildStage).toBe(true);
    expect(Object.keys(staged.buildStages)).toEqual(["s"]);
  });
});

describe("окно «Экспортировать» открывается в папке презентации, как у Keynote", () => {
  it("сохранённая презентация — её папка (кириллица и пробелы как есть)", () => {
    expect(exportDirectory({ path: "/Users/me/Мои проекты/Эфир/Презентация.mykey", draft: false })).toBe("/Users/me/Мои проекты/Эфир");
  });

  it("черновик «Без названия N» и документ без файла — папку не навязываем", () => {
    expect(exportDirectory({ path: "/Users/u/Library/Application Support/MyKeynote/Без названия 3.mykey", draft: true })).toBeUndefined();
    expect(exportDirectory({ path: undefined, draft: false })).toBeUndefined();
  });
});
