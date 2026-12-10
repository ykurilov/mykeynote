// Объекты в буфере обмена: свой тип данных и JSON-текст как запасной путь.
import type { SlideObject } from "../../bindings/SlideObject";

export const CLIPBOARD_MIME = "application/x-mykeynote-objects";
const MARK = "mykeynote/objects@1";

export interface ClipboardObjects {
  objects: SlideObject[];
  sourceSlide: string;
}

export function serializeObjects(
  objects: SlideObject[],
  sourceSlide: string,
): string {
  return JSON.stringify({ format: MARK, sourceSlide, objects });
}

function stripLegacyMediaFields(obj: unknown): SlideObject {
  if (!obj || typeof obj !== "object") return obj as SlideObject;
  const o = obj as Record<string, unknown>;
  const content = o.content as Record<string, unknown> | undefined;
  if (!content || typeof content !== "object") return obj as SlideObject;
  if ((content.type === "video" || content.type === "audio") && "startOnClick" in content) {
    const { startOnClick: _legacy, ...rest } = content;
    return { ...o, content: rest } as unknown as SlideObject;
  }
  if (content.type === "group" && Array.isArray(content.objects)) {
    return {
      ...o,
      content: { ...content, objects: content.objects.map(stripLegacyMediaFields) },
    } as unknown as SlideObject;
  }
  return obj as SlideObject;
}

export function parseClipboard(text: string): ClipboardObjects | null {
  try {
    const v = JSON.parse(text);
    if (v?.format !== MARK || !Array.isArray(v.objects)) return null;
    return {
      objects: v.objects.map(stripLegacyMediaFields),
      sourceSlide: String(v.sourceSlide ?? ""),
    };
  } catch {
    return null;
  }
}
