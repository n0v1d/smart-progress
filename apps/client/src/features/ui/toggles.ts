/* Radios and checkboxes drawn as things to tap. */
const TOGGLE =
  "cursor-default border border-border bg-surface transition hover:border-primary has-checked:border-primary has-checked:bg-primary has-checked:text-on-primary has-focus-visible:outline-2 has-focus-visible:outline-primary has-focus-visible:outline-offset-2 active:scale-95";
export const TILE = `flex flex-col items-center gap-1 rounded-card py-3 font-medium ${TOGGLE}`;
export const DAY = `grid size-10 place-items-center rounded-full font-medium text-xs ${TOGGLE}`;
export const PILL =
  "cursor-default rounded-full px-4 py-1.5 font-medium text-muted has-checked:bg-surface has-checked:text-text has-checked:shadow-sm has-focus-visible:outline-2 has-focus-visible:outline-primary";
export const ROW = "tile flex items-center justify-between gap-4 px-4 py-3";
