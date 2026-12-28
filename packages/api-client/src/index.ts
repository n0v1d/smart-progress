import type { paths } from "@momentum/shared-types";
import createClient from "openapi-fetch";

/**
 * How a request reaches the server. The desktop app passes one that goes through
 * the Rust core; a web build would pass the browser's `fetch`.
 */
export type Transport = (request: Request) => Promise<Response>;

/** The host is chosen by the transport, so the client only deals in paths. */
export const PLACEHOLDER_ORIGIN = "http://momentum.invalid";

export function createApiClient(transport: Transport) {
  return createClient<paths>({ baseUrl: PLACEHOLDER_ORIGIN, fetch: transport });
}

export type ApiClient = ReturnType<typeof createApiClient>;
