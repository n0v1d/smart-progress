import { zodResolver } from "@hookform/resolvers/zod";
import {
  type Idea,
  type Journey,
  type JourneyInput,
  journeySchema,
  METHODS,
  type Method,
  type User,
  type JourneyForm as Values,
} from "@momentum/shared-types";
import { Button, Field, Input, Select } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { type ComponentProps, type ReactNode, useRef, useState } from "react";
import { useFieldArray, useForm } from "react-hook-form";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { shrinkImage } from "../../lib/image";
import { idempotent, useOperationKey } from "../../lib/operation";
import { DAY, PILL, TILE } from "../ui/toggles";
import { CoverImage } from "./CoverImage";
import { ACCENTS, accentStyle, ICONS, METHOD_LABELS } from "./catalog";
import { hoursToMinutes, minutesToHours } from "./format";
import { useCategories, useRefresh } from "./queries";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/* Which number fields each way of measuring has. */
const TYPES_A_UNIT: Method[] = ["count", "pages", "custom", "habit"];
const asksStart = (method: Method) => !["habit", "tasks", "milestones"].includes(method);
const asksTotal = (method: Method) => asksStart(method) && method !== "percentage";

const DEFAULT_UNITS: Record<Method, string> = {
  count: "videos",
  pages: "pages",
  time: "minutes",
  habit: "times",
  percentage: "%",
  custom: "",
  tasks: "tasks",
  milestones: "%",
};

function startingValues(user: User, journey: Journey | undefined, idea: Idea | undefined): Values {
  const metric = journey?.metric;
  const plan = journey?.schedule;
  const method = (metric?.method ?? "count") as Method;
  const amountIn = (value: string | null | undefined) =>
    value && method === "time" ? minutesToHours(value) : (value ?? "");
  const bits = plan?.weekdays ?? user.working_days;
  return {
    method,
    status: "active",
    name: journey?.name ?? idea?.name ?? "",
    unitLabel: metric?.unit_label ?? "",
    start: amountIn(metric?.start_value),
    target: amountIn(metric?.target_value),
    planMode: plan?.mode === "times_per_week" ? "times_per_week" : "weekdays",
    days: DAYS.flatMap((_, index) => (bits & (1 << index) ? [String(index + 1)] : [])),
    timesPerWeek: String(plan?.times_per_week ?? 3),
    fullTarget: plan?.full_target ?? "",
    minTarget: plan?.min_target ?? "",
    weeklyTarget: plan?.weekly_target ?? "",
    description: journey?.description ?? idea?.description ?? "",
    motivation: journey?.motivation ?? "",
    nextAction: journey?.next_action ?? "",
    category: journey?.category ?? idea?.category ?? "",
    priority: (journey?.priority ?? idea?.priority ?? "normal") as Values["priority"],
    icon: journey?.icon ?? idea?.icon ?? "target",
    accent: journey?.accent ?? idea?.accent ?? "teal",
    startDate: journey?.start_date ?? "",
    deadline: journey?.deadline ?? "",
    size: (journey?.size ?? "book") as Values["size"],
    links: journey?.links ?? idea?.links ?? [],
  };
}

/** The shape the server takes. It checks every rule again. */
function toInput(values: Values, coverId: string | null): JourneyInput {
  const { method } = values;
  const unit = TYPES_A_UNIT.includes(method)
    ? values.unitLabel || DEFAULT_UNITS[method]
    : DEFAULT_UNITS[method];
  const stored = (value: string) => (method === "time" ? hoursToMinutes(value) : value);
  const noTarget = !asksTotal(method);
  const full = method === "milestones" ? "" : values.fullTarget || (method === "habit" ? "1" : "");
  const days = values.days.reduce((bits, day) => bits | (1 << (Number(day) - 1)), 0);

  return {
    name: values.name,
    description: values.description,
    motivation: values.motivation,
    next_action: values.nextAction,
    icon: values.icon,
    accent: values.accent,
    priority: values.priority,
    category: values.category.trim() || null,
    cover_file_id: coverId,
    start_date: values.startDate || null,
    deadline: values.deadline || null,
    size: values.size,
    links: values.links.filter((link) => link.url !== ""),
    unit_label: unit,
    start_value: asksStart(method) && values.start ? stored(values.start) : "0",
    target_value: !noTarget && values.target ? stored(values.target) : null,
    schedule: full
      ? {
          mode: values.planMode,
          weekdays: values.planMode === "weekdays" ? days : null,
          times_per_week: values.planMode === "times_per_week" ? Number(values.timesPerWeek) : null,
          full_target: full,
          min_target: values.minTarget || full,
          weekly_target: values.weeklyTarget || null,
        }
      : null,
  };
}

interface Props {
  user: User;
  /** Given when editing. */
  journey?: Journey | undefined;
  /** Given when an idea is becoming a journey. */
  idea?: Idea | undefined;
  submitLabel: string;
  onSaved: (journey: Journey) => void;
  /** The second button, such as Cancel or Skip. */
  secondary?: ReactNode;
}

export function JourneyForm({ user, journey, idea, submitLabel, onSaved, secondary }: Props) {
  const form = useForm<Values>({
    resolver: zodResolver(journeySchema),
    defaultValues: startingValues(user, journey, idea),
  });
  const links = useFieldArray({ control: form.control, name: "links" });
  const categories = useCategories();
  const refresh = useRefresh();
  const uploadKey = useOperationKey();
  const saveKey = useOperationKey();
  // What the user was looking at when they started editing.
  const baseRevision = useRef(journey?.revision ?? idea?.revision ?? 0);
  const [cover, setCover] = useState<{ id: string | null; picked?: string | undefined }>({
    id: journey?.cover_file_id ?? null,
  });
  const [coverError, setCoverError] = useState<unknown>(null);

  const save = useMutation({
    mutationFn: async (values: Values) => {
      let coverId = cover.id;
      if (cover.picked) {
        const body = { content_type: "image/jpeg", data: cover.picked };
        const file = await dataFrom(
          api.POST("/api/v1/files", {
            params: { header: idempotent(uploadKey.keyFor(body)) },
            body,
          }),
        );
        coverId = file.id;
      }
      const details = toInput(values, coverId);
      if (journey) {
        const body = { base_revision: baseRevision.current, details };
        return dataFrom(
          api.PUT("/api/v1/journeys/{id}", {
            params: { path: { id: journey.id }, header: idempotent(saveKey.keyFor(body)) },
            body,
          }),
        );
      }
      const body = { method: values.method, status: values.status, details };
      if (idea) {
        const start = { ...body, base_revision: baseRevision.current };
        return dataFrom(
          api.POST("/api/v1/ideas/{id}/start", {
            params: { path: { id: idea.id }, header: idempotent(saveKey.keyFor(start)) },
            body: start,
          }),
        );
      }
      return dataFrom(
        api.POST("/api/v1/journeys", {
          params: { header: idempotent(saveKey.keyFor(body)) },
          body,
        }),
      );
    },
    onSuccess: (saved) => {
      uploadKey.done();
      saveKey.done();
      refresh(saved);
      onSaved(saved);
    },
    networkMode: "always",
  });

  const method = form.watch("method");
  const planMode = form.watch("planMode");
  const accent = form.watch("accent");
  const errors = form.formState.errors;
  const amountUnit = method === "time" ? " (hours)" : method === "percentage" ? " (%)" : "";
  const planUnit =
    { time: "minutes", percentage: "%", tasks: "tasks" }[method as string] ?? "amount";

  async function pickCover(file: File | undefined) {
    if (!file) return;
    setCoverError(null);
    try {
      const picked = await shrinkImage(file);
      setCover({ id: null, picked });
    } catch (error) {
      setCoverError(error);
    }
  }

  return (
    <form
      className="flex flex-col gap-5"
      onSubmit={form.handleSubmit((values) => save.mutate(values))}
      noValidate
    >
      <Field
        id="name"
        label="Name"
        placeholder="Video editing course"
        error={errors.name?.message}
        {...form.register("name")}
      />

      {!journey && (
        <>
          <fieldset>
            <legend className="mb-2 font-semibold">How do you measure it?</legend>
            <div className="grid grid-cols-4 gap-2">
              {METHODS.map((value) => {
                const { name, hint, icon: Icon } = METHOD_LABELS[value];
                return (
                  <label key={value} title={hint} className={TILE}>
                    <input
                      type="radio"
                      value={value}
                      aria-label={name}
                      className="sr-only"
                      {...form.register("method")}
                    />
                    <Icon className="size-5" />
                    {name}
                  </label>
                );
              })}
            </div>
          </fieldset>
          <fieldset className="flex gap-1 self-start rounded-full bg-sunken p-1">
            <legend className="sr-only">Where is it now?</legend>
            {[
              ["active", "Doing it now"],
              ["planned", "Later"],
            ].map(([value, label]) => (
              <label key={value} className={PILL}>
                <input
                  type="radio"
                  value={value}
                  className="sr-only"
                  {...form.register("status")}
                />
                {label}
              </label>
            ))}
          </fieldset>
        </>
      )}

      {(method === "tasks" || method === "milestones") && (
        <p className="text-muted">
          {method === "tasks" ? "Add tasks" : "Add milestones"} after creating it.
        </p>
      )}
      {asksStart(method) && (
        <div className="grid grid-cols-3 gap-4">
          <Field
            id="start"
            label={`Already done${amountUnit}`}
            title="Not counted as activity today"
            inputMode="decimal"
            placeholder="0"
            error={errors.start?.message}
            {...form.register("start")}
          />
          {method !== "percentage" && (
            <Field
              id="target"
              label={`Total${amountUnit}`}
              inputMode="decimal"
              placeholder="Open-ended"
              error={errors.target?.message}
              {...form.register("target")}
            />
          )}
          {["count", "pages", "custom"].includes(method) && (
            <Field
              id="unit"
              label="Unit"
              placeholder={DEFAULT_UNITS[method] || "km"}
              error={errors.unitLabel?.message}
              {...form.register("unitLabel")}
            />
          )}
        </div>
      )}
      <fieldset className="flex flex-col gap-3" hidden={method === "milestones"}>
        <legend className="mb-2 font-semibold">Daily plan</legend>
        <div className="flex flex-wrap items-end gap-4">
          <Labelled id="plan-mode" label="When">
            <Select id="plan-mode" {...form.register("planMode")}>
              <option value="weekdays">On set days</option>
              <option value="times_per_week">A number of times a week</option>
            </Select>
          </Labelled>
          {planMode === "times_per_week" ? (
            <Labelled id="times" label="Times a week">
              <Select id="times" {...form.register("timesPerWeek")}>
                {[1, 2, 3, 4, 5, 6, 7].map((n) => (
                  <option key={n} value={String(n)}>
                    {n}
                  </option>
                ))}
              </Select>
            </Labelled>
          ) : (
            <div className="flex flex-wrap items-center gap-1.5">
              {DAYS.map((day, index) => (
                <label key={day} className={DAY}>
                  <input
                    type="checkbox"
                    value={String(index + 1)}
                    className="sr-only"
                    {...form.register("days")}
                  />
                  {day}
                </label>
              ))}
            </div>
          )}
        </div>
        <div className="grid grid-cols-3 gap-4">
          <Field
            id="full-target"
            label={`Full ${planUnit} a day`}
            inputMode="decimal"
            placeholder={method === "habit" ? "1" : "No target"}
            error={errors.fullTarget?.message}
            {...form.register("fullTarget")}
          />
          <Field
            id="min-target"
            label="Minimum on a bad day"
            inputMode="decimal"
            placeholder="Same as full"
            error={errors.minTarget?.message}
            {...form.register("minTarget")}
          />
          <Field
            id="weekly-target"
            label="Weekly (optional)"
            inputMode="decimal"
            error={errors.weeklyTarget?.message}
            {...form.register("weeklyTarget")}
          />
        </div>
      </fieldset>

      <details className="tile p-4" open={journey !== undefined}>
        <summary className="cursor-default font-semibold">More details</summary>
        <div className="mt-4 flex flex-col gap-4">
          <Area id="description" label="Description" {...form.register("description")} />
          <Area id="motivation" label="Why it matters to you" {...form.register("motivation")} />
          <Field
            id="next-action"
            label="Next action"
            placeholder="Watch the colour grading lesson"
            {...form.register("nextAction")}
          />
          <div className="grid grid-cols-2 gap-4">
            <Field
              id="category"
              label="Category"
              list="categories"
              autoComplete="off"
              {...form.register("category")}
            />
            <datalist id="categories">
              {categories.data?.map((name) => (
                <option key={name} value={name} />
              ))}
            </datalist>
            <Labelled id="priority" label="Priority">
              <Select id="priority" {...form.register("priority")}>
                <option value="high">High</option>
                <option value="normal">Normal</option>
                <option value="low">Low</option>
              </Select>
            </Labelled>
            <Field id="start-date" label="Start date" type="date" {...form.register("startDate")} />
            <Field id="deadline" label="Deadline" type="date" {...form.register("deadline")} />
            {user.gamification && (
              <Labelled id="size" label="Finishing it is worth">
                <Select id="size" {...form.register("size")}>
                  <option value="book">A book · 250 XP</option>
                  <option value="course">A course · 500 XP</option>
                  <option value="project">A major project · 1000 XP</option>
                </Select>
              </Labelled>
            )}
          </div>

          <fieldset style={accentStyle(accent)}>
            <legend className="font-semibold">Icon</legend>
            <div className="mt-2 flex flex-wrap gap-1">
              {Object.entries(ICONS).map(([name, Icon]) => (
                <label
                  key={name}
                  className="rounded-control border border-transparent p-2 has-checked:border-border has-checked:bg-sunken has-checked:text-(--accent) has-focus-visible:outline-2 has-focus-visible:outline-primary"
                >
                  <input
                    type="radio"
                    value={name}
                    aria-label={name.replace("-", " ")}
                    className="sr-only"
                    {...form.register("icon")}
                  />
                  <Icon className="size-4.5" />
                </label>
              ))}
            </div>
          </fieldset>
          <fieldset>
            <legend className="font-semibold">Colour</legend>
            <div className="mt-2 flex flex-wrap gap-2">
              {ACCENTS.map((name) => (
                <label
                  key={name}
                  style={accentStyle(name)}
                  className="size-6 rounded-full bg-(--accent) outline-offset-2 has-checked:outline-2 has-checked:outline-text has-focus-visible:outline-2 has-focus-visible:outline-primary"
                >
                  <input
                    type="radio"
                    value={name}
                    aria-label={name}
                    className="sr-only"
                    {...form.register("accent")}
                  />
                </label>
              ))}
            </div>
          </fieldset>

          <div className="flex flex-col items-start gap-2">
            <label htmlFor="cover" className="font-semibold">
              Cover image
            </label>
            {cover.picked ? (
              <img
                src={`data:image/jpeg;base64,${cover.picked}`}
                alt="Chosen cover"
                className="max-h-32 rounded-card"
              />
            ) : (
              cover.id && <CoverImage fileId={cover.id} className="max-h-32 rounded-card" />
            )}
            <input
              id="cover"
              type="file"
              accept="image/jpeg,image/png,image/webp"
              onChange={(event) => pickCover(event.target.files?.[0])}
            />
            {(cover.id || cover.picked) && (
              <Button variant="ghost" onClick={() => setCover({ id: null })}>
                Remove image
              </Button>
            )}
            <ErrorNote error={coverError} />
          </div>

          <fieldset className="flex flex-col items-start gap-2">
            <legend className="mb-2 font-semibold">Links</legend>
            {links.fields.map((field, index) => (
              <div key={field.id} className="flex w-full gap-2">
                <Input
                  aria-label={`Link ${index + 1} name`}
                  placeholder="Name"
                  className="w-1/3"
                  {...form.register(`links.${index}.title`)}
                />
                <Input
                  aria-label={`Link ${index + 1} address`}
                  placeholder="https://"
                  {...form.register(`links.${index}.url`)}
                />
                <Button variant="ghost" onClick={() => links.remove(index)}>
                  Remove
                </Button>
              </div>
            ))}
            <Button variant="secondary" onClick={() => links.append({ title: "", url: "" })}>
              Add a link
            </Button>
          </fieldset>
        </div>
      </details>

      <ErrorNote error={save.error} />
      <div className="flex gap-2">
        <Button type="submit" disabled={save.isPending}>
          {submitLabel}
        </Button>
        {secondary}
      </div>
    </form>
  );
}

function Labelled({ id, label, children }: { id: string; label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="font-semibold">
        {label}
      </label>
      {children}
    </div>
  );
}

function Area({ id, label, ...props }: ComponentProps<"textarea"> & { id: string; label: string }) {
  return (
    <Labelled id={id} label={label}>
      <textarea
        id={id}
        rows={3}
        className="rounded-control border border-border bg-surface px-3 py-2 text-sm text-text focus-visible:outline-2 focus-visible:outline-primary"
        {...props}
      />
    </Labelled>
  );
}
