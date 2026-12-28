# Momentum — Homelab Deployment Plan

Cover images are kept in the `uploads` Docker volume (`UPLOAD_DIR`, `/data/uploads` in the container).
A backup needs that volume as well as the database.

**Mostly a plan.** `docker-compose.yml`, the Dockerfile and `.env.example` exist. Through Compose the server reads `POSTGRES_PASSWORD`, `BOOTSTRAP_TOKEN`, `REGISTRATION_ENABLED`, `TRUSTED_PROXIES`, `MOMENTUM_PORT`, `LOG_FORMAT` and `RUST_LOG`. Nginx examples are in `infrastructure/nginx/` and backup scripts in `infrastructure/scripts/`. Nothing is deployed to your homelab without your explicit instruction.

## 1. Request path

```text
Desktop app → https://momentum.example.com → Cloudflare Tunnel → Nginx → momentum-server:8080 → PostgreSQL
```

Your domain goes only in your `.env` and Nginx file, never in the code.

## 2. Containers

| Service  | Image                                         | Network                           | Published port            | Volume    |
| -------- | --------------------------------------------- | --------------------------------- | ------------------------- | --------- |
| `server` | built from a multi-stage Dockerfile, non-root | `internal` + shared proxy network | none, or `127.0.0.1:8080` | `uploads` |
| `db`     | `postgres:18`                                 | `internal` only                   | **none**                  | `pgdata`  |

Both use `restart: unless-stopped` and health checks. The server runs migrations at startup while holding a database lock. Jobs run inside it, so there is no worker container.

Choose one:

- **Nginx on the host:** publish `127.0.0.1:8080` and proxy to it.
- **Nginx in Docker:** attach `server` to your existing network and proxy to `momentum-server-1:8080`; publish nothing.

## 3. Configuration

| Variable                            | Purpose                                          |
| ----------------------------------- | ------------------------------------------------ |
| `POSTGRES_PASSWORD`, `DATABASE_URL` | database credentials                             |
| `BOOTSTRAP_TOKEN`                   | required to create the first account             |
| `BIND_ADDRESS`                      | default `0.0.0.0:8080`                           |
| `TRUSTED_PROXIES`                   | networks whose forwarded-IP headers are believed |
| `REGISTRATION_ENABLED`              | default `false`                                  |
| `UPLOAD_DIR`                        | default `/data/uploads`                          |
| `RUST_LOG`                          | log level                                        |

`.env` is ignored by Git; `.env.example` holds placeholders only.

Generate secrets with:

```bash
openssl rand -hex 32
```

## 4. Nginx

Copy one of the examples and replace `momentum.example.com` with your own name:

- [`host.conf.example`](../infrastructure/nginx/host.conf.example): Nginx installed on the homelab.
- [`docker.conf.example`](../infrastructure/nginx/docker.conf.example): Nginx in Docker, with the network steps at the top of the file.

Set `TRUSTED_PROXIES` in `.env` to the address Nginx connects from, or everyone shares one rate limit.
Live updates (M9) will need WebSocket headers added.

## 5. Cloudflare

- Add a public hostname to your existing tunnel that points to Nginx.
- TLS ends at Cloudflare; the tunnel is encrypted to your server.
- **Do not** put Cloudflare Access or interactive challenges in front of this hostname: the desktop app cannot complete them.
- Do not cache `/api/*`.

## 6. Backups

From the project folder on the server:

```bash
infrastructure/scripts/backup.sh
```

Each run writes `backups/momentum-<time>/` with the database dump, the uploaded images and their
checksums, and keeps the newest backup of each of the last 7 days and 4 weeks. Give another folder as an
argument to write elsewhere. To run it every night, add this with `crontab -e`, using your own path:

```text
15 2 * * * cd /path/to/momentum && mkdir -p backups && infrastructure/scripts/backup.sh >>backups/backup.log 2>&1
```

**Copy the folder to another disk or machine.** A backup on the same disk is not a backup. It holds
password hashes, so keep it private. `.env` is not included; a new one with a new password works.

To restore, on the same or a new server with `.env` in place:

```bash
infrastructure/scripts/restore.sh backups/momentum-<time> --yes
```

It checks the checksums, loads the dump into a new database, swaps it in, puts the images back and starts
the server. Everything written after the backup is lost.

## Forgotten password

There is no email. On the server, this prints a temporary password and signs every device out:

```bash
docker compose exec server momentum-server reset-password you@example.com
```

## 7. Upgrades

1. Run the backup script.
2. `git pull` (or pull the new image tag).
3. `docker compose up -d --build`.
4. Check `/health/ready` and the version from `/api/v1/meta`.

Migrations are forward-only. To roll back, restore the backup and run the previous version. PostgreSQL major upgrades need a dump and restore, so the image is pinned to major version 18.

## 8. Troubleshooting (to be expanded with real cases)

| Symptom                                 | Likely cause                                                |
| --------------------------------------- | ----------------------------------------------------------- |
| 502 from Cloudflare                     | tunnel cannot reach Nginx, or Nginx cannot reach the server |
| App says the server returned a web page | Cloudflare Access or a challenge is active                  |
| Live updates never arrive               | WebSocket headers missing in Nginx                          |
| 413 on upload                           | `client_max_body_size` too small                            |
| Everyone rate limited together          | `TRUSTED_PROXIES` wrong, so all requests share one IP       |
