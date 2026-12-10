// Пункты меню этапа 0: файлы, отмена/повтор. «Новый слайд» — у редактора (editor/index.ts).
import { core } from "./api";
import { duplicatePresentation, fileAction, openPresentation, savePresentation, sharePresentation } from "./files";
import { registerMenuHandler } from "./menu";
import { useDocument } from "./store";

async function setFileKind(isPackage: boolean): Promise<void> {
  const { doc } = useDocument.getState();
  if (doc) await core.setFileKind(doc, isPackage);
}

export function registerCoreMenu(): void {
  // «Новый…» (⌘N) окно «Выбрать тему» открывает само приложение (windows/new_theme.rs).
  registerMenuHandler("file.open", openPresentation);
  registerMenuHandler("file.save", () => savePresentation(false));
  registerMenuHandler("file.saveAs", () => savePresentation(true));
  registerMenuHandler("file.duplicate", duplicatePresentation);
  registerMenuHandler("file.rename", () => fileAction("rename"));
  registerMenuHandler("file.moveTo", () => fileAction("moveTo"));
  registerMenuHandler("file.share", sharePresentation);
  registerMenuHandler("file.typeSingle", () => setFileKind(false));
  registerMenuHandler("file.typePackage", () => setFileKind(true));
  registerMenuHandler("edit.undo", () => useDocument.getState().undo());
  registerMenuHandler("edit.redo", () => useDocument.getState().redo());
}
