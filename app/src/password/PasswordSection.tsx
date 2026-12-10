// Панель «Документ»: «Требовать пароль для открытия» и «Изменить пароль…», как в Keynote.
import { useDocument } from "../core/store";
import { Checkbox } from "../editor/ui/controls";
import { usePasswordSheet } from "./sheetState";

export function PasswordSection() {
  const isProtected = useDocument((s) => s.summary?.protected ?? false);
  const { mode, open } = usePasswordSheet();
  return (
    <div className="insp-section pw-section">
      <Checkbox checked={isProtected || mode === "set"} onChange={(v) => open(v ? "set" : "remove")}>
        Требовать пароль для открытия
      </Checkbox>
      <button className="push-btn pw-section__change" disabled={!isProtected} onClick={() => open("change")}>
        Изменить пароль…
      </button>
    </div>
  );
}
