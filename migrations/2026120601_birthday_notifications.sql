-- Tracks dispatched staged birthday reminders (1 month, 2 weeks, 5 days, 1 day, day of)
-- so all family members receive each milestone exactly once per member per year.

CREATE TABLE IF NOT EXISTS birthday_notification_dispatches (
    id UUID PRIMARY KEY,
    family_id UUID NOT NULL REFERENCES families(id) ON DELETE CASCADE,
    celebrant_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    target_year INT NOT NULL,
    stage VARCHAR(24) NOT NULL,
    dispatched_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_birthday_notification_dispatch
        UNIQUE (family_id, celebrant_user_id, target_year, stage)
);

CREATE INDEX IF NOT EXISTS idx_birthday_dispatches_family_year
    ON birthday_notification_dispatches (family_id, target_year);
