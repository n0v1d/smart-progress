# Momentum — Progress

| Milestone | Status |
| --- | --- |
| M0 Architecture and planning | approved |
| M1 Foundation | **built and checked on macOS; Windows awaits CI** |
| M2 – M12 | not started |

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
| CI workflow, Windows, Intel Mac, amd64 image | **not run** |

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
