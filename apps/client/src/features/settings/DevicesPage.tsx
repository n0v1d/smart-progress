import type { Device } from "@momentum/shared-types";
import { Button, Input } from "@momentum/ui";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { ConfirmButton, ErrorNote } from "../../components";
import { api, dataFrom, ensureOk } from "../../lib/api";
import { signOut } from "../../lib/native";

const DEVICES = ["user", "devices"];
const PLATFORMS: Record<string, string> = {
  macos: "macOS",
  windows: "Windows",
  linux: "Linux",
  ios: "iOS",
  android: "Android",
};

export function DevicesPage({ onSignedOut }: { onSignedOut: () => void }) {
  const devices = useQuery({
    queryKey: DEVICES,
    queryFn: () => dataFrom(api.GET("/api/v1/devices")),
    networkMode: "always",
  });
  const everywhere = useMutation({
    mutationFn: () => signOut(true),
    onSuccess: onSignedOut,
    networkMode: "always",
  });

  return (
    <div className="flex flex-col items-start gap-4">
      <p className="text-muted">Computers signed in to your account.</p>
      <ErrorNote error={devices.error} />
      {devices.isPending && <p className="text-muted">Loading</p>}
      <ul className="w-full divide-y divide-border rounded-card border border-border bg-surface empty:hidden">
        {devices.data?.items.map((device) => (
          <DeviceRow key={device.id} device={device} />
        ))}
      </ul>
      <ConfirmButton
        label="Sign out everywhere"
        title="Sign out every device?"
        detail="This computer is signed out too."
        confirmLabel="Sign out all"
        busy={everywhere.isPending}
        error={everywhere.error}
        onConfirm={() => everywhere.mutate()}
      />
    </div>
  );
}

function DeviceRow({ device }: { device: Device }) {
  const queryClient = useQueryClient();
  const [name, setName] = useState<string>();
  const refresh = () => queryClient.invalidateQueries({ queryKey: DEVICES });
  const params = { path: { id: device.id } };

  const rename = useMutation({
    mutationFn: (next: string) =>
      ensureOk(api.PATCH("/api/v1/devices/{id}", { params, body: { name: next } })),
    onSuccess: async () => {
      await refresh();
      setName(undefined);
    },
    networkMode: "always",
  });
  const revoke = useMutation({
    mutationFn: () => ensureOk(api.DELETE("/api/v1/devices/{id}", { params })),
    onSuccess: refresh,
    networkMode: "always",
  });

  return (
    <li className="flex flex-col gap-2 px-4 py-3">
      {name === undefined ? (
        <div className="flex items-center justify-between gap-3">
          <div className="min-w-0">
            <p className="truncate font-semibold">
              {device.name}
              {device.current && (
                <span className="ml-2 font-normal text-success text-xs">This device</span>
              )}
            </p>
            <p className="text-muted text-xs">
              {PLATFORMS[device.platform] ?? "Other"} · version {device.app_version} · last used{" "}
              {new Date(device.last_seen_at).toLocaleString()}
            </p>
          </div>
          <Button variant="ghost" onClick={() => setName(device.name)}>
            Rename
          </Button>
        </div>
      ) : (
        <form
          className="flex gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            rename.mutate(name);
          }}
        >
          <Input
            aria-label="Device name"
            value={name}
            maxLength={80}
            autoFocus
            onChange={(event) => setName(event.target.value)}
          />
          <Button type="submit" disabled={rename.isPending}>
            Save
          </Button>
          <Button variant="ghost" onClick={() => setName(undefined)}>
            Cancel
          </Button>
        </form>
      )}
      <ErrorNote error={rename.error} />
      {!device.current && (
        <div>
          <ConfirmButton
            label="Sign out"
            title={`Sign out ${device.name}?`}
            detail="It will need your password to sign in again."
            confirmLabel="Sign out device"
            busy={revoke.isPending}
            error={revoke.error}
            onConfirm={() => revoke.mutate()}
          />
        </div>
      )}
    </li>
  );
}
