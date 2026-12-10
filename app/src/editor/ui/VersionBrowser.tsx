// «Файл › Вернуть к версии › Просмотреть все версии…», как у Keynote: окно уходит на
// весь экран, фон — размытые обои рабочего стола. Слева нынешний документ, справа
// выбранная версия, оба целым окном редактора (за версией — стопка более старых),
// справа по краю — шкала версий. «Восстановить» возвращает версию в документ и файл
// одним шагом отмены; «Готово» и Esc — выход без изменений. ↑ — версия старше, ↓ — новее.
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

import type { VersionInfo } from "../../bindings/VersionInfo";
import { previewUrl } from "../../core/preview";
import { useDocument } from "../../core/store";
import type { DocId } from "../../core/types";
import { useEditor } from "../editorState";
import { holdFullscreen } from "../logic/fullscreenHold";
import { versionDay, versionLabel } from "../logic/versionLabel";
import { versionWindows, type Size } from "../logic/versionWindows";

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** Сколько версий держать открытыми для показа: листать назад — без новой загрузки. */
const KEPT_PREVIEWS = 4;

type Preview = { doc: DocId } | { error: string };

/** Окно документа в окне версий: окно редактора в масштабе, с кнопками и названием окна. */
function DocumentWindow({ src, size, scale, name, current }: { src?: string; size: Size; scale: number; name: string; current?: boolean }) {
  return (
    <div className={`versions__window${current ? " versions__window--current" : ""}`} style={{ "--window-scale": scale } as React.CSSProperties}>
      {src ? (
        <iframe
          className="versions__frame"
          src={src}
          title={current ? "Текущий документ" : "Версия"}
          tabIndex={-1}
          style={{ width: size.width, height: size.height, transform: `scale(${scale})` }}
        />
      ) : null}
      <span className="versions__title">{name}</span>
      <span className="versions__lights" aria-hidden="true">
        <i />
        <i />
        <i />
      </span>
    </div>
  );
}

function useScreenSize(): Size {
  const [size, setSize] = useState<Size>({ width: window.innerWidth, height: window.innerHeight });
  useEffect(() => {
    const onResize = () => setSize({ width: window.innerWidth, height: window.innerHeight });
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);
  return size;
}

export function VersionBrowser({ doc, name, slide, windowSize, onClose }: { doc: DocId; name: string; slide?: string | null; windowSize: Size; onClose: () => void }) {
  const [versions, setVersions] = useState<VersionInfo[] | null>(null);
  const [listError, setListError] = useState<string | null>(null);
  const [picked, setPicked] = useState(0);
  const [previews, setPreviews] = useState<Record<string, Preview>>({});
  const [restoreError, setRestoreError] = useState<string | null>(null);
  const [backdrop, setBackdrop] = useState<string | null>(null);
  // Каждая версия открывается один раз, пока окно версий открыто; лишние закрываются.
  const opened = useRef(new Map<string, DocId | null>());
  const version = versions?.[picked];
  const preview = version ? previews[version.id] : undefined;
  const screen = useScreenSize();
  const frame = versionWindows(screen, windowSize);

  useEffect(() => {
    void invoke<VersionInfo[]>("doc_versions", { doc }).then(setVersions, (e) => {
      setListError(message(e));
      setVersions([]);
    });
    void invoke<string | null>("versions_backdrop").then((url) => setBackdrop(url ?? null), () => {});
  }, [doc]);

  useEffect(() => {
    if (!version || opened.current.has(version.id)) return;
    const id = version.id;
    opened.current.set(id, null);
    void invoke<DocId>("version_preview_open", { doc, version: id }).then(
      (preview) => {
        if (!opened.current.has(id)) {
          void invoke("version_preview_close", { preview }).catch(() => {});
          return;
        }
        opened.current.set(id, preview);
        setPreviews((p) => ({ ...p, [id]: { doc: preview } }));
      },
      (e) => setPreviews((p) => ({ ...p, [id]: { error: message(e) } })),
    );
    // Самые давние из открытых — закрыть, кроме показанной.
    for (const [old, preview] of [...opened.current].slice(0, Math.max(opened.current.size - KEPT_PREVIEWS, 0))) {
      if (old === id) continue;
      opened.current.delete(old);
      if (preview) void invoke("version_preview_close", { preview }).catch(() => {});
      setPreviews(({ [old]: _, ...rest }) => rest);
    }
  }, [doc, version]);

  useEffect(
    () => () => {
      for (const preview of opened.current.values()) if (preview) void invoke("version_preview_close", { preview }).catch(() => {});
      opened.current.clear();
    },
    [],
  );

  useEffect(() => setRestoreError(null), [picked]);

  const restore = async () => {
    if (!version) return;
    try {
      await invoke("doc_restore_version", { doc, version: version.id });
      onClose();
    } catch (e) {
      setRestoreError(message(e));
    }
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      else if (e.key === "ArrowUp") setPicked((i) => Math.min(i + 1, (versions?.length ?? 1) - 1));
      else if (e.key === "ArrowDown") setPicked((i) => Math.max(i - 1, 0));
      else return;
      e.preventDefault();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [onClose, versions]);

  const older = Math.min((versions?.length ?? 0) - picked - 1, 3);
  const pane = { width: frame.width, height: frame.height } as React.CSSProperties;
  return (
    <div className="versions" role="dialog" aria-label="Версии" style={{ "--versions-gap": `${frame.gap}px` } as React.CSSProperties}>
      <div className="versions__backdrop" style={backdrop ? { backgroundImage: `url("${backdrop}")` } : undefined} />
      <div className="versions__panes">
        <section className="versions__pane versions__pane--current">
          <div className="versions__stack" style={pane}>
            <DocumentWindow src={previewUrl(doc, slide)} size={windowSize} scale={frame.scale} name={name} current />
          </div>
          <div className="versions__footer">
            <p className="versions__caption">Текущий документ</p>
            <button type="button" className="versions__button" onClick={onClose}>
              Готово
            </button>
          </div>
        </section>
        <section className="versions__pane versions__pane--version">
          <div className="versions__stack" style={pane}>
            {listError ? (
              <p className="versions__empty" role="alert">
                Не удалось загрузить версии: {listError}
              </p>
            ) : versions && !version ? (
              <p className="versions__empty">Версий пока нет: они появляются при сохранении изменений.</p>
            ) : (
              <>
                {Array.from({ length: Math.max(older, 0) }, (_, i) => (
                  <div key={i} className="versions__behind" style={{ "--depth": older - i } as React.CSSProperties} />
                ))}
                {preview && "error" in preview ? (
                  <div className="versions__window">
                    <p className="versions__empty" role="alert">
                      Не удалось открыть версию: {preview.error}
                    </p>
                  </div>
                ) : (
                  <DocumentWindow key={version?.id} src={preview ? previewUrl(preview.doc) : undefined} size={windowSize} scale={frame.scale} name={name} />
                )}
                <div className="versions__arrows">
                  <button type="button" className="versions__arrow" aria-label="Более ранняя версия" disabled={picked >= (versions?.length ?? 1) - 1} onClick={() => setPicked((i) => i + 1)}>
                    ⌃
                  </button>
                  <button type="button" className="versions__arrow versions__arrow--down" aria-label="Более поздняя версия" disabled={picked <= 0} onClick={() => setPicked((i) => i - 1)}>
                    ⌃
                  </button>
                </div>
              </>
            )}
          </div>
          <div className="versions__footer versions__footer--version">
            {version ? (
              <button type="button" className="versions__button" onClick={() => void restore()}>
                Восстановить
              </button>
            ) : null}
            <p className="versions__caption">{version ? versionLabel(version.savedAt) : ""}</p>
            {restoreError ? (
              <p className="versions__error" role="alert">
                Не удалось восстановить: {restoreError}
              </p>
            ) : null}
          </div>
        </section>
      </div>
      {versions?.length ? (
        <nav className="versions__timeline" aria-label="Шкала версий">
          {versions.map((v, i) => {
            // Подпись дня — только над его версиями (у самой ранней), как у Keynote.
            const day = versionDay(v.savedAt);
            const firstOfDay = i === versions.length - 1 || versionDay(versions[i + 1].savedAt) !== day;
            return (
              <button key={v.id} type="button" className={`versions__tick${i === picked ? " versions__tick--picked" : ""}`} title={versionLabel(v.savedAt)} aria-label={versionLabel(v.savedAt)} onClick={() => setPicked(i)}>
                {firstOfDay ? <span className="versions__tick-label">{day}</span> : null}
              </button>
            );
          })}
          <span className="versions__ticks-rest" aria-hidden="true" />
        </nav>
      ) : null}
    </div>
  );
}

/** Окно версий уходит на весь экран, как у Keynote, а закрываясь, возвращает окно как было. */
function useFullscreenWhileOpen(): Size | null {
  const [windowSize, setWindowSize] = useState<Size | null>(null);
  useEffect(() => {
    // Размер окна документа — до перехода на весь экран: таким окно и показывается.
    setWindowSize({ width: window.innerWidth, height: window.innerHeight });
    if (!("__TAURI_INTERNALS__" in window)) return;
    return holdFullscreen(getCurrentWindow());
  }, []);
  return windowSize;
}

/** Название окна документа, как в его строке заголовка: имя файла или «Без названия N». */
const windowName = (summary: { title: string; path?: string } | null) => summary?.path?.split("/").pop() ?? summary?.title ?? "";

function OpenVersionBrowser({ doc }: { doc: DocId }) {
  const windowSize = useFullscreenWhileOpen();
  const slide = useDocument((s) => s.currentSlide);
  const name = useDocument((s) => windowName(s.summary));
  if (!windowSize) return null;
  return <VersionBrowser doc={doc} name={name} slide={slide} windowSize={windowSize} onClose={() => useEditor.getState().set({ versionsOpen: false })} />;
}

/** Место окна версий в окне редактора: открывает его меню «Файл». */
export function VersionBrowserHost() {
  const open = useEditor((s) => s.versionsOpen);
  const doc = useDocument((s) => s.doc);
  if (!open || !doc) return null;
  return <OpenVersionBrowser doc={doc} />;
}
