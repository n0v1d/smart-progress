import type { Journey, User } from "@momentum/shared-types";
import { Button } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { ChevronLeft, Target } from "lucide-react";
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
import { CoverImage } from "./CoverImage";
import { accentStyle, actionLabel, ICONS, STATUS_LABELS } from "./catalog";
import { formatAmount, formatDay, formatDone, formatProgress, plural } from "./format";
import { History } from "./History";
import { JourneyForm } from "./JourneyForm";
import { LeftOff } from "./LeftOff";
import { LogForm } from "./LogForm";
import { MomentumLine } from "./MomentumLine";
import { OtherMeasures } from "./OtherMeasures";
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
  const finished = metric.percent === 100 && journey.next_statuses.includes("completed");

  return (
    <div className="flex flex-col gap-8" style={accentStyle(journey.accent)}>
      <header className="flex flex-col gap-3">
        {journey.cover_file_id && (
          <CoverImage
            fileId={journey.cover_file_id}
            className="h-40 w-full rounded-card object-cover"
          />
        )}
        <div className="flex items-start gap-3">
          <Icon className="mt-1 size-4.5 shrink-0 text-(--accent)" />
          <div className="min-w-0 flex-1">
            <h1 className="select-text font-semibold text-xl">{journey.name}</h1>
            <p className="text-muted">
              {STATUS_LABELS[journey.status]}
              {journey.category && ` · ${journey.category}`}
              {journey.deadline && ` · Due ${formatDay(journey.deadline)}`}
              {journey.nearly_done && " · Nearly there"}
            </p>
          </div>
          <Button variant="secondary" onClick={() => navigate(`/journeys/${journey.id}/edit`)}>
            Edit
          </Button>
        </div>
      </header>

      <section aria-label="Progress" className="flex flex-col gap-3">
        <p className="font-semibold text-2xl tabular-nums">{formatProgress(metric)}</p>
        {typeof metric.percent === "number" && (
          <>
            <MomentumLine
              label="Progress"
              percent={metric.percent}
              marks={[today.min_mark, today.full_mark]}
            />
            <p className="text-muted tabular-nums">
              {metric.percent}% complete
              {metric.remaining &&
                metric.method !== "percentage" &&
                metric.method !== "milestones" &&
                ` · ${formatAmount(metric.remaining, metric)} left`}
            </p>
          </>
        )}
        {journey.status === "active" && metric.method !== "milestones" && (
          <p className="tabular-nums">
            {today.scheduled && today.full_target && today.min_target
              ? `Today: ${formatDone(today.credit, today.full_target, metric)} (minimum ${shortAmount(today.min_target, metric)})`
              : `Nothing planned today. Done today: ${formatAmount(today.credit, metric)}`}
          </p>
        )}
        {finished && (
          <div className="flex flex-wrap items-center gap-3 rounded-card border border-border bg-surface p-4">
            <p className="flex-1">You have reached the target. Mark it as completed?</p>
            <Button disabled={move.isPending} onClick={() => move.mutate("completed")}>
              Mark completed
            </Button>
          </div>
        )}
        {journey.status !== "archived" && metric.kinds.length > 0 && (
          <LogForm journey={journey} metric={metric} />
        )}
      </section>

      {nextStep(journey) && (
        <Section title="Next action">
          <p className="select-text">{nextStep(journey)}</p>
        </Section>
      )}

      <Forecast journeyId={journey.id} />
      <LeftOff journey={journey} />
      {journey.status === "active" && <JourneyReminder journeyId={journey.id} />}

      {metric.method === "milestones" && (
        <Section title="Milestones">
          <Milestones journey={journey} />
        </Section>
      )}

      <Section title="Tasks">
        <Tasks journey={journey} />
      </Section>

      {metric.method !== "milestones" && (
        <Section title="Milestones">
          <Milestones journey={journey} />
        </Section>
      )}

      {journey.schedule && (
        <Section title="Daily plan">
          <p>{describePlan(journey)}</p>
          {journey.streak && <p className="mt-1 text-muted">{describeStreak(journey)}</p>}
        </Section>
      )}

      <Section title="Activity">
        <Heatmap journeyId={journey.id} weekStart={weekStart} />
      </Section>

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

      {(open || journey.other_metrics.length > 0) && (
        <Section title="Also tracking">
          <OtherMeasures journey={journey} />
        </Section>
      )}

      {(metric.kinds.length > 0 || journey.other_metrics.length > 0) && (
        <Section title="History">
          <History journey={journey} />
        </Section>
      )}

      <section className="flex flex-col gap-3 border-border border-t pt-4">
        <div className="flex flex-wrap items-center gap-2">
          {journey.next_statuses.map((to) => (
            <Button
              key={to}
              variant="secondary"
              disabled={move.isPending}
              onClick={() => move.mutate(to)}
            >
              {actionLabel(journey.status, to)}
            </Button>
          ))}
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
      </section>
    </div>
  );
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
