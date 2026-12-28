import { cn } from "@momentum/ui";
import type { ReactNode } from "react";

/** Progress as a ring, with whatever matters most in the middle. */
export function Ring({
  label,
  percent,
  size = 56,
  stroke = 6,
  children,
  className,
}: {
  label: string;
  percent: number;
  size?: number;
  stroke?: number;
  children?: ReactNode;
  className?: string;
}) {
  const radius = (size - stroke) / 2;
  const around = 2 * Math.PI * radius;
  const full = Math.min(100, Math.max(0, percent));
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuenow={percent}
      aria-valuemin={0}
      aria-valuemax={100}
      className={cn("relative grid shrink-0 place-items-center", full === 100 && "pop", className)}
      style={{ width: size, height: size }}
    >
      <svg aria-hidden width={size} height={size} className="-rotate-90 absolute inset-0">
        <circle
          cx={size / 2}
          cy={size / 2}
          r={radius}
          fill="none"
          stroke="var(--track)"
          strokeWidth={stroke}
        />
        <circle
          cx={size / 2}
          cy={size / 2}
          r={radius}
          fill="none"
          stroke="var(--accent, var(--primary))"
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={around}
          strokeDashoffset={around * (1 - full / 100)}
          opacity={full === 0 ? 0 : 1}
          className="transition-[stroke-dashoffset] duration-700 ease-out motion-reduce:transition-none"
        />
      </svg>
      <span className="relative">{children}</span>
    </div>
  );
}
