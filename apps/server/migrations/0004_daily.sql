-- A journey's days only count while it is active, so every other state is now
-- recorded as a span, not only pauses.
ALTER TABLE journey_pauses ADD COLUMN reason text NOT NULL DEFAULT 'paused'
    CHECK (reason IN ('paused', 'ended', 'not_started'));

INSERT INTO journey_pauses (user_id, journey_id, from_date, reason, change_seq)
SELECT j.user_id, j.id,
       CASE WHEN j.status IN ('idea', 'planned')
            THEN (j.created_at AT TIME ZONE u.timezone)::date
            ELSE (COALESCE(j.completed_at, j.updated_at) AT TIME ZONE u.timezone)::date END,
       CASE WHEN j.status IN ('idea', 'planned') THEN 'not_started' ELSE 'ended' END,
       j.change_seq
FROM journeys j
JOIN users u ON u.id = j.user_id
WHERE j.status IN ('idea', 'planned', 'completed', 'archived', 'discontinued')
  AND NOT EXISTS (SELECT 1 FROM journey_pauses p WHERE p.journey_id = j.id AND p.to_date IS NULL);

-- How many missed days a month each streak may forgive.
ALTER TABLE users ADD COLUMN freezes_per_month smallint NOT NULL DEFAULT 2
    CHECK (freezes_per_month BETWEEN 0 AND 10);

-- Rest, vacation and sick days, and days a session was moved to ('extra').
-- Without a journey it applies to every journey.
CREATE TABLE day_exceptions (
    id         uuid   PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid   NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    journey_id uuid,
    local_date date   NOT NULL,
    kind       text   NOT NULL CHECK (kind IN ('rest', 'vacation', 'sick', 'extra')),
    -- On an 'extra' day: the day the session was moved from.
    moved_from date,
    change_seq bigint NOT NULL,
    FOREIGN KEY (user_id, journey_id) REFERENCES journeys (user_id, id) ON DELETE CASCADE,
    CHECK (kind <> 'extra' OR journey_id IS NOT NULL)
);
CREATE UNIQUE INDEX day_exceptions_day
    ON day_exceptions (user_id, local_date, journey_id) NULLS NOT DISTINCT;
