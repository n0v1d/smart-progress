import { Button, cn } from "@momentum/ui";
import { useQuery } from "@tanstack/react-query";
import { RefreshCw } from "lucide-react";
import { api, dataFrom } from "../../lib/api";
import { errorFrom, type ServerConfig } from "../../lib/native";
import { ChangeServer } from "./ChangeServer";

/** The server's version and compatibility information, checked every few seconds. */
export function useMeta(config: ServerConfig) {
  return useQuery({
    queryKey: ["meta", config.url],
    queryFn: () => dataFrom(api.GET("/api/v1/meta")),
    retry: false,
    refetchInterval: 10_000,
    // The browser's own online flag says nothing about a server on this network.
    networkMode: "always",
  });
}

/** Shows the chosen server and whether it can be reached right now. */
export function ServerStatus({
  config,
  onDisconnected,
}: {
  config: ServerConfig;
  onDisconnected: () => void;
}) {
  const meta = useMeta(config);
  const replaced = meta.data !== undefined && meta.data.instance_id !== config.instanceId;
  const status = meta.isPending
    ? { label: "Connecting", dot: "bg-muted" }
    : meta.isError
      ? { label: "Offline", dot: "bg-danger" }
      : replaced
        ? { label: "Different server", dot: "bg-warning" }
        : { label: "Connected", dot: "bg-success" };

  return (
    <div>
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

      <div className="mt-6 flex flex-wrap gap-2">
        <Button variant="secondary" onClick={() => meta.refetch()} disabled={meta.isFetching}>
          <RefreshCw className={cn(meta.isFetching && "animate-spin")} />
          Check again
        </Button>
        <ChangeServer onDisconnected={onDisconnected} />
      </div>
    </div>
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
