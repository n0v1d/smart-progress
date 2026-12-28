import type { Journey, ProgressEntry, TodayItem, TodayView } from "@momentum/shared-types";
import { Button, cn, Input } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import {
  ArrowRight,
  CalendarDays,
  Check,
  Leaf,
  Moon,
  Pencil,
  Sprout,
  type Sun,
  Target,
  Timer,
  Undo2,
} from "lucide-react";
import { useState } from "react";
import { Link, useNavigate } from "react-router";
import { ErrorNote } from "../../components";
import { api, dataFrom, ensureOk } from "../../lib/api";
import { idempotent, useOperationKey } from "../../lib/operation";
import { accentStyle, ICONS } from "../journeys/catalog";
import { addDays, formatAmount, formatDone, formatShortDay } from "../journeys/format";
import { LogForm } from "../journeys/LogForm";
import { canQuickAdd, QuickAdd, stillOpen } from "../journeys/QuickAdd";
import { useRefresh } from "../journeys/queries";
import { tasksKey, useListChange } from "../projects/queries";
import { Chip, Empty, IconButton, Streak } from "../ui/bits";
import { Ring } from "../ui/Ring";
import { DaysOff, useDaysChanged } from "./DaysOff";
import { Loading } from "./Loading";
import { useToday } from "./queries";

/* Remembered for one day only: tomorrow starts with the full plan again. */
const MINIMUM_KEY = "momentum.minimumDay";

interface Logged {
  journey: Journey;
  entry: ProgressEntry;
}

export function TodayPage({ shop = false }: { shop?: boolean }) {
  const today = useToday();
  return (
    <>
      <Loading query={today} />
      {today.data ? (
        <Plan view={today.data} shop={shop} />
      ) : (
        <h1 className="font-semibold text-2xl">Today</h1>
      )}
    </>
  );
}

function Plan({ view, shop }: { view: TodayView; shop: boolean }) {
  const navigate = useNavigate();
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
  const completion = (minimum ? view.completion_min : view.completion_full) ?? 0;
  const met = minimum ? view.met_min : view.met_full;
  const sections = [
    { title: "Top priorities", items: rest("priority") },
    { title: start ? "Then" : "Scheduled", items: rest("scheduled") },
    { title: "Optional", items: minimum ? [] : rest("optional") },
    { title: "Done today", items: inGroup("done") },
  ];
  const card = (item: TodayItem, lead = false) => (
    <Card
      key={item.journey.id}
      journey={item.journey}
      lead={lead}
      done={groupOf(item) === "done"}
      minimum={minimum}
      date={view.date}
      moved={view.upcoming.some(
        (off) => off.journey_id === item.journey.id && off.from === view.date && !!off.moved_from,
      )}
      onLogged={remember}
    />
  );

  return (
    <div className="flex flex-col gap-7">
      <section aria-label="Today's progress" className="flex items-center gap-5">
        {view.planned > 0 && (
          <Ring label="Today" percent={completion} size={104} stroke={10}>
            <span className="font-semibold text-2xl tabular-nums">{completion}%</span>
          </Ring>
        )}
        <div className="flex flex-1 flex-col gap-2">
          <h1 className="font-semibold text-2xl">Today</h1>
          <p className="text-muted">{formatShortDay(view.date)}</p>
          <div className="flex flex-wrap items-center gap-2">
            {view.planned > 0 && (
              <Chip
                icon={Check}
                value={`${met}/${view.planned}`}
                label={`${met} of ${view.planned} ${minimum ? "minimums" : "targets"} met`}
              />
            )}
            {view.global_streak.current > 0 && <Streak {...view.global_streak} />}
            {view.day_off && (
              <Chip icon={Moon} value={`${view.day_off} day`} label="Your streaks are safe" />
            )}
          </div>
        </div>
        {view.items.length > 0 && (
          <Button
            variant="secondary"
            aria-pressed={minimum}
            aria-label="Minimum effort mode"
            title="Low on energy? Just keep the streaks going."
            className={cn(
              "self-start rounded-full",
              minimum && "border-primary bg-primary text-on-primary hover:bg-primary/90",
            )}
            onClick={toggleMinimum}
          >
            <Leaf />
            Minimum day
          </Button>
        )}
      </section>

      {view.items.length === 0 && (
        <Empty icon={Sprout} title="Nothing to do yet">
          <Button onClick={() => navigate("/journeys/new")}>Start a journey</Button>
        </Empty>
      )}

      {start && (
        <section aria-label="Start here">
          <Heading icon={ArrowRight}>Start here</Heading>
          <ul className="grid">{card(start, true)}</ul>
        </section>
      )}
      {sections.map(
        ({ title, items }) =>
          items.length > 0 && (
            <section key={title} aria-label={title}>
              <Heading>{title}</Heading>
              <ul className="grid grid-cols-2 items-start gap-3">
                {items.map((item) => card(item))}
              </ul>
            </section>
          ),
      )}

      <DaysOff view={view} shop={shop} />
      {logged && <Undo logged={logged} onDone={() => setLogged(undefined)} />}
    </div>
  );
}

function Heading({ icon: Icon, children }: { icon?: typeof Sun; children: string }) {
  return (
    <h2 className="mb-2 flex items-center gap-1.5 font-semibold text-muted text-xs uppercase tracking-wide">
      {Icon && <Icon className="size-3.5 text-primary" />}
      {children}
    </h2>
  );
}

/** Takes back the entry made a moment ago, wherever its card went. */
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
    <div
      role="status"
      className="rise -translate-x-1/2 tile fixed bottom-5 left-1/2 z-40 flex items-center gap-3 rounded-full py-1.5 pr-2 pl-5 shadow-xl"
    >
      <span className="whitespace-nowrap">
        {entry.kind === "add" ? "Logged" : "Total set to"}{" "}
        {formatAmount(entry.amount, journey.metric)} on {journey.name}
      </span>
      <Button
        variant="ghost"
        className="rounded-full"
        disabled={undo.isPending}
        onClick={() => undo.mutate()}
      >
        <Undo2 />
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
  const done = formatDone(today.credit, target ?? "0", metric);
  // Paused or stopped today: that starts tomorrow.
  const owed = journey.status !== "active" && today.status === "pending";
  return owed ? `${done} · today still counts` : done;
}

function Card({
  journey,
  lead,
  done,
  minimum,
  date,
  moved,
  onLogged,
}: {
  journey: Journey;
  lead: boolean;
  done: boolean;
  minimum: boolean;
  date: string;
  /** Today's session was already moved here. */
  moved: boolean;
  onLogged: (journey: Journey, entry: ProgressEntry) => void;
}) {
  const navigate = useNavigate();
  const [panel, setPanel] = useState<"log" | "skip">();
  const Icon = ICONS[journey.icon] ?? Target;
  const { metric, today, streak, week } = journey;
  const toggle = (name: "log" | "skip") => setPanel(panel === name ? undefined : name);
  const skippable = today.scheduled && today.status === "pending";
  const next = journey.next_action || journey.next_task?.title;
  const picture = done ? (
    <Check className="pop size-6 text-(--accent)" />
  ) : (
    <Icon className="size-6 text-(--accent)" />
  );

  return (
    <li
      className={cn(
        "tile rise flex flex-col gap-3 p-4",
        lead && "border-primary/50",
        done && "opacity-75",
      )}
      style={accentStyle(journey.accent)}
    >
      <div className="flex items-center gap-4">
        {typeof metric.percent === "number" ? (
          <Ring label={`${journey.name} progress`} percent={metric.percent} size={lead ? 72 : 56}>
            {picture}
          </Ring>
        ) : (
          <span className="grid size-14 shrink-0 place-items-center rounded-full bg-sunken">
            {picture}
          </span>
        )}
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <div className="flex items-center gap-2">
            <Link
              to={`/journeys/${journey.id}`}
              className={cn(
                "cursor-default truncate rounded-control font-semibold hover:text-primary focus-visible:outline-2 focus-visible:outline-primary",
                lead && "text-lg",
              )}
            >
              {journey.name}
            </Link>
            {streak && streak.current > 0 && <Streak {...streak} />}
            {week && (
              <Chip
                icon={CalendarDays}
                value={`${week.done}/${week.needed}`}
                label={`${week.done} of ${week.needed} this week`}
              />
            )}
          </div>
          <span className="text-muted tabular-nums">{describeToday(journey, minimum)}</span>
          {next && !done && (
            <span className="flex items-center gap-1 text-xs">
              <ArrowRight aria-label="Next:" className="size-3 shrink-0 text-(--accent)" />
              <span className="truncate">{next}</span>
            </span>
          )}
        </div>
      </div>
      <div className="flex items-center justify-end gap-2 empty:hidden">
        {skippable && (
          <IconButton
            variant="ghost"
            className="mr-auto"
            aria-expanded={panel === "skip"}
            label={`Not today: ${journey.name}`}
            onClick={() => toggle("skip")}
          >
            <Moon />
          </IconButton>
        )}
        {stillOpen(journey) && metric.kinds.length > 0 && (
          <IconButton
            aria-expanded={panel === "log"}
            label={`Log progress on ${journey.name}`}
            onClick={() => toggle("log")}
          >
            <Pencil />
          </IconButton>
        )}
        {stillOpen(journey) && metric.method === "time" && (
          <IconButton
            variant="primary"
            label={`Focus on ${journey.name}`}
            onClick={() => navigate(`/focus?journey=${journey.id}`)}
          >
            <Timer />
          </IconButton>
        )}
        {stillOpen(journey) && metric.method === "tasks" && journey.next_task && (
          <TickNext journeyId={journey.id} task={journey.next_task} />
        )}
        {canQuickAdd(journey) && <QuickAdd journey={journey} onLogged={onLogged} />}
      </div>
      {panel === "log" && <LogForm journey={journey} metric={metric} onLogged={onLogged} />}
      {panel === "skip" && <Skip journey={journey} date={date} moved={moved} />}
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
      <IconButton
        variant="primary"
        label={`Done: ${task.title}`}
        disabled={tick.isPending}
        onClick={() => tick.mutate(task.id)}
      >
        <Check />
      </IconButton>
      <ErrorNote error={tick.error} />
    </>
  );
}

/** A planned rest day, or the session moved to another day. */
function Skip({ journey, date, moved }: { journey: Journey; date: string; moved: boolean }) {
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
    <div className="rise flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-2">
        <Button variant="secondary" disabled={busy} onClick={() => rest.mutate()}>
          Rest today
        </Button>
        {moved && <span className="text-muted">Moved here once already.</span>}
        {!moved && journey.status === "active" && journey.schedule?.mode === "weekdays" && (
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
