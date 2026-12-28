import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, dataFrom } from "../../lib/api";
import { useOperationKey } from "../../lib/operation";

export function useJournal(journeyId: string | undefined, limit: number) {
  return useQuery({
    queryKey: ["user", "journal", journeyId ?? "all", limit],
    queryFn: () =>
      dataFrom(
        api.GET("/api/v1/journal", {
          params: { query: { limit, ...(journeyId && { journey_id: journeyId }) } },
        }),
      ),
    networkMode: "always",
    retry: 1,
    placeholderData: (previous, query) =>
      query?.queryKey[2] === (journeyId ?? "all") ? previous : undefined,
  });
}

/**
 * A write to the journal. An entry can change a journey's next action and shows
 * in the timeline, so everything on screen is read again.
 */
export function useJournalChange<Input, Output>(
  request: (input: Input, operation: string) => Promise<Output>,
) {
  const client = useQueryClient();
  const operation = useOperationKey();
  return useMutation({
    mutationFn: (input: Input) => request(input, operation.keyFor(input)),
    onSuccess: () => {
      operation.done();
      return client.invalidateQueries({ queryKey: ["user"] });
    },
    networkMode: "always",
  });
}
