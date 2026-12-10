// Формат, когда ничего не выбрано: слайд.
import { useCallback, useState } from "react";

import { useDocument } from "../../../core/store";
import { enterLayoutEditing, execute } from "../../actions";
import { InspIcon } from "../Icons";
import { LayoutPicture, LayoutThumbnails } from "../LayoutThumbnails";
import { Popover } from "../Popover";

import { Body, Heading, useSelection } from "./common";
import { SlideBackground } from "./SlideBackground";
import { SlideDecor } from "./SlideDecor";
import "./slide-animate-document.css";

// ---------- Слайд (ничего не выбрано)

export function SlidePanel() {
  const { presentation, slide } = useSelection();
  const doc = useDocument((s) => s.doc);
  const [picking, setPicking] = useState(false);
  const closePicker = useCallback(() => setPicking(false), []);
  if (!presentation || !slide || !doc) return null;
  const layouts = presentation.theme.layouts;
  const layoutName =
    layouts.find((l) => l.id === slide.layout)?.name ?? slide.layout;
  return (
    <>
      <Heading>Слайд</Heading>
      <Body
        footer={
          <div className="inspector__footer slide-panel__footer">
            <button className="push-btn push-btn--footer slide-panel__edit-layout" onClick={() => void enterLayoutEditing(slide.layout)}>
              Редактировать макет слайда
            </button>
          </div>
        }
      >
        <div className="layout-card__anchor">
          <button className="layout-card" aria-label={`Макет слайда: ${layoutName}`} aria-expanded={picking} onClick={() => setPicking(!picking)}>
            {/* Как у Keynote: миниатюра макета с текстом заполнителей, а не снимок слайда. */}
            <LayoutPicture doc={doc} theme={presentation.theme} layout={slide.layout} className="layout-card__thumb" />
            <span className="layout-card__text">
              <span className="layout-card__caption">Макет слайда</span>
              <span className="layout-card__name">{layoutName}</span>
            </span>
            <span className="layout-card__chevron">{InspIcon.chevronDown()}</span>
          </button>
          {/* Как у Keynote 14.5: окно «Выбор макета» с миниатюрами под карточкой, а не текстовое меню. */}
          {picking ? (
            <Popover onClose={closePicker} className="layout-picker layout-picker--card">
              <div className="popover__title">Выбор макета</div>
              <LayoutThumbnails
                doc={doc}
                theme={presentation.theme}
                onPick={(layout) => {
                  closePicker();
                  void execute({ type: "setSlideLayout", slide: slide.id, layout });
                }}
              />
            </Popover>
          ) : null}
        </div>
        <SlideDecor presentation={presentation} slide={slide} />
        <SlideBackground presentation={presentation} slide={slide} />
      </Body>
    </>
  );
}
