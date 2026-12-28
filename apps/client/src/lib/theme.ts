import { getCurrentWindow } from "@tauri-apps/api/window";

export type Theme = "system" | "light" | "dark";

/** Applies the chosen appearance to the page and to the window's title bar. */
export function applyTheme(theme: string) {
  const chosen = theme === "light" || theme === "dark" ? theme : null;
  if (chosen) document.documentElement.dataset.theme = chosen;
  else delete document.documentElement.dataset.theme;
  try {
    // Cosmetic, so a failure is not worth interrupting anyone for.
    getCurrentWindow()
      .setTheme(chosen)
      .catch(() => {});
  } catch {
    // Not running inside the desktop app.
  }
}
