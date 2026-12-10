// Связь обзора функций в инспекторе с открытым редактором формулы: пока редактор
// открыт, здесь его «вставить функцию в место курсора».
import { create } from "zustand";

export const useFormulaInsert = create<{ insert: ((name: string) => void) | null }>(() => ({ insert: null }));
