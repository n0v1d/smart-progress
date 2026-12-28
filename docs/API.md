# Momentum — API Design

Endpoints up to M3 exist; later ones are proposed. From M1 the generated OpenAPI document at `/api/openapi.json` is the source of truth.

## 1. Conventions

- Base path `/api/v1`. JSON in `snake_case`.
- `Authorization: Bearer <access token>`.
- Every mutating request sends `Idempotency-Key: <uuid>`.
- Updates to existing records send `base_revision`; a stale one returns `409`.
- Lists use cursors: `?cursor=&limit=` → `{ "items": [], "next_cursor": null }`.
- Errors use `application/problem+json` (RFC 9457) with a stable `code`, plus `request_id` and field errors.
- Request bodies are size-limited and reject unknown fields.

| Status    | Meaning                                |
| --------- | -------------------------------------- |
| 400 / 422 | malformed / fails validation           |
| 401 / 403 | not signed in / not allowed            |
| 404       | missing **or** belongs to another user |
| 409       | conflict or stale revision             |
| 413 / 429 | too large / rate limited               |

## 2. Endpoints

`M` = milestone that introduces it.

### System

| Method and path         | Purpose                          | M   |
| ----------------------- | -------------------------------- | --- |
| `GET /health/live`      | process is up (not under `/api`) | 1   |
| `GET /health/ready`     | database reachable and migrated  | 1   |
| `GET /api/v1/meta`      | version and compatibility        | 1   |
| `GET /api/openapi.json` | schema                           | 1   |

### Auth and account

| Method and path                                                                           | M   |
| ----------------------------------------------------------------------------------------- | --- |
| `POST /auth/bootstrap` · `POST /auth/register` (only if enabled)                          | 2   |
| `POST /auth/login` · `POST /auth/refresh` · `POST /auth/logout` · `POST /auth/logout-all` | 2   |
| `GET /me` · `PATCH /me` · `POST /me/password`                                             | 2   |
| `GET /devices` · `PATCH /devices/{id}` · `DELETE /devices/{id}`                           | 2   |

### Journeys and progress

| Method and path                                                                                              | M   |
| ------------------------------------------------------------------------------------------------------------ | --- |
| `GET /journeys` · `POST /journeys` · `GET /journeys/{id}` · `PUT /journeys/{id}` · `DELETE /journeys/{id}`   | 3   |
| `POST /journeys/{id}/transitions` — `{ to: "paused", base_revision }`                                        | 3   |
| `POST /journeys/{id}/metrics` · `DELETE /metrics/{id}` (extra measures)                                      | 3   |
| `POST /progress-events` · `POST /progress-events/{id}/void` · `GET /journeys/{id}/history`                   | 3   |
| `GET /categories` (names in use)                                                                             | 3   |
| `POST /files` · `GET /files/{id}` — images as base64 in JSON, 700 KB at most                                 | 3   |
| `GET /journeys/{id}/export?format=json\|csv`                                                                 | 11  |

The journey export answers with a file: `json` (the default) holds the journey and its records, `csv` its
progress history, with cells that look like formulas turned into text. `GET /export` answers with a zip:
`data.json`, `files/` and a `README.txt`, without passwords or tokens. The desktop core saves both into
Downloads; the web interface only chooses what to export. Every answer carries `Cache-Control: no-store`.

`PUT /journeys/{id}` replaces everything editable, including the main measure and the daily plan. A
changed plan applies from today. Each journey in an answer lists `next_statuses`, and each measure the
entry `kinds` it accepts, so the app does not repeat those rules.

Example:

```json
POST /api/v1/progress-events
Idempotency-Key: 8d0f…
{ "id": "8d0f…", "metric_id": "0198…", "kind": "add", "amount": "1" }
```

`set` and `correct` also send the measure's `base_revision`. The answer holds the entry **and** the
recalculated journey, so the app needs no second request. Amounts are strings to avoid floating point
errors. Repeating a key returns the first answer; reusing it for a different request is `422`.

### Daily view

| Method and path                                                    | M   |
| ------------------------------------------------------------------ | --- |
| `GET /today` · `GET /dashboard`                                    | 4   |
| `GET /heatmap?from&to&journey_id&category`                         | 4   |
| `GET /days/{date}`                                                 | 4   |
| `POST /day-exceptions` · `DELETE /day-exceptions?from&to&journey_id` | 4 |
| `POST /journeys/{id}/reschedule`                                   | 4   |

- There is no separate streaks endpoint: streaks come inside journeys, `/today` and `/dashboard`.
- `/heatmap` answers up to 400 days, 371 when `from` is left out, and lists only days with work or a mark.
- Days off start today or later. Each booking is a break: one a month, up to 4 days; shop items extend it or add another. See [CALCULATIONS.md](CALCULATIONS.md).
- Removing days also undoes a session moved **from** one of them.
- `reschedule` takes `{ "from", "to" }` and works for active plans on set days. A session moves once; `to` may then only be the day it came from.
- Pausing, stopping, archiving or completing by hand takes effect from tomorrow. A plan changed while today (or the week) is open starts later; `schedule_from` on the journey says when.
- A progress entry may carry `on`, which is today or yesterday. Only for `add`. Entries cannot be edited, and only those of today and yesterday can be removed (`void`). Offline work keeps its own time (`occurred_at`) for up to 7 days.

### Projects, focus, journal

| Method and path                                                                          | M   |
| ---------------------------------------------------------------------------------------- | --- |
| `GET` · `POST /journeys/{id}/tasks`                                                      | 5   |
| `PUT` · `DELETE /tasks/{id}` · `POST /tasks/{id}/completion`                             | 5   |
| `GET` · `POST /journeys/{id}/milestones` · `PUT` · `DELETE /milestones/{id}`             | 5   |
| `GET` · `POST /ideas` · `PUT /ideas/{id}` · `POST /ideas/{id}/start`                     | 5   |
| `GET` · `POST /focus-sessions` · `GET /focus-sessions/current`                           | 6   |
| `POST /focus-sessions/{id}/pause` · `/resume` · `/stop` · `PUT` · `DELETE`               | 6   |
| `GET` · `POST /journal` · `PUT` · `DELETE /journal/{id}`                                 | 6   |
| `POST /journal/{id}/files` · `DELETE …/files/{file_id}` · `GET /attachments/{id}`        | 6   |
| `GET /timeline?q&journey_id&type&from&to&limit`                                          | 6   |
| `GET /progression` · `POST /progression/seen`                                            | 7   |
| `POST /purchases` (buy from the shop: `{ "item": … }`)                                   | 10  |
| `GET/PUT /reminders` · `PUT/DELETE /journeys/{id}/reminder`                              | 8   |
| `GET /notifications` · `POST /notifications/deliver` · `POST /notifications/shown`       | 8   |
| `POST /notifications/{id}/read` · `…/{id}/snooze` · `POST /notifications/read-all`       | 8   |
| `GET /reports?period&date` · `GET /journeys/{id}/forecast`                               | 8   |

### Reminders, reports, sync

| Method and path                                                                                                          | M   |
| ------------------------------------------------------------------------------------------------------------------------ | --- |
| `GET /reminders` · `PUT /reminders/{id}` · `GET /notifications` · `POST /notifications/{id}/read` · `/snooze` · `/claim` | 8   |
| `GET /analytics/summary?period&date` · `GET /analytics/trends` · `GET /reports/{weekly\|monthly}/{date}`                 | 8   |
| `GET /sync/cursor` · `POST /focus-sessions/record`                                                               | 9   |
| `GET /export` (everything, as a zip)                                                                                     | 11  |

`POST /notifications/{id}/claim` lets only one of your devices show a given notification.

Notes on the M2 endpoints:

- Bootstrap takes `setup_code`, the server's `BOOTSTRAP_TOKEN`.
- Sign-in answers carry `access_token`, `expires_in`, `refresh_token`, `device_id` and `user`. Only the desktop core receives them.
- They need no `Idempotency-Key`: repeating any of them leaves the same state. Keys arrive with progress writes in M3.

Notes on the M5 endpoints:

- Task and milestone writes answer with the whole list and the journey, so the screen needs no second request.
- `PUT` on a task, milestone or idea needs the `base_revision` it was edited from.
- Errors: `task_blocked` (409) when ticking a task that waits for another; `active_limit_reached` (409) when one more journey would pass the user's limit.
- Deleting an idea is deleting its journey.

Notes on the M6 endpoints:

- There is one running or paused session per user; starting another answers `focus_running` (409).
- Pause, resume and stop are safe to repeat: asking for the state a session is already in changes nothing.
- `elapsed_s` is worked out by the server when it answers. The app counts on from there.
- An attachment is sent and received as base64, at most 5 MB. Its route alone accepts a larger body (8 MB), so a reverse proxy must allow that too.
- Search is the timeline with `q`: every word must appear somewhere in the item or its journey's name.

## 3. Type generation

```text
Rust handlers + utoipa annotations
  → openapi.json (written by a server subcommand, committed)
  → openapi-typescript → packages/shared-types
  → openapi-fetch client in packages/api-client
```

CI regenerates both and fails if the committed files differ. Zod schemas validate forms only; the server validates everything again.
- `GET /progression` first brings the point ledger and achievements up to date, then returns the level, badges, records, history, the shop, the freezes held and what has not been celebrated. Calculating twice adds nothing.
- Buying fails with `not_enough_xp`. `PATCH /me` accepts `gamification`. A new journey accepts `tasks`, a list of up to 50 titles.
- A journey that reaches its target becomes `completed` by itself, and `active` again if it drops below.
- `POST /notifications/deliver` returns what the calling device should show and reserves it for that device. Call `/shown` afterwards. Unacknowledged reservations are released after 10 minutes. These calls, reading, and saving settings are safe to repeat without an `Idempotency-Key`; snoozing takes one.
- For work done offline, `POST /tasks/{id}/completion`, `POST /journal` and `POST /focus-sessions/{id}/stop` accept `at`; pause and resume accept `?at=`. It may not be in the future or more than a year old.
