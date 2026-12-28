-- Points, achievements and personal rewards.

ALTER TABLE users
    ADD COLUMN gamification  boolean     NOT NULL DEFAULT true,
    -- What was earned after this has not been celebrated on screen yet.
    ADD COLUMN celebrated_at timestamptz NOT NULL DEFAULT '-infinity';

-- How big a journey is, which decides what finishing it is worth.
ALTER TABLE journeys ADD COLUMN size text NOT NULL DEFAULT 'book'
    CHECK (size IN ('book', 'course', 'project'));

-- Append only: a correction is a new row with a negative amount.
CREATE TABLE xp_transactions (
    id         uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    source_key text        NOT NULL,
    amount     integer     NOT NULL CHECK (amount <> 0),
    title      text        NOT NULL,
    local_date date        NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX xp_source ON xp_transactions (user_id, source_key);
CREATE INDEX xp_history ON xp_transactions (user_id, local_date DESC, created_at DESC);

CREATE TABLE user_achievements (
    user_id     uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    code        text        NOT NULL,
    unlocked_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    revoked_at  timestamptz,
    PRIMARY KEY (user_id, code)
);

CREATE TABLE rewards (
    id         uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    title      text        NOT NULL CHECK (char_length(title) BETWEEN 1 AND 120),
    cost       integer     NOT NULL CHECK (cost BETWEEN 1 AND 1000000),
    claimed_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    revision   bigint      NOT NULL DEFAULT 1,
    change_seq bigint      NOT NULL,
    deleted_at timestamptz
);
CREATE INDEX rewards_user ON rewards (user_id, created_at);
