# Momentum — Testing Strategy

**Current state (M10):** 169 Rust tests and 44 UI tests. Server tests need PostgreSQL (`DATABASE_URL`).

Two more tests are skipped unless asked for, because they need a real Keychain and a running server with no accounts:
`MOMENTUM_E2E_URL=… MOMENTUM_E2E_SETUP_CODE=… cargo test -p momentum-client -- --ignored`

## Layers

| Layer              | Tool                                                                                           | Covers                                 |
| ------------------ | ---------------------------------------------------------------------------------------------- | -------------------------------------- |
| Domain unit tests  | `cargo test`, `proptest`                                                                       | progress, streaks, XP, timezones       |
| Server integration | `sqlx::test` with real PostgreSQL                                                              | routes, auth, isolation, transactions  |
| Migrations         | apply to an empty database and to the previous release's data                                  | upgrade safety                         |
| API contract       | regenerate OpenAPI and types, fail on difference                                               | client and server agreement            |
| Components         | Vitest + Testing Library                                                                       | forms, states, accessibility           |
| Core integration   | Rust tests with a mock server                                                                  | refresh, offline queue, timer recovery |
| End to end         | Playwright against the web build with a mocked transport; manual checklist for native features | user flows                             |
| Builds             | GitHub Actions on macOS and Windows; Docker build                                              | cross-platform                         |

Tauri's WebDriver support does not cover macOS, so native behaviour on the Mac is checked by hand.

## Required cases

| Area                 | Examples                                                                     |
| -------------------- | ---------------------------------------------------------------------------- |
| Progress             | set backwards; correction gives no credit; undo then redo; over target       |
| Weighted milestones  | the 56.25% example; zero total weight                                        |
| Timezones            | 23:59 and 00:00 in Asia/Kolkata; daylight saving zones; travel west and east |
| Missed and rest days | unfinished today; rest between two met days; pause and resume                |
| Freezes              | earned in a row, bought, order of use; same result after recalculation       |
| Old days             | only today and yesterday change; break limits                                |
| XP                   | repeated toggle; concurrent requests; reversal; the daily limit              |
| Duplicates           | same idempotency key twice; same key with a different body → 422             |
| Offline              | concurrent adds; conflicting sets; edit of a deleted record                  |
| Timer                | restart, sleep, clock change, second start                                   |
| Auth                 | token reuse, grace window, revocation, rate limit, other user's ID → 404     |
| Connectivity         | timeout, 502, HTML instead of JSON, TLS error, version too old               |

Domain functions receive "now" as a parameter, so tests never depend on the real clock.

## Rule

Never report a platform as verified unless the build or test actually ran on it.
