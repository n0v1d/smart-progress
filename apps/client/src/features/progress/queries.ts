import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, dataFrom } from "../../lib/api";
import { useOperationKey } from "../../lib/operation";

export const progressionKey = ["user", "progression"];

export function useProgression(enabled = true) {
  return useQuery({
    queryKey: progressionKey,
    queryFn: () => dataFrom(api.GET("/api/v1/progression")),
    enabled,
    networkMode: "always",
    retry: 1,
  });
}

/** A change to rewards. The key makes a retry count once. */
export function useRewardChange<Input, Output>(
  request: (input: Input, operation: string) => Promise<Output>,
) {
  const client = useQueryClient();
  const operation = useOperationKey();
  return useMutation({
    mutationFn: (input: Input) => request(input, operation.keyFor(input)),
    onSuccess: () => operation.done(),
    onSettled: () => client.invalidateQueries({ queryKey: progressionKey }),
    networkMode: "always",
  });
}
