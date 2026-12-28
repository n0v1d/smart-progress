import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter, useLocation } from "react-router";
import { beforeEach, describe, expect, it } from "vitest";
import { ThisComputer } from "../settings/ThisComputer";
import { CommandPalette, Shortcuts } from "./CommandPalette";

const reply = (body: object, status = 200) => ({
  status,
  headers: { "content-type": "application/json" },
  body: JSON.stringify(body),
});

function Where() {
  return <p>at {useLocation().pathname}</p>;
}

function show(children: React.ReactNode) {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <MemoryRouter>
        {children}
        <Where />
      </MemoryRouter>
    </QueryClientProvider>,
  );
  return userEvent.setup();
}

const journey = {
  id: "j1",
  name: "Video course",
  status: "active",
  metric: { id: "m1", method: "count" },
};

describe("search", () => {
  it("logs one more from the keyboard", async () => {
    const sent: { path: string; body: unknown }[] = [];
    let closed = false;
    mockIPC((_, payload) => {
      const { request } = payload as { request: { path: string; body?: string } };
      if (request.path === "/api/v1/journeys") return reply({ items: [journey] });
      sent.push({ path: request.path, body: JSON.parse(request.body ?? "null") });
      return reply({ journey, event: {} }, 201);
    });
    const actor = show(
      <CommandPalette
        onClose={() => {
          closed = true;
        }}
      />,
    );

    await screen.findByRole("option", { name: "Add 1 to Video course" });
    await actor.type(screen.getByRole("combobox", { name: "Search" }), "add 1{Enter}");

    await waitFor(() => expect(closed).toBe(true));
    expect(sent[0]?.path).toBe("/api/v1/progress-events");
    expect(sent[0]?.body).toMatchObject({ metric_id: "m1", kind: "add", amount: "1" });
  });
});

describe("shortcuts and links", () => {
  it("open screens", async () => {
    let asked: string | null = "/journeys/j1";
    mockIPC(() => {
      const to = asked;
      asked = null;
      return to;
    });
    const actor = show(<Shortcuts paths={["/today", "/journeys"]} onSearch={() => {}} />);

    // What a link asked for before the screen existed.
    expect(await screen.findByText("at /journeys/j1")).toBeTruthy();

    await actor.keyboard("{Meta>}2{/Meta}");
    expect(screen.getByText("at /journeys")).toBeTruthy();

    asked = "/focus";
    window.dispatchEvent(new Event("momentum:go"));
    expect(await screen.findByText("at /focus")).toBeTruthy();
  });
});

describe("this computer", () => {
  beforeEach(() => localStorage.clear());

  it("saves a switch and changes the colour", async () => {
    let settings = { closeToTray: true, launchAtStartup: false, quickShortcut: false };
    mockIPC((command, payload) => {
      if (command === "set_desktop_settings") {
        settings = (payload as { settings: typeof settings }).settings;
        return null;
      }
      return settings;
    });
    const actor = show(<ThisComputer />);

    await actor.click(await screen.findByLabelText("Open when this computer starts"));
    await waitFor(() => expect(settings.launchAtStartup).toBe(true));

    await actor.click(screen.getByRole("radio", { name: "ocean" }));
    expect(document.documentElement.dataset.palette).toBe("ocean");
    expect(localStorage.getItem("momentum.palette")).toBe("ocean");
  });
});
