import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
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

const journey = {
  id: "j1",
  name: "Video course",
  description: "",
  motivation: "",
  next_action: "",
  icon: "video",
  accent: "indigo",
  priority: "normal",
  status: "active",
  next_statuses: ["paused", "completed"],
  category: null,
  cover_file_id: null,
  start_date: "2026-12-28",
  deadline: null,
  completed_at: null,
  revision: 1,
  metric: {
    id: "m1",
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
  schedule: null,
  streak: null,
  week: null,
  consistency: null,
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
  },
  links: [],
};

const emptyToday = {
  date: "2026-12-28",
  day_off: null,
  start_here: null,
  items: [],
  completion_full: null,
  completion_min: null,
  planned: 0,
  met_min: 0,
  met_full: 0,
  global_streak: { current: 0, best: 0, unit: "days" },
  upcoming: [],
};
const emptyRange = { from: "2026-12-01", to: "2026-12-28" };

interface Sent {
  method: string;
  path: string;
  body: Record<string, unknown>;
  key: string | undefined;
}

const reply = (body: unknown, status = 200) => ({
  status,
  headers: { "content-type": "application/json" },
  body: JSON.stringify(body),
});

/** A signed-in app on the Journeys page. `handle` answers writes; reads show one journey. */
async function start(handle: (sent: Sent) => unknown, journeys: object[] = [journey]) {
  const writes: Sent[] = [];
  mockIPC((command, payload) => {
    if (command === "get_server_config") {
      return { url: "https://momentum.example.com", instanceId: "one", allowInsecure: false };
    }
    if (command === "auth_status") return { state: "signed_in", user };
    if (command === "export_data") return "momentum-journey.csv";
    if (command !== "api_request") return null;
    const { request } = payload as {
      request: { method: string; path: string; body: string | null; headers: object };
    };
    const headers = request.headers as Record<string, string>;
    const sent: Sent = {
      method: request.method,
      path: request.path,
      body: request.body ? JSON.parse(request.body) : {},
      key: headers["idempotency-key"],
    };
    if (sent.method !== "GET") {
      writes.push(sent);
      return handle(sent);
    }
    if (sent.path === "/api/v1/today") return reply(emptyToday);
    if (sent.path.startsWith("/api/v1/heatmap")) return reply({ ...emptyRange, days: [] });
    if (sent.path === "/api/v1/journeys") return reply({ items: journeys });
    if (sent.path === "/api/v1/categories") return reply({ items: [] });
    if (sent.path.includes("/history")) return reply({ items: [], next_cursor: null });
    if (sent.path === "/api/v1/focus-sessions/current") return reply({ session: null });
    if (sent.path.startsWith("/api/v1/focus-sessions")) {
      return reply({ items: [], total_s: 0, today_s: 0, pomodoros_today: 0 });
    }
    if (sent.path.startsWith("/api/v1/journal")) return reply({ items: [], more: false });
    if (sent.path.startsWith("/api/v1/timeline")) return reply({ items: [], more: false });
    if (sent.path.endsWith("/tasks")) return reply({ items: [], journey });
    if (sent.path.endsWith("/milestones")) return reply({ items: [], overall: null, journey });
    return reply(journeys[0] ?? journey);
  });
  render(
    <QueryClientProvider client={new QueryClient()}>
      <App />
    </QueryClientProvider>,
  );
  const ui = userEvent.setup();
  await ui.click(await screen.findByRole("link", { name: "Journeys" }));
  return { writes, ui };
}

const logged = (sent: Sent) =>
  reply({ journey, event: { ...sent.body, local_date: "2026-12-28" } }, 201);

describe("journeys", () => {
  it("creates 26 of 100 videos with the user's working days as the plan", async () => {
    const { writes, ui } = await start(() => reply(journey, 201), []);

    await ui.click(await screen.findByRole("button", { name: "Create your first journey" }));
    await ui.type(screen.getByLabelText("Name"), "Video course");
    await ui.type(screen.getByLabelText("Already done"), "26");
    await ui.type(screen.getByLabelText("Total"), "100");
    await ui.type(screen.getByLabelText("Full amount a day"), "3");
    await ui.type(screen.getByLabelText("Minimum on a bad day"), "1");
    await ui.click(screen.getByRole("button", { name: "Create journey" }));

    await vi.waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]?.key).toBeTruthy();
    expect(writes[0]?.body).toMatchObject({
      method: "count",
      status: "active",
      details: {
        start_value: "26",
        target_value: "100",
        unit_label: "videos",
        schedule: { mode: "weekdays", weekdays: 31, full_target: "3", min_target: "1" },
      },
    });
  });

  it("takes several tasks while creating a journey", async () => {
    const { writes, ui } = await start(() => reply(journey, 201), []);

    await ui.click(await screen.findByRole("button", { name: "Create your first journey" }));
    await ui.type(screen.getByLabelText("Name"), "Launch");
    await ui.click(screen.getByRole("radio", { name: "Tasks" }));
    await ui.type(screen.getByLabelText("Task 1"), "Outline{Enter}");
    await ui.type(await screen.findByLabelText("Task 2"), "Write");
    await ui.click(screen.getByRole("button", { name: "Add task" }));
    await ui.click(screen.getByRole("button", { name: "Create journey" }));

    await vi.waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]?.body).toMatchObject({
      method: "tasks",
      details: { tasks: ["Outline", "Write"] },
    });
  });

  it("stores time goals typed in hours as minutes", async () => {
    const { writes, ui } = await start(() => reply(journey, 201), []);

    await ui.click(await screen.findByRole("button", { name: "Create your first journey" }));
    await ui.type(screen.getByLabelText("Name"), "Programming");
    await ui.click(screen.getByRole("radio", { name: "Time" }));
    await ui.type(screen.getByLabelText("Total (hours)"), "100");
    await ui.click(screen.getByRole("button", { name: "Create journey" }));

    await vi.waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]?.body).toMatchObject({
      details: { unit_label: "minutes", target_value: "6000", schedule: null },
    });
  });

  it("retries +1 with the same key, and uses a new one for the next", async () => {
    let fail = true;
    const { writes, ui } = await start((sent) => {
      if (!fail) return logged(sent);
      fail = false;
      return Promise.reject({ code: "timeout", message: "The server took too long." });
    });
    const add = () => screen.getByRole("button", { name: "Add 1 to Video course" });

    await screen.findByText("Video course");
    await ui.click(add());
    expect((await screen.findByRole("alert")).textContent).toContain("Not saved");

    await ui.click(add());
    await vi.waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
    await ui.click(add());
    await vi.waitFor(() => expect(writes).toHaveLength(3));

    const [first, retry, next] = writes;
    expect(retry?.key).toBe(first?.key);
    expect(retry?.body).toEqual(first?.body);
    expect(next?.key).not.toBe(first?.key);
    expect(first?.body).toMatchObject({ id: first?.key, kind: "add", amount: "1" });
  });

  it("sends the revision it saw when setting a total", async () => {
    const { writes, ui } = await start(logged);

    await ui.click(await screen.findByRole("link", { name: /Video course/ }));
    expect(await screen.findByText("26 of 100 videos")).toBeTruthy();
    await ui.selectOptions(screen.getByLabelText("What to record"), "set");
    await ui.type(screen.getByLabelText("Amount in videos"), "40");
    await ui.click(screen.getByRole("button", { name: "Log" }));

    await vi.waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]?.body).toMatchObject({ kind: "set", amount: "40", base_revision: 4 });
    expect((await screen.findByRole("status")).textContent).toContain("Total is now 40 videos");
  });

  it("shows the new total after an undo", async () => {
    const showing = (current: string) => ({
      ...journey,
      metric: { ...journey.metric, current },
    });
    const { writes, ui } = await start((sent) =>
      sent.path.endsWith("/void")
        ? reply(showing("26"))
        : reply({ journey: showing("28"), event: { ...sent.body } }, 201),
    );

    await ui.click(await screen.findByRole("link", { name: /Video course/ }));
    await ui.type(await screen.findByLabelText("Amount in videos"), "2");
    await ui.click(screen.getByRole("button", { name: "Log" }));
    expect(await screen.findByText("28 of 100 videos")).toBeTruthy();

    await ui.click(screen.getByRole("button", { name: "Undo" }));
    expect(await screen.findByText("26 of 100 videos")).toBeTruthy();
    expect(writes.at(-1)?.path).toBe(`/api/v1/progress-events/${writes[0]?.key}/void`);
  });

  it("asks before deleting", async () => {
    const { writes, ui } = await start(() => ({ status: 204, headers: {}, body: "" }));

    await ui.click(await screen.findByRole("link", { name: /Video course/ }));
    await ui.click(await screen.findByRole("tab", { name: "Manage" }));
    await ui.click(screen.getByRole("button", { name: "Delete" }));
    expect(writes).toHaveLength(0);
    const confirm = screen.getAllByRole("button", { name: "Delete" }).at(-1);
    await ui.click(confirm as HTMLElement);

    await vi.waitFor(() => expect(writes[0]?.method).toBe("DELETE"));
    expect(writes[0]?.key).toBeTruthy();
  });

  it("warns before pausing would end a streak", async () => {
    const running = { ...journey, streak: { current: 9, best: 9, unit: "days" } };
    const { writes, ui } = await start(() => reply(running), [running]);

    await ui.click(await screen.findByRole("link", { name: /Video course/ }));
    await ui.click(await screen.findByRole("tab", { name: "Manage" }));
    await ui.click(screen.getByRole("button", { name: "Pause" }));
    expect(screen.getByRole("alertdialog").textContent).toContain("9-day streak");
    expect(writes).toHaveLength(0);
  });

  it("exports the history of one journey", async () => {
    const { ui } = await start(() => reply(journey));

    await ui.click(await screen.findByRole("link", { name: /Video course/ }));
    await ui.click(await screen.findByRole("tab", { name: "Manage" }));
    await ui.click(screen.getByRole("button", { name: "History as CSV" }));

    expect(await screen.findByText(/Saved to Downloads as/)).toBeTruthy();
  });
});
