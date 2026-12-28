import type { JourneyForecast } from "@momentum/shared-types";
import { formatDay, formatMinutes } from "../journeys/format";

function rate(forecast: JourneyForecast, value: string) {
  const amount =
    forecast.method === "time" ? formatMinutes(Number(value)) : `${value} ${forecast.unit_label}`;
  return `${amount} a ${forecast.weekly ? "week" : "day"}`;
}

/** A forecast in words. */
export function describeForecast(forecast: JourneyForecast): string[] {
  const lines = [
    forecast.predicted
      ? `Done around ${formatDay(forecast.predicted)} at ${rate(forecast, forecast.pace)}.`
      : "Not enough data yet to predict a finish date.",
  ];
  if (forecast.deadline) {
    const due = `Deadline ${formatDay(forecast.deadline)}`;
    if (forecast.required) {
      lines.push(`${due}: needs ${rate(forecast, forecast.required)}.`);
    } else {
      lines.push(`${due} has passed or is today.`);
    }
  }
  return lines;
}
