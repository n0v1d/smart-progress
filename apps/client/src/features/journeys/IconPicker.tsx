import type { InputHTMLAttributes } from "react";
import { ICONS } from "./catalog";

/** One icon out of the set. `input` wires each radio to a form. */
export function IconPicker({
  input,
}: {
  input: (name: string) => InputHTMLAttributes<HTMLInputElement>;
}) {
  return (
    <fieldset>
      <legend className="font-semibold">Icon</legend>
      <div className="mt-2 flex flex-wrap gap-1">
        {Object.entries(ICONS).map(([name, Icon]) => (
          <label
            key={name}
            title={name.replace("-", " ")}
            className="rounded-control border border-transparent p-2 has-checked:border-border has-checked:bg-sunken has-checked:text-(--accent) has-focus-visible:outline-2 has-focus-visible:outline-primary"
          >
            <input
              type="radio"
              value={name}
              aria-label={name.replace("-", " ")}
              className="sr-only"
              {...input(name)}
            />
            <Icon className="size-4.5" />
          </label>
        ))}
      </div>
    </fieldset>
  );
}
