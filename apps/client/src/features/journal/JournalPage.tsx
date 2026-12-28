import { Button, Select } from "@momentum/ui";
import { Plus } from "lucide-react";
import { useState } from "react";
import { useSearchParams } from "react-router";
import { Loading } from "../daily/Loading";
import { useJourneys } from "../journeys/queries";
import { EntryCard } from "./EntryCard";
import { EntryForm } from "./EntryForm";
import { useJournal } from "./queries";

export function JournalPage() {
  const [params] = useSearchParams();
  const [journeyId, setJourneyId] = useState(params.get("journey") ?? "");
  const [writing, setWriting] = useState(params.has("new"));
  const [limit, setLimit] = useState(30);
  const journeys = useJourneys();
  const journal = useJournal(journeyId || undefined, limit);

  return (
    <>
      <div className="mb-4 flex items-center justify-between gap-4">
        <h1 className="font-semibold text-xl">Journal</h1>
        {!writing && (
          <Button onClick={() => setWriting(true)}>
            <Plus />
            New entry
          </Button>
        )}
      </div>
      <div className="flex flex-col gap-4">
        {writing && (
          <EntryForm journeyId={journeyId || undefined} onDone={() => setWriting(false)} />
        )}
        <Select
          aria-label="Show entries of"
          className="w-64"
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
        <Loading query={journal} />
        {journal.data && (
          <>
            {journal.data.items.length === 0 && (
              <p className="text-muted">
                Nothing written yet. A few lines after a session are enough to pick up from later.
              </p>
            )}
            <div className="flex flex-col divide-y divide-border">
              {journal.data.items.map((entry) => (
                <EntryCard key={entry.id} entry={entry} />
              ))}
            </div>
            {journal.data.more && limit < 500 && (
              <Button variant="secondary" onClick={() => setLimit(limit + 30)}>
                Show more
              </Button>
            )}
          </>
        )}
      </div>
    </>
  );
}
