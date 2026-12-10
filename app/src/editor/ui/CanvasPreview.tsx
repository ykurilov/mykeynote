// «Просмотреть» в панели «Анимация»: выбранные анимации играют прямо на холсте,
// поверх слайда, теми же средствами, что и показ. По окончании слой убирается.
import { useEffect, useRef } from "react";

import type { Size } from "../../bindings/Size";
import type { Slide } from "../../bindings/Slide";
import type { Transition } from "../../bindings/Transition";
import { core } from "../../core/api";
import type { DocId } from "../../core/types";
import { buildSchedule, hiddenAfter, previewSchedule } from "../../show/schedule";
import { Animator, createLayer } from "../../show/stage";
import { useEditor } from "../editorState";

export function BuildPreview({ doc, slide, size, builds, nonce, onPlaying }: { doc: DocId; slide: Slide; size: Size; builds: string[]; nonce: number; onPlaying: (on: boolean) => void }) {
  const hostRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const host = hostRef.current!;
    const animator = new Animator();
    let cancelled = false;
    const done = () => {
      if (cancelled) return;
      onPlaying(false);
      if (useEditor.getState().buildPreview?.nonce === nonce) useEditor.setState({ buildPreview: null });
    };
    (async () => {
      const schedule = previewSchedule(slide, builds);
      const svg = await core.renderSlideSvg(doc, slide.id, `preview${nonce}-`);
      if (cancelled) return;
      const layer = createLayer(svg, schedule, hiddenAfter(schedule, 0));
      host.replaceChildren(layer);
      onPlaying(true);
      for (let i = 0; i < schedule.steps.length && !cancelled; i++) {
        await Promise.all([animator.playStep(layer, schedule.steps[i], size), animator.playActions(layer, schedule, i)]);
      }
      // Короткая пауза на итоге, как у Keynote, потом обратно к холсту.
      await new Promise((r) => setTimeout(r, 400));
      done();
    })().catch((e) => {
      console.error(e);
      done();
    });
    return () => {
      cancelled = true;
      animator.finishAll();
      host.replaceChildren();
      onPlaying(false);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc, slide.id, nonce]);
  return <div className="build-preview" ref={hostRef} aria-hidden />;
}

/** «Просмотреть» у перехода, как у Keynote: текущий слайд (с уже сыгранными анимациями)
 *  сменяется тем, к которому ведёт его переход. Если уходить некуда — уходит в чёрный экран. */
export function TransitionPreview({ doc, slide, next, transition, nonce, onPlaying }: { doc: DocId; slide: Slide; next: Slide | null; transition: Transition; nonce: number; onPlaying: (on: boolean) => void }) {
  const hostRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const host = hostRef.current!;
    const animator = new Animator();
    let cancelled = false;
    const done = () => {
      if (cancelled) return;
      onPlaying(false);
      if (useEditor.getState().transitionPreview?.nonce === nonce) useEditor.setState({ transitionPreview: null });
    };
    (async () => {
      const outSchedule = buildSchedule(slide);
      const outSvg = await core.renderSlideSvg(doc, slide.id, `tout${nonce}-`);
      const outgoing = createLayer(outSvg, outSchedule, hiddenAfter(outSchedule, outSchedule.steps.length), outSchedule.steps.length);
      let incoming: HTMLDivElement;
      if (next) {
        const inSchedule = buildSchedule(next);
        const inSvg = await core.renderSlideSvg(doc, next.id, `tin${nonce}-`);
        incoming = createLayer(inSvg, inSchedule, hiddenAfter(inSchedule, 0));
      } else {
        incoming = document.createElement("div");
        incoming.className = "show-layer";
        incoming.style.background = "#000";
      }
      if (cancelled) return;
      host.replaceChildren(outgoing, incoming);
      onPlaying(true);
      await animator.playTransition(host, outgoing, incoming, transition, next ? { from: slide, to: next } : undefined);
      outgoing.remove();
      await new Promise((r) => setTimeout(r, 400));
      done();
    })().catch((e) => {
      console.error(e);
      done();
    });
    return () => {
      cancelled = true;
      animator.finishAll();
      host.replaceChildren();
      onPlaying(false);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc, slide.id, nonce]);
  return <div className="build-preview" ref={hostRef} aria-hidden />;
}
