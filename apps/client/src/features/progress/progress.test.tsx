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
  gamification: true,
  onboarded_at: "2026-12-28T00:00:00Z",
};

const progression = {
  enabled: true,
  level: 3,
  xp: 350,
  xp_into_level: 50,
  xp_for_level: 300,
  today_xp: 25,
  balance: 350,
  news: [{ title: "Level 3", detail: "You reached a new level." }],
  achievements: [
    {
      code: "streak_30",
      title: "One month",
      description: "Keep a 30-day streak.",
      current: 12,
      target: 30,
      unlocked_at: null,
    },
  ],
  records: [{ label: "Longest day streak", value: "12 days", detail: null }],
  history: [{ id: "x1", title: "Rust: daily minimum", amount: 10, local_date: "2026-12-28" }],
  daily_limit: 100,
  shop: [
    {
      code: "streak_freeze",
      title: "Streak freeze",
      description: "Forgives a day.",
      price: 200,
      held: 1,
    },
    {
      code: "extra_break",
      title: "Extra break",
      description: "A second break in a month.",
      price: 2000,
      held: 0,
    },
  ],
  freezes: {
    day: 1,
    toward_day: 4,
    day_every: 10,
    streak_every: 3,
    journeys: [{ journey_id: "j1", name: "Rust", held: 2, toward: 1 }],
  },
};

const reply = (body: unknown, status = 200) => ({
  status,
  headers: { "content-type": "application/json" },
  body: JSON.stringify(body),
});

async function open() {
  const writes: { method: string; path: string }[] = [];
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
    if (request.path === "/api/v1/progression") return reply(progression);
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
  await actor.click(await screen.findByRole("link", { name: "Insights" }));
  await actor.click(await screen.findByRole("link", { name: "Achievements" }));
  return { actor, writes };
}

describe("achievements", () => {
  beforeEach(() => {
    window.history.replaceState(null, "", "/");
  });

  it("shows the level and badges", async () => {
    await open();
    expect(await screen.findByText("Level 3", { selector: "span.text-2xl" })).toBeTruthy();
    expect(screen.getByText("250 XP to level 4")).toBeTruthy();
    expect(screen.getByText("12 of 30")).toBeTruthy();
  });

  it("sells what can be afforded, after asking", async () => {
    const { actor, writes } = await open();
    await actor.click(await screen.findByRole("link", { name: "Shop" }));
    expect(await screen.findByText("2 freezes · 1/3 days")).toBeTruthy();
    const dear = screen.getByRole("button", { name: "Buy Extra break for 2000 XP" });
    expect(dear.hasAttribute("disabled")).toBe(true);
    await actor.click(screen.getByRole("button", { name: "Buy Streak freeze for 200 XP" }));
    expect(writes).toEqual([]);
    await actor.click(screen.getByRole("button", { name: "Spend 200 XP" }));
    await waitFor(() =>
      expect(writes).toContainEqual({ method: "POST", path: "/api/v1/purchases" }),
    );
  });

  it("celebrates once and can be dismissed", async () => {
    const { actor, writes } = await open();
    await actor.click(await screen.findByRole("button", { name: "Nice" }));
    await waitFor(() =>
      expect(writes).toContainEqual({ method: "POST", path: "/api/v1/progression/seen" }),
    );
  });
});
