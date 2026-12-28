import { Link } from "react-router";
import { formatAmount, formatDay, formatMinutes } from "../journeys/format";
import { Loading } from "./Loading";
import { useDay } from "./queries";

const STATUS: Record<string, string> = {
  met_full: "Done",
  met_min: "Minimum met",
  pending: "Not yet",
  missed: "Missed",
  frozen: "Missed, freeze used",
  rest: "Rest day",
  excused: "Vacation or sick",
  paused: "Paused",
  not_scheduled: "Not planned",
};

/** What happened on the day picked in a heatmap. */
export function DayDetail({ date, journeyId }: { date: string; journeyId: string | undefined }) {
  const day = useDay(date);
  const journeys = (day.data?.journeys ?? []).filter((j) => !journeyId || j.id === journeyId);
  const minutes = Number(day.data?.minutes ?? 0);

  return (
    <section aria-label={formatDay(date)} className="rounded-card border border-border p-3">
      <h3 className="font-semibold">{formatDay(date)}</h3>
      <Loading query={day} />
      {day.data && (
        <>
          {(day.data.day_off || (!journeyId && minutes > 0)) && (
            <p className="text-muted">
              {[
                day.data.day_off && `Day off: ${day.data.day_off}`,
                !journeyId && minutes > 0 && `Time spent: ${formatMinutes(minutes)}`,
              ]
                .filter(Boolean)
                .join(" · ")}
            </p>
          )}
          {journeys.length === 0 && <p className="text-muted">Nothing recorded.</p>}
          <ul className="mt-1 flex flex-col gap-2">
            {journeys.map((journey) => (
              <li key={journey.id}>
                <p className="flex justify-between gap-3">
                  <Link
                    to={`/journeys/${journey.id}`}
                    className="truncate rounded-control focus-visible:outline-2 focus-visible:outline-primary"
                  >
                    {journey.name}
                  </Link>
                  <span className="shrink-0 text-muted">{STATUS[journey.status]}</span>
                </p>
                <ul className="text-muted text-xs">
                  {journey.tasks.map((title, index) => (
                    // biome-ignore lint/suspicious/noArrayIndexKey: titles may repeat and never reorder
                    <li key={`${index} ${title}`} className="select-text">
                      Done: {title}
                    </li>
                  ))}
                  {journey.entries.map((entry) => (
                    <li key={entry.id} className="select-text">
                      {entry.kind === "add" ? "+" : "Total "}
                      {formatAmount(entry.amount, entry)}
                      {entry.note && ` · ${entry.note}`}
                    </li>
                  ))}
                </ul>
              </li>
            ))}
          </ul>
        </>
      )}
    </section>
  );
}
