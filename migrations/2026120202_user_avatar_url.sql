-- Migration: 2026120202_user_avatar_url
-- Description: Store optional user profile avatar URL (e.g. from Google OAuth).

ALTER TABLE users ADD COLUMN IF NOT EXISTS avatar_url TEXT;
