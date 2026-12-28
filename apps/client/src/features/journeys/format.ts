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
  if (metric.method === "percentage" || metric.method === "milestones") return `${value}%`;
  const unit = value === "1" ? metric.unit_label.replace(PLURALS, "$1") : metric.unit_label;
  return `${value} ${unit}`;
}

/**
 * How much of a day's target is done: "30 m of 1 h", "1 of 3 videos". Past the
 * target it reads "3 tasks, goal 2", which "3 of 2" would not.
 */
export function formatDone(done: string, target: string, metric: Unit): string {
  if (Number(done) > Number(target) && Number(target) > 0) {
    const goal = formatAmount(target, metric).replace(/ \D+$/, "");
    return `${formatAmount(done, metric)}, goal ${metric.method === "time" ? formatAmount(target, metric) : goal}`;
  }
  const repeatsUnit = metric.method === "time" || metric.method === "percentage";
  return `${repeatsUnit ? formatAmount(done, metric) : done} of ${formatAmount(target, metric)}`;
}

/** "27 of 100 videos", or just the total when there is no target. */
export function formatProgress(metric: Metric): string {
  if (metric.method === "percentage" || metric.method === "milestones") return `${metric.current}%`;
  const target = metric.target_value;
  if (metric.method === "tasks" && target === "0") return "No tasks yet";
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
  parseDay(date).toLocaleDateString(undefined, {
    day: "numeric",
    month: "short",
    year: "numeric",
  });

/** A `YYYY-MM-DD` as a local date, and back. */
export const parseDay = (date: string) => new Date(`${date}T00:00:00`);
export const dayString = (date: Date) =>
  `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
export const addDays = (date: string, days: number) => {
  const moved = parseDay(date);
  moved.setDate(moved.getDate() + days);
  return dayString(moved);
};

export const formatShortDay = (date: string) =>
  parseDay(date).toLocaleDateString(undefined, {
    weekday: "short",
    day: "numeric",
    month: "short",
  });

export function formatStreak({ current, unit }: { current: number; unit: string }) {
  const word = unit === "weeks" ? "week" : "day";
  return `${current}-${word} streak`;
}

export const plural = (count: number, word: string) => `${count} ${word}${count === 1 ? "" : "s"}`;
