# Momentum — Architecture

Status: **approved design; M1 (foundation) and M2 (accounts) are implemented.** Parts marked for later milestones do not exist yet.
Requirements source: [BRIEF.md](BRIEF.md). Deviations and conflicts: [DECISIONS.md](DECISIONS.md).

## 1. System overview

```mermaid
flowchart LR
  subgraph Device["Desktop app (macOS / Windows)"]
    UI["React UI<br/>(webview)"]
    Core["Rust core (Tauri)<br/>HTTP, tokens, cache, sync, timer"]
    SQLite[("SQLite<br/>cache + outbox")]
    Keychain[("OS credential store")]
    UI -- "typed IPC commands" --> Core
    Core --> SQLite
    Core --> Keychain
  end
  subgraph Homelab["Homelab (Docker)"]
    Nginx["Existing Nginx"]
    API["momentum-server (Axum)<br/>API + background jobs"]
    PG[("PostgreSQL")]
    Files[("uploads volume")]
    Nginx --> API
    API --> PG
    API --> Files
  end
  Core -- "HTTPS + WebSocket" --> CF["Cloudflare edge"]
  CF -- "Tunnel" --> Nginx
```

Three ideas carry the whole design:

1. **The server is authoritative.** Streaks, XP, achievements and completion are computed there.
2. **The Rust core owns the network.** The webview never holds a token and never calls the server directly.
3. **Calculation rules are written once**, in a pure Rust crate used by both server and desktop core.

## 2. Monorepo layout

The repository root is the monorepo (the brief's `momentum/`).

```text
.
├── Cargo.toml              # Rust workspace
├── pnpm-workspace.yaml     # JS workspace
├── rust-toolchain.toml     # pinned compiler
├── apps/
│   ├── client/
│   │   ├── src/            # React: routes, features, app shell
│   │   └── src-tauri/      # Rust core, capabilities, native adapters
│   └── server/
│       ├── src/            # Axum: routes, services, db, jobs
│       ├── migrations/     # SQLx migrations (PostgreSQL)
│       └── tests/
├── crates/
│   └── domain/             # pure Rust: progress, streaks, XP, sync op types
├── packages/
│   ├── ui/                 # design tokens + shared components (shadcn based)
│   ├── api-client/         # typed client, query hooks, transport interface
│   └── shared-types/       # generated from OpenAPI, plus Zod form schemas
├── infrastructure/
│   ├── docker/
│   ├── nginx/
│   └── scripts/            # backup, restore, upgrade
├── docs/
├── docker-compose.yml
└── .env.example
```

One addition to the recommended structure: `crates/domain` (see section 5).

`crates/domain` has **no** database, network, clock or filesystem access. Inputs are plain values (events, schedule versions, "today"); outputs are plain values. That makes every streak and progress rule testable in milliseconds.

## 3. Component responsibilities

### Server (`apps/server`)

| Layer       | Does                                                           | Does not                    |
| ----------- | -------------------------------------------------------------- | --------------------------- |
| `routes/`   | parse, validate, authorise, map errors, OpenAPI annotations    | contain SQL or rules        |
| `services/` | transactions, call `domain`, write derived state               | know about HTTP             |
| `db/`       | SQLx queries, every one scoped by `user_id`                    | make decisions              |
| `jobs/`     | Tokio tasks: day rollover, reminders, summaries, token cleanup | run as a separate container |

The background worker is a set of Tokio tasks inside the API process. Jobs take a PostgreSQL advisory lock, so they can move to a second container later without code changes.

### Desktop core (`apps/client/src-tauri`)

| Module        | Responsibility                                     | Arrives     |
| ------------- | -------------------------------------------------- | ----------- |
| `http`        | request proxy, single-flight token refresh         | M1, M2      |
| `credentials` | refresh token in Keychain / Credential Manager     | M2          |
| `cache`       | SQLite read cache, one file per server and account | M9          |
| `sync`        | outbox, push, pull, WebSocket listener             | M9          |
| `timer`       | counts on for the tray and the end notification    | M6          |
| `platform/`   | tray, menu, notifications, autostart, deep links   | M6, M8, M10 |

`platform/` is the only place with `#[cfg(target_os = …)]`.

### UI (`apps/client/src`)

- TanStack Query holds **server data**.
- Zustand holds **UI-only state** (sidebar, command palette, theme choice).
- React Hook Form + Zod handle forms.
- No streak, XP or completion rule is implemented in TypeScript.

## 4. Desktop ↔ server communication

`packages/api-client` is built on `openapi-fetch`, which accepts a custom `fetch`. That is the platform seam:

| Platform              | Transport                                                     |
| --------------------- | ------------------------------------------------------------- |
| Desktop, later mobile | custom `fetch` → Tauri command `api_request` → Rust `reqwest` |
| Future web            | browser `fetch` with secure cookies                           |

```mermaid
sequenceDiagram
  participant UI as React
  participant Core as Rust core
  participant S as Server
  UI->>Core: invoke api_request(GET /journeys)
  Core->>S: GET /api/v1/journeys (Bearer access token)
  S-->>Core: 401 token expired
  Core->>S: POST /api/v1/auth/refresh (one in flight at a time)
  S-->>Core: new access + refresh token
  Core->>S: retry GET
  S-->>Core: 200
  Core-->>UI: response without any credentials
```

Consequences:

- Content Security Policy can forbid all remote connections from the webview.
- No CORS configuration is needed for desktop.
- `api_request` accepts only a **path** beginning `/api/`. The host comes from saved configuration, so injected UI code cannot send the token elsewhere.
- Auth responses are consumed inside the core. Login and refresh are dedicated commands, never passed through the proxy.

Server URL rules: `https` required, except `http` on `localhost` / `127.0.0.1` / `[::1]`, and on private-network addresses only after an explicit "allow insecure connection" toggle.

Compatibility check: `GET /api/v1/meta` returns `{ service, instance_id, server_version, api_version, min_client_version, setup_required, registration_open }`.

Before sending a password or refresh token, the core checks that `instance_id` still matches. The stored token is filed under the server address and that id together.

## 5. Sharing logic without duplication

The brief asks for immediate offline previews **and** no duplicated business logic. Both are possible because the server and desktop core are both Rust:

```mermaid
flowchart TD
  D["crates/domain<br/>progress, streaks, XP rules"]
  D --> Server["Server: authoritative result"]
  D --> Core["Desktop core: provisional result while offline"]
  Core --> UI["UI shows it marked as pending"]
  Server --> UI2["UI replaces it after sync"]
```

The UI only ever renders numbers it was given. A future web build can use the server's answers directly, or compile `domain` to WebAssembly if it needs offline support.

## 6. Authentication flow

**Tokens are random opaque strings, not JWTs.** The database stores only their SHA-256 hashes.

| Token   | Lifetime                              | Stored on device        |
| ------- | ------------------------------------- | ----------------------- |
| Access  | 15 minutes                            | memory of the Rust core |
| Refresh | 60 days sliding, rotated on every use | OS credential store     |

Why not JWT: with one server and one database, a lookup per request costs almost nothing, revocation is immediate, and there is no signing key to protect or rotate.

```mermaid
sequenceDiagram
  participant App
  participant S as Server
  App->>S: GET /meta
  alt setup_required
    App->>S: POST /auth/bootstrap (BOOTSTRAP_TOKEN, email, password)
  else
    App->>S: POST /auth/login (email, password, device name)
  end
  S->>S: Argon2id verify, create device + session
  S-->>App: access token, refresh token, user
  App->>App: refresh token to Keychain / Credential Manager
```

- **First user:** `POST /auth/bootstrap` works only while no user exists **and** the request carries `BOOTSTRAP_TOKEN` from the server's `.env`. A stranger who finds your new public URL first cannot claim it.
- **Passwords:** Argon2id (`m=19456 KiB, t=2, p=1`), at most four hashes at once.
- **Rotation and reuse:** every refresh issues a new token. Reusing an old one revokes the whole session, except that the immediately previous token is accepted for 60 seconds. Without that grace window, one lost response on a bad network logs you out.
- **Devices:** each session belongs to a device row; list, revoke one, or revoke all.
- **Rate limits:** in memory: 30 sign-in requests a minute per address and 10 password attempts per account per 15 minutes. The client IP is read from `CF-Connecting-IP` / `X-Forwarded-For` **only** when the peer is in `TRUSTED_PROXIES`.
- **Registration:** disabled by default.
- **Isolation:** every query takes `user_id` from the session, never from the request body. Another user's ID returns `404`.

## 7. Synchronisation architecture (built in M9, prepared from M3)

### Prepared from the first write endpoint

- IDs are UUIDv7 and may be generated by the client.
- Every mutating request carries an `Idempotency-Key` (the operation ID). The server stores the result and replays it on repeat.
- Progress is an append-only event log, never an overwritten number.
- Rows carry a `revision`; deletes are soft (`deleted_at`).

Without these, adding offline support in M9 would mean rewriting M3–M8.

### M9 design

```mermaid
sequenceDiagram
  participant UI
  participant Core as Rust core
  participant DB as SQLite
  participant S as Server
  UI->>Core: log +1 video
  Core->>DB: insert outbox op, apply provisional state (one transaction)
  Core-->>UI: updated view, "Pending changes"
  Core->>S: POST /sync/push [ops]
  S->>S: skip known op ids, apply in a transaction, recompute
  S-->>Core: result per op: applied / duplicate / conflict / rejected
  Core->>S: GET /sync/changes?cursor=N
  S-->>Core: changed rows + tombstones + new cursor
  Core->>DB: apply, rebuild provisional state from remaining ops
  Core-->>UI: "All changes saved"
```

| Operation                          | Concurrent edit behaviour                                            |
| ---------------------------------- | -------------------------------------------------------------------- |
| `progress.add` (+1)                | always applies; additions commute                                    |
| `progress.set` (now on page 125)   | carries the metric's base revision; stale → **conflict**, you choose |
| `progress.correct`                 | same as `set`                                                        |
| task complete, journal create      | idempotent; applies                                                  |
| journey or task field edit         | per field; same field changed on both sides → conflict               |
| edit of a deleted record           | conflict, offering restore or discard                                |
| focus sessions overlapping in time | both kept, flagged for you to fix                                    |

- The change cursor is a **per-user sequence** incremented inside the writing transaction. A plain global sequence can commit out of order and silently skip rows.
- The WebSocket only says "something changed"; the client then pulls. Data has one path, so a missed message is harmless.
- Failed operations are never discarded automatically. They stay visible with retry and discard actions.
- Cache files are keyed by `(instance_id, user_id)`. Changing server or account opens a different file; you are warned if the old one still has pending changes.

Status shown in the UI: Connected · Offline · Syncing · All changes saved · Pending changes · Conflict detected.

## 8. Security baseline

- Tauri capabilities list each permitted command and plugin permission; no shell or general filesystem access.
- CSP: `default-src 'self'; connect-src ipc: http://ipc.localhost; img-src 'self' data: blob:`; no remote scripts.
- Images and attachments are fetched by the core and handed to the UI as local data. Uploads are limited (700 KB for covers, 5 MB for attachments), type-checked by content, stored under random names and downloaded as attachments.
- Journal Markdown is rendered with raw HTML disabled. External links open in the system browser after scheme checking.
- Logs use `tracing` with request IDs; passwords, tokens and journal text are never logged.
- PostgreSQL has no published port.

## 9. Technology compatibility assessment

Registry versions checked on **2026-12-27**. The M1 parts of this table have been compiled and tested together on macOS (Apple Silicon); entries for later milestones (keyring, tower_governor, argon2, chrono, React Router, SQLite) are still unproven.

| Area                               | Pin                                    | Note                                   |
| ---------------------------------- | -------------------------------------- | -------------------------------------- |
| Rust | 1.100.1 | SQLx 0.9 needs ≥ 1.94; no 1.101 Docker image existed yet |
| Tauri / CLI / API                  | 2.13                                   | official plugins are on 2.x            |
| Axum / Tokio                       | 0.8.9 / 1.55                           |                                        |
| SQLx                               | 0.9.1                                  | PostgreSQL on server, SQLite on client |
| utoipa + utoipa-axum + swagger-ui  | 6.0 / 0.3 / 10.0                       | released as a matching set             |
| tower_governor                     | 0.8                                    | targets Axum 0.8                       |
| argon2                             | 0.6                                    |                                        |
| Time                               | chrono 0.4 + chrono-tz 0.10            | SQLx has no `jiff` support             |
| Credentials                        | keyring-core 1.x + native store crates |                                        |
| PostgreSQL                         | 18                                     | 19.0 is only weeks old                 |
| Node / pnpm                        | 24 LTS / 12                            | React Router 8 needs Node ≥ 22.22      |
| React / React Router               | 19.3 / 8.5                             |                                        |
| Vite / Vitest / Tailwind           | 8.4 / 5.1 / 4.3                        |                                        |
| **TypeScript**                     | **6.0.3, not 7.x**                     | see below                              |
| openapi-typescript / openapi-fetch | 7.13 / 0.17                            |                                        |
| Lint and format                    | Biome 2.6, rustfmt, Clippy             |                                        |

Traps found:

1. **TypeScript 7 is "latest" but the tooling has not caught up.** `openapi-typescript` 7.13 declares `typescript ^5`. Pin 6.0 for the app, and give only the code generation package its own 5.9.
2. **Two SQLite wrappers would clash.** `rusqlite` 0.44 and `sqlx-sqlite` 0.9.1 require incompatible versions of the native `libsqlite3-sys`, and one Cargo workspace can link only one. Use SQLx on both sides.
3. **`tauri-plugin-sql` is not used.** It lets the webview run SQL, which is broader than needed.
