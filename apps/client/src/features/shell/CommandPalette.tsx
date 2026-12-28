import { cn } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { ArrowRight, BookOpen, type LucideIcon, Plus, Search, Target, Timer } from "lucide-react";
import { type KeyboardEvent, useEffect, useState } from "react";
import { useNavigate } from "react-router";
import { api, dataFrom } from "../../lib/api";
import { takeLink } from "../../lib/native";
import { idempotent } from "../../lib/operation";
import { canQuickAdd } from "../journeys/QuickAdd";
import { useJourneys, useRefresh } from "../journeys/queries";

/**
 * Keyboard shortcuts (⌘ on macOS, Ctrl elsewhere), and the places the native
 * menu and links into the app ask to go.
 */
export function Shortcuts({ paths, onSearch }: { paths: string[]; onSearch: () => void }) {
  const navigate = useNavigate();
  useEffect(() => {
    function key(event: globalThis.KeyboardEvent) {
      if (!(event.metaKey || event.ctrlKey) || event.altKey) return;
      const number = paths[Number(event.key) - 1];
      const to =
        number ??
        (event.key === "n" ? "/journeys/new" : event.key === "," ? "/settings" : undefined);
      if (event.key === "k") onSearch();
      else if (to) navigate(to);
      else return;
      event.preventDefault();
    }
    function go() {
      takeLink()
        .then((to) => {
          if (to === "search") onSearch();
          else if (typeof to === "string" && to.startsWith("/")) navigate(to);
        })
        // Not running inside the desktop app.
        .catch(() => {});
    }
    // Something may have been asked for before this screen existed.
    go();
    window.addEventListener("keydown", key);
    window.addEventListener("momentum:go", go);
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("momentum:go", go);
    };
  }, [navigate, paths, onSearch]);
  return null;
}

interface Command {
  name: string;
  icon: LucideIcon;
  run: () => void;
}

/** Type to go anywhere or to log one more, without reaching for the mouse. */
export function CommandPalette({ onClose }: { onClose: () => void }) {
  const navigate = useNavigate();
  const refresh = useRefresh();
  const journeys = (useJourneys().data ?? []).filter((j) => j.status !== "idea");
  const [text, setText] = useState("");
  const [at, setAt] = useState(0);

  const add = useMutation({
    mutationFn: (metric: string) => {
      const id = crypto.randomUUID();
      return dataFrom(
        api.POST("/api/v1/progress-events", {
          params: { header: idempotent(id) },
          body: { id, metric_id: metric, kind: "add", amount: "1" },
        }),
      );
    },
    onSuccess: (logged) => {
      refresh(logged.journey);
      onClose();
    },
    networkMode: "always",
  });

  const go = (path: string) => () => {
    navigate(path);
    onClose();
  };
  const active = journeys.filter((j) => j.status === "active");
  const commands: Command[] = [
    ...active.filter(canQuickAdd).map((j) => ({
      name: `Add 1 to ${j.name}`,
      icon: Plus,
      run: () => add.mutate(j.metric.id),
    })),
    ...active
      .filter((j) => j.metric.method === "time")
      .map((j) => ({
        name: `Focus on ${j.name}`,
        icon: Timer,
        run: go(`/focus?journey=${j.id}`),
      })),
    ...journeys.map((j) => ({ name: j.name, icon: Target, run: go(`/journeys/${j.id}`) })),
    { name: "New journey", icon: Plus, run: go("/journeys/new") },
    { name: "Write in the journal", icon: BookOpen, run: go("/journal?new=1") },
    { name: "Start a focus timer", icon: Timer, run: go("/focus") },
    ...[
      ["Today", "/today"],
      ["Journeys", "/journeys"],
      ["Analytics", "/insights/analytics"],
      ["Timeline", "/insights/timeline"],
      ["Shop", "/insights/shop"],
      ["Ideas", "/ideas"],
      ["Inbox", "/inbox"],
      ["Settings", "/settings"],
    ].map(([name = "", path = ""]) => ({ name, icon: ArrowRight, run: go(path) })),
  ];
  const wanted = text.trim().toLowerCase();
  const found = commands.filter((c) => c.name.toLowerCase().includes(wanted)).slice(0, 8);
  const chosen = Math.min(at, found.length - 1);

  function keys(event: KeyboardEvent) {
    if (event.key === "Escape") onClose();
    else if (event.key === "ArrowDown") setAt((chosen + 1) % Math.max(found.length, 1));
    else if (event.key === "ArrowUp") {
      setAt((chosen + found.length - 1) % Math.max(found.length, 1));
    } else if (event.key === "Enter") found[chosen]?.run();
    else return;
    event.preventDefault();
  }

  return (
    <div className="fixed inset-0 z-50 flex items-start justify-center p-20">
      <button
        type="button"
        aria-label="Close search"
        tabIndex={-1}
        onClick={onClose}
        className="absolute inset-0 cursor-default bg-black/40"
      />
      <div
        role="dialog"
        aria-label="Quick actions"
        className="rise tile relative w-full max-w-md overflow-hidden shadow-2xl"
      >
        <div className="flex items-center gap-2 border-border border-b px-4">
          <Search className="size-4 text-muted" />
          <input
            // biome-ignore lint/a11y/noAutofocus: the box was asked for in order to type
            autoFocus
            role="combobox"
            aria-expanded
            aria-controls="commands"
            aria-label="Search"
            placeholder="Type to find or log"
            value={text}
            onChange={(event) => {
              setText(event.target.value);
              setAt(0);
            }}
            onKeyDown={keys}
            className="h-12 flex-1 bg-transparent text-base outline-none placeholder:text-muted"
          />
        </div>
        <div id="commands" role="listbox" className="max-h-80 overflow-y-auto p-2">
          {found.map(({ name, icon: Icon, run }, index) => (
            <button
              key={name}
              type="button"
              role="option"
              aria-selected={index === chosen}
              tabIndex={-1}
              onPointerMove={() => setAt(index)}
              onClick={run}
              className={cn(
                "flex w-full cursor-default items-center gap-3 rounded-control px-3 py-2 text-left",
                index === chosen && "bg-primary text-on-primary",
              )}
            >
              <Icon className="size-4" />
              <span className="truncate">{name}</span>
            </button>
          ))}
          {found.length === 0 && <p className="px-3 py-2 text-muted">Nothing matches.</p>}
        </div>
      </div>
    </div>
  );
}
