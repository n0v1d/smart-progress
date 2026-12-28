import type { Journey, Metric, ProgressEntry } from "@momentum/shared-types";
import { Button, Input, Select } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { type FormEvent, useState } from "react";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { errorFrom } from "../../lib/native";
import { idempotent, useOperationKey } from "../../lib/operation";
import { DurationSlider } from "../ui/DurationSlider";
import { PILL } from "../ui/toggles";
import { addDays, formatAmount, formatDay } from "./format";
import { useRefresh, useReload } from "./queries";

function kindLabel(kind: string, method: string) {
  if (kind === "add") return "Add";
  if (kind === "correct") return "Fix a wrong total";
  if (method === "pages") return "I am on page";
  return "Total is now";
}

/** Logs progress on one measure, with an undo for the entry just made. */
export function LogForm({
  journey,
  metric,
  onLogged,
}: {
  journey: Journey;
  metric: Metric;
  onLogged?: (journey: Journey, entry: ProgressEntry) => void;
}) {
  const today = journey.today.date;
  /* Today is left to the server: it uses the moment the entry arrives. */
  const [yesterday, setYesterday] = useState(false);
  const [kind, setKind] = useState(metric.kinds[0] ?? "add");
  const [amount, setAmount] = useState("");
  const [note, setNote] = useState("");
  const refresh = useRefresh();
  const reload = useReload();
  const logKey = useOperationKey();
  const undoKey = useOperationKey();

  const log = useMutation({
    mutationFn: () => {
      const entry = {
        metric_id: metric.id,
        kind,
        amount: amount.trim(),
        note: note.trim(),
        base_revision: kind === "add" ? null : metric.revision,
        on: kind === "add" && yesterday ? addDays(today, -1) : null,
      };
      const key = logKey.keyFor(entry);
      return dataFrom(
        api.POST("/api/v1/progress-events", {
          params: { header: idempotent(key) },
          body: { id: key, ...entry },
        }),
      );
    },
    onSuccess: (logged) => {
      logKey.done();
      setAmount("");
      setNote("");
      setYesterday(false);
      undo.reset();
      onLogged?.(logged.journey, logged.event);
      refresh(logged.journey);
    },
    onError: (error) => {
      // The total changed elsewhere: show the new one before they try again.
      if (errorFrom(error).code === "stale_revision") reload(journey.id);
    },
    networkMode: "always",
  });

  const undo = useMutation({
    mutationFn: (id: string) =>
      dataFrom(
        api.POST("/api/v1/progress-events/{id}/void", {
          params: { path: { id }, header: idempotent(undoKey.keyFor(id)) },
        }),
      ),
    onSuccess: (saved) => {
      undoKey.done();
      log.reset();
      refresh(saved);
    },
    networkMode: "always",
  });

  function submit(event: FormEvent) {
    event.preventDefault();
    if (amount.trim()) log.mutate();
  }

  const suffix = `${metric.id}`;
  const logged = log.data?.event;

  return (
    <form className="flex flex-col gap-2" onSubmit={submit}>
      {metric.method === "time" && kind === "add" && (
        <DurationSlider
          label="Drag to set the time"
          minutes={Number(amount)}
          onChange={(minutes) => setAmount(minutes ? String(minutes) : "")}
        />
      )}
      <div className="flex flex-wrap items-center gap-2">
        {kind === "add" && (
          <fieldset className="flex gap-1 rounded-full bg-sunken p-1">
            <legend className="sr-only">Which day</legend>
            {[
              [false, "Today"],
              [true, "Yesterday"],
            ].map(([value, label]) => (
              <label key={String(label)} className={PILL}>
                <input
                  type="radio"
                  name={`day-${suffix}`}
                  className="sr-only"
                  checked={yesterday === value}
                  onChange={() => setYesterday(value === true)}
                />
                {label}
              </label>
            ))}
          </fieldset>
        )}
        <Select
          aria-label="What to record"
          className="w-40"
          value={kind}
          onChange={(event) => setKind(event.target.value)}
        >
          {metric.kinds.map((value) => (
            <option key={value} value={value}>
              {kindLabel(value, metric.method)}
            </option>
          ))}
        </Select>
        <Input
          id={`amount-${suffix}`}
          aria-label={metric.method === "time" ? "Minutes" : `Amount in ${metric.unit_label}`}
          className="w-28"
          inputMode="decimal"
          placeholder={metric.method === "time" ? "minutes" : metric.unit_label}
          value={amount}
          onChange={(event) => setAmount(event.target.value)}
        />
        <Input
          aria-label="Note"
          className="min-w-32 flex-1"
          placeholder="Note (optional)"
          maxLength={500}
          value={note}
          onChange={(event) => setNote(event.target.value)}
        />
        <Button type="submit" disabled={log.isPending || !amount.trim()}>
          Log
        </Button>
      </div>
      <ErrorNote error={log.error ?? undo.error} />
      {logged && (
        <p role="status" className="flex items-center gap-2 text-muted">
          {logged.kind === "add"
            ? `Logged ${formatAmount(logged.amount, metric)}${logged.local_date === today ? "" : ` for ${formatDay(logged.local_date)}`}.`
            : `Total is now ${formatAmount(logged.amount, metric)}.`}
          <Button variant="ghost" disabled={undo.isPending} onClick={() => undo.mutate(logged.id)}>
            Undo
          </Button>
        </p>
      )}
    </form>
  );
}
