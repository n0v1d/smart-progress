import { Button, cn } from "@momentum/ui";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleAlert, CloudCheck, CloudOff, CloudUpload } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { type Sync, syncNow, syncResolve, syncStatus, type Waiting } from "../../lib/native";

const KEY = ["sync"];

function summary({ online, waiting }: Sync) {
  const problems = waiting.filter((w) => w.state !== "pending").length;
  if (problems > 0) {
    return { icon: CircleAlert, tone: "text-danger", text: `${problems} to sort out` };
  }
  const count = waiting.length > 0 ? ` · ${waiting.length} waiting` : "";
  if (!online) return { icon: CloudOff, tone: "text-warning", text: `Offline${count}` };
  if (waiting.length > 0) return { icon: CloudUpload, tone: "text-primary", text: "Syncing" };
  return { icon: CloudCheck, tone: "text-success", text: "Saved" };
}

/** Whether everything has reached the server, and what to do about what has not. */
export function SyncBadge() {
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const sync = useQuery({
    queryKey: KEY,
    queryFn: syncStatus,
    // Asking the core costs nothing: no request leaves the computer.
    refetchInterval: 2000,
    networkMode: "always",
    retry: false,
  }).data;

  // Something changed underneath: read it again.
  const version = useRef(sync?.version);
  useEffect(() => {
    if (sync === undefined || sync === null) return;
    if (version.current !== undefined && version.current !== sync.version) {
      client.invalidateQueries({ queryKey: ["user"] });
    }
    version.current = sync.version;
  }, [sync, client]);

  const resolve = useMutation({
    mutationFn: ({ id, action }: { id: string; action: "retry" | "discard" | "overwrite" }) =>
      syncResolve(id, action),
    onSettled: () => client.invalidateQueries({ queryKey: KEY }),
    networkMode: "always",
  });
  const now = useMutation({
    mutationFn: syncNow,
    onSettled: () => client.invalidateQueries({ queryKey: KEY }),
    networkMode: "always",
  });

  if (!sync) return null;
  const { icon: Icon, tone, text } = summary(sync);

  return (
    <div className="relative mt-auto">
      {open && (
        <section
          aria-label="Sync"
          className="absolute bottom-full left-0 mb-2 flex max-h-96 w-80 flex-col gap-3 overflow-y-auto rounded-card border border-border bg-surface p-3 shadow-lg"
        >
          {sync.waiting.length === 0 && <p className="text-muted">Nothing is waiting.</p>}
          {sync.waiting.map((item) => (
            <Item
              key={item.id}
              item={item}
              resolve={(action) => resolve.mutate({ id: item.id, action })}
            />
          ))}
          <Button variant="secondary" disabled={now.isPending} onClick={() => now.mutate()}>
            Sync now
          </Button>
        </section>
      )}
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((shown) => !shown)}
        className="flex w-full cursor-default items-center gap-2 rounded-control px-2 py-1.5 text-muted text-xs hover:text-text focus-visible:outline-2 focus-visible:outline-primary"
      >
        <Icon className={cn("size-4", tone)} />
        <span role="status">{text}</span>
      </button>
    </div>
  );
}

function Item({
  item,
  resolve,
}: {
  item: Waiting;
  resolve: (action: "retry" | "discard" | "overwrite") => void;
}) {
  return (
    <div className="flex flex-col gap-1">
      <p className={cn(item.state !== "pending" && "font-semibold")}>{item.label}</p>
      {item.state !== "pending" && (
        <>
          <p className="text-muted text-xs">
            {item.state === "conflict"
              ? "This total was changed on another device."
              : (item.message ?? "The server did not accept it.")}
          </p>
          <div className="flex gap-2">
            {item.state === "conflict" ? (
              <Button variant="secondary" onClick={() => resolve("overwrite")}>
                Keep mine
              </Button>
            ) : (
              <Button variant="secondary" onClick={() => resolve("retry")}>
                Retry
              </Button>
            )}
            <Button variant="ghost" onClick={() => resolve("discard")}>
              Discard
            </Button>
          </div>
        </>
      )}
    </div>
  );
}
