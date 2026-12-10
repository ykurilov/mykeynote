// Начертания выбранного шрифта: спрашиваем у ядра один раз на гарнитуру.
import { useEffect, useState } from "react";

import type { FontFace } from "../../../../bindings/FontFace";
import { core } from "../../../../core/api";

const cache = new Map<string, Promise<FontFace[]>>();

function facesOf(family: string): Promise<FontFace[]> {
  let found = cache.get(family);
  if (!found) {
    found = core.fontFaces(family).catch(() => []);
    cache.set(family, found);
  }
  return found;
}

/** Список начертаний; пока ответа нет или шрифтов несколько («mixed») — пусто. */
export function useFontFaces(family: string | "mixed"): FontFace[] {
  const [faces, setFaces] = useState<FontFace[]>([]);
  useEffect(() => {
    if (family === "mixed") return setFaces([]);
    let alive = true;
    void facesOf(family).then((f) => alive && setFaces(f));
    return () => {
      alive = false;
    };
  }, [family]);
  return faces;
}

/** Начертание, которое лучше всего подходит под вес и курсив из стиля. */
export function currentFace(
  faces: FontFace[],
  weight: number | "mixed",
  italic: boolean | "mixed",
): FontFace | undefined {
  if (weight === "mixed" || italic === "mixed") return undefined;
  const sameSlant = faces.filter((f) => f.italic === italic);
  const pool = sameSlant.length ? sameSlant : faces;
  return [...pool].sort(
    (a, b) => Math.abs(a.weight - weight) - Math.abs(b.weight - weight),
  )[0];
}
