// Точка входа окна. Вид выбирается параметром адреса:
// без параметра — редактор документа ?doc=<id> (у каждой презентации своё
// окно, см. app/src-tauri/src/windows), ?view=show — показ, ?view=presenter — докладчик,
// ?view=password — ввод пароля защищённого файла, ?view=find — панель «Найти и заменить»,
// ?view=newTheme — выбор темы новой презентации, ?view=preview — окно документа
// внутри окна версий (core/preview), ?view=shortcuts — окно «Сочетания клавиш» показа в окне.
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

// Общие стили — первыми, чтобы стили окон (editor.css и др.) их уточняли.
import "./styles.css";

import { core } from "./core/api";
import { registerCoreMenu } from "./core/coreMenu";
import { onFormulaData, onWorkspaceEvent } from "./core/events";
import { startSystemAccent } from "./core/systemAccent";
import { loadWritingDirection } from "./core/writingDirection";
import { startMenuRouting } from "./core/menu";
import { useDocument } from "./core/store";
import { EditorWindow, registerEditorMenu } from "./editor";
import { forgetTableValues } from "./editor/tableValues";
import { editorApi } from "./editor/editorApi";
import { registerInteropMenu } from "./interop";
import { ShortcutsWindow, ShowWindow, registerShowMenu } from "./show";
import { PasswordPrompt, registerPasswordMenu } from "./password";
import { registerFileToolsMenu } from "./fileTools";
import { registerLanguageRegionMenu } from "./languageRegion";
import { FindPanel } from "./find/FindPanel";
import { NewThemeWindow } from "./editor/ui/NewThemeWindow";
import { borrowTauriFromHost } from "./core/preview";

const params = new URLSearchParams(window.location.search);
const view = params.get("view");

async function startEditor() {
  registerCoreMenu();
  registerEditorMenu();
  registerShowMenu();
  registerInteropMenu();
  registerPasswordMenu();
  registerFileToolsMenu();
  registerLanguageRegionMenu();
  await startMenuRouting();
  await onWorkspaceEvent((e) => useDocument.getState().handleEvent(e));
  await onFormulaData(() => {
    forgetTableValues();
    useDocument.getState().formulaDataArrived();
    // Пришли котировки: строки формул дорастают под новый результат.
    const doc = useDocument.getState().doc;
    if (doc) void editorApi.growFormulaRows(doc, null, "formula-data").catch(() => false);
  });
  const doc = params.get("doc") ?? (await core.listDocuments())[0]?.id ?? (await core.newDocument());
  await useDocument.getState().showDocument(doc);
}

/** Окно документа внутри окна версий: только показ, без меню и клавиш. */
async function startPreview() {
  borrowTauriFromHost();
  const unlisten = await onWorkspaceEvent((e) => useDocument.getState().handleEvent(e));
  // Слушатели живут в окне-хозяине: уходя, страница их снимает.
  window.addEventListener("pagehide", () => unlisten(), { once: true });
  const doc = params.get("doc");
  if (!doc) return;
  await useDocument.getState().showDocument(doc);
  const slide = params.get("slide");
  if (slide) useDocument.getState().selectSlide(slide);
}

if (view === "movie") {
  // Скрытое окно съёмки фильма: свои часы, без меню, акцента и интерфейса.
  void import("./show/movieCapture").then((m) => m.startMovieCapture());
} else {
  if (view === "preview") borrowTauriFromHost();
  startSystemAccent().catch(() => {});
  loadWritingDirection().catch(() => {});

  const root = createRoot(document.getElementById("root")!);
  if (view === "password") {
    // Окно «Ввод пароля» при открытии защищённого файла.
    root.render(
      <StrictMode>
        <PasswordPrompt path={params.get("path") ?? ""} name={params.get("name") ?? ""} />
      </StrictMode>,
    );
  } else if (view === "newTheme") {
    // Окно «Выбрать тему» новой презентации (⌘N, меню Dock).
    root.render(
      <StrictMode>
        <NewThemeWindow />
      </StrictMode>,
    );
  } else if (view === "find") {
    root.render(
      <StrictMode>
        <FindPanel />
      </StrictMode>,
    );
  } else if (view === "preview") {
    root.render(
      <StrictMode>
        <EditorWindow />
      </StrictMode>,
    );
    startPreview().catch((e) => useDocument.setState({ error: String(e?.message ?? e) }));
  } else if (view === "shortcuts") {
    // Окно «Сочетания клавиш» показа в окне (? или кнопка на полоске), как у Keynote 14.5.
    root.render(
      <StrictMode>
        <ShortcutsWindow />
      </StrictMode>,
    );
  } else if (view === "show" || view === "presenter") {
    root.render(
      <StrictMode>
        <ShowWindow presenter={view === "presenter"} />
      </StrictMode>,
    );
  } else {
    root.render(
      <StrictMode>
        <EditorWindow />
      </StrictMode>,
    );
    startEditor().catch((e) => useDocument.setState({ error: String(e?.message ?? e) }));
  }
}
