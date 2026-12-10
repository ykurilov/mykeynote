// Управление потоками камеры и состоянием «Предпросмотр видеотрансляции».
// Один поток getUserMedia на устройство делится между всеми объектами слайда и
// закрывает дорожки камеры (track.stop()), как только последний подписчик отписался.
import { create } from "zustand";

export interface CameraDevice {
  deviceId: string;
  label: string;
}

export type CameraErrorKind = "denied" | "notFound" | "inUse" | "unavailable";

export interface AcquiredCamera {
  stream: MediaStream;
  deviceLabel?: string;
  release: () => void;
}

interface PoolEntry {
  key: string;
  refs: number;
  stream: MediaStream | null;
  deviceLabel?: string;
  pending: Promise<{ stream: MediaStream; deviceLabel?: string }> | null;
  releasedBeforeReady: boolean;
}

const DEFAULT_KEY = "__default__";
const pool = new Map<string, PoolEntry>();

function poolKey(deviceId?: string | null): string {
  const trimmed = deviceId?.trim();
  return trimmed ? trimmed : DEFAULT_KEY;
}

function stopStream(stream: MediaStream | null) {
  if (!stream) return;
  for (const track of stream.getTracks()) {
    try {
      track.stop();
    } catch {
      // ignore track stop failures
    }
  }
}

export function classifyCameraError(err: unknown): { kind: CameraErrorKind; message: string } {
  const name = typeof err === "object" && err !== null && "name" in err ? String((err as { name?: unknown }).name ?? "") : "";
  if (name === "NotAllowedError" || name === "PermissionDeniedError" || name === "SecurityError") {
    return { kind: "denied", message: "Доступ к камере запрещён в настройках системы" };
  }
  if (name === "NotFoundError" || name === "DevicesNotFoundError" || name === "OverconstrainedError") {
    return { kind: "notFound", message: "Нет камеры или устройства" };
  }
  if (name === "NotReadableError" || name === "TrackStartError" || name === "AbortError") {
    return { kind: "inUse", message: "Камера занята другим приложением" };
  }
  return { kind: "unavailable", message: "Камера недоступна" };
}

function activeVideoLabel(stream: MediaStream): string | undefined {
  const label = stream.getVideoTracks()[0]?.label?.trim();
  return label ? label : undefined;
}

function isStreamLive(stream: MediaStream | null): boolean {
  if (!stream) return false;
  const tracks = stream.getVideoTracks();
  return tracks.length > 0 && tracks.some((t) => t.readyState !== "ended");
}

function releaseEntry(entry: PoolEntry) {
  entry.refs = Math.max(0, entry.refs - 1);
  if (entry.refs === 0) {
    if (entry.stream) {
      stopStream(entry.stream);
      entry.stream = null;
    } else if (entry.pending) {
      entry.releasedBeforeReady = true;
    }
    if (pool.get(entry.key) === entry) {
      pool.delete(entry.key);
    }
  }
}

/** Запросить поток камеры с подсчётом ссылок. Обязательно вызвать `release()` при размонтировании. */
export async function acquireCameraStream(deviceId?: string | null): Promise<AcquiredCamera> {
  const mediaDevices = typeof navigator !== "undefined" ? navigator.mediaDevices : undefined;
  if (!mediaDevices || typeof mediaDevices.getUserMedia !== "function") {
    const err = new Error("Камера недоступна");
    (err as Error & { name: string }).name = "UnavailableError";
    throw err;
  }

  const key = poolKey(deviceId);
  let entry = pool.get(key);
  if (entry && entry.stream && !isStreamLive(entry.stream)) {
    stopStream(entry.stream);
    entry.stream = null;
    pool.delete(key);
    entry = undefined;
  }

  if (!entry) {
    entry = { key, refs: 0, stream: null, pending: null, releasedBeforeReady: false };
    pool.set(key, entry);
  }
  const currentEntry = entry;
  currentEntry.refs += 1;
  currentEntry.releasedBeforeReady = false;

  let released = false;
  const release = () => {
    if (released) return;
    released = true;
    releaseEntry(currentEntry);
  };

  if (currentEntry.stream) {
    return { stream: currentEntry.stream, deviceLabel: currentEntry.deviceLabel, release };
  }

  if (!currentEntry.pending) {
    const videoConstraint: MediaTrackConstraints | boolean =
      key === DEFAULT_KEY ? { width: { ideal: 1280 }, height: { ideal: 720 } } : { deviceId: { exact: key }, width: { ideal: 1280 }, height: { ideal: 720 } };
    currentEntry.pending = mediaDevices
      .getUserMedia({ video: videoConstraint, audio: false })
      .then((stream) => {
        const deviceLabel = activeVideoLabel(stream);
        if (currentEntry.releasedBeforeReady || currentEntry.refs <= 0) {
          stopStream(stream);
          throw Object.assign(new Error("Поток отменён"), { name: "AbortError" });
        }
        currentEntry.stream = stream;
        currentEntry.deviceLabel = deviceLabel;
        currentEntry.pending = null;
        return { stream, deviceLabel };
      })
      .catch((err) => {
        currentEntry.pending = null;
        if (pool.get(key) === currentEntry && !currentEntry.stream) {
          pool.delete(key);
        }
        throw err;
      });
  }

  try {
    const { stream, deviceLabel } = await currentEntry.pending!;
    return { stream, deviceLabel, release };
  } catch (err) {
    if (!released) {
      released = true;
      releaseEntry(currentEntry);
    }
    throw err;
  }
}

/** Список доступных видеокамер в системе. */
export async function listCameraDevices(): Promise<CameraDevice[]> {
  const mediaDevices = typeof navigator !== "undefined" ? navigator.mediaDevices : undefined;
  if (!mediaDevices || typeof mediaDevices.enumerateDevices !== "function") return [];
  try {
    const list = await mediaDevices.enumerateDevices();
    const videos = list.filter((d) => d.kind === "videoinput");
    return videos.map((d, idx) => ({
      deviceId: d.deviceId,
      label: d.label?.trim() || `Камера ${idx + 1}`,
    }));
  } catch {
    return [];
  }
}

/** Текущее число активных потоков в пуле (для тестов и диагностики). */
export function activeCameraStreamCount(): number {
  return pool.size;
}

/** Очистить пул камер (для юнит-тестов). */
export function resetCameraPoolForTests(): void {
  for (const entry of pool.values()) {
    stopStream(entry.stream);
  }
  pool.clear();
}

interface LiveVideoPreviewState {
  /** Включён ли живой предпросмотр камеры в редакторе («Управление предпросмотром…» / «Вид › …»). */
  enabled: boolean;
  /** Последний прочитанный список видеокамер системы. */
  devices: CameraDevice[];
  /** Имя активной камеры по умолчанию (из трека или первого устройства). */
  defaultDeviceLabel: string | null;
  toggle: () => void;
  setEnabled: (enabled: boolean) => void;
  setDefaultDeviceLabel: (label: string | null) => void;
  refreshDevices: () => Promise<CameraDevice[]>;
}

export const useLiveVideoPreview = create<LiveVideoPreviewState>((set) => ({
  // По умолчанию предпросмотр камеры в редакторе выключен (как пункт «Показать предпросмотр видеотрансляции»
  // в Keynote): открытие файла не запрашивает камеру без явного действия пользователя.
  enabled: false,
  devices: [],
  defaultDeviceLabel: null,
  toggle: () => set((s) => ({ enabled: !s.enabled })),
  setEnabled: (enabled) => set({ enabled }),
  setDefaultDeviceLabel: (label) => set((s) => (s.defaultDeviceLabel === label ? s : { defaultDeviceLabel: label })),
  refreshDevices: async () => {
    const devices = await listCameraDevices();
    set((s) => ({
      devices,
      defaultDeviceLabel: s.defaultDeviceLabel ?? devices[0]?.label ?? null,
    }));
    return devices;
  },
}));
