-- Migration: 2026120201_user_birth_date
-- Description: Store optional user birth_date collected during multi-step registration.

ALTER TABLE users ADD COLUMN IF NOT EXISTS birth_date DATE;
