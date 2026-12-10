// Инспектор пера, как у Keynote: серый заголовок «Стиль» без вкладок и панель линии.
// Пока рисуют — правки идут в вид будущей линии (penActions → draft),
// пока правят точки — в саму фигуру.
import type { SlideObject } from "../../../bindings/SlideObject";
import { editPenDraft, usePenMode } from "../../penActions";
import { Body, Heading } from "./common";
import { StyleTab } from "./StyleTab";

export function PenStylePanel({ objects }: { objects: SlideObject[] }) {
  const mode = usePenMode((s) => s.mode);
  const draft = mode?.kind === "draw" ? mode.draft : undefined;
  const edited = mode?.kind === "edit" ? objects.filter((o) => o.id === mode.object) : [];
  if (!draft && !edited.length) return null;
  return (
    <>
      <Heading>Стиль</Heading>
      <Body>{draft ? <StyleTab objects={[draft]} apply={editPenDraft} /> : <StyleTab objects={edited} />}</Body>
    </>
  );
}
