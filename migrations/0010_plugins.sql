-- What the user decided about a plugin (see src/plugins): the plugins themselves are files.
CREATE TABLE plugins (
    id TEXT PRIMARY KEY,
    enabled INTEGER NOT NULL DEFAULT 0,
    -- JSON object: setting key -> value, secrets included.
    settings TEXT NOT NULL DEFAULT '{}'
);
