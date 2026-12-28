# Momentum — Decisions, Conflicts, Risks

## 1. Conflicts and gaps in the brief

Each has a proposed resolution. **Override any of them during review.**

| #   | Conflict                                                                                                                                                | Proposed resolution                                                                                                                           |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| C1  | The app is "usable after M4" and the dashboard lists level, XP, achievements, focus and next action, which arrive in M5–M7. Placeholders are forbidden. | Each dashboard section ships with its milestone. M4 has none of the later ones.                                                               |
| C2  | M3 includes "tracking methods", but tasks and milestones are M5.                                                                                        | M3: count, pages, time (manual), habit, percentage, custom units. M5: tasks and weighted milestones.                                          |
| C3  | The M6 timer needs a tray display; tray is M10.                                                                                                         | Minimal tray in M6, single-instance in M1, polish in M10.                                                                                     |
| C4  | Offline previews versus "do not duplicate business logic".                                                                                              | Rules live once in `crates/domain`, used by server and desktop core.                                                                          |
| C5  | Is "full goal 25 XP" extra to the 10 for minimum?                                                                                                       | No: 25 total for that day (10, then +15). **Confirmed.**                                                                                 |
| C6  | Editing history must recalculate, but XP and badges were already given.                                                                                 | XP is reconciled with reversing entries. Badges whose condition no longer holds are revoked quietly. Redeemed personal rewards stay redeemed. |
| C7  | The suggested XP values can be farmed (many tiny sessions or entries).                                                                                  | Limits in [CALCULATIONS.md §9](CALCULATIONS.md).                                                                                              |
| C8  | "Rest days neither break nor increase streaks" — what if you work anyway?                                                                               | Totals and heatmap count it; streak and daily-goal XP do not.                                                                                 |
| C9  | "Scheduled days" versus weekly targets such as "4 times a week, any day".                                                                               | Two schedule modes; flexible habits count streaks in weeks.                                                                                   |
| C10 | "Idea" is a journey status and there is also an Idea Vault.                                                                                             | One record: an idea is a journey with status `idea` plus idea details.                                                                        |
| C11 | One current/target per journey versus "multiple metrics".                                                                                               | One primary metric drives progress; others are secondary.                                                                                     |
| C12 | "No mandatory paid services", yet trusted installers need paid certificates (Apple Developer about US$99 a year; Windows signing costs extra).          | Ship unsigned or ad-hoc signed builds and document the OS warnings. Signing stays optional.                                                   |
| C13 | One running timer only, but two devices can each start one offline.                                                                                     | Server enforces one; offline overlaps are flagged at sync.                                                                                    |
| C14 | `README.md` is both the brief and a document to maintain.                                                                                               | Done in M1: the brief is [BRIEF.md](BRIEF.md), unchanged, and README.md describes the project.                                               |
| C15 | Onboarding asks for goals and a first journey in M2; journeys arrive in M3.                                                                             | M2 ships steps 1–4; step 5 is added in M3.                                                                                                    |

## 2. Technical decisions

| #   | Decision                                                | Reason                                             | Rejected                    |
| --- | ------------------------------------------------------- | -------------------------------------------------- | --------------------------- |
| D1  | Rust core makes all server requests                     | tokens stay out of JavaScript, strict CSP, no CORS | webview `fetch`             |
| D2  | Pure `domain` crate shared by server and client         | one implementation, fast tests                     | TypeScript copy             |
| D3  | Opaque tokens, hashed in the database                   | instant revocation, no signing keys                | JWT                         |
| D4  | SQLx for PostgreSQL and SQLite                          | one library to learn; avoids a native link clash   | rusqlite, tauri-plugin-sql  |
| D5  | Jobs run inside the server process                      | one less container                                 | separate worker, Redis      |
| D6  | Append-only progress events, derived tables rebuildable | correct history edits and offline merges           | mutable counters            |
| D7  | Idempotency keys and revisions from M3                  | avoids rework at M9                                | retrofit later              |
| D8  | TypeScript 6.0 (5.9 for code generation only)           | tooling does not support 7 yet                     | TypeScript 7                |
| D9  | PostgreSQL 18                                           | mature; 19.0 just released                         | 19                          |
| D10 | Biome for lint and format                               | one fast tool, no TypeScript version coupling      | ESLint + Prettier           |
| D11 | React Router                                            | small and well known                               | TanStack Router             |
| D12 | Per-user change sequence                                | never skips rows during sync                       | timestamps, global sequence |

The required stack is unchanged.

## 3. Risks

| Risk                                                                | Impact                                                  | Mitigation                                                                    |
| ------------------------------------------------------------------- | ------------------------------------------------------- | ----------------------------------------------------------------------------- |
| Scope is very large for one student                                 | never finished — the exact problem the app targets      | usable at M4; stop and use it before continuing                               |
| Offline sync subtleties                                             | lost or doubled progress                                | event log, idempotency, a dedicated test suite, built last                    |
| Timezone and streak edge cases                                      | wrong streaks destroy trust                             | written spec, property tests, injectable clock                                |
| Cloudflare Access, Bot Fight Mode or WAF challenges the app         | app cannot connect (it cannot solve browser challenges) | exclude the API hostname from challenges; detect an HTML reply and explain it |
| Cloudflare free plan limits request bodies to 100 MB                | large uploads fail                                      | 25 MB default limit                                                           |
| Homelab or disk failure                                             | all data lost                                           | nightly backup **plus a copy off the machine**, tested restore                |
| Public login endpoint                                               | password guessing                                       | rate limits, bootstrap token, registration off, long passwords                |
| macOS Keychain prompts on every unsigned rebuild                    | annoying development                                    | separate development entry; consistent ad-hoc signing                         |
| Unsigned installers                                                 | Gatekeeper and SmartScreen warnings                     | documented steps; optional signing later                                      |
| Auto-update needs a signing key and a place to host releases        | lost key means users cannot update                      | decide in M11; keep the key offline                                           |
| WebView differences (WKWebView vs WebView2)                         | layout bugs on one OS                                   | CI builds both; manual checks on the Windows laptop                           |
| Sleep, or app quit, while timing or before a reminder               | wrong durations, missed reminders                       | store timestamps, not ticks; ask after long sleeps                            |
| Future iOS needs a paid account for practical installation and push | mobile costs money                                      | defer to M12                                                                  |
| Very new dependencies (keyring 4, utoipa 6, TypeScript)             | rough edges                                             | pin exact versions, commit lockfiles                                          |

## 4. Recommended simplifications

1. One server process, no Redis, no queue.
2. No real-time collaboration; WebSocket only nudges clients to pull.
3. No public registration or email: password reset is a server command (`momentum-server reset-password`).
4. Native title bar on Windows rather than a custom one.
5. Achievement definitions in code, not an editable rule engine.
6. Curated icons and colours instead of free pickers.
7. Ship manual updates (download the installer) until M11.
8. Treat macOS Intel as a CI build you do not test by hand.
9. Do not build offline support early. Do add idempotency early.
10. Defer personal rewards, yearly reports and deep links if momentum drops.

## 5. Answers from the owner (2026-12-28)

1. **XP:** left to the recommendation: 25 in total for a full day.
2. **Homelab CPU:** Intel (`amd64`).
3. **Day boundary:** midnight.
4. **README:** the brief may move to `docs/BRIEF.md`.

## 6. Changes made while building M1

- Rust pinned to 1.100.1 instead of 1.101.0, which had no Docker image yet.
- `/meta` gained a `service` field so the app can tell it reached Momentum.
- The API has no Swagger UI page; the schema is served at `/api/openapi.json`.

## 7. Changes made while building M2

- A small in-memory rate limiter replaces `tower_governor`: it also has to count per account.
- Argon2 settings are fixed rather than read from the environment.
- Preferences are typed columns instead of a `settings` JSON value.
- `users.change_counter` waits for M3, when there is something to sync.
- `momentum-server reset-password <email>` prints a temporary password, so nothing secret is typed into a terminal.
- A device signed out elsewhere notices within 15 seconds.

## 8. Changes made while building M3

- The owner asked for work on `main` with no milestone branches, and a push after each milestone or request.
- Editing a journey is one `PUT` that replaces its details, main measure and daily plan in one transaction, instead of separate schedule and metric endpoints.
- No stored summaries yet: totals are replayed from the event log on each read. `day_statuses` and `journey_stats` arrive with streaks (M4).
- Categories are made by typing a name in the journey form. There is nothing to manage until filtering arrives.
- Cover images are shrunk and re-encoded by the app (which also drops location data) and sent as base64 JSON, so the core needs no binary upload command.
- Time is stored in minutes. Goals are typed in hours.
- A journey's tracking method cannot change, because old entries would lose their meaning.
- Links open with Tauri's opener plugin, allowed for `http` and `https` only.
- Per-journey export moved to M11 with the rest of export.

## 9. Changes made while building M4

- **Nothing derived is stored.** Day statuses, streaks and the heatmap are worked out from the log on each read. No cache means no recalculation jobs and no drift.
- Days off are set and removed as a range (`POST` and `DELETE /day-exceptions`), because a vacation is one action.
- Moving a session is a rest day plus an `extra` day that remembers where it came from. Only plans on set days can be moved; "3 times a week" already floats.
- Planned, paused and finished stretches are stored the same way (`journey_pauses` with a reason), so one rule covers every day a journey did not count.
- Each streak has its own monthly freeze allowance (0 to 10, default 2). Perfect-day and weekly streaks get none.
- Work logged late is filed at noon of the chosen day.
- Minimum Effort Mode only changes what the Today page shows. It lasts for that day, on that computer, and changes no rule.
- The global heatmap lives on the Dashboard and each journey's on its own page, so there is no separate heatmap section.
- Backups are two shell scripts around `pg_dump`, `pg_restore` and `docker compose cp`; no backup service.

## 10. Changes made while building M5

- Every journey can have tasks and milestones. They drive the percentage only when the journey is measured by them; a time-based project can use them as a plan.
- A task journey's activity is read from the ticks themselves. No progress events are written, so unticking is the undo.
- Subtasks go one level deep and serve as checklists.
- A journey measured by milestones has no daily plan or streak: moving a stage from 50% to 60% is not a daily habit. Track time on the same project if you want one.
- The idea form asks for one link; an idea can hold more, which the form keeps.
- "Just an idea" left the new-journey form: ideas are added in the Ideas section.
- The suggested next task never overwrites a next action you wrote yourself.

## 11. Changes made while building M6

- **The server holds the only running timer.** It is stored as a start time and pauses, so it survives quitting, restarting and another device. Starting one needs the server until offline work arrives (M9).
- The desktop core only counts on from what the screen last heard, to keep the tray and the end notification going while the window is minimised.
- A countdown that ends while the app is closed is finished when the app next opens, at the length it was set for.
- Pomodoro breaks are not recorded. Their lengths, and a break in progress, are kept on the computer.
- Focus minutes move a journey only if it is measured in time. Time typed into a journal entry is a note, so nothing is counted twice.
- Attachments are limited to 5 MB and saved to the Downloads folder. That needs no file-system access for the web interface and no file dialog.
- Search matches every word anywhere, including part of a word. PostgreSQL full-text search would not match parts, and one person's data is small.
- The tray shows the timer and offers Open and Quit. Closing the window still quits; keeping the app in the tray is M10.

## 12. Decisions made while building M7

- Points are settled when the progress page is read, not inside every write. The result is the same, because it is worked out from the records, and no other feature has to know about points.
- Achievements are not tied to one journey.
- Rewards are bought with points. Buying does not lower your level.
- The "comeback" achievement was left out: there is no clear rule for it that cannot be gamed by stopping on purpose.

## 13. Decisions made while building M8

- No background job on the server. Reminders are raised when the desktop app or a screen asks. Without an open app nothing could show them anyway, and weekly summaries are still produced on the day they are first asked for.
- The desktop core, not the web page, asks once a minute, because a minimised page may be put to sleep.
- A reminder is given to whichever device asks first.
- Reminders are on by default with morning, streak and evening times, quiet from 22:00 to 07:00, at most five a day.
- Charts use Recharts, from the agreed stack. Each has a table of the same figures.

## 14. Decisions made while building M9

- The queue replays ordinary requests instead of a separate `/sync/push`. Idempotency keys already exist, so there is one API to test.
- No mirror of the database on the device: answers are kept as they were read and fetched again when the change counter moves. This replaces the planned `change_seq` pull.
- A check every 10 seconds instead of a WebSocket. It works through any proxy and needs no new library.
- Only work that is safe to delay is queued. Creating or editing journeys, settings and rewards need the server.
- Offline previews leave streaks alone rather than guess them.

## 15. Decisions made while building M10

| Decision | Why |
| --- | --- |
| Emerald theme, three more palettes | The owner found the blue-violet purplish. A palette is a choice of this computer, like light or dark. |
| Icon rail; names on hover | Less text and more room. Every icon keeps a real label for screen readers. |
| Insights and Settings group screens behind tabs | Six places in the rail instead of fourteen. |
| Closing hides the window on macOS, quits on Windows, by default | What each system normally does. Both can be changed. |
| The system, not our file, says whether the app starts at login | The user can change it outside the app. |
| `momentum://` links only open screens | Any web page can make a link, so a link must not change anything. |
| The page asks Rust for a link's destination | Nothing from outside is put into a script run in the page. |
| The global shortcut is off until turned on | It takes keys away from every other program. |
| No sidebar translucency | It needs a private macOS API and lowers contrast. Optional in the brief. |
| Updates are designed but not switched on | An updater without signing keys and a release server would be unsafe or pretend. See below. |

### Updates, when releases exist

Use Tauri's updater plugin. Releases are built by CI, signed with a private key held only in CI secrets, and listed in a manifest fetched over HTTPS. The app carries the public key and refuses anything not signed by it. The user is asked before installing. Nothing of this is in the app yet.

## 16. Changes asked for after M10

The owner asked for these; the rules are in [CALCULATIONS.md](CALCULATIONS.md).

| Decision | Why |
| --- | --- |
| Only today and yesterday can change | A record that can be rewritten later means little. |
| Offline work still counts for 7 days | It was done at the time; only the sending was late. |
| Extra entries are kept but never shown past the target | The log stays true; "104 of 100" does not appear. |
| Reaching the target completes a journey, and undoing it reopens one | Nobody should have to say a finished book is finished. |
| Freezes are earned in a row, or bought | A free monthly allowance rewarded nothing. |
| A day is worth at most 100 XP | Otherwise many small tasks buy the whole shop in an afternoon. |
| Prices are 2, 6, 7 and 20 full days | The smallest is within a week, the largest about three. |
| A shop of power-ups replaces your own rewards | Points had no real link to money or things. |
| One break a month, up to 4 days | Days off without a limit make any streak meaningless. |

Pausing and moving a session still avoided a miss, so these followed:

| Decision | Why |
| --- | --- |
| Pausing costs the streak; only days off keep it | One allowance to understand, not two. |
| Leaving takes effect tomorrow | A pause at 23:00 must not erase the day. |
| A session moves once | Moving it every evening never missed it. |
| Plan changes wait while today is open | Lowering the target is not meeting it. |
| Old pauses keep the old rule | A rule should not take back what was already allowed. |

**Left open:** deleting a journey, or moving its start date later, still removes its missed days from the global streak.

## 17. Production readiness (M11)

| Decision | Why |
| --- | --- |
| Updates stay manual | An automatic updater needs a signing key kept safe for good and a public download place. |
| Releases are GitHub drafts, made by a version tag | Nothing becomes public without you pressing Publish. |
| Installers stay unsigned | Signing needs paid certificates. |
| The export is a zip of JSON and the original files | Readable without Momentum; there is no import, backups are for restoring. |
| Exports are saved by the desktop core | The web view never handles the bytes or chooses the address. |
| Restores are proven by a script, also in CI | A backup that was never restored is only hope. |
| The dependency audit is its own workflow | A new advisory should be seen, not block every push. |

