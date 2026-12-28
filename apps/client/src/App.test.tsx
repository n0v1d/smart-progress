import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";

const meta = {
  service: "momentum",
  instance_id: "one",
  server_version: "0.1.0",
  api_version: 1,
  min_client_version: "0.1.0",
  setup_required: false,
  registration_open: false,
};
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
  freezes_per_month: 2,
  onboarded_at: "2026-12-28T00:00:00Z",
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
const signedIn = { state: "signed_in", user };
const saved = { url: "https://momentum.example.com", instanceId: "one", allowInsecure: false };

function renderApp() {
  const client = new QueryClient();
  render(
    <QueryClientProvider client={client}>
      <App />
    </QueryClientProvider>,
  );
  return userEvent.setup();
}

function response(body: object | undefined, status = 200) {
  return {
    status,
    headers: { "content-type": "application/json" },
    body: body === undefined ? "" : JSON.stringify(body),
  };
}
const metaResponse = (body: object) => response(body);

describe("first run", () => {
  it("tests a server before saving it", async () => {
    const calls: string[] = [];
    mockIPC((command) => {
      calls.push(command);
      if (command === "get_server_config") return null;
      if (command === "check_server") return { url: saved.url, meta };
      if (command === "save_server") return saved;
      if (command === "api_request") return metaResponse(meta);
      if (command === "auth_status") return { state: "signed_out" };
      throw new Error(`unexpected ${command}`);
    });
    const user = renderApp();

    await user.type(await screen.findByLabelText("Server address"), "momentum.example.com");
    await user.click(screen.getByRole("button", { name: "Test connection" }));
    expect(await screen.findByText("Server found and compatible")).toBeTruthy();
    expect(calls).not.toContain("save_server");

    await user.click(screen.getByRole("button", { name: "Use this server" }));
    expect(await screen.findByRole("heading", { name: "Sign in" })).toBeTruthy();
  });

  it("asks for an address before calling the core", async () => {
    mockIPC((command) => {
      if (command === "get_server_config") return null;
      throw new Error(`unexpected ${command}`);
    });
    const user = renderApp();

    await user.click(await screen.findByRole("button", { name: "Test connection" }));
    expect(await screen.findByText("Enter your server's address.")).toBeTruthy();
  });

  it("shows why a server was refused, and forgets it when the address changes", async () => {
    mockIPC((command) => {
      if (command === "get_server_config") return null;
      return Promise.reject({ code: "web_page", message: "The server returned a web page." });
    });
    const user = renderApp();
    const address = await screen.findByLabelText("Server address");

    await user.type(address, "example.com");
    await user.click(screen.getByRole("button", { name: "Test connection" }));
    expect((await screen.findByRole("alert")).textContent).toContain("web page");

    await user.type(address, ".au");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("offers the unencrypted option only for http addresses", async () => {
    mockIPC(() => null);
    const user = renderApp();
    const address = await screen.findByLabelText("Server address");

    expect(screen.queryByRole("checkbox")).toBeNull();
    await user.type(address, "http://homelab.local");
    expect(screen.getByRole("checkbox")).toBeTruthy();
  });
});

type Request = {
  method: string;
  path: string;
  body: string | null;
  headers: Record<string, string>;
};

/** A saved server whose answers come from `handle`, recording every command. */
function mockCore(
  status: object,
  handle: (command: string, args: Record<string, unknown>) => unknown = () => undefined,
) {
  const calls: { command: string; args: Record<string, unknown> }[] = [];
  mockIPC((command, payload) => {
    const args = (payload ?? {}) as Record<string, unknown>;
    calls.push({ command, args });
    const handled = handle(command, args);
    if (handled !== undefined) return handled;
    if (command === "get_server_config") return saved;
    if (command === "auth_status") return status;
    if (command === "api_request") {
      const { path } = requestOf(args);
      if (path === "/api/v1/journeys" || path === "/api/v1/categories") {
        return response({ items: [] });
      }
      if (path === "/api/v1/today") return response(emptyToday);
      return metaResponse(meta);
    }
    return null;
  });
  return calls;
}

const requestOf = (args: Record<string, unknown>) => args.request as Request;

describe("when the server is away at start", () => {
  const offline = { state: "offline", message: "Could not reach the server." };

  it("shows Offline and the reason", async () => {
    mockCore(offline, (command) =>
      command === "api_request"
        ? Promise.reject({ code: "unreachable", message: "Connection refused." })
        : undefined,
    );
    renderApp();

    expect(await screen.findByText("Offline")).toBeTruthy();
    expect(screen.getByText("Connection refused.")).toBeTruthy();
  });

  it("warns when the address now leads to another installation", async () => {
    mockCore(offline, (command) =>
      command === "api_request" ? metaResponse({ ...meta, instance_id: "two" }) : undefined,
    );
    renderApp();

    expect(await screen.findByText("Different server")).toBeTruthy();
  });

  it("asks before disconnecting", async () => {
    const calls = mockCore(offline);
    const user = renderApp();
    const forgotten = () => calls.some((call) => call.command === "forget_server");

    await user.click(await screen.findByRole("button", { name: "Change server" }));
    expect(forgotten()).toBe(false);

    await user.click(screen.getByRole("button", { name: "Disconnect" }));
    expect(await screen.findByDisplayValue(saved.url)).toBeTruthy();
    expect(forgotten()).toBe(true);
  });
});

describe("signing in", () => {
  const signedOut = { state: "signed_out" };

  it("sends what was typed to the core and opens the app", async () => {
    const calls = mockCore(signedOut, (command) =>
      command === "sign_in" ? signedIn.user : undefined,
    );
    const ui = renderApp();

    await ui.type(await screen.findByLabelText("Email"), "a@example.com");
    await ui.type(screen.getByLabelText("Password"), "a long password");
    await ui.click(screen.getByRole("button", { name: "Sign in" }));

    expect(await screen.findByRole("heading", { name: "Today" })).toBeTruthy();
    expect(calls.find((call) => call.command === "sign_in")?.args).toEqual({
      email: "a@example.com",
      password: "a long password",
    });
    expect(screen.queryByRole("button", { name: "Create an account" })).toBeNull();
  });

  it("shows why sign-in failed", async () => {
    mockCore(signedOut, (command) =>
      command === "sign_in"
        ? Promise.reject({ code: "invalid_credentials", message: "Wrong email or password" })
        : undefined,
    );
    const ui = renderApp();

    await ui.type(await screen.findByLabelText("Email"), "a@example.com");
    await ui.type(screen.getByLabelText("Password"), "nope");
    await ui.click(screen.getByRole("button", { name: "Sign in" }));

    expect((await screen.findByRole("alert")).textContent).toContain("Wrong email or password");
  });

  it("creates the administrator, then asks for preferences and a journey", async () => {
    const fresh = { ...user, onboarded_at: null };
    const calls = mockCore(signedOut, (command, args) => {
      if (command === "create_account") return fresh;
      if (command !== "api_request") return undefined;
      const { method, path, body } = requestOf(args);
      if (method === "PATCH") {
        return response(body?.includes("onboarding_complete") ? user : fresh);
      }
      if (path === "/api/v1/categories" || path === "/api/v1/journeys") {
        return response({ items: [] });
      }
      if (path === "/api/v1/today") return response(emptyToday);
      return metaResponse({ ...meta, setup_required: true });
    });
    const ui = renderApp();

    await ui.type(await screen.findByLabelText("Setup code"), "the-setup-code");
    await ui.type(screen.getByLabelText("Your name"), "Asha");
    await ui.type(screen.getByLabelText("Email"), "a@example.com");
    await ui.type(screen.getByLabelText("Password"), "short");
    await ui.click(screen.getByRole("button", { name: "Create account" }));
    expect(await screen.findByText("Use at least 10 characters.")).toBeTruthy();

    await ui.type(screen.getByLabelText("Password"), " but now long");
    await ui.click(screen.getByRole("button", { name: "Create account" }));
    expect(await screen.findByRole("heading", { name: "Set your preferences" })).toBeTruthy();
    expect(calls.find((call) => call.command === "create_account")?.args.account).toMatchObject({
      setupCode: "the-setup-code",
      displayName: "Asha",
    });

    await ui.click(screen.getByLabelText("Sat"));
    await ui.click(screen.getByLabelText("Sun"));
    await ui.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByRole("heading", { name: "Add your first journey" })).toBeTruthy();
    await ui.click(screen.getByRole("button", { name: "Skip for now" }));
    expect(await screen.findByRole("navigation", { name: "Main" })).toBeTruthy();

    const patches = calls
      .filter((call) => call.command === "api_request")
      .map((call) => requestOf(call.args))
      .filter((request) => request.method === "PATCH")
      .map((request) => JSON.parse(request.body ?? "{}"));
    expect(patches[0]).toMatchObject({ working_days: 31, active_limit: 5, week_start: 1 });
    expect(patches[0]).not.toHaveProperty("onboarding_complete");
    expect(patches[1]).toEqual({ onboarding_complete: true });
  });
});

describe("signed in", () => {
  const devices = {
    items: [device("d1", "Laptop", true), device("d2", "Old PC", false)],
  };

  function device(id: string, name: string, current: boolean) {
    return {
      id,
      name,
      current,
      platform: "macos",
      app_version: "0.1.0",
      created_at: "2026-12-01T10:00:00Z",
      last_seen_at: "2026-12-28T10:00:00Z",
    };
  }

  it("asks before signing another device out", async () => {
    const calls = mockCore(signedIn, (command, args) => {
      if (command !== "api_request") return undefined;
      const { method, path } = requestOf(args);
      if (method === "DELETE") return response(undefined, 204);
      return path === "/api/v1/devices" ? response(devices) : undefined;
    });
    const ui = renderApp();
    const deleted = () =>
      calls.filter((c) => c.command === "api_request" && requestOf(c.args).method === "DELETE");

    await ui.click(await screen.findByRole("link", { name: "Settings" }));

    await ui.click(await screen.findByRole("link", { name: "Devices" }));
    await screen.findByText("Old PC");
    expect(screen.getByText("This device")).toBeTruthy();

    // Only the other device can be signed out from this list.
    await ui.click(screen.getByRole("button", { name: "Sign out" }));
    expect(deleted()).toHaveLength(0);
    await ui.click(screen.getByRole("button", { name: "Sign out device" }));
    await vi.waitFor(() => expect(deleted()).toHaveLength(1));
    expect(requestOf(deleted()[0]?.args ?? {}).path).toBe("/api/v1/devices/d2");
  });

  it("returns to sign-in after signing out", async () => {
    const calls = mockCore(signedIn);
    const ui = renderApp();

    await ui.click(await screen.findByRole("link", { name: "Settings" }));

    await ui.click(await screen.findByRole("link", { name: "Account" }));
    await ui.click(screen.getByRole("button", { name: "Sign out" }));
    await ui.click(screen.getByRole("button", { name: "Sign out now" }));

    expect(await screen.findByRole("heading", { name: "Sign in" })).toBeTruthy();
    expect(calls.find((call) => call.command === "sign_out")?.args).toEqual({ everywhere: false });
  });

  it("leaves the app when this device is signed out elsewhere", async () => {
    let status: object = signedIn;
    mockCore(signedIn, (command) => (command === "auth_status" ? status : undefined));
    const client = new QueryClient();
    render(
      <QueryClientProvider client={client}>
        <App />
      </QueryClientProvider>,
    );
    await screen.findByRole("navigation", { name: "Main" });

    status = { state: "signed_out" };
    await client.refetchQueries({ queryKey: ["auth"] });

    expect(await screen.findByRole("heading", { name: "Sign in" })).toBeTruthy();
  });

  it("applies the chosen appearance", async () => {
    mockCore({ state: "signed_in", user: { ...user, theme: "dark" } });
    renderApp();

    await screen.findByRole("navigation", { name: "Main" });
    expect(document.documentElement.dataset.theme).toBe("dark");
  });
});
