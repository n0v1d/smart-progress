import type { Journey, User } from "@momentum/shared-types";
import { Button } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { ArrowRight, ChevronLeft, Pencil, Shield, Sun, Target, Timer } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { ConfirmButton, ErrorNote } from "../../components";
import { api, dataFrom, ensureOk } from "../../lib/api";
import { idempotent, useOperationKey } from "../../lib/operation";
import { Heatmap } from "../daily/Heatmap";
import { JourneyReminder } from "../inbox/JourneyReminder";
import { Milestones } from "../projects/Milestones";
import { Tasks } from "../projects/Tasks";
import { Forecast } from "../reports/Forecast";
import { Chip, IconButton, Streak } from "../ui/bits";
import { ExportButton } from "../ui/ExportButton";
import { Ring } from "../ui/Ring";
import { Tabs } from "../ui/Tabs";
import { CoverImage } from "./CoverImage";
import { accentStyle, actionLabel, ICONS, STATUS_LABELS } from "./catalog";
import { formatAmount, formatDay, formatDone, formatProgress, plural } from "./format";
import { History } from "./History";
import { JourneyForm } from "./JourneyForm";
import { LeftOff } from "./LeftOff";
import { LogForm } from "./LogForm";
import { OtherMeasures } from "./OtherMeasures";
import { canQuickAdd, QuickAdd, stillOpen } from "./QuickAdd";
import { useJourney, useRefresh, useReload } from "./queries";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

function BackLink() {
  return (
    <Link
      to="/journeys"
      className="mb-4 inline-flex cursor-default items-center gap-1 rounded-control text-muted hover:text-text focus-visible:outline-2 focus-visible:outline-primary"
    >
      <ChevronLeft className="size-4" />
      Journeys
    </Link>
  );
}

/** Loading and errors, shared by the detail and edit pages. */
function WithJourney({ children }: { children: (journey: Journey) => ReactNode }) {
  const { id = "" } = useParams();
  const journey = useJourney(id);
  return (
    <>
      <BackLink />
      {journey.isPending && <p className="text-muted">Loading…</p>}
      {journey.isError && (
        <div className="flex flex-col items-start gap-3">
          <ErrorNote error={journey.error} />
          <Button variant="secondary" onClick={() => journey.refetch()}>
            Try again
          </Button>
        </div>
      )}
      {journey.data && children(journey.data)}
    </>
  );
}

export function NewJourneyPage({ user }: { user: User }) {
  const navigate = useNavigate();
  return (
    <>
      <BackLink />
      <h1 className="mb-6 font-semibold text-xl">New journey</h1>
      <JourneyForm
        user={user}
        submitLabel="Create journey"
        onSaved={(journey) => navigate(`/journeys/${journey.id}`)}
        secondary={
          <Button variant="secondary" onClick={() => navigate("/journeys")}>
            Cancel
          </Button>
        }
      />
    </>
  );
}

export function EditJourneyPage({ user }: { user: User }) {
  const navigate = useNavigate();
  return (
    <WithJourney>
      {(journey) => (
        <>
          <h1 className="mb-6 font-semibold text-xl">Edit journey</h1>
          <JourneyForm
            key={journey.id}
            user={user}
            journey={journey}
            submitLabel="Save"
            onSaved={() => navigate(`/journeys/${journey.id}`)}
            secondary={
              <Button variant="secondary" onClick={() => navigate(`/journeys/${journey.id}`)}>
                Cancel
              </Button>
            }
          />
        </>
      )}
    </WithJourney>
  );
}

export function JourneyPage({ user }: { user: User }) {
  return (
    <WithJourney>
      {(journey) => <Detail key={journey.id} journey={journey} weekStart={user.week_start} />}
    </WithJourney>
  );
}

function Detail({ journey, weekStart }: { journey: Journey; weekStart: number }) {
  const navigate = useNavigate();
  const refresh = useRefresh();
  const reload = useReload();
  const moveKey = useOperationKey();
  const deleteKey = useOperationKey();
  const Icon = ICONS[journey.icon] ?? Target;
  const { metric, today } = journey;

  const move = useMutation({
    mutationFn: (to: string) => {
      const body = { to, base_revision: journey.revision };
      return dataFrom(
        api.POST("/api/v1/journeys/{id}/transitions", {
          params: { path: { id: journey.id }, header: idempotent(moveKey.keyFor(body)) },
          body,
        }),
      );
    },
    onSuccess: (saved) => {
      moveKey.done();
      refresh(saved);
    },
    onError: () => reload(journey.id),
    networkMode: "always",
  });

  const remove = useMutation({
    mutationFn: () =>
      ensureOk(
        api.DELETE("/api/v1/journeys/{id}", {
          params: { path: { id: journey.id }, header: idempotent(deleteKey.keyFor(journey.id)) },
        }),
      ),
    onSuccess: () => {
      refresh();
      navigate("/journeys");
    },
    networkMode: "always",
  });

  const open = journey.status === "active" || journey.status === "paused";
  const next = nextStep(journey);
  const percent = typeof metric.percent === "number" ? metric.percent : null;
  const countsLeft =
    Number(metric.remaining) > 0 &&
    metric.method !== "percentage" &&
    metric.method !== "milestones";
  const milestones = (
    <Section title="Milestones">
      <Milestones journey={journey} />
    </Section>
  );

  const tasks = (
    <>
      {metric.method === "milestones" && milestones}
      <Section title="Tasks">
        <Tasks journey={journey} />
      </Section>
      {metric.method !== "milestones" && milestones}
    </>
  );

  const plan = (
    <>
      {journey.schedule && (
        <Section title="Daily plan">
          <p>{describePlan(journey)}</p>
          {journey.streak && <p className="mt-1 text-muted">{describeStreak(journey)}</p>}
        </Section>
      )}
      <Forecast journeyId={journey.id} />
      <LeftOff journey={journey} />
      {journey.status === "active" && <JourneyReminder journeyId={journey.id} />}
      {(open || journey.other_metrics.length > 0) && (
        <Section title="Also tracking">
          <OtherMeasures journey={journey} />
        </Section>
      )}
    </>
  );

  const history =
    metric.kinds.length > 0 || journey.other_metrics.length > 0 ? (
      <History journey={journey} />
    ) : null;

  const about = (
    <>
      {(journey.description || journey.motivation) && (
        <Section title="About">
          {journey.description && (
            <p className="select-text whitespace-pre-wrap">{journey.description}</p>
          )}
          {journey.motivation && (
            <p className="mt-2 select-text whitespace-pre-wrap text-muted">
              Why: {journey.motivation}
            </p>
          )}
        </Section>
      )}
      {journey.links.length > 0 && <Links links={journey.links} />}
      <Section title="Export">
        <div className="flex flex-wrap items-start gap-2">
          <ExportButton label="History as CSV" journey={journey.id} format="csv" />
          <ExportButton label="Journey as JSON" journey={journey.id} format="json" />
        </div>
      </Section>
      <div className="flex flex-wrap items-center gap-2">
        {journey.next_statuses.map((to) =>
          open && to !== "active" && journey.streak && journey.streak.current > 0 ? (
            <ConfirmButton
              key={to}
              label={actionLabel(journey.status, to)}
              title={`${actionLabel(journey.status, to)}?`}
              detail={streakWarning(journey)}
              confirmLabel={actionLabel(journey.status, to)}
              busy={move.isPending}
              error={move.error}
              onConfirm={() => move.mutate(to)}
            />
          ) : (
            <Button
              key={to}
              variant="secondary"
              disabled={move.isPending}
              onClick={() => move.mutate(to)}
            >
              {actionLabel(journey.status, to)}
            </Button>
          ),
        )}
        <ConfirmButton
          variant="ghost"
          label="Delete"
          title={`Delete ${journey.name}?`}
          detail="The journey and its history disappear from the app. To keep them, archive it instead."
          confirmLabel="Delete"
          busy={remove.isPending}
          error={remove.error}
          onConfirm={() => remove.mutate()}
        />
      </div>
      <ErrorNote error={move.error} />
    </>
  );

  return (
    <div className="flex flex-col gap-6" style={accentStyle(journey.accent)}>
      <header className="tile rise flex flex-col gap-5 overflow-hidden p-5">
        {journey.cover_file_id && (
          <CoverImage
            fileId={journey.cover_file_id}
            className="-mx-5 -mt-5 h-36 w-[calc(100%+2.5rem)] max-w-none object-cover"
          />
        )}
        <div className="flex items-center gap-5">
          {percent === null ? (
            <span className="grid size-24 shrink-0 place-items-center rounded-full bg-sunken">
              <Icon className="size-9 text-(--accent)" />
            </span>
          ) : (
            <Ring label="Progress" percent={percent} size={96} stroke={9}>
              <span className="flex flex-col items-center">
                <Icon className="size-5 text-(--accent)" />
                <span className="font-semibold text-lg tabular-nums">{percent}%</span>
              </span>
            </Ring>
          )}
          <div className="flex min-w-0 flex-1 flex-col gap-1">
            <h1 className="select-text font-semibold text-2xl">{journey.name}</h1>
            <p className="font-medium tabular-nums">{formatProgress(metric)}</p>
            <div className="flex flex-wrap items-center gap-1.5">
              {journey.status !== "active" && <Tag>{STATUS_LABELS[journey.status]}</Tag>}
              {journey.category && <Tag>{journey.category}</Tag>}
              {countsLeft && <Tag>{`${formatAmount(metric.remaining ?? "0", metric)} left`}</Tag>}
              {journey.deadline && <Tag>{`Due ${formatDay(journey.deadline)}`}</Tag>}
              {journey.streak && journey.streak.current > 0 && <Streak {...journey.streak} />}
              {journey.streak && journey.streak.freezes > 0 && (
                <Chip
                  icon={Shield}
                  value={journey.streak.freezes}
                  label={`${plural(journey.streak.freezes, "streak freeze")} held`}
                  className="text-primary"
                />
              )}
              {journey.nearly_done && <Tag>Nearly there</Tag>}
            </div>
          </div>
          <div className="flex items-center gap-2 self-start">
            {canQuickAdd(journey) && <QuickAdd journey={journey} />}
            {journey.status === "active" && metric.method === "time" && (
              <IconButton
                variant="primary"
                label={`Focus on ${journey.name}`}
                onClick={() => navigate(`/focus?journey=${journey.id}`)}
              >
                <Timer />
              </IconButton>
            )}
            <IconButton
              variant="ghost"
              label="Edit"
              onClick={() => navigate(`/journeys/${journey.id}/edit`)}
            >
              <Pencil />
            </IconButton>
          </div>
        </div>

        {stillOpen(journey) && metric.method !== "milestones" && (
          <p className="flex items-center gap-2 tabular-nums">
            <Sun className="size-4 text-primary" />
            {today.scheduled && today.full_target && today.min_target
              ? `Today: ${formatDone(today.credit, today.full_target, metric)} (minimum ${shortAmount(today.min_target, metric)})`
              : `Nothing planned today. Done today: ${formatAmount(today.credit, metric)}`}
          </p>
        )}
        {journey.schedule_from && (
          <p className="text-muted text-xs">
            The new daily plan starts {formatDay(journey.schedule_from)}.
          </p>
        )}
        {next && (
          <p className="flex items-center gap-2">
            <ArrowRight aria-label="Next:" className="size-4 shrink-0 text-(--accent)" />
            <span className="select-text">{next}</span>
          </p>
        )}
        {(open || today.status === "pending") && metric.kinds.length > 0 && (
          <LogForm journey={journey} metric={metric} />
        )}
      </header>

      <Section title="Activity">
        <Heatmap journeyId={journey.id} weekStart={weekStart} />
      </Section>

      <Tabs
        label={`${journey.name} sections`}
        tabs={[
          ...(history ? [{ name: "History", content: history }] : []),
          { name: "Tasks", content: tasks },
          { name: "Plan", content: plan },
          { name: "Manage", content: about },
        ]}
      />
    </div>
  );
}

/** What leaving a journey behind costs. */
function streakWarning({ streak, today }: Journey) {
  if (!streak) return "";
  const unit = streak.unit === "weeks" ? "week" : "day";
  return [
    today.status === "pending" ? "Today still counts." : "",
    `Away for a whole day, your ${streak.current}-${unit} streak starts again from zero.`,
    "To keep it, take days off on the Today screen instead.",
  ]
    .filter(Boolean)
    .join(" ");
}

function Tag({ children }: { children: ReactNode }) {
  return <span className="rounded-full bg-sunken px-2 py-0.5 text-xs">{children}</span>;
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section>
      <h2 className="mb-2 font-semibold text-[15px]">{title}</h2>
      {children}
    </section>
  );
}

/** What was written down, or else what the task list suggests. */
function nextStep(journey: Journey) {
  return journey.next_action || journey.next_task?.title;
}

/** A second amount in the same sentence does not need its unit again. */
function shortAmount(value: string, metric: Journey["metric"]) {
  return metric.method === "time" || metric.method === "percentage"
    ? formatAmount(value, metric)
    : value;
}

function describePlan({ schedule, metric }: Journey) {
  if (!schedule) return "";
  const days =
    schedule.mode === "times_per_week"
      ? `${schedule.times_per_week} times a week`
      : (schedule.weekdays ?? 0) === 127
        ? "Every day"
        : DAYS.filter((_, index) => (schedule.weekdays ?? 0) & (1 << index)).join(", ");
  const weekly = schedule.weekly_target
    ? `, ${formatAmount(schedule.weekly_target, metric)} a week`
    : "";
  return `${days}: ${formatAmount(schedule.full_target, metric)}, at least ${shortAmount(schedule.min_target, metric)}${weekly}.`;
}

function describeStreak({ streak, week, consistency }: Journey) {
  if (!streak) return "";
  const word = streak.unit === "weeks" ? "week" : "day";
  return [
    `Streak: ${plural(streak.current, word)}`,
    `best ${streak.best}`,
    week && `${week.done} of ${week.needed} this week`,
    typeof consistency === "number" && `${consistency}% consistent over 30 days`,
  ]
    .filter(Boolean)
    .join(" · ");
}

function Links({ links }: { links: Journey["links"] }) {
  const [error, setError] = useState<unknown>(null);
  return (
    <Section title="Links">
      <ul className="flex flex-col items-start gap-1">
        {links.map((link) => (
          <li key={`${link.title} ${link.url}`}>
            <button
              type="button"
              title={link.url}
              className="cursor-default rounded-control text-primary hover:underline focus-visible:outline-2 focus-visible:outline-primary"
              onClick={() => openUrl(link.url).catch(setError)}
            >
              {link.title}
            </button>
          </li>
        ))}
      </ul>
      <ErrorNote error={error} />
    </Section>
  );
}
