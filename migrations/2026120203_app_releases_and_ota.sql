-- Migration: 2026120203_app_releases_and_ota
-- Description: Align app_releases and ota_bundles with build-number-based binary releases,
--              SHA-256 verification, in-place Android/Windows artifacts, and live OTA bundles.

CREATE TABLE IF NOT EXISTS app_releases (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    platform VARCHAR(16) NOT NULL,
    version_name VARCHAR(32) NOT NULL DEFAULT '0.1.0',
    build_number INTEGER NOT NULL DEFAULT 1,
    sha256 CHAR(64) NOT NULL DEFAULT '',
    download_url TEXT NOT NULL,
    is_mandatory BOOLEAN NOT NULL DEFAULT FALSE,
    release_notes_en TEXT NOT NULL DEFAULT '',
    release_notes_rw TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE app_releases
    ADD COLUMN IF NOT EXISTS version_name VARCHAR(32) NOT NULL DEFAULT '0.1.0',
    ADD COLUMN IF NOT EXISTS build_number INTEGER NOT NULL DEFAULT 1,
    ADD COLUMN IF NOT EXISTS sha256 CHAR(64) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS created_at TIMESTAMPTZ NOT NULL DEFAULT NOW();

DO $$
BEGIN
    IF EXISTS (
        SELECT 1 FROM information_schema.columns
        WHERE table_name = 'app_releases' AND column_name = 'version'
    ) THEN
        ALTER TABLE app_releases ALTER COLUMN version DROP NOT NULL;
        UPDATE app_releases
        SET version_name = COALESCE(NULLIF(TRIM(version), ''), version_name)
        WHERE version_name = '0.1.0' AND version IS NOT NULL;
    END IF;

    IF EXISTS (
        SELECT 1 FROM information_schema.columns
        WHERE table_name = 'app_releases' AND column_name = 'sha256_checksum'
    ) THEN
        ALTER TABLE app_releases ALTER COLUMN sha256_checksum DROP NOT NULL;
        UPDATE app_releases
        SET sha256 = RPAD(LEFT(COALESCE(TRIM(sha256_checksum), ''), 64), 64, '0')
        WHERE TRIM(sha256) = '' AND sha256_checksum IS NOT NULL AND TRIM(sha256_checksum) <> '';
    END IF;

    IF EXISTS (
        SELECT 1 FROM information_schema.columns
        WHERE table_name = 'app_releases' AND column_name = 'published_at'
    ) THEN
        ALTER TABLE app_releases ALTER COLUMN published_at SET DEFAULT NOW();
        UPDATE app_releases SET created_at = published_at WHERE published_at IS NOT NULL;
    END IF;

    UPDATE app_releases SET release_notes_en = '' WHERE release_notes_en IS NULL;
    UPDATE app_releases SET release_notes_rw = '' WHERE release_notes_rw IS NULL;
    ALTER TABLE app_releases ALTER COLUMN release_notes_en SET NOT NULL;
    ALTER TABLE app_releases ALTER COLUMN release_notes_en SET DEFAULT '';
    ALTER TABLE app_releases ALTER COLUMN release_notes_rw SET NOT NULL;
    ALTER TABLE app_releases ALTER COLUMN release_notes_rw SET DEFAULT '';
END $$;

CREATE INDEX IF NOT EXISTS idx_app_releases_platform_build
    ON app_releases(LOWER(platform), build_number DESC, created_at DESC);

ALTER TABLE ota_bundles
    ADD COLUMN IF NOT EXISTS bundle_hash VARCHAR(64) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS validation_rules_json JSONB NOT NULL DEFAULT '{}'::jsonb;
