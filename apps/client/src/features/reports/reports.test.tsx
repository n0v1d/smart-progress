import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { App } from "../../App";

const user = {
  id: "u1",
  email: "a@example.com",
  display_name: "Asha",
  role: "admin",
  timezone: "Asia/Kolkata",
  week_start: 1,
  working_days: 31,
  active_limit: 5,
  theme: "system",
  freezes_per_month: 2,
  gamification: false,
  onboarded_at: "2026-12-28T00:00:00Z",
};

const totals = {
  minutes: 90,
  focus_minutes: 30,
  focus_sessions: 1,
  active_days: 2,
  planned: 4,
  met: 3,
  consistency: 75,
  entries: 2,
  tasks_done: 1,
  journeys_completed: 0,
  xp: 0,
};

const report = {
  period: "week",
  from: "2026-12-28",
  to: "2027-01-03",
  previous_from: "2026-12-21",
  previous_to: "2026-12-27",
  totals,
  previous: { ...totals, minutes: 30, active_days: 2 },
  buckets: [{ from: "2026-12-28", minutes: 90, met: 1, planned: 1 }],
  by_journey: [{ journey_id: "j1", name: "Rust", accent: "indigo", minutes: 90 }],
  weekdays: [3, 0, 0, 0, 0, 0, 0],
  hours: Array.from({ length: 24 }, (_, hour) => (hour === 9 ? 3 : 0)),
  finished: 1,
  begun: 4,
  best_streak: 6,
  forecasts: [
    {
      journey_id: "j1",
      name: "Rust",
      method: "time",
      unit_label: "minutes",
      remaining: "600",
      pace: "30",
      weekly: false,
      predicted: "2027-01-17",
      required: null,
      deadline: null,
      behind: false,
    },
  ],
};

const notification = {
  id: "n1",
  kind: "streak",
  title: "Your 6-day streak is waiting",
  body: "Complete one small activity to keep it.",
  created_at: "2026-12-28T14:30:00Z",
  read_at: null,
  snoozed_until: null,
};

const reply = (body: unknown, status = 200) => ({
  status,
  headers: { "content-type": "application/json" },
  body: JSON.stringify(body),
});

async function open(section: string) {
  const writes: { method: string; path: string }[] = [];
  const reads: string[] = [];
  mockIPC((command, payload) => {
    if (command === "get_server_config") {
      return { url: "https://momentum.example.com", instanceId: "one", allowInsecure: false };
    }
    if (command === "auth_status") return { state: "signed_in", user };
    if (command !== "api_request") return null;
    const { request } = payload as { request: { method: string; path: string } };
    if (request.method !== "GET") {
      writes.push({ method: request.method, path: request.path });
      return reply(null, 204);
    }
    reads.push(request.path);
    if (request.path.startsWith("/api/v1/reports")) return reply(report);
    if (request.path === "/api/v1/notifications") {
      return reply({ items: [notification], unread: 1 });
    }
    if (request.path === "/api/v1/focus-sessions/current") return reply({ session: null });
    // Other pages, such as the one the app opens on, show an error and no more.
    return reply({ status: 404, code: "not_found", title: "Not found" }, 404);
  });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <App />
    </QueryClientProvider>,
  );
  const actor = userEvent.setup();
  if (section === "Analytics") {
    await actor.click(await screen.findByRole("link", { name: "Insights" }));
  }
  await actor.click(await screen.findByRole("link", { name: new RegExp(`^${section}`) }));
  return { actor, writes, reads };
}

describe("analytics and the inbox", () => {
  beforeEach(() => {
    window.history.replaceState(null, "", "/");
  });

  it("compares with the period before and can go back to it", async () => {
    const { actor, reads } = await open("Analytics");
    expect(await screen.findByText("1 h more than before")).toBeTruthy();
    expect(screen.getByText("3 of 4 targets met")).toBeTruthy();
    expect(screen.getByText(/Done around .* at 30 m a day\./)).toBeTruthy();
    await actor.click(screen.getByRole("button", { name: "Earlier" }));
    await waitFor(() => expect(reads).toContain("/api/v1/reports?period=week&date=2026-12-21"));
  });

  it("shows unread reminders and marks one done", async () => {
    const { actor, writes } = await open("Inbox");
    expect(await screen.findByText("Your 6-day streak is waiting")).toBeTruthy();
    await actor.click(screen.getByRole("button", { name: "Done" }));
    await waitFor(() =>
      expect(writes).toContainEqual({ method: "POST", path: "/api/v1/notifications/n1/read" }),
    );
  });
});
