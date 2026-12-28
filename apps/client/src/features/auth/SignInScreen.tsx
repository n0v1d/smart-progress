import { zodResolver } from "@hookform/resolvers/zod";
import {
  type NewAccountForm,
  newAccountSchema,
  type SignInForm,
  signInSchema,
  type User,
} from "@momentum/shared-types";
import { Button, Field } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { useState } from "react";
import { useForm } from "react-hook-form";
import { Centred, ErrorNote } from "../../components";
import { createAccount, type ServerConfig, signIn } from "../../lib/native";
import { ChangeServer } from "../connection/ChangeServer";
import { useMeta } from "../connection/ServerStatus";

interface Props {
  config: ServerConfig;
  onSignedIn: (user: User) => void;
  onDisconnected: () => void;
}

/** Onboarding step 3: create the first account on a new server, or sign in. */
export function SignInScreen({ config, onSignedIn, onDisconnected }: Props) {
  const meta = useMeta(config);
  const [registering, setRegistering] = useState(false);
  const firstAccount = meta.data?.setup_required === true;
  const creating = firstAccount || (registering && meta.data?.registration_open === true);

  return (
    <Centred>
      <h1 className="font-semibold text-[28px] leading-9">
        {firstAccount ? "Create the administrator" : creating ? "Create an account" : "Sign in"}
      </h1>
      <p className="mt-2 select-text text-muted">{config.url}</p>

      {meta.isError && (
        <div className="mt-6">
          <ErrorNote error={meta.error} />
        </div>
      )}
      {creating ? (
        <CreateForm firstAccount={firstAccount} onSignedIn={onSignedIn} />
      ) : (
        <SignInFields onSignedIn={onSignedIn} />
      )}

      <div className="mt-4 flex flex-wrap gap-2">
        {!firstAccount && meta.data?.registration_open && (
          <Button variant="ghost" onClick={() => setRegistering(!registering)}>
            {registering ? "I already have an account" : "Create an account"}
          </Button>
        )}
        <ChangeServer onDisconnected={onDisconnected} />
      </div>
    </Centred>
  );
}

function SignInFields({ onSignedIn }: { onSignedIn: (user: User) => void }) {
  const form = useForm<SignInForm>({
    resolver: zodResolver(signInSchema),
    defaultValues: { email: "", password: "" },
  });
  const submit = useMutation({
    mutationFn: (values: SignInForm) => signIn(values.email, values.password),
    onSuccess: onSignedIn,
    networkMode: "always",
  });
  const errors = form.formState.errors;

  return (
    <form
      className="mt-6 flex flex-col gap-3"
      onSubmit={form.handleSubmit((values) => submit.mutate(values))}
      noValidate
    >
      <Field
        id="email"
        label="Email"
        type="email"
        autoComplete="username"
        autoCapitalize="off"
        autoFocus
        error={errors.email?.message}
        {...form.register("email")}
      />
      <Field
        id="password"
        label="Password"
        type="password"
        autoComplete="current-password"
        error={errors.password?.message}
        {...form.register("password")}
      />
      <ErrorNote error={submit.error} />
      <Button type="submit" disabled={submit.isPending}>
        {submit.isPending ? "Signing in" : "Sign in"}
      </Button>
      <p className="text-muted text-xs">
        Forgot your password? Whoever runs the server can reset it.
      </p>
    </form>
  );
}

function CreateForm({
  firstAccount,
  onSignedIn,
}: {
  firstAccount: boolean;
  onSignedIn: (user: User) => void;
}) {
  const form = useForm<NewAccountForm>({
    resolver: zodResolver(newAccountSchema),
    defaultValues: { setupCode: "", displayName: "", email: "", password: "" },
  });
  const submit = useMutation({
    mutationFn: ({ setupCode, ...values }: NewAccountForm) =>
      createAccount({
        ...values,
        timezone: Intl.DateTimeFormat().resolvedOptions().timeZone,
        ...(firstAccount ? { setupCode } : {}),
      }),
    onSuccess: onSignedIn,
    networkMode: "always",
  });
  const errors = form.formState.errors;

  return (
    <form
      className="mt-6 flex flex-col gap-3"
      onSubmit={form.handleSubmit((values) => submit.mutate(values))}
      noValidate
    >
      {firstAccount && (
        <>
          <Field
            id="setup-code"
            label="Setup code"
            type="password"
            autoComplete="off"
            autoFocus
            error={errors.setupCode?.message}
            {...form.register("setupCode")}
          />
          <p className="-mt-2 text-muted text-xs">
            The value of BOOTSTRAP_TOKEN in the server's .env file.
          </p>
        </>
      )}
      <Field
        id="name"
        label="Your name"
        autoComplete="name"
        error={errors.displayName?.message}
        {...form.register("displayName")}
      />
      <Field
        id="email"
        label="Email"
        type="email"
        autoComplete="username"
        autoCapitalize="off"
        error={errors.email?.message}
        {...form.register("email")}
      />
      <Field
        id="password"
        label="Password"
        type="password"
        autoComplete="new-password"
        error={errors.password?.message}
        {...form.register("password")}
      />
      <ErrorNote error={submit.error} />
      <Button type="submit" disabled={submit.isPending}>
        {submit.isPending ? "Creating" : "Create account"}
      </Button>
    </form>
  );
}
