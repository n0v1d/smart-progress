import { Button, Input } from "@momentum/ui";
import { ListChecks, Plus, X } from "lucide-react";
import { useRef } from "react";

/** Write down several tasks at once. Enter starts the next one. */
export function TaskList({
  tasks,
  onChange,
}: {
  tasks: string[];
  onChange: (tasks: string[]) => void;
}) {
  const list = useRef<HTMLOListElement>(null);
  /* Rows have no identity of their own; a counter keeps focus where it was. */
  const keys = useRef<number[]>([]);
  const next = useRef(0);
  while (keys.current.length < tasks.length) keys.current.push(next.current++);

  function add() {
    onChange([...tasks, ""]);
    requestAnimationFrame(() =>
      list.current?.querySelector<HTMLInputElement>("li:last-child input")?.focus(),
    );
  }
  function remove(index: number) {
    keys.current.splice(index, 1);
    onChange(tasks.filter((_, i) => i !== index));
  }

  return (
    <fieldset className="tile flex flex-col items-start gap-2 p-4">
      <legend className="sr-only">Tasks</legend>
      <p className="flex items-center gap-2 font-semibold">
        <ListChecks aria-hidden className="size-4 text-primary" />
        Tasks
      </p>
      <ol ref={list} className="flex w-full flex-col gap-2">
        {tasks.map((task, index) => (
          <li key={keys.current[index]} className="rise flex items-center gap-2">
            <span aria-hidden className="w-6 text-right text-muted text-xs tabular-nums">
              {index + 1}
            </span>
            <Input
              aria-label={`Task ${index + 1}`}
              className="flex-1"
              maxLength={200}
              value={task}
              onChange={(event) =>
                onChange(tasks.map((t, i) => (i === index ? event.target.value : t)))
              }
              onKeyDown={(event) => {
                if (event.key !== "Enter") return;
                event.preventDefault();
                if (task.trim() && tasks.length < 50) add();
              }}
            />
            {tasks.length > 1 && (
              <button
                type="button"
                aria-label={`Remove task ${index + 1}`}
                title="Remove"
                onClick={() => remove(index)}
                className="grid size-7 cursor-default place-items-center rounded-full text-muted hover:bg-sunken focus-visible:outline-2 focus-visible:outline-primary"
              >
                <X className="size-3.5" />
              </button>
            )}
          </li>
        ))}
      </ol>
      <Button variant="ghost" disabled={tasks.length >= 50} onClick={add}>
        <Plus />
        Add task
      </Button>
    </fieldset>
  );
}
