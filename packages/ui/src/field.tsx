import type { ComponentProps } from "react";
import { Input } from "./input";

/** A labelled input with room for one error message. */
export function Field({
  label,
  error,
  id,
  ...props
}: ComponentProps<"input"> & { id: string; label: string; error?: string | undefined }) {
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="font-semibold">
        {label}
      </label>
      <Input
        id={id}
        aria-invalid={error !== undefined}
        aria-describedby={error ? `${id}-error` : undefined}
        {...props}
      />
      {error && (
        <p id={`${id}-error`} className="text-danger text-xs">
          {error}
        </p>
      )}
    </div>
  );
}
