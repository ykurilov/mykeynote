// Кнопка «Стили символов» в разделе «Шрифт» и окно «Стили символов», как у Keynote: «Нет» и стили темы,
// каждый своим начертанием; галочка у стиля выделенного текста, «*» и «Обновить» при своих правках.
import { useRef, useState, type CSSProperties } from "react";

import type { CharStyle } from "../../../../bindings/CharStyle";
import type { TextContent } from "../../../../bindings/TextContent";
import type { Theme } from "../../../../bindings/Theme";
import { useDocument } from "../../../../core/store";
import { charStyleInUse, shownCharStyle } from "../../../logic/paragraphStyleEdits";
import { fontStack } from "../../../logic/paragraphLayout";
import { styleNameColor } from "../../../logic/styleCard";
import {
  chooseCharStyle,
  clearCharStyleOverride,
  deleteCharStyleReplacing,
  newCharStyleFromSelection,
  redefineCharStyleFromSelection,
  renameCharStyleTo,
} from "../../../paragraphStyleActions";
import { styleShortcutMenuFor } from "../../../styleShortcutActions";
import { textEditing } from "../../textEditing";
import { InspIcon } from "../../Icons";
import { overWindow } from "./ListStylePicker";
import { NamedStylesPopover, type StyleRow } from "./NamedStylesPopover";

const NONE = "Нет";
/** Ширина окна «Стили символов» по замеру Keynote (как в editor.css). */
const CHAR_STYLES_WIDTH = 245;
/** Замер Keynote: кнопка ушла под закреплённую шапку вкладки «Текст» — верх окна держится на 28,5 ниже шапки. */
const BELOW_HEAD = 28.5;

function belowPinnedHead(anchor: HTMLElement | null): number {
  const head = anchor?.closest(".inspector__content")?.querySelector(".text-tab-head");
  return head ? head.getBoundingClientRect().bottom + BELOW_HEAD : -Infinity;
}
/** Отступ окна от верха кнопки: тело на 12 точек ниже кнопки, кончик стрелки на 2, как у Keynote. */
const CHAR_STYLES_TOP = 33;

function charLook(c: CharStyle): CSSProperties {
  const weight = c.fontWeight ?? (c.bold ? 700 : undefined);
  return {
    fontFamily: c.fontFamily ? fontStack(c.fontFamily) : undefined,
    fontWeight: weight,
    fontStyle: c.italic ? "italic" : undefined,
    textDecoration: [c.underline ? "underline" : "", c.strikethrough ? "line-through" : ""].filter(Boolean).join(" ") || undefined,
    color: styleNameColor(c.color ?? undefined),
  };
}

export function CharStylePicker({ theme, texts, disabled }: { theme: Theme; texts: readonly TextContent[]; disabled: boolean }) {
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLSpanElement>(null);
  const only = textEditing.active() ? (textEditing.selectedParagraphIndices() ?? undefined) : undefined;
  const shown = disabled ? null : shownCharStyle(texts, only);
  const current = shown === "mixed" ? null : shown;
  const face = shown === "mixed" ? "Несколько" : current?.name ? current.name + (current.modified ? "*" : "") : NONE;
  const rows: StyleRow[] = theme.charStyles.map((c) => ({ name: c.name, look: charLook(c.style) }));
  return (
    <span className="list-style-anchor" ref={anchor}>
      <button
        className="popup popup--plain list-style-face char-style-face"
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-label={`Стиль символов: ${face}`}
        disabled={disabled}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => setOpen(!open)}
      >
        <span className="list-style-face__name">{face}</span>
        <span className="layout-card__chevron">
          {InspIcon.chevronDown()}
        </span>
      </button>
      <NamedStylesPopover
        open={open && !disabled}
        setOpen={setOpen}
        title="Стили символов"
        className="char-styles"
        // Как у Keynote: стрелка над серединой кнопки, окно поверх панели.
        place={() => overWindow(anchor.current, CHAR_STYLES_WIDTH, CHAR_STYLES_TOP, null, belowPinnedHead(anchor.current))}
        rows={rows}
        noneRow={{ name: NONE, look: {} }}
        current={current}
        canAdd={!disabled && textEditing.active()}
        hasSelection={!disabled && textEditing.active()}
        onChoose={chooseCharStyle}
        onAdd={() => newCharStyleFromSelection(current?.name || "Стиль символов")}
        onRedefine={redefineCharStyleFromSelection}
        onClear={clearCharStyleOverride}
        onRename={renameCharStyleTo}
        inUse={(name) => {
          const s = useDocument.getState();
          return charStyleInUse(s.documentPresentation ?? s.presentation, name);
        }}
        onDelete={deleteCharStyleReplacing}
        noneReplacement={NONE}
        redefineNeedsStyle
        shortcutMenu={(name) => styleShortcutMenuFor(theme, "character", name)}
      />
    </span>
  );
}
