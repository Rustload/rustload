-- Links received from a web page (Click'n'Load) in a paused package: nothing is requested from
-- them, not even their name and size, until the user resumes the package.
ALTER TABLE packages ADD COLUMN hold_checks INTEGER NOT NULL DEFAULT 0;
