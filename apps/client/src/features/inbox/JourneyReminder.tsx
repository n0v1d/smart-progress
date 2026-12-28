import type { JourneyReminder as Reminder } from "@momentum/shared-types";
import { Button, Input } from "@momentum/ui";
import { type FormEvent, useState } from "react";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { remindersKey, useReminderChange, useReminders } from "./queries";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/** A journey's own reminder, on its page. */
export function JourneyReminder({ journeyId }: { journeyId: string }) {
  const reminders = useReminders();
  if (!reminders.data?.journeys) return null;
  const saved = reminders.data.journeys.find((r) => r.journey_id === journeyId);
  return <Form key={saved ? "set" : "unset"} journeyId={journeyId} saved={saved} />;
}

function Form({ journeyId, saved }: { journeyId: string; saved: Reminder | undefined }) {
  const [at, setAt] = useState(saved?.at ?? "18:00");
  const [weekdays, setWeekdays] = useState(saved?.weekdays ?? 127);
  const path = { id: journeyId };
  const set = useReminderChange(remindersKey, (body: { at: string; weekdays: number }) =>
    dataFrom(api.PUT("/api/v1/journeys/{id}/reminder", { params: { path }, body })),
  );
  const remove = useReminderChange(remindersKey, (_: null) =>
    dataFrom(api.DELETE("/api/v1/journeys/{id}/reminder", { params: { path } })),
  );
  const submit = (event: FormEvent) => {
    event.preventDefault();
    set.mutate({ at, weekdays });
  };

  return (
    <section aria-label="Reminder">
      <h2 className="mb-1 font-semibold">Reminder</h2>
      <p className="mb-2 text-muted text-xs">
        {saved
          ? `Set for ${saved.at}. It is skipped once the day's minimum is met.`
          : "Be reminded at a time if the day's work is still open."}
      </p>
      <form onSubmit={submit} className="flex flex-wrap items-center gap-3">
        <Input
          type="time"
          aria-label="Reminder time"
          className="w-32"
          required
          value={at}
          onChange={(event) => setAt(event.target.value)}
        />
        {DAYS.map((day, index) => (
          <label key={day} className="flex items-center gap-1">
            <input
              type="checkbox"
              checked={(weekdays & (1 << index)) !== 0}
              onChange={() => setWeekdays((days) => days ^ (1 << index))}
            />
            {day}
          </label>
        ))}
        <Button type="submit" variant="secondary" disabled={weekdays === 0 || set.isPending}>
          {saved ? "Change" : "Set reminder"}
        </Button>
        {saved && (
          <Button variant="ghost" onClick={() => remove.mutate(null)}>
            Remove
          </Button>
        )}
      </form>
      <ErrorNote error={set.error ?? remove.error} />
    </section>
  );
}
