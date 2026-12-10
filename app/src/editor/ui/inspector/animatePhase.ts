// Открытая вкладка инспектора «Анимация» (Сборка, Действие, Разборка): общая, чтобы окно «Порядок»
// могло переключить её, как Keynote 14.5 после удаления строки.
import { create } from "zustand";
import type { BuildPhase } from "../../../bindings/BuildPhase";

export const useAnimatePhase = create<{ phase: BuildPhase; setPhase: (phase: BuildPhase) => void }>((set) => ({
  phase: "in",
  setPhase: (phase) => set({ phase }),
}));
