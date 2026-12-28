import { Button, cn } from "@momentum/ui";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { idempotent } from "../../lib/operation";
import { Loading } from "../daily/Loading";
import { inboxKey, useInbox, useReminderChange } from "./queries";

const when = (at: string) =>
  new Date(at).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });

export function InboxPage() {
  const inbox = useInbox();
  const read = useReminderChange(inboxKey, (id: string) =>
    dataFrom(api.POST("/api/v1/notifications/{id}/read", { params: { path: { id } } })),
  );
  const readAll = useReminderChange(inboxKey, (_: null) =>
    dataFrom(api.POST("/api/v1/notifications/read-all")),
  );
  const snooze = useReminderChange(inboxKey, (id: string, key) =>
    dataFrom(
      api.POST("/api/v1/notifications/{id}/snooze", {
        params: { path: { id }, header: idempotent(key) },
        body: { minutes: 60 },
      }),
    ),
  );

  return (
    <>
      <div className="mb-4 flex items-center justify-between gap-4">
        <h1 className="font-semibold text-xl">Inbox</h1>
        {(inbox.data?.unread ?? 0) > 0 && (
          <Button variant="secondary" onClick={() => readAll.mutate(null)}>
            Mark all read
          </Button>
        )}
      </div>
      <Loading query={inbox} />
      <ErrorNote error={read.error ?? readAll.error ?? snooze.error} />
      {inbox.data?.items.length === 0 && (
        <p className="text-muted">
          Nothing yet. Reminders appear here, and as system notifications while Momentum is open.
        </p>
      )}
      <ul className="divide-y divide-border">
        {inbox.data?.items.map((item) => (
          <li key={item.id} className="flex items-start gap-3 py-3">
            <div className={cn("min-w-0 flex-1", item.read_at && "text-muted")}>
              <p className={cn(!item.read_at && "font-semibold")}>{item.title}</p>
              <p>{item.body}</p>
              <p className="text-muted text-xs">
                {when(item.created_at)}
                {item.snoozed_until && ` · snoozed until ${when(item.snoozed_until)}`}
              </p>
            </div>
            {!item.read_at && (
              <>
                <Button variant="ghost" onClick={() => snooze.mutate(item.id)}>
                  In an hour
                </Button>
                <Button variant="ghost" onClick={() => read.mutate(item.id)}>
                  Done
                </Button>
              </>
            )}
          </li>
        ))}
      </ul>
    </>
  );
}
