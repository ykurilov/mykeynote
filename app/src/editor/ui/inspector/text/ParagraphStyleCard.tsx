// Карточка стиля абзаца вверху вкладки «Текст», как в Keynote: имя стиля его шрифтом и стрелка.
// По щелчку — окно «Стили абзацев» со всеми стилями темы; при своих правках поверх стиля —
// звёздочка у имени и кнопка «Обновить». Текст фигуры показан «Надписью»: её нет в списке, как у Keynote.
import { useLayoutEffect, useRef, useState, type CSSProperties } from "react";

import type { TextContent } from "../../../../bindings/TextContent";
import type { TextStyle } from "../../../../bindings/TextStyle";
import type { Theme } from "../../../../bindings/Theme";
import { useDocument } from "../../../../core/store";
import { paragraphStyleInUse, paragraphStylesOf, shownParagraphStyle, type PlaceholderTextBase } from "../../../logic/paragraphStyleEdits";
import { fontStack } from "../../../logic/paragraphLayout";
import { styleCardNameLook, styleNameColor, styleRowFontPx, styleRowHeightPx, truncateMiddle } from "../../../logic/styleCard";
import { paragraphStyleNameOf, resolveCharStyle } from "../../../logic/textStyle";
import {
  chooseParagraphStyle,
  clearParagraphStyleOverride,
  deleteParagraphStyleReplacing,
  newParagraphStyleFromSelection,
  redefineParagraphStyleFromSelection,
  renameParagraphStyleTo,
} from "../../../paragraphStyleActions";
import { styleShortcutMenuFor } from "../../../styleShortcutActions";
import { textEditing } from "../../textEditing";
import { InspIcon } from "../../Icons";
import { overWindow } from "./ListStylePicker";
import { NamedStylesPopover, type StyleRow } from "./NamedStylesPopover";

/** Начертание имени стиля: шрифт, насыщенность, наклон и цвет самого стиля. */
function styleLook(theme: Theme, style: TextStyle, px: (pt: number) => number): CSSProperties {
  const c = { ...theme.textStyles.default.charStyle, ...Object.fromEntries(Object.entries(style.charStyle).filter(([, v]) => v != null)) };
  const weight = c.fontWeight ?? (c.bold ? 700 : 400);
  return {
    fontFamily: fontStack(c.fontFamily ?? "Inter"),
    fontWeight: c.bold && weight < 600 ? 700 : weight,
    fontStyle: c.italic ? "italic" : "normal",
    fontSize: px(c.fontSize ?? 24),
    color: styleNameColor(c.color ?? undefined),
  };
}

/** Ширина окна «Стили абзацев» по замеру Keynote (как в editor.css). */
const PARA_STYLES_WIDTH = 248;
/** Отступ окна от верха карточки. */
const PARA_STYLES_TOP = 52;

export function ParagraphStyleCard({
  text,
  texts,
  bases,
}: {
  text: TextContent;
  texts: readonly TextContent[];
  bases?: readonly (PlaceholderTextBase | undefined)[];
}) {
  const [open, setOpen] = useState(false);
  const theme = useDocument((s) => s.presentation?.theme);
  const only = textEditing.active() ? (textEditing.selectedParagraphIndices() ?? undefined) : undefined;
  const shown = theme ? shownParagraphStyle(theme, texts.length ? texts : [text], only, texts.length ? bases : undefined) : null;
  const current = shown === "mixed" ? null : shown;
  const firstPara = text.body.paragraphs.find((_, i) => !only || only.includes(i)) ?? text.body.paragraphs[0];
  // Как у Keynote: имя пишется шрифтом стиля и крупнеет с кеглем текста, длинное сокращается в середине («Осн…текст*»).
  const run = theme ? resolveCharStyle(theme, text, firstPara?.runs[0]?.style, firstPara?.style) : null;
  const fullName = current ? current.name + (current.modified ? "*" : "") : "";
  const cardLook = run ? styleCardNameLook(run.fontSize, theme?.name) : null;
  // Как у Keynote 14.5 (кадры 05.12): имя пишется цветом текста; заметный цвет — без серой подложки.
  const nameColor = run ? styleNameColor(run.color ?? undefined) : undefined;
  const nameLook: CSSProperties = run && cardLook
    ? {
        color: nameColor,
        fontSize: cardLook.fontPx,
        letterSpacing: cardLook.letterSpacingPx || undefined,
        fontFamily: fontStack(run.fontFamily),
        fontWeight: (run.bold || cardLook.bold) && run.fontWeight < 600 ? 700 : run.fontWeight,
        fontStyle: run.italic ? "italic" : "normal",
      }
    : {};
  const anchor = useRef<HTMLDivElement>(null);
  const pick = useRef<HTMLButtonElement>(null);
  const nameBox = useRef<HTMLSpanElement>(null);
  const nameRef = useRef<HTMLSpanElement>(null);
  const [shownName, setShownName] = useState(fullName);
  useLayoutEffect(() => {
    const box = nameBox.current;
    const el = nameRef.current;
    if (!box || !el) return;
    // Ширину меряем той же строкой страницы, а не холстом: холст меряет системный шрифт иначе,
    // и имя сокращалось при свободном месте (кадр 1 R).
    const fit = () => {
      const cs = getComputedStyle(el);
      const probe = el.cloneNode() as HTMLSpanElement;
      probe.style.cssText += ";position:absolute;visibility:hidden;max-width:none;overflow:visible;padding:0";
      box.append(probe);
      try {
        const width = (t: string) => {
          probe.textContent = t;
          return probe.getBoundingClientRect().width;
        };
        const pad = parseFloat(cs.paddingLeft) + parseFloat(cs.paddingRight);
        setShownName(truncateMiddle(fullName, box.clientWidth - pad, width));
      } finally {
        probe.remove();
      }
    };
    fit();
    let live = true;
    void document.fonts?.ready.then(() => live && fit());
    const ro = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(fit);
    ro?.observe(box);
    return () => {
      live = false;
      ro?.disconnect();
    };
  }, [fullName, nameLook.fontSize, nameLook.letterSpacing, nameLook.fontFamily, nameLook.fontWeight]);
  if (!theme || shown === "mixed" || !current)
    return (
      <div className="para-card para-card--off" aria-disabled="true">
        <span className="para-card__name para-card__placeholder">Стиль абзаца</span>
        <span className="layout-card__chevron">{InspIcon.chevronDown()}</span>
      </div>
    );
  const rows: StyleRow[] = paragraphStylesOf(theme).map((s) => {
    const look = styleLook(theme, s.style, styleRowFontPx);
    const pt = s.style.charStyle.fontSize ?? theme.textStyles.default.charStyle.fontSize ?? 24;
    return { name: s.name, look, height: styleRowHeightPx(pt) };
  });
  return (
    <div className="para-card-anchor" ref={anchor}>
      <div className="para-card">
        <button
          ref={pick}
          className="para-card__pick"
          aria-haspopup="dialog"
          aria-expanded={open}
          aria-label={`Стиль абзаца: ${fullName}`}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => setOpen(!open)}
        >
          <span className="para-card__name-box" ref={nameBox}>
            <span className={nameColor ? "para-card__name para-card__name--colored" : "para-card__name"} ref={nameRef} style={nameLook}>
              {shownName}
            </span>
          </span>
          <span className="layout-card__chevron">{InspIcon.chevronDown()}</span>
        </button>
        {/* Как у Keynote 14.5 (кадры 05.12): «Обновить» и у выбранного блока, не только пока правят текст. */}
        {current.modified ? (
          <button className="push-btn para-card__update" onMouseDown={(e) => e.preventDefault()} onClick={() => redefineParagraphStyleFromSelection(current.name)}>
            Обновить
          </button>
        ) : null}
      </div>
      <NamedStylesPopover
        open={open}
        setOpen={setOpen}
        title="Стили абзацев"
        className="para-styles"
        // Как у Keynote: окно по центру под кнопкой имени — при «Обновить» оно уходит влево вслед за стрелкой, поверх холста.
        place={() => overWindow(anchor.current, PARA_STYLES_WIDTH, PARA_STYLES_TOP, pick.current)}
        rows={rows}
        current={current}
        canAdd
        hasSelection
        onChoose={(name) => name && chooseParagraphStyle(name)}
        onAdd={() => newParagraphStyleFromSelection(paragraphStyleNameOf(theme, text, firstPara?.style))}
        onRedefine={redefineParagraphStyleFromSelection}
        onClear={clearParagraphStyleOverride}
        onRename={renameParagraphStyleTo}
        inUse={(name) => {
          const s = useDocument.getState();
          return paragraphStyleInUse(s.documentPresentation ?? s.presentation, name);
        }}
        onDelete={deleteParagraphStyleReplacing}
        shortcutMenu={(name) => styleShortcutMenuFor(theme, "paragraph", name)}
      />
    </div>
  );
}
