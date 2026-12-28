import {
  Bar,
  CartesianGrid,
  BarChart as Chart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";

export interface Point {
  label: string;
  value: number;
}

interface Props {
  title: string;
  points: Point[];
  /** How a value reads, for example "1 h 20 m". */
  format: (value: number) => string;
  /** Minutes, so the axis steps in quarters and hours and not in tens. */
  minutes?: boolean;
}

const STEPS = [15, 30, 60, 120, 240, 480, 600, 1200, 3000, 6000, 12000];

/** Up to five round marks from zero past the largest value. */
export function minuteTicks(largest: number): number[] {
  const step = STEPS.find((s) => s * 4 >= largest) ?? Math.ceil(largest / 4 / 6000) * 6000;
  return Array.from({ length: Math.ceil(largest / step) + 1 }, (_, i) => i * step);
}

/** One series of bars, with the same figures as a table underneath. */
export function BarChart({ title, points, format, minutes = false }: Props) {
  const ticks = minutes ? minuteTicks(Math.max(...points.map((p) => p.value))) : undefined;
  if (points.every((point) => point.value === 0)) {
    return (
      <figure className="flex flex-col gap-2">
        <figcaption className="font-semibold">{title}</figcaption>
        <p className="text-muted">Nothing to show for this period.</p>
      </figure>
    );
  }
  return (
    <figure className="flex flex-col gap-2">
      <figcaption className="font-semibold">{title}</figcaption>
      <div aria-hidden className="h-44">
        <ResponsiveContainer
          width="100%"
          height="100%"
          initialDimension={{ width: 600, height: 176 }}
        >
          <Chart data={points} margin={{ top: 4, right: 0, bottom: 0, left: 0 }}>
            <CartesianGrid vertical={false} stroke="var(--border)" />
            <XAxis
              dataKey="label"
              tickLine={false}
              axisLine={{ stroke: "var(--border)" }}
              tick={{ fill: "var(--muted)", fontSize: 11 }}
              minTickGap={8}
            />
            <YAxis
              width={64}
              {...(ticks ? { ticks, domain: [0, ticks.at(-1) ?? 0] } : {})}
              tickLine={false}
              axisLine={false}
              allowDecimals={false}
              tick={{ fill: "var(--muted)", fontSize: 11 }}
              tickFormatter={format}
            />
            <Tooltip
              cursor={{ fill: "var(--sunken)" }}
              contentStyle={{
                background: "var(--surface)",
                border: "1px solid var(--border)",
                borderRadius: 8,
                color: "var(--text)",
              }}
              itemStyle={{ color: "var(--text)" }}
              formatter={(value) => [format(Number(value)), title]}
            />
            <Bar
              dataKey="value"
              fill="var(--primary)"
              radius={[4, 4, 0, 0]}
              maxBarSize={24}
              isAnimationActive={false}
            />
          </Chart>
        </ResponsiveContainer>
      </div>
      <details>
        <summary className="cursor-default text-muted text-xs">Show as a table</summary>
        <table className="mt-1 w-full">
          <thead className="sr-only">
            <tr>
              <th>When</th>
              <th>{title}</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-border">
            {points.map((point) => (
              <tr key={point.label}>
                <td className="py-1 text-muted">{point.label}</td>
                <td className="py-1 text-right tabular-nums">{format(point.value)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </figure>
  );
}
