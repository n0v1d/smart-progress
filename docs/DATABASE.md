# Momentum — Database Design

PostgreSQL 18 on the server, SQLite on the device. Migrations are SQLx files; a released migration is never edited.

## 1. Conventions

- Primary keys: `uuid`, version 7 (time ordered; clients may generate them).
- Instants: `timestamptz` (UTC). Calendar days: `date` named `local_date`.
- Measured amounts: `numeric(14,3)`, never floating point.
- User-owned tables carry `user_id` (even when derivable), plus `created_at`, `updated_at`, `revision`, `change_seq`, `deleted_at`.
- Child rows reference parents by `(user_id, parent_id)` composite foreign keys, so the database itself refuses a cross-user link.
- Enumerations are `text` with `CHECK` constraints (easier to migrate than enum types).

## 2. Entity relationships

```mermaid
erDiagram
  users ||--o{ devices : registers
  devices ||--o{ sessions : has
  sessions ||--o{ refresh_tokens : rotates
  users ||--o{ journeys : owns
  users ||--o{ categories : defines
  categories ||--o{ journeys : groups
  journeys ||--|{ metrics : measures
  journeys ||--o{ schedule_versions : "planned by"
  metrics ||--o{ progress_events : records
  journeys ||--o{ tasks : contains
  tasks ||--o{ tasks : subtasks
  tasks ||--o{ task_dependencies : requires
  journeys ||--o{ milestones : has
  journeys ||--o{ resources : links
  journeys ||--o| idea_details : "while an idea"
  journeys ||--o{ journey_pauses : paused
  journeys ||--o{ focus_sessions : timed
  journeys ||--o{ journal_entries : logs
  journal_entries ||--o{ attachments : includes
  users ||--o{ day_exceptions : "rest, vacation, sick"
  journeys ||--o{ day_statuses : derived
  journeys ||--o| journey_stats : derived
  users ||--o{ xp_transactions : earns
  users ||--o{ user_achievements : unlocks
  users ||--o{ rewards : sets
  users ||--o{ reminders : configures
  users ||--o{ notifications : receives
  users ||--o{ operations : "idempotency"
```

## 3. Tables

### Identity

| Table            | Main columns                                                                                     | Constraints           |
| ---------------- | ------------------------------------------------------------------------------------------------ | --------------------- |
| `users`          | email, password_hash, display_name, role, timezone, week_start, working_days, active_limit, theme, onboarded_at | unique `lower(email)` |
| `devices`        | user_id, name, platform, app_version, last_seen_at                                               |                       |
| `sessions`       | user_id, device_id, access_token_hash, access_expires_at, expires_at, revoked_at                             | unique access hash    |
| `refresh_tokens` | session_id, token_hash, issued_at, used_at, expires_at                                           | unique hash           |

### Journeys

| Table               | Main columns                                                                                                                                                          |
| ------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `categories`        | name, colour                                                                                                                                                          |
| `journeys`          | name, description, icon, cover_file_id, accent, category_id, priority, motivation, status, start_date, deadline, next_action, completion_tier, position, completed_at |
| `metrics`           | journey_id, method, unit_label, start_value, target_value, is_primary — **one primary per journey** (partial unique index)                                            |
| `schedule_versions` | journey_id, effective_from, mode, weekdays (bit mask), times_per_week, full_target, min_target, weekly_target — unique `(journey_id, effective_from)`                 |
| `journey_pauses`    | journey_id, from_date, to_date, reason (`paused`/`ended`/`not_started`): every stretch a journey was not running                                                        |
| `resources`         | journey_id, title, url, file_id                                                                                                                                       |
| `idea_details`      | journey_id, difficulty, estimated_cost, currency, required_skills `text[]`, notes                                                                                     |

`status`: `idea, planned, active, paused, completed, archived, discontinued`.

The brief's "current progress", "current streak", "best streak", "time invested" and "predicted date" are **derived** values, held in `journey_stats`, never edited directly.

### Activity

| Table                   | Main columns                                                                                                                                                                                   |
| ----------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `progress_events`       | metric_id, journey_id, kind (`add`/`set`/`correct`), amount, occurred_at, local_date, timezone, source (`quick`/`manual`/`focus`/`task`), source_id, note, voided_at, void_reason, replaces_id |
| `tasks`                 | journey_id, parent_id, title, priority, weight, due_date, scheduled_date, completed_at, position                                                                                               |
| `task_dependencies`     | task_id, depends_on_id — cycles rejected by the server                                                                                                                                         |
| `milestones`            | journey_id, title, weight, percent_complete, due_date, completed_at                                                                                                                            |
| `focus_sessions`        | journey_id, task_id, mode, state, started_at, ended_at, paused_ms, duration_s, local_date, note                                                                                                |
| `journal_entries`       | journey_id, completed, learned, problems, solutions, body_md, next_action, confidence 1–5, minutes, occurred_at, local_date, `search tsvector`                                                 |
| `attachments` / `files` | entry_id → file: sha256, size, mime, original_name, storage_key                                                                                                                                |
| `day_exceptions`        | local_date, kind (`rest`/`vacation`/`sick`/`extra`), journey_id (null = all), moved_from                                                                                                       |

`focus_sessions` has a partial unique index allowing only **one running or paused session per user**.

### Derived (rebuildable)

| Table           | Main columns                                                                                             |
| --------------- | -------------------------------------------------------------------------------------------------------- |
| `day_statuses`  | journey_id, local_date, status, credit, full_target, min_target — primary key `(journey_id, local_date)` |
| `journey_stats` | current_value, percent, current_streak, best_streak, seconds_invested, predicted_date, last_activity_at  |
| `user_stats`    | global, perfect and weekly streaks (current and best), total_xp, level                                   |

### Rewards, reminders, sync

| Table               | Main columns                                                                                             |
| ------------------- | -------------------------------------------------------------------------------------------------------- |
| `xp_transactions`   | amount (may be negative), reason, source_key, local_date — append only; index `(user_id, source_key)`    |
| `user_achievements` | achievement_code, journey_id, unlocked_at, revoked_at                                                    |
| `purchases`         | item, cost, local_date — a row per thing bought in the shop                                              |
| `breaks`            | from_date, longer_used, extra_used — a booked break and the items it spent                               |
| `reminders`         | kind, journey_id, time, days, enabled                                                                    |
| `notifications`     | kind, title, body, dedupe_key (unique per user), deliver_at, delivered_device_id, read_at, snoozed_until |
| `operations`        | user_id, op_id, request_hash, response `jsonb`, created_at — primary key `(user_id, op_id)`              |

Achievement **definitions** live in code (`crates/domain`); only unlocks are stored.

**Built in M3** (`0003_journeys.sql`) differs from the tables above in these ways: links are
`journey_links` (attachments on a link wait for M6); categories have no colour yet; `files` has no name
or storage key, because the file on disk is named by its id; `journeys` has no `completion_tier` or
`position` yet.

**Built in M6** (`0006_focus_journal.sql`): `focus_sessions` (`paused_at`, `paused_s`, `event_id`; the
state is read from the timestamps), `journal_entries` (no `search` column) and `attachments` (its own
table, not `files`, so any kind of file can be attached to an entry).

**Built in M5** (`0005_projects.sql`): `tasks` (with `added_on`, `completed_on` and no scheduled date or
position: they list in the order added), `task_dependencies` (`task_id`, `needs_id`), `milestones`
(`percent`), `idea_details` (`skills`). Ticked tasks are the activity of a task journey: nothing is
written to `progress_events` for them.

**Built in M4** (`0004_daily.sql`): `day_exceptions`, `users.freezes_per_month` and `journey_pauses.reason`.
The derived tables above were **not** built. Day statuses and streaks are worked out from the log on each
read, which is simpler and cannot drift; they can be added as a cache if reading ever gets slow.

## 4. Important indexes

- `progress_events (user_id, local_date)` — heatmap and daily views.
- `progress_events (metric_id, occurred_at)` — folding.
- `journeys (user_id, status)`.
- `(user_id, change_seq)` on every synced table — pulling changes.
- GIN on `journal_entries.search`.

## 5. Writing progress (one transaction)

1. Lock the user row (serialises that user's writes and issues `change_seq`).
2. Insert into `operations`; if `op_id` exists, return the stored response.
3. Check ownership and, for `set`/`correct`, the base revision.
4. Insert the event.
5. (Later, if caches are added: recompute them.)
6. Reconcile XP and achievements.
7. Store the response; commit.

Either all of it happens or none of it does.

## 6. Client SQLite

One file per `(instance_id, user_id)` in the app's data folder. Created in code with `CREATE TABLE IF NOT EXISTS`.

| Table       | Purpose                                                                        |
| ----------- | ------------------------------------------------------------------------------ |
| `responses` | path, the server's answer (JSON), when it was read                             |
| `outbox`    | order, idempotency key, the request, a label, `pending`/`conflict`/`failed`    |
| `notes`     | the last change cursor seen, and a focus timer running without the server      |

It contains no password or token. It is **not** encrypted: anyone who can read your OS user account can read your kept journal.

## Built in M7 (`0007_progression.sql`)

- `xp_transactions`: append only. The sum for a `source_key` is what that thing is worth now; undoing appends a negative row.
- `user_achievements`: one row per user and code, with `revoked_at` when it stopped being true.
- `rewards`: a title, a price and `claimed_at`.
- `users.gamification`, `users.celebrated_at`, `journeys.size`.

## Built after M10 (`0009_shop_breaks.sql`)

- `purchases` and `breaks`; `day_exceptions.break_id` ties days to their break.
- `journeys.auto_completed`, so only a journey that finished itself reopens itself.
- `rewards`, `journeys.size` and `users.freezes_per_month` stay in the database, unused: released migrations are never edited, and dropping data is not worth it.

`0010_pause_restarts.sql` adds `journey_pauses.restarts`: whether a whole day in the span starts the journey's streak again.

## Built in M8 (`0008_reminders.sql`)

- `reminder_settings`: one row per user, absent until changed (the defaults apply).
- `journey_reminders`: a time and weekdays per journey.
- `notifications`: unique `(user_id, dedupe_key)` raises each reminder once; `delivered_device_id` gives it to one device.
- Reports and forecasts store nothing.
