// Вкладка «Видео из интернета» инспектора «Формат» (по замеру Keynote 14.5):
// - По центру: название, сервис, синий URL, кнопка «Заменить» (83×22) и примечание о стороннем содержимом
// - «Заголовок» («Вверху» / «Внизу») и «Подпись» (общий LabelsSection)
// - «Загружать видео по нажатию» (по умолчанию включено; при выключении плеер загружается сразу)
// Поле `description` сохранено в модели, PDF (alt-текст) и у агента, но в инспекторе его нет, как в Keynote 14.5.
import type { SlideObject } from "../../../bindings/SlideObject";
import type { WebVideoObject } from "../../../bindings/WebVideoObject";
import { WEB_VIDEO_DISCLAIMER, webVideoProviderName } from "../../logic/webVideo";
import { editMediaObjects, openReplaceWebVideoModal } from "../../mediaActions";
import { Checkbox, Section } from "../controls";
import { LabelsSection } from "./LabelsSection";
import "../web-video.css";

function webVideoItems(objects: SlideObject[]): SlideObject[] {
  return objects.filter((o) => o.content.type === "webVideo");
}

function contentOf(o: SlideObject | undefined): WebVideoObject | null {
  return o && o.content.type === "webVideo" ? o.content : null;
}

function loadOnClickOf(c: WebVideoObject): boolean {
  return c.loadOnClick !== false;
}

export function WebVideoTab({ objects }: { objects: SlideObject[] }) {
  const items = webVideoItems(objects);
  const first = items[0];
  const firstContent = contentOf(first);
  const single = items.length === 1 ? first : null;
  const singleContent = contentOf(single ?? undefined);

  if (!first || !firstContent) return null;

  const ids = items.map((o) => o.id);
  const allLocked = items.every((o) => o.locked);
  const onCount = items.filter((o) => {
    const c = contentOf(o);
    return c ? loadOnClickOf(c) : true;
  }).length;
  const loadOnClickState: boolean | "mixed" =
    onCount === 0 ? false : onCount === items.length ? true : "mixed";

  const setLoadOnClick = (loadOnClick: boolean) =>
    void editMediaObjects(
      ids,
      "loadOnClick",
      (o) => (o.content.type === "webVideo" ? { ...o, content: { ...o.content, loadOnClick } } : o),
      true,
      "Загружать видео по нажатию",
    );

  const providerLabel = singleContent ? webVideoProviderName(singleContent.provider) : null;
  const authorLabel = singleContent?.author?.trim() || providerLabel;
  const titleText = singleContent
    ? singleContent.title?.trim() || providerLabel
    : `Видео из интернета: ${items.length}`;

  return (
    <>
      <Section className="web-video-tab__head-section">
        <div className="web-video-tab__summary">
          <div className="web-video-tab__title" title={singleContent?.title ?? singleContent?.url}>
            {titleText}
          </div>
          {singleContent && (singleContent.title?.trim() || singleContent.author?.trim()) ? (
            <div className="web-video-tab__provider">{authorLabel}</div>
          ) : null}
          {singleContent ? (
            <div className="web-video-tab__url" title={singleContent.url}>
              {singleContent.url}
            </div>
          ) : null}
          <button
            type="button"
            className="push-btn web-video-tab__replace"
            title="Выберите видео из интернета для замены выбранного видео."
            disabled={!single || single.locked}
            onClick={() => single && openReplaceWebVideoModal(single.id)}
          >
            Заменить
          </button>
          <p className="web-video-tab__disclaimer">{WEB_VIDEO_DISCLAIMER}</p>
        </div>
      </Section>

      <LabelsSection objects={items} />

      <Section className="web-video-tab__load-section">
        <Checkbox checked={loadOnClickState} disabled={allLocked} onChange={setLoadOnClick}>
          Загружать видео по нажатию
        </Checkbox>
      </Section>
    </>
  );
}
