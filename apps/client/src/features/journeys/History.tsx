import type { Journey, Metric, ProgressEntry } from "@momentum/shared-types";
import { Button, cn, Input } from "@momentum/ui";
import { useInfiniteQuery, useMutation } from "@tanstack/react-query";
import { useState } from "react";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { idempotent, useOperationKey } from "../../lib/operation";
import { formatAmount } from "./format";
import { historyKey, useRefresh } from "./queries";

export function History({ journey }: { journey: Journey }) {
  const history = useInfiniteQuery({
    queryKey: historyKey(journey.id),
    queryFn: ({ pageParam }) =>
      dataFrom(
        api.GET("/api/v1/journeys/{id}/history", {
          params: {
            path: { id: journey.id },
            query: pageParam ? { cursor: pageParam, limit: 20 } : { limit: 20 },
          },
        }),
      ),
    initialPageParam: "",
    getNextPageParam: (page) => page.next_cursor ?? undefined,
    networkMode: "always",
  });
  const entries = history.data?.pages.flatMap((page) => page.items) ?? [];
  const metrics = [journey.metric, ...journey.other_metrics];

  if (history.isError) return <ErrorNote error={history.error} />;
  if (history.isPending) return <p className="text-muted">Loading…</p>;
  if (entries.length === 0) return <p className="text-muted">Nothing logged yet.</p>;

  return (
    <div className="flex flex-col items-start gap-3">
      <ul className="flex w-full flex-col divide-y divide-border">
        {entries.map((entry) => {
          const metric = metrics.find((m) => m.id === entry.metric_id);
          return metric ? <Entry key={entry.id} entry={entry} metric={metric} /> : null;
        })}
      </ul>
      {history.hasNextPage && (
        <Button variant="secondary" onClick={() => history.fetchNextPage()}>
          Show older
        </Button>
      )}
    </div>
  );
}

function describe(entry: ProgressEntry, metric: Metric) {
  const amount = formatAmount(entry.amount, metric);
  if (entry.kind === "add") return `+ ${amount}`;
  return entry.kind === "set" ? `Set to ${amount}` : `Fixed to ${amount}`;
}

function Entry({ entry, metric }: { entry: ProgressEntry; metric: Metric }) {
  const [editing, setEditing] = useState(false);
  const [amount, setAmount] = useState(entry.amount);
  const refresh = useRefresh();
  const undoKey = useOperationKey();
  const editKey = useOperationKey();

  const undo = useMutation({
    mutationFn: () =>
      dataFrom(
        api.POST("/api/v1/progress-events/{id}/void", {
          params: { path: { id: entry.id }, header: idempotent(undoKey.keyFor(entry.id)) },
        }),
      ),
    onSuccess: (saved) => {
      undoKey.done();
      refresh(saved);
    },
    networkMode: "always",
  });

  // Editing keeps the old entry in the history and puts a new one in its place.
  const edit = useMutation({
    mutationFn: () => {
      const replacement = {
        metric_id: entry.metric_id,
        kind: entry.kind,
        amount: amount.trim(),
        note: entry.note,
        base_revision: entry.kind === "add" ? null : metric.revision,
        replaces_id: entry.id,
      };
      const key = editKey.keyFor(replacement);
      return dataFrom(
        api.POST("/api/v1/progress-events", {
          params: { header: idempotent(key) },
          body: { id: key, ...replacement },
        }),
      );
    },
    onSuccess: (logged) => {
      editKey.done();
      setEditing(false);
      refresh(logged.journey);
    },
    networkMode: "always",
  });

  const when = new Date(entry.occurred_at).toLocaleString(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  });
  const gone = entry.voided !== null && entry.voided !== undefined;

  return (
    <li className="flex flex-col gap-1 py-2">
      <div className="flex items-center gap-3">
        <span className={cn("tabular-nums", gone && "text-muted line-through")}>
          {describe(entry, metric)}
        </span>
        <span className="min-w-0 flex-1 truncate text-muted text-xs">
          {when}
          {entry.value_after && ` · total ${formatAmount(entry.value_after, metric)}`}
          {entry.voided === "undo" && " · Undone"}
          {entry.voided === "edit" && " · Replaced"}
        </span>
        {!gone && !editing && (
          <>
            <Button variant="ghost" onClick={() => setEditing(true)}>
              Edit
            </Button>
            <Button variant="ghost" disabled={undo.isPending} onClick={() => undo.mutate()}>
              Undo
            </Button>
          </>
        )}
      </div>
      {entry.note && <p className="select-text text-muted">{entry.note}</p>}
      {editing && (
        <form
          className="flex items-center gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            edit.mutate();
          }}
        >
          <Input
            aria-label="New amount"
            className="w-28"
            inputMode="decimal"
            value={amount}
            onChange={(event) => setAmount(event.target.value)}
          />
          <Button type="submit" disabled={edit.isPending || !amount.trim()}>
            Save
          </Button>
          <Button variant="secondary" onClick={() => setEditing(false)}>
            Cancel
          </Button>
        </form>
      )}
      <ErrorNote error={undo.error ?? edit.error} />
    </li>
  );
}
