import type { Report } from "@momentum/shared-types";
import { Button, cn } from "@momentum/ui";
import {
  CalendarCheck,
  CheckCheck,
  ChevronLeft,
  ChevronRight,
  Clock,
  Flame,
  type LucideIcon,
  Target,
  Timer,
} from "lucide-react";
import { useState } from "react";
import { Link } from "react-router";
import { Loading } from "../daily/Loading";
import { formatDay, formatMinutes, plural } from "../journeys/format";
import { BarChart } from "./BarChart";
import { describeForecast } from "./describe";
import { type PeriodName, useReport } from "./queries";

const PERIODS: { name: PeriodName; label: string }[] = [
  { name: "day", label: "Day" },
  { name: "week", label: "Week" },
  { name: "month", label: "Month" },
  { name: "year", label: "Year" },
];
const WEEKDAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** The day after an ISO date, without the computer's timezone getting in. */
const nextDay = (date: string) =>
  new Date(Date.parse(`${date}T00:00:00Z`) + 86_400_000).toISOString().slice(0, 10);

const minutesText = (value: number) => formatMinutes(value);

export function ReportsPage() {
  const [period, setPeriod] = useState<PeriodName>("week");
  const [date, setDate] = useState<string>();
  const report = useReport(period, date);
  const data = report.data;

  return (
    <>
      <h1 className="sr-only">Analytics</h1>
      <div className="mb-6 flex flex-wrap items-center gap-2">
        {PERIODS.map(({ name, label }) => (
          <Button
            key={name}
            variant={name === period ? "secondary" : "ghost"}
            aria-pressed={name === period}
            onClick={() => setPeriod(name)}
          >
            {label}
          </Button>
        ))}
        {data && (
          <div className="ml-auto flex items-center gap-1">
            <Button
              variant="ghost"
              aria-label="Earlier"
              onClick={() => setDate(data.previous_from)}
            >
              <ChevronLeft />
            </Button>
            <span className="tabular-nums">
              {formatDay(data.from)}
              {data.to !== data.from && ` – ${formatDay(data.to)}`}
            </span>
            <Button variant="ghost" aria-label="Later" onClick={() => setDate(nextDay(data.to))}>
              <ChevronRight />
            </Button>
          </div>
        )}
      </div>
      <Loading query={report} />
      {data && <Body data={data} />}
    </>
  );
}

function Figure({
  icon: Icon,
  label,
  value,
  change,
}: {
  icon: LucideIcon;
  label: string;
  value: string;
  change: string;
}) {
  return (
    <div title={change} className="tile lift flex flex-col items-center gap-1 p-4 text-center">
      <Icon aria-hidden className="size-5 text-primary" />
      <dd className="font-semibold text-2xl tabular-nums">{value}</dd>
      <dt className="text-muted text-xs">{label}</dt>
      <dd className="text-muted text-xs tabular-nums">{change}</dd>
    </div>
  );
}

function versus(now: number, before: number, text: (value: number) => string) {
  const difference = now - before;
  if (difference === 0) return "Same as before";
  return `${text(Math.abs(difference))} ${difference > 0 ? "more" : "less"} than before`;
}

function Body({ data }: { data: Report }) {
  const { totals, previous } = data;
  const buckets = data.buckets.map((bucket) => ({
    label:
      data.period === "year"
        ? (MONTHS[Number(bucket.from.slice(5, 7)) - 1] ?? bucket.from)
        : String(Number(bucket.from.slice(8))),
    value: bucket.minutes,
  }));
  const figures = [
    {
      icon: Clock,
      label: "Time logged",
      value: minutesText(totals.minutes),
      change: versus(totals.minutes, previous.minutes, minutesText),
    },
    {
      icon: Target,
      label: "Consistency",
      value: totals.consistency === null ? "—" : `${totals.consistency}%`,
      change:
        totals.planned > 0 ? `${totals.met} of ${totals.planned} targets met` : "Nothing planned",
    },
    {
      icon: CalendarCheck,
      label: "Active days",
      value: String(totals.active_days),
      change: versus(totals.active_days, previous.active_days, String),
    },
    {
      icon: Timer,
      label: "Focus sessions",
      value: String(totals.focus_sessions),
      change: `${minutesText(totals.focus_minutes)} of focus`,
    },
    {
      icon: CheckCheck,
      label: "Finished",
      value: plural(totals.tasks_done, "task"),
      change: plural(totals.journeys_completed, "journey"),
    },
    {
      icon: Flame,
      label: "Longest streak",
      value: plural(data.best_streak, "day"),
      change:
        data.begun > 0 ? `${data.finished} of ${data.begun} journeys completed` : "No journeys yet",
    },
  ];

  return (
    <div className="flex flex-col gap-8">
      <dl className="rise grid grid-cols-3 gap-3">
        {figures.map((figure) => (
          <Figure key={figure.label} {...figure} />
        ))}
      </dl>

      {data.period !== "day" && (
        <BarChart title="Time logged" points={buckets} format={minutesText} minutes />
      )}

      {data.by_journey.length > 0 && <TimeSplit data={data} />}

      <BarChart
        title="Activity by weekday"
        points={data.weekdays.map((value, i) => ({ label: WEEKDAYS[i] ?? "", value }))}
        format={String}
      />
      <BarChart
        title="Activity by hour"
        points={data.hours.map((value, hour) => ({
          label: `${String(hour).padStart(2, "0")}:00`,
          value,
        }))}
        format={String}
      />

      {data.forecasts.length > 0 && (
        <section aria-labelledby="forecasts">
          <h2 id="forecasts" className="mb-2 font-semibold">
            Where journeys are heading
          </h2>
          <ul className="divide-y divide-border">
            {data.forecasts.map((forecast) => (
              <li key={forecast.journey_id} className="py-2">
                <Link to={`/journeys/${forecast.journey_id}`} className="font-semibold">
                  {forecast.name}
                </Link>
                {describeForecast(forecast).map((line) => (
                  <p key={line} className="text-muted">
                    {line}
                  </p>
                ))}
                {forecast.behind && <p className="text-warning">Behind the deadline.</p>}
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}

function TimeSplit({ data }: { data: Report }) {
  const most = Math.max(...data.by_journey.map((share) => share.minutes), 1);
  return (
    <section aria-labelledby="split">
      <h2 id="split" className="mb-2 font-semibold">
        Where the time went
      </h2>
      <ul className="flex flex-col gap-2">
        {data.by_journey.map((share) => (
          <li key={share.journey_id ?? "none"}>
            <div className="flex justify-between gap-4">
              <span className="min-w-0 truncate">{share.name}</span>
              <span className="tabular-nums">{minutesText(share.minutes)}</span>
            </div>
            <div aria-hidden className="h-1.5 rounded-full bg-sunken">
              <div
                className={cn("h-full rounded-full bg-primary")}
                style={{ width: `${(share.minutes * 100) / most}%` }}
              />
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}
