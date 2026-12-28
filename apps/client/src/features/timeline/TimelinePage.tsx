import type { TimelineItem } from "@momentum/shared-types";
import { Button, Input, Select } from "@momentum/ui";
import {
  BookOpen,
  CheckSquare,
  Flag,
  Layers,
  Search,
  Target,
  Timer,
  TrendingUp,
} from "lucide-react";
import { useEffect, useState } from "react";
import { Link } from "react-router";
import { Loading } from "../daily/Loading";
import { formatDay } from "../journeys/format";
import { useJourneys } from "../journeys/queries";
import { Empty, IconButton } from "../ui/bits";
import { describe, useTimeline } from "./queries";

const KINDS = [
  { id: "", label: "Everything", icon: Layers },
  { id: "journal", label: "Journal", icon: BookOpen },
  { id: "focus", label: "Focus", icon: Timer },
  { id: "progress", label: "Progress", icon: TrendingUp },
  { id: "task", label: "Tasks", icon: CheckSquare },
  { id: "milestone", label: "Milestones", icon: Flag },
  { id: "journey", label: "Journeys and ideas", icon: Target },
];

export function TimelinePage() {
  const [typed, setTyped] = useState("");
  const [q, setQ] = useState("");
  const [type, setType] = useState("");
  const [journeyId, setJourneyId] = useState("");
  const [limit, setLimit] = useState(50);
  const journeys = useJourneys();
  /* Wait for a pause in typing before searching. */
  useEffect(() => {
    const wait = setTimeout(() => setQ(typed.trim()), 250);
    return () => clearTimeout(wait);
  }, [typed]);
  const timeline = useTimeline({
    limit,
    ...(q && { q }),
    ...(type && { type }),
    ...(journeyId && { journey_id: journeyId }),
  });

  const days: { date: string; items: TimelineItem[] }[] = [];
  for (const item of timeline.data?.items ?? []) {
    const last = days.at(-1);
    if (last?.date === item.local_date) last.items.push(item);
    else days.push({ date: item.local_date, items: [item] });
  }

  return (
    <>
      <h1 className="sr-only">Timeline</h1>
      <div className="mb-3 flex gap-2">
        <Input
          type="search"
          aria-label="Search"
          placeholder="Search"
          className="min-w-60 flex-1 rounded-full"
          maxLength={200}
          value={typed}
          onChange={(event) => setTyped(event.target.value)}
        />
        <Select
          aria-label="Journey"
          className="w-44 rounded-full"
          value={journeyId}
          onChange={(event) => setJourneyId(event.target.value)}
        >
          <option value="">Every journey</option>
          {(journeys.data ?? []).map((journey) => (
            <option key={journey.id} value={journey.id}>
              {journey.name}
            </option>
          ))}
        </Select>
      </div>
      <div className="mb-5 flex gap-2">
        {KINDS.map(({ id, label, icon: Icon }) => (
          <IconButton
            key={label}
            variant={type === id ? "primary" : "secondary"}
            aria-pressed={type === id}
            label={label}
            onClick={() => setType(id)}
          >
            <Icon />
          </IconButton>
        ))}
      </div>
      <Loading query={timeline} />
      {timeline.data && (
        <div className="flex flex-col gap-5">
          {days.length === 0 && <Empty icon={Search} title="Nothing matches" />}
          {days.map((day) => (
            <section key={day.date} aria-label={formatDay(day.date)}>
              <h2 className="mb-2 font-semibold text-muted text-xs uppercase tracking-wide">
                {formatDay(day.date)}
              </h2>
              <ul className="tile rise divide-y divide-border px-4">
                {day.items.map((item) => {
                  const Icon = KINDS.find((kind) => kind.id === item.kind)?.icon ?? Target;
                  return (
                    <li key={`${item.kind} ${item.id}`} className="flex items-center gap-3 py-2.5">
                      <span
                        title={new Date(item.at).toLocaleTimeString(undefined, {
                          hour: "2-digit",
                          minute: "2-digit",
                        })}
                        className="grid size-8 shrink-0 place-items-center rounded-full bg-sunken text-primary"
                      >
                        <Icon aria-hidden className="size-4" />
                      </span>
                      <div className="min-w-0 flex-1">
                        <p className="line-clamp-2 select-text">{describe(item)}</p>
                        {item.detail && (
                          <p className="line-clamp-1 select-text text-muted text-xs">
                            {item.detail}
                          </p>
                        )}
                      </div>
                      <Where item={item} />
                    </li>
                  );
                })}
              </ul>
            </section>
          ))}
          {timeline.data.more && limit < 500 && (
            <Button variant="secondary" onClick={() => setLimit(limit + 50)}>
              Show more
            </Button>
          )}
        </div>
      )}
    </>
  );
}

function Where({ item }: { item: TimelineItem }) {
  const idea = item.kind === "journey" && item.entry_kind === "idea";
  const label = item.kind === "journal" ? "Journal" : (item.journey_name ?? "");
  const to = idea
    ? "/ideas"
    : item.kind === "journal"
      ? `/journal${item.journey_id ? `?journey=${item.journey_id}` : ""}`
      : item.journey_id
        ? `/journeys/${item.journey_id}`
        : "/focus";
  return (
    <Link
      to={to}
      className="max-w-40 shrink-0 truncate rounded-control text-muted text-xs hover:text-text focus-visible:outline-2 focus-visible:outline-primary"
    >
      {[label, item.kind === "journal" && item.journey_name].filter(Boolean).join(" · ") || "Focus"}
    </Link>
  );
}
