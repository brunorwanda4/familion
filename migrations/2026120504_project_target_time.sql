-- Migration: 2026120504_project_target_time
-- Description: Store optional HH:MM scheduled time-of-day for To-Do tasks on projects.

ALTER TABLE projects
    ADD COLUMN IF NOT EXISTS target_time VARCHAR(5);
