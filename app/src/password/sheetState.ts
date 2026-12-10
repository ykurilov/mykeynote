// Какой лист пароля открыт в этом окне.
import { create } from "zustand";

import type { SheetMode } from "./logic";

export const usePasswordSheet = create<{ mode: SheetMode | null; open(mode: SheetMode): void; close(): void }>((set) => ({
  mode: null,
  open: (mode) => set({ mode }),
  close: () => set({ mode: null }),
}));
