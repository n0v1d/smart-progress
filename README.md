# Momentum

A self-hosted desktop app for finishing what you start: courses, books, projects and habits.
Tauri v2 and React on the desktop, Rust (Axum) and PostgreSQL on your own server.

**Status: M11 (production readiness).** Data export, tested backups, a security review and draft releases are in. Add journeys, log progress, and see what to do today: streaks,
rest days, an activity heatmap, a dashboard, tasks, milestones and an Idea Vault. Time your work with a
focus timer, keep a journal with attachments, and search a timeline of it all. See
[the roadmap](docs/ROADMAP.md) and [progress report](docs/PROGRESS.md).

## Run the server

Needs Docker with Compose.

```bash
cp .env.example .env
```

Set `POSTGRES_PASSWORD` and `BOOTSTRAP_TOKEN` in `.env` (`openssl rand -hex 32` makes a good value for
each), then:

```bash
docker compose up -d --build
```

```bash
curl http://127.0.0.1:8080/health/ready
```

The server listens only on the machine itself. For the homelab, Nginx and Cloudflare Tunnel, see
[deployment](docs/DEPLOYMENT.md), [security](docs/SECURITY.md) and [releases](docs/RELEASE.md).

## Run the desktop app

Needs the tools in [development setup](docs/DEVELOPMENT.md).

```bash
pnpm install
```

```bash
pnpm dev
```

Enter `http://localhost:8080` as the server address. On a new server the app asks for the setup code,
which is your `BOOTSTRAP_TOKEN`, and creates the administrator.

Forgot the password? This prints a temporary one:

```bash
docker compose exec server momentum-server reset-password you@example.com
```

To build an installer for the computer you are on (the output is in `target/release/bundle/`):

```bash
pnpm build
```

Installers are not signed with a paid certificate, so macOS and Windows will warn the first time.

## Work on the code

```bash
docker compose -f docker-compose.dev.yml up -d --wait
```

```bash
DATABASE_URL=postgres://momentum:momentum-dev-only@127.0.0.1:5433/momentum cargo run -p momentum-server
```

| Task | Command |
| --- | --- |
| Rust tests (need the dev database and `DATABASE_URL`) | `cargo test --workspace` |
| Rust lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| UI tests | `pnpm test` |
| Type check | `pnpm typecheck` |
| Lint and format | `pnpm lint` / `pnpm format` |
| Regenerate API types after changing endpoints | `pnpm generate:api` |

`cargo test --workspace` also builds the desktop app, which needs the web files once:
`pnpm --filter @momentum/client build`.

## Layout

| Path | Contents |
| --- | --- |
| `apps/client` | React UI and the Tauri Rust core |
| `apps/server` | API server and database migrations |
| `crates/domain` | calculation rules shared by both |
| `packages/` | UI components, API client, generated types |
| `infrastructure/` | Dockerfile, Nginx examples, backup and restore scripts |
| `docs/` | design documents; [the original brief](docs/BRIEF.md) |
