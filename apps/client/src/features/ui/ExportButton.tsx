import { Button } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { Download } from "lucide-react";
import { ErrorNote } from "../../components";
import { exportData } from "../../lib/native";

/** Saves a copy into Downloads and says what it was called. */
export function ExportButton({
  label,
  journey,
  format,
}: {
  label: string;
  journey?: string;
  format?: "json" | "csv";
}) {
  const save = useMutation({
    mutationFn: () => exportData(journey, format),
    networkMode: "always",
  });

  return (
    <div className="flex flex-col items-start gap-2">
      <Button variant="secondary" disabled={save.isPending} onClick={() => save.mutate()}>
        <Download className="size-4" />
        {save.isPending ? "Saving…" : label}
      </Button>
      <p aria-live="polite" className="text-muted empty:hidden">
        {save.data && `Saved to Downloads as ${save.data}`}
      </p>
      <ErrorNote error={save.error} />
    </div>
  );
}
