CREATE TABLE blobs (
    digest TEXT PRIMARY KEY CHECK (length(digest) = 64 AND digest NOT GLOB '*[^0-9a-f]*'),
    bytes INTEGER NOT NULL CHECK (bytes >= 0)
) STRICT;

-- Names are display metadata. No incoming path ever becomes an object filename.
CREATE TABLE originals (
    source_id TEXT PRIMARY KEY REFERENCES sources(id),
    digest TEXT NOT NULL REFERENCES blobs(digest),
    name TEXT NOT NULL
) STRICT;
CREATE INDEX originals_by_digest ON originals(digest);
PRAGMA user_version = 3;
