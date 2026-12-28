/** Typed wrappers around the Rust commands in src-tauri/src/commands.rs. */
import type { Meta, User } from "@momentum/shared-types";
import { invoke } from "@tauri-apps/api/core";

export interface ServerConfig {
  url: string;
  instanceId: string;
  allowInsecure: boolean;
  deviceId?: string;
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

export type AuthStatus =
  | { state: "signed_out" }
  | { state: "signed_in"; user: User }
  | { state: "offline"; message: string; user?: User | null };

export interface NewAccount {
  email: string;
  password: string;
  displayName: string;
  timezone: string;
  /** Only for the first account on a new server. */
  setupCode?: string;
}

export const authStatus = () => invoke<AuthStatus>("auth_status");

export const signIn = (email: string, password: string) =>
  invoke<User>("sign_in", { email, password });

export const createAccount = (account: NewAccount) => invoke<User>("create_account", { account });

export const signOut = (everywhere: boolean) => invoke<void>("sign_out", { everywhere });

/** What the tray shows. The core counts on from here by itself. */
export interface TrayTimer {
  id: string;
  label: string;
  elapsedS: number;
  plannedS?: number | undefined;
  paused: boolean;
  /** A break rather than focus. */
  rest: boolean;
}

export const setTimer = (timer: TrayTimer | null) => invoke<void>("set_timer", { timer });

/** Saves into the Downloads folder and returns the name it was saved under. */
export const saveDownload = (name: string, data: string) =>
  invoke<string>("save_download", { name, data });

/**
 * Saves a copy of your data into the Downloads folder and returns the file's
 * name: everything as a zip, or one journey as JSON or CSV.
 */
export const exportData = (journey?: string, format?: "json" | "csv") =>
  invoke<string>("export_data", { journey: journey ?? null, format: format ?? null });

/** A change made here that the server has not accepted yet. */
export interface Waiting {
  id: string;
  label: string;
  state: "pending" | "conflict" | "failed";
  message?: string | null;
}

export interface Sync {
  online: boolean;
  waiting: Waiting[];
  /** Grows when what is on screen may be out of date. */
  version: number;
}

export const syncStatus = () => invoke<Sync | null>("sync_status");

export const syncResolve = (id: string, action: "retry" | "discard" | "overwrite") =>
  invoke<void>("sync_resolve", { id, action });

export const syncNow = () => invoke<void>("sync_now");

export interface DesktopSettings {
  closeToTray: boolean;
  launchAtStartup: boolean;
  quickShortcut: boolean;
}

export const takeLink = () => invoke<string | null>("take_link");

export const desktopSettings = () => invoke<DesktopSettings | null>("get_desktop_settings");

export const saveDesktopSettings = (settings: DesktopSettings) =>
  invoke<void>("set_desktop_settings", { settings });
