// Ссылка объекта на сайт, письмо или телефон: адрес, который откроет система (браузер, Почта, звонок).
import type { ObjectLink } from "../bindings/ObjectLink";

const EXTERNAL = new Set<ObjectLink["type"]>(["webPage", "email", "phone"]);

/** Ссылка ведёт наружу, а не на слайд. */
export const isExternalLink = (link: ObjectLink) => EXTERNAL.has(link.type);

/**
 * Адрес для системы или `null`, если открывать нечего: ссылка на слайд, пустое поле, чужая схема.
 * Веб без схемы («example.com») — `http://`; e‑mail — `mailto:` с темой; телефон — `tel:` без пробелов.
 */
export function linkUrl(link: ObjectLink): string | null {
  switch (link.type) {
    case "webPage": {
      const url = link.url.trim();
      if (!url) return null;
      // «localhost:8080», «example.com:8080» — хост с портом, а не схема.
      const scheme = /^([a-z][a-z0-9+-]*):(?!\d)/i.exec(url)?.[1]?.toLowerCase();
      if (!scheme) return `http://${url}`;
      return scheme === "http" || scheme === "https" ? url : null;
    }
    case "email": {
      const to = link.to.trim();
      if (!to) return null;
      const address = encodeURIComponent(to).replace(/%40/g, "@");
      const subject = link.subject.trim();
      return subject ? `mailto:${address}?subject=${encodeURIComponent(subject)}` : `mailto:${address}`;
    }
    case "phone": {
      const number = link.number.replace(/\s+/g, "");
      return number ? `tel:${encodeURI(number)}` : null;
    }
    default:
      return null;
  }
}
