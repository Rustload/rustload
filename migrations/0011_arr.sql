-- Downloads sent by Sonarr, Radarr, Lidarr or Prowlarr (see src/engine/arr.rs). The row goes with
-- its package, which the application follows by info-hash until it deletes it.
CREATE TABLE arr_packages (
    package_id INTEGER PRIMARY KEY REFERENCES packages(id) ON DELETE CASCADE,
    hash       TEXT    NOT NULL UNIQUE,      -- BitTorrent v1 info-hash, lowercase hex
    category   TEXT    NOT NULL              -- as named by the application ('tv-sonarr'), '' for none
);

-- Categories the applications created.
CREATE TABLE arr_categories (
    name TEXT PRIMARY KEY
) WITHOUT ROWID;
