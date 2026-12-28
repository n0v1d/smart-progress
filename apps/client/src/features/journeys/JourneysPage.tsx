import type { Journey } from "@momentum/shared-types";
import { Button, cn } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { Plus, Target } from "lucide-react";
import { useState } from "react";
import { Link, useNavigate } from "react-router";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { idempotent, useOperationKey } from "../../lib/operation";
import { accentStyle, ICONS, STATUS_LABELS } from "./catalog";
import { formatAmount, formatProgress } from "./format";
import { MomentumLine } from "./MomentumLine";
import { useJourneys, useRefresh } from "./queries";

const GROUPS = [
  { label: "Active", statuses: ["active", "paused"] },
  { label: "Planned and ideas", statuses: ["planned", "idea"] },
  { label: "Completed", statuses: ["completed"] },
  { label: "Archived", statuses: ["archived", "discontinued"] },
];

export function JourneysPage() {
  const navigate = useNavigate();
  const journeys = useJourneys();
  const [group, setGroup] = useState(0);
  const all = journeys.data ?? [];
  const shown = all.filter((journey) => GROUPS[group]?.statuses.includes(journey.status));
  const create = () => navigate("/journeys/new");

  return (
    <>
      <div className="mb-6 flex items-center justify-between gap-4">
        <h1 className="font-semibold text-xl">Journeys</h1>
        {all.length > 0 && (
          <Button onClick={create}>
            <Plus />
            New journey
          </Button>
        )}
      </div>

      {journeys.isPending && (
        <div aria-hidden className="flex flex-col gap-3">
          <div className="h-16 animate-pulse rounded-card bg-sunken motion-reduce:animate-none" />
          <div className="h-16 animate-pulse rounded-card bg-sunken motion-reduce:animate-none" />
        </div>
      )}
      {journeys.isError && (
        <div className="flex flex-col items-start gap-3">
          <ErrorNote error={journeys.error} />
          <Button variant="secondary" onClick={() => journeys.refetch()}>
            Try again
          </Button>
        </div>
      )}
      {journeys.data && all.length === 0 && (
        <div className="flex flex-col items-start gap-3">
          <p className="text-muted">A journey is anything you want to finish or keep doing.</p>
          <Button onClick={create}>
            <Plus />
            Create your first journey
          </Button>
        </div>
      )}

      {all.length > 0 && (
        <>
          <div className="mb-4 flex flex-wrap gap-1">
            {GROUPS.map(({ label, statuses }, index) => {
              const count = all.filter((j) => statuses.includes(j.status)).length;
              return (
                <Button
                  key={label}
                  variant="ghost"
                  aria-pressed={group === index}
                  className={cn(group === index && "bg-sunken text-text")}
                  onClick={() => setGroup(index)}
                >
                  {label}
                  <span className="text-muted text-xs tabular-nums">{count}</span>
                </Button>
              );
            })}
          </div>
          {shown.length === 0 && <p className="text-muted">Nothing here yet.</p>}
          <ul className="flex flex-col divide-y divide-border">
            {shown.map((journey) => (
              <Row key={journey.id} journey={journey} />
            ))}
          </ul>
        </>
      )}
    </>
  );
}

function Row({ journey }: { journey: Journey }) {
  const Icon = ICONS[journey.icon] ?? Target;
  const { metric, today } = journey;
  const quick = journey.status === "active" && ["count", "habit"].includes(metric.method);

  return (
    <li className="flex items-center gap-4 py-3" style={accentStyle(journey.accent)}>
      <Link
        to={`/journeys/${journey.id}`}
        className="flex min-w-0 flex-1 cursor-default items-center gap-3 rounded-control focus-visible:outline-2 focus-visible:outline-primary"
      >
        <Icon className="size-4.5 shrink-0 text-(--accent)" />
        <span className="flex min-w-0 flex-1 flex-col gap-1">
          <span className="flex items-baseline justify-between gap-3">
            <span className="truncate font-semibold">{journey.name}</span>
            <span className="shrink-0 text-muted tabular-nums">
              {formatProgress(metric)}
              {typeof metric.percent === "number" &&
                metric.method !== "percentage" &&
                ` · ${metric.percent}%`}
            </span>
          </span>
          {typeof metric.percent === "number" && (
            <MomentumLine
              label={`${journey.name} progress`}
              percent={metric.percent}
              marks={[today.min_mark, today.full_mark]}
            />
          )}
          <span className="text-muted text-xs">
            {journey.status === "active"
              ? today.scheduled && today.full_target
                ? `Today: ${today.credit} of ${formatAmount(today.full_target, metric)}`
                : "Nothing planned today"
              : STATUS_LABELS[journey.status]}
          </span>
        </span>
      </Link>
      {quick && <QuickAdd journey={journey} />}
    </li>
  );
}

/** One tap for "I did one more". */
function QuickAdd({ journey }: { journey: Journey }) {
  const refresh = useRefresh();
  const operation = useOperationKey();
  const add = useMutation({
    mutationFn: () => {
      const entry = { metric_id: journey.metric.id, kind: "add", amount: "1" };
      const key = operation.keyFor(entry);
      return dataFrom(
        api.POST("/api/v1/progress-events", {
          params: { header: idempotent(key) },
          body: { id: key, ...entry },
        }),
      );
    },
    onSuccess: (logged) => {
      operation.done();
      refresh(logged.journey);
    },
    networkMode: "always",
  });

  return (
    <div className="flex shrink-0 flex-col items-end gap-1">
      <Button
        variant="secondary"
        aria-label={`Add 1 to ${journey.name}`}
        disabled={add.isPending}
        onClick={() => add.mutate()}
      >
        +1
      </Button>
      {add.isError && (
        <span role="alert" className="text-danger text-xs">
          Not saved. Try again.
        </span>
      )}
    </div>
  );
}
