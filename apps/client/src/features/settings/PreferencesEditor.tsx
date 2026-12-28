import { zodResolver } from "@hookform/resolvers/zod";
import {
  type PreferencesForm,
  type PreferencesInput,
  preferencesSchema,
  type User,
} from "@momentum/shared-types";
import { Button, Input, Select } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { useForm } from "react-hook-form";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";

/** ISO numbering: Monday is 1. */
const DAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/** The server keeps the working days as one bit per day, Monday first. */
const fromBits = (bits: number) =>
  DAYS.flatMap((_, index) => (bits & (1 << index) ? [String(index + 1)] : []));
const toBits = (days: string[]) => days.reduce((bits, day) => bits | (1 << (Number(day) - 1)), 0);

function timezones(current: string) {
  const known = Intl.supportedValuesOf("timeZone");
  return known.includes(current) ? known : [current, ...known];
}

interface Props {
  user: User;
  submitLabel: string;
  onSaved: (user: User) => void;
}

export function PreferencesEditor({ user, submitLabel, onSaved }: Props) {
  const form = useForm<PreferencesInput, unknown, PreferencesForm>({
    resolver: zodResolver(preferencesSchema),
    defaultValues: {
      timezone: user.timezone,
      weekStart: String(user.week_start),
      workingDays: fromBits(user.working_days),
      activeLimit: String(user.active_limit),
      theme: user.theme as PreferencesForm["theme"],
      freezesPerMonth: String(user.freezes_per_month),
      gamification: user.gamification,
    },
  });
  const save = useMutation({
    mutationFn: (values: PreferencesForm) =>
      dataFrom(
        api.PATCH("/api/v1/me", {
          body: {
            timezone: values.timezone,
            week_start: values.weekStart,
            working_days: toBits(values.workingDays),
            active_limit: values.activeLimit,
            theme: values.theme,
            freezes_per_month: values.freezesPerMonth,
            gamification: values.gamification,
          },
        }),
      ),
    onSuccess: onSaved,
    networkMode: "always",
  });
  const errors = form.formState.errors;

  return (
    <form
      className="flex flex-col gap-5"
      onSubmit={form.handleSubmit((values) => save.mutate(values))}
      noValidate
    >
      <div className="flex flex-col gap-1">
        <label htmlFor="timezone" className="font-semibold">
          Timezone
        </label>
        <Select id="timezone" {...form.register("timezone")}>
          {timezones(user.timezone).map((zone) => (
            <option key={zone} value={zone}>
              {zone}
            </option>
          ))}
        </Select>
        <span className="text-muted text-xs">A day ends at midnight here.</span>
      </div>

      <fieldset>
        <legend className="font-semibold">Working days</legend>
        <div className="mt-2 flex flex-wrap gap-x-4 gap-y-2">
          {DAYS.map((day, index) => (
            <label key={day} className="flex items-center gap-1.5">
              <input type="checkbox" value={String(index + 1)} {...form.register("workingDays")} />
              {day.slice(0, 3)}
            </label>
          ))}
        </div>
        {errors.workingDays && (
          <p className="mt-1 text-danger text-xs">{errors.workingDays.message}</p>
        )}
      </fieldset>

      <div className="grid grid-cols-2 gap-4">
        <div className="flex flex-col gap-1">
          <label htmlFor="week-start" className="font-semibold">
            Week starts on
          </label>
          <Select id="week-start" {...form.register("weekStart")}>
            {DAYS.map((day, index) => (
              <option key={day} value={String(index + 1)}>
                {day}
              </option>
            ))}
          </Select>
        </div>
        <div className="flex flex-col gap-1">
          <label htmlFor="active-limit" className="font-semibold">
            Active journeys at once
          </label>
          <Input
            id="active-limit"
            type="number"
            min={1}
            max={50}
            aria-invalid={errors.activeLimit !== undefined}
            {...form.register("activeLimit")}
          />
          {errors.activeLimit && (
            <span className="text-danger text-xs">{errors.activeLimit.message}</span>
          )}
        </div>
      </div>

      <div className="flex flex-col gap-1">
        <label htmlFor="freezes" className="font-semibold">
          Streak freezes a month
        </label>
        <Input
          id="freezes"
          type="number"
          min={0}
          max={10}
          className="w-28"
          aria-invalid={errors.freezesPerMonth !== undefined}
          {...form.register("freezesPerMonth")}
        />
        <span className={errors.freezesPerMonth ? "text-danger text-xs" : "text-muted text-xs"}>
          {errors.freezesPerMonth?.message ??
            "A missed day each streak forgives instead of starting again."}
        </span>
      </div>

      <div className="flex flex-col gap-1">
        <label htmlFor="theme" className="font-semibold">
          Appearance
        </label>
        <Select id="theme" {...form.register("theme")}>
          <option value="system">Match the system</option>
          <option value="light">Light</option>
          <option value="dark">Dark</option>
        </Select>
      </div>

      <label className="flex items-start gap-2">
        <input type="checkbox" className="mt-1" {...form.register("gamification")} />
        <span>
          <span className="font-semibold">Points, levels and achievements</span>
          <span className="block text-muted text-xs">
            Turning this off only hides them. Points are still counted.
          </span>
        </span>
      </label>

      <ErrorNote error={save.error} />
      <div className="flex items-center gap-3">
        <Button type="submit" disabled={save.isPending}>
          {submitLabel}
        </Button>
        <span aria-live="polite" className="text-muted">
          {save.isSuccess && "Saved"}
        </span>
      </div>
    </form>
  );
}
