import { zodResolver } from "@hookform/resolvers/zod";
import { type ServerAddress, serverAddressSchema } from "@momentum/shared-types";
import { Button, Input } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { CircleAlert, CircleCheck, LoaderCircle } from "lucide-react";
import { useForm, useWatch } from "react-hook-form";
import { checkServer, errorFrom, type ServerConfig, saveServer } from "../../lib/native";

interface Props {
  initial?: ServerConfig | undefined;
  onConnected: (config: ServerConfig) => void;
}

/** First run: enter the address, test it, then use it. */
export function ConnectScreen({ initial, onConnected }: Props) {
  const form = useForm<ServerAddress>({
    resolver: zodResolver(serverAddressSchema),
    defaultValues: { url: initial?.url ?? "", allowInsecure: initial?.allowInsecure ?? false },
  });
  const [url, allowInsecure] = useWatch({ control: form.control, name: ["url", "allowInsecure"] });

  const test = useMutation({
    mutationFn: (values: ServerAddress) => checkServer(values.url, values.allowInsecure),
  });
  const save = useMutation({
    mutationFn: (values: ServerAddress) => saveServer(values.url, values.allowInsecure),
    onSuccess: onConnected,
  });

  // A result only counts for the exact values it was produced from.
  const isCurrent = (values: ServerAddress | undefined) =>
    values !== undefined && values.url === url.trim() && values.allowInsecure === allowInsecure;
  const checked = isCurrent(test.variables) ? test.data : undefined;
  const failure = isCurrent(save.variables) && save.error ? save.error : test.error;
  const error = failure && isCurrent(test.variables) ? errorFrom(failure) : undefined;
  const fieldError = form.formState.errors.url?.message;
  const usesHttp = url.trim().toLowerCase().startsWith("http://");

  return (
    <main className="flex min-h-screen items-center justify-center p-8">
      <div className="w-full max-w-md">
        <h1 className="font-semibold text-[28px] leading-9">Connect to your server</h1>
        <p className="mt-2 text-muted">
          Momentum keeps your journeys on a server you host. Enter its address.
        </p>

        <form
          className="mt-8 flex flex-col gap-3"
          onSubmit={form.handleSubmit((values) => {
            save.reset();
            test.mutate(values);
          })}
          noValidate
        >
          <label htmlFor="server-url" className="font-semibold">
            Server address
          </label>
          <Input
            id="server-url"
            placeholder="https://momentum.example.com"
            autoComplete="url"
            autoCapitalize="off"
            spellCheck={false}
            autoFocus
            aria-invalid={fieldError !== undefined}
            aria-describedby={fieldError ? "server-url-error" : undefined}
            {...form.register("url")}
          />
          {fieldError && (
            <p id="server-url-error" className="text-danger text-xs">
              {fieldError}
            </p>
          )}

          {usesHttp && (
            <label className="flex items-start gap-2 text-muted text-xs">
              <input type="checkbox" className="mt-0.5" {...form.register("allowInsecure")} />
              Allow an unencrypted connection to a server on my local network
            </label>
          )}

          <Button
            type="submit"
            variant={checked ? "secondary" : "primary"}
            disabled={test.isPending}
            className="mt-1"
          >
            {test.isPending && <LoaderCircle className="animate-spin" />}
            {test.isPending ? "Testing" : "Test connection"}
          </Button>
        </form>

        <div aria-live="polite" className="mt-4">
          {error && (
            <div
              role="alert"
              className="flex gap-3 rounded-card border border-border bg-surface p-4"
            >
              <CircleAlert className="size-4 shrink-0 text-danger" />
              <p className="select-text">{error.message}</p>
            </div>
          )}
          {checked && (
            <div className="rounded-card border border-border bg-surface p-4">
              <p className="flex items-center gap-2 font-semibold">
                <CircleCheck className="size-4 text-success" />
                Server found and compatible
              </p>
              <p className="mt-1 text-muted">
                {checked.url} · version {checked.meta.server_version}
              </p>
              <Button
                className="mt-3 w-full"
                disabled={save.isPending}
                onClick={() => test.variables && save.mutate(test.variables)}
              >
                Use this server
              </Button>
            </div>
          )}
        </div>
      </div>
    </main>
  );
}
