# Momentum — Progress

| Milestone | Status |
| --- | --- |
| M0 Architecture and planning | approved |
| M1 Foundation | done: CI passes on macOS (both) and Windows |
| M2 Accounts and onboarding | done: merged, CI passes on macOS (both) and Windows |
| M3 Journeys and progress | done: CI passes on macOS (both) and Windows |
| M4 Daily discipline | done: CI passes on macOS (both) and Windows; not yet deployed |
| M5 Project management | built and tested on the Mac; not yet deployed |
| M6 Focus and journal | built and tested on the Mac; not yet deployed |
| M7 Gamification | built and tested on the Mac; not yet deployed |
| M8 Reminders and analytics | built and tested on the Mac; not yet deployed |
| M9 Offline and sync | built and tested on the Mac; not yet deployed |
| M10 Native desktop and redesign | built on the Mac; not yet deployed |
| M11 Production readiness | built and tested on the Mac; release drafted for v0.1.0; real Windows laptop not yet tried |
| M12 Future expansion | not started |

## M11: production readiness (2026-12-28)

**1. Implemented.** Export of everything as a zip, and of one journey as JSON or CSV. A backup check and a full restore test. A security review with fixes: no caching of answers, and the offline copy is removed when a device is signed out from elsewhere. A weekly dependency audit. A version tag now drafts a release with the three installers. Guides for installing, releasing and security.

**2. Files.** `apps/server/src/{services,routes}/export.rs`; `apps/server/tests/export.rs`; `apps/client/src-tauri/src/{commands,http,session}.rs`; `features/ui/ExportButton.tsx`; `infrastructure/scripts/{verify-backup,test-restore}.sh`; `.github/workflows/{ci,audit}.yml`; `docs/{SECURITY,RELEASE,DEPLOYMENT}.md`.

**3. Decisions.** [DECISIONS.md](DECISIONS.md), the M11 section.

**4. How it works.** The server builds an export from one database snapshot; the desktop core downloads it into Downloads. [SECURITY.md](SECURITY.md) lists what protects the data and what does not.

**5. Commands.** `infrastructure/scripts/backup.sh`, `verify-backup.sh <folder>`, `test-restore.sh`; release with `git tag v0.1.0 && git push origin v0.1.0` ([RELEASE.md](RELEASE.md)).

**6. Manual tests.** Account → Export everything. A journey → Manage → History as CSV. The checklist at the end of [RELEASE.md](RELEASE.md), on the Mac and on Windows.

**7. Automated results.** 193 Rust tests and 48 UI tests pass on the Mac; Clippy, Biome and type checks are clean. `test-restore.sh` passed with Colima: backup, check, a damaged backup refused, data destroyed and restored.

**8. Limitations.** Nothing is deployed to the homelab. The v0.1.0 release was drafted by CI, but its installers have not been downloaded or installed. Nobody has tried the app on a real Windows computer. Installers are unsigned and updates manual. No end-to-end test drives the desktop app's screens against a server.

**9. Concepts.** [LEARNING.md](LEARNING.md), "Learned while building M11".

**10. Next.** Deploy to the homelab when you say so, use it daily, then decide what M12 should hold.

## Changes after M10 (2026-12-28)

**1. Implemented.** Several tasks while creating a journey. A journey completes itself when it reaches its target, and never shows more than the target. Freeze medals: one for a journey every 3 days in a row, one for a whole day every 10. A limit of 100 XP a day and a shop of four power-ups in place of your own rewards. One break of up to 4 days a month, extendable from the shop. A slider for logging time. A journey's page now starts with the heatmap, with History (a timeline), Tasks, Plan and Manage below. Only today and yesterday can change. An icon choice for ideas. Added next: pausing costs the journey's streak and takes effect tomorrow, a session moves once, and plan changes wait while today is open (migration `0010`).

**2. Files.** Migration `0009_shop_breaks.sql`; `crates/domain/src/{streaks,xp,shop,breaks,progress}.rs`; server services for progress, judging, days off and progression; `features/journeys/`, `features/progress/ShopPage.tsx`, `features/ui/DurationSlider.tsx`, `features/daily/DaysOff.tsx`.

**3. Decisions.** [DECISIONS.md](DECISIONS.md), section 16.

**4. How it works.** [CALCULATIONS.md](CALCULATIONS.md), sections 2, 3, 5 and 9.

**5. Run locally.** [README](../README.md), unchanged. The server must be updated together with the app.

**6. Manual tests to try.** Create a journey with three tasks and tick them all. Drag the time slider. Log for yesterday and remove it. Book five days off (refused). Buy a streak freeze.

**7. Automated results.** 186 Rust tests and 47 UI tests pass on the Mac.

**8. Limitations.**

- Upgrading trims points to 100 a day, drops your own rewards, and completes journeys already at their target.
- Deleting a journey, or moving its start date later, still removes its missed days from the global streak.
- Buying and booking days off need the server.
- Nothing seen running on Windows; CI only builds and tests it.

**9. Concepts.** [LEARNING.md](LEARNING.md), "Learned after M10".

**10. Next.** M11: cross-platform verification, on a real Windows laptop too.

## M10 report (2026-12-28)

**1. Implemented.** A new look on every screen: emerald theme with three other palettes, icon sidebar, progress rings, cards, tabs, switches and much less text. Search and quick add (⌘/Ctrl K), a macOS menu bar, tray items, remembered window size and place, close-to-tray and start-at-login choices, an optional global shortcut, `momentum://` links, and an overlaid title bar on macOS.

**2. Files.** `src-tauri/src/platform/{desktop,menu,tray}.rs`, `desktop_settings.rs`, `links.rs`. UI: `features/ui/`, `features/shell/`, `features/settings/ThisComputer.tsx`, `packages/ui/src/tokens.css`, and every screen.

**3. Decisions.** [DECISIONS.md](DECISIONS.md), section 15, including how updates will work.

**4. How it works.** [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md). The menu, links and the shortcut all store a destination and tell the page to fetch it.

**5. Run locally.** [README](../README.md), unchanged.

**6. Manual tests to try.** ⌘K and type "add 1". Close the window and reopen it from the Dock. Move and resize, quit, open again. Turn on the global shortcut and "open when this computer starts". Open `momentum://focus`. On Windows: tray click, snapping, the shortcuts and a link.

**7. Automated results.** 169 Rust tests and 44 UI tests pass on the Mac. Seen in the built Mac app: the new screens, menu items, search from the menu, a `momentum://` link, closing without quitting, reopening, and the saved window state.

**8. Limitations.**

- Not tried: the global shortcut, start at login, the tray's items, and whether the window returns to its saved place.
- Nothing seen running on Windows; CI only builds it.
- No sidebar translucency and no automatic updates.
- Performance has not been measured.

**9. Concepts.** [LEARNING.md](LEARNING.md), "Learned while building M10".

**10. Next.** M11: cross-platform verification, on a real Windows laptop too.

## M9 report (2026-12-28)

**1. Implemented.** An offline copy per account; logging progress (and undoing it), ticking tasks, journal entries and the focus timer without the server; a queue sent in order when it returns; previews of the changed figures; conflicts you resolve; a sync indicator; changes from other devices appearing within seconds.

**2. Files.** Core: `src-tauri/src/offline/{mod,store,preview,timer,tests}.rs`, `sync.rs`. Server: `routes/sync.rs`, `POST /focus-sessions/record`, optional times on tasks, journal and focus. UI: `features/sync/`.

**3. Decisions.** [DECISIONS.md](DECISIONS.md), section 14.

**4. How it works.** [ARCHITECTURE.md](ARCHITECTURE.md), section 7.

**5. Run locally.** [README](../README.md), unchanged. The server must be updated together with the app.

**6. Manual tests to try.** Stop the server. Log a page, tick a task, run a short focus session, write an entry. See "Offline · n waiting". Start the server and watch it clear. Change the same "total" on two devices while one is offline.

**7. Automated results.** 168 Rust tests (3 need a running server or the Keychain and are skipped by default) and 41 UI tests pass on the Mac. The skipped offline test was also run against the demo server and passed: five changes made offline arrived once, in order. Not seen in the installed app, nor run on Windows apart from CI.

**8. Limitations.**

- Creating and editing journeys, settings, rewards and attachments need the server.
- Streaks, groups and reports do not change until the server is reached.
- A day that ends while offline is not rolled over until reconnection.
- Attachments are not kept for offline use.
- The offline copy is not encrypted.

**9. Concepts.** [LEARNING.md](LEARNING.md), "Learned while building M9".

**10. Next.** M10: native polish.

## M8 report (2026-12-28)

**1. Implemented.** System notifications and an in-app inbox with snooze; morning, evening, streak, deadline, encouragement, inactivity, weekly, monthly and per-journey reminders; quiet hours and a daily limit; reports for a day, week, month and year compared with the one before; time by journey, activity by weekday and hour; finish-date predictions and required pace.

**2. Files.** Rules: `crates/domain/src/{forecast,reminders,reports}.rs`. Server: `migrations/0008_reminders.sql`, `services/{reminders,reports}.rs`, `routes/{reminders,reports}.rs`, `tests/reminders.rs`. Core: `src-tauri/src/reminders.rs`. UI: `features/{inbox,reports}/`.

**3. Decisions.** [DECISIONS.md](DECISIONS.md), section 13. Rules: [CALCULATIONS.md](CALCULATIONS.md), section 7.

**4. How it works.** Once a minute the desktop core asks the server what is due. The server works it out, records each reminder under a unique key, and gives it to the one device that asked.

**5. Run locally.** [README](../README.md), unchanged.

**6. Manual tests to try.** Give a journey a reminder two minutes from now and minimise the window. Snooze it in the Inbox. Set quiet hours around now and check nothing arrives. Open Analytics and step back a week.

**7. Automated results.** 158 Rust tests and 40 UI tests pass on the Mac; 2 Keychain tests are skipped unless asked for. Clippy, rustfmt, Biome and TypeScript are clean. The new screens were looked at in a browser against a real server.

**8. Limitations.**

- Notifications arrive only while the app is running; closing the window quits it (keeping it in the tray is M10).
- That a system notification actually appears has not been seen on the Mac or on Windows.
- Per-journey time trends and comparisons are limited to the reports shown.
- Self-assessment and learning-retention tracking from the brief are not built.

**9. Concepts.** [LEARNING.md](LEARNING.md), "Learned while building M8".

**10. Next.** M9: the offline cache, outbox, conflicts and live sync.

## M7 report (2026-12-28)

**1. Implemented.** Points (XP) and levels, fourteen badges with progress, personal records, points history, personal rewards bought with points, a banner for what was just earned, a reward size on each journey, and a switch to hide it all.

**2. Files.** Rules: `crates/domain/src/{xp,achievements}.rs`. Server: `migrations/0007_progression.sql`, `services/progression.rs`, `routes/progression.rs`, `tests/progression.rs`. UI: `features/progress/`.

**3. Decisions.** [DECISIONS.md](DECISIONS.md), section 12. Rules: [CALCULATIONS.md](CALCULATIONS.md), section 9.

**4. How it works.** The server works out what every day, session, entry, milestone and finished journey should be worth, compares that with the ledger and appends the difference.

**5. Run locally.** [README](../README.md), unchanged.

**6. Manual tests to try.** Meet a daily goal and open Achievements. Undo the entry and check the points go back. Add a cheap reward and claim it. Turn points off in Preferences.

**7. Automated results.** See the M8 report, which covers both.

**8. Limitations.** Points are counted when a screen that shows them is opened, so the history's order within a day follows that. Deleting a journey takes back its points. "N times a week" journeys earn no 30-day bonus.

**9. Concepts.** [LEARNING.md](LEARNING.md), "Learned while building M7".

**10. Next.** M8: reminders, reports, predictions and charts.

## M6 report (2026-12-28)

**1. Implemented.** A focus timer (pomodoro, countdown, stopwatch) with pause, breaks, session notes,
correction and deletion, which survives quitting and allows only one running session. A menu bar or
tray item with the time and a notification when it is up. A journal with what was done, learned,
problems, solutions, next action, confidence, time spent, Markdown notes and attachments. A searchable
timeline. On a journey's page: where you left off, and its focus time.

**2. Files.** Rules: `crates/domain/src/focus.rs`. Server: `migrations/0006_focus_journal.sql`,
`services/{focus,journal,timeline}.rs`, `routes/{focus,journal}.rs`, `tests/focus.rs`. Core:
`src-tauri/src/{timer,downloads}.rs`, `platform/tray.rs`. UI: `features/{focus,journal,timeline}/`.

**3. Decisions.** [DECISIONS.md](DECISIONS.md), section 11. Rules: [CALCULATIONS.md](CALCULATIONS.md).

**4. How it works.** The server stores when a session started and how long it was paused; elapsed time
is subtraction. The screen shows it and hands the same numbers to the core, which counts on for the
tray. Finishing a session on a time journey adds an ordinary progress entry.

**5. Run locally.** [README](../README.md), unchanged.

**6. Manual tests to try.** Start a stopwatch, quit the app, open it again. Start a one-minute
countdown, minimise the window, and watch the menu bar and the notification. Pause and resume. Finish a
session on a time journey and see its progress. Write an entry with a next action, attach a picture and
save it to Downloads. Search the timeline.

**7. Automated results.** 140 Rust tests and 36 UI tests pass; 2 Keychain tests are skipped unless asked
for. Clippy, rustfmt, Biome and TypeScript are clean. The Mac release app builds.

**8. Limitations.**

- The new screens were checked in a browser against a real server. The tray, the notification and
  saving to Downloads have **not** been seen working in the desktop app, and nothing was tried on
  Windows beyond what CI builds.
- The timer needs the server to start, pause and stop until offline work arrives (M9).
- Closing the window quits the app, so no notification arrives until it is opened again.
- Attachments are limited to 5 MB and 10 per entry.
- The timeline shows at most 500 items; search narrows it.

**9. Concepts.** [LEARNING.md](LEARNING.md), "Learned while building M6".

**10. Next.** M7: XP, levels, achievements and personal rewards.

## M5 report (2026-12-28)

**1. Implemented.** Tasks with one level of subtasks, priorities, due dates and dependencies. Weighted
milestones. Two new ways to measure a journey (a task list, milestones). An Idea Vault with difficulty,
cost, skills, links and notes, and turning an idea into a journey. A limit on active journeys. A
suggested next task, "Next actions" and "Nearly there" on the Dashboard, ticking the next task from
Today, and a heatmap marker for reached milestones.

**2. Files.** Rules: `crates/domain/src/tasks.rs`. Server: `migrations/0005_projects.sql`,
`db/projects.rs`, `services/{projects,ideas}.rs`, `routes/{projects,ideas}.rs`, `tests/projects.rs`.
UI: `features/projects/`, `features/ideas/`.

**3. Decisions.** [DECISIONS.md](DECISIONS.md), section 10. Rules: [CALCULATIONS.md](CALCULATIONS.md).

**4. How it works.** A tick is stored on the task. When the server judges days it reads each tick as
work on that day, so a task journey gets streaks and heatmap colour from the same rules as any other.
The total is judged as it stood on each day, so adding tasks never creates missed days.

**5. Run locally.** [README](../README.md), unchanged.

**6. Manual tests to try.** Make a journey measured by tasks, split one task, make one wait for another
and try ticking it early. Add the four milestones from the brief and read 56.25%. Save an idea, then
Start it. Lower the active limit in Preferences and try to start one more.

**7. Automated results.** 127 Rust tests and 30 UI tests pass; 2 Keychain tests are skipped unless asked
for. Clippy, rustfmt, Biome and TypeScript are clean. The demo database upgraded from M4.

**8. Limitations.**

- The new screens were checked in a browser against a real server, not inside the desktop app.
- Tasks and milestones are listed in the order added; they cannot be reordered or moved between journeys.
- A journey measured by milestones has no daily plan or streak.
- A journey's ticks do not count in "entries this week".
- A journey can hold 200 tasks and 50 milestones.

**9. Concepts.** [LEARNING.md](LEARNING.md), "Learned while building M5".

**10. Next.** M6: the focus timer, journal, attachments, timeline and search.

## M4 report (2026-12-28)

**1. Implemented.** A Today page that says where to start, grouped into priorities, scheduled, optional
and done, with quick +1, logging, undo, "rest today", moving a session and Minimum Effort Mode. Journey,
global, perfect-day and weekly streaks with freezes. Rest, vacation and sick days. A heatmap (year or
month, by category, with a day's detail) for everything and for each journey. A Dashboard. Logging work
for an earlier day. Backup and restore scripts and two Nginx examples.

**2. Files.** Rules: `crates/domain/src/{days,streaks}.rs`. Server: `migrations/0004_daily.sql`,
`db/days.rs`, `services/{judge,daily}.rs`, `routes/daily.rs`, `tests/daily.rs`. UI: `features/daily/`,
`features/journeys/QuickAdd.tsx`. Operations: `infrastructure/scripts/`, `infrastructure/nginx/`.

**3. Decisions.** [DECISIONS.md](DECISIONS.md), section 9. Rules: [CALCULATIONS.md](CALCULATIONS.md).

**4. How it works.** For each journey the server builds one status per day from its plan, its days off
and its log. Streaks count those statuses. Nothing derived is stored, so editing history or undoing an
entry simply changes the next answer.

**5. Run locally.** [README](../README.md), unchanged.

**6. Manual tests to try.** Open Today and log until a journey moves to Done, then undo. Turn on Minimum
Effort Mode. Rest one journey today. Plan a two-day vacation and remove it. Log something for yesterday
and watch the streak. Select a day in the heatmap. Run `backup.sh`, change something, run `restore.sh`.

**7. Automated results.** 114 Rust tests and 28 UI tests pass; 2 Keychain tests are skipped unless asked
for. Clippy, rustfmt, Biome and TypeScript are clean and the generated API types are up to date. The
Docker image builds. A demo database from M3 upgraded to M4. Backup and restore were run against a
throwaway Compose project: over changed data, onto empty volumes, and with a damaged backup (refused).
Both Nginx examples pass `nginx -t`.

**8. Limitations.**

- The new screens were checked in a browser against a real server, with a stand-in for the Rust core.
  Inside the Mac desktop app only a journey's page has been seen working; Today, the Dashboard and days
  off have **not** been tried there.
- Nothing is deployed to the homelab. The Nginx examples have not served real traffic.
- Days around a timezone change are not yet treated as neutral.
- Heatmap milestone markers wait for M5; comeback achievements and XP for M7.
- Every page reads the whole log. Fine for one person for years, but not measured.

**9. Concepts.** [LEARNING.md](LEARNING.md), "Learned while building M4".

**10. Next.** Deploy it to the homelab (your step, with [DEPLOYMENT.md](DEPLOYMENT.md)) and use it for two
weeks, as the roadmap advises, before M5 (tasks and milestones).

## M3 report (2026-12-28)

**1. Implemented.** Journeys that you can create, edit, delete and move between statuses. Six ways to
measure them: count, pages, time, habit, percentage and your own unit, plus up to five extra measures
per journey. An append-only progress log with undo, editing and history. A daily plan with full and
minimum targets, on set days or a number of times a week. Categories, links, cover images, and the
"first journey" step of first run. Every write carries an `Idempotency-Key`.

**2. Files.** Rules: `crates/domain/src/{events,tracking,schedule,status}.rs`. Server:
`migrations/0003_journeys.sql`, `db/{journeys,events}.rs`, `services/{journeys,progress,write}.rs`,
`routes/{journeys,progress,files}.rs`, `extract.rs`, `tests/journeys.rs`. UI: `features/journeys/`,
`lib/{operation,image}.ts`. Deployment: an `uploads` volume in Compose and the Dockerfile.

**3. Decisions.** [DECISIONS.md](DECISIONS.md), section 8.

**4. How it works.** Starting progress belongs to the measure, so "26 of 100" has no activity. Each
thing you log is a row; the total is worked out by replaying the rows. A write locks your user row,
checks whether its key was seen before, and saves the change and its answer in one transaction.

**5. Run locally.** [README](../README.md), unchanged.

**6. Manual test.** Create a course with 26 done of 100: it reads 26% and History is empty. Press +1:
27%. Undo it in History. Set a full target of 3 and a minimum of 1 and check today's line. Add a cover.
Pause and resume. Quit and reopen: everything is still there.

**7. Test results (macOS 27, Apple Silicon).**

| Check | Result |
| --- | --- |
| Rust tests (domain 21, server 48, desktop core 20) | 89 passed |
| UI tests | 20 passed |
| Clippy, rustfmt, Biome, TypeScript | clean |
| Debug desktop build, Docker image (arm64) | built |
| Compose start, upload and read back a file inside the container | passed |
| Create with cover and link, log, edit history, pause, against the real server in a browser | passed |
| Real app: setup, journey list and detail, history, edit form, Devices | looked right |
| Real app: logging progress from inside it | **not done** |
| Opening a link from the app in the browser | **not done** |
| CI for M3 (web, server, contract, Docker, macOS both, Windows) | all passed |

**8. Limitations.** No streaks, Today page or heatmap yet (M4). Numbers are recalculated from the whole
log on every read, which is fine for one person for years but will move to stored summaries in M4.
Categories cannot be renamed. Replaced or removed cover files stay on disk. A journey cannot change its
tracking method. Export comes in M11. The active-journey limit comes in M5.

**9. Concepts to learn.** [LEARNING.md](LEARNING.md).

**10. Next.** M4: Today, dashboard, streaks, rest days, heatmap and backups.

## M2 report (2026-12-28)

**1. Implemented.** Administrator setup with a setup code, sign-in, optional registration, rotating
refresh tokens, sign out here or everywhere, password change and server-side reset. Tokens stay in the
Rust core and the Keychain or Credential Manager. Device list with rename and sign out. App shell,
preferences (onboarding step 4) and light, dark or system appearance.

**2. Files.** Server: `migrations/0002_accounts.sql`, `routes/{auth,me,devices,validate}.rs`,
`services/accounts.rs`, `db/{users,sessions}.rs`, `extract.rs`, `security.rs`, `rate_limit.rs`,
`tests/auth.rs`. Desktop: `session.rs`, `platform/credentials.rs`. UI:
`features/{auth,settings,shell,connection}`. Packages: `shared-types/src/forms.ts`, `ui` Field and Select.

**3. Decisions.** [DECISIONS.md](DECISIONS.md), section 7.

**4. How it works.** The UI asks the core to sign in. The core checks the server is the same
installation, sends the password, keeps the tokens and returns only the user. Later requests go through
the core, which adds the access token and refreshes it when needed.

**5. Run locally.** [README](../README.md). The server now needs `BOOTSTRAP_TOKEN` for the first account.

**6. Manual test.** Create the administrator, set preferences, quit and reopen: still signed in.
Sign in from a second computer, sign it out from **Devices**: within 15 seconds it returns to sign-in.

**7. Test results (macOS 27, Apple Silicon).**

| Check | Result |
| --- | --- |
| Rust tests (domain 7, server 35, desktop core 20) | 62 passed |
| Desktop core against a real server, and the real Keychain | 2 passed |
| UI tests | 14 passed |
| Clippy, rustfmt, Biome, TypeScript | clean |
| Docker image build and Compose start (arm64) | healthy |
| Real app: connect and reach the create-administrator screen | passed |
| Preferences, Account and Devices screens, light theme, stand-in data in a browser | looked right |
| Real app: create account, restart, still signed in, revoke a device | **not done by hand** |
| CI for M2 (web, server, contract, Docker, macOS both, Windows) | all passed |

**8. Limitations.** Rate limits reset when the server restarts, and ten wrong guesses block that
account's sign-in for 15 minutes even for you. Working days are used from M3; the
active limit from M5. No keyboard shortcuts yet. An unsigned rebuild may make macOS ask for Keychain access.

**9. Concepts to learn.** [LEARNING.md](LEARNING.md).

**10. Next.** M3: journeys and progress.

## M1 report (2026-12-28)

**1. Implemented.** Rust and pnpm workspaces; `domain` crate with completion percentages; Axum server
with PostgreSQL, one migration, `/health/live`, `/health/ready`, `/api/v1/meta`, OpenAPI output and
problem-JSON errors; Dockerfile and Compose; Tauri app with a connection screen, saved server address,
live status and change-server confirmation; generated API types; CI workflow.

**2. Files.** `apps/server`, `apps/client`, `crates/domain`, `packages/{ui,api-client,shared-types}`,
`infrastructure/docker`, `docker-compose.yml`, `docker-compose.dev.yml`, `.env.example`,
`.github/workflows/ci.yml`, root configuration, `README.md` (rewritten), `docs/BRIEF.md` (the moved brief).

**3. Decisions.** [DECISIONS.md](DECISIONS.md), section 6.

**4. How it works.** React asks the Rust core, the core asks the server. See
[ARCHITECTURE.md](ARCHITECTURE.md) section 4.

**5. Run locally.** [README](../README.md).

**6. Manual test.** Start the server with Compose, open the app, enter `http://localhost:8080`, test,
use it. Stop the server: the app shows Offline. Start it: Connected. Quit and reopen: the address is kept.

**7. Test results (macOS 27, Apple Silicon).**

| Check | Result |
| --- | --- |
| Rust tests (domain 7, server 9, desktop core 12) | 28 passed |
| UI tests | 7 passed |
| Clippy, rustfmt, Biome, TypeScript | clean |
| Docker image build and Compose start (arm64) | healthy |
| Release `.app` and `.dmg` | built |
| Manual test above, plus second-launch blocking | passed |
| CI workflow (web, server, contract, Docker on amd64, macOS both, Windows), run later | all passed |

**8. Limitations.** No accounts or journeys. Nginx examples and backup scripts arrive in M4.
Installers are not notarised. Only the dark theme was checked by eye. The unencrypted-connection
checkbox also appears for `localhost`, where it is not needed. Nothing is deployed to the homelab.

**9. Concepts to learn.** [LEARNING.md](LEARNING.md).

**10. Next.** Get CI green (this finishes M1), then M2: accounts and onboarding.

## M0 report

**1. Implemented.** Planning documents only. No application code, by instruction.

**2. Files created.**
`AGENTS.md` and, in `docs/`: `PRODUCT_SPEC`, `ARCHITECTURE`, `CALCULATIONS`, `DATABASE`, `API`, `DESIGN_SYSTEM`, `DECISIONS`, `ROADMAP`, `DEVELOPMENT`, `DEPLOYMENT`, `TESTING`, `LEARNING`, `PROGRESS`. `README.md` was not changed.

**3. Decisions.** [DECISIONS.md](DECISIONS.md).

**4. How it works.** [ARCHITECTURE.md](ARCHITECTURE.md).

**5. Commands to run.** None yet.

**6. Manual testing.** Review the documents; answer the open questions.

**7. Automated tests.** None exist. Library versions were checked against package registries; nothing has been compiled.

**8. Limitations.** Compatibility is unproven until M1. Windows prerequisites are not checked on your laptop. Homelab details are assumed.

**9. Concepts to learn.** [LEARNING.md](LEARNING.md).

**10. Next.** M1 — Foundation, once you approve.
