import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, dataFrom } from "../../lib/api";
import { useOperationKey } from "../../lib/operation";

export const inboxKey = ["user", "inbox"];
export const remindersKey = ["user", "reminders"];

export function useInbox() {
  return useQuery({
    queryKey: inboxKey,
    queryFn: () => dataFrom(api.GET("/api/v1/notifications")),
    refetchInterval: 60_000,
    networkMode: "always",
    retry: 1,
  });
}

export function useReminders() {
  return useQuery({
    queryKey: remindersKey,
    queryFn: () => dataFrom(api.GET("/api/v1/reminders")),
    networkMode: "always",
    retry: 1,
  });
}

/** A change to the inbox or the settings, read again afterwards. */
export function useReminderChange<Input, Output>(
  key: string[],
  request: (input: Input, operation: string) => Promise<Output>,
) {
  const client = useQueryClient();
  const operation = useOperationKey();
  return useMutation({
    mutationFn: (input: Input) => request(input, operation.keyFor(input)),
    onSuccess: () => operation.done(),
    onSettled: () => client.invalidateQueries({ queryKey: key }),
    networkMode: "always",
  });
}
