import type { TimelineItem } from "@momentum/shared-types";
import { Button, Input, Select } from "@momentum/ui";
import { useEffect, useState } from "react";
import { Link } from "react-router";
import { Loading } from "../daily/Loading";
import { formatDay } from "../journeys/format";
import { useJourneys } from "../journeys/queries";
import { describe, useTimeline } from "./queries";

const KINDS = [
  { id: "journal", label: "Journal" },
  { id: "focus", label: "Focus" },
  { id: "progress", label: "Progress" },
  { id: "task", label: "Tasks" },
  { id: "milestone", label: "Milestones" },
  { id: "journey", label: "Journeys and ideas" },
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
      <h1 className="mb-4 font-semibold text-xl">Timeline</h1>
      <div className="mb-4 flex flex-wrap gap-2">
        <Input
          type="search"
          aria-label="Search"
          placeholder="Search everything you have recorded"
          className="min-w-60 flex-1"
          maxLength={200}
          value={typed}
          onChange={(event) => setTyped(event.target.value)}
        />
        <Select
          aria-label="Kind"
          className="w-44"
          value={type}
          onChange={(event) => setType(event.target.value)}
        >
          <option value="">Everything</option>
          {KINDS.map((kind) => (
            <option key={kind.id} value={kind.id}>
              {kind.label}
            </option>
          ))}
        </Select>
        <Select
          aria-label="Journey"
          className="w-44"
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
      <Loading query={timeline} />
      {timeline.data && (
        <div className="flex flex-col gap-5">
          {days.length === 0 && <p className="text-muted">Nothing matches.</p>}
          {days.map((day) => (
            <section key={day.date} aria-label={formatDay(day.date)}>
              <h2 className="mb-1 font-semibold">{formatDay(day.date)}</h2>
              <ul className="flex flex-col divide-y divide-border">
                {day.items.map((item) => (
                  <li key={`${item.kind} ${item.id}`} className="flex gap-3 py-2">
                    <span className="w-16 shrink-0 text-muted text-xs tabular-nums">
                      {new Date(item.at).toLocaleTimeString(undefined, {
                        hour: "2-digit",
                        minute: "2-digit",
                      })}
                    </span>
                    <div className="min-w-0 flex-1">
                      <p className="line-clamp-3 select-text">{describe(item)}</p>
                      {item.detail && (
                        <p className="line-clamp-2 select-text text-muted text-xs">{item.detail}</p>
                      )}
                    </div>
                    <Where item={item} />
                  </li>
                ))}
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
