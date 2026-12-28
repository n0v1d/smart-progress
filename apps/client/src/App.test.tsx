import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { App } from "./App";

const meta = {
  service: "momentum",
  instance_id: "one",
  server_version: "0.1.0",
  api_version: 1,
  min_client_version: "0.1.0",
};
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

function metaResponse(body: object) {
  return {
    status: 200,
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  };
}

describe("first run", () => {
  it("tests a server before saving it", async () => {
    const calls: string[] = [];
    mockIPC((command) => {
      calls.push(command);
      if (command === "get_server_config") return null;
      if (command === "check_server") return { url: saved.url, meta };
      if (command === "save_server") return saved;
      if (command === "api_request") return metaResponse(meta);
      throw new Error(`unexpected ${command}`);
    });
    const user = renderApp();

    await user.type(await screen.findByLabelText("Server address"), "momentum.example.com");
    await user.click(screen.getByRole("button", { name: "Test connection" }));
    expect(await screen.findByText("Server found and compatible")).toBeTruthy();
    expect(calls).not.toContain("save_server");

    await user.click(screen.getByRole("button", { name: "Use this server" }));
    expect(await screen.findByText("Connected")).toBeTruthy();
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

describe("with a saved server", () => {
  it("shows Offline when it cannot be reached", async () => {
    mockIPC((command) => {
      if (command === "get_server_config") return saved;
      return Promise.reject({ code: "unreachable", message: "Could not reach the server." });
    });
    renderApp();

    expect(await screen.findByText("Offline")).toBeTruthy();
    expect(screen.getByText("Could not reach the server.")).toBeTruthy();
  });

  it("warns when the address now leads to another installation", async () => {
    mockIPC((command) => {
      if (command === "get_server_config") return saved;
      return metaResponse({ ...meta, instance_id: "two" });
    });
    renderApp();

    expect(await screen.findByText("Different server")).toBeTruthy();
  });

  it("asks before disconnecting", async () => {
    const calls: string[] = [];
    mockIPC((command) => {
      calls.push(command);
      if (command === "get_server_config") return saved;
      if (command === "forget_server") return null;
      return metaResponse(meta);
    });
    const user = renderApp();

    await user.click(await screen.findByRole("button", { name: "Change server" }));
    expect(calls).not.toContain("forget_server");

    await user.click(screen.getByRole("button", { name: "Disconnect" }));
    expect(await screen.findByDisplayValue(saved.url)).toBeTruthy();
  });
});
