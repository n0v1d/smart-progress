# Momentum — Security

Reviewed for M11 (December 2026). This is a review by the author of the code, not an independent audit.

## What protects your data

| Area | How |
| --- | --- |
| Passwords | Argon2id; 10 to 128 characters; only the hash is stored |
| Sessions | Random 256-bit tokens, stored hashed; short access token, rotating refresh token; reusing an old one signs that device out |
| On your computer | The refresh token is in the macOS Keychain or Windows Credential Manager; the web interface never sees a token |
| Guessing | Sign-in limited per address and per account |
| Other people's data | Every query is scoped to the signed-in user; a test refuses every non-public endpoint without a token |
| The app's web view | Strict Content Security Policy, no remote code, only the commands listed in `capabilities/` |
| Links | Only `http` and `https` can be saved or opened; `momentum://` links only show a screen |
| Uploads | Size limits, stored under random names, images checked by content |
| Network | The server is published on `127.0.0.1` only, the database on no port; redirects are refused; `http` needs an explicit choice and only works for local addresses |
| Caching | Every answer says `no-store`, so a proxy or CDN keeps no copy |
| Secrets | Read from `.env`, which Git ignores; not written to logs |

## Accepted limits

| Limit | Why, and what to do |
| --- | --- |
| Installers are not signed by Apple or Microsoft | Needs paid certificates ([RELEASE.md](RELEASE.md)). Download only from your own repository and compare checksums. |
| No two-factor sign-in | Use a long, unique password and keep registration closed. |
| Rate limits reset when the server restarts, and someone who knows your email can lock sign-in for 15 minutes | One small server; signed-in devices keep working. |
| The offline copy on your computer is not encrypted | It relies on disk encryption (FileVault or BitLocker). Signing out removes it, except changes still waiting to be sent. |
| Backups are not encrypted | They hold password hashes and your journal. Keep them private. |
| The server's database user is the PostgreSQL superuser | The database is reachable only from the server container. |
| A server owner can read everything | It is your server. |

## Dependencies

`pnpm audit` and `cargo audit` run weekly and when a lock file changes (`.github/workflows/audit.yml`). On 28 December 2026: no known vulnerabilities in the JavaScript packages; one in the Rust tree, `RUSTSEC-2026-0724` in `zbus`, which only a Linux desktop build contains. `chrono` and `chrono-tz` are marked unmaintained; they are not vulnerable.
