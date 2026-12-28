-- Two more ways to measure a journey: its tasks, or its weighted milestones.
ALTER TABLE metrics DROP CONSTRAINT metrics_method_check;
ALTER TABLE metrics ADD CONSTRAINT metrics_method_check CHECK (method IN
    ('count', 'pages', 'time', 'habit', 'percentage', 'custom', 'tasks', 'milestones'));

CREATE TABLE tasks (
    id           uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id      uuid        NOT NULL,
    journey_id   uuid        NOT NULL,
    -- Set on a subtask. The server allows one level only.
    parent_id    uuid,
    title        text        NOT NULL CHECK (char_length(title) BETWEEN 1 AND 200),
    priority     text        NOT NULL DEFAULT 'normal' CHECK (priority IN ('low', 'normal', 'high')),
    weight       smallint    NOT NULL DEFAULT 1 CHECK (weight BETWEEN 1 AND 100),
    due_date     date,
    added_on     date        NOT NULL,
    completed_at timestamptz,
    -- The day the tick counts as work. Empty when it was done before being tracked.
    completed_on date,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now(),
    revision     bigint      NOT NULL DEFAULT 1,
    change_seq   bigint      NOT NULL,
    deleted_at   timestamptz,
    UNIQUE (user_id, journey_id, id),
    UNIQUE (user_id, id),
    FOREIGN KEY (user_id, journey_id) REFERENCES journeys (user_id, id) ON DELETE CASCADE,
    -- A subtask and its parent belong to the same journey.
    FOREIGN KEY (user_id, journey_id, parent_id)
        REFERENCES tasks (user_id, journey_id, id) ON DELETE CASCADE,
    CHECK (completed_on IS NULL OR completed_at IS NOT NULL)
);
CREATE INDEX tasks_journey ON tasks (user_id, journey_id);

CREATE TABLE task_dependencies (
    user_id    uuid NOT NULL,
    journey_id uuid NOT NULL,
    task_id    uuid NOT NULL,
    needs_id   uuid NOT NULL,
    PRIMARY KEY (task_id, needs_id),
    CHECK (task_id <> needs_id),
    FOREIGN KEY (user_id, journey_id, task_id)
        REFERENCES tasks (user_id, journey_id, id) ON DELETE CASCADE,
    FOREIGN KEY (user_id, journey_id, needs_id)
        REFERENCES tasks (user_id, journey_id, id) ON DELETE CASCADE
);
CREATE INDEX task_dependencies_journey ON task_dependencies (user_id, journey_id);

CREATE TABLE milestones (
    id           uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id      uuid        NOT NULL,
    journey_id   uuid        NOT NULL,
    title        text        NOT NULL CHECK (char_length(title) BETWEEN 1 AND 200),
    weight       smallint    NOT NULL CHECK (weight BETWEEN 1 AND 1000),
    percent      smallint    NOT NULL DEFAULT 0 CHECK (percent BETWEEN 0 AND 100),
    due_date     date,
    completed_at timestamptz,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now(),
    revision     bigint      NOT NULL DEFAULT 1,
    change_seq   bigint      NOT NULL,
    deleted_at   timestamptz,
    UNIQUE (user_id, id),
    FOREIGN KEY (user_id, journey_id) REFERENCES journeys (user_id, id) ON DELETE CASCADE
);
CREATE INDEX milestones_journey ON milestones (user_id, journey_id);

-- What an idea has besides being a journey.
CREATE TABLE idea_details (
    journey_id     uuid          PRIMARY KEY,
    user_id        uuid          NOT NULL,
    difficulty     text          CHECK (difficulty IN ('easy', 'medium', 'hard')),
    estimated_cost numeric(12,2) CHECK (estimated_cost >= 0),
    currency       text          CHECK (currency ~ '^[A-Z]{3}$'),
    skills         text[]        NOT NULL DEFAULT '{}',
    notes          text          NOT NULL DEFAULT '' CHECK (char_length(notes) <= 4000),
    change_seq     bigint        NOT NULL,
    FOREIGN KEY (user_id, journey_id) REFERENCES journeys (user_id, id) ON DELETE CASCADE
);
