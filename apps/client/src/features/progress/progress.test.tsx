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
  rewards: [
    { id: "r1", title: "Headphones", cost: 300, claimed_at: null, revision: 1 },
    { id: "r2", title: "A trip", cost: 9000, claimed_at: null, revision: 1 },
  ],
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
      return reply(progression.rewards[0]);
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

  it("shows the level, badges and what can be afforded", async () => {
    const { actor, writes } = await open();
    expect(await screen.findByText("Level 3", { selector: "span.text-2xl" })).toBeTruthy();
    expect(screen.getByText("250 XP to level 4")).toBeTruthy();
    expect(screen.getByText("12 of 30")).toBeTruthy();
    await actor.click(screen.getByRole("tab", { name: "Rewards" }));
    const [cheap, dear] = screen.getAllByRole("button", { name: "Claim" });
    expect(dear?.hasAttribute("disabled")).toBe(true);
    await actor.click(cheap as HTMLElement);
    await waitFor(() =>
      expect(writes).toContainEqual({ method: "POST", path: "/api/v1/rewards/r1/claim" }),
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
