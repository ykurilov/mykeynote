// Подпись версии, как у Keynote в окне версий: «Сегодня в 18:07», «Вчера в 9:05»,
// «20 ноября в 14:00», в другой год — «2 марта 2025 г. в 8:41».
const MONTHS = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];

const dayStart = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();

/** День версии, как подпись на шкале версий Keynote: «Сегодня», «Вчера», «20 ноября». */
export function versionDay(savedAt: number, now = Date.now()): string {
  const at = new Date(savedAt);
  const today = new Date(now);
  const days = Math.round((dayStart(today) - dayStart(at)) / 86_400_000);
  if (days === 0) return "Сегодня";
  if (days === 1) return "Вчера";
  const year = at.getFullYear() === today.getFullYear() ? "" : ` ${at.getFullYear()} г.`;
  return `${at.getDate()} ${MONTHS[at.getMonth()]}${year}`;
}

export function versionLabel(savedAt: number, now = Date.now()): string {
  const at = new Date(savedAt);
  return `${versionDay(savedAt, now)} в ${at.getHours()}:${String(at.getMinutes()).padStart(2, "0")}`;
}
