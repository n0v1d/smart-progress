/** Typed wrappers around the Rust commands in src-tauri/src/commands.rs. */
import type { Meta } from "@momentum/shared-types";
import { invoke } from "@tauri-apps/api/core";

export interface ServerConfig {
  url: string;
  instanceId: string;
  allowInsecure: boolean;
}

export interface CheckedServer {
  url: string;
  meta: Meta;
}

export interface CommandError {
  code: string;
  message: string;
}

export function errorFrom(error: unknown): CommandError {
  if (typeof error === "object" && error !== null && "code" in error && "message" in error) {
    return { code: String(error.code), message: String(error.message) };
  }
  return { code: "unknown", message: String(error) };
}

export const getServerConfig = () => invoke<ServerConfig | null>("get_server_config");

export const checkServer = (url: string, allowInsecure: boolean) =>
  invoke<CheckedServer>("check_server", { url, allowInsecure });

export const saveServer = (url: string, allowInsecure: boolean) =>
  invoke<ServerConfig>("save_server", { url, allowInsecure });

export const forgetServer = () => invoke<void>("forget_server");
