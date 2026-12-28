# Momentum — Homelab Deployment Plan

Cover images are kept in the `uploads` Docker volume (`UPLOAD_DIR`, `/data/uploads` in the container).
A backup needs that volume as well as the database.

Nothing is deployed to your homelab without your explicit instruction. These steps have been run with
Docker on a Mac and in GitHub Actions, not on your homelab.

## First installation

On the server, with Docker and Compose:

1. `git clone` your repository and `cd` into it.
2. `cp .env.example .env`, then set `POSTGRES_PASSWORD` and `BOOTSTRAP_TOKEN` (`openssl rand -hex 32`
   each). Set `TRUSTED_PROXIES` once you know where Nginx connects from (section 4).
3. `docker compose up -d --build --wait`
4. `curl http://127.0.0.1:8080/health/ready`
5. Add the Nginx file (section 4) and the Cloudflare hostname (section 5).
6. In the desktop app, enter `https://your-name`, then the setup code (`BOOTSTRAP_TOKEN`), and create
   your account.
7. Set up backups (section 6) and check one.

To move data from the server on your Mac to the homelab, back it up there, copy the folder over, and
restore it (section 6).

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

**Check that a backup can be restored** (it uses a throwaway database and changes nothing):

```bash
infrastructure/scripts/verify-backup.sh backups/momentum-<time>
```

`infrastructure/scripts/test-restore.sh` goes further: it fills a second, temporary server, destroys it
and restores it. GitHub runs it on every change.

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
| 413 on upload                           | `client_max_body_size` too small                            |
| Everyone rate limited together          | `TRUSTED_PROXIES` wrong, so all requests share one IP       |
| `lookup registry-1.docker.io ... i/o timeout` | the server's DNS or internet connection; check with `getent hosts registry-1.docker.io`, then run the command again |
