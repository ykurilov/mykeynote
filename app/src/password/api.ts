// Команды пароля в приложении (app/src-tauri/src/password).
import { invoke } from "@tauri-apps/api/core";

import type { DocId } from "../core/types";
import type { SetPasswordArgs } from "./logic";

export const passwordApi = {
  /** Открыть файл; защищённый — паролем из связки ключей или окном «Ввод пароля» (тогда `null`). */
  openFile: (path: string) => invoke<DocId | null>("password_open_file", { path }),
  submit: (path: string, password: string, remember: boolean, attempt: number) =>
    invoke<DocId>("password_submit", { path, password, remember, attempt }),
  cancel: () => invoke<void>("password_cancel"),
  set: (doc: DocId, args: SetPasswordArgs) => invoke<void>("password_set", { doc, ...args }),
  /** После экспорта PDF: защищённой презентации — тот же пароль. */
  protectPdf: (doc: DocId, path: string) => invoke<boolean>("password_protect_pdf", { doc, path }),
  menuState: (isProtected: boolean) => invoke<void>("password_menu_state", { protected: isProtected }),
};
