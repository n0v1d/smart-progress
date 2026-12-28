import { useEffect } from "react";
import { Link } from "react-router";
import { api, dataFrom } from "../../lib/api";
import { setTimer, type TrayTimer } from "../../lib/native";
import { idempotent } from "../../lib/operation";
import {
  elapsedNow,
  fetchFocusList,
  formatClock,
  useCurrentFocus,
  useFocusChange,
  useNow,
} from "./queries";
import { endBreak, lengths, rest, useRest } from "./settings";

/** The tray is a convenience: the timer is right whether or not it shows. */
const show = (timer: TrayTimer | null) => void setTimer(timer)?.catch(() => {});

/**
 * Always mounted while signed in. It keeps the tray in step with the timer, ends
 * a countdown when its time is up, and shows the time in the sidebar.
 */
export function TimerSync() {
  const current = useCurrentFocus();
  const session = current.data?.session ?? null;
  const pause = useRest().running;
  const now = useNow(session?.state === "running" || pause !== undefined);
  const elapsed = session ? elapsedNow(session, current.dataUpdatedAt, now) : 0;
  const due = session?.state === "running" && !!session.planned_s && elapsed >= session.planned_s;
  const left = pause ? Math.max(0, Math.round((pause.endsAt - now) / 1000)) : 0;

  const finish = useFocusChange(async (id: string, key) => {
    const done = await dataFrom(
      api.POST("/api/v1/focus-sessions/{id}/stop", {
        params: { path: { id }, header: idempotent(key) },
        body: { note: null },
      }),
    );
    if (done.mode === "pomodoro") {
      const { pomodoros_today } = await fetchFocusList();
      const { every, short, long } = lengths.get();
      rest.set({ offer: pomodoros_today % every === 0 ? long : short });
    }
    return done;
  });

  useEffect(() => {
    if (session) {
      show({
        id: session.id,
        label: session.task_title ?? session.journey_name ?? "Focus",
        elapsedS: elapsedNow(session, current.dataUpdatedAt, Date.now()),
        plannedS: session.planned_s ?? undefined,
        paused: session.state === "paused",
        rest: false,
      });
    } else if (pause) {
      const remaining = Math.max(0, Math.round((pause.endsAt - Date.now()) / 1000));
      show({
        id: `break-${pause.endsAt}`,
        label: "Back to it",
        elapsedS: pause.minutes * 60 - remaining,
        plannedS: pause.minutes * 60,
        paused: false,
        rest: true,
      });
    } else {
      show(null);
    }
  }, [session, current.dataUpdatedAt, pause]);
  useEffect(() => () => show(null), []);

  /* A short wait lets the core's own clock reach the end and notify. A failed
     stop is tried again after the next refresh. */
  // biome-ignore lint/correctness/useExhaustiveDependencies: once per session and refresh
  useEffect(() => {
    if (!due || !session) return;
    const wait = setTimeout(() => finish.mutate(session.id), 1500);
    return () => clearTimeout(wait);
  }, [due, session?.id, current.dataUpdatedAt]);

  const over = pause !== undefined && left === 0;
  useEffect(() => {
    if (!over) return;
    const wait = setTimeout(endBreak, 1500);
    return () => clearTimeout(wait);
  }, [over]);

  const time = session
    ? formatClock(session.planned_s ? session.planned_s - elapsed : elapsed)
    : pause
      ? formatClock(left)
      : undefined;
  if (!time) return null;
  return (
    <Link
      to="/focus"
      className="pop mt-1 flex w-14 cursor-default flex-col items-center rounded-control bg-surface py-1.5 shadow-sm focus-visible:outline-2 focus-visible:outline-primary"
    >
      <span className="sr-only">
        {session ? (session.state === "paused" ? "Paused" : "Focusing") : "Break"}
      </span>
      <span
        className={`size-1.5 rounded-full ${session?.state === "running" ? "animate-pulse bg-primary" : "bg-muted"}`}
      />
      <span className="font-semibold text-xs tabular-nums">{time}</span>
    </Link>
  );
}
