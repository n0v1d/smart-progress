# Momentum — Instructions for AI agents and contributors

Momentum is a self-hosted desktop app (Tauri v2 + React) with a Rust/Axum/PostgreSQL backend. The requirements are in `docs/BRIEF.md`; the design is in `docs/`.

## Current state

M1 (foundation), M2 (accounts and onboarding), M3 (journeys and progress), M4 (daily discipline), M5 (project management), M6 (focus and journal), M7 (gamification), M8 (reminders and analytics), M9 (offline and sync) and M10 (native desktop and redesign) are implemented. See `docs/PROGRESS.md`.

The owner wants little interruption: work one milestone at a time, decide small things yourself, commit to `main` (no milestone branches) and push when a milestone or request is done, then report.

## Read before changing

| Topic                      | File                    |
| -------------------------- | ----------------------- |
| Structure and boundaries   | `docs/ARCHITECTURE.md`  |
| Progress, streak, XP rules | `docs/CALCULATIONS.md`  |
| Schema                     | `docs/DATABASE.md`      |
| Endpoints                  | `docs/API.md`           |
| UI                         | `docs/DESIGN_SYSTEM.md` |
| Why things are so          | `docs/DECISIONS.md`     |

## Rules

- Do not change the technology stack without asking.
- Calculation rules live only in `crates/domain`. Never re-implement them in TypeScript.
- The webview never receives tokens and never calls the server directly.
- Every database query is scoped by the signed-in user's ID.
- Every mutating endpoint is idempotent.
- Never edit a released migration.
- Platform-specific code goes in `src-tauri/src/platform/`.
- No placeholder buttons or fake data in the UI.
- Never commit secrets. Never hardcode the production domain.
- Never deploy to or reconfigure the homelab without explicit instruction.
- Claim a platform works only if a build or test ran on it.
- Explain new Rust, TypeScript, database and networking ideas in `docs/LEARNING.md`; the owner is learning while building.
- No unrelated features; prefer the simple solution.

## End of each milestone

Update the docs and add the ten-point report to `docs/PROGRESS.md`: implemented, files, decisions, how it works, commands, manual tests, automated results, limitations, concepts, next step.
