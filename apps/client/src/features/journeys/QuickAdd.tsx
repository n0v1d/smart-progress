import type { Journey, ProgressEntry } from "@momentum/shared-types";
import { Button } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { api, dataFrom } from "../../lib/api";
import { idempotent, useOperationKey } from "../../lib/operation";
import { useRefresh } from "./queries";

/** Work can be done on it: it is running, or today is still owed. */
export const stillOpen = (journey: Journey) =>
  journey.status === "active" || journey.today.status === "pending";

export const canQuickAdd = (journey: Journey) =>
  stillOpen(journey) && ["count", "habit"].includes(journey.metric.method);

/** One tap for "I did one more". */
export function QuickAdd({
  journey,
  onLogged,
}: {
  journey: Journey;
  onLogged?: (journey: Journey, entry: ProgressEntry) => void;
}) {
  const refresh = useRefresh();
  const operation = useOperationKey();
  const add = useMutation({
    mutationFn: () => {
      const entry = { metric_id: journey.metric.id, kind: "add", amount: "1" };
      const key = operation.keyFor(entry);
      return dataFrom(
        api.POST("/api/v1/progress-events", {
          params: { header: idempotent(key) },
          body: { id: key, ...entry },
        }),
      );
    },
    onSuccess: (logged) => {
      operation.done();
      // Before refreshing: the row may move and take this component with it.
      onLogged?.(logged.journey, logged.event);
      refresh(logged.journey);
    },
    networkMode: "always",
  });

  return (
    <div className="flex shrink-0 flex-col items-end gap-1">
      <Button
        aria-label={`Add 1 to ${journey.name}`}
        title="Add 1"
        className="relative size-10 rounded-full p-0 text-base tabular-nums"
        disabled={add.isPending}
        onClick={() => add.mutate()}
      >
        <span key={journey.metric.current} className="pop">
          +1
        </span>
      </Button>
      {add.isError && (
        <span role="alert" className="text-danger text-xs">
          Not saved. Try again.
        </span>
      )}
    </div>
  );
}
