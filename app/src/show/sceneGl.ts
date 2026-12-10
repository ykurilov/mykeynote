// Переходы на WebGL: слайды — картинками на сетках, сетки — в трёхмерной сцене. Один холст с программой на весь показ.
// Кусками страницы (CSS) не нарисовать скрученную ленту, отражение в полу и стены, уходящие за камеру.

type Size = { width: number; height: number };

/** Чисел на вершину: положение для видеокарты (x, y, z, w), точка картинки (u, v), затемнение, непрозрачность. */
export const SCENE_VERTEX = 8;

/**
 * Сетка сцены: `cols × rows` клеток, вершины построчно сверху вниз.
 * `source` — чем закрашена: двусторонняя лента (лицо — старый слайд, оборот — новый), один из слайдов или цвет `color`.
 * `page` — страница «Перелистывания»: лицо — старый слайд, оборот — он же, бледный. `confetti` — кусочки старого слайда:
 * в затемнении два множителя — целая часть / 1000 для светлых мест слайда, дробная для остальных.
 * `blend` — полупрозрачная (тень): рисуется после остальных и глубину не пишет. `mirror` — отражение в полу (метка для проверок).
 * `tiles` — не сетка, а `cols` отдельных четырёхугольников по четыре вершины (крошки).
 */
export interface SceneMesh {
  source: "twoSided" | "outgoing" | "incoming" | "color" | "page" | "confetti" | "outgoingTint" | "incomingTint";
  color?: [number, number, number];
  vertices: Float32Array;
  cols: number;
  rows: number;
  blend?: boolean;
  /** Аддитивное сложение (`ONE, ONE` без записи глубины — RGB-плоскости «Цветовых плоскостей»). */
  additive?: boolean;
  mirror?: boolean;
  tiles?: boolean;
}

/** Сцена перехода на доле пути `t` (0…1). */
export type Scene = (t: number) => SceneMesh[];

const VERTEX_SHADER = `
attribute vec4 aPos;
attribute vec2 aUv;
attribute float aShade;
attribute float aAlpha;
varying highp vec2 vUv;
varying float vShade;
varying float vAlpha;
void main() { gl_Position = aPos; vUv = aUv; vShade = aShade; vAlpha = aAlpha; }`;

/** Оборот страницы «Перелистывания» — бледная копия лица (K105: чёрная «4» на обороте тёмно-серая). */
const PAGE_BACK_WHITE = 0.45;

// Лицо двусторонней ленты — старый слайд, оборот — новый: после поворота на 180° верх оборота внизу, поэтому v перевёрнут.
const FRAGMENT_SHADER = `
precision highp float;
uniform sampler2D uOut;
uniform sampler2D uIn;
uniform int uMode;
uniform vec3 uColor;
varying highp vec2 vUv;
varying float vShade;
varying float vAlpha;
void main() {
  vec4 c;
  float shade = vShade;
  if (uMode == 0) c = gl_FrontFacing ? texture2D(uOut, vUv) : texture2D(uIn, vec2(vUv.x, 1.0 - vUv.y));
  else if (uMode == 1) c = texture2D(uOut, vUv);
  else if (uMode == 2) c = texture2D(uIn, vUv);
  else if (uMode == 4) {
    c = texture2D(uOut, vUv);
    if (!gl_FrontFacing) c.rgb = mix(c.rgb, vec3(1.0), ${PAGE_BACK_WHITE.toFixed(2)});
  } else if (uMode == 5) {
    c = texture2D(uOut, vUv);
    float bright = floor(vShade + 0.0005) / 1000.0;
    float dark = fract(vShade + 0.0005) - 0.0005;
    float lum = dot(c.rgb, vec3(0.299, 0.587, 0.114));
    float alpha = vAlpha;
    if (bright > 0.0 && lum > 180.0 / 255.0) {
      c.rgb *= bright;
    } else {
      // Тёмные осколки: до 1 - alpha = 0,25 (t <= 0,30) не трогаем — сохраняем начальный тёмный разлёт K101;
      // на интервале шириной 0,25 (к 0,60+, где 1 - alpha >= 0,50) сбавляем прозрачность на 62 %,
      // чтобы даже наложившиеся чёрные осколки на белом держали >= 60 на 0,40 и >= 135 на 0,70 (как в тесте; K101: 153) без пересветления на чёрном.
      c.rgb *= dark;
      alpha *= 1.0 - 0.62 * clamp(((1.0 - vAlpha) - 0.25) / 0.25, 0.0, 1.0);
    }
    gl_FragColor = vec4(c.rgb, alpha);
    return;
  } else if (uMode == 6) {
    c = texture2D(uOut, vUv);
    c.rgb *= uColor;
  } else if (uMode == 7) {
    c = texture2D(uIn, vUv);
    c.rgb *= uColor;
  } else c = vec4(uColor, 1.0);
  gl_FragColor = vec4(c.rgb * (1.0 - shade), vAlpha);
}`;

const MODES: Record<SceneMesh["source"], number> = { twoSided: 0, outgoing: 1, incoming: 2, color: 3, page: 4, confetti: 5, outgoingTint: 6, incomingTint: 7 };

interface Painter {
  canvas: HTMLCanvasElement;
  gl: WebGLRenderingContext;
  mesh: WebGLBuffer;
  indices: Map<string, WebGLBuffer>;
  mode: WebGLUniformLocation | null;
  color: WebGLUniformLocation | null;
  anisotropy: { ext: EXT_texture_filter_anisotropic; max: number } | null;
  mipmaps: boolean;
  antialias: boolean;
}

/** Пикселей холста, выше которых сглаживание видеокартой не берём. */
const ANTIALIAS_PIXELS = 4_000_000;

/**
 * Сглаживать ли края сцены видеокартой. Её буферы сглаживания вчетверо больше холста:
 * на ретине во весь экран (4480×2520) это ≈360 МБ на переход, а ступенька края там и так в полпикселя экрана.
 */
export function sceneAntialias(size: Size, scale: number): boolean {
  return size.width * scale * size.height * scale <= ANTIALIAS_PIXELS;
}

function windowAntialias(): boolean {
  return sceneAntialias({ width: window.innerWidth || 1920, height: window.innerHeight || 1080 }, Math.min(2, window.devicePixelRatio || 1));
}

/** `undefined` — ещё не пробовали; `null` — WebGL отказал: до конца показа не пробовать снова. */
let shared: Painter | null | undefined;

/** Один холст с программой на всё время показа: контекстов у страницы мало, а сборка программы стоит кадров. */
function painter(antialias = windowAntialias()): Painter | null {
  if (shared === null) return null;
  if (shared && !shared.gl.isContextLost() && shared.antialias === antialias) return shared;
  // Окно ушло на экран другой плотности — холст со сглаживанием под него.
  if (shared && shared.antialias !== antialias) releaseSceneGl();
  // Контекст отняли — один раз пробуем создать заново; не вышло — отказ запоминается.
  shared = null;
  try {
    const canvas = document.createElement("canvas");
    const attrs: WebGLContextAttributes = { alpha: false, antialias, depth: true, premultipliedAlpha: false, powerPreference: "high-performance" };
    const gl = (canvas.getContext("webgl2", attrs) ?? canvas.getContext("webgl", attrs)) as WebGLRenderingContext | null;
    if (!gl) return null;
    const program = gl.createProgram();
    for (const [type, src] of [[gl.VERTEX_SHADER, VERTEX_SHADER], [gl.FRAGMENT_SHADER, FRAGMENT_SHADER]] as const) {
      const sh = gl.createShader(type)!;
      gl.shaderSource(sh, src);
      gl.compileShader(sh);
      if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) return null;
      gl.attachShader(program, sh);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
    gl.useProgram(program);
    const mesh = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, mesh);
    const stride = SCENE_VERTEX * 4;
    for (const [name, size, offset] of [["aPos", 4, 0], ["aUv", 2, 16], ["aShade", 1, 24], ["aAlpha", 1, 28]] as const) {
      const loc = gl.getAttribLocation(program, name);
      gl.enableVertexAttribArray(loc);
      gl.vertexAttribPointer(loc, size, gl.FLOAT, false, stride, offset);
    }
    gl.uniform1i(gl.getUniformLocation(program, "uOut"), 0);
    gl.uniform1i(gl.getUniformLocation(program, "uIn"), 1);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    // Клетки идут по экрану слева направо и сверху вниз — при y вверх это по часовой: такая сторона и есть лицо.
    gl.frontFace(gl.CW);
    gl.clearColor(0, 0, 0, 1);
    const ext = gl.getExtension("EXT_texture_filter_anisotropic");
    const anisotropy = ext ? { ext, max: Math.min(8, gl.getParameter(ext.MAX_TEXTURE_MAX_ANISOTROPY_EXT) as number) } : null;
    const mipmaps = typeof WebGL2RenderingContext !== "undefined" && gl instanceof WebGL2RenderingContext;
    Object.assign(canvas.style, { position: "absolute", inset: "0", width: "100%", height: "100%", pointerEvents: "none", zIndex: "3" });
    shared = { canvas, gl, mesh, indices: new Map(), mode: gl.getUniformLocation(program, "uMode"), color: gl.getUniformLocation(program, "uColor"), anisotropy, mipmaps, antialias };
    return shared;
  } catch {
    return null;
  }
}

/** Два треугольника на клетку сетки `cols × rows`. */
export function gridIndices(cols: number, rows: number): Uint16Array {
  const row = cols + 1;
  const out = new Uint16Array(cols * rows * 6);
  let k = 0;
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const a = r * row + c, b = a + 1, d = a + row, e = d + 1;
      out.set([a, b, d, b, e, d], k);
      k += 6;
    }
  }
  return out;
}

/** Два треугольника на каждый из `count` отдельных четырёхугольников (вершины по кругу). */
export function tileIndices(count: number): Uint16Array {
  const out = new Uint16Array(count * 6);
  for (let i = 0; i < count; i++) {
    const a = i * 4;
    out.set([a, a + 1, a + 3, a + 1, a + 2, a + 3], i * 6);
  }
  return out;
}

function indexBuffer(p: Painter, m: SceneMesh): WebGLBuffer {
  const { cols, rows } = m;
  const key = m.tiles ? `tiles${cols * rows}` : `${cols}x${rows}`;
  let buf = p.indices.get(key);
  if (!buf) {
    buf = p.gl.createBuffer()!;
    p.gl.bindBuffer(p.gl.ELEMENT_ARRAY_BUFFER, buf);
    p.gl.bufferData(p.gl.ELEMENT_ARRAY_BUFFER, m.tiles ? tileIndices(cols * rows) : gridIndices(cols, rows), p.gl.STATIC_DRAW);
    p.indices.set(key, buf);
  }
  return buf;
}

/** Отпустить контекст WebGL (выход из показа): видеопамять сразу свободна, следующий показ создаст новый. */
export function releaseSceneGl(): void {
  releaseWarmScene();
  if (shared) {
    shared.canvas.remove();
    shared.gl.getExtension("WEBGL_lose_context")?.loseContext();
  }
  shared = undefined;
}

/**
 * Есть ли WebGL: проверить до того, как снимать слайды в картинки.
 * Готовый холст берётся как есть: сглаживание под сцену выбирает `sceneView`, иначе при окне и сцене по разные стороны
 * порога холст пересоздавался бы на каждом переходе.
 */
export function sceneGlAvailable(): boolean {
  if (shared && !shared.gl.isContextLost()) return true;
  return painter() !== null;
}

export interface SceneView {
  /** Нарисовать сцену на доле пути `t` (0…1). */
  draw(t: number): void;
  /** Убрать холст со сцены и освободить картинки. */
  dispose(): void;
}

/**
 * Холст сцены поверх `host`: `outgoing` и `incoming` — картинки слайдов размером `size × scale`.
 * `null` — WebGL недоступен или картинку не загрузить: тогда переход идёт кусками.
 * `onLost` — система отняла контекст посреди перехода (нехватка видеопамяти, сон): рисовать больше нечем.
 */
export function sceneView(host: HTMLElement, outgoing: TexImageSource, incoming: TexImageSource, scene: Scene, size: Size, scale: number, onLost?: () => void): SceneView | null {
  const ready = takeWarm(host, outgoing, incoming, size, scale);
  const p = ready?.painter ?? painter(sceneAntialias(size, scale));
  if (!p) return null;
  const { gl, canvas } = p;
  sizeCanvas(canvas, size, scale);
  const textures = ready?.textures ?? uploadTextures(p, outgoing, incoming);
  if (!textures) return null;
  for (const [unit, tex] of textures.entries()) {
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, tex);
  }
  const lost = () => onLost?.();
  canvas.addEventListener("webglcontextlost", lost);
  if (canvas.parentElement !== host) host.appendChild(canvas);
  canvas.style.visibility = "";
  return {
    draw(t) {
      if (gl.isContextLost()) return;
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.bindBuffer(gl.ARRAY_BUFFER, p.mesh);
      const meshes = scene(Math.min(1, Math.max(0, t)));
      // Полупрозрачные и аддитивные — после непрозрачных: под ними уже должна быть картинка.
      const ordered = [
        ...meshes.filter((m) => !m.blend && !m.additive),
        ...meshes.filter((m) => m.blend && !m.additive),
        ...meshes.filter((m) => m.additive),
      ];
      for (const m of ordered) {
        gl.bufferData(gl.ARRAY_BUFFER, m.vertices, gl.DYNAMIC_DRAW);
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indexBuffer(p, m));
        gl.uniform1i(p.mode, MODES[m.source]);
        gl.uniform3fv(p.color, m.color ?? [0, 0, 0]);
        if (m.additive) {
          gl.enable(gl.BLEND);
          gl.blendFunc(gl.ONE, gl.ONE);
          gl.depthMask(false);
        } else if (m.blend) {
          gl.enable(gl.BLEND);
          gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
          gl.depthMask(false);
        } else {
          gl.disable(gl.BLEND);
          gl.depthMask(true);
        }
        gl.drawElements(gl.TRIANGLES, m.cols * m.rows * 6, gl.UNSIGNED_SHORT, 0);
      }
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
      gl.depthMask(true);
    },
    dispose() {
      canvas.removeEventListener("webglcontextlost", lost);
      canvas.remove();
      for (const tex of textures) gl.deleteTexture(tex);
      // Холст держит буфер размером с экран: между переходами он не нужен.
      canvas.width = 1;
      canvas.height = 1;
    },
  };
}

function sizeCanvas(canvas: HTMLCanvasElement, size: Size, scale: number): void {
  const width = Math.max(1, Math.round(size.width * scale)), height = Math.max(1, Math.round(size.height * scale));
  // Новый размер — новый буфер холста: не трогать, если он уже такой.
  if (canvas.width !== width) canvas.width = width;
  if (canvas.height !== height) canvas.height = height;
}

/** Картинки слайдов — в видеокарту (блок 0 — уходящий, 1 — входящий). `null` — не загрузить. */
function uploadTextures(p: Painter, outgoing: TexImageSource, incoming: TexImageSource): WebGLTexture[] | null {
  const { gl } = p;
  const textures: WebGLTexture[] = [];
  try {
    for (const [unit, image] of [[0, outgoing], [1, incoming]] as const) {
      const tex = gl.createTexture()!;
      textures.push(tex);
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image);
      // Сжатая к ребру картинка без уменьшенных копий рябит — с ними линии остаются гладкими.
      if (p.mipmaps) gl.generateMipmap(gl.TEXTURE_2D);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, p.mipmaps ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      if (p.anisotropy) gl.texParameterf(gl.TEXTURE_2D, p.anisotropy.ext.TEXTURE_MAX_ANISOTROPY_EXT, p.anisotropy.max);
    }
    if (gl.getError() !== gl.NO_ERROR) throw new Error("texture");
    return textures;
  } catch {
    for (const tex of textures) gl.deleteTexture(tex);
    return null;
  }
}

/**
 * Заготовка следующего перехода: картинки обоих слайдов уже в видеокарте, холст нужного размера скрыт над сценой.
 * Одна на весь показ и на один переход.
 */
interface WarmScene {
  painter: Painter;
  host: HTMLElement;
  outgoing: TexImageSource;
  incoming: TexImageSource;
  width: number;
  height: number;
  textures: WebGLTexture[];
}
let warm: WarmScene | null = null;

/**
 * Пока слайд стоит, подготовить видеокарту к переходу между картинками `outgoing` и `incoming`: закачать их, задать
 * размер холста и положить его скрытым над `host`. Щелчок тогда сразу рисует первый кадр (без этого — ≈0,13 с на
 * закачку и новый буфер холста). Прежняя заготовка отпускается. `false` — WebGL нет или картинку не загрузить.
 */
export function warmSceneView(host: HTMLElement, outgoing: TexImageSource, incoming: TexImageSource, size: Size, scale: number): boolean {
  releaseWarmScene();
  const p = painter(sceneAntialias(size, scale));
  if (!p) return false;
  // Холст сейчас рисует переход — заготовка подождёт следующего раза.
  if (p.canvas.isConnected) return false;
  const textures = uploadTextures(p, outgoing, incoming);
  if (!textures) return false;
  sizeCanvas(p.canvas, size, scale);
  p.canvas.style.visibility = "hidden";
  host.appendChild(p.canvas);
  warm = { painter: p, host, outgoing, incoming, width: p.canvas.width, height: p.canvas.height, textures };
  return true;
}

/** Готова ли видеокарта к переходу между этими картинками (для проверок). */
export function sceneWarmFor(outgoing: TexImageSource, incoming: TexImageSource): boolean {
  return !!warm && warm.outgoing === outgoing && warm.incoming === incoming && !warm.painter.gl.isContextLost();
}

/** Отпустить заготовку: картинки из видеокарты, холст — со сцены и до 1 px. Холст, который уже рисует переход, не трогать. */
export function releaseWarmScene(): void {
  const w = warm;
  if (!w) return;
  warm = null;
  if (!w.painter.gl.isContextLost()) for (const tex of w.textures) w.painter.gl.deleteTexture(tex);
  if (w.painter.canvas.style.visibility === "hidden") {
    w.painter.canvas.remove();
    w.painter.canvas.style.visibility = "";
    w.painter.canvas.width = 1;
    w.painter.canvas.height = 1;
  }
}

/** Заготовка держит картинку `image` — отпустить (картинка устарела). */
export function releaseWarmSceneUsing(image: TexImageSource): void {
  if (warm && (warm.outgoing === image || warm.incoming === image)) releaseWarmScene();
}

/** Заготовка для этих картинок — забрать (один раз); чужая или устаревшая — отпустить. */
function takeWarm(host: HTMLElement, outgoing: TexImageSource, incoming: TexImageSource, size: Size, scale: number): WarmScene | null {
  const w = warm;
  if (!w) return null;
  const fits = sceneWarmFor(outgoing, incoming) && w.host === host && shared === w.painter && w.painter.antialias === sceneAntialias(size, scale)
    && w.width === Math.max(1, Math.round(size.width * scale)) && w.height === Math.max(1, Math.round(size.height * scale));
  if (!fits) {
    releaseWarmScene();
    return null;
  }
  warm = null;
  return w;
}
