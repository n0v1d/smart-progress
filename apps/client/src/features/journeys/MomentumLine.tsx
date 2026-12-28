/**
 * How far, and what today asks: the fill is progress so far, the ticks just
 * ahead of it are today's minimum and full targets (DESIGN_SYSTEM.md).
 */
export function MomentumLine({
  label,
  percent,
  marks = [],
}: {
  label: string;
  percent: number;
  marks?: (number | null | undefined)[];
}) {
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuenow={percent}
      aria-valuemin={0}
      aria-valuemax={100}
      className="relative h-1.5 w-full rounded-full bg-border"
    >
      <div
        className="h-full rounded-full bg-[var(--accent,var(--primary))] transition-[width] duration-300 ease-out motion-reduce:transition-none"
        style={{ width: `${percent}%` }}
      />
      {[...new Set(marks)].map(
        (mark) =>
          typeof mark === "number" &&
          mark > percent && (
            <span
              key={mark}
              aria-hidden
              className="-top-0.5 absolute h-2.5 w-0.5 rounded-full bg-muted"
              style={{ left: `min(${mark}%, calc(100% - 2px))` }}
            />
          ),
      )}
    </div>
  );
}
