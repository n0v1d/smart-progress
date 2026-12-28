import { Button, cn } from "@momentum/ui";
import { Bell, Check, CheckCheck, Clock } from "lucide-react";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { idempotent } from "../../lib/operation";
import { Loading } from "../daily/Loading";
import { Empty, IconButton } from "../ui/bits";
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
        <h1 className="font-semibold text-2xl">Inbox</h1>
        {(inbox.data?.unread ?? 0) > 0 && (
          <Button variant="secondary" onClick={() => readAll.mutate(null)}>
            <CheckCheck />
            Mark all read
          </Button>
        )}
      </div>
      <Loading query={inbox} />
      <ErrorNote error={read.error ?? readAll.error ?? snooze.error} />
      {inbox.data?.items.length === 0 && <Empty icon={Bell} title="All caught up" />}
      <ul className="flex flex-col gap-2">
        {inbox.data?.items.map((item) => (
          <li
            key={item.id}
            className={cn("tile rise flex items-center gap-3 p-4", item.read_at && "opacity-60")}
          >
            <Bell
              aria-hidden
              className={cn("size-5 shrink-0", item.read_at ? "text-muted" : "text-primary")}
            />
            <div className="min-w-0 flex-1" title={when(item.created_at)}>
              <p className="font-semibold">{item.title}</p>
              <p className="text-muted">{item.body}</p>
              {item.snoozed_until && (
                <p className="text-muted text-xs">Snoozed until {when(item.snoozed_until)}</p>
              )}
            </div>
            {!item.read_at && (
              <>
                <IconButton
                  variant="ghost"
                  label="In an hour"
                  onClick={() => snooze.mutate(item.id)}
                >
                  <Clock />
                </IconButton>
                <IconButton label="Done" onClick={() => read.mutate(item.id)}>
                  <Check />
                </IconButton>
              </>
            )}
          </li>
        ))}
      </ul>
    </>
  );
}
