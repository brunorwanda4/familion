CREATE TABLE IF NOT EXISTS device_push_tokens (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    platform VARCHAR(16) NOT NULL,
    token TEXT NOT NULL UNIQUE,
    locale VARCHAR(8) NOT NULL DEFAULT 'en',
    hide_balances_on_lock_screen BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_device_push_tokens_user
    ON device_push_tokens(user_id);
