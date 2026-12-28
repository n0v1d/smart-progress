import type { Journey } from "@momentum/shared-types";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { api, dataFrom } from "../../lib/api";

/* Keys start with "user" so that signing out clears them. */
export const journeysKey = ["user", "journeys"];
export const journeyKey = (id: string) => ["user", "journey", id];
export const historyKey = (id: string) => ["user", "history", id];
const categoriesKey = ["user", "categories"];
/* Everything worked out across journeys: today, dashboard, heatmap, one day. */
export const dailyKey = ["user", "daily"];

export function useJourneys() {
  return useQuery({
    queryKey: journeysKey,
    queryFn: async () => (await dataFrom(api.GET("/api/v1/journeys"))).items,
    networkMode: "always",
    retry: 1,
  });
}

export function useJourney(id: string) {
  return useQuery({
    queryKey: journeyKey(id),
    queryFn: () => dataFrom(api.GET("/api/v1/journeys/{id}", { params: { path: { id } } })),
    networkMode: "always",
    retry: 1,
  });
}

export function useCategories() {
  return useQuery({
    queryKey: categoriesKey,
    queryFn: async () => (await dataFrom(api.GET("/api/v1/categories"))).items,
    networkMode: "always",
  });
}

/** When what is on screen may be out of date and there is no answer to show. */
export function useReload() {
  const client = useQueryClient();
  return (id: string) => client.invalidateQueries({ queryKey: journeyKey(id) });
}

/**
 * After a write: show the server's answer at once and fetch what else it may have
 * changed. Only pass a journey the server has just sent.
 */
export function useRefresh() {
  const client = useQueryClient();
  return (journey?: Journey) => {
    if (journey) {
      client.setQueryData(journeyKey(journey.id), journey);
      client.invalidateQueries({ queryKey: historyKey(journey.id) });
    }
    client.invalidateQueries({ queryKey: journeysKey });
    client.invalidateQueries({ queryKey: categoriesKey });
    client.invalidateQueries({ queryKey: dailyKey });
  };
}
