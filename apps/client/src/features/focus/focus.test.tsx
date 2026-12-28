import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { App } from "../../App";
import { formatClock } from "./queries";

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

const session = {
  id: "s1",
  journey_id: null,
  journey_name: null,
  task_id: null,
  task_title: null,
  mode: "pomodoro",
  planned_s: 1500,
  state: "running",
  elapsed_s: 0,
  started_at: "2026-12-28T10:00:00Z",
  ended_at: null,
  local_date: null,
  note: "",
  revision: 1,
};

const entry = {
  id: "e1",
  journey_id: null,
  journey_name: null,
  completed: "Wired the sensor",
  learned: "",
  problems: "",
  solutions: "",
  body: "<img src=x onerror=alert(1)> **bold**",
  next_action: "",
  confidence: null,
  minutes: null,
  occurred_at: "2026-12-28T10:00:00Z",
  local_date: "2026-12-28",
  revision: 1,
  files: [],
};

interface Sent {
  method: string;
  path: string;
  body: Record<string, unknown>;
}

const reply = (body: unknown, status = 200) => ({
  status,
  headers: { "content-type": "application/json" },
  body: JSON.stringify(body),
});

/** A signed-in app on one section. `current` is the session the server reports. */
async function open(section: string, current: () => object | null) {
  const writes: Sent[] = [];
  const reads: string[] = [];
  const tray: unknown[] = [];
  mockIPC((command, payload) => {
    if (command === "get_server_config") {
      return { url: "https://momentum.example.com", instanceId: "one", allowInsecure: false };
    }
    if (command === "auth_status") return { state: "signed_in", user };
    if (command === "set_timer") {
      tray.push((payload as { timer: unknown }).timer);
      return null;
    }
    if (command !== "api_request") return null;
    const { request } = payload as {
      request: { method: string; path: string; body: string | null };
    };
    const sent = {
      method: request.method,
      path: request.path,
      body: request.body ? JSON.parse(request.body) : {},
    };
    if (sent.method !== "GET") {
      writes.push(sent);
      if (sent.path.startsWith("/api/v1/journal")) return reply(entry, 201);
      return reply({ ...session, state: "finished" }, 200);
    }
    reads.push(sent.path);
    if (sent.path === "/api/v1/focus-sessions/current") return reply({ session: current() });
    if (sent.path.startsWith("/api/v1/focus-sessions")) {
      return reply({ items: [], total_s: 0, today_s: 0, pomodoros_today: 4 });
    }
    if (sent.path.startsWith("/api/v1/journal")) return reply({ items: [entry], more: false });
    if (sent.path.startsWith("/api/v1/timeline")) {
      const item = {
        kind: "focus",
        id: "s1",
        journey_id: null,
        journey_name: null,
        at: "2026-12-28T10:00:00Z",
        local_date: "2026-12-28",
        title: "",
        detail: "Read the datasheet",
        amount: "1500",
        unit: null,
        method: null,
        entry_kind: null,
      };
      return reply({ items: [item], more: false });
    }
    if (sent.path === "/api/v1/journeys") return reply({ items: [] });
    return reply({}, 404);
  });
  render(
    <QueryClientProvider client={new QueryClient()}>
      <App />
    </QueryClientProvider>,
  );
  const ui = userEvent.setup();
  if (section === "Timeline") await ui.click(await screen.findByRole("link", { name: "Insights" }));
  await ui.click(await screen.findByRole("link", { name: section }));
  return { writes, reads, tray, ui };
}

beforeEach(() => localStorage.clear());

describe("focus", () => {
  it("writes the time as a clock", () => {
    expect(formatClock(59)).toBe("00:59");
    expect(formatClock(3723)).toBe("1:02:03");
  });

  it("starts a pomodoro of the usual length", async () => {
    const { writes, ui } = await open("Focus", () => null);

    await ui.click(await screen.findByRole("button", { name: "Start focusing" }));

    expect(writes[0]).toMatchObject({
      path: "/api/v1/focus-sessions",
      body: { mode: "pomodoro", planned_minutes: 25, journey_id: null, task_id: null },
    });
  });

  it("shows a running session and tells the tray", async () => {
    const { writes, tray, ui } = await open("Focus", () => ({ ...session, elapsed_s: 60 }));

    expect((await screen.findByRole("timer")).textContent).toBe("24:00");
    await waitFor(() =>
      expect(tray.at(-1)).toMatchObject({ id: "s1", plannedS: 1500, paused: false }),
    );
    await ui.click(screen.getByRole("button", { name: "Pause" }));

    expect(writes[0]?.path).toBe("/api/v1/focus-sessions/s1/pause");
  });

  it("ends a countdown when its time is up and suggests a long break", async () => {
    let running = true;
    const { writes } = await open("Focus", () =>
      running ? { ...session, elapsed_s: 1500 } : null,
    );
    await screen.findByRole("timer");

    await waitFor(() => expect(writes[0]?.path).toBe("/api/v1/focus-sessions/s1/stop"), {
      timeout: 4000,
    });
    running = false;

    // The fourth pomodoro of the day earns the long one.
    expect(
      await screen.findByRole("button", { name: "Start 15 minute break" }, { timeout: 4000 }),
    ).toBeDefined();
  });
});

describe("journal and timeline", () => {
  it("saves what was learned and shows notes without raw HTML", async () => {
    const { writes, ui } = await open("Journal", () => null);

    expect(await screen.findByText("bold")).toBeDefined();
    expect(document.querySelector("img")).toBeNull();
    await ui.click(screen.getByRole("button", { name: "New entry" }));
    await ui.type(screen.getByLabelText("What I learned"), "Pull-ups matter");
    await ui.type(screen.getByLabelText("Next action"), "Add the resistor");
    await ui.click(screen.getByRole("button", { name: "Save entry" }));

    expect(writes[0]).toMatchObject({
      path: "/api/v1/journal",
      body: { learned: "Pull-ups matter", next_action: "Add the resistor", journey_id: null },
    });
  });

  it("searches the timeline", async () => {
    const { reads, ui } = await open("Timeline", () => null);

    expect(await screen.findByText("Focused 25 m")).toBeDefined();
    await ui.type(screen.getByLabelText("Search"), "datasheet");

    await waitFor(() => expect(reads.some((path) => path.includes("q=datasheet"))).toBe(true));
  });
});
