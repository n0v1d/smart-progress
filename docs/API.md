# Momentum — API Design

Proposed endpoints; system, auth and account ones exist. From M1 the generated OpenAPI document at `/api/openapi.json` is the source of truth.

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
| `GET /journeys` · `POST /journeys` · `GET /journeys/{id}` · `PATCH /journeys/{id}` · `DELETE /journeys/{id}` | 3   |
| `POST /journeys/{id}/transitions` — `{ to: "paused" }` and so on                                             | 3   |
| `GET /journeys/{id}/schedule` · `PUT /journeys/{id}/schedule` (new version)                                  | 3   |
| `POST /journeys/{id}/metrics` · `PATCH /metrics/{id}`                                                        | 3   |
| `POST /progress-events` · `POST /progress-events/{id}/void`                                                  | 3   |
| `GET /journeys/{id}/history`                                                                                 | 3   |
| `GET /categories` · `POST` · `PATCH` · `DELETE`                                                              | 3   |
| `GET /journeys/{id}/export?format=json\|csv`                                                                 | 3   |

Example:

```json
POST /api/v1/progress-events
{ "id": "0199…", "metric_id": "0198…", "kind": "add",
  "amount": "1", "occurred_at": "2026-12-27T18:30:00Z" }
```

The response returns the event **and** the recalculated journey summary, streaks and XP change, so the UI needs no second request. Amounts are strings to avoid floating point errors.

### Daily view

| Method and path                                                | M   |
| -------------------------------------------------------------- | --- |
| `GET /today`                                                   | 4   |
| `GET /dashboard`                                               | 4   |
| `GET /heatmap?from&to&journey_id&category_id`                  | 4   |
| `GET /days/{date}`                                             | 4   |
| `PUT /day-exceptions/{date}` · `DELETE /day-exceptions/{date}` | 4   |
| `POST /journeys/{id}/reschedule`                               | 4   |
| `GET /streaks`                                                 | 4   |

### Projects, focus, journal

| Method and path                                                                          | M   |
| ---------------------------------------------------------------------------------------- | --- |
| `GET /journeys/{id}/tasks` · `POST /tasks` · `PATCH /tasks/{id}` · `DELETE /tasks/{id}`  | 5   |
| `POST /tasks/{id}/complete` · `POST /tasks/{id}/reopen` · `PUT /tasks/{id}/dependencies` | 5   |
| `GET /journeys/{id}/milestones` · `POST /milestones` · `PATCH` · `DELETE`                | 5   |
| `GET /ideas` · `POST /ideas` · `PATCH /ideas/{id}` · `POST /ideas/{id}/convert`          | 5   |
| `POST /focus-sessions` · `GET /focus-sessions` · `GET /focus-sessions/current`           | 6   |
| `POST /focus-sessions/{id}/pause` · `/resume` · `/stop` · `PATCH /focus-sessions/{id}`   | 6   |
| `GET /journal` · `POST /journal` · `PATCH /journal/{id}` · `DELETE /journal/{id}`        | 6   |
| `POST /files` · `GET /files/{id}`                                                        | 6   |
| `GET /timeline?q&journey_id&type&from&to` · `GET /search?q`                              | 6   |

### Rewards, reminders, reports, sync

| Method and path                                                                                                          | M   |
| ------------------------------------------------------------------------------------------------------------------------ | --- |
| `GET /xp` · `GET /achievements` · `GET /rewards` · `POST` · `PATCH` · `POST /rewards/{id}/redeem`                        | 7   |
| `GET /reminders` · `PUT /reminders/{id}` · `GET /notifications` · `POST /notifications/{id}/read` · `/snooze` · `/claim` | 8   |
| `GET /analytics/summary?period&date` · `GET /analytics/trends` · `GET /reports/{weekly\|monthly}/{date}`                 | 8   |
| `POST /sync/push` · `GET /sync/changes?cursor` · `GET /ws`                                                               | 9   |
| `GET /export` (everything, as a zip)                                                                                     | 11  |

Cover images arrive with journeys (M3), so `POST /files` is pulled forward to M3 for images.

`POST /notifications/{id}/claim` lets only one of your devices show a given notification.

Notes on the M2 endpoints:

- Bootstrap takes `setup_code`, the server's `BOOTSTRAP_TOKEN`.
- Sign-in answers carry `access_token`, `expires_in`, `refresh_token`, `device_id` and `user`. Only the desktop core receives them.
- They need no `Idempotency-Key`: repeating any of them leaves the same state. Keys arrive with progress writes in M3.

## 3. Type generation

```text
Rust handlers + utoipa annotations
  → openapi.json (written by a server subcommand, committed)
  → openapi-typescript → packages/shared-types
  → openapi-fetch client in packages/api-client
```

CI regenerates both and fails if the committed files differ. Zod schemas validate forms only; the server validates everything again.
