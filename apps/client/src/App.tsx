import { Button } from "@momentum/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { ConnectScreen } from "./features/connection/ConnectScreen";
import { ServerScreen } from "./features/connection/ServerScreen";
import { errorFrom, getServerConfig, type ServerConfig } from "./lib/native";

const CONFIG_KEY = ["server-config"];

export function App() {
  const queryClient = useQueryClient();
  const [previous, setPrevious] = useState<ServerConfig>();
  const config = useQuery({
    queryKey: CONFIG_KEY,
    queryFn: getServerConfig,
    retry: false,
    networkMode: "always",
    staleTime: Number.POSITIVE_INFINITY,
  });

  if (config.isPending) return null;

  if (config.isError) {
    return (
      <main className="flex min-h-screen flex-col items-center justify-center gap-4 p-8">
        <p role="alert">{errorFrom(config.error).message}</p>
        <Button onClick={() => config.refetch()}>Try again</Button>
      </main>
    );
  }

  const current = config.data;
  if (!current) {
    return (
      <ConnectScreen
        initial={previous}
        onConnected={(saved) => queryClient.setQueryData(CONFIG_KEY, saved)}
      />
    );
  }

  return (
    <ServerScreen
      config={current}
      onDisconnected={() => {
        setPrevious(current);
        // Nothing fetched from one server may be shown for another.
        queryClient.removeQueries({ queryKey: ["meta"] });
        queryClient.setQueryData(CONFIG_KEY, null);
      }}
    />
  );
}
