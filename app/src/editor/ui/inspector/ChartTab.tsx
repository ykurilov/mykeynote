// Формат → Диаграмма (выбрана одна диаграмма). Состав и порядок — как у Keynote:
// стили (две страницы по шесть), «Параметры», «Шрифт диаграммы», «Цвета диаграммы»,
// «Закругленные углы», «Зазоры», «Стиль фона и границ», «Тень», «Тип диаграммы».
// Данные правятся окном с кнопки «Редактировать» под диаграммой на холсте.
import { useState } from "react";
import type { ChartKind } from "../../../bindings/ChartKind";
import type { ChartLook } from "../../../bindings/ChartLook";
import type { ChartObject } from "../../../bindings/ChartObject";
import type { SlideObject } from "../../../bindings/SlideObject";
import { seal, updateObjects } from "../../actions";
import { useEditor } from "../../editorState";
import {
  CHART_KINDS,
  CHART_STYLES_PER_PAGE,
  CHART_TYPE_LABELS,
  chartColors,
  chartLook,
  chartPalette,
  chartStyles,
  hasBars,
  isRoundChart,
  withChartLook,
} from "../../logic/chart";
import { fontFaceLabel } from "../../logic/fontFaceLabel";
import { labelState, withCaption, withTitle } from "../../logic/objectLabels";
import { useDocument } from "../../../core/store";
import { Checkbox, ColorWell, NumberField, Row, Section, Select, Slider } from "../controls";
import { currentFace, useFontFaces } from "./text/useFontFaces";
import { docColorCss } from "../../logic/docColor";
import { ChartStyleThumb } from "./ChartStyleThumb";

/** Записать диаграмму объекта `id` (одна строка в «Отменить»; частые правки склеиваются). */
export function commitChart(id: string, next: ChartObject, label: string, coalesceKey?: string) {
  return updateObjects((o) => (o.content.type === "chart" ? { ...o, content: { type: "chart", ...next } } : o), { ids: [id], label, coalesceKey });
}

const DROP_SHADOW = { color: "#00000059", offsetX: 0, offsetY: 8, blur: 24 };
const pct = (v: number) => Math.round(v * 100);

const pageArrow = (back: boolean) => (
  <svg width="7" height="12" viewBox="0 0 7 12" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
    <path d={back ? "M6 1 1 6l5 5" : "M1 1l5 5-5 5"} />
  </svg>
);

function ChartStylePages({ kind, styles, chosen, onPick }: { kind: ChartKind; styles: string[][]; chosen: number; onPick: (colors: string[]) => void }) {
  const pages = Math.ceil(styles.length / CHART_STYLES_PER_PAGE);
  const [page, setPage] = useState<number | null>(null);
  const current = Math.min(page ?? Math.max(0, Math.floor(chosen / CHART_STYLES_PER_PAGE)), pages - 1);
  const turn = (step: number) => setPage((current + step + pages) % pages);
  const shown = styles.slice(current * CHART_STYLES_PER_PAGE, (current + 1) * CHART_STYLES_PER_PAGE);
  return (
    <div className="style-grid-block style-grid-block--chart">
      <button className="style-grid__page style-grid__page--back" title="Предыдущие стили" aria-label="Предыдущие стили" onClick={() => turn(-1)}>
        {pageArrow(true)}
      </button>
      <button className="style-grid__page style-grid__page--next" title="Следующие стили" aria-label="Следующие стили" onClick={() => turn(1)}>
        {pageArrow(false)}
      </button>
      <div className="style-grid style-grid--chart" role="group" aria-label="Стили диаграммы">
        {shown.map((colors, i) => {
          const n = current * CHART_STYLES_PER_PAGE + i;
          return (
            <button key={n} className="style-grid__cell" title={`Стиль диаграммы ${n + 1}`} aria-label={`Стиль диаграммы ${n + 1}`} aria-pressed={n === chosen} onClick={() => onPick(colors)}>
              <ChartStyleThumb kind={kind} colors={colors} />
            </button>
          );
        })}
      </div>
      <div className="style-grid__caption">Стили диаграммы</div>
      <div className="style-grid__dots" aria-hidden>
        {Array.from({ length: pages }, (_, i) => (
          <span key={i} className={`style-grid__dot ${i === current ? "style-grid__dot--on" : ""}`} />
        ))}
      </div>
    </div>
  );
}

export function ChartTab({ object }: { object: SlideObject }) {
  const theme = useDocument((s) => s.presentation?.theme);
  const fonts = useEditor((s) => s.fonts);
  const [colorsOpen, setColorsOpen] = useState(false);
  const chart = object.content.type === "chart" ? (({ type: _t, ...c }) => c)(object.content) : null;
  const look = chart ? chartLook(chart) : null;
  const themeFont = theme?.textStyles.body.charStyle.fontFamily ?? "Helvetica Neue";
  const family = look?.fontFamily ?? themeFont;
  const faces = useFontFaces(family);
  if (!chart || !look) return null;

  const accents = chartPalette(theme?.palette);
  const round = isRoundChart(chart.kind);
  // Состав вкладки по типу, как у Keynote (s42): у линий нет «Цветов диаграммы»; скругление и зазоры — только у столбцов и полос.
  const line = chart.kind === "line";
  const bars = hasBars(chart.kind);
  const names = round ? chart.categories : chart.series.map((s) => s.name);
  const colors = chartColors(chart, accents);
  const styles = chartStyles(accents);
  const chosen = styles.findIndex((s) => colors.every((c, i) => c.slice(0, 7).toLowerCase() === s[i % s.length]));

  const commit = (next: ChartObject, label: string, coalesce?: string) => void commitChart(object.id, next, label, coalesce).then(() => { if (!coalesce) seal(); });
  const setLook = (patch: Partial<ChartLook>, label: string, coalesce?: string) => commit(withChartLook(chart, patch), label, coalesce);
  const changeObject = (f: (o: SlideObject) => SlideObject, label: string) => void updateObjects(f, { ids: [object.id], label }).then(() => seal());
  const pickStyle = (palette: string[]) =>
    commit({ ...chart, colors: Array.from({ length: names.length }, (_, i) => palette[i % palette.length]) }, "Стиль диаграммы");

  const faceName = currentFace(faces, look.bold ? 700 : 400, look.italic)?.name ?? (look.bold ? (look.italic ? "Жирный курсив" : "Жирный") : look.italic ? "Курсив" : "Обычный");
  const faceOptions = faces.length ? faces.map((f) => ({ value: f.name, label: fontFaceLabel(f.name) })) : [{ value: faceName, label: faceName }];
  const familyOptions = [...new Set([family, ...fonts])].map((f) => ({ value: f, label: f }));

  return (
    <>
      <Section className="insp-section--styles">
        <ChartStylePages kind={chart.kind} styles={styles} chosen={chosen} onPick={pickStyle} />
      </Section>

      <Section className="chart-section--options" title="Параметры">
        <div className="tbl-options chart-options">
          <Checkbox checked={labelState([object], "title")} onChange={(v) => changeObject((o) => withTitle(o, v), v ? "показ заголовка" : "скрытие заголовка")}>
            Заголовок
          </Checkbox>
          <Checkbox checked={labelState([object], "caption")} onChange={(v) => changeObject((o) => withCaption(o, v), v ? "показ подписи" : "скрытие подписи")}>
            Подпись
          </Checkbox>
          {round ? null : (
            <Checkbox checked={look.border} onChange={(border) => setLook({ border }, "Граница")}>
              Граница
            </Checkbox>
          )}
          <Checkbox checked={chart.legend} onChange={(legend) => commit({ ...chart, legend }, "Легенда")}>
            Легенда
          </Checkbox>
        </div>
      </Section>

      <Section className="chart-section--font" title="Шрифт диаграммы">
        <div className="insp-line">
          <Select label="Шрифт диаграммы" width="100%" value={family} options={familyOptions} onChange={(f) => setLook({ fontFamily: f === themeFont ? undefined : f }, "Шрифт диаграммы")} />
        </div>
        <div className="insp-line insp-line--ends">
          <Select
            label="Начертание шрифта диаграммы"
            width={164}
            value={faceName}
            options={faceOptions}
            onChange={(name) => {
              const f = faces.find((x) => x.name === name);
              if (f) setLook({ bold: f.weight >= 600, italic: f.italic }, "Начертание шрифта");
            }}
          />
          <div className="segmented tbl-font" role="group" aria-label="Размер шрифта диаграммы">
            {([-1, 1] as const).map((dir) => (
              <button
                key={dir}
                className="segmented__item"
                aria-label={dir < 0 ? "Уменьшить шрифт" : "Увеличить шрифт"}
                title={dir < 0 ? "Уменьшить шрифт" : "Увеличить шрифт"}
                disabled={dir < 0 ? look.fontScale <= 0.25 : look.fontScale >= 4}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => setLook({ fontScale: Math.min(4, Math.max(0.25, Math.round((look.fontScale + dir * 0.1) * 100) / 100)) }, "Размер шрифта")}
              >
                <span className={dir < 0 ? "tbl-font__small" : "tbl-font__big"}>A</span>
              </button>
            ))}
          </div>
        </div>
      </Section>

      {line ? null : (
      <Section className="chart-section--colors">
        <Row label="Цвета диаграммы">
          <button className="push-btn chart-colors__button" aria-label="Цвета диаграммы" aria-expanded={colorsOpen} onClick={() => setColorsOpen(!colorsOpen)}>
            <span className="chart-colors__grid" aria-hidden>
              {(chosen >= 0 ? styles[chosen] : [...colors, ...accents]).slice(0, 6).map((c, i) => (
                <span key={i} style={{ background: docColorCss(c) }} />
              ))}
            </span>
          </button>
        </Row>
        {colorsOpen ? (
          <div className="chart-colors" role="group" aria-label="Наборы цветов">
            {styles.map((palette, n) => (
              <button key={n} className="chart-colors__set" aria-label={`Набор цветов ${n + 1}`} aria-pressed={n === chosen} onClick={() => { pickStyle(palette); setColorsOpen(false); }}>
                <span className="chart-colors__strip" aria-hidden>
                  {palette.map((c, i) => (
                    <span key={i} style={{ background: docColorCss(c) }} />
                  ))}
                </span>
              </button>
            ))}
          </div>
        ) : null}
      </Section>

      )}

      {bars ? (
        <Section className="chart-section--corners" title="Закругленные углы" collapsible>
          <div className="insp-line insp-line--ends">
            <Slider label="Радиус угла" min={0} max={100} value={pct(look.cornerRadius)} onChange={(v, final) => setLook({ cornerRadius: v / 100 }, "Закругленные углы", final ? undefined : `chart-corner:${object.id}`)} />
            <NumberField label="Радиус угла" value={pct(look.cornerRadius)} min={0} max={100} suffix="%" width={65} onCommit={(v) => setLook({ cornerRadius: v / 100 }, "Закругленные углы")} />
          </div>
          <Checkbox checked={look.outerCornersOnly} onChange={(outerCornersOnly) => setLook({ outerCornersOnly }, "Только внешние углы")}>
            Только внешние углы
          </Checkbox>
        </Section>
      ) : null}

      {bars ? (
        <Section className="chart-section--fold" title="Зазоры" collapsible startCollapsed>
          <Row label="Между столбцами">
            <NumberField label="Зазор между столбцами" value={pct(look.barGap)} min={0} max={500} suffix="%" width={62} onCommit={(v) => setLook({ barGap: v / 100 }, "Зазоры")} />
          </Row>
          <Row label="Между наборами">
            <NumberField label="Зазор между наборами" value={pct(look.setGap)} min={0} max={500} suffix="%" width={62} onCommit={(v) => setLook({ setGap: v / 100 }, "Зазоры")} />
          </Row>
        </Section>
      ) : null}

      <Section className="chart-section--fold" title={round ? "Фон" : "Стиль фона и границ"} collapsible startCollapsed>
        <div className="insp-line insp-line--ends">
          <Select
            label="Фон диаграммы"
            width={140}
            value={look.background ? "color" : "none"}
            options={[
              { value: "none", label: "Нет заливки" },
              { value: "color", label: "Заливка цветом" },
            ]}
            onChange={(v) => setLook({ background: v === "color" ? "#ffffff" : undefined }, "Фон диаграммы")}
          />
          {look.background ? <ColorWell label="Цвет фона диаграммы" value={look.background} onChange={(c) => setLook({ background: c }, "Фон диаграммы", `chart-bg:${object.id}`)} /> : null}
        </div>
        <div className="insp-line insp-line--ends">
          <Select
            label="Граница диаграммы"
            width={140}
            value={look.stroke ? "line" : "none"}
            options={[
              { value: "none", label: "Нет линии" },
              { value: "line", label: "Линия" },
            ]}
            onChange={(v) => setLook({ stroke: v === "line" ? { color: "#000000", width: 1, dash: "solid" } : undefined }, "Граница диаграммы")}
          />
          {look.stroke ? (
            <>
              <ColorWell label="Цвет границы диаграммы" value={look.stroke.color} onChange={(c) => setLook({ stroke: { ...look.stroke!, color: c } }, "Граница диаграммы", `chart-stroke:${object.id}`)} />
              <NumberField label="Толщина границы диаграммы" value={look.stroke.width} min={0.5} max={30} step={0.5} suffix="пт" width={62} onCommit={(w) => setLook({ stroke: { ...look.stroke!, width: w } }, "Граница диаграммы")} />
            </>
          ) : null}
        </div>
      </Section>

      <Section className="chart-section--fold" title="Тень" collapsible startCollapsed>
        <div className="insp-line">
          <Select
            label="Тень"
            width="100%"
            value={object.shadow ? "drop" : "none"}
            options={[
              { value: "none", label: "Нет тени" },
              { value: "drop", label: "Падающая тень" },
            ]}
            onChange={(v) => changeObject((o) => ({ ...o, shadow: v === "drop" ? DROP_SHADOW : undefined }), "Тень")}
          />
        </div>
      </Section>

      <Section className="chart-section--type" title="Тип диаграммы">
        <div className="insp-line">
          <Select<ChartKind>
            label="Тип диаграммы"
            width={240}
            value={chart.kind}
            options={CHART_KINDS.map((k) => ({ value: k.id, label: CHART_TYPE_LABELS[k.id] }))}
            onChange={(kind) => commit({ ...chart, kind }, "Тип диаграммы")}
          />
        </div>
      </Section>
    </>
  );
}
