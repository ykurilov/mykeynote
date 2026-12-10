// Объёмный слой сборки: на время «Куба» и «Зеркально» объект рисуется копией в HTML-слое поверх слайда.
// У узлов SVG WebKit сплющивает 3D, и перспектива даёт косой сдвиг; у HTML-слоя она честная — трапеция, как у Keynote.

export interface DepthLift {
  /** Слой с копией объекта: его и анимировать. Точка поворота — центр объекта. */
  stage: HTMLDivElement;
  /** Ширина слоя в точках экрана. */
  width: number;
  /** Убрать копию и вернуть оригинал. */
  release: () => void;
}

let lifts = 0;

/** Копия — не цель сборок и без чужих id: щелчок сразу после досрочного конца не находит её как обёртку,
 * а градиенты, маски и обрезки копии ссылаются на свои переименованные определения, не на оригинал. */
function detachCopy(root: Element): void {
  const all = [root, ...root.querySelectorAll("*")];
  const suffix = `-lift${++lifts}`;
  const renamed = new Map<string, string>();
  for (const e of all) {
    e.removeAttribute("data-build-key");
    e.classList.remove("show-build");
    const id = e.getAttribute("id");
    if (id) {
      renamed.set(id, id + suffix);
      e.setAttribute("id", id + suffix);
    }
  }
  if (renamed.size === 0) return;
  const ref = (v: string) => v.replace(/url\(\s*(['"]?)#([^'")\s]+)\1\s*\)/g, (m, q: string, id: string) => (renamed.has(id) ? `url(${q}#${renamed.get(id)}${q})` : m));
  for (const e of all) {
    for (const a of [...e.attributes]) {
      if ((a.name === "href" || a.name === "xlink:href") && a.value.startsWith("#") && renamed.has(a.value.slice(1))) {
        e.setAttributeNS(a.namespaceURI, a.name, `#${renamed.get(a.value.slice(1))}`);
      } else if (a.value.includes("url(")) {
        e.setAttributeNS(a.namespaceURI, a.name, ref(a.value));
      }
    }
  }
}

/** Перенести объект `el` слоя показа в объёмный слой; без размера на экране — undefined, объект остаётся на месте. */
export function liftToDepth(layer: HTMLElement, el: SVGGraphicsElement): DepthLift | undefined {
  const svg = layer.querySelector("svg");
  const own = el.getBoundingClientRect();
  const frame = layer.getBoundingClientRect();
  if (!svg || own.width <= 0 || own.height <= 0 || frame.width <= 0) return undefined;
  // Копия: корневой <svg> с теми же размерами, цепочка обёрток до объекта и сам объект. Свои определения копии
  // переименованы, ссылки на определения вне копии ведут в оригинал.
  let copy: Element = el.cloneNode(true) as Element;
  copy.removeAttribute("data-hidden");
  for (let up: Element | null = el.parentElement; up && up !== (svg as Element); up = up.parentElement) {
    const shell = up.cloneNode(false) as Element;
    shell.append(copy);
    copy = shell;
  }
  const root = svg.cloneNode(false) as Element;
  root.append(copy);
  detachCopy(root);
  const stage = document.createElement("div");
  stage.className = "show-depth";
  stage.style.transformOrigin = `${own.left + own.width / 2 - frame.left}px ${own.top + own.height / 2 - frame.top}px`;
  stage.append(root);
  layer.append(stage);
  el.setAttribute("data-lifted", "");
  return {
    stage,
    width: frame.width,
    release: () => {
      stage.remove();
      el.removeAttribute("data-lifted");
    },
  };
}
