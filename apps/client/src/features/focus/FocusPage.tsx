import type { FocusSession } from "@momentum/shared-types";
import { Button, cn, Input, Select } from "@momentum/ui";
import { type FormEvent, useId, useState } from "react";
import { useSearchParams } from "react-router";
import { ConfirmButton, ErrorNote } from "../../components";
import { api, dataFrom, ensureOk } from "../../lib/api";
import { idempotent } from "../../lib/operation";
import { Loading } from "../daily/Loading";
import { formatDay, formatMinutes } from "../journeys/format";
import { useJourneys } from "../journeys/queries";
import { useTasks } from "../projects/queries";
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
      <h1 className="mb-6 font-semibold text-xl">Focus</h1>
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
                <div className="flex items-center gap-3 rounded-card border border-border bg-surface p-4">
                  <p className="flex-1">That pomodoro is done. Take a break?</p>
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

function Big({ children }: { children: string }) {
  return (
    <p role="timer" className="font-semibold text-6xl tabular-nums">
      {children}
    </p>
  );
}

function Break({ endsAt }: { endsAt: number }) {
  const now = useNow(true);
  return (
    <section aria-label="Break" className="flex flex-col items-start gap-3">
      <p className="text-muted">Break</p>
      <Big>{formatClock(Math.round((endsAt - now) / 1000))}</Big>
      <Button variant="secondary" onClick={endBreak}>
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
    <section aria-label="Current session" className="flex flex-col items-start gap-3">
      <p className="text-muted">
        {[session.journey_name ?? "No journey", session.task_title, paused && "Paused"]
          .filter(Boolean)
          .join(" · ")}
      </p>
      <Big>{formatClock(session.planned_s ? session.planned_s - elapsed : elapsed)}</Big>
      <Input
        aria-label="Session note"
        placeholder="What are you working on?"
        maxLength={2000}
        value={note}
        onChange={(event) => setNote(event.target.value)}
      />
      <div className="flex gap-2">
        <Button disabled={stop.isPending} onClick={() => stop.mutate(note)}>
          Finish
        </Button>
        <Button
          variant="secondary"
          disabled={toggle.isPending}
          onClick={() => toggle.mutate(paused ? "resume" : "pause")}
        >
          {paused ? "Resume" : "Pause"}
        </Button>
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
      </div>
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

  return (
    <form className="flex flex-col items-start gap-3" onSubmit={submit}>
      <fieldset className="flex gap-1">
        <legend className="sr-only">Kind of timer</legend>
        {MODES.map((option) => (
          <Button
            key={option.id}
            variant={mode === option.id ? "secondary" : "ghost"}
            aria-pressed={mode === option.id}
            className={cn(mode === option.id && "font-semibold")}
            onClick={() => setMode(option.id)}
          >
            {option.label}
          </Button>
        ))}
      </fieldset>
      <Big>
        {formatClock(
          mode === "stopwatch"
            ? 0
            : 60 * (mode === "pomodoro" ? saved.focus : Number(minutes) || 0),
        )}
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
      <Select
        aria-label="Journey"
        value={journeyId}
        onChange={(event) => {
          setJourneyId(event.target.value);
          setTaskId("");
        }}
      >
        <option value="">No journey</option>
        {(journeys.data ?? [])
          .filter((journey) => journey.status === "active" || journey.id === journeyId)
          .map((journey) => (
            <option key={journey.id} value={journey.id}>
              {journey.name}
            </option>
          ))}
      </Select>
      {journeyId && <TaskPicker journeyId={journeyId} value={taskId} onChange={setTaskId} />}
      <ErrorNote error={start.error} />
      <Button type="submit" disabled={start.isPending}>
        Start focusing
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
    <Select aria-label="Task" value={value} onChange={(event) => onChange(event.target.value)}>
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
    <details>
      <summary className="cursor-default text-muted">Timer lengths</summary>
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
  return (
    <section aria-label="Sessions" className="flex flex-col gap-2">
      <h2 className="font-semibold">Sessions</h2>
      <Loading query={list} />
      {list.data && (
        <>
          <p className="text-muted">
            {duration(list.data.today_s)} today · {duration(list.data.total_s)} in all
          </p>
          <ul className="flex flex-col divide-y divide-border">
            {list.data.items.map((session) => (
              <SessionRow key={session.id} session={session} />
            ))}
          </ul>
        </>
      )}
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
        <span className="tabular-nums">{duration(session.elapsed_s)}</span>
        <Button
          variant="ghost"
          aria-expanded={editing}
          aria-label={`Correct the session of ${duration(session.elapsed_s)}`}
          onClick={() => setEditing(!editing)}
        >
          Correct
        </Button>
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
