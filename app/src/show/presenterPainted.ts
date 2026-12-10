const DRAWN_SLIDE = ".presenter__slide-svg svg";

/** Адреса фото на нарисованных слайдах докладчика. */
function slidePhotos(root: ParentNode): string[] {
  return [...root.querySelectorAll(`${DRAWN_SLIDE} image`)].map((image) => image.getAttribute("href") ?? image.getAttributeNS("http://www.w3.org/1999/xlink", "href") ?? "").filter(Boolean);
}

/** Раскодировать фото заранее: SVG рисует фото позже текста, и окно вышло бы со слайдом без фото. */
function decodePhotos(sources: string[]): Promise<unknown> {
  return Promise.all(
    sources.map((src) => {
      const image = new Image();
      image.src = src;
      return image.decode().catch(() => undefined);
    }),
  );
}

/**
 * Позвать `onDrawn` один раз, когда в окне докладчика нарисован слайд с фото: тогда окно можно показать.
 * Возвращает отмену слежки.
 */
export function whenPresenterDrawn(root: ParentNode & Node, onDrawn: () => void): () => void {
  let done = false;
  const fire = () => {
    if (done) return;
    done = true;
    seen.disconnect();
    void decodePhotos(slidePhotos(root)).then(() => requestAnimationFrame(() => requestAnimationFrame(onDrawn)));
  };
  const seen = new MutationObserver(() => root.querySelector(DRAWN_SLIDE) && fire());
  seen.observe(root, { childList: true, subtree: true });
  if (root.querySelector(DRAWN_SLIDE)) fire();
  return () => {
    done = true;
    seen.disconnect();
  };
}
