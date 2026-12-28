import type { EntryFields, JournalEntry } from "@momentum/shared-types";
import { Button, Input, Select } from "@momentum/ui";
import { type FormEvent, useId, useState } from "react";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { idempotent } from "../../lib/operation";
import { useJourneys } from "../journeys/queries";
import { useJournalChange } from "./queries";

const PROMPTS = [
  { key: "completed", label: "What I completed" },
  { key: "problems", label: "Problems I hit" },
  { key: "solutions", label: "How I solved them" },
] as const;

const CONFIDENCE = ["Lost", "Unsure", "Getting there", "Comfortable", "Confident"];

export function EntryForm({
  entry,
  journeyId,
  onDone,
}: {
  entry?: JournalEntry;
  journeyId?: string | undefined;
  onDone: () => void;
}) {
  const id = useId();
  const journeys = useJourneys();
  const [fields, setFields] = useState({
    journey_id: entry?.journey_id ?? journeyId ?? "",
    completed: entry?.completed ?? "",
    learned: entry?.learned ?? "",
    problems: entry?.problems ?? "",
    solutions: entry?.solutions ?? "",
    body: entry?.body ?? "",
    next_action: entry?.next_action ?? "",
    confidence: String(entry?.confidence ?? ""),
    minutes: String(entry?.minutes ?? ""),
  });
  const [revision] = useState(entry?.revision ?? 0);
  const set = (change: Partial<typeof fields>) => setFields({ ...fields, ...change });

  const save = useJournalChange((body: EntryFields, key) =>
    dataFrom(
      entry
        ? api.PUT("/api/v1/journal/{id}", {
            params: { path: { id: entry.id }, header: idempotent(key) },
            body: { base_revision: revision, entry: body },
          })
        : api.POST("/api/v1/journal", { params: { header: idempotent(key) }, body }),
    ),
  );

  const written = [
    ...PROMPTS.map((prompt) => fields[prompt.key]),
    fields.learned,
    fields.body,
    fields.next_action,
  ].some((text) => text.trim());

  function submit(event: FormEvent) {
    event.preventDefault();
    save.mutate(
      {
        ...fields,
        journey_id: fields.journey_id || null,
        confidence: fields.confidence ? Number(fields.confidence) : null,
        minutes: fields.minutes ? Math.round(Number(fields.minutes)) : null,
      },
      { onSuccess: onDone },
    );
  }

  return (
    <form
      aria-label={entry ? "Edit entry" : "New entry"}
      className="tile rise flex w-full flex-col gap-3 p-4"
      onSubmit={submit}
    >
      <Select
        aria-label="Journey"
        value={fields.journey_id}
        onChange={(event) => set({ journey_id: event.target.value })}
      >
        <option value="">No journey</option>
        {(journeys.data ?? []).map((journey) => (
          <option key={journey.id} value={journey.id}>
            {journey.name}
          </option>
        ))}
      </Select>
      <Area
        id={`${id}-learned`}
        label="What I learned"
        rows={3}
        maxLength={4000}
        value={fields.learned}
        onChange={(value) => set({ learned: value })}
      />
      <label htmlFor={`${id}-next`} className="flex flex-col gap-1 font-semibold">
        Next action
        <Input
          id={`${id}-next`}
          className="font-normal"
          maxLength={200}
          value={fields.next_action}
          onChange={(event) => set({ next_action: event.target.value })}
        />
      </label>
      <details open={entry !== undefined}>
        <summary className="cursor-default text-muted hover:text-text">More detail</summary>
        <div className="mt-3 flex flex-col gap-3">
          {PROMPTS.map(({ key, label }) => (
            <Area
              key={key}
              id={`${id}-${key}`}
              label={label}
              rows={2}
              maxLength={4000}
              value={fields[key]}
              onChange={(value) => set({ [key]: value })}
            />
          ))}
          <Area
            id={`${id}-body`}
            label="Notes"
            placeholder="Markdown: links, lists, ``` for code"
            rows={4}
            maxLength={20000}
            value={fields.body}
            onChange={(value) => set({ body: value })}
          />
          <div className="flex gap-3">
            <Select
              aria-label="Confidence"
              value={fields.confidence}
              onChange={(event) => set({ confidence: event.target.value })}
            >
              <option value="">How confident?</option>
              {CONFIDENCE.map((label, index) => (
                <option key={label} value={index + 1}>
                  {index + 1} · {label}
                </option>
              ))}
            </Select>
            <Input
              type="number"
              aria-label="Time spent in minutes"
              placeholder="Minutes spent"
              min={1}
              max={1440}
              value={fields.minutes}
              onChange={(event) => set({ minutes: event.target.value })}
            />
          </div>
        </div>
      </details>
      <ErrorNote error={save.error} />
      <div className="flex gap-2">
        <Button type="submit" disabled={save.isPending || !written}>
          Save entry
        </Button>
        <Button variant="secondary" onClick={onDone}>
          Cancel
        </Button>
      </div>
    </form>
  );
}

function Area({
  id,
  label,
  onChange,
  ...props
}: {
  id: string;
  label: string;
  rows: number;
  maxLength: number;
  placeholder?: string;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="font-semibold">
        {label}
      </label>
      <textarea
        id={id}
        className="rounded-control border border-border bg-surface px-3 py-2 text-sm text-text focus-visible:outline-2 focus-visible:outline-primary"
        onChange={(event) => onChange(event.target.value)}
        {...props}
      />
    </div>
  );
}
