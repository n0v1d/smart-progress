import type { Journey, ProgressEntry, TodayItem, TodayView } from "@momentum/shared-types";
import { Button, Input } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { Target } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router";
import { ErrorNote } from "../../components";
import { api, dataFrom, ensureOk } from "../../lib/api";
import { idempotent, useOperationKey } from "../../lib/operation";
import { accentStyle, ICONS } from "../journeys/catalog";
import {
  addDays,
  formatAmount,
  formatDone,
  formatShortDay,
  formatStreak,
} from "../journeys/format";
import { LogForm } from "../journeys/LogForm";
import { MomentumLine } from "../journeys/MomentumLine";
import { canQuickAdd, QuickAdd } from "../journeys/QuickAdd";
import { useRefresh } from "../journeys/queries";
import { tasksKey, useListChange } from "../projects/queries";
import { DaysOff, useDaysChanged } from "./DaysOff";
import { Loading } from "./Loading";
import { useToday } from "./queries";

/* Remembered for one day only: tomorrow starts with the full plan again. */
const MINIMUM_KEY = "momentum.minimumDay";

interface Logged {
  journey: Journey;
  entry: ProgressEntry;
}

export function TodayPage() {
  const today = useToday();
  return (
    <>
      <h1 className="font-semibold text-xl">Today</h1>
      {today.data && <p className="mb-6 text-muted">{formatShortDay(today.data.date)}</p>}
      <Loading query={today} />
      {today.data && <Plan view={today.data} />}
    </>
  );
}

function Plan({ view }: { view: TodayView }) {
  const [minimumDay, setMinimumDay] = useState(() => localStorage.getItem(MINIMUM_KEY));
  const [logged, setLogged] = useState<Logged>();
  const minimum = minimumDay === view.date;
  const remember = (journey: Journey, entry: ProgressEntry) => setLogged({ journey, entry });

  function toggleMinimum() {
    if (minimum) localStorage.removeItem(MINIMUM_KEY);
    else localStorage.setItem(MINIMUM_KEY, view.date);
    setMinimumDay(minimum ? null : view.date);
  }

  /* On a minimum day, meeting the minimum finishes the journey for today. */
  const groupOf = ({ group, journey }: TodayItem) =>
    minimum && journey.today.status === "met_min" ? "done" : group;
  const inGroup = (name: string) => view.items.filter((item) => groupOf(item) === name);
  const start = view.items.find(
    (item) => item.journey.id === view.start_here && groupOf(item) !== "done",
  );
  const rest = (name: string) => inGroup(name).filter((item) => item !== start);
  const completion = minimum ? view.completion_min : view.completion_full;
  const met = minimum ? view.met_min : view.met_full;
  const sections = [
    { title: "Top priorities", items: rest("priority") },
    { title: start ? "Then" : "Scheduled", items: rest("scheduled") },
    { title: "Optional", items: minimum ? [] : rest("optional") },
    { title: "Done today", items: inGroup("done") },
  ];
  const row = (item: TodayItem) => (
    <Row
      key={item.journey.id}
      journey={item.journey}
      minimum={minimum}
      date={view.date}
      onLogged={remember}
    />
  );

  return (
    <div className="flex flex-col gap-6">
      {view.items.length === 0 ? (
        <p className="text-muted">
          Nothing to do yet.{" "}
          <Link to="/journeys" className="text-primary underline">
            Start a journey
          </Link>{" "}
          and it will show up here.
        </p>
      ) : (
        <section aria-label="Today's progress" className="flex flex-col gap-2">
          {view.day_off && (
            <p className="rounded-card border border-border bg-surface p-4">
              Today is a {view.day_off} day. Your streaks are safe.
            </p>
          )}
          {view.planned > 0 && (
            <>
              <p className="tabular-nums">
                <span className="font-semibold text-2xl">{completion ?? 0}%</span>{" "}
                <span className="text-muted">
                  {met} of {view.planned} {minimum ? "minimums" : "targets"} met
                  {view.global_streak.current > 0 && ` · ${formatStreak(view.global_streak)}`}
                </span>
              </p>
              <MomentumLine label="Today" percent={completion ?? 0} />
            </>
          )}
          <label className="flex items-center gap-1.5">
            <input type="checkbox" checked={minimum} onChange={toggleMinimum} />
            Minimum effort mode: just keep the streaks going
          </label>
        </section>
      )}

      {logged && <Undo logged={logged} onDone={() => setLogged(undefined)} />}

      {start && (
        <section aria-label="Start here">
          <h2 className="mb-1 font-semibold text-[15px]">Start here</h2>
          <ul className="rounded-card border border-border bg-surface px-3">{row(start)}</ul>
        </section>
      )}
      {sections.map(
        ({ title, items }) =>
          items.length > 0 && (
            <section key={title} aria-label={title}>
              <h2 className="mb-1 font-semibold text-[15px]">{title}</h2>
              <ul className="flex flex-col divide-y divide-border">{items.map(row)}</ul>
            </section>
          ),
      )}

      <DaysOff view={view} />
    </div>
  );
}

/** Takes back the entry made a moment ago, wherever its row went. */
function Undo({ logged, onDone }: { logged: Logged; onDone: () => void }) {
  const refresh = useRefresh();
  const operation = useOperationKey();
  const undo = useMutation({
    mutationFn: () =>
      dataFrom(
        api.POST("/api/v1/progress-events/{id}/void", {
          params: {
            path: { id: logged.entry.id },
            header: idempotent(operation.keyFor(logged.entry.id)),
          },
        }),
      ),
    onSuccess: (saved) => {
      operation.done();
      refresh(saved);
      onDone();
    },
    networkMode: "always",
  });
  const { journey, entry } = logged;

  return (
    <div role="status" className="flex items-center gap-3 text-muted">
      <span>
        {entry.kind === "add" ? "Logged" : "Total set to"}{" "}
        {formatAmount(entry.amount, journey.metric)} on {journey.name}.
      </span>
      <Button variant="ghost" disabled={undo.isPending} onClick={() => undo.mutate()}>
        Undo
      </Button>
      <ErrorNote error={undo.error} />
    </div>
  );
}

const DAY_OFF: Record<string, string> = {
  rest: "Rest day",
  excused: "Off today",
  paused: "Paused",
};

function describeToday(journey: Journey, minimum: boolean) {
  const { today, metric } = journey;
  if (!today.scheduled) {
    const why = DAY_OFF[today.status] ?? "Not planned today";
    return Number(today.credit) > 0 ? `${why} · ${formatAmount(today.credit, metric)} done` : why;
  }
  const target = minimum ? today.min_target : today.full_target;
  const left = minimum ? today.left_min : today.left_full;
  const amount = formatDone(today.credit, target ?? "0", metric);
  return left && left !== "0" ? `${amount} · ${formatAmount(left, metric)} to go` : amount;
}

function Row({
  journey,
  minimum,
  date,
  onLogged,
}: {
  journey: Journey;
  minimum: boolean;
  date: string;
  onLogged: (journey: Journey, entry: ProgressEntry) => void;
}) {
  const [panel, setPanel] = useState<"log" | "skip">();
  const Icon = ICONS[journey.icon] ?? Target;
  const { metric, today, streak, week } = journey;
  const toggle = (name: "log" | "skip") => setPanel(panel === name ? undefined : name);
  const skippable = today.scheduled && today.status === "pending";
  const facts = [
    describeToday(journey, minimum),
    week && `${week.done} of ${week.needed} this week`,
    streak && streak.current > 0 && formatStreak(streak),
  ].filter(Boolean);

  return (
    <li className="flex flex-col gap-2 py-3" style={accentStyle(journey.accent)}>
      <div className="flex items-center gap-3">
        <Icon className="size-4.5 shrink-0 text-(--accent)" />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <Link
            to={`/journeys/${journey.id}`}
            className="truncate rounded-control font-semibold focus-visible:outline-2 focus-visible:outline-primary"
          >
            {journey.name}
          </Link>
          {typeof metric.percent === "number" && (
            <MomentumLine
              label={`${journey.name} progress`}
              percent={metric.percent}
              marks={[today.min_mark, today.full_mark]}
            />
          )}
          <span className="text-muted text-xs tabular-nums">{facts.join(" · ")}</span>
          {(journey.next_action || journey.next_task) && (
            <span className="truncate text-xs">
              Next: {journey.next_action || journey.next_task?.title}
            </span>
          )}
        </div>
        {skippable && (
          <Button
            variant="ghost"
            aria-expanded={panel === "skip"}
            aria-label={`Not today: ${journey.name}`}
            onClick={() => toggle("skip")}
          >
            Not today
          </Button>
        )}
        {journey.status === "active" && metric.kinds.length > 0 && (
          <Button
            variant="ghost"
            aria-expanded={panel === "log"}
            aria-label={`Log progress on ${journey.name}`}
            onClick={() => toggle("log")}
          >
            Log
          </Button>
        )}
        {canQuickAdd(journey) && <QuickAdd journey={journey} onLogged={onLogged} />}
        {journey.status === "active" && metric.method === "time" && (
          <Link
            to={`/focus?journey=${journey.id}`}
            aria-label={`Focus on ${journey.name}`}
            className="cursor-default rounded-control px-3 py-2 text-muted hover:text-text focus-visible:outline-2 focus-visible:outline-primary"
          >
            Focus
          </Link>
        )}
        {journey.status === "active" && metric.method === "tasks" && journey.next_task && (
          <TickNext journeyId={journey.id} task={journey.next_task} />
        )}
      </div>
      {panel === "log" && <LogForm journey={journey} metric={metric} onLogged={onLogged} />}
      {panel === "skip" && <Skip journey={journey} date={date} />}
    </li>
  );
}

/** Ticks the suggested task without opening the journey. */
function TickNext({ journeyId, task }: { journeyId: string; task: { id: string; title: string } }) {
  const tick = useListChange(tasksKey(journeyId), (id: string, key) =>
    dataFrom(
      api.POST("/api/v1/tasks/{id}/completion", {
        params: { path: { id }, header: idempotent(key) },
        body: { done: true },
      }),
    ),
  );
  return (
    <>
      <Button
        variant="secondary"
        aria-label={`Done: ${task.title}`}
        disabled={tick.isPending}
        onClick={() => tick.mutate(task.id)}
      >
        Done
      </Button>
      <ErrorNote error={tick.error} />
    </>
  );
}

/** A planned rest day, or the session moved to another day. */
function Skip({ journey, date }: { journey: Journey; date: string }) {
  const changed = useDaysChanged();
  const operation = useOperationKey();
  const [to, setTo] = useState(addDays(date, 1));
  const rest = useMutation({
    mutationFn: () => {
      const body = { from: date, to: date, kind: "rest", journey_id: journey.id };
      return ensureOk(
        api.POST("/api/v1/day-exceptions", {
          params: { header: idempotent(operation.keyFor(body)) },
          body,
        }),
      );
    },
    onSuccess: () => {
      operation.done();
      changed();
    },
    networkMode: "always",
  });
  const move = useMutation({
    mutationFn: () => {
      const body = { from: date, to };
      return ensureOk(
        api.POST("/api/v1/journeys/{id}/reschedule", {
          params: { path: { id: journey.id }, header: idempotent(operation.keyFor(body)) },
          body,
        }),
      );
    },
    onSuccess: () => {
      operation.done();
      changed();
    },
    networkMode: "always",
  });
  const busy = rest.isPending || move.isPending;

  return (
    <div className="flex flex-col gap-2 pl-7">
      <div className="flex flex-wrap items-center gap-2">
        <Button variant="secondary" disabled={busy} onClick={() => rest.mutate()}>
          Rest today
        </Button>
        {journey.schedule?.mode === "weekdays" && (
          <>
            <span className="text-muted">or move it to</span>
            <Input
              type="date"
              aria-label="Move to"
              className="w-38"
              min={addDays(date, 1)}
              max={addDays(date, 60)}
              value={to}
              onChange={(event) => setTo(event.target.value)}
            />
            <Button variant="secondary" disabled={busy || !to} onClick={() => move.mutate()}>
              Move
            </Button>
          </>
        )}
      </div>
      <ErrorNote error={rest.error ?? move.error} />
    </div>
  );
}
