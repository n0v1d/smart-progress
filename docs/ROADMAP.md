# Momentum — Implementation Plan

Milestones follow the brief, with the reordering explained in [DECISIONS.md](DECISIONS.md). A milestone is done only when its exit check passes and the end-of-milestone report is in [PROGRESS.md](PROGRESS.md).

| M      | Scope                                                                                                                                                                 | Exit check                                                                       |
| ------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| **0**  | Planning documents                                                                                                                                                    | you approve them                                                                 |
| **1**  | Workspaces, pinned toolchains, Tauri shell (single instance), React app, Axum server, PostgreSQL, Docker Compose, health and `/meta`, server address screen, first CI | app on the Mac shows "Connected" to a Compose server; Windows build passes in CI |
| **2**  | Bootstrap, login, refresh rotation, credential storage, devices, app shell, onboarding steps 1–4                                                                      | sign in, restart, still signed in; revoke a device and it is signed out          |
| **3**  | Journey CRUD, six tracking methods, events, undo, history, schedules, cover images, onboarding step 5, idempotency                                                    | create "26 of 100 videos" with no fake activity; a repeated request adds once    |
| **4**  | Today, Dashboard, streak engine, rest days and freezes, heatmap, quick actions, minimum mode, backup script, Nginx examples                                                           | **first daily-use release**, deployed to your homelab by you                     |
| **5**  | Tasks, subtasks, dependencies, weighted milestones, Idea Vault, next actions, active limit                                                                            | weighted example reads 56.25%                                                    |
| **6**  | Focus timer, minimal tray, sessions, journal, attachments, timeline, search                                                                                           | timer survives quitting and reopening                                            |
| **7**  | XP, levels, achievements, personal rewards                                                                                                                            | toggling and editing never duplicates XP                                         |
| **8**  | Reminders, notification inbox, quiet hours, reports, predictions, charts                                                                                              | one reminder shown once across two devices                                       |
| **9**  | SQLite cache, outbox, conflicts, WebSocket                                                                                                                            | log offline on both devices, reconnect, totals correct, conflict surfaced        |
| **10** | Menu bar and tray, global shortcuts, window state, autostart, deep links, translucency, performance                                                                   | native checklist passes on both OSes                                             |
| **11** | Installers, release pipeline, restore drill, security review, export, deployment docs                                                                                 | clean-machine install; restore from backup verified                              |
| **12** | Mobile assessment, iOS and Android, optional AI, ESP32, learning features                                                                                             | —                                                                                |

## M1 broken down

1. Toolchain files, Cargo and pnpm workspaces, `.gitignore`, `.env.example`.
2. `crates/domain` skeleton with the first progress tests.
3. Server: config, logging, database pool, first migration, health, `/meta`, OpenAPI output.
4. Dockerfile (multi-stage) and `docker-compose.yml`; verify on this Mac.
5. Tauri app with least-privilege capabilities and the `api_request` command.
6. Type generation and the connection screen.
7. GitHub Actions: format, lint, test, Docker build, macOS and Windows builds.

## Testing from the start

Every milestone adds tests with its features; see [TESTING.md](TESTING.md). M11 is for verification, not for writing tests for the first time.

## Advice

After M4, use the app for two weeks before starting M5. Track "Build Momentum" as your first journey.
