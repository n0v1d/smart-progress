import { Button } from "@momentum/ui";
import { CircleAlert } from "lucide-react";
import { type ReactNode, useState } from "react";
import { errorFrom } from "./lib/native";

export function ErrorNote({ error }: { error: unknown }) {
  if (!error) return null;
  return (
    <div role="alert" className="flex gap-3 rounded-card border border-border bg-surface p-4">
      <CircleAlert className="size-4 shrink-0 text-danger" />
      <p className="select-text">{errorFrom(error).message}</p>
    </div>
  );
}

/** A button that asks "are you sure?" before doing something. */
export function ConfirmButton({
  label,
  title,
  detail,
  confirmLabel,
  onConfirm,
  busy,
  error,
  variant = "secondary",
}: {
  label: ReactNode;
  title: string;
  detail: string;
  confirmLabel: string;
  onConfirm: () => void;
  busy?: boolean;
  error?: unknown;
  variant?: "secondary" | "ghost";
}) {
  const [open, setOpen] = useState(false);
  if (!open) {
    return (
      <Button variant={variant} onClick={() => setOpen(true)}>
        {label}
      </Button>
    );
  }
  return (
    <div
      role="alertdialog"
      aria-label={title}
      className="w-full rounded-card border border-border bg-surface p-4"
    >
      <p className="font-semibold">{title}</p>
      <p className="mt-1 text-muted">{detail}</p>
      <div className="mt-3 flex gap-2">
        <Button disabled={busy} onClick={onConfirm}>
          {confirmLabel}
        </Button>
        <Button variant="secondary" onClick={() => setOpen(false)}>
          Cancel
        </Button>
      </div>
      <div className="mt-2 empty:hidden">
        <ErrorNote error={error} />
      </div>
    </div>
  );
}

/** A centred column for the screens shown before the app itself. */
export function Centred({ children }: { children: ReactNode }) {
  return (
    <main className="flex min-h-screen items-center justify-center p-8">
      <div className="w-full max-w-md">{children}</div>
    </main>
  );
}
