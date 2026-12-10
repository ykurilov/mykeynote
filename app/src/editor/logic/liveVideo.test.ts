import { afterEach, describe, expect, it, vi } from "vitest";

import {
  LIVE_VIDEO_MASKS,
  applyLiveVideoMask,
  clampLiveVideoCornerRadius,
  clampLiveVideoScale,
  createLiveVideoObject,
  liveVideoMaskAspect,
  resizeFrameForMask,
} from "./liveVideo";
import {
  acquireCameraStream,
  activeCameraStreamCount,
  classifyCameraError,
  listCameraDevices,
  resetCameraPoolForTests,
  useLiveVideoPreview,
} from "./liveVideoStream";

function fakeStream(label = "HD-камера FaceTime") {
  const stop = vi.fn();
  const track = {
    kind: "video",
    label,
    readyState: "live",
    stop: () => {
      track.readyState = "ended";
      stop();
    },
  };
  const stream = {
    getTracks: () => [track],
    getVideoTracks: () => [track],
  } as unknown as MediaStream;
  return { stream, stop };
}

afterEach(() => {
  resetCameraPoolForTests();
  useLiveVideoPreview.setState({ enabled: false, devices: [], defaultDeviceLabel: null });
  vi.restoreAllMocks();
});

describe("liveVideo logic", () => {
  it("содержит точные 6 масок Keynote 14.5 и их пропорции", () => {
    expect(LIVE_VIDEO_MASKS.map((m) => m.label)).toEqual(["16:9", "4:3", "2:3", "Квадрат", "Круг", "Настроить"]);
    expect(liveVideoMaskAspect("ratio16x9")).toBeCloseTo(16 / 9, 5);
    expect(liveVideoMaskAspect("ratio4x3")).toBeCloseTo(4 / 3, 5);
    expect(liveVideoMaskAspect("ratio2x3")).toBeCloseTo(2 / 3, 5);
    expect(liveVideoMaskAspect("square")).toBe(1);
    expect(liveVideoMaskAspect("circle")).toBe(1);
    expect(liveVideoMaskAspect("custom")).toBeNull();
  });

  it("ограничивает масштаб (1..4) и радиус угла (0..500)", () => {
    expect(clampLiveVideoScale(0.2)).toBe(1);
    expect(clampLiveVideoScale(9)).toBe(4);
    expect(clampLiveVideoScale(Number.NaN)).toBe(1);
    expect(clampLiveVideoCornerRadius(-10)).toBe(0);
    expect(clampLiveVideoCornerRadius(999)).toBe(500);
  });

  it("создаёт объект по центру слайда 16:9 и сохраняет центр при смене маски", () => {
    const obj = createLiveVideoObject({ width: 1920, height: 1080 });
    expect(obj.content.type).toBe("liveVideo");
    expect(obj.lockAspect).toBe(true);
    expect(obj.frame.width / obj.frame.height).toBeCloseTo(16 / 9, 2);
    const cxBefore = obj.frame.x + obj.frame.width / 2;
    const cyBefore = obj.frame.y + obj.frame.height / 2;

    const circled = applyLiveVideoMask(obj, "circle");
    expect(circled.lockAspect).toBe(true);
    expect(circled.frame.width).toBe(circled.frame.height);
    expect(circled.frame.height).toBe(obj.frame.height);
    expect(Math.abs(circled.frame.x + circled.frame.width / 2 - cxBefore)).toBeLessThanOrEqual(1);
    expect(Math.abs(circled.frame.y + circled.frame.height / 2 - cyBefore)).toBeLessThanOrEqual(1);

    const custom = applyLiveVideoMask(circled, "custom");
    expect(custom.lockAspect).toBe(false);
    expect(resizeFrameForMask(custom.frame, "custom")).toEqual(custom.frame);
  });
});

describe("liveVideoStream pool", () => {
  it("делит один поток камеры между подписчиками и останавливает трек после последнего release", async () => {
    const fake = fakeStream("HD-камера FaceTime");
    const getUserMedia = vi.fn().mockResolvedValue(fake.stream);
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: { getUserMedia, enumerateDevices: vi.fn().mockResolvedValue([]) },
    });

    const a = await acquireCameraStream(null);
    const b = await acquireCameraStream(undefined);
    expect(getUserMedia).toHaveBeenCalledTimes(1);
    expect(a.stream).toBe(b.stream);
    expect(a.deviceLabel).toBe("HD-камера FaceTime");
    expect(activeCameraStreamCount()).toBe(1);

    a.release();
    expect(fake.stop).not.toHaveBeenCalled();
    expect(activeCameraStreamCount()).toBe(1);

    b.release();
    expect(fake.stop).toHaveBeenCalledTimes(1);
    expect(activeCameraStreamCount()).toBe(0);
  });

  it("release привязан к конкретной записи: если трек умер и создан новый поток, старые release его не гасят", async () => {
    const first = fakeStream("Камера 1");
    const second = fakeStream("Камера 1 (новая)");
    const getUserMedia = vi.fn().mockResolvedValueOnce(first.stream).mockResolvedValueOnce(second.stream);
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: { getUserMedia, enumerateDevices: vi.fn().mockResolvedValue([]) },
    });

    const a = await acquireCameraStream("cam-1");
    const b = await acquireCameraStream("cam-1");
    expect(getUserMedia).toHaveBeenCalledTimes(1);

    // Симулируем обрыв дорожки первого потока при двух активных держателях.
    first.stream.getVideoTracks()[0].stop();
    expect(first.stream.getVideoTracks()[0].readyState).toBe("ended");

    // Третий держатель получает свежий поток под тем же deviceId.
    const c = await acquireCameraStream("cam-1");
    expect(getUserMedia).toHaveBeenCalledTimes(2);
    expect(c.stream).toBe(second.stream);
    expect(activeCameraStreamCount()).toBe(1);

    // Освобождение первых двух держателей не трогает поток третьего.
    a.release();
    b.release();
    expect(second.stop).not.toHaveBeenCalled();
    expect(activeCameraStreamCount()).toBe(1);

    // Освобождение третьего останавливает второй поток.
    c.release();
    expect(second.stop).toHaveBeenCalledTimes(1);
    expect(activeCameraStreamCount()).toBe(0);
  });

  it("предпросмотр в редакторе по умолчанию выключен до действия пользователя", () => {
    expect(useLiveVideoPreview.getState().enabled).toBe(false);
  });

  it("классифицирует ошибки камеры и читает список видеоустройств", async () => {
    expect(classifyCameraError(Object.assign(new Error(), { name: "NotAllowedError" })).kind).toBe("denied");
    expect(classifyCameraError(Object.assign(new Error(), { name: "NotFoundError" })).kind).toBe("notFound");
    expect(classifyCameraError(Object.assign(new Error(), { name: "NotReadableError" })).kind).toBe("inUse");
    expect(classifyCameraError(new Error("boom")).kind).toBe("unavailable");

    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: {
        getUserMedia: vi.fn(),
        enumerateDevices: vi.fn().mockResolvedValue([
          { kind: "audioinput", deviceId: "mic1", label: "Микрофон" },
          { kind: "videoinput", deviceId: "cam1", label: "HD-камера FaceTime" },
          { kind: "videoinput", deviceId: "cam2", label: "" },
        ]),
      },
    });
    const devs = await listCameraDevices();
    expect(devs).toEqual([
      { deviceId: "cam1", label: "HD-камера FaceTime" },
      { deviceId: "cam2", label: "Камера 2" },
    ]);
  });
});
