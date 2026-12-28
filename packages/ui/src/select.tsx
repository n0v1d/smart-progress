import type { ComponentProps } from "react";
import { cn } from "./cn";

export function Select({ className, ...props }: ComponentProps<"select">) {
  return (
    <select
      className={cn(
        "h-9 w-full rounded-control border border-border bg-surface px-2 text-sm text-text focus-visible:outline-2 focus-visible:outline-primary focus-visible:outline-offset-1",
        className,
      )}
      {...props}
    />
  );
}
