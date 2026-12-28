# Momentum — Development Prerequisites

## 1. This MacBook (checked 2026-12-27)

macOS 27.2.1, Apple Silicon.

| Tool                     | Found                    | Action before M1                             |
| ------------------------ | ------------------------ | -------------------------------------------- |
| Xcode Command Line Tools | yes                      | none (full Xcode only needed for iOS later)  |
| rustup                   | 1.29.4 (Homebrew)        | add its tools to `PATH` (below)              |
| Rust                     | stable 1.101.0 installed | `rustc` is not on `PATH` yet                 |
| Node                     | 24.23.0                  | none                                         |
| pnpm                     | 12.18.0                  | none (the repo will pin a version)           |
| Docker                   | CLI 29.10.2              | **start Docker** — the daemon is not running |
| psql                     | 16.16                    | optional; the database runs in Docker        |
| GitHub CLI               | not installed            | optional                                     |

Put the Rust tools on `PATH` by adding this to `~/.zshrc`, then open a new terminal:

```bash
export PATH="$(brew --prefix rustup)/bin:$PATH"
```

Check:

```bash
rustc --version
```

Added during M1:

```bash
cargo install sqlx-cli --version 0.9.1 --no-default-features --features rustls,postgres
```

For Intel Mac builds (universal app):

```bash
rustup target add x86_64-apple-darwin
```

## 2. Windows laptop

1. Windows 10 (1809 or later) or 11.
2. **Microsoft C++ Build Tools** with "Desktop development with C++".
3. **WebView2 Runtime** (present on Windows 11 and most Windows 10).
4. Rust via `rustup-init.exe`, MSVC toolchain.
5. Node 24 LTS and pnpm.
6. Git.
7. Docker Desktop only if you want to run the server on this laptop; otherwise point the app at the Mac or homelab.

Windows installers are built on Windows (the laptop or GitHub Actions), not cross-compiled from the Mac.

## 3. Homelab

Docker Engine with Compose v2, your existing Nginx and `cloudflared`, and disk space for the database, uploads and backups. No Rust installation needed on the server.

## 4. Local development

The repository pins Rust 1.100.1
(`rust-toolchain.toml`); rustup installs it on first use.

On this Mac, Docker runs through Colima. Start it with `colima start`, then either
`docker context use colima` or add `--context colima` to `docker` commands.

Install the JavaScript packages:

```bash
pnpm install
```

Start the development database:

```bash
docker compose -f docker-compose.dev.yml up -d --wait
```

Start the server:

```bash
DATABASE_URL=postgres://momentum:momentum-dev-only@127.0.0.1:5433/momentum cargo run -p momentum-server
```

Start the app (enter `http://localhost:8080` as the server address):

```bash
pnpm dev
```

| Task | Command |
| --- | --- |
| Rust tests (need the dev database and `DATABASE_URL`) | `cargo test --workspace` |
| Rust lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| UI tests | `pnpm test` |
| Type check | `pnpm typecheck` |
| Lint and format | `pnpm lint` / `pnpm format` |
| Regenerate API types after changing endpoints | `pnpm generate:api` |
| Build an installer for this computer (into `target/release/bundle/`) | `pnpm build` |

`cargo test --workspace` also builds the desktop app, which needs the web files once:
`pnpm --filter @momentum/client build`.

## 5. Layout

| Path | Contents |
| --- | --- |
| `apps/client` | React UI and the Tauri Rust core |
| `apps/server` | API server and database migrations |
| `crates/domain` | calculation rules shared by both |
| `packages/` | UI components, API client, generated types |
| `infrastructure/` | Dockerfile, Nginx examples, backup and restore scripts |
| `docs/` | design documents; [the original brief](BRIEF.md) |
