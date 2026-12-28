import { Button } from "@momentum/ui";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Award } from "lucide-react";
import { api, dataFrom } from "../../lib/api";
import { progressionKey, useProgression } from "./queries";

/** What was earned since it was last dismissed. Shows nothing otherwise. */
export function Celebration() {
  const progression = useProgression();
  const client = useQueryClient();
  const dismiss = useMutation({
    mutationFn: () => dataFrom(api.POST("/api/v1/progression/seen")),
    onSuccess: () => client.invalidateQueries({ queryKey: progressionKey }),
    networkMode: "always",
  });
  const data = progression.data;
  if (!data?.enabled || data.news.length === 0) return null;

  return (
    <section
      aria-label="Just earned"
      className="tile rise mb-6 flex items-center gap-3 border-primary p-3"
    >
      <Award aria-hidden className="pop size-6 shrink-0 text-primary" />
      <ul className="flex min-w-0 flex-1 flex-wrap gap-1.5">
        {data.news.slice(0, 5).map((item) => (
          <li
            key={`${item.title} ${item.detail}`}
            title={item.detail}
            className="rounded-full bg-sunken px-3 py-1 font-medium text-xs"
          >
            {item.title}
          </li>
        ))}
        {data.news.length > 5 && (
          <li className="px-1 py-1 text-muted text-xs">+{data.news.length - 5}</li>
        )}
      </ul>
      <Button
        className="rounded-full"
        disabled={dismiss.isPending}
        onClick={() => dismiss.mutate()}
      >
        Nice
      </Button>
    </section>
  );
}
