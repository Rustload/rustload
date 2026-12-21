-- A category can receive series or movies, recognised by their release name (src/engine/release.rs),
-- and sort them into sub-folders following a layout such as `{title}/Season {season}`.
ALTER TABLE categories ADD COLUMN kind TEXT NOT NULL DEFAULT '';
ALTER TABLE categories ADD COLUMN layout TEXT NOT NULL DEFAULT '';
