# Momentum

A desktop app for finishing what you start: courses, books, projects and habits. You run the server
yourself, so your data stays with you.

- Daily targets, streaks and an activity heatmap
- Tasks, milestones and a list of ideas for later
- A focus timer and a journal
- Reminders, reports, points and streak power-ups
- Works offline and syncs when you are back
- Export your data at any time

## Install

You need the **server** on one computer and the **app** on every computer you use. Neither needs any
programming tools.

### 1. Start the server

Needs [Git](https://git-scm.com) and [Docker](https://docs.docker.com/get-docker/).

```bash
git clone https://github.com/n0v1d/smart-progress.git
```

```bash
cd smart-progress
```

```bash
cp .env.example .env
```

Open `.env` and set two values, each to its own long random text of letters
and numbers, at least 16 characters (`openssl rand -hex 32` makes one):

- `POSTGRES_PASSWORD`: the database password
- `BOOTSTRAP_TOKEN`: the setup code for creating your account

```bash
docker compose up -d --build
```

### 2. Install the app

Download the file for your computer from
[Releases](https://github.com/n0v1d/smart-progress/releases):

| Computer | File ends with |
| --- | --- |
| Mac with Apple silicon (M1 or newer) | `aarch64.dmg` |
| Mac with Intel | `x64.dmg` |
| Windows 10 or 11 | `x64-setup.exe` |

The app is not signed, so your computer warns you the first time:

- **Mac:** open it once, then go to System Settings → Privacy & Security → **Open Anyway**.
- **Windows:** choose **More info** → **Run anyway**.

### 3. Sign in

Open Momentum and enter the server address: `http://localhost:8080` if the server is on the same
computer. The first time, enter your setup code and create your account.

The server only accepts connections from its own computer. To use it from other computers, follow the
[deployment guide](docs/DEPLOYMENT.md).

## Help

Forgot your password? Run this on the server to get a temporary one:

```bash
docker compose exec server momentum-server reset-password you@example.com
```

| Guide | For |
| --- | --- |
| [Deployment](docs/DEPLOYMENT.md) | Homelab setup, backups and upgrades |
| [Releases](docs/RELEASE.md) | Updating the app and publishing a new version |
| [Security](docs/SECURITY.md) | What protects your data, and what does not |
| [Development](docs/DEVELOPMENT.md) | Working on the code |

Built with Tauri, React, Rust and PostgreSQL.
