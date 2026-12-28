-- Focus sessions, the journal and its attachments.

CREATE TABLE focus_sessions (
    id         uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    journey_id uuid,
    task_id    uuid,
    mode       text        NOT NULL CHECK (mode IN ('pomodoro', 'countdown', 'stopwatch')),
    planned_s  integer     CHECK (planned_s BETWEEN 60 AND 43200),
    started_at timestamptz NOT NULL,
    -- Set while paused.
    paused_at  timestamptz,
    -- The pauses that have ended.
    paused_s   integer     NOT NULL DEFAULT 0 CHECK (paused_s >= 0),
    ended_at   timestamptz,
    duration_s integer     CHECK (duration_s >= 0),
    local_date date,
    note       text        NOT NULL DEFAULT '' CHECK (char_length(note) <= 2000),
    -- The progress entry this session added, if its journey is measured in time.
    event_id   uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    revision   bigint      NOT NULL DEFAULT 1,
    change_seq bigint      NOT NULL,
    deleted_at timestamptz,
    UNIQUE (user_id, id),
    FOREIGN KEY (user_id, journey_id) REFERENCES journeys (user_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, task_id) REFERENCES tasks (user_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, event_id) REFERENCES progress_events (user_id, id),
    CHECK ((ended_at IS NULL) = (duration_s IS NULL)),
    CHECK ((ended_at IS NULL) = (local_date IS NULL)),
    CHECK ((mode = 'stopwatch') = (planned_s IS NULL))
);
-- The database itself allows only one running or paused session per person.
CREATE UNIQUE INDEX focus_one_running ON focus_sessions (user_id)
    WHERE ended_at IS NULL AND deleted_at IS NULL;
CREATE INDEX focus_history ON focus_sessions (user_id, ended_at DESC);

CREATE TABLE journal_entries (
    id          uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id     uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    journey_id  uuid,
    completed   text        NOT NULL DEFAULT '' CHECK (char_length(completed) <= 4000),
    learned     text        NOT NULL DEFAULT '' CHECK (char_length(learned) <= 4000),
    problems    text        NOT NULL DEFAULT '' CHECK (char_length(problems) <= 4000),
    solutions   text        NOT NULL DEFAULT '' CHECK (char_length(solutions) <= 4000),
    -- Markdown.
    body        text        NOT NULL DEFAULT '' CHECK (char_length(body) <= 20000),
    next_action text        NOT NULL DEFAULT '' CHECK (char_length(next_action) <= 200),
    confidence  smallint    CHECK (confidence BETWEEN 1 AND 5),
    minutes     integer     CHECK (minutes BETWEEN 1 AND 1440),
    occurred_at timestamptz NOT NULL,
    local_date  date        NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    revision    bigint      NOT NULL DEFAULT 1,
    change_seq  bigint      NOT NULL,
    deleted_at  timestamptz,
    UNIQUE (user_id, id),
    FOREIGN KEY (user_id, journey_id) REFERENCES journeys (user_id, id) ON DELETE CASCADE
);
CREATE INDEX journal_time ON journal_entries (user_id, occurred_at DESC);

-- The bytes live on disk under `id`, like cover images.
CREATE TABLE attachments (
    id         uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid        NOT NULL,
    entry_id   uuid        NOT NULL,
    name       text        NOT NULL CHECK (char_length(name) BETWEEN 1 AND 200),
    mime       text        NOT NULL,
    size       bigint      NOT NULL CHECK (size > 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (user_id, entry_id) REFERENCES journal_entries (user_id, id) ON DELETE CASCADE
);
CREATE INDEX attachments_entry ON attachments (user_id, entry_id);
