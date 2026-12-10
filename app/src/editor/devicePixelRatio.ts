// Плотность экрана, на котором стоит окно; меняется при переносе окна на другой экран.
import { useSyncExternalStore } from "react";

function subscribe(onChange: () => void): () => void {
  let query: MediaQueryList | null = null;
  const watch = () => {
    query?.removeEventListener("change", update);
    query = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
    query.addEventListener("change", update);
  };
  const update = () => {
    watch();
    onChange();
  };
  watch();
  return () => query?.removeEventListener("change", update);
}

export function useDevicePixelRatio(): number {
  return useSyncExternalStore(subscribe, () => window.devicePixelRatio);
}
