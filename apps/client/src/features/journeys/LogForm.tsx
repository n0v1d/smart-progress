import type { Journey, Metric } from "@momentum/shared-types";
import { Button, Input, Select } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { type FormEvent, useState } from "react";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { errorFrom } from "../../lib/native";
import { idempotent, useOperationKey } from "../../lib/operation";
import { formatAmount } from "./format";
import { useRefresh, useReload } from "./queries";

function kindLabel(kind: string, method: string) {
  if (kind === "add") return "Add";
  if (kind === "correct") return "Fix a wrong total";
  if (method === "pages") return "I am on page";
  return "Total is now";
}

/** Logs progress on one measure, with an undo for the entry just made. */
export function LogForm({ journey, metric }: { journey: Journey; metric: Metric }) {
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
      undo.reset();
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
      <div className="flex flex-wrap items-center gap-2">
        <Select
          aria-label="What to record"
          className="w-48"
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
          className="min-w-40 flex-1"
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
            ? `Logged ${formatAmount(logged.amount, metric)}.`
            : `Total is now ${formatAmount(logged.amount, metric)}.`}
          <Button variant="ghost" disabled={undo.isPending} onClick={() => undo.mutate(logged.id)}>
            Undo
          </Button>
        </p>
      )}
    </form>
  );
}
