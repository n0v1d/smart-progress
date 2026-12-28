import { zodResolver } from "@hookform/resolvers/zod";
import { type ChangePasswordForm, changePasswordSchema, type User } from "@momentum/shared-types";
import { Button, Field } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { useForm } from "react-hook-form";
import { ConfirmButton, ErrorNote } from "../../components";
import { api, dataFrom, ensureOk } from "../../lib/api";
import { signOut } from "../../lib/native";
import { ExportButton } from "../ui/ExportButton";

interface Props {
  user: User;
  onSaved: (user: User) => void;
  onSignedOut: () => void;
}

export function AccountPage({ user, onSaved, onSignedOut }: Props) {
  const leave = useMutation({
    mutationFn: () => signOut(false),
    onSuccess: onSignedOut,
    networkMode: "always",
  });

  return (
    <div className="flex flex-col items-start gap-8">
      <NameForm user={user} onSaved={onSaved} />
      <PasswordForm />
      <section className="flex flex-col items-start gap-2">
        <h2 className="font-semibold text-[15px]">Your data</h2>
        <p className="text-muted">
          A zip with everything you have stored, including your pictures and attachments. It needs
          the server.
        </p>
        <ExportButton label="Export everything" />
      </section>
      <ConfirmButton
        label="Sign out"
        title="Sign out on this computer?"
        detail="Your data stays on the server."
        confirmLabel="Sign out now"
        busy={leave.isPending}
        error={leave.error}
        onConfirm={() => leave.mutate()}
      />
    </div>
  );
}

function NameForm({ user, onSaved }: { user: User; onSaved: (user: User) => void }) {
  const form = useForm({ defaultValues: { name: user.display_name } });
  const save = useMutation({
    mutationFn: (name: string) =>
      dataFrom(api.PATCH("/api/v1/me", { body: { display_name: name } })),
    onSuccess: onSaved,
    networkMode: "always",
  });

  return (
    <form
      className="flex w-full flex-col gap-3"
      onSubmit={form.handleSubmit((values) => save.mutate(values.name))}
    >
      <p className="select-text text-muted">{user.email}</p>
      <Field id="display-name" label="Your name" maxLength={80} {...form.register("name")} />
      <ErrorNote error={save.error} />
      <div className="flex items-center gap-3">
        <Button type="submit" variant="secondary" disabled={save.isPending}>
          Save name
        </Button>
        <span aria-live="polite" className="text-muted">
          {save.isSuccess && "Saved"}
        </span>
      </div>
    </form>
  );
}

function PasswordForm() {
  const form = useForm<ChangePasswordForm>({
    resolver: zodResolver(changePasswordSchema),
    defaultValues: { current: "", next: "", repeat: "" },
  });
  const change = useMutation({
    mutationFn: (values: ChangePasswordForm) =>
      ensureOk(
        api.POST("/api/v1/me/password", {
          body: { current_password: values.current, new_password: values.next },
        }),
      ),
    onSuccess: () => form.reset(),
    networkMode: "always",
  });
  const errors = form.formState.errors;

  return (
    <form
      className="flex w-full flex-col gap-3"
      onSubmit={form.handleSubmit((values) => change.mutate(values))}
      noValidate
    >
      <h2 className="font-semibold text-[15px]">Change password</h2>
      <Field
        id="current-password"
        label="Current password"
        type="password"
        autoComplete="current-password"
        error={errors.current?.message}
        {...form.register("current")}
      />
      <Field
        id="new-password"
        label="New password"
        type="password"
        autoComplete="new-password"
        error={errors.next?.message}
        {...form.register("next")}
      />
      <Field
        id="repeat-password"
        label="New password again"
        type="password"
        autoComplete="new-password"
        error={errors.repeat?.message}
        {...form.register("repeat")}
      />
      <ErrorNote error={change.error} />
      <div className="flex items-center gap-3">
        <Button type="submit" variant="secondary" disabled={change.isPending}>
          Change password
        </Button>
        <span aria-live="polite" className="text-muted">
          {change.isSuccess && "Password changed. Other devices were signed out."}
        </span>
      </div>
    </form>
  );
}
