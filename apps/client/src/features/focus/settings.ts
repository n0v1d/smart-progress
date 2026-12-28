/** Timer lengths and the current break. Both belong to this computer only. */
import { useSyncExternalStore } from "react";

export interface Lengths {
  focus: number;
  short: number;
  long: number;
  /** A long break after this many pomodoros. */
  every: number;
}

const DEFAULTS: Lengths = { focus: 25, short: 5, long: 15, every: 4 };

export interface Rest {
  /** A break in progress. */
  running?: { endsAt: number; minutes: number };
  /** A break suggested after a pomodoro, in minutes. */
  offer?: number;
}

function stored<T>(key: string, fallback: T) {
  const read = (): T => {
    try {
      return { ...fallback, ...JSON.parse(localStorage.getItem(key) ?? "{}") };
    } catch {
      return fallback;
    }
  };
  let value: T | undefined;
  const listeners = new Set<() => void>();
  return {
    get: () => {
      value ??= read();
      return value;
    },
    set(next: T) {
      value = next;
      localStorage.setItem(key, JSON.stringify(next));
      for (const listener of listeners) listener();
    },
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

export const lengths = stored<Lengths>("momentum.focus", DEFAULTS);
export const rest = stored<Rest>("momentum.break", {});

export const useLengths = () => useSyncExternalStore(lengths.subscribe, lengths.get);
export const useRest = () => useSyncExternalStore(rest.subscribe, rest.get);

export const startBreak = (minutes: number) =>
  rest.set({ running: { endsAt: Date.now() + minutes * 60_000, minutes } });
export const endBreak = () => rest.set({});
