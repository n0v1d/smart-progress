# Momentum — Progress

| Milestone | Status |
| --- | --- |
| M0 Architecture and planning | approved |
| M1 Foundation | done: CI passes on macOS (both) and Windows |
| M2 Accounts and onboarding | done: merged, CI passes on macOS (both) and Windows |
| M3 – M12 | not started |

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
account's sign-in for 15 minutes even for you. Working days and the active limit are saved but used
from M3. No keyboard shortcuts yet. An unsigned rebuild may make macOS ask for Keychain access.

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
