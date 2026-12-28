import type { TimelineItem } from "@momentum/shared-types";
import { useQuery } from "@tanstack/react-query";
import { api, dataFrom } from "../../lib/api";
import { formatAmount, formatMinutes } from "../journeys/format";

export interface Filter {
  q?: string;
  type?: string;
  journey_id?: string;
  from?: string;
  to?: string;
  limit?: number;
}

export function useTimeline(filter: Filter) {
  return useQuery({
    queryKey: ["user", "timeline", filter],
    queryFn: () => dataFrom(api.GET("/api/v1/timeline", { params: { query: filter } })),
    networkMode: "always",
    retry: 1,
    placeholderData: (previous) => previous,
  });
}

/** One line saying what an item was. */
export function describe(item: TimelineItem): string {
  switch (item.kind) {
    case "focus": {
      const spent = formatMinutes(Math.floor(Number(item.amount) / 60));
      return item.title ? `Focused ${spent} on ${item.title}` : `Focused ${spent}`;
    }
    case "progress": {
      const amount = formatAmount(item.amount ?? "0", {
        method: item.method ?? "",
        unit_label: item.unit ?? "",
      });
      return item.entry_kind === "add" ? `+${amount}` : `Total set to ${amount}`;
    }
    case "task":
      return `Finished: ${item.title}`;
    case "milestone":
      return `Milestone reached: ${item.title}`;
    case "journey":
      return `${item.entry_kind === "idea" ? "Idea saved" : "Journey added"}: ${item.title}`;
    default:
      return item.title;
  }
}
