import { useQuery } from "@tanstack/react-query";
import { api, dataFrom } from "../../lib/api";

export type PeriodName = "day" | "week" | "month" | "year";

export function useReport(period: PeriodName, date: string | undefined) {
  return useQuery({
    queryKey: ["user", "report", period, date ?? "now"],
    queryFn: () =>
      dataFrom(
        api.GET("/api/v1/reports", {
          params: { query: { period, ...(date ? { date } : {}) } },
        }),
      ),
    networkMode: "always",
    retry: 1,
  });
}

export function useForecast(journeyId: string) {
  return useQuery({
    queryKey: ["user", "forecast", journeyId],
    queryFn: () =>
      dataFrom(api.GET("/api/v1/journeys/{id}/forecast", { params: { path: { id: journeyId } } })),
    networkMode: "always",
    retry: 1,
  });
}
