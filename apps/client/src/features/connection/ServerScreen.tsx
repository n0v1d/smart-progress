import { Button, cn } from "@momentum/ui";
import { useMutation, useQuery } from "@tanstack/react-query";
import { RefreshCw } from "lucide-react";
import { useState } from "react";
import { api } from "../../lib/api";
import { errorFrom, forgetServer, type ServerConfig } from "../../lib/native";

interface Props {
  config: ServerConfig;
  onDisconnected: () => void;
}

/** Shows the chosen server and whether it can be reached right now. */
export function ServerScreen({ config, onDisconnected }: Props) {
  const [confirming, setConfirming] = useState(false);

  const meta = useQuery({
    queryKey: ["meta", config.url],
    queryFn: async () => {
      const { data, response } = await api.GET("/api/v1/meta");
      if (!data) throw new Error(`The server reported an error (HTTP ${response.status}).`);
      return data;
    },
    retry: false,
    refetchInterval: 10_000,
    // The browser's own online flag says nothing about a server on this network.
    networkMode: "always",
  });

  const disconnect = useMutation({ mutationFn: forgetServer, onSuccess: onDisconnected });

  const replaced = meta.data !== undefined && meta.data.instance_id !== config.instanceId;
  const status = meta.isPending
    ? { label: "Connecting", dot: "bg-muted" }
    : meta.isError
      ? { label: "Offline", dot: "bg-danger" }
      : replaced
        ? { label: "Different server", dot: "bg-warning" }
        : { label: "Connected", dot: "bg-success" };

  return (
    <main className="flex min-h-screen items-center justify-center p-8">
      <div className="w-full max-w-md">
        <p role="status" className="flex items-center gap-2 font-semibold text-xl">
          <span className={cn("size-2.5 rounded-full", status.dot)} />
          {status.label}
        </p>

        <dl className="mt-4 divide-y divide-border rounded-card border border-border bg-surface">
          <Row label="Server" value={config.url} />
          <Row label="Version" value={meta.data?.server_version ?? "—"} />
        </dl>

        {meta.isError && (
          <p className="mt-3 select-text text-muted">{errorFrom(meta.error).message}</p>
        )}
        {replaced && (
          <p className="mt-3 text-muted">
            This address now leads to a different installation. If you expected that, change the
            server and connect again.
          </p>
        )}

        <div className="mt-6 flex gap-2">
          <Button variant="secondary" onClick={() => meta.refetch()} disabled={meta.isFetching}>
            <RefreshCw className={cn(meta.isFetching && "animate-spin")} />
            Check again
          </Button>
          <Button variant="ghost" onClick={() => setConfirming(true)}>
            Change server
          </Button>
        </div>

        {confirming && (
          <div
            role="alertdialog"
            aria-labelledby="change-title"
            className="mt-4 rounded-card border border-border bg-surface p-4"
          >
            <p id="change-title" className="font-semibold">
              Disconnect from this server?
            </p>
            <p className="mt-1 text-muted">Nothing on the server is deleted.</p>
            <div className="mt-3 flex gap-2">
              <Button disabled={disconnect.isPending} onClick={() => disconnect.mutate()}>
                Disconnect
              </Button>
              <Button variant="secondary" onClick={() => setConfirming(false)}>
                Cancel
              </Button>
            </div>
            {disconnect.error && (
              <p role="alert" className="mt-2 text-danger">
                {errorFrom(disconnect.error).message}
              </p>
            )}
          </div>
        )}
      </div>
    </main>
  );
}

function Row({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex justify-between gap-4 px-4 py-2.5">
      <dt className="text-muted">{label}</dt>
      <dd className="select-text truncate">{value}</dd>
    </div>
  );
}
