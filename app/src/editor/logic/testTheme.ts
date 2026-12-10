// Небольшая тема для тестов логики редактора (как «Белая» из mk-themes).
import type { Theme } from "../../bindings/Theme";

const none = {};

export const testTheme: Theme = {
  id: "white",
  name: "Белая",
  palette: {
    background: "#ffffff",
    text: "#1d1d1f",
    accents: ["#0a84ff", "#30d158", "#ff9f0a", "#ff453a"],
    named: [],
  },
  background: { type: "solid", color: "#ffffff" },
  charStyles: [],
  shapeStyles: [],
  textBoxStyles: [],
  tableStyles: [],
  textStyles: {
    default: {
      charStyle: {
        fontFamily: "Inter",
        fontSize: 36,
        bold: false,
        italic: false,
        underline: false,
        strikethrough: false,
        color: "#1d1d1f",
        letterSpacing: 0,
      },
      paragraphStyle: {
        align: "left",
        lineSpacing: 1.1,
        spaceBefore: 0,
        spaceAfter: 12,
        bullet: { type: "none" },
        indentPerLevel: 48,
      },
    },
    title: { charStyle: { fontSize: 96, bold: true }, paragraphStyle: none },
    subtitle: { charStyle: { fontSize: 48 }, paragraphStyle: none },
    body: {
      charStyle: { fontSize: 44 },
      paragraphStyle: { bullet: { type: "char", char: "•" } },
    },
    caption: { charStyle: { fontSize: 24 }, paragraphStyle: none },
    label: { charStyle: { fontSize: 32 }, paragraphStyle: none },
    textBox: {
      charStyle: { fontSize: 48 },
      paragraphStyle: { align: "left", lineSpacing: 0.9, spaceBefore: 45, spaceAfter: 0, bullet: { type: "none" }, textIndent: 0 },
    },
  },
  layouts: [
    { id: "title", name: "Титульный", objects: [] },
    { id: "title-body", name: "Заголовок и текст", objects: [] },
    { id: "title-only", name: "Только заголовок", objects: [] },
    { id: "blank", name: "Пустой", objects: [] },
  ],
};
