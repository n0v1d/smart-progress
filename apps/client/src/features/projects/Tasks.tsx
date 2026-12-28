import type { Journey, Task, TaskFields } from "@momentum/shared-types";
import { Button, cn, Input, Select } from "@momentum/ui";
import { type FormEvent, useId, useState } from "react";
import { ConfirmButton, ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { idempotent } from "../../lib/operation";
import { Loading } from "../daily/Loading";
import { formatDay } from "../journeys/format";
import { tasksKey, useListChange, useTasks } from "./queries";

export function Tasks({ journey }: { journey: Journey }) {
  const tasks = useTasks(journey.id);
  return (
    <>
      <Loading query={tasks} />
      {tasks.data && <TaskTree journey={journey} tasks={tasks.data.items} />}
    </>
  );
}

function TaskTree({ journey, tasks }: { journey: Journey; tasks: Task[] }) {
  const top = tasks.filter((task) => !task.parent_id);
  return (
    <div className="flex flex-col gap-2">
      {tasks.length === 0 && (
        <p className="text-muted">Break the work into steps and tick them off.</p>
      )}
      <ul className="flex flex-col gap-1">
        {top.map((task) => (
          <li key={task.id}>
            <Row journey={journey} task={task} tasks={tasks} />
            <ul className="flex flex-col gap-1 pl-6">
              {tasks
                .filter((sub) => sub.parent_id === task.id)
                .map((sub) => (
                  <li key={sub.id}>
                    <Row journey={journey} task={sub} tasks={tasks} />
                  </li>
                ))}
            </ul>
          </li>
        ))}
      </ul>
      <AddTask journeyId={journey.id} />
    </div>
  );
}

function Row({ journey, task, tasks }: { journey: Journey; task: Task; tasks: Task[] }) {
  const [panel, setPanel] = useState<"edit" | "subtask">();
  const toggle = (name: "edit" | "subtask") => setPanel(panel === name ? undefined : name);
  const tick = useListChange(tasksKey(journey.id), (done: boolean, key) =>
    dataFrom(
      api.POST("/api/v1/tasks/{id}/completion", {
        params: { path: { id: task.id }, header: idempotent(key) },
        body: { done },
      }),
    ),
  );
  const remove = useListChange(tasksKey(journey.id), (id: string, key) =>
    dataFrom(
      api.DELETE("/api/v1/tasks/{id}", {
        params: { path: { id }, header: idempotent(key) },
      }),
    ),
  );

  const blocked = !task.done && task.blocked_by.length > 0;
  const waiting = tasks.filter((other) => task.blocked_by.includes(other.id));
  const facts = [
    task.priority !== "normal" && `${task.priority === "high" ? "High" : "Low"} priority`,
    task.due_date && `Due ${formatDay(task.due_date)}`,
    task.weight > 1 && !task.has_subtasks && `Weight ${task.weight}`,
    blocked && `Waiting for ${waiting.map((other) => other.title).join(", ")}`,
  ].filter(Boolean);

  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center gap-2">
        <input
          type="checkbox"
          aria-label={`Done: ${task.title}`}
          checked={task.done}
          disabled={task.has_subtasks || blocked || tick.isPending}
          onChange={() => tick.mutate(!task.done)}
        />
        <div className="min-w-0 flex-1">
          <p className={cn("select-text", task.done && "text-muted line-through")}>{task.title}</p>
          {facts.length > 0 && <p className="text-muted text-xs">{facts.join(" · ")}</p>}
        </div>
        {!task.parent_id && !(task.done && !task.has_subtasks) && (
          <Button
            variant="ghost"
            aria-label={`Add a subtask to ${task.title}`}
            aria-expanded={panel === "subtask"}
            onClick={() => toggle("subtask")}
          >
            Split
          </Button>
        )}
        <Button
          variant="ghost"
          aria-label={`Edit ${task.title}`}
          aria-expanded={panel === "edit"}
          onClick={() => toggle("edit")}
        >
          Edit
        </Button>
      </div>
      <ErrorNote error={tick.error} />
      {panel === "subtask" && <AddTask journeyId={journey.id} parentId={task.id} />}
      {panel === "edit" && (
        <div className="flex flex-col items-start gap-2 pl-6">
          <EditTask
            journeyId={journey.id}
            task={task}
            tasks={tasks}
            onDone={() => setPanel(undefined)}
          />
          <ConfirmButton
            variant="ghost"
            label="Delete task"
            title={`Delete ${task.title}?`}
            detail="Its subtasks go with it, and finished work on them no longer counts."
            confirmLabel="Delete"
            busy={remove.isPending}
            error={remove.error}
            onConfirm={() => remove.mutate(task.id)}
          />
        </div>
      )}
    </div>
  );
}

function AddTask({ journeyId, parentId }: { journeyId: string; parentId?: string }) {
  const [title, setTitle] = useState("");
  const [before, setBefore] = useState(false);
  const add = useListChange(
    tasksKey(journeyId),
    (body: { parent_id: string | null; done_before: boolean; task: TaskFields }, key) =>
      dataFrom(
        api.POST("/api/v1/journeys/{id}/tasks", {
          params: { path: { id: journeyId }, header: idempotent(key) },
          body,
        }),
      ),
  );

  function submit(event: FormEvent) {
    event.preventDefault();
    if (!title.trim()) return;
    add.mutate(
      {
        parent_id: parentId ?? null,
        done_before: before,
        task: { title: title.trim(), priority: "normal", weight: 1, due_date: null, needs: [] },
      },
      {
        onSuccess: () => {
          setTitle("");
          setBefore(false);
        },
      },
    );
  }

  return (
    <form className="flex flex-col gap-1" onSubmit={submit}>
      <div className="flex flex-wrap items-center gap-2">
        <Input
          aria-label={parentId ? "New subtask" : "New task"}
          placeholder={parentId ? "New subtask" : "New task"}
          className="min-w-40 flex-1"
          maxLength={200}
          value={title}
          onChange={(event) => setTitle(event.target.value)}
        />
        <label className="flex items-center gap-1.5 text-muted">
          <input type="checkbox" checked={before} onChange={() => setBefore(!before)} />
          Already done
        </label>
        <Button type="submit" variant="secondary" disabled={add.isPending || !title.trim()}>
          Add
        </Button>
      </div>
      <ErrorNote error={add.error} />
    </form>
  );
}

function EditTask({
  journeyId,
  task,
  tasks,
  onDone,
}: {
  journeyId: string;
  task: Task;
  tasks: Task[];
  onDone: () => void;
}) {
  const [fields, setFields] = useState<TaskFields>({
    title: task.title,
    priority: task.priority,
    weight: task.weight,
    due_date: task.due_date ?? null,
    needs: task.needs,
  });
  const id = useId();
  /* What the user was looking at when they started editing. */
  const [revision] = useState(task.revision);
  const save = useListChange(
    tasksKey(journeyId),
    (body: { base_revision: number; task: TaskFields }, key) =>
      dataFrom(
        api.PUT("/api/v1/tasks/{id}", {
          params: { path: { id: task.id }, header: idempotent(key) },
          body,
        }),
      ),
  );
  const set = (change: Partial<TaskFields>) => setFields({ ...fields, ...change });
  const needs = fields.needs ?? [];
  const others = tasks.filter((other) => other.id !== task.id && other.id !== task.parent_id);

  function submit(event: FormEvent) {
    event.preventDefault();
    save.mutate({ base_revision: revision, task: fields }, { onSuccess: onDone });
  }

  return (
    <form className="flex w-full flex-col gap-2" onSubmit={submit}>
      <Input
        aria-label="Title"
        maxLength={200}
        value={fields.title}
        onChange={(event) => set({ title: event.target.value })}
      />
      <div className="flex flex-wrap items-center gap-2">
        <Select
          aria-label="Priority"
          className="w-32"
          value={fields.priority}
          onChange={(event) => set({ priority: event.target.value })}
        >
          <option value="high">High</option>
          <option value="normal">Normal</option>
          <option value="low">Low</option>
        </Select>
        <label htmlFor={`${id}-weight`}>Weight</label>
        <Input
          id={`${id}-weight`}
          type="number"
          min={1}
          max={100}
          className="w-20"
          value={fields.weight}
          onChange={(event) => set({ weight: Number(event.target.value) })}
        />
        <Input
          type="date"
          aria-label="Due date"
          className="w-38"
          value={fields.due_date ?? ""}
          onChange={(event) => set({ due_date: event.target.value || null })}
        />
      </div>
      {others.length > 0 && (
        <fieldset className="flex flex-col gap-1">
          <legend className="text-muted text-xs">Finish these first</legend>
          {others.map((other) => (
            <label key={other.id} className="flex items-center gap-1.5">
              <input
                type="checkbox"
                checked={needs.includes(other.id)}
                onChange={() =>
                  set({
                    needs: needs.includes(other.id)
                      ? needs.filter((id) => id !== other.id)
                      : [...needs, other.id],
                  })
                }
              />
              {other.title}
            </label>
          ))}
        </fieldset>
      )}
      <ErrorNote error={save.error} />
      <Button type="submit" className="self-start" disabled={save.isPending}>
        Save task
      </Button>
    </form>
  );
}
