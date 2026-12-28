-- Completed by reaching the target, so it reopens if that stops being true.
ALTER TABLE journeys ADD COLUMN auto_completed boolean NOT NULL DEFAULT false;

-- What XP was spent on. Append only.
CREATE TABLE purchases (
    id         uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    item       text        NOT NULL CHECK (item IN
        ('streak_freeze', 'day_freeze', 'longer_break', 'extra_break')),
    cost       integer     NOT NULL CHECK (cost > 0),
    -- A freeze works from this day, never for an earlier one.
    local_date date        NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    change_seq bigint      NOT NULL
);
CREATE INDEX purchases_user ON purchases (user_id, created_at);

-- One booking of days off, and the bought items it used.
CREATE TABLE breaks (
    id          uuid     PRIMARY KEY DEFAULT uuidv7(),
    user_id     uuid     NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    from_date   date     NOT NULL,
    longer_used smallint NOT NULL DEFAULT 0 CHECK (longer_used >= 0),
    extra_used  boolean  NOT NULL DEFAULT false,
    change_seq  bigint   NOT NULL
);
CREATE INDEX breaks_user ON breaks (user_id, from_date);

-- Days off from before breaks existed belong to none.
ALTER TABLE day_exceptions ADD COLUMN break_id uuid REFERENCES breaks (id) ON DELETE SET NULL;
