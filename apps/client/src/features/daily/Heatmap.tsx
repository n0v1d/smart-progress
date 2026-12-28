import type { HeatCell } from "@momentum/shared-types";
import { Button, cn, Select } from "@momentum/ui";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { type KeyboardEvent, useState } from "react";
import { addDays, dayString, formatDay, parseDay } from "../journeys/format";
import { useCategories } from "../journeys/queries";
import { DayDetail } from "./DayDetail";
import { Loading } from "./Loading";
import { useHeatmap } from "./queries";

const LEVELS = ["no activity", "a little", "good", "a full day", "more than planned"];
const MARKS: Record<string, string> = {
  rest: "rest day",
  excused: "vacation or sick day",
  frozen: "streak freeze used",
  missed: "missed",
  milestone: "milestone reached",
  paused: "paused",
};
const FILL = ["bg-(--heat-0)", "bg-(--heat-1)", "bg-(--heat-2)", "bg-(--heat-3)", "bg-(--heat-4)"];
/* Markers sit on top of the colour, so both can be read. */
const MARK_STYLE: Record<string, string> = {
  rest: "border border-muted",
  excused: "border border-muted border-dashed",
  frozen: "border-2 border-primary",
  missed: "border border-danger",
  milestone: "rounded-full ring-2 ring-text",
  paused: "opacity-50",
};

/** 0 for the first day of the week, up to 6. `weekStart` is 1 for Monday. */
const column = (date: string, weekStart: number) =>
  (((parseDay(date).getDay() + 6) % 7) - (weekStart - 1) + 7) % 7;

function datesBetween(from: string, to: string) {
  const dates = [];
  for (let date = from; date <= to; date = addDays(date, 1)) dates.push(date);
  return dates;
}

function monthBounds(offset: number) {
  const now = new Date();
  const first = new Date(now.getFullYear(), now.getMonth() + offset, 1);
  const last = new Date(first.getFullYear(), first.getMonth() + 1, 0);
  return { first, from: dayString(first), to: dayString(last) };
}

/**
 * Activity by day, as a year of small squares or a month with dates. For one
 * journey, or all of them together.
 */
export function Heatmap({ journeyId, weekStart }: { journeyId?: string; weekStart: number }) {
  const [view, setView] = useState<"year" | "month">("year");
  const [offset, setOffset] = useState(0);
  const [category, setCategory] = useState("");
  const [selected, setSelected] = useState<string>();
  const [focused, setFocused] = useState<string>();
  const categories = useCategories();
  const month = monthBounds(offset);
  const map = useHeatmap({
    ...(view === "month" ? { from: month.from, to: month.to } : {}),
    ...(journeyId ? { journey_id: journeyId } : {}),
    ...(category ? { category } : {}),
  });

  const cells = new Map(map.data?.days.map((cell) => [cell.date, cell]));
  /* A month still being lived ends today; show the rest of it, but not as data. */
  const last = view === "month" ? month.to : (map.data?.to ?? "");
  const first = view === "month" ? month.from : (map.data?.from ?? "");
  const dates = map.data ? datesBetween(first, last) : [];
  const until = map.data?.to ?? "";
  const enabled = dates.filter((date) => date <= until);
  const tabStop = focused && enabled.includes(focused) ? focused : enabled.at(-1);

  function move(event: KeyboardEvent<HTMLDivElement>) {
    // A year is read in columns of weeks, a month in rows of weeks.
    const [side, down] = view === "year" ? [7, 1] : [1, 7];
    const steps: Record<string, number> = {
      ArrowLeft: -side,
      ArrowRight: side,
      ArrowUp: -down,
      ArrowDown: down,
    };
    const step = steps[event.key];
    const date = (event.target as HTMLElement).dataset.date;
    if (step === undefined || !date) return;
    event.preventDefault();
    const next = addDays(date, step);
    if (!enabled.includes(next)) return;
    setFocused(next);
    event.currentTarget.querySelector<HTMLElement>(`[data-date="${next}"]`)?.focus();
  }

  function square(date: string, cell: HeatCell | undefined) {
    const level = cell?.level ?? 0;
    const words = [LEVELS[level], cell?.mark && MARKS[cell.mark]].filter(Boolean).join(", ");
    const label = `${formatDay(date)}: ${words}`;
    return (
      <button
        key={date}
        type="button"
        data-date={date}
        aria-label={label}
        title={label}
        aria-pressed={selected === date}
        disabled={date > until}
        tabIndex={date === tabStop ? 0 : -1}
        onClick={() => {
          setFocused(date);
          setSelected(selected === date ? undefined : date);
        }}
        style={
          view === "year" && date === first
            ? { gridRowStart: column(date, weekStart) + 1 }
            : view === "month" && date === first
              ? { gridColumnStart: column(date, weekStart) + 1 }
              : undefined
        }
        className={cn(
          "cursor-default focus-visible:outline-2 focus-visible:outline-primary disabled:opacity-30",
          FILL[level],
          cell?.mark && MARK_STYLE[cell.mark],
          selected === date && "outline-2 outline-text",
          view === "year"
            ? "size-2.5 rounded-xs"
            : "flex h-10 items-center justify-center rounded-control tabular-nums",
          view === "month" && level >= 3 && "text-bg",
        )}
      >
        {view === "month" ? parseDay(date).getDate() : null}
      </button>
    );
  }

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        {(["year", "month"] as const).map((value) => (
          <Button
            key={value}
            variant="ghost"
            aria-pressed={view === value}
            className={cn(view === value && "bg-sunken text-text")}
            onClick={() => setView(value)}
          >
            {value === "year" ? "Year" : "Month"}
          </Button>
        ))}
        {view === "month" && (
          <span className="flex items-center gap-1">
            <Button
              variant="ghost"
              aria-label="Previous month"
              onClick={() => setOffset(offset - 1)}
            >
              <ChevronLeft />
            </Button>
            <span aria-live="polite" className="w-32 text-center">
              {month.first.toLocaleDateString(undefined, { month: "long", year: "numeric" })}
            </span>
            <Button
              variant="ghost"
              aria-label="Next month"
              disabled={offset >= 0}
              onClick={() => setOffset(offset + 1)}
            >
              <ChevronRight />
            </Button>
          </span>
        )}
        {!journeyId && (categories.data?.length ?? 0) > 0 && (
          <Select
            aria-label="Category"
            className="ml-auto w-44"
            value={category}
            onChange={(event) => setCategory(event.target.value)}
          >
            <option value="">All categories</option>
            {categories.data?.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </Select>
        )}
      </div>

      <Loading query={map} />
      {map.data && (
        // biome-ignore lint/a11y/noStaticElementInteractions: arrow keys move between the buttons inside
        <div
          onKeyDown={move}
          className={cn(
            view === "year"
              ? "grid w-max max-w-full grid-flow-col grid-rows-7 gap-0.5 overflow-x-auto p-1"
              : "grid max-w-sm grid-cols-7 gap-1 p-1",
          )}
        >
          {dates.map((date) => square(date, cells.get(date)))}
        </div>
      )}

      <p className="flex flex-wrap items-center gap-x-3 gap-y-1 text-muted text-xs">
        <span className="flex items-center gap-1">
          Less
          {FILL.map((fill, level) => (
            <span key={fill} title={LEVELS[level]} className={cn("size-2.5 rounded-xs", fill)} />
          ))}
          More
        </span>
        {/* Only one journey's days can be marked as missed. */}
        {["rest", "excused", "frozen", "milestone", ...(journeyId ? ["missed"] : [])].map(
          (mark) => (
            <span key={mark} className="flex items-center gap-1">
              <span className={cn("size-2.5 rounded-xs", MARK_STYLE[mark])} />
              {MARKS[mark]}
            </span>
          ),
        )}
      </p>

      {selected && <DayDetail date={selected} journeyId={journeyId} />}
    </div>
  );
}
