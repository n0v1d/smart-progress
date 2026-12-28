import type { FocusSession } from "@momentum/shared-types";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { api, dataFrom } from "../../lib/api";
import { useOperationKey } from "../../lib/operation";

export const currentKey = ["user", "focus", "current"];

export function useCurrentFocus() {
  return useQuery({
    queryKey: currentKey,
    queryFn: () => dataFrom(api.GET("/api/v1/focus-sessions/current")),
    /* Another device may have started or stopped the timer. */
    refetchInterval: 30_000,
    refetchIntervalInBackground: true,
    networkMode: "always",
    retry: 1,
  });
}

export const fetchFocusList = (journeyId?: string) =>
  dataFrom(
    api.GET("/api/v1/focus-sessions", {
      params: { query: journeyId ? { journey_id: journeyId } : {} },
    }),
  );

export function useFocusList(journeyId?: string) {
  return useQuery({
    queryKey: ["user", "focus", "list", journeyId ?? "all"],
    queryFn: () => fetchFocusList(journeyId),
    networkMode: "always",
    retry: 1,
  });
}

/**
 * A change to a session. Its minutes may move a journey, a day and a streak, so
 * everything on screen is read again.
 */
export function useFocusChange<Input, Output>(
  request: (input: Input, operation: string) => Promise<Output>,
) {
  const client = useQueryClient();
  const operation = useOperationKey();
  return useMutation({
    mutationFn: (input: Input) => request(input, operation.keyFor(input)),
    onSuccess: () => operation.done(),
    onSettled: () => client.invalidateQueries({ queryKey: ["user"] }),
    networkMode: "always",
  });
}

/**
 * Seconds run by now: what the server said, plus the time since it said it. The
 * server's figure is used so that this computer's clock cannot change it.
 */
export function elapsedNow(session: FocusSession, fetchedAt: number, now: number): number {
  const since = session.state === "running" ? Math.max(0, (now - fetchedAt) / 1000) : 0;
  const elapsed = Math.floor(session.elapsed_s + since);
  return session.planned_s ? Math.min(elapsed, session.planned_s) : elapsed;
}

/** The time, refreshed every second while something is counting. */
export function useNow(ticking: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    setNow(Date.now());
    if (!ticking) return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [ticking]);
  return now;
}

export function formatClock(total: number): string {
  const seconds = Math.max(0, Math.floor(total));
  const two = (value: number) => String(value).padStart(2, "0");
  const hours = Math.floor(seconds / 3600);
  const rest = `${two(Math.floor(seconds / 60) % 60)}:${two(seconds % 60)}`;
  return hours > 0 ? `${hours}:${rest}` : rest;
}
