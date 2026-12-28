-- Whether a whole day in this span starts the journey's streak again.
-- False for spans made before that rule, which keep the old behaviour.
ALTER TABLE journey_pauses ADD COLUMN restarts boolean NOT NULL DEFAULT false;
