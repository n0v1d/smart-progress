import type { FocusSession } from "@momentum/shared-types";
import { Button, cn, Input, Select } from "@momentum/ui";
import { Check, Coffee, Pause, Pencil, Play, SlidersHorizontal, Sun, Timer } from "lucide-react";
import { type FormEvent, useId, useState } from "react";
import { useSearchParams } from "react-router";
import { ConfirmButton, ErrorNote } from "../../components";
import { api, dataFrom, ensureOk } from "../../lib/api";
import { idempotent } from "../../lib/operation";
import { Loading } from "../daily/Loading";
import { accentStyle } from "../journeys/catalog";
import { formatDay, formatMinutes } from "../journeys/format";
import { useJourneys } from "../journeys/queries";
import { useTasks } from "../projects/queries";
import { Chip, IconButton } from "../ui/bits";
import { Ring } from "../ui/Ring";
import {
  elapsedNow,
  formatClock,
  useCurrentFocus,
  useFocusChange,
  useFocusList,
  useNow,
} from "./queries";
import { endBreak, lengths, startBreak, useLengths, useRest } from "./settings";

const MODES = [
  { id: "pomodoro", label: "Pomodoro" },
  { id: "countdown", label: "Countdown" },
  { id: "stopwatch", label: "Stopwatch" },
] as const;

const duration = (seconds: number) => formatMinutes(Math.floor(seconds / 60));

export function FocusPage() {
  const current = useCurrentFocus();
  const session = current.data?.session;
  const pause = useRest();

  return (
    <>
      <h1 className="sr-only">Focus</h1>
      <Loading query={current} />
      {current.data && (
        <div className="flex flex-col gap-8">
          {session ? (
            <Running key={session.id} session={session} fetchedAt={current.dataUpdatedAt} />
          ) : pause.running ? (
            <Break endsAt={pause.running.endsAt} />
          ) : (
            <>
              {pause.offer && (
                <div className="tile rise flex items-center gap-3 p-4">
                  <Coffee className="size-5 text-primary" />
                  <p className="flex-1 font-medium">Pomodoro done</p>
                  <Button onClick={() => startBreak(pause.offer ?? 5)}>
                    Start {pause.offer} minute break
                  </Button>
                  <Button variant="ghost" onClick={endBreak}>
                    Skip
                  </Button>
                </div>
              )}
              <Start />
              <Lengths />
            </>
          )}
          <Sessions />
        </div>
      )}
    </>
  );
}

function Big({ percent, children }: { percent: number; children: string }) {
  return (
    <Ring label="Time on the timer" percent={percent} size={264} stroke={14}>
      <p role="timer" className="font-semibold text-6xl tabular-nums">
        {children}
      </p>
    </Ring>
  );
}

const share = (part: number, whole: number) => Math.min(100, Math.floor((part * 100) / whole));

function Break({ endsAt }: { endsAt: number }) {
  const now = useNow(true);
  const [length] = useState(() => Math.max(1, Math.round((endsAt - Date.now()) / 1000)));
  const left = Math.round((endsAt - now) / 1000);
  return (
    <section aria-label="Break" className="rise flex flex-col items-center gap-4">
      <p className="flex items-center gap-1.5 text-muted">
        <Coffee className="size-4" />
        Break
      </p>
      <Big percent={share(length - left, length)}>{formatClock(left)}</Big>
      <Button variant="secondary" className="rounded-full" onClick={endBreak}>
        End break
      </Button>
    </section>
  );
}

function Running({ session, fetchedAt }: { session: FocusSession; fetchedAt: number }) {
  const [note, setNote] = useState(session.note);
  const now = useNow(session.state === "running");
  const elapsed = elapsedNow(session, fetchedAt, now);
  const paused = session.state === "paused";
  const path = { id: session.id };

  const toggle = useFocusChange((action: "pause" | "resume", key) => {
    const options = { params: { path, header: idempotent(key) } };
    return dataFrom(
      action === "pause"
        ? api.POST("/api/v1/focus-sessions/{id}/pause", options)
        : api.POST("/api/v1/focus-sessions/{id}/resume", options),
    );
  });
  const stop = useFocusChange((text: string, key) =>
    dataFrom(
      api.POST("/api/v1/focus-sessions/{id}/stop", {
        params: { path, header: idempotent(key) },
        body: { note: text },
      }),
    ),
  );
  const discard = useFocusChange((id: string, key) =>
    ensureOk(
      api.DELETE("/api/v1/focus-sessions/{id}", {
        params: { path: { id }, header: idempotent(key) },
      }),
    ),
  );

  return (
    <section aria-label="Current session" className="rise flex flex-col items-center gap-4">
      <p className="text-muted">
        {[session.journey_name ?? "No journey", session.task_title, paused && "Paused"]
          .filter(Boolean)
          .join(" · ")}
      </p>
      <Big percent={session.planned_s ? share(elapsed, session.planned_s) : 100}>
        {formatClock(session.planned_s ? session.planned_s - elapsed : elapsed)}
      </Big>
      <Input
        aria-label="Session note"
        placeholder="What are you working on?"
        className="max-w-sm rounded-full text-center"
        maxLength={2000}
        value={note}
        onChange={(event) => setNote(event.target.value)}
      />
      <div className="flex items-center gap-3">
        <IconButton
          label={paused ? "Resume" : "Pause"}
          className="size-14"
          disabled={toggle.isPending}
          onClick={() => toggle.mutate(paused ? "resume" : "pause")}
        >
          {paused ? <Play /> : <Pause />}
        </IconButton>
        <IconButton
          variant="primary"
          label="Finish"
          className="size-16"
          disabled={stop.isPending}
          onClick={() => stop.mutate(note)}
        >
          <Check />
        </IconButton>
      </div>
      <ConfirmButton
        variant="ghost"
        label="Discard"
        title="Discard this session?"
        detail="Its time is not recorded anywhere."
        confirmLabel="Discard session"
        busy={discard.isPending}
        error={discard.error}
        onConfirm={() => discard.mutate(session.id)}
      />
      <ErrorNote error={stop.error ?? toggle.error} />
    </section>
  );
}

function Start() {
  const [params] = useSearchParams();
  const [mode, setMode] = useState<(typeof MODES)[number]["id"]>("pomodoro");
  const [journeyId, setJourneyId] = useState(params.get("journey") ?? "");
  const [taskId, setTaskId] = useState("");
  const [minutes, setMinutes] = useState("45");
  const saved = useLengths();
  const journeys = useJourneys();
  const id = useId();

  const start = useFocusChange(
    (
      body: {
        journey_id: string | null;
        task_id: string | null;
        mode: string;
        planned_minutes: number | null;
      },
      key,
    ) =>
      dataFrom(api.POST("/api/v1/focus-sessions", { params: { header: idempotent(key) }, body })),
  );

  function submit(event: FormEvent) {
    event.preventDefault();
    endBreak();
    start.mutate({
      journey_id: journeyId || null,
      task_id: taskId || null,
      mode,
      planned_minutes:
        mode === "stopwatch" ? null : mode === "pomodoro" ? saved.focus : Number(minutes),
    });
  }

  const active = (journeys.data ?? []).filter(
    (journey) => journey.status === "active" || journey.id === journeyId,
  );
  const pick = (next: string) => {
    setJourneyId(next);
    setTaskId("");
  };
  const length = mode === "pomodoro" ? saved.focus : Number(minutes) || 0;

  return (
    <form className="rise flex flex-col items-center gap-5" onSubmit={submit}>
      <fieldset className="flex gap-1 rounded-full bg-sunken p-1">
        <legend className="sr-only">Kind of timer</legend>
        {MODES.map((option) => (
          <button
            key={option.id}
            type="button"
            aria-pressed={mode === option.id}
            className={cn(
              "cursor-default rounded-full px-4 py-1.5 font-medium transition-colors focus-visible:outline-2 focus-visible:outline-primary",
              mode === option.id ? "bg-surface shadow-sm" : "text-muted hover:text-text",
            )}
            onClick={() => setMode(option.id)}
          >
            {option.label}
          </button>
        ))}
      </fieldset>
      <Big percent={mode === "stopwatch" ? 0 : 100}>
        {formatClock(mode === "stopwatch" ? 0 : 60 * length)}
      </Big>
      {mode === "countdown" && (
        <label htmlFor={`${id}-minutes`} className="flex items-center gap-2">
          Minutes
          <Input
            id={`${id}-minutes`}
            type="number"
            min={1}
            max={720}
            className="w-24"
            value={minutes}
            onChange={(event) => setMinutes(event.target.value)}
          />
        </label>
      )}
      <fieldset className="flex max-w-xl flex-wrap justify-center gap-2">
        <legend className="sr-only">Journey</legend>
        {[{ id: "", name: "No journey", accent: "" }, ...active].map((journey) => (
          <label
            key={journey.id}
            style={journey.accent ? accentStyle(journey.accent) : undefined}
            className="flex cursor-default items-center gap-2 rounded-full border border-border bg-surface px-3 py-1.5 transition hover:-translate-y-0.5 has-checked:border-(--accent,var(--primary)) has-checked:bg-sunken has-checked:font-semibold has-focus-visible:outline-2 has-focus-visible:outline-primary"
          >
            <input
              type="radio"
              name={`${id}-journey`}
              className="sr-only"
              checked={journeyId === journey.id}
              onChange={() => pick(journey.id)}
            />
            <span aria-hidden className="size-2 rounded-full bg-(--accent,var(--muted))" />
            {journey.name}
          </label>
        ))}
      </fieldset>
      {journeyId && <TaskPicker journeyId={journeyId} value={taskId} onChange={setTaskId} />}
      <ErrorNote error={start.error} />
      <Button
        type="submit"
        aria-label="Start focusing"
        title="Start focusing"
        className="size-16 rounded-full p-0 shadow-lg [&_svg]:size-7"
        disabled={start.isPending}
      >
        <Play />
      </Button>
    </form>
  );
}

function TaskPicker({
  journeyId,
  value,
  onChange,
}: {
  journeyId: string;
  value: string;
  onChange: (id: string) => void;
}) {
  const tasks = useTasks(journeyId);
  const open = (tasks.data?.items ?? []).filter((task) => !task.done);
  if (open.length === 0) return null;
  return (
    <Select
      aria-label="Task"
      className="max-w-sm"
      value={value}
      onChange={(event) => onChange(event.target.value)}
    >
      <option value="">No particular task</option>
      {open.map((task) => (
        <option key={task.id} value={task.id}>
          {task.title}
        </option>
      ))}
    </Select>
  );
}

function Lengths() {
  const saved = useLengths();
  const id = useId();
  const fields = [
    { key: "focus", label: "Pomodoro (minutes)", max: 180 },
    { key: "short", label: "Short break", max: 60 },
    { key: "long", label: "Long break", max: 120 },
    { key: "every", label: "Long break every", max: 12 },
  ] as const;
  return (
    <details className="self-center">
      <summary className="flex cursor-default list-none items-center gap-1.5 text-muted hover:text-text">
        <SlidersHorizontal className="size-4" />
        Timer lengths
      </summary>
      <div className="mt-2 flex flex-wrap gap-3">
        {fields.map(({ key, label, max }) => (
          <label key={key} htmlFor={`${id}-${key}`} className="flex flex-col gap-1">
            {label}
            <Input
              id={`${id}-${key}`}
              type="number"
              min={1}
              max={max}
              className="w-28"
              value={saved[key]}
              onChange={(event) => {
                const value = Math.round(Number(event.target.value));
                if (value >= 1 && value <= max) lengths.set({ ...saved, [key]: value });
              }}
            />
          </label>
        ))}
      </div>
    </details>
  );
}

function Sessions() {
  const list = useFocusList();
  if (!list.data) return <Loading query={list} />;
  if (list.data.items.length === 0) return null;
  return (
    <section aria-label="Sessions" className="flex flex-col gap-2">
      <div className="flex items-center gap-2">
        <h2 className="mr-auto font-semibold text-muted text-xs uppercase tracking-wide">
          Sessions
        </h2>
        <Chip
          icon={Sun}
          value={duration(list.data.today_s)}
          label={`${duration(list.data.today_s)} today`}
        />
        <Chip
          icon={Timer}
          value={duration(list.data.total_s)}
          label={`${duration(list.data.total_s)} in all`}
        />
      </div>
      <ul className="tile divide-y divide-border px-4">
        {list.data.items.map((session) => (
          <SessionRow key={session.id} session={session} />
        ))}
      </ul>
    </section>
  );
}

function SessionRow({ session }: { session: FocusSession }) {
  const [editing, setEditing] = useState(false);
  const facts = [
    session.local_date && formatDay(session.local_date),
    session.task_title,
    session.note,
  ].filter(Boolean);
  return (
    <li className="flex flex-col gap-2 py-2">
      <div className="flex items-center gap-3">
        <div className="min-w-0 flex-1">
          <p className="truncate">{session.journey_name ?? "No journey"}</p>
          <p className="select-text truncate text-muted text-xs">{facts.join(" · ")}</p>
        </div>
        <span className="font-semibold tabular-nums">{duration(session.elapsed_s)}</span>
        <IconButton
          variant="ghost"
          aria-expanded={editing}
          label={`Correct the session of ${duration(session.elapsed_s)}`}
          onClick={() => setEditing(!editing)}
        >
          <Pencil />
        </IconButton>
      </div>
      {editing && <Correct session={session} onDone={() => setEditing(false)} />}
    </li>
  );
}

function Correct({ session, onDone }: { session: FocusSession; onDone: () => void }) {
  const [minutes, setMinutes] = useState(String(Math.floor(session.elapsed_s / 60)));
  const [note, setNote] = useState(session.note);
  const [revision] = useState(session.revision);
  const path = { id: session.id };
  const id = useId();
  const save = useFocusChange(
    (body: { base_revision: number; minutes: number; note: string }, key) =>
      dataFrom(
        api.PUT("/api/v1/focus-sessions/{id}", {
          params: { path, header: idempotent(key) },
          body,
        }),
      ),
  );
  const remove = useFocusChange((sessionId: string, key) =>
    ensureOk(
      api.DELETE("/api/v1/focus-sessions/{id}", {
        params: { path: { id: sessionId }, header: idempotent(key) },
      }),
    ),
  );

  function submit(event: FormEvent) {
    event.preventDefault();
    save.mutate(
      { base_revision: revision, minutes: Math.round(Number(minutes)), note },
      { onSuccess: onDone },
    );
  }

  return (
    <div className="flex flex-col items-start gap-2">
      <form className="flex w-full flex-wrap items-center gap-2" onSubmit={submit}>
        <label htmlFor={`${id}-minutes`}>Minutes</label>
        <Input
          id={`${id}-minutes`}
          type="number"
          min={0}
          max={720}
          className="w-24"
          value={minutes}
          onChange={(event) => setMinutes(event.target.value)}
        />
        <Input
          aria-label="Note"
          placeholder="Note"
          className="min-w-40 flex-1"
          maxLength={2000}
          value={note}
          onChange={(event) => setNote(event.target.value)}
        />
        <Button type="submit" disabled={save.isPending || minutes === ""}>
          Save
        </Button>
      </form>
      <ErrorNote error={save.error} />
      <ConfirmButton
        variant="ghost"
        label="Delete session"
        title="Delete this session?"
        detail="Any progress it added is taken back."
        confirmLabel="Delete"
        busy={remove.isPending}
        error={remove.error}
        onConfirm={() => remove.mutate(session.id)}
      />
    </div>
  );
}
