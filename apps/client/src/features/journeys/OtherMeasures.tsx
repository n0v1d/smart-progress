import type { Journey, Method, Metric } from "@momentum/shared-types";
import { Button, Input, Select } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { type FormEvent, useState } from "react";
import { ConfirmButton, ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { idempotent, useOperationKey } from "../../lib/operation";
import { formatProgress } from "./format";
import { LogForm } from "./LogForm";
import { useRefresh } from "./queries";

/** Extra things tracked in a journey. They do not change its percentage. */
export function OtherMeasures({ journey }: { journey: Journey }) {
  const [adding, setAdding] = useState(false);
  return (
    <div className="flex flex-col items-start gap-4">
      {journey.other_metrics.map((metric) => (
        <Measure key={metric.id} journey={journey} metric={metric} />
      ))}
      {adding ? (
        <AddMeasure journey={journey} onDone={() => setAdding(false)} />
      ) : (
        <Button variant="secondary" onClick={() => setAdding(true)}>
          Track something else too
        </Button>
      )}
    </div>
  );
}

function Measure({ journey, metric }: { journey: Journey; metric: Metric }) {
  const refresh = useRefresh();
  const removeKey = useOperationKey();
  const remove = useMutation({
    mutationFn: () =>
      dataFrom(
        api.DELETE("/api/v1/metrics/{id}", {
          params: { path: { id: metric.id }, header: idempotent(removeKey.keyFor(metric.id)) },
        }),
      ),
    onSuccess: (saved) => {
      removeKey.done();
      refresh(saved);
    },
    networkMode: "always",
  });

  return (
    <div className="flex w-full flex-col gap-2">
      <div className="flex items-center justify-between gap-3">
        <p className="font-semibold tabular-nums">{formatProgress(metric)}</p>
        <ConfirmButton
          variant="ghost"
          label="Remove"
          title={`Stop tracking ${metric.unit_label}?`}
          detail="Its entries leave the history. The rest of the journey stays."
          confirmLabel="Remove"
          busy={remove.isPending}
          error={remove.error}
          onConfirm={() => remove.mutate()}
        />
      </div>
      <LogForm journey={journey} metric={metric} />
    </div>
  );
}

const CHOICES: { method: Method; label: string; unit: string }[] = [
  { method: "time", label: "Time spent", unit: "minutes" },
  { method: "count", label: "A count", unit: "" },
  { method: "custom", label: "My own unit", unit: "" },
];

function AddMeasure({ journey, onDone }: { journey: Journey; onDone: () => void }) {
  const [method, setMethod] = useState<Method>("time");
  const [unit, setUnit] = useState("");
  const refresh = useRefresh();
  const addKey = useOperationKey();
  const fixed = CHOICES.find((choice) => choice.method === method)?.unit;
  const add = useMutation({
    mutationFn: () => {
      const body = {
        method,
        unit_label: fixed || unit.trim(),
        start_value: "0",
        target_value: null,
      };
      return dataFrom(
        api.POST("/api/v1/journeys/{id}/metrics", {
          params: { path: { id: journey.id }, header: idempotent(addKey.keyFor(body)) },
          body,
        }),
      );
    },
    onSuccess: (saved) => {
      addKey.done();
      refresh(saved);
      onDone();
    },
    networkMode: "always",
  });

  return (
    <form
      className="flex w-full flex-col gap-2"
      onSubmit={(event: FormEvent) => {
        event.preventDefault();
        add.mutate();
      }}
    >
      <div className="flex flex-wrap gap-2">
        <Select
          aria-label="What to track"
          className="w-40"
          value={method}
          onChange={(event) => setMethod(event.target.value as Method)}
        >
          {CHOICES.map((choice) => (
            <option key={choice.method} value={choice.method}>
              {choice.label}
            </option>
          ))}
        </Select>
        {!fixed && (
          <Input
            aria-label="Unit"
            className="w-32"
            placeholder="Unit"
            maxLength={24}
            value={unit}
            onChange={(event) => setUnit(event.target.value)}
          />
        )}
        <Button type="submit" disabled={add.isPending || !(fixed || unit.trim())}>
          Start tracking
        </Button>
        <Button variant="secondary" onClick={onDone}>
          Cancel
        </Button>
      </div>
      <ErrorNote error={add.error} />
    </form>
  );
}
