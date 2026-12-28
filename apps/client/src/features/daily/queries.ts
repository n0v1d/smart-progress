import { useQuery } from "@tanstack/react-query";
import { api, dataFrom } from "../../lib/api";
import { dailyKey } from "../journeys/queries";

const shared = { networkMode: "always", retry: 1 } as const;
/* A day can end while the window stays open. */
const MINUTE = 60_000;

export function useToday() {
  return useQuery({
    queryKey: [...dailyKey, "today"],
    queryFn: () => dataFrom(api.GET("/api/v1/today")),
    refetchInterval: MINUTE,
    ...shared,
  });
}

export function useDashboard() {
  return useQuery({
    queryKey: [...dailyKey, "dashboard"],
    queryFn: () => dataFrom(api.GET("/api/v1/dashboard")),
    refetchInterval: MINUTE,
    ...shared,
  });
}

export interface HeatmapRange {
  from?: string;
  to?: string;
  journey_id?: string;
  category?: string;
}

export function useHeatmap(range: HeatmapRange) {
  return useQuery({
    queryKey: [...dailyKey, "heatmap", range],
    queryFn: () => dataFrom(api.GET("/api/v1/heatmap", { params: { query: range } })),
    ...shared,
  });
}

export function useDay(date: string) {
  return useQuery({
    queryKey: [...dailyKey, "day", date],
    queryFn: () => dataFrom(api.GET("/api/v1/days/{date}", { params: { path: { date } } })),
    ...shared,
  });
}
