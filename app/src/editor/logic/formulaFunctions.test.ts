// Обзор функций в инспекторе: разделы как у Keynote, поиск по имени.
import { expect, it } from "vitest";

import { FUNCTION_CATEGORIES, functionsIn, rememberFunction, syntaxParams } from "./formulaFunctions";

it("разделы: «Все», «Недавние», дальше по алфавиту — как у Keynote", () => {
  expect(FUNCTION_CATEGORIES).toEqual([
    "Все",
    "Недавние",
    "Дата и время",
    "Длительность",
    "Инженерные",
    "Логич. и инф.",
    "Ссылки",
    "Статистика",
    "Текст",
    "Тригонометрические",
    "Финансовые",
    "Числовые",
  ]);
});

it("«Недавние» — вставленные функции, последняя первой, без повторов", () => {
  expect(functionsIn("Недавние")).toEqual([]);
  rememberFunction("СУММ");
  rememberFunction("ЕСЛИ");
  rememberFunction("СУММ");
  expect(functionsIn("Недавние").map((f) => f.name)).toEqual(["СУММ", "ЕСЛИ"]);
  expect(functionsIn("Недавние", "есл").map((f) => f.name)).toEqual(["ЕСЛИ"]);
});

it("функции раздела — по алфавиту, «Все» — каждая функция", () => {
  expect(functionsIn("Длительность").map((f) => f.name)).toEqual([
    "ДЛИТ",
    "ДЛИТ.В.ДНИ",
    "ДЛИТ.В.МИЛЛИСЕК",
    "ДЛИТ.В.МИН",
    "ДЛИТ.В.НЕД",
    "ДЛИТ.В.СЕК",
    "ДЛИТ.В.ЧАС",
    "УДАЛДЛИТИЗЧИСЕЛ",
  ]);
  expect(functionsIn("Все")).toHaveLength(303);
});

it("поиск — по началу и середине имени, без учёта регистра", () => {
  expect(functionsIn("Все", "счетз").map((f) => f.name)).toEqual(["СЧЕТЗ"]);
  expect(functionsIn("Все", "знач").map((f) => f.name)).toEqual(["ВРЕМЗНАЧ", "ДАТАЗНАЧ", "ЗНАЧЕН", "СРЗНАЧ", "СРЗНАЧА"]);
});

it("поиск не различает «е» и «ё»", () => {
  expect(functionsIn("Все", "счёт").map((f) => f.name)).toEqual(["СЧЕТ", "СЧЕТЕСЛИ", "СЧЕТЕСЛИМН", "СЧЕТЗ", "СЧЕТСООТВ"]);
});

it("у каждой функции описаны все аргументы из её синтаксиса; необязательные — в квадратных скобках", () => {
  for (const f of functionsIn("Все")) {
    const inSyntax = syntaxParams(f.syntax).map((a) => a.replace(/^\[(.*)\]$/, "$1"));
    expect(f.args.map((a) => a.name), f.name).toEqual(inSyntax);
    for (const a of f.args) expect(a.about.length, `${f.name}: ${a.name}`).toBeGreaterThan(10);
  }
});

it("описания полные, как в справке Keynote: что функция возвращает и как, у аргумента — тип, смысл и допустимые значения", () => {
  const short = functionsIn("Все").flatMap((f) => [
    ...(f.about.length < 80 ? [`${f.name}: ${f.about}`] : []),
    ...f.args.filter((a) => a.about.length < 40).map((a) => `${f.name} › ${a.name}: ${a.about}`),
  ]);
  expect(short).toEqual([]);
});
