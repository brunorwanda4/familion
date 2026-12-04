-- Migration: 2026120401_family_relationship_role
-- Description: Store each member's real family relationship role (e.g. father, mother, uncle, aunt, son, daughter, grandfather, grandmother).

ALTER TABLE family_members
    ADD COLUMN IF NOT EXISTS relationship_role VARCHAR(32);
