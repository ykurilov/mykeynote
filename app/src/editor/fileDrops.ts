// Файлы, брошенные в окно: презентации открываются, картинки и видео встают на слайд под курсором.
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

import { openPresentationPath } from "../core/files";
import { useDocument } from "../core/store";
import { currentSlide, mediaPlaceholderAt } from "./actions";
import { useEditor } from "./editorState";
import { dropMediaFiles } from "./mediaActions";

/** Точка слайда под курсором (для картинок, брошенных в окно). */
function slidePointAt(clientX: number, clientY: number) {
  const stage = document.querySelector(".stage");
  const size = useDocument.getState().presentation?.slideSize;
  if (!stage || !size) return undefined;
  const r = stage.getBoundingClientRect();
  if (clientX < r.left || clientX > r.right || clientY < r.top || clientY > r.bottom) return undefined;
  const k = size.width / r.width;
  return { x: (clientX - r.left) * k, y: (clientY - r.top) * k };
}

/** Как у Keynote 14.5 (кадр 05.12): пока файл над образцом фото, по его краю голубая рамка;
 *  над пустым местом слайда ничего не подсвечивается. */
function showPlaceholderRing(clientX: number, clientY: number) {
  const slide = currentSlide();
  const at = slide ? slidePointAt(clientX, clientY) : undefined;
  const id = slide && at ? mediaPlaceholderAt(slide.objects, at) : undefined;
  const o = id ? slide!.objects.find((x) => x.id === id) : undefined;
  const stage = document.querySelector(".stage");
  const size = useDocument.getState().presentation?.slideSize;
  if (!o || !stage || !size) return hidePlaceholderRing();
  const r = stage.getBoundingClientRect();
  const k = r.width / size.width;
  let ring = document.querySelector<HTMLElement>(".drop-placeholder");
  if (!ring) {
    ring = document.createElement("div");
    ring.className = "drop-placeholder";
    document.body.append(ring);
  }
  Object.assign(ring.style, {
    left: `${r.left + o.frame.x * k}px`,
    top: `${r.top + o.frame.y * k}px`,
    width: `${o.frame.width * k}px`,
    height: `${o.frame.height * k}px`,
  });
}

function hidePlaceholderRing() {
  document.querySelector(".drop-placeholder")?.remove();
}

const PRESENTATION_DROP = /\.(mykey|pptx|key)$/i;

export async function listenFileDrops() {
  try {
    await getCurrentWebview().onDragDropEvent((event) => {
      const p = event.payload;
      if (p.type === "enter" || p.type === "over") return showPlaceholderRing(p.position.x, p.position.y);
      hidePlaceholderRing();
      if (p.type !== "drop") return;
      const presentations = p.paths.filter((path) => PRESENTATION_DROP.test(path));
      const media = p.paths.filter((path) => !PRESENTATION_DROP.test(path));
      for (const path of presentations) void openPresentationPath(path);
      if (media.length === 0 || !currentSlide()) return;
      // Tauri на macOS отдаёт точку уже в пунктах окна (тип PhysicalPosition обманчив): не делить на devicePixelRatio.
      // Замерено на tauri 2.12.7 / wry 0.57.4.
      const at = slidePointAt(p.position.x, p.position.y);
      // Как у Keynote 14.5: брошенное фото выбрано на холсте, подсветка слайда в ленте — серая.
      useEditor.setState({ focus: "canvas" });
      void dropMediaFiles(media, at);
    });
  } catch {
    // Не в окне Tauri (тесты) — перетаскивания файлов нет.
  }
  try {
    // Выбор из системного «Фото или видео…» (PHPickerViewController) и Continuity Camera iPhone/iPad.
    await getCurrentWebviewWindow().listen<{ paths: string[] }>("media-library-picked", (event) => {
      const paths = event.payload?.paths;
      if (!Array.isArray(paths) || paths.length === 0 || !currentSlide()) return;
      void dropMediaFiles(paths);
    });
  } catch {
    // Не в окне Tauri (тесты).
  }
}

