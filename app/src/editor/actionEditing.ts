// Какое действие сейчас открыто во вкладке «Действие»: его путь рисуется на холсте.
import { create } from "zustand";

export const useActionEditing = create<{ buildId: string | null; setBuildId: (id: string | null) => void }>((set) => ({
  buildId: null,
  setBuildId: (buildId) => set({ buildId }),
}));
