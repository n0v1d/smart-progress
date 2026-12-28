import { createApiClient, type Transport } from "@momentum/api-client";
import type { Problem } from "@momentum/shared-types";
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

interface Result<T> {
  data?: T;
  error?: unknown;
  response: Response;
}

/** Turns the server's problem document into the same shape command errors have. */
function failure(result: Result<unknown>) {
  const problem = result.error as Partial<Problem> | undefined;
  return {
    code: problem?.code ?? "server_error",
    message:
      problem?.errors?.[0]?.message ??
      problem?.title ??
      `The server reported an error (HTTP ${result.response.status}).`,
  };
}

/** The body of a successful answer, or a thrown error. */
export async function dataFrom<T>(request: Promise<Result<T>>): Promise<T> {
  const result = await request;
  if (!result.response.ok || result.data === undefined) throw failure(result);
  return result.data;
}

/** For answers without a body. */
export async function ensureOk(request: Promise<Result<unknown>>): Promise<void> {
  const result = await request;
  if (!result.response.ok) throw failure(result);
}
