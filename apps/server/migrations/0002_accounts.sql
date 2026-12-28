CREATE TABLE users (
    id            uuid        PRIMARY KEY DEFAULT uuidv7(),
    email         text        NOT NULL CHECK (char_length(email) BETWEEN 3 AND 254),
    password_hash text        NOT NULL,
    display_name  text        NOT NULL CHECK (char_length(display_name) BETWEEN 1 AND 80),
    role          text        NOT NULL CHECK (role IN ('admin', 'member')),
    timezone      text        NOT NULL DEFAULT 'Asia/Kolkata',
    -- ISO day numbers: 1 is Monday, 7 is Sunday.
    week_start    smallint    NOT NULL DEFAULT 1 CHECK (week_start BETWEEN 1 AND 7),
    -- One bit per day, Monday first. 127 is every day.
    working_days  smallint    NOT NULL DEFAULT 127 CHECK (working_days BETWEEN 1 AND 127),
    active_limit  smallint    NOT NULL DEFAULT 5 CHECK (active_limit BETWEEN 1 AND 50),
    theme         text        NOT NULL DEFAULT 'system' CHECK (theme IN ('system', 'light', 'dark')),
    onboarded_at  timestamptz,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX users_email ON users (lower(email));

CREATE TABLE devices (
    id           uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id      uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name         text        NOT NULL CHECK (char_length(name) BETWEEN 1 AND 80),
    platform     text        NOT NULL CHECK (platform IN ('macos', 'windows', 'linux', 'ios', 'android', 'other')),
    app_version  text        NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    last_seen_at timestamptz NOT NULL DEFAULT now(),
    -- Lets sessions point at (user, device), so they cannot cross users.
    UNIQUE (user_id, id)
);

-- One signed-in device. Only hashes of tokens are stored.
CREATE TABLE sessions (
    id                uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id           uuid        NOT NULL,
    device_id         uuid        NOT NULL,
    access_token_hash bytea       NOT NULL UNIQUE,
    access_expires_at timestamptz NOT NULL,
    -- Moves forward on every refresh. After this the user signs in again.
    expires_at        timestamptz NOT NULL,
    created_at        timestamptz NOT NULL DEFAULT now(),
    revoked_at        timestamptz,
    FOREIGN KEY (user_id, device_id) REFERENCES devices (user_id, id) ON DELETE CASCADE
);
CREATE INDEX sessions_user_device ON sessions (user_id, device_id);

CREATE TABLE refresh_tokens (
    id         uuid        PRIMARY KEY DEFAULT uuidv7(),
    session_id uuid        NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
    token_hash bytea       NOT NULL UNIQUE,
    issued_at  timestamptz NOT NULL DEFAULT now(),
    used_at    timestamptz,
    expires_at timestamptz NOT NULL
);
CREATE INDEX refresh_tokens_session ON refresh_tokens (session_id);
