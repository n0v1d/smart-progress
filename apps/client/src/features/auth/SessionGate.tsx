import type { User } from "@momentum/shared-types";
import { Button } from "@momentum/ui";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { Centred, ErrorNote } from "../../components";
import { type AuthStatus, authStatus, type ServerConfig, signOut } from "../../lib/native";
import { applyTheme } from "../../lib/theme";
import { ServerStatus } from "../connection/ServerStatus";
import { FirstJourney } from "../journeys/FirstJourney";
import { PreferencesEditor } from "../settings/PreferencesEditor";
import { AppShell } from "../shell/AppShell";
import { SignInScreen } from "./SignInScreen";

export const AUTH_KEY = ["auth"];

/** Decides what a configured app shows: sign-in, first-run preferences or the app. */
export function SessionGate({
  config,
  onDisconnected,
}: {
  config: ServerConfig;
  onDisconnected: () => void;
}) {
  const queryClient = useQueryClient();
  const auth = useQuery({
    queryKey: AUTH_KEY,
    queryFn: authStatus,
    retry: false,
    networkMode: "always",
    // How quickly a device that was signed out elsewhere notices.
    refetchInterval: (query) => (query.state.data?.state === "signed_out" ? false : 15_000),
  });

  // The last user seen, so a short outage does not throw away what is on screen.
  const [known, setKnown] = useState<User>();
  const status = auth.data;
  if (status?.state === "signed_in" && status.user !== known) setKnown(status.user);
  if (status?.state === "signed_out" && known) setKnown(undefined);
  const user =
    status?.state === "signed_in" ? status.user : status?.state === "offline" ? known : undefined;

  // First run: preferences, then the first journey.
  const [preferencesDone, setPreferencesDone] = useState(false);
  if (status?.state === "signed_out" && preferencesDone) setPreferencesDone(false);

  const theme = user?.theme ?? "system";
  useEffect(() => applyTheme(theme), [theme]);

  // Nothing fetched for one account may be shown for another.
  useEffect(() => {
    if (status?.state === "signed_out") queryClient.removeQueries({ queryKey: ["user"] });
  }, [status?.state, queryClient]);

  const setStatus = (next: AuthStatus) => queryClient.setQueryData(AUTH_KEY, next);
  const onUser = (next: User) => setStatus({ state: "signed_in", user: next });
  const onSignedOut = () => setStatus({ state: "signed_out" });
  const leave = () => {
    queryClient.removeQueries({ queryKey: AUTH_KEY });
    queryClient.removeQueries({ queryKey: ["user"] });
    onDisconnected();
  };

  if (user && !user.onboarded_at && preferencesDone) {
    return <FirstJourney user={user} onDone={onUser} />;
  }
  if (user && !user.onboarded_at) {
    return (
      <main className="mx-auto max-w-xl p-8">
        <h1 className="font-semibold text-[28px] leading-9">Set your preferences</h1>
        <p className="mt-2 mb-6 text-muted">You can change these later.</p>
        <PreferencesEditor
          user={user}
          submitLabel="Continue"
          onSaved={(next) => {
            onUser(next);
            setPreferencesDone(true);
          }}
        />
      </main>
    );
  }
  if (user) {
    return (
      <AppShell
        user={user}
        config={config}
        offline={status?.state === "offline" ? status.message : undefined}
        onUser={onUser}
        onSignedOut={onSignedOut}
        onDisconnected={leave}
      />
    );
  }

  if (auth.isError) {
    return (
      <Centred>
        <ErrorNote error={auth.error} />
        <Button className="mt-4" onClick={() => auth.refetch()}>
          Try again
        </Button>
      </Centred>
    );
  }
  if (status?.state === "offline") {
    return (
      <Offline
        message={status.message}
        config={config}
        onSignedOut={onSignedOut}
        onDisconnected={leave}
      />
    );
  }
  if (status?.state === "signed_out") {
    return <SignInScreen config={config} onSignedIn={onUser} onDisconnected={leave} />;
  }
  return null;
}

/** Signed in, but the server has not been reached since the app started. */
function Offline({
  message,
  config,
  onSignedOut,
  onDisconnected,
}: {
  message: string;
  config: ServerConfig;
  onSignedOut: () => void;
  onDisconnected: () => void;
}) {
  const leave = useMutation({
    mutationFn: () => signOut(false),
    onSuccess: onSignedOut,
    networkMode: "always",
  });
  return (
    <Centred>
      <ServerStatus config={config} onDisconnected={onDisconnected} />
      <p className="mt-6 select-text text-muted">Could not check your sign-in: {message}</p>
      <Button variant="ghost" className="mt-2" onClick={() => leave.mutate()}>
        Sign out
      </Button>
    </Centred>
  );
}
