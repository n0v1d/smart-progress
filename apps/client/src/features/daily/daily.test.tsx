import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "../../App";

const user = {
  id: "u1",
  email: "a@example.com",
  display_name: "Asha",
  role: "admin",
  timezone: "Asia/Kolkata",
  week_start: 1,
  working_days: 127,
  active_limit: 5,
  theme: "system",
  gamification: false,
  onboarded_at: "2026-12-01T00:00:00Z",
};

function journey(id: string, name: string, today: object = {}) {
  return {
    id,
    name,
    description: "",
    motivation: "Because I want to edit films",
    next_action: "Lecture 27",
    icon: "video",
    accent: "indigo",
    priority: "normal",
    status: "active",
    next_statuses: ["paused", "completed"],
    category: null,
    cover_file_id: null,
    start_date: "2026-12-01",
    deadline: null,
    completed_at: null,
    revision: 1,
    metric: {
      id: `m-${id}`,
      method: "count",
      kinds: ["add", "set", "correct"],
      unit_label: "videos",
      start_value: "26",
      target_value: "100",
      current: "26",
      percent: 26,
      remaining: "74",
      revision: 4,
    },
    other_metrics: [],
    schedule: {
      mode: "weekdays",
      weekdays: 127,
      times_per_week: null,
      full_target: "3",
      min_target: "1",
      weekly_target: null,
    },
    streak: { current: 12, best: 20, unit: "days" },
    week: null,
    consistency: 90,
    neglected: false,
    nearly_done: false,
    next_task: null,
    today: {
      date: "2026-12-28",
      credit: "0",
      scheduled: true,
      status: "pending",
      left_min: "1",
      left_full: "3",
      full_target: "3",
      min_target: "1",
      min_mark: 27,
      full_mark: 29,
      ...today,
    },
    links: [],
  };
}

const today = {
  date: "2026-12-28",
  day_off: null,
  day_freezes: 1,
  toward_day_freeze: 3,
  allowance: { breaks_left: 1, most_days: 4 },
  start_here: "j1",
  items: [
    { group: "scheduled", journey: journey("j1", "Video course") },
    {
      group: "scheduled",
      journey: journey("j2", "Reading", {
        credit: "1",
        status: "met_min",
        left_min: "0",
        left_full: "2",
      }),
    },
  ],
  completion_full: 16,
  completion_min: 50,
  planned: 2,
  met_min: 1,
  met_full: 0,
  global_streak: { current: 4, best: 9, unit: "days" },
  upcoming: [
    {
      from: "2026-12-30",
      to: "2027-01-02",
      kind: "vacation",
      journey_id: null,
      journey_name: null,
      moved_from: null,
    },
  ],
};

const dashboard = {
  date: "2026-12-28",
  global_streak: { current: 4, best: 9, unit: "days" },
  perfect_streak: { current: 1, best: 3, unit: "days" },
  weekly_streak: { current: 2, best: 2, unit: "weeks" },
  day_freezes: 2,
  toward_day_freeze: 3,
  completion_full: 16,
  planned: 2,
  met_min: 1,
  week: { planned: 2, met: 1, entries: 3, minutes: "90" },
  continue_journey: journey("j1", "Video course"),
  deadlines: [{ id: "j1", name: "Video course", deadline: "2027-01-02", days_left: 5 }],
  completed: [],
  neglected: [],
  nearly_done: [],
  next_actions: [{ id: "j1", name: "Video course", step: "Watch lesson 27" }],
};

interface Sent {
  method: string;
  path: string;
  body: Record<string, unknown>;
}

const reply = (body: unknown, status = 200) => ({
  status,
  headers: { "content-type": "application/json" },
  body: body === undefined ? "" : JSON.stringify(body),
});

function start() {
  const writes: Sent[] = [];
  mockIPC((command, payload) => {
    if (command === "get_server_config") {
      return { url: "https://momentum.example.com", instanceId: "one", allowInsecure: false };
    }
    if (command === "auth_status") return { state: "signed_in", user };
    if (command !== "api_request") return null;
    const { request } = payload as {
      request: { method: string; path: string; body: string | null };
    };
    const { method, path } = request;
    const body = request.body ? JSON.parse(request.body) : {};
    if (method !== "GET") {
      writes.push({ method, path, body });
      if (path === "/api/v1/progress-events") {
        const event = { ...body, local_date: "2026-12-28" };
        return reply({ journey: journey("j1", "Video course"), event }, 201);
      }
      if (path.endsWith("/void")) return reply(journey("j1", "Video course"));
      return reply(undefined, 204);
    }
    if (path === "/api/v1/today") return reply(today);
    if (path === "/api/v1/dashboard") return reply(dashboard);
    if (path === "/api/v1/categories") return reply({ items: [] });
    if (path.startsWith("/api/v1/heatmap")) {
      return reply({
        from: "2026-12-01",
        to: "2026-12-28",
        days: [{ date: "2026-12-27", level: 3, mark: null }],
      });
    }
    return reply({
      date: "2026-12-27",
      day_off: null,
      minutes: "45",
      journeys: [
        {
          id: "j1",
          name: "Video course",
          icon: "video",
          accent: "indigo",
          method: "count",
          unit_label: "videos",
          status: "met_full",
          credit: "3",
          full_target: "3",
          min_target: "1",
          off: null,
          tasks: [],
          entries: [
            {
              id: "e1",
              kind: "add",
              amount: "3",
              method: "count",
              unit_label: "videos",
              note: "Colour grading",
              occurred_at: "2026-12-27T10:00:00Z",
            },
          ],
        },
      ],
    });
  });
  render(
    <QueryClientProvider client={new QueryClient()}>
      <App />
    </QueryClientProvider>,
  );
  return { writes, ui: userEvent.setup() };
}

const section = (name: string) => screen.getByRole("region", { name });

describe("today", () => {
  beforeEach(() => localStorage.clear());

  it("says where to start and what is left", async () => {
    start();

    const first = await screen.findByRole("region", { name: "Start here" });
    expect(within(first).getByText("Video course")).toBeTruthy();
    expect(first.textContent).toContain("0 of 3 videos");
    expect(within(first).getByText("12-day streak")).toBeTruthy();
    expect(first.textContent).toContain("Lecture 27");
    expect(within(section("Then")).getByText("Reading")).toBeTruthy();
    expect(screen.getByText(/vacation on/)).toBeTruthy();
  });

  it("counts a met minimum as done in minimum effort mode", async () => {
    const { ui } = start();

    await ui.click(await screen.findByLabelText(/Minimum effort mode/));
    expect(within(section("Done today")).getByText("Reading")).toBeTruthy();
    expect(screen.getByText("50%")).toBeTruthy();
  });

  it("can take back a quick +1", async () => {
    const { writes, ui } = start();

    await ui.click(await screen.findByRole("button", { name: "Add 1 to Video course" }));
    await ui.click(await screen.findByRole("button", { name: "Undo" }));
    await vi.waitFor(() => expect(writes).toHaveLength(2));
    expect(writes[1]?.path).toBe(`/api/v1/progress-events/${writes[0]?.body.id}/void`);
  });

  it("plans a rest day for one journey", async () => {
    const { writes, ui } = start();

    await ui.click(await screen.findByRole("button", { name: "Not today: Video course" }));
    await ui.click(screen.getByRole("button", { name: "Rest today" }));
    await vi.waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]).toEqual({
      method: "POST",
      path: "/api/v1/day-exceptions",
      body: { from: "2026-12-28", to: "2026-12-28", kind: "rest", journey_id: "j1" },
    });
  });

  it("removes planned days off", async () => {
    const { writes, ui } = start();

    await ui.click(await screen.findByRole("button", { name: /^Remove Everything/ }));
    await vi.waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]?.method).toBe("DELETE");
    expect(writes[0]?.path).toBe("/api/v1/day-exceptions?from=2026-12-30&to=2027-01-02");
  });
});

describe("dashboard", () => {
  it("shows streaks and what happened on a chosen day", async () => {
    const { ui } = start();

    await ui.click(await screen.findByRole("link", { name: "Insights" }));
    expect((await screen.findByRole("region", { name: "Streaks" })).textContent).toContain(
      "2 day freezes held",
    );
    expect(section("This week").textContent).toContain("1/2Sessions met3Entries");

    await ui.click(
      await screen.findByRole("button", { name: /(27 Dec|Dec 27),? 2026: a full day/ }),
    );
    expect(await screen.findByText(/Colour grading/)).toBeTruthy();
  });
});
