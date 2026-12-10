// Вкладка «Видеотрансляция» инспектора «Формат» (по замеру Keynote 14.5):
// - Источник (карточка с силуэтом, именем источника, курсивом именем камеры и поповером выбора камеры)
// - Масштаб (ползунок 100 % .. 400 % + числовое поле со степпером)
// - Маска (16:9, 4:3, 2:3, Квадрат, Круг, Настроить) + Радиус угла (0 пт; недоступен для круга)
// - Фон (флажок + свотч заливки; при включении — выбор заливки)
// - Внизу инспектора: кнопка «Управление предпросмотром…»
import { useEffect, useRef, useState } from "react";

import type { Fill } from "../../../bindings/Fill";
import type { LiveVideoMask } from "../../../bindings/LiveVideoMask";
import type { LiveVideoObject } from "../../../bindings/LiveVideoObject";
import type { SlideObject } from "../../../bindings/SlideObject";
import {
  LIVE_VIDEO_MASKS,
  applyLiveVideoMask,
  clampLiveVideoCornerRadius,
  clampLiveVideoScale,
  liveVideoSourceTitle,
} from "../../logic/liveVideo";
import { useLiveVideoPreview } from "../../logic/liveVideoStream";
import { editMediaObjects } from "../../mediaActions";
import { Checkbox, NumberField, Section, Select, Slider } from "../controls";
import { FillControl, PreviewWell, fillCss } from "./common";
import "../live-video.css";

const DEFAULT_BG_FILL: Fill = { type: "solid", color: "#000000" };

function liveVideoItems(objects: SlideObject[]): SlideObject[] {
  return objects.filter((o) => o.content.type === "liveVideo");
}

function contentOf(o: SlideObject | undefined): LiveVideoObject | null {
  return o && o.content.type === "liveVideo" ? o.content : null;
}

function sameValue<T>(values: T[]): T | "mixed" {
  const first = values[0];
  return values.every((v) => v === first) ? first : "mixed";
}

function PersonAvatarIcon() {
  return (
    <svg width="24" height="24" viewBox="0 0 32 32" aria-hidden>
      <circle cx="16" cy="11.2" r="4.3" fill="#ffffff" />
      <path d="M7.2 25.8c.5-4.7 4-7.4 8.8-7.4s8.3 2.7 8.8 7.4c.1.7-.4 1.2-1.1 1.2H8.3c-.7 0-1.2-.5-1.1-1.2z" fill="#ffffff" />
    </svg>
  );
}

export function LiveVideoTab({ objects }: { objects: SlideObject[] }) {
  const items = liveVideoItems(objects);
  const first = items[0];
  const firstContent = contentOf(first);
  const [sourceOpen, setSourceOpen] = useState(false);
  const sourceWrapRef = useRef<HTMLDivElement>(null);

  const devices = useLiveVideoPreview((s) => s.devices);
  const defaultDeviceLabel = useLiveVideoPreview((s) => s.defaultDeviceLabel);
  const refreshDevices = useLiveVideoPreview((s) => s.refreshDevices);

  useEffect(() => {
    void refreshDevices();
  }, [refreshDevices]);

  useEffect(() => {
    if (!sourceOpen) return;
    const onDown = (e: MouseEvent) => {
      if (!sourceWrapRef.current?.contains(e.target as Node)) setSourceOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setSourceOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [sourceOpen]);

  if (!first || !firstContent) return null;

  const ids = items.map((o) => o.id);
  const allLocked = items.every((o) => o.locked);
  const contents = items.map((o) => contentOf(o)!);

  const editLv = (field: string, fn: (o: SlideObject) => SlideObject, final: boolean, label: string) =>
    void editMediaObjects(ids, field, fn, final, label);

  // Источник
  const sourceTitles = contents.map((c) => liveVideoSourceTitle(c));
  const shownSourceTitle = sourceTitles.every((t) => t === sourceTitles[0]) ? sourceTitles[0] : "Несколько источников";
  const matchedDevice = firstContent.deviceId
    ? devices.find((d) => d.deviceId === firstContent.deviceId)?.label
    : defaultDeviceLabel ?? devices[0]?.label;
  const shownDeviceSubtitle =
    items.length > 1 && !contents.every((c) => c.deviceId === firstContent.deviceId)
      ? "Несколько камер"
      : matchedDevice ?? "Нет камеры или устройства";

  const pickSource = (deviceId: string | undefined, sourceName: string | undefined) => {
    setSourceOpen(false);
    editLv(
      "liveVideoSource",
      (o) =>
        o.content.type === "liveVideo"
          ? {
              ...o,
              content: {
                ...o.content,
                deviceId,
                sourceName,
              },
            }
          : o,
      true,
      "Источник видеотрансляции",
    );
  };

  // Масштаб (100 % .. 400 %)
  const scalesPct = contents.map((c) => Math.round(clampLiveVideoScale(c.scale) * 100));
  const scalePct = sameValue(scalesPct);
  const sliderScale = scalePct === "mixed" ? scalesPct[0] : scalePct;
  const setScalePct = (pct: number, final: boolean) => {
    const scale = clampLiveVideoScale(pct / 100);
    editLv(
      "liveVideoScale",
      (o) => (o.content.type === "liveVideo" ? { ...o, content: { ...o.content, scale } } : o),
      final,
      "Масштаб видеотрансляции",
    );
  };

  // Маска и радиус угла
  const maskVal = sameValue(contents.map((c) => c.mask));
  const isCircle = maskVal === "circle";
  const setMask = (mask: LiveVideoMask) => {
    editLv("liveVideoMask", (o) => applyLiveVideoMask(o, mask), true, "Маска видеотрансляции");
  };

  const radii = contents.map((c) => Math.round(clampLiveVideoCornerRadius(c.cornerRadius ?? 0)));
  const radiusVal = sameValue(radii);
  const setRadius = (r: number) => {
    const cornerRadius = clampLiveVideoCornerRadius(r);
    editLv(
      "liveVideoCornerRadius",
      (o) => (o.content.type === "liveVideo" ? { ...o, content: { ...o.content, cornerRadius } } : o),
      true,
      "Радиус угла",
    );
  };

  // Фон
  const bgEnabledCount = contents.filter((c) => c.background && c.background.type !== "none").length;
  const bgChecked: boolean | "mixed" =
    bgEnabledCount === 0 ? false : bgEnabledCount === contents.length ? true : "mixed";
  const firstBg = firstContent.background && firstContent.background.type !== "none" ? firstContent.background : null;
  const allSameBg =
    bgChecked === true &&
    firstBg !== null &&
    contents.every((c) => JSON.stringify(c.background) === JSON.stringify(firstBg));
  const bgPreviewKind: "none" | "mixed" | "value" =
    bgChecked === false ? "none" : allSameBg ? "value" : "mixed";
  const bgPreviewCss = bgPreviewKind === "value" && firstBg ? fillCss(firstBg) : undefined;

  const toggleBackground = (on: boolean) => {
    editLv(
      "liveVideoBackground",
      (o) =>
        o.content.type === "liveVideo"
          ? {
              ...o,
              content: {
                ...o.content,
                background: on ? o.content.background ?? DEFAULT_BG_FILL : undefined,
              },
            }
          : o,
      true,
      "Фон видеотрансляции",
    );
  };

  const setBackground = (fill: Fill, final: boolean) => {
    const nextBg = fill.type === "none" ? undefined : fill;
    editLv(
      "liveVideoBackground",
      (o) => (o.content.type === "liveVideo" ? { ...o, content: { ...o.content, background: nextBg } } : o),
      final,
      "Фон видеотрансляции",
    );
  };

  return (
    <>
      <Section className="live-video-tab__section live-video-tab__section--source">
        <span className="live-video-tab__label live-video-tab__label--block">Источник</span>
        <div className="live-video-source" ref={sourceWrapRef}>
          <button
            type="button"
            className="live-video-source__btn"
            aria-label="Источник видеотрансляции"
            aria-expanded={sourceOpen}
            disabled={allLocked}
            onClick={() => {
              const next = !sourceOpen;
              setSourceOpen(next);
              if (next) void refreshDevices();
            }}
          >
            <span className="live-video-source__avatar" aria-hidden>
              <PersonAvatarIcon />
            </span>
            <span className="live-video-source__meta">
              <span className="live-video-source__name">{shownSourceTitle}</span>
              <span className="live-video-source__device">{shownDeviceSubtitle}</span>
            </span>
            <span className="live-video-source__chevron" aria-hidden>
              <svg width="11" height="7" viewBox="0 0 11 7">
                <path
                  d="M1.2 1.3 5.5 5.5l4.3-4.2"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.5"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                />
              </svg>
            </span>
          </button>

          {sourceOpen ? (
            <div className="live-video-source__popover" role="menu" aria-label="Выбор камеры">
              <button
                type="button"
                role="menuitemradio"
                aria-checked={!firstContent.deviceId}
                className="live-video-source__item"
                onClick={() => pickSource(undefined, undefined)}
              >
                <span className="live-video-source__check">{!firstContent.deviceId ? "✓" : ""}</span>
                <span>Камера по умолчанию</span>
              </button>
              {devices.length > 0 ? <div className="live-video-source__sep" /> : null}
              {devices.length > 0 ? (
                devices.map((d) => {
                  const selected = firstContent.deviceId === d.deviceId;
                  return (
                    <button
                      key={d.deviceId}
                      type="button"
                      role="menuitemradio"
                      aria-checked={selected}
                      className="live-video-source__item"
                      onClick={() => pickSource(d.deviceId, d.label)}
                    >
                      <span className="live-video-source__check">{selected ? "✓" : ""}</span>
                      <span>{d.label}</span>
                    </button>
                  );
                })
              ) : (
                <div className="live-video-source__empty">Нет подключённых камер</div>
              )}
            </div>
          ) : null}
        </div>
      </Section>

      <Section className="live-video-tab__section live-video-tab__section--scale">
        <span className="live-video-tab__label live-video-tab__label--block">Масштаб</span>
        <div className="live-video-tab__scale-row">
          <Slider
            label="Масштаб"
            min={100}
            max={400}
            step={1}
            value={sliderScale}
            disabled={allLocked}
            onChange={setScalePct}
          />
          <NumberField
            label="Масштаб (%)"
            value={scalePct}
            mixedHint={scalesPct[0]}
            min={100}
            max={400}
            step={1}
            suffix="%"
            width={66}
            disabled={allLocked}
            onCommit={(v) => setScalePct(v, true)}
          />
        </div>
      </Section>

      <Section className="live-video-tab__section live-video-tab__section--mask">
        <div className="live-video-tab__pair-row">
          <span className="live-video-tab__label">Маска</span>
          <Select<LiveVideoMask>
            label="Маска"
            value={maskVal}
            options={LIVE_VIDEO_MASKS.map((m) => ({ value: m.value, label: m.label }))}
            width={122}
            disabled={allLocked}
            onChange={setMask}
          />
        </div>
        <div className={`live-video-tab__pair-row ${isCircle ? "live-video-tab__pair-row--disabled" : ""}`}>
          <span className="live-video-tab__label">Радиус угла</span>
          <NumberField
            label="Радиус угла"
            value={isCircle ? 0 : radiusVal}
            mixedHint={radii[0]}
            min={0}
            max={500}
            step={1}
            suffix="пт"
            width={78}
            disabled={allLocked || isCircle}
            onCommit={setRadius}
          />
        </div>
      </Section>

      <Section className="live-video-tab__section live-video-tab__section--last">
        <div className="live-video-tab__bg-head">
          <Checkbox checked={bgChecked} disabled={allLocked} onChange={toggleBackground}>
            Фон
          </Checkbox>
          <PreviewWell kind={bgPreviewKind} background={bgPreviewCss} />
        </div>
        {bgChecked === true && firstBg ? (
          <div className="live-video-tab__bg-editor">
            <FillControl fill={firstBg} label="Фон" onChange={setBackground} />
          </div>
        ) : null}
      </Section>
    </>
  );
}

/** Прибитая к низу вкладки «Видеотрансляция» кнопка «Управление предпросмотром…» (Keynote 14.5). */
export function LiveVideoFooter() {
  const [open, setOpen] = useState(false);
  const wrapRef = useRef<HTMLDivElement>(null);
  const enabled = useLiveVideoPreview((s) => s.enabled);
  const setEnabled = useLiveVideoPreview((s) => s.setEnabled);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (!wrapRef.current?.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <div className="live-video-footer" ref={wrapRef}>
      {open ? (
        <div className="live-video-preview-pop" role="dialog" aria-label="Управление предпросмотром">
          <Checkbox checked={enabled} onChange={setEnabled}>
            Предпросмотр видеотрансляции
          </Checkbox>
          <p className="live-video-preview-pop__status">
            {enabled
              ? "Камера активна на слайде во время редактирования."
              : "Предпросмотр выключен — камера включится во время показа слайд-шоу."}
          </p>
        </div>
      ) : null}
      <button
        type="button"
        className="push-btn push-btn--footer live-video-footer__btn"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
      >
        Управление предпросмотром…
      </button>
    </div>
  );
}
