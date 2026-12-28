import type { ReminderSettings as Settings } from "@momentum/shared-types";
import { Button, Input } from "@momentum/ui";
import { type FormEvent, type ReactNode, useState } from "react";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { Loading } from "../daily/Loading";
import { remindersKey, useReminderChange, useReminders } from "./queries";

const TIMES = [
  { key: "morning", label: "Morning plan" },
  { key: "streak", label: "Protect my streak" },
  { key: "evening", label: "Evening summary" },
  { key: "quiet_from", label: "Quiet from" },
  { key: "quiet_to", label: "Quiet until" },
] as const;

const SWITCHES = [
  { key: "deadlines", label: "Upcoming deadlines" },
  { key: "encouragement", label: "Encouragement near the end" },
  { key: "weekly_review", label: "Weekly review" },
  { key: "monthly_review", label: "Monthly review" },
] as const;

export function ReminderSettings() {
  const reminders = useReminders();
  return (
    <section aria-labelledby="reminders" className="mt-10">
      <h2 id="reminders" className="mb-1 font-semibold">
        Reminders
      </h2>
      <p className="mb-4 text-muted text-xs">
        System notifications arrive while Momentum is open, minimised or not. After quitting, they
        wait in the Inbox.
      </p>
      <Loading query={reminders} />
      {reminders.data && <Form saved={reminders.data.settings} />}
    </section>
  );
}

function Labelled({ id, label, children }: { id: string; label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-muted text-xs">
        {label}
      </label>
      {children}
    </div>
  );
}

function Form({ saved }: { saved: Settings }) {
  const [settings, setSettings] = useState(saved);
  const save = useReminderChange(remindersKey, (body: Settings) =>
    dataFrom(api.PUT("/api/v1/reminders", { body })),
  );
  const change = (patch: Partial<Settings>) => {
    save.reset();
    setSettings((current) => ({ ...current, ...patch }));
  };
  const submit = (event: FormEvent) => {
    event.preventDefault();
    save.mutate(settings);
  };

  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <label className="flex items-center gap-2 font-semibold">
        <input
          type="checkbox"
          checked={settings.enabled}
          onChange={(event) => change({ enabled: event.target.checked })}
        />
        Send reminders
      </label>
      <fieldset disabled={!settings.enabled} className="flex flex-col gap-4 disabled:opacity-60">
        <div className="grid grid-cols-3 gap-3">
          {TIMES.map(({ key, label }) => (
            <Labelled key={key} id={`reminder-${key}`} label={label}>
              <Input
                id={`reminder-${key}`}
                type="time"
                value={settings[key] ?? ""}
                onChange={(event) => change({ [key]: event.target.value || null })}
              />
            </Labelled>
          ))}
          <Labelled id="reminder-limit" label="Most a day">
            <Input
              id="reminder-limit"
              type="number"
              min={1}
              max={20}
              value={settings.daily_limit}
              onChange={(event) => change({ daily_limit: Number(event.target.value) })}
            />
          </Labelled>
          <Labelled id="reminder-idle" label="Mention a journey left for (days)">
            <Input
              id="reminder-idle"
              type="number"
              min={0}
              max={60}
              value={settings.inactivity_days}
              onChange={(event) => change({ inactivity_days: Number(event.target.value) })}
            />
          </Labelled>
        </div>
        <p className="text-muted text-xs">An empty time turns that reminder off. 0 days is off.</p>
        <div className="flex flex-wrap gap-x-4 gap-y-2">
          {SWITCHES.map(({ key, label }) => (
            <label key={key} className="flex items-center gap-1.5">
              <input
                type="checkbox"
                checked={settings[key]}
                onChange={(event) => change({ [key]: event.target.checked })}
              />
              {label}
            </label>
          ))}
        </div>
      </fieldset>
      <ErrorNote error={save.error} />
      <div className="flex items-center gap-3">
        <Button type="submit" disabled={save.isPending}>
          Save reminders
        </Button>
        <span aria-live="polite" className="text-muted">
          {save.isSuccess && "Saved"}
        </span>
      </div>
    </form>
  );
}
