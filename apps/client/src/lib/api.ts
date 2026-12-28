import { createApiClient, type Transport } from "@momentum/api-client";
import { invoke } from "@tauri-apps/api/core";

interface NativeResponse {
  status: number;
  headers: Record<string, string>;
  body: string;
}

/** Sends requests through the Rust core, which adds the server address. */
const desktopTransport: Transport = async (request) => {
  const url = new URL(request.url);
  const body = await request.text();
  const response = await invoke<NativeResponse>("api_request", {
    request: {
      method: request.method,
      path: `${url.pathname}${url.search}`,
      headers: Object.fromEntries(request.headers),
      body: body === "" ? null : body,
    },
  });
  // These statuses may not carry a body, not even an empty one.
  const bodiless = [204, 205, 304].includes(response.status);
  return new Response(bodiless ? null : response.body, {
    status: response.status,
    headers: response.headers,
  });
};

export const api = createApiClient(desktopTransport);
