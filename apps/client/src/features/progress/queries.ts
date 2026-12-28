import { useQuery } from "@tanstack/react-query";
import { api, dataFrom } from "../../lib/api";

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
