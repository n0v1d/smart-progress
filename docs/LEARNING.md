# Momentum — Learning Notes

Concepts behind M0, in plain language. New ones are added each milestone.

## Client, server and "authoritative"

Your app (client) asks; your homelab (server) answers. When both could calculate a number, one must win. The server is authoritative, so two devices can never disagree permanently.

## Tauri: two programs in one

The window shows a web page (React) inside the operating system's own web engine. Behind it is a Rust program with real system access. They talk by sending messages (IPC). The web part is treated as less trusted, which is why it never gets your login token.

## Idempotency

An operation is idempotent if doing it twice has the same effect as doing it once. If your network drops after you press +1, the app cannot know whether it arrived, so it sends it again with the same ID. The server recognises the ID and does not add 2.

## Event log

Instead of storing "videos = 27", store each thing that happened: +1 on Monday, +2 on Tuesday. The total is the sum. You can undo one entry, fix history, and merge two devices.

## Database transaction

A group of changes that all succeed or all fail. Saving progress and awarding XP happen in one, so you never get one without the other.

## Migration

A numbered SQL file that changes the database's structure. Running them in order turns an empty database into the current one.

## Hashing and tokens

A hash is a one-way fingerprint. The server stores a slow hash of your password (Argon2id), so a stolen database does not reveal it. After login you get a short-lived _access token_ (like a day pass) and a _refresh token_ (used to get the next pass).

## Reverse proxy and tunnel

Nginx receives web requests and forwards them to the right container. Cloudflare Tunnel is an outgoing connection from your server to Cloudflare, so you open no ports on your router.

## Rust words you will meet in M1

- `async`/`await` — waiting for the network without blocking other work. Tokio runs it.
- `Result<T, E>` — a value that is either success or an error you must handle.
- Ownership and borrowing — the compiler's rules for who may use or change a value.
- Crate and workspace — a package, and a group of packages built together.

## TypeScript words

- **Strict mode** — the compiler rejects values that might be missing or of unknown type.
- **Generated types** — TypeScript descriptions produced from the server's API, so a renamed field fails the build instead of at runtime.

## Learned while building M1

### Cargo workspace
Three packages (`server`, `client`, `domain`) share one `Cargo.lock` and one `target/` folder, so they
always agree on library versions.

### Ownership in one real line
In `apps/server/src/lib.rs`, `AppState { pool }` moves the database pool into the router. `PgPool` is a
cheap handle, so cloning it shares the same connections rather than opening new ones.

### Errors with `?`
`db::instance_id(&state.pool).await?` means "give me the value, or return the error to my caller".
`ApiError` in `error.rs` then decides which HTTP status each error becomes, and keeps internal details
out of the response.

### Health checks: live and ready
*Live* asks "is the process running?". *Ready* asks "can it do its job?" (database reachable and
migrated). Docker uses *ready* to decide whether the container is healthy.

### Multi-stage Docker build
The first stage has the whole Rust compiler; the final image keeps only the finished program
(about 61 MB). Copying the manifests first lets Docker reuse compiled libraries when only your code changed.

### Tauri capabilities
`capabilities/default.json` lists the five commands the web page may call. Anything not listed is refused.

### Generated types
`pnpm generate:api` asks the server for its API description and turns it into TypeScript. Rename a
field in Rust and the TypeScript build fails at every place that used the old name.

## Learned while building M2

### Salted password hashes
Each password is hashed with its own random salt, so two people with the same password get different
values. Argon2id is deliberately slow and memory hungry, which makes guessing expensive.

### Why two tokens
The access token is sent with every request, so it lives only 15 minutes. The refresh token is sent
rarely and is replaced each time. If an old one shows up again, someone copied it, and the session ends.

### Single flight
When three requests find the token expired at once, only one may refresh. In `session.rs` a lock makes
the others wait and then reuse the result.

### Traits for testing
`SecretStore` is a trait: the app uses the Keychain, tests use a map in memory. The code in between
cannot tell the difference.

### Extractors
In Axum, adding `auth: Auth` to a handler's arguments is enough to require sign-in. The user id comes
from the token, never from what the request claims.

## Learned while building M3

### Replaying a log
`crates/domain/src/events.rs` keeps no running total. It sorts the entries by time and applies them one
by one, so undoing is just skipping a row, and history can never disagree with the total.

### A lock instead of luck
`services/write.rs` starts every write by updating your own user row. PostgreSQL makes a second write
wait until the first commits, so two copies of one request cannot both decide they are new.

### Optimistic concurrency
"I am on page 125" is only safe if nothing changed since you looked. The app sends the `revision` it
saw; if the row has moved on, the server answers `409` instead of overwriting.

### Money, pages and floating point
`0.1 + 0.2` is not exactly `0.3` in binary floating point. Amounts are `numeric` in PostgreSQL,
`Decimal` in Rust and strings in JSON.

### Composite foreign keys
`FOREIGN KEY (user_id, journey_id)` means a metric can only point at a journey of the same user. The
database enforces it even if a query is wrong.

## Learned while building M4

### Work it out, or store it?
A streak could be a number in a column, updated on every write. Then every edit, undo and timezone rule
must remember to fix it. `services/judge.rs` instead replays your log each time you look. Slower in theory,
but it cannot be wrong in a different way from the log. Add a cache only when you can measure the need.

### A day has a status, a streak reads statuses
`crates/domain/src/days.rs` turns facts (plan, days off, entries) into one status per day.
`streaks.rs` only reads those statuses. Two small steps are easier to test than one clever one.

### Dates are not moments
"28 December" has no time or timezone. `NaiveDate` in Rust and `date` in PostgreSQL store exactly that;
a moment (`DateTime<Utc>`) becomes a date only after you choose a timezone.

### Backups are only as good as the restore
`pg_dump` writes the database to a file; `restore.sh` loads it into a **new** database and renames it over
the old one only if that worked, so a broken backup cannot destroy good data.

## Learned while building M5

- **A dependency graph and deadlock.** "This waits for that" is a directed graph. If you can follow the arrows back to where you started, nothing on that loop can ever be done. `tasks::deadlocked` finds it with a depth-first search that marks each node _being visited_ or _cleared_; meeting a node that is still being visited means a loop. A parent also "waits for" its subtasks, so the same search covers both.
- **Composite foreign keys.** `FOREIGN KEY (user_id, journey_id, parent_id) REFERENCES tasks (user_id, journey_id, id)` makes PostgreSQL itself refuse a subtask whose parent is in another journey or belongs to someone else.
- **Soft delete.** Deleting sets `deleted_at` instead of removing the row. Other devices can later be told it is gone (milestone 9).
- **Deriving instead of recording.** A tick is stored once, on the task. The judge turns ticks into the same "events" the streak rules already understand, so tasks got streaks and heatmap colour without a second set of rules.
- **A total that grows.** A day in March must be judged against the tasks that existed in March, or adding a task today would retroactively create missed days. `Timeline::target_on` subtracts what was added later.

## Learned while building M6

- **Store facts, not a ticking number.** The database has no counter that goes up every second. It has `started_at`, `paused_at` and `paused_s`, and elapsed time is subtraction. Nothing can be lost by closing the app, because nothing was running.
- **Partial unique index.** `CREATE UNIQUE INDEX ... ON focus_sessions (user_id) WHERE ended_at IS NULL` makes PostgreSQL refuse a second unfinished session, even if two requests arrive together. Finished rows are not part of the index, so there can be any number of them.
- **Two clocks in Rust.** `Instant` only moves forward and is right for measuring short waits, but on macOS it stops while the computer sleeps. The timer uses `SystemTime`, the wall clock, so a nap still counts.
- **A thread and a `Mutex`.** The tray is updated by a background thread while commands change the timer from others. `Mutex<Option<Running>>` lets only one of them touch it at a time, and the compiler will not let you forget to lock it.
- **Path traversal.** A file name from outside, like `../../.ssh/key`, must never be used as a path. Keep only the last part, and write with `create_new` so nothing is overwritten.
- **Request size limits.** The server refuses bodies over 1 MB, and one route raises its own limit for attachments. Base64 makes data a third larger, so 5 MB travels as about 6.7 MB.
- **Markdown and XSS.** Markdown can contain HTML. `react-markdown` does not render it, so a pasted `<img onerror=...>` cannot run code.
- **`UNION ALL`.** The timeline is one query that stacks rows from six tables into the same columns, then sorts and filters them together.
- **`useSyncExternalStore`.** How React reads a value kept outside components, here the break timer in `localStorage`, and redraws when it changes.

## Learned while building M7

### A ledger instead of a counter

A `total_xp` column has to be right after every edit and undo, in every code path. A ledger is a list of additions and corrections. To update it, work out what each thing *should* be worth, compare with the sum recorded for it, and append the difference. Running that twice adds nothing, which is called being **idempotent**.

## Learned while building M8

### Unique keys as a memory

Each reminder has a key such as `streak:2026-12-28`. The table allows a key only once, so `INSERT … ON CONFLICT DO NOTHING` means "raise it unless it was raised already", with no separate check that two devices could both pass.

### Claiming work

`UPDATE … WHERE delivered_device_id IS NULL RETURNING …` both chooses rows and marks them taken in one statement. PostgreSQL locks each row while it changes, so a second device sees it as taken.

## Learned while building M9

### An outbox

A change made offline is saved as the exact request it would have sent, then sent later. The idempotency key goes with it, so if the first try did arrive and only the answer was lost, the server recognises it.

### Why the time is written down first

The server would otherwise date a change when it arrives, which may be days later. Writing the time into the request before the first try means every try says the same thing.

### A trait to stand in for the network

The offline code talks to a `Remote` trait. The app gives it the real server; tests give it a pretend one that can be switched off.

## Learned while building M10

- **CSS variables as a theme switch.** The whole app reads `--primary`; a palette only sets `--brand` on `<html>`, so no component knows which colour is chosen.
- **A ring is one SVG circle.** `stroke-dasharray` is its circumference and `stroke-dashoffset` hides the part not done; a CSS transition animates the change.
- **Run events.** Tauri reports "the window wants to close" before it does. Calling `prevent_close` and hiding instead is all "keep running in the tray" is.
- **Deep links are untrusted input.** `links.rs` turns a URL into one of a few known screens or nothing, and has tests for the things it must refuse.
- **macOS copy and paste need an Edit menu.** The keys are menu shortcuts, so a custom menu without those items silently breaks them.

## Learned after M10

- **A rule belongs to the server.** Hiding the date box would not stop an old entry; the server refuses it, and the screen only matches.
- **A new migration, never an edited one.** `0009` adds tables and leaves the unused columns alone, so a database that ran `0008` upgrades cleanly.
- **A ledger can say "no".** The daily limit is one more row with a negative amount, so the sum stays the truth and nothing is rewritten.
- **Earned things can be worked out.** Freezes are not stored: the server replays the days and counts them, so undoing an entry also takes back what it earned.
- **A new rule should not reach back.** `journey_pauses.restarts` is false on old rows, so streaks already counted stay as they were.
- **A range input is a slider.** `step={5}` snaps it, and the browser already handles dragging and the arrow keys.

## Learned while building M11

- **A backup is a claim until you restore it.** `test-restore.sh` destroys a throwaway server and brings it back; `verify-backup.sh` loads a dump into a database container that has no network.
- **Compose project names keep stacks apart.** `COMPOSE_PROJECT_NAME` gives the same file its own containers and volumes.
- **Database catalogues can check your code.** A test asks `information_schema` for every table with a `user_id`, so a new table cannot be forgotten by the export.
- **`REPEATABLE READ` is one snapshot.** All tables in an export are read as they were at the same moment.
- **Middleware sees every answer.** `map_response` adds `Cache-Control: no-store` once, for all routes.
- **CSV can attack a spreadsheet.** A cell starting with `=` is run as a formula, so it is prefixed with `'`.
- **A tag triggers a release.** CI jobs can run only `if` the pushed reference is a tag, after `needs` other jobs.

## Read next

The Rust Book (chapters 1–10), the Tauri v2 "Process Model" page, and the SQLx README.
