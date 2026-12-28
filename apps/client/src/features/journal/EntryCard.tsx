import type { JournalEntry } from "@momentum/shared-types";
import { Pencil, Trash2 } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router";
import { ConfirmButton } from "../../components";
import { api, ensureOk } from "../../lib/api";
import { idempotent } from "../../lib/operation";
import { formatDay, formatMinutes } from "../journeys/format";
import { IconButton } from "../ui/bits";
import { Attachments } from "./Attachments";
import { EntryForm } from "./EntryForm";
import { Markdown } from "./Markdown";
import { useJournalChange } from "./queries";

/** The written parts of an entry, without its controls. */
export function EntryText({ entry }: { entry: JournalEntry }) {
  const parts = [
    ["Completed", entry.completed],
    ["Learned", entry.learned],
    ["Problems", entry.problems],
    ["Solutions", entry.solutions],
  ].filter(([, text]) => text);
  return (
    <div className="flex flex-col gap-1">
      {parts.map(([label, text]) => (
        <p key={label} className="select-text whitespace-pre-wrap">
          <span className="text-muted">{label}: </span>
          {text}
        </p>
      ))}
      {entry.body && <Markdown text={entry.body} />}
      {entry.next_action && (
        <p className="select-text">
          <span className="text-muted">Next: </span>
          {entry.next_action}
        </p>
      )}
    </div>
  );
}

export function EntryCard({ entry }: { entry: JournalEntry }) {
  const [editing, setEditing] = useState(false);
  const remove = useJournalChange((id: string, key) =>
    ensureOk(
      api.DELETE("/api/v1/journal/{id}", {
        params: { path: { id }, header: idempotent(key) },
      }),
    ),
  );
  const facts = [
    entry.confidence && `Confidence ${entry.confidence} of 5`,
    entry.minutes && formatMinutes(entry.minutes),
  ].filter(Boolean);

  if (editing) return <EntryForm entry={entry} onDone={() => setEditing(false)} />;
  return (
    <article className="tile rise flex flex-col gap-2 p-4">
      <div className="flex items-center gap-2">
        <p className="min-w-0 flex-1 truncate">
          <span className="font-semibold">{formatDay(entry.local_date)}</span>
          {entry.journey_id && (
            <>
              {" · "}
              <Link
                to={`/journeys/${entry.journey_id}`}
                className="rounded-control focus-visible:outline-2 focus-visible:outline-primary"
              >
                {entry.journey_name}
              </Link>
            </>
          )}
          {facts.length > 0 && <span className="text-muted"> · {facts.join(" · ")}</span>}
        </p>
        <IconButton
          variant="ghost"
          label={`Edit the entry of ${formatDay(entry.local_date)}`}
          onClick={() => setEditing(true)}
        >
          <Pencil />
        </IconButton>
      </div>
      <EntryText entry={entry} />
      <Attachments entry={entry} />
      <div>
        <ConfirmButton
          variant="ghost"
          label={
            <>
              <Trash2 aria-hidden />
              <span className="sr-only">Delete entry</span>
            </>
          }
          title="Delete this entry?"
          detail="It and its files leave the journal."
          confirmLabel="Delete"
          busy={remove.isPending}
          error={remove.error}
          onConfirm={() => remove.mutate(entry.id)}
        />
      </div>
    </article>
  );
}
