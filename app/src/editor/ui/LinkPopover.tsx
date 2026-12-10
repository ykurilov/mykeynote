// Значок ссылки в углу объекта и окно ссылки над ним, как в Keynote (замер 03.12, K-кадры links/out2).
import { useEffect, useState, type CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ObjectLink } from "../../bindings/ObjectLink";
import type { SlideObject } from "../../bindings/SlideObject";
import type { Frame } from "../../bindings/Frame";
import { goToSlide } from "../actions";
import { useEditor } from "../editorState";
import { editLink, removeLinks, setLinks } from "../linkActions";
import { choiceLink, goToTarget, kindLink, LINK_KINDS, linkedNumber, linkKind, SLIDE_CHOICES, type LinkKind } from "../logic/objectLinks";
import { ComboField, Radio, Select } from "./controls";
import { linkUrl } from "../../core/objectLinkUrl";
import { Popover } from "./Popover";

/** Центр значка — на 19,5 точки внутрь от правого нижнего угла объекта; круг 21 точка с белым ободком. */
export const LINK_BADGE_INSET = 19.5;
const BADGE_R = 10.5;
/** От центра значка до кончика стрелки окна. */
const TIP_ABOVE_BADGE = 19;

/** Центр значка на холсте (в точках экрана от левого верхнего угла слайда), с учётом поворота объекта. */
export function badgeCentre(f: Frame, scale: number): { x: number; y: number } {
  const cx = (f.x + f.width / 2) * scale;
  const cy = (f.y + f.height / 2) * scale;
  const dx = (f.width * scale) / 2 - LINK_BADGE_INSET;
  const dy = (f.height * scale) / 2 - LINK_BADGE_INSET;
  const a = (f.rotation * Math.PI) / 180;
  return { x: cx + dx * Math.cos(a) - dy * Math.sin(a), y: cy + dx * Math.sin(a) + dy * Math.cos(a) };
}

/** Синий кружок со стрелкой: щелчок открывает окно ссылки. В миниатюры, показ и PDF не попадает. */
export function LinkBadge({ object, frame, scale }: { object: SlideObject; frame: Frame; scale: number }) {
  const c = badgeCentre(frame, scale);
  return (
    <g
      className="link-badge"
      transform={`translate(${c.x} ${c.y})`}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={(e) => {
        e.stopPropagation();
        useEditor.getState().selectObjects([object.id]);
        editLink(object.id);
      }}
    >
      <title>Ссылка</title>
      <circle r={BADGE_R} />
      <path d="M1 -6.4 L6.9 -1.2 L1 4 L1 1 C-2.5 1 -4.8 2.4 -6.6 5.6 C-6.3 0.4 -3.5 -3.1 1 -3.4 Z" />
    </g>
  );
}

/** Окно ссылки над значком объекта `object`; `stage` — левый верхний угол слайда на экране. */
export function LinkPopover({ object, frame, scale, stage, slideIds, current }: { object: SlideObject; frame: Frame; scale: number; stage: { left: number; top: number }; slideIds: string[]; current: number }) {
  const link: ObjectLink = object.link ?? { type: "nextSlide" };
  const close = () => useEditor.setState({ linkPopover: null });
  const c = badgeCentre(frame, scale);
  const style: CSSProperties = { position: "fixed", left: stage.left + c.x, top: stage.top + c.y - TIP_ABOVE_BADGE, transform: "translate(-50%, -100%)", marginTop: -10 };
  const number = linkedNumber(link, slideIds) ?? 1;
  const target = goToTarget(link, slideIds, current);
  const url = linkUrl(link);
  const narrow = OPEN_LABEL[link.type] ? " link-popover--narrow" : "";
  return (
    <Popover onClose={close} className={`link-popover link-popover--above${narrow}`} style={style}>
      <div className="link-popover__kind">
        <span className="link-popover__label">Ссылка на:</span>
        <Select<LinkKind> label="Ссылка на" value={linkKind(link)} options={LINK_KINDS.map((k) => ({ value: k.kind, label: k.label }))} onChange={(k) => void setLinks(kindLink(k, link))} />
      </div>
      {linkKind(link) === "slide" ? (
        <div className="link-popover__choices" role="radiogroup" aria-label="Слайд">
          {SLIDE_CHOICES.map(({ choice, label }) => (
            <Radio
              key={choice}
              checked={link.type === choice}
              onChange={() => void setLinks(choiceLink(choice, slideIds, number))}
              after={
                choice === "slide" ? (
                  <span className={link.type === "slide" ? "link-popover__number" : "link-popover__number link-popover__number--off"}>
                    <ComboField label="Номер слайда" width={60} value={String(number)} options={slideIds.map((_, i) => String(i + 1))} onCommit={(v) => Number.isFinite(Number(v)) && void setLinks(choiceLink("slide", slideIds, Number(v)))} />
                  </span>
                ) : undefined
              }
            >
              {label}
            </Radio>
          ))}
        </div>
      ) : null}
      {link.type === "webPage" ? <LinkField label="Ссылка:" placeholder="www.apple.com/ru" value={link.url} onCommit={(url) => void setLinks({ ...link, url }, object.id)} autoFocus /> : null}
      {link.type === "email" ? (
        <>
          <LinkField label="Кому:" placeholder="no_reply@apple.com" value={link.to} onCommit={(to) => void setLinks({ ...link, to }, object.id)} autoFocus />
          <LinkField label="Тема:" placeholder="необязательно" value={link.subject} onCommit={(subject) => void setLinks({ ...link, subject }, object.id)} />
        </>
      ) : null}
      {link.type === "phone" ? <LinkField label="Номер:" placeholder="8-123-456-78-90" value={link.number} onCommit={(number) => void setLinks({ ...link, number }, object.id)} autoFocus /> : null}
      <div className="link-popover__buttons">
        <button type="button" onClick={() => void removeLinks()}>Удалить</button>
        {OPEN_LABEL[link.type] ? (
          <button type="button" onClick={() => url !== null && void invoke("window_open_link", { url }).catch((e) => console.error(e))}>
            {OPEN_LABEL[link.type]}
          </button>
        ) : (
          <button
            type="button"
            disabled={target === null}
            onClick={() => {
              if (target === null) return;
              close();
              goToSlide(slideIds[target]);
            }}
          >
            Перейти к слайду
          </button>
        )}
      </div>
    </Popover>
  );
}

/** Вторая кнопка окна у ссылок наружу (окно уже — 286 точек, кадры K links/out2 M-*-pop). */
const OPEN_LABEL: Partial<Record<ObjectLink["type"], string>> = { webPage: "Открыть ссылку", email: "Составить e‑mail", phone: "Позвонить" };

/** Поле окна ссылки: правка уходит в документ по Return и при уходе из поля, одной отменой. */
function LinkField({ label, placeholder, value, onCommit, autoFocus }: { label: string; placeholder: string; value: string; onCommit: (v: string) => void; autoFocus?: boolean }) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const commit = () => draft !== value && onCommit(draft);
  return (
    <label className="link-popover__field">
      <span className="link-popover__label">{label}</span>
      <input
        type="text"
        aria-label={label.replace(":", "")}
        placeholder={placeholder}
        value={draft}
        autoFocus={autoFocus}
        spellCheck={false}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter") commit();
        }}
      />
    </label>
  );
}
