// «Недавние эффекты», как у Keynote: последние выбранные эффекты наверху списка.
// Свой список у переходов, сборок и разборок; хранится между запусками.
export type EffectList = "transition" | "buildIn" | "buildOut";

const MAX_RECENT = 3;
const key = (list: EffectList) => `mykeynote.recentEffects.${list}`;

export function pushRecent(recent: string[], effect: string): string[] {
  return [effect, ...recent.filter((e) => e !== effect)].slice(0, MAX_RECENT);
}

export function recentEffects(list: EffectList): string[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(key(list)) ?? "[]");
    return Array.isArray(saved) ? saved.filter((e): e is string => typeof e === "string").slice(0, MAX_RECENT) : [];
  } catch {
    return [];
  }
}

export function rememberEffect(list: EffectList, effect: string): void {
  try {
    localStorage.setItem(key(list), JSON.stringify(pushRecent(recentEffects(list), effect)));
  } catch {
    // Нет хранилища — список просто не запоминается.
  }
}
