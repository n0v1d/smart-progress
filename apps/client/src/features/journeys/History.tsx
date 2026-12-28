import type { Journey, Metric, ProgressEntry } from "@momentum/shared-types";
import { Button } from "@momentum/ui";
import { useInfiniteQuery, useMutation } from "@tanstack/react-query";
import { Flag, History as HistoryIcon, Plus, Trash2, Wrench } from "lucide-react";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { idempotent, useOperationKey } from "../../lib/operation";
import { Empty } from "../ui/bits";
import { addDays, formatAmount, formatDay } from "./format";
import { historyKey, useRefresh } from "./queries";

const KINDS = { add: Plus, set: Flag, correct: Wrench };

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
  const metrics = [journey.metric, ...journey.other_metrics];
  const today = journey.today.date;
  const yesterday = addDays(today, -1);

  if (history.isError) return <ErrorNote error={history.error} />;
  if (history.isPending) return <p className="text-muted">Loading…</p>;

  // Removed entries are kept by the server, and left off the screen.
  const entries = history.data.pages.flatMap((page) => page.items).filter((e) => !e.voided);
  const days = new Map<string, ProgressEntry[]>();
  for (const entry of entries) {
    days.set(entry.local_date, [...(days.get(entry.local_date) ?? []), entry]);
  }
  const heading = (date: string) =>
    date === today ? "Today" : date === yesterday ? "Yesterday" : formatDay(date);

  return (
    <div className="flex flex-col items-start gap-4">
      {entries.length === 0 && <Empty icon={HistoryIcon} title="Nothing logged yet" />}
      {[...days].map(([date, items]) => (
        <section key={date} aria-label={heading(date)} className="w-full">
          <h3 className="mb-2 font-semibold text-muted text-xs uppercase tracking-wide">
            {heading(date)}
          </h3>
          <ul className="ml-4 flex flex-col gap-2 border-border border-l-2 pl-6">
            {items.map((entry) => {
              const metric = metrics.find((m) => m.id === entry.metric_id);
              return metric ? (
                <Entry key={entry.id} entry={entry} metric={metric} removable={date >= yesterday} />
              ) : null;
            })}
          </ul>
        </section>
      ))}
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

function Entry({
  entry,
  metric,
  removable,
}: {
  entry: ProgressEntry;
  metric: Metric;
  removable: boolean;
}) {
  const refresh = useRefresh();
  const removeKey = useOperationKey();
  const remove = useMutation({
    mutationFn: () =>
      dataFrom(
        api.POST("/api/v1/progress-events/{id}/void", {
          params: { path: { id: entry.id }, header: idempotent(removeKey.keyFor(entry.id)) },
        }),
      ),
    onSuccess: (saved) => {
      removeKey.done();
      refresh(saved);
    },
    networkMode: "always",
  });
  const Icon = KINDS[entry.kind as keyof typeof KINDS] ?? Plus;
  const time = new Date(entry.occurred_at).toLocaleTimeString(undefined, { timeStyle: "short" });

  return (
    <li className="relative">
      <span className="-left-[37px] absolute top-2 grid size-6 place-items-center rounded-full bg-sunken ring-4 ring-bg">
        <Icon aria-hidden className="size-3.5 text-(--accent)" />
      </span>
      <div className="tile rise flex items-center gap-3 px-4 py-2">
        <div className="min-w-0 flex-1">
          <p className="font-semibold tabular-nums">{describe(entry, metric)}</p>
          {entry.note && <p className="select-text truncate text-muted">{entry.note}</p>}
        </div>
        {entry.value_after && (
          <span title="Total after this" className="text-muted text-xs tabular-nums">
            {formatAmount(entry.value_after, metric)}
          </span>
        )}
        <span className="text-muted text-xs tabular-nums">{time}</span>
        {removable && (
          <button
            type="button"
            aria-label={`Remove ${describe(entry, metric)}`}
            title="Remove"
            disabled={remove.isPending}
            onClick={() => remove.mutate()}
            className="grid size-7 cursor-default place-items-center rounded-full text-muted hover:bg-sunken hover:text-danger focus-visible:outline-2 focus-visible:outline-primary"
          >
            <Trash2 className="size-3.5" />
          </button>
        )}
      </div>
      <ErrorNote error={remove.error} />
    </li>
  );
}
