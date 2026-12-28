import type { Journey } from "@momentum/shared-types";
import { Button, cn } from "@momentum/ui";
import { Check, Plus, Sparkles, Target, Trophy } from "lucide-react";
import { useState } from "react";
import { Link, useNavigate } from "react-router";
import { ErrorNote } from "../../components";
import { Chip, Empty, Streak } from "../ui/bits";
import { Ring } from "../ui/Ring";
import { accentStyle, ICONS, STATUS_LABELS } from "./catalog";
import { formatDone, formatProgress } from "./format";
import { canQuickAdd, QuickAdd } from "./QuickAdd";
import { useJourneys } from "./queries";

const GROUPS = [
  { label: "Active", statuses: ["active", "paused"] },
  { label: "Planned", statuses: ["planned"] },
  { label: "Completed", statuses: ["completed"] },
  { label: "Archived", statuses: ["archived", "discontinued"] },
];

export function JourneysPage() {
  const navigate = useNavigate();
  const journeys = useJourneys();
  const [group, setGroup] = useState(0);
  const all = journeys.data ?? [];
  const shown = all.filter((journey) => GROUPS[group]?.statuses.includes(journey.status));
  const filled = GROUPS.map(({ label, statuses }, index) => ({
    label,
    index,
    count: all.filter((j) => statuses.includes(j.status)).length,
  })).filter((g) => g.count > 0 || g.index === group);
  const create = () => navigate("/journeys/new");

  return (
    <>
      <div className="mb-6 flex items-center justify-between gap-4">
        <h1 className="font-semibold text-2xl">Journeys</h1>
        {filled.length > 1 && (
          <div className="mr-auto flex gap-1 rounded-full bg-sunken p-1">
            {filled.map(({ label, index, count }) => (
              <button
                key={label}
                type="button"
                aria-pressed={group === index}
                className={cn(
                  "cursor-default rounded-full px-3 py-1 font-medium transition-colors focus-visible:outline-2 focus-visible:outline-primary",
                  group === index ? "bg-surface shadow-sm" : "text-muted hover:text-text",
                )}
                onClick={() => setGroup(index)}
              >
                {label} <span className="text-muted text-xs tabular-nums">{count}</span>
              </button>
            ))}
          </div>
        )}
      </div>

      {journeys.isPending && (
        <div aria-hidden className="grid grid-cols-3 gap-3">
          {[1, 2, 3].map((n) => (
            <div
              key={n}
              className="h-44 animate-pulse rounded-card bg-sunken motion-reduce:animate-none"
            />
          ))}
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
        <Empty icon={Target} title="Anything you want to finish or keep doing">
          <Button onClick={create}>
            <Plus />
            Create your first journey
          </Button>
        </Empty>
      )}

      {all.length > 0 && (
        <ul className="grid grid-cols-2 gap-3 lg:grid-cols-3">
          {shown.map((journey) => (
            <Card key={journey.id} journey={journey} />
          ))}
          <li className="grid">
            <button
              type="button"
              onClick={create}
              className="flex min-h-44 cursor-default flex-col items-center justify-center gap-2 rounded-card border-2 border-border border-dashed text-muted transition hover:border-primary hover:text-primary focus-visible:outline-2 focus-visible:outline-primary active:scale-95"
            >
              <Plus className="size-7" />
              New journey
            </button>
          </li>
        </ul>
      )}
    </>
  );
}

function Card({ journey }: { journey: Journey }) {
  const Icon = ICONS[journey.icon] ?? Target;
  const { metric, today, streak } = journey;
  const percent = typeof metric.percent === "number" ? metric.percent : null;
  const met = today.status === "met_full";

  return (
    <li
      className="tile lift rise relative flex min-h-44 flex-col items-center gap-2 p-4 text-center"
      style={accentStyle(journey.accent)}
    >
      {percent === null ? (
        <span className="grid size-21 place-items-center rounded-full bg-sunken">
          <Icon className="size-7 text-(--accent)" />
        </span>
      ) : (
        <Ring label={`${journey.name} progress`} percent={percent} size={84} stroke={8}>
          <span className="flex flex-col items-center">
            <Icon className="size-5 text-(--accent)" />
            <span className="font-semibold text-xs tabular-nums">{percent}%</span>
          </span>
        </Ring>
      )}
      {/* The whole card opens the journey. */}
      <Link
        to={`/journeys/${journey.id}`}
        className="max-w-full cursor-default truncate font-semibold after:absolute after:inset-0 after:rounded-card focus-visible:after:outline-2 focus-visible:after:outline-primary"
      >
        {journey.name}
      </Link>
      <span className="text-muted text-xs tabular-nums">{formatProgress(metric)}</span>
      <span className="flex flex-wrap items-center justify-center gap-1.5">
        {journey.status !== "active" && (
          <span className="rounded-full bg-sunken px-2 py-0.5 text-xs">
            {STATUS_LABELS[journey.status]}
          </span>
        )}
        {journey.status === "active" && today.scheduled && today.full_target && (
          <Chip
            icon={Check}
            value={met ? "Done" : "Today"}
            label={`Today: ${formatDone(today.credit, today.full_target, metric)}`}
            className={cn(met && "bg-primary text-on-primary")}
          />
        )}
        {streak && streak.current > 0 && <Streak {...streak} />}
        {journey.nearly_done && (
          <Chip icon={Sparkles} value="Close" label="Nearly there" className="text-primary" />
        )}
        {journey.status === "completed" && <Trophy aria-hidden className="size-4 text-warning" />}
      </span>
      {canQuickAdd(journey) && (
        <span className="absolute top-3 right-3">
          <QuickAdd journey={journey} />
        </span>
      )}
    </li>
  );
}
