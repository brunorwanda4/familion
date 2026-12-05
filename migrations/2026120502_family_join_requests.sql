CREATE TABLE IF NOT EXISTS family_join_requests (
    id UUID PRIMARY KEY,
    family_id UUID NOT NULL REFERENCES families(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    relationship_role VARCHAR(32),
    status VARCHAR(16) NOT NULL DEFAULT 'PENDING',
    reviewed_by_user_id UUID REFERENCES users(id),
    reviewed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_family_join_request UNIQUE (family_id, user_id)
);

CREATE INDEX IF NOT EXISTS idx_family_join_requests_family_status
    ON family_join_requests (family_id, status, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_family_join_requests_user_status
    ON family_join_requests (user_id, status, created_at DESC);

CREATE TABLE IF NOT EXISTS user_notifications (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    event_json JSONB NOT NULL,
    is_read BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_user_notifications_user_created
    ON user_notifications (user_id, created_at DESC);
