//! Everything that happened, newest first, searchable.

use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::error::ApiError;

#[derive(Debug, Serialize, ToSchema, FromRow)]
pub struct TimelineItem {
    /// `journal`, `focus`, `progress`, `task`, `milestone` or `journey`.
    pub kind: String,
    pub id: Uuid,
    pub journey_id: Option<Uuid>,
    pub journey_name: Option<String>,
    pub at: DateTime<Utc>,
    pub local_date: NaiveDate,
    /// What was written or finished. Empty when the numbers say it all.
    pub title: String,
    pub detail: String,
    /// Seconds for a focus session, the amount for a progress entry.
    pub amount: Option<String>,
    /// The unit and method of a progress entry.
    pub unit: Option<String>,
    pub method: Option<String>,
    /// `add`, `set` or `correct` for progress; the status of a journey.
    pub entry_kind: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Timeline {
    pub items: Vec<TimelineItem>,
    pub more: bool,
}

pub struct Filter {
    pub words: Vec<String>,
    pub journey_id: Option<Uuid>,
    pub kind: Option<String>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub limit: i64,
}

/// Each kind of activity is read from where it already lives, so nothing has to
/// be written twice.
const QUERY: &str = "
WITH items AS (
    SELECT 'journal' AS kind, e.id, e.journey_id, e.occurred_at AS at, e.local_date,
        COALESCE(NULLIF(e.completed, ''), NULLIF(e.learned, ''), NULLIF(e.body, ''),
                 NULLIF(e.problems, ''), NULLIF(e.solutions, ''), e.next_action) AS title,
        '' AS detail,
        concat_ws(' ', e.completed, e.learned, e.problems, e.solutions, e.body,
                  e.next_action) AS haystack,
        NULL::text AS amount, NULL::text AS unit, NULL::text AS method,
        NULL::text AS entry_kind
    FROM journal_entries e WHERE e.user_id = $1 AND e.deleted_at IS NULL
  UNION ALL
    SELECT 'focus', s.id, s.journey_id, s.ended_at, s.local_date, COALESCE(t.title, ''), s.note,
        concat_ws(' ', t.title, s.note), s.duration_s::text, NULL, NULL, NULL
    FROM focus_sessions s
    LEFT JOIN tasks t ON t.user_id = s.user_id AND t.id = s.task_id
    WHERE s.user_id = $1 AND s.deleted_at IS NULL AND s.ended_at IS NOT NULL
  UNION ALL
    SELECT 'progress', p.id, p.journey_id, p.occurred_at, p.local_date, '', p.note, p.note,
        trim_scale(p.amount)::text, m.unit_label, m.method, p.kind
    FROM progress_events p
    JOIN metrics m ON m.user_id = p.user_id AND m.id = p.metric_id AND m.deleted_at IS NULL
    WHERE p.user_id = $1 AND p.voided_at IS NULL
      -- A session's entry is shown as the session.
      AND NOT EXISTS (SELECT 1 FROM focus_sessions f
          WHERE f.user_id = p.user_id AND f.event_id = p.id AND f.deleted_at IS NULL)
  UNION ALL
    SELECT 'task', t.id, t.journey_id, t.completed_at, t.completed_on, t.title, '', t.title,
        NULL, NULL, NULL, NULL
    FROM tasks t WHERE t.user_id = $1 AND t.deleted_at IS NULL AND t.completed_on IS NOT NULL
  UNION ALL
    SELECT 'milestone', s.id, s.journey_id, s.completed_at,
        (s.completed_at AT TIME ZONE u.timezone)::date, s.title, '', s.title, NULL, NULL, NULL,
        NULL
    FROM milestones s JOIN users u ON u.id = s.user_id
    WHERE s.user_id = $1 AND s.deleted_at IS NULL AND s.completed_at IS NOT NULL
  UNION ALL
    SELECT 'journey', j.id, j.id, j.created_at, (j.created_at AT TIME ZONE u.timezone)::date,
        j.name, j.description, concat_ws(' ', j.description, j.motivation, d.notes), NULL, NULL,
        NULL, j.status
    FROM journeys j
    JOIN users u ON u.id = j.user_id
    LEFT JOIN idea_details d ON d.user_id = j.user_id AND d.journey_id = j.id
    WHERE j.user_id = $1
)
SELECT i.kind, i.id, i.journey_id, j.name AS journey_name, i.at, i.local_date, i.title,
    i.detail, i.amount, i.unit, i.method, i.entry_kind
FROM items i
LEFT JOIN journeys j ON j.user_id = $1 AND j.id = i.journey_id
WHERE j.deleted_at IS NULL
  AND ($2::uuid IS NULL OR i.journey_id = $2)
  AND ($3::text IS NULL OR i.kind = $3)
  AND ($4::date IS NULL OR i.local_date >= $4)
  AND ($5::date IS NULL OR i.local_date <= $5)
  -- Every word must appear somewhere. strpos treats % and _ as ordinary letters.
  AND NOT EXISTS (SELECT 1 FROM unnest($6::text[]) AS word
      WHERE strpos(lower(concat_ws(' ', i.haystack, i.title, j.name)), word) = 0)
ORDER BY i.at DESC, i.id DESC
LIMIT $7";

pub async fn read(pool: &PgPool, user_id: Uuid, filter: Filter) -> Result<Timeline, ApiError> {
    let mut items: Vec<TimelineItem> = sqlx::query_as(QUERY)
        .bind(user_id)
        .bind(filter.journey_id)
        .bind(filter.kind)
        .bind(filter.from)
        .bind(filter.to)
        .bind(filter.words)
        .bind(filter.limit + 1)
        .fetch_all(pool)
        .await?;
    let more = items.len() > usize::try_from(filter.limit).unwrap_or(usize::MAX);
    if more {
        items.pop();
    }
    Ok(Timeline { items, more })
}
