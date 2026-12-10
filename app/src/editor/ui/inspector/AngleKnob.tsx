// Круглая ручка угла (градиент и динамический фон), как у Keynote.
import { useRef } from "react";

/** Круглая ручка угла: точка показывает направление градиента. size — диаметр в пт. Замер s37: у Keynote везде 20, точка 6 пт прижата к краю круга. */
export function AngleKnob({ angle, onChange, label = "Угол градиента", size = 20 }: { angle: number; onChange: (keynoteAngle: number) => void; label?: string; size?: number }) {
  const ref = useRef<HTMLSpanElement>(null);
  const pick = (e: React.PointerEvent) => {
    const r = ref.current?.getBoundingClientRect();
    if (!r) return;
    const dx = e.clientX - (r.left + r.width / 2);
    const dy = r.top + r.height / 2 - e.clientY;
    onChange(Math.round((Math.atan2(dy, dx) * 180) / Math.PI + 360) % 360);
  };
  const rad = (angle * Math.PI) / 180;
  const c = size / 2;
  const reach = (size * 7.25) / 20;
  const dot = (size * 6) / 20;
  return (
    <span
      ref={ref}
      className="angle-knob"
      style={size === 20 ? undefined : { width: size, height: size }}
      role="slider"
      aria-label={label}
      aria-valuenow={angle}
      aria-valuemin={0}
      aria-valuemax={359}
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        pick(e);
      }}
      onPointerMove={(e) => e.buttons === 1 && pick(e)}
    >
      <span className="angle-knob__dot" style={{ width: dot, height: dot, left: c + Math.cos(rad) * reach - dot / 2, top: c - Math.sin(rad) * reach - dot / 2 }} />
    </span>
  );
}
