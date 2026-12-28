import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { SyncBadge } from "./SyncBadge";

describe("sync badge", () => {
  it("shows a conflict and keeps this device's total when asked", async () => {
    const resolved: unknown[] = [];
    mockIPC((command, payload) => {
      if (command === "sync_resolve") {
        resolved.push(payload);
        return null;
      }
      return {
        online: true,
        version: 1,
        waiting: [{ id: "a", label: "Total 120 pages · Book", state: "conflict" }],
      };
    });
    render(
      <QueryClientProvider client={new QueryClient()}>
        <SyncBadge />
      </QueryClientProvider>,
    );
    const actor = userEvent.setup();
    await actor.click(await screen.findByRole("button", { name: "1 to sort out" }));
    await actor.click(screen.getByRole("button", { name: "Keep mine" }));
    await waitFor(() => expect(resolved).toContainEqual({ id: "a", action: "overwrite" }));
  });
});
