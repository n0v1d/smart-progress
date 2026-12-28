/** Turning the server's numbers into words. No progress rules live here. */
import type { Metric } from "@momentum/shared-types";

export function formatMinutes(total: number): string {
  const hours = Math.floor(total / 60);
  const minutes = Math.round(total % 60);
  if (hours === 0) return `${minutes} m`;
  return minutes === 0 ? `${hours} h` : `${hours} h ${minutes} m`;
}

type Unit = Pick<Metric, "method" | "unit_label">;

/** "1 video", not "1 videos", for the units people commonly type. */
const PLURALS = /(video|page|time|item|lesson|problem|question|chapter|session|task|book)s$/;

export function formatAmount(value: string, metric: Unit): string {
  if (metric.method === "time") return formatMinutes(Number(value));
  if (metric.method === "percentage") return `${value}%`;
  const unit = value === "1" ? metric.unit_label.replace(PLURALS, "$1") : metric.unit_label;
  return `${value} ${unit}`;
}

/** "27 of 100 videos", or just the total when there is no target. */
export function formatProgress(metric: Metric): string {
  if (metric.method === "percentage") return `${metric.current}%`;
  const target = metric.target_value;
  if (target === null || target === undefined) return formatAmount(metric.current, metric);
  if (metric.method === "time") {
    return `${formatAmount(metric.current, metric)} of ${formatAmount(target, metric)}`;
  }
  return `${metric.current} of ${formatAmount(target, metric)}`;
}

/** Time goals are typed in hours and stored in minutes. */
export const hoursToMinutes = (hours: string) => String(Math.round(Number(hours) * 60));
export const minutesToHours = (minutes: string) =>
  String(Math.round((Number(minutes) / 60) * 1000) / 1000);

export const formatDay = (date: string) =>
  new Date(`${date}T00:00:00`).toLocaleDateString(undefined, {
    day: "numeric",
    month: "short",
    year: "numeric",
  });
