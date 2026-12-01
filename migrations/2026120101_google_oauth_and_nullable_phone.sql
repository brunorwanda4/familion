-- Migration: 2026120101_google_oauth_and_nullable_phone
-- Description: Support Google OAuth accounts where phone/password may be added later.

ALTER TABLE users ADD COLUMN IF NOT EXISTS google_id VARCHAR(255);

CREATE UNIQUE INDEX IF NOT EXISTS uq_users_google_id
    ON users(google_id)
    WHERE google_id IS NOT NULL;

ALTER TABLE users ALTER COLUMN phone DROP NOT NULL;
ALTER TABLE users ALTER COLUMN password_hash DROP NOT NULL;
