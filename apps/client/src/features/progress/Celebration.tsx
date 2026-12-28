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
      className="mb-6 flex items-start gap-3 rounded-card border border-primary p-4"
    >
      <Award aria-hidden className="mt-0.5 size-5 shrink-0 text-primary" />
      <ul className="min-w-0 flex-1">
        {data.news.slice(0, 5).map((item) => (
          <li key={`${item.title} ${item.detail}`}>
            <span className="font-semibold">{item.title}</span>{" "}
            <span className="text-muted">{item.detail}</span>
          </li>
        ))}
        {data.news.length > 5 && <li className="text-muted">and {data.news.length - 5} more</li>}
      </ul>
      <Button variant="secondary" disabled={dismiss.isPending} onClick={() => dismiss.mutate()}>
        Nice
      </Button>
    </section>
  );
}
