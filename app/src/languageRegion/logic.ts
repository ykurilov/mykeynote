// Выбор в листе «Язык и регион» и обратно в настройку документа.
import type { DocumentLocale } from "../bindings/DocumentLocale";
import type { LocaleOption } from "../bindings/LocaleOption";
import type { LocaleSheetInfo } from "../bindings/LocaleSheetInfo";
import type { MenuEntry, MenuItem } from "../editor/ui/Popover";

/** Значение «Система — …» в списке языков. */
export const SYSTEM = "system";

export type LocaleChoice = { language: string; region: string };

export function choiceOf(locale: DocumentLocale): LocaleChoice {
  return { language: locale.language ?? SYSTEM, region: locale.region ?? "" };
}

export function localeOf(choice: LocaleChoice): DocumentLocale {
  if (choice.language === SYSTEM) return {};
  return choice.region ? { language: choice.language, region: choice.region } : { language: choice.language };
}

/**
 * Меню региона, как у Keynote: выбранный регион с галочкой, главные регионы языка, затем
 * подменю частей света (Азия, Америка, Африка, Европа, Океания).
 */
export function regionMenu(info: LocaleSheetInfo, region: string, choose: (code: string) => void): MenuEntry[] {
  const item = (r: LocaleOption, checked?: boolean): MenuItem => ({ label: r.name, checked, onSelect: () => choose(r.code) });
  const current = info.world.flatMap((g) => g.regions).find((r) => r.code === region) ?? { code: region, name: region };
  const main = info.regions.filter((r) => r.code !== region).map((r) => item(r));
  return [item(current, true), "separator", ...main, ...(main.length ? ["separator" as const] : []), ...info.world.map((g) => ({ label: g.name, items: g.regions.map((r) => item(r)) }))];
}
