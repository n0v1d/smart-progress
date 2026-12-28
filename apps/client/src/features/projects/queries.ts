import type { Journey } from "@momentum/shared-types";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, dataFrom } from "../../lib/api";
import { useOperationKey } from "../../lib/operation";
import { useRefresh } from "../journeys/queries";

export const tasksKey = (journeyId: string) => ["user", "tasks", journeyId];
export const milestonesKey = (journeyId: string) => ["user", "milestones", journeyId];

export function useTasks(journeyId: string) {
  return useQuery({
    queryKey: tasksKey(journeyId),
    queryFn: () =>
      dataFrom(api.GET("/api/v1/journeys/{id}/tasks", { params: { path: { id: journeyId } } })),
    networkMode: "always",
    retry: 1,
  });
}

export function useMilestones(journeyId: string) {
  return useQuery({
    queryKey: milestonesKey(journeyId),
    queryFn: () =>
      dataFrom(
        api.GET("/api/v1/journeys/{id}/milestones", { params: { path: { id: journeyId } } }),
      ),
    networkMode: "always",
    retry: 1,
  });
}

/**
 * A change to a journey's list: tasks or milestones. The server answers with the
 * whole list and the journey, so both are shown at once. `request` gets the key
 * that stops a repeat from being applied twice.
 */
export function useListChange<Input, List extends { journey: Journey }>(
  key: unknown[],
  request: (input: Input, operation: string) => Promise<List>,
) {
  const client = useQueryClient();
  const refresh = useRefresh();
  const operation = useOperationKey();
  return useMutation({
    mutationFn: (input: Input) => request(input, operation.keyFor(input)),
    onSuccess: (list) => {
      operation.done();
      client.setQueryData(key, list);
      refresh(list.journey);
    },
    // What is on screen may be out of date.
    onError: () => client.invalidateQueries({ queryKey: key }),
    networkMode: "always",
  });
}
