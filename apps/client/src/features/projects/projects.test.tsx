import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { App } from "../../App";

const user = {
  id: "u1",
  email: "a@example.com",
  display_name: "Asha",
  role: "admin",
  timezone: "Asia/Kolkata",
  week_start: 1,
  working_days: 31,
  active_limit: 1,
  theme: "system",
  freezes_per_month: 2,
  gamification: false,
  onboarded_at: "2026-12-28T00:00:00Z",
};

const idea = {
  id: "i1",
  name: "Smart mirror",
  description: "",
  category: null,
  priority: "normal",
  icon: "cpu",
  accent: "violet",
  links: [],
  difficulty: "hard",
  estimated_cost: "4500",
  currency: "INR",
  skills: ["soldering"],
  notes: "",
  revision: 3,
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

async function openIdeas(handle: (sent: Sent) => unknown) {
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
    const sent = {
      method: request.method,
      path: request.path,
      body: request.body ? JSON.parse(request.body) : {},
    };
    if (sent.method !== "GET") {
      writes.push(sent);
      return handle(sent);
    }
    if (sent.path === "/api/v1/ideas") {
      return reply({ items: [idea], active: 1, active_limit: 1 });
    }
    if (sent.path === "/api/v1/categories") return reply({ items: [] });
    return reply({ items: [] }, 404);
  });
  render(
    <QueryClientProvider client={new QueryClient()}>
      <App />
    </QueryClientProvider>,
  );
  const ui = userEvent.setup();
  await ui.click(await screen.findByRole("link", { name: "Ideas" }));
  return { writes, ui };
}

describe("idea vault", () => {
  it("saves an idea with its cost and skills", async () => {
    const { writes, ui } = await openIdeas(() => reply(idea, 201));

    await ui.click(await screen.findByRole("button", { name: "New idea" }));
    await ui.type(screen.getByLabelText("Title"), "Plant monitor");
    await ui.type(screen.getByLabelText("Estimated cost"), "800");
    await ui.type(screen.getByLabelText("Skills it needs"), "soldering, CAD");
    await ui.click(screen.getByRole("button", { name: "Save idea" }));

    expect(writes[0]).toMatchObject({
      path: "/api/v1/ideas",
      body: {
        name: "Plant monitor",
        estimated_cost: "800",
        currency: "INR",
        skills: ["soldering", "CAD"],
      },
    });
  });

  it("warns at the active limit and shows the server's refusal", async () => {
    const { writes, ui } = await openIdeas(() =>
      reply({ status: 409, code: "active_limit_reached", title: "You are at your limit" }, 409),
    );

    expect(await screen.findByText(/which is your limit/)).toBeDefined();
    await ui.click(screen.getByRole("button", { name: "Start Smart mirror" }));
    await ui.click(await screen.findByRole("button", { name: "Start journey" }));

    expect(await screen.findByText("You are at your limit")).toBeDefined();
    expect(writes[0]).toMatchObject({
      path: "/api/v1/ideas/i1/start",
      body: { base_revision: 3, status: "active", details: { name: "Smart mirror" } },
    });
  });
});
