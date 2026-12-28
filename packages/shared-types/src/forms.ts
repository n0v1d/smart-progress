import { z } from "zod";

/*
 * Form validation only, to answer quickly. The server checks everything again
 * and has the final word.
 */

const email = z.string().trim().pipe(z.email("Enter a valid email address."));
const newPassword = z
  .string()
  .min(10, "Use at least 10 characters.")
  .max(128, "Use at most 128 characters.");
const displayName = z.string().trim().min(1, "Enter your name.").max(80, "That is too long.");

export const signInSchema = z.object({
  email,
  password: z.string().min(1, "Enter your password."),
});
export type SignInForm = z.infer<typeof signInSchema>;

export const newAccountSchema = z.object({
  setupCode: z.string().trim(),
  displayName,
  email,
  password: newPassword,
});
export type NewAccountForm = z.infer<typeof newAccountSchema>;

export const changePasswordSchema = z
  .object({
    current: z.string().min(1, "Enter your current password."),
    next: newPassword,
    repeat: z.string(),
  })
  .refine((values) => values.next === values.repeat, {
    message: "The passwords do not match.",
    path: ["repeat"],
  });
export type ChangePasswordForm = z.infer<typeof changePasswordSchema>;

export const preferencesSchema = z.object({
  timezone: z.string().min(1),
  weekStart: z.coerce.number().int().min(1).max(7),
  /** ISO day numbers as strings, the way checkboxes report them. */
  workingDays: z.array(z.string()).min(1, "Choose at least one day."),
  activeLimit: z.coerce
    .number()
    .int("Choose a whole number.")
    .min(1, "Choose between 1 and 50.")
    .max(50, "Choose between 1 and 50."),
  theme: z.enum(["system", "light", "dark"]),
  gamification: z.boolean(),
  freezesPerMonth: z.coerce
    .number()
    .int("Choose a whole number.")
    .min(0, "Choose between 0 and 10.")
    .max(10, "Choose between 0 and 10."),
});
export type PreferencesInput = z.input<typeof preferencesSchema>;
export type PreferencesForm = z.output<typeof preferencesSchema>;

export { displayName as displayNameSchema };

export const METHODS = [
  "count",
  "pages",
  "time",
  "habit",
  "percentage",
  "custom",
  "tasks",
  "milestones",
] as const;
export type Method = (typeof METHODS)[number];

const optionalNumber = z
  .string()
  .trim()
  .regex(/^(\d+(\.\d{1,3})?)?$/, "Enter a number, for example 26 or 2.5.");

export const journeySchema = z
  .object({
    method: z.enum(METHODS),
    status: z.enum(["active", "planned", "idea"]),
    name: z.string().trim().min(1, "Name your journey.").max(120, "That is too long."),
    unitLabel: z.string().trim().max(24, "Keep the unit short."),
    start: optionalNumber,
    target: optionalNumber,
    planMode: z.enum(["weekdays", "times_per_week"]),
    /** ISO day numbers as strings, the way checkboxes report them. */
    days: z.array(z.string()),
    timesPerWeek: z.string(),
    fullTarget: optionalNumber,
    minTarget: optionalNumber,
    weeklyTarget: optionalNumber,
    description: z.string().max(2000, "That is too long."),
    motivation: z.string().max(1000, "That is too long."),
    nextAction: z.string().max(200, "That is too long."),
    category: z.string().max(40, "That is too long."),
    priority: z.enum(["low", "normal", "high"]),
    icon: z.string(),
    accent: z.string(),
    startDate: z.string(),
    deadline: z.string(),
    size: z.enum(["book", "course", "project"]),
    links: z.array(z.object({ title: z.string(), url: z.string().trim() })),
  })
  .refine((form) => form.method !== "custom" || form.unitLabel !== "", {
    message: "Name the unit, for example km.",
    path: ["unitLabel"],
  });
export type JourneyForm = z.infer<typeof journeySchema>;
