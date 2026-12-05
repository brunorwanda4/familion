-- Migration: 2026120503_projects_board
-- Description: Unified Projects, Upcoming Events & Birthdays, and Zero-Cost Tasks board
-- supporting dual scopes (Personal & Family), wallet links, assignees, and completion toggles.

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'project_item_kind') THEN
        CREATE TYPE project_item_kind AS ENUM ('savings', 'event', 'task');
    END IF;
END$$;

ALTER TABLE projects
    ADD COLUMN IF NOT EXISTS scope financial_scope NOT NULL DEFAULT 'family',
    ADD COLUMN IF NOT EXISTS user_id UUID REFERENCES users(id) ON DELETE RESTRICT,
    ADD COLUMN IF NOT EXISTS item_kind project_item_kind NOT NULL DEFAULT 'savings',
    ADD COLUMN IF NOT EXISTS connect_to_savings BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS linked_wallet_id UUID REFERENCES wallets(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS assigned_to UUID REFERENCES users(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS is_completed BOOLEAN NOT NULL DEFAULT FALSE;

UPDATE projects SET user_id = created_by WHERE user_id IS NULL;

ALTER TABLE projects
    ALTER COLUMN user_id SET NOT NULL,
    ALTER COLUMN family_id DROP NOT NULL;

CREATE INDEX IF NOT EXISTS idx_projects_scope ON projects(scope, family_id, user_id);
CREATE INDEX IF NOT EXISTS idx_projects_kind ON projects(item_kind, is_completed, target_end_date);

DROP POLICY IF EXISTS projects_access_policy ON projects;
CREATE POLICY projects_access_policy ON projects
    FOR ALL
    USING (
        (scope = 'personal' AND user_id = NULLIF(current_setting('app.current_user_id', true), '')::UUID)
        OR (scope = 'family' AND is_member_of_family(family_id))
    );
