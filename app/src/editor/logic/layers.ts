// Порядок слоёв → команда ядра moveObjects { objects, toIndex }.
// toIndex — позиция в списке без перемещаемых объектов (см. apply.rs).
export type LayerAction = "front" | "back" | "forward" | "backward";

export function layerMove(
  order: readonly string[],
  selected: readonly string[],
  action: LayerAction,
): { objects: string[]; toIndex: number } | null {
  const set = new Set(selected);
  const objects = order.filter((id) => set.has(id));
  if (objects.length === 0) return null;
  const rest = order.filter((id) => !set.has(id));
  const positions = objects.map((id) => order.indexOf(id));
  const unchanged = (toIndex: number) => {
    const next = [
      ...rest.slice(0, toIndex),
      ...objects,
      ...rest.slice(toIndex),
    ];
    return next.every((id, i) => id === order[i]);
  };
  let toIndex: number;
  switch (action) {
    case "front":
      toIndex = rest.length;
      break;
    case "back":
      toIndex = 0;
      break;
    case "forward": {
      const above = order
        .slice(Math.max(...positions) + 1)
        .find((id) => !set.has(id));
      if (!above) return null;
      toIndex = rest.indexOf(above) + 1;
      break;
    }
    case "backward": {
      const below = order
        .slice(0, Math.min(...positions))
        .reverse()
        .find((id) => !set.has(id));
      if (!below) return null;
      toIndex = rest.indexOf(below);
      break;
    }
  }
  return unchanged(toIndex) ? null : { objects, toIndex };
}
