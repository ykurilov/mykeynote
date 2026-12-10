// Круглая ручка поворота рядом с полем угла, как в Keynote: 0° — точка справа, угол растёт против часовой.
import { useRef, type PointerEvent } from "react";
import { angleFromPointer } from "../../logic/arrange";

export function RotationKnob({ angle, onChange, disabled }: { angle: number; onChange: (angle: number, final: boolean) => void; disabled?: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  const at = (e: PointerEvent) => {
    const r = ref.current!.getBoundingClientRect();
    return angleFromPointer({ x: r.left + r.width / 2, y: r.top + r.height / 2 }, { x: e.clientX, y: e.clientY }, e.shiftKey);
  };
  return (
    <div
      ref={ref}
      className={`rotation-knob ${disabled ? "rotation-knob--off" : ""}`}
      role="slider"
      aria-label="Ручка поворота"
      aria-valuemin={0}
      aria-valuemax={360}
      aria-valuenow={Math.round(angle)}
      onPointerDown={(e) => {
        if (disabled) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        onChange(at(e), false);
      }}
      onPointerMove={(e) => {
        if (e.currentTarget.hasPointerCapture(e.pointerId)) onChange(at(e), false);
      }}
      onPointerUp={(e) => {
        if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
        e.currentTarget.releasePointerCapture(e.pointerId);
        onChange(at(e), true);
      }}
    >
      <span className="rotation-knob__dial" style={{ transform: `rotate(${-angle}deg)` }}>
        <span className="rotation-knob__dot" />
      </span>
    </div>
  );
}
