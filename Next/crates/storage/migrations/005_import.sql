CREATE TABLE imports (
    operation_id TEXT PRIMARY KEY CHECK(length(operation_id)>0),
    fingerprint TEXT NOT NULL CHECK(length(fingerprint)=64),
    report BLOB NOT NULL
) STRICT;
CREATE TABLE imported_sources (
    source_id TEXT PRIMARY KEY REFERENCES originals(source_id),
    operation_id TEXT NOT NULL REFERENCES imports(operation_id) DEFERRABLE INITIALLY DEFERRED,
    label TEXT NOT NULL,
    width INTEGER,
    height INTEGER,
    CHECK ((width IS NULL AND height IS NULL) OR
           (width IS NOT NULL AND width>0 AND height IS NOT NULL AND height>0))
) STRICT;
CREATE TABLE item_details (
    item_id TEXT PRIMARY KEY REFERENCES items(id),
    title TEXT NOT NULL,
    body TEXT
) STRICT;
PRAGMA user_version=5;
