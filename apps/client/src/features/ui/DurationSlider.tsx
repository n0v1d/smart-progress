import type { CSSProperties } from "react";
import { formatMinutes } from "../journeys/format";

const STEP = 5;
/** Matches the thumb in `index.css`, so the label stays over the dot. */
const THUMB = 24;

/** Drag the dot to say how long, five minutes at a time. */
export function DurationSlider({
  label,
  minutes,
  onChange,
  max = 360,
}: {
  label: string;
  minutes: number;
  onChange: (minutes: number) => void;
  max?: number;
}) {
  const value = Math.min(max, Math.max(0, minutes || 0));
  const share = value / max;
  return (
    <div className="relative select-none pt-7">
      <output
        aria-hidden
        className="-translate-x-1/2 pointer-events-none absolute top-0 whitespace-nowrap rounded-full bg-primary px-2 py-0.5 font-semibold text-on-primary text-xs tabular-nums"
        style={{ left: `calc(${share * 100}% + ${(0.5 - share) * THUMB}px)` }}
      >
        {formatMinutes(value)}
      </output>
      <input
        type="range"
        className="duration"
        aria-label={label}
        aria-valuetext={formatMinutes(value)}
        min={0}
        max={max}
        step={STEP}
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
        style={{ "--filled": `${share * 100}%` } as CSSProperties}
      />
    </div>
  );
}
