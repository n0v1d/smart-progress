-- Reminder settings, journeys' own reminders and the notification inbox.

CREATE TABLE reminder_settings (
    user_id         uuid     PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    enabled         boolean  NOT NULL,
    morning         time,
    evening         time,
    streak          time,
    inactivity_days smallint NOT NULL CHECK (inactivity_days BETWEEN 0 AND 60),
    deadlines       boolean  NOT NULL,
    encouragement   boolean  NOT NULL,
    weekly_review   boolean  NOT NULL,
    monthly_review  boolean  NOT NULL,
    quiet_from      time,
    quiet_to        time,
    daily_limit     smallint NOT NULL CHECK (daily_limit BETWEEN 1 AND 20)
);

CREATE TABLE journey_reminders (
    user_id    uuid        NOT NULL,
    journey_id uuid        NOT NULL,
    at         time        NOT NULL,
    -- One bit per day, Monday first.
    weekdays   smallint    NOT NULL CHECK (weekdays BETWEEN 1 AND 127),
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, journey_id),
    FOREIGN KEY (user_id, journey_id) REFERENCES journeys (user_id, id) ON DELETE CASCADE
);

CREATE TABLE notifications (
    id                  uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id             uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    kind                text        NOT NULL,
    title               text        NOT NULL,
    body                text        NOT NULL,
    -- The same reminder is only ever raised once.
    dedupe_key          text        NOT NULL,
    local_date          date        NOT NULL,
    created_at          timestamptz NOT NULL DEFAULT clock_timestamp(),
    -- The one device that is showing it.
    delivered_device_id uuid,
    claimed_at          timestamptz,
    shown_at            timestamptz,
    read_at             timestamptz,
    snoozed_until       timestamptz,
    UNIQUE (user_id, dedupe_key)
);
CREATE INDEX notifications_inbox ON notifications (user_id, created_at DESC);
