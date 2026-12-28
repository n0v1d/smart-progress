import type { DayOff, TodayView } from "@momentum/shared-types";
import { Button, Input, Select } from "@momentum/ui";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { CalendarOff, X } from "lucide-react";
import { type FormEvent, useId, useState } from "react";
import { Link } from "react-router";
import { ErrorNote } from "../../components";
import { api, ensureOk } from "../../lib/api";
import { idempotent, useOperationKey } from "../../lib/operation";
import { addDays, formatShortDay, plural } from "../journeys/format";

const KINDS: Record<string, string> = {
  rest: "Rest",
  vacation: "Vacation",
  sick: "Sick",
  extra: "Moved",
};

/** Days off change streaks everywhere, so everything is read again. */
export function useDaysChanged() {
  const client = useQueryClient();
  return () => client.invalidateQueries({ queryKey: ["user"] });
}

function describe(off: DayOff) {
  const when =
    off.from === off.to
      ? formatShortDay(off.from)
      : `${formatShortDay(off.from)} – ${formatShortDay(off.to)}`;
  const who = off.journey_name ?? "Everything";
  return off.moved_from
    ? `${who}: moved from ${formatShortDay(off.moved_from)} to ${when}`
    : `${who}: ${KINDS[off.kind]?.toLowerCase()} on ${when}`;
}

/** Days off coming up, and a form for planning more. */
export function DaysOff({ view, shop }: { view: TodayView; shop: boolean }) {
  const changed = useDaysChanged();
  const removeKey = useOperationKey();
  const [open, setOpen] = useState(false);
  const remove = useMutation({
    mutationFn: (off: DayOff) => {
      // A move is undone by naming the day it came from.
      const query = {
        from: off.moved_from ?? off.from,
        to: off.moved_from ?? off.to,
        ...(off.journey_id ? { journey_id: off.journey_id } : {}),
      };
      return ensureOk(
        api.DELETE("/api/v1/day-exceptions", {
          params: { query, header: idempotent(removeKey.keyFor(query)) },
        }),
      );
    },
    onSuccess: () => {
      removeKey.done();
      changed();
    },
    networkMode: "always",
  });

  return (
    <section aria-label="Days off" className="flex flex-col items-start gap-2">
      <div className="flex flex-wrap items-center gap-2">
        {!open && (
          <Button variant="ghost" className="rounded-full" onClick={() => setOpen(true)}>
            <CalendarOff />
            Days off
          </Button>
        )}
        <ul className="contents">
          {view.upcoming.map((off) => (
            <li
              key={`${off.journey_id} ${off.kind} ${off.from}`}
              className="flex items-center gap-1 rounded-full bg-sunken py-0.5 pr-1 pl-3 text-xs"
            >
              <span>{describe(off)}</span>
              <button
                type="button"
                aria-label={`Remove ${describe(off)}`}
                title={off.moved_from ? "Undo" : "Remove"}
                disabled={remove.isPending}
                onClick={() => remove.mutate(off)}
                className="grid size-6 cursor-default place-items-center rounded-full hover:bg-surface focus-visible:outline-2 focus-visible:outline-primary"
              >
                <X className="size-3.5" />
              </button>
            </li>
          ))}
        </ul>
      </div>
      <ErrorNote error={remove.error} />
      {open && <DaysOffForm view={view} shop={shop} onDone={() => setOpen(false)} />}
    </section>
  );
}

function DaysOffForm({
  view,
  shop,
  onDone,
}: {
  view: TodayView;
  shop: boolean;
  onDone: () => void;
}) {
  const id = useId();
  const [from, setFrom] = useState(view.date);
  const [to, setTo] = useState(view.date);
  const [kind, setKind] = useState("rest");
  const [journey, setJourney] = useState("");
  const changed = useDaysChanged();
  const operation = useOperationKey();
  const { breaks_left, most_days } = view.allowance;

  const save = useMutation({
    mutationFn: () => {
      const body = { from, to, kind, journey_id: journey || null };
      return ensureOk(
        api.POST("/api/v1/day-exceptions", {
          params: { header: idempotent(operation.keyFor(body)) },
          body,
        }),
      );
    },
    onSuccess: () => {
      operation.done();
      changed();
      onDone();
    },
    networkMode: "always",
  });

  function submit(event: FormEvent) {
    event.preventDefault();
    save.mutate();
  }

  return (
    <form
      aria-label="Plan days off"
      className="flex flex-col gap-3 rounded-card border border-border p-3"
      onSubmit={submit}
    >
      <p className="flex flex-wrap items-center gap-2 text-xs">
        <span className="rounded-full bg-sunken px-2 py-0.5">
          {breaks_left > 0
            ? `${plural(breaks_left, "break")} left this month`
            : "Break used this month"}
        </span>
        <span className="rounded-full bg-sunken px-2 py-0.5">Up to {most_days} days</span>
        {shop && (
          <Link to="/insights/shop" className="rounded-control text-primary hover:underline">
            Get more in the shop
          </Link>
        )}
      </p>
      <div className="flex flex-wrap items-end gap-2">
        <div className="flex flex-col gap-1">
          <label htmlFor={`${id}-from`} className="text-muted text-xs">
            From
          </label>
          <Input
            id={`${id}-from`}
            type="date"
            required
            min={view.date}
            max={addDays(view.date, 365)}
            value={from}
            onChange={(event) => {
              setFrom(event.target.value);
              if (to < event.target.value) setTo(event.target.value);
            }}
          />
        </div>
        <div className="flex flex-col gap-1">
          <label htmlFor={`${id}-to`} className="text-muted text-xs">
            To
          </label>
          <Input
            id={`${id}-to`}
            type="date"
            required
            min={from}
            max={addDays(from, most_days - 1)}
            value={to}
            onChange={(event) => setTo(event.target.value)}
          />
        </div>
        <div className="flex flex-col gap-1">
          <label htmlFor={`${id}-why`} className="text-muted text-xs">
            Why
          </label>
          <Select id={`${id}-why`} value={kind} onChange={(event) => setKind(event.target.value)}>
            <option value="rest">Rest</option>
            <option value="vacation">Vacation</option>
            <option value="sick">Sick</option>
          </Select>
        </div>
        <div className="flex flex-col gap-1">
          <label htmlFor={`${id}-for`} className="text-muted text-xs">
            For
          </label>
          <Select
            id={`${id}-for`}
            value={journey}
            onChange={(event) => setJourney(event.target.value)}
          >
            <option value="">Everything</option>
            {view.items.map(({ journey }) => (
              <option key={journey.id} value={journey.id}>
                {journey.name}
              </option>
            ))}
          </Select>
        </div>
      </div>
      <ErrorNote error={save.error} />
      <div className="flex gap-2">
        <Button type="submit" disabled={save.isPending}>
          Save
        </Button>
        <Button variant="secondary" onClick={onDone}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
