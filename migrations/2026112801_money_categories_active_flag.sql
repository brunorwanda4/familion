-- Add active/disabled toggle flag for custom money categories
ALTER TABLE money_categories
    ADD COLUMN IF NOT EXISTS is_active BOOLEAN NOT NULL DEFAULT TRUE;
