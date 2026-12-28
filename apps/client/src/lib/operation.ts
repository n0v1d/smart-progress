import { useRef } from "react";

/**
 * The key that lets the server recognise a repeated write. The same request gets
 * the same key until it succeeds, so trying again after a lost answer cannot
 * apply it twice. A different request gets a new key.
 */
export function useOperationKey() {
  const last = useRef<{ request: string; key: string } | undefined>(undefined);
  return {
    keyFor(request: unknown): string {
      const text = JSON.stringify(request);
      if (last.current?.request !== text) {
        last.current = { request: text, key: crypto.randomUUID() };
      }
      return last.current.key;
    },
    /** Call after success, so that doing the same thing again counts again. */
    done() {
      last.current = undefined;
    },
  };
}

export const idempotent = (key: string) => ({ "Idempotency-Key": key });
