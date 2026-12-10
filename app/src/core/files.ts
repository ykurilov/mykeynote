// Открыть и сохранить файл .mykey через системные диалоги; .pptx и .key открываются импортом.
// Открытый документ получает своё окно от приложения (app/src-tauri/src/windows).
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

import { importKeynote, importPowerPoint } from "../interop";
import { passwordApi } from "../password/api";
import { core } from "./api";
import { useDocument } from "./store";

/** Как у Keynote, «Открыть…» берёт свои презентации, PowerPoint и Keynote (.key). */
const FILTER = [{ name: "Презентация", extensions: ["mykey", "pptx", "key"] }];

export async function openPresentation(): Promise<void> {
  // Как у Keynote: окно начинается в папке текущего файла, иначе последнего недавнего.
  const { summary } = useDocument.getState();
  const current = summary?.path && !summary.draft ? summary.path : null;
  const defaultPath = (await invoke<string | null>("window_open_folder", { current })) ?? undefined;
  const path = await open({ multiple: false, directory: false, filters: FILTER, defaultPath });
  if (typeof path !== "string") return;
  await openPresentationPath(path);
}

/** Открыть презентацию по пути (.mykey, .pptx или .key): «Открыть…» и перетаскивание в окно. */
export async function openPresentationPath(path: string): Promise<void> {
  if (/\.pptx$/i.test(path)) return importPowerPoint(path);
  if (/\.key$/i.test(path)) return importKeynote(path);
  // Защищённый файл откроется после окна «Ввод пароля» (тогда doc = null).
  const doc = await passwordApi.openFile(path);
  // Файл уже открыт — окно у него есть, просто показываем его.
  if (doc) await invoke("window_focus_doc", { doc });
}

/** Сохранить; без пути у документа или у черновика «Без названия N» — спросить, куда и как назвать. */
export async function savePresentation(saveAs = false): Promise<void> {
  const { doc, summary } = useDocument.getState();
  if (!doc) return;
  let path: string | undefined;
  if (saveAs || !summary?.path || summary.draft) {
    const draftName = summary?.draft ? summary.path?.split("/").pop() : undefined;
    // Своё окно сохранения: в поле имени видно «.mykey», как «.key» у Keynote.
    const name = draftName ?? `${summary?.title || "Презентация"}.mykey`;
    const chosen = await invoke<string | null>("window_choose_save_path", { name, extension: "mykey" });
    if (!chosen) return;
    path = chosen;
  }
  await core.save(doc, path);
}

/** «Файл › Дублировать» (⇧⌘S), как у Keynote: копия со всеми правками открывается черновиком
 *  в своём окне, сразу с панелью имени у заголовка. */
export async function duplicatePresentation(): Promise<void> {
  const { doc } = useDocument.getState();
  if (!doc) return;
  await invoke("window_duplicate_document", { doc });
}

/** «Переименовать…» и «Переместить в…»: системные панели у заголовка окна, как у Keynote. */
export function fileAction(action: "rename" | "moveTo"): Promise<void> {
  return invoke("window_file_action", { action });
}

/** «Файл › Поделиться…»: копия презентации в нынешнем виде и меню служб под заголовком окна. */
export async function sharePresentation(): Promise<void> {
  const { doc, summary } = useDocument.getState();
  if (!doc) return;
  const file = summary?.path?.split("/").pop();
  const name = file ?? `${summary?.title || "Презентация"}.mykey`;
  const rect = { x: window.innerWidth / 2 - 1, y: 0, width: 2, height: 28 };
  await invoke<boolean>("window_share_document", { doc, name, rect });
}
