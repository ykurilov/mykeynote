// Следит за шириной окна и прячет/возвращает правую панель по правилу Keynote (logic/narrowInspector).
import { useEffect, useRef } from "react";
import { useEditor, type InspectorTab } from "../editorState";
import { inspectorOnResize } from "../logic/narrowInspector";

export function useNarrowInspector() {
  const hiddenByWidth = useRef<InspectorTab | null>(null);
  useEffect(() => {
    const check = () => {
      const { inspector, set } = useEditor.getState();
      const next = inspectorOnResize({ width: window.innerWidth, inspector, hiddenByWidth: hiddenByWidth.current });
      hiddenByWidth.current = next.hiddenByWidth;
      if (next.inspector !== inspector) set({ inspector: next.inspector });
    };
    check();
    window.addEventListener("resize", check);
    return () => window.removeEventListener("resize", check);
  }, []);
}
