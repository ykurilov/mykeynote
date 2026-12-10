// Ответ ядра на направление абзаца для тестов (в приложении отвечает TextDirection::of_text_decided):
// латиница — слева направо, иврит и арабский — справа налево, остальное направления не решает.
import type { TextDirectionAnswer } from "./textDirections";

export function testDirectionAnswer(text: string): TextDirectionAnswer {
  for (let i = 0; i < text.length; i++) {
    if (/[A-Za-z]/.test(text[i])) return { direction: "ltr", decidedBy: i + 1 };
    if (/[֐-׿؀-ۿ]/.test(text[i])) return { direction: "rtl", decidedBy: i + 1 };
  }
  return { direction: "ltr", decidedBy: null };
}
