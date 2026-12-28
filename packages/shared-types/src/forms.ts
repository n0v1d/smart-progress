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
});
export type PreferencesInput = z.input<typeof preferencesSchema>;
export type PreferencesForm = z.output<typeof preferencesSchema>;

export { displayName as displayNameSchema };
