-- Numbers each user's changes, so that a device can later ask for "everything
-- after number N" (offline sync, milestone 9).
ALTER TABLE users ADD COLUMN change_counter bigint NOT NULL DEFAULT 0;

-- One row per write request that succeeded, so a repeat is answered without
-- being applied again.
CREATE TABLE operations (
    user_id      uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    op_id        uuid        NOT NULL,
    request_hash bytea       NOT NULL,
    status       smallint    NOT NULL,
    response     jsonb       NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, op_id)
);

-- Uploaded files. The bytes live on disk under `id`, never under a user's name.
CREATE TABLE files (
    id         uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    mime       text        NOT NULL CHECK (mime IN ('image/jpeg', 'image/png', 'image/webp')),
    size       bigint      NOT NULL CHECK (size > 0),
    sha256     bytea       NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, id)
);

CREATE TABLE categories (
    id         uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name       text        NOT NULL CHECK (char_length(name) BETWEEN 1 AND 40),
    created_at timestamptz NOT NULL DEFAULT now(),
    change_seq bigint      NOT NULL,
    UNIQUE (user_id, id)
);
CREATE UNIQUE INDEX categories_name ON categories (user_id, lower(name));

-- Child tables point at (user_id, parent_id), so the database itself refuses to
-- link one user's row to another's.
CREATE TABLE journeys (
    id            uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id       uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name          text        NOT NULL CHECK (char_length(name) BETWEEN 1 AND 120),
    description   text        NOT NULL DEFAULT '' CHECK (char_length(description) <= 2000),
    motivation    text        NOT NULL DEFAULT '' CHECK (char_length(motivation) <= 1000),
    next_action   text        NOT NULL DEFAULT '' CHECK (char_length(next_action) <= 200),
    icon          text        NOT NULL,
    accent        text        NOT NULL,
    priority      text        NOT NULL DEFAULT 'normal' CHECK (priority IN ('low', 'normal', 'high')),
    status        text        NOT NULL CHECK (status IN
        ('idea', 'planned', 'active', 'paused', 'completed', 'archived', 'discontinued')),
    category_id   uuid,
    cover_file_id uuid,
    start_date    date        NOT NULL,
    deadline      date,
    completed_at  timestamptz,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now(),
    revision      bigint      NOT NULL DEFAULT 1,
    change_seq    bigint      NOT NULL,
    deleted_at    timestamptz,
    UNIQUE (user_id, id),
    FOREIGN KEY (user_id, category_id) REFERENCES categories (user_id, id),
    FOREIGN KEY (user_id, cover_file_id) REFERENCES files (user_id, id)
);
CREATE INDEX journeys_user_status ON journeys (user_id, status);
CREATE INDEX journeys_changes ON journeys (user_id, change_seq);

CREATE TABLE journey_links (
    journey_id uuid     NOT NULL,
    user_id    uuid     NOT NULL,
    position   smallint NOT NULL,
    title      text     NOT NULL CHECK (char_length(title) BETWEEN 1 AND 120),
    url        text     NOT NULL CHECK (char_length(url) BETWEEN 1 AND 2000),
    PRIMARY KEY (journey_id, position),
    FOREIGN KEY (user_id, journey_id) REFERENCES journeys (user_id, id) ON DELETE CASCADE
);

CREATE TABLE metrics (
    id           uuid          PRIMARY KEY DEFAULT uuidv7(),
    user_id      uuid          NOT NULL,
    journey_id   uuid          NOT NULL,
    method       text          NOT NULL CHECK (method IN
        ('count', 'pages', 'time', 'habit', 'percentage', 'custom')),
    unit_label   text          NOT NULL CHECK (char_length(unit_label) BETWEEN 1 AND 24),
    -- Progress made before the journey was added. It is not activity.
    start_value  numeric(14,3) NOT NULL DEFAULT 0 CHECK (start_value >= 0),
    target_value numeric(14,3) CHECK (target_value > 0),
    is_primary   boolean       NOT NULL,
    created_at   timestamptz   NOT NULL DEFAULT now(),
    updated_at   timestamptz   NOT NULL DEFAULT now(),
    revision     bigint        NOT NULL DEFAULT 1,
    change_seq   bigint        NOT NULL,
    deleted_at   timestamptz,
    UNIQUE (user_id, id),
    FOREIGN KEY (user_id, journey_id) REFERENCES journeys (user_id, id) ON DELETE CASCADE
);
CREATE UNIQUE INDEX metrics_one_primary ON metrics (journey_id) WHERE is_primary AND deleted_at IS NULL;
CREATE INDEX metrics_journey ON metrics (user_id, journey_id);

-- A new version from each day the plan changes. Past days keep their own.
CREATE TABLE schedule_versions (
    id             uuid          PRIMARY KEY DEFAULT uuidv7(),
    user_id        uuid          NOT NULL,
    journey_id     uuid          NOT NULL,
    effective_from date          NOT NULL,
    -- 'none' records that the daily plan was removed from this day on.
    mode           text          NOT NULL CHECK (mode IN ('weekdays', 'times_per_week', 'none')),
    weekdays       smallint      CHECK (weekdays BETWEEN 1 AND 127),
    times_per_week smallint      CHECK (times_per_week BETWEEN 1 AND 7),
    full_target    numeric(14,3) CHECK (full_target > 0),
    min_target     numeric(14,3) CHECK (min_target > 0),
    weekly_target  numeric(14,3) CHECK (weekly_target > 0),
    change_seq     bigint        NOT NULL,
    UNIQUE (journey_id, effective_from),
    FOREIGN KEY (user_id, journey_id) REFERENCES journeys (user_id, id) ON DELETE CASCADE,
    CHECK (mode = 'none' OR (full_target IS NOT NULL AND min_target IS NOT NULL AND min_target <= full_target)),
    CHECK (mode <> 'weekdays' OR weekdays IS NOT NULL),
    CHECK (mode <> 'times_per_week' OR times_per_week IS NOT NULL)
);

-- Days a journey was paused. `to_date` is the last paused day; empty while paused.
CREATE TABLE journey_pauses (
    id         uuid   PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid   NOT NULL,
    journey_id uuid   NOT NULL,
    from_date  date   NOT NULL,
    to_date    date,
    change_seq bigint NOT NULL,
    FOREIGN KEY (user_id, journey_id) REFERENCES journeys (user_id, id) ON DELETE CASCADE
);
CREATE INDEX journey_pauses_journey ON journey_pauses (user_id, journey_id);

-- The log of progress. Rows are never rewritten: undo sets `voided_at`.
CREATE TABLE progress_events (
    id          uuid          PRIMARY KEY,
    user_id     uuid          NOT NULL,
    journey_id  uuid          NOT NULL,
    metric_id   uuid          NOT NULL,
    -- Arrival order, which settles two events at the same instant.
    sequence    bigint        NOT NULL GENERATED ALWAYS AS IDENTITY,
    kind        text          NOT NULL CHECK (kind IN ('add', 'set', 'correct')),
    amount      numeric(14,3) NOT NULL CHECK (amount >= 0),
    occurred_at timestamptz   NOT NULL,
    local_date  date          NOT NULL,
    timezone    text          NOT NULL,
    note        text          NOT NULL DEFAULT '' CHECK (char_length(note) <= 500),
    voided_at   timestamptz,
    void_reason text          CHECK (void_reason IN ('undo', 'edit')),
    replaces_id uuid,
    created_at  timestamptz   NOT NULL DEFAULT now(),
    change_seq  bigint        NOT NULL,
    UNIQUE (user_id, id),
    FOREIGN KEY (user_id, journey_id) REFERENCES journeys (user_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, metric_id) REFERENCES metrics (user_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, replaces_id) REFERENCES progress_events (user_id, id) ON DELETE CASCADE
);
CREATE INDEX progress_events_day ON progress_events (user_id, local_date);
CREATE INDEX progress_events_metric ON progress_events (metric_id, occurred_at);
CREATE INDEX progress_events_changes ON progress_events (user_id, change_seq);
