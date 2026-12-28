import type { Journey } from "@momentum/shared-types";
import { Button } from "@momentum/ui";
import { useNavigate } from "react-router";
import { useFocusList } from "../focus/queries";
import { EntryText } from "../journal/EntryCard";
import { useJournal } from "../journal/queries";
import { formatDay, formatMinutes } from "./format";

/** The last thing written about a journey, and the time put into it. */
export function LeftOff({ journey }: { journey: Journey }) {
  const navigate = useNavigate();
  const journal = useJournal(journey.id, 1);
  const focus = useFocusList(journey.id);
  const last = journal.data?.items[0];
  const total = Math.floor((focus.data?.total_s ?? 0) / 60);

  return (
    <section
      aria-label={journey.neglected ? "Where you left off" : "Journal"}
      className={
        journey.neglected && last ? "rounded-card border border-primary bg-surface p-4" : undefined
      }
    >
      <h2 className="mb-2 font-semibold">
        {journey.neglected && last ? "Where you left off" : "Journal"}
      </h2>
      <div className="flex flex-col items-start gap-2">
        {last ? (
          <>
            <p className="text-muted text-xs">{formatDay(last.local_date)}</p>
            <EntryText entry={last} />
          </>
        ) : (
          <p className="text-muted">Nothing written about this journey yet.</p>
        )}
        {total > 0 && <p className="text-muted">{formatMinutes(total)} of focus so far.</p>}
        <div className="flex flex-wrap gap-2">
          <Button onClick={() => navigate(`/focus?journey=${journey.id}`)}>Focus on this</Button>
          <Button
            variant="secondary"
            onClick={() => navigate(`/journal?journey=${journey.id}&new=1`)}
          >
            Write an entry
          </Button>
          {last && (
            <Button variant="ghost" onClick={() => navigate(`/journal?journey=${journey.id}`)}>
              All entries
            </Button>
          )}
        </div>
      </div>
    </section>
  );
}
