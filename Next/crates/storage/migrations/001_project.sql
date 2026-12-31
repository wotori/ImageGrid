PRAGMA application_id = 0x49474E58;
CREATE TABLE project (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    id TEXT NOT NULL CHECK (length(id) > 0),
    title TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision BETWEEN 0 AND 9007199254740991)
) STRICT;

CREATE TABLE sources (
    id TEXT PRIMARY KEY CHECK (length(id) > 0),
    duration_ms INTEGER CHECK (duration_ms BETWEEN 0 AND 9007199254740991)
) STRICT;
CREATE TABLE items (
    id TEXT PRIMARY KEY CHECK (length(id) > 0),
    source_id TEXT NOT NULL REFERENCES sources(id),
    start_ms INTEGER,
    end_ms INTEGER,
    CHECK ((start_ms IS NULL AND end_ms IS NULL) OR
           (start_ms IS NOT NULL AND end_ms IS NOT NULL AND
            start_ms >= 0 AND end_ms > start_ms AND end_ms <= 9007199254740991))
) STRICT;
CREATE INDEX items_by_source ON items(source_id);

CREATE TABLE sequences (id TEXT PRIMARY KEY CHECK (length(id) > 0)) STRICT;
CREATE TABLE sequence_items (
    sequence_id TEXT NOT NULL REFERENCES sequences(id),
    item_id TEXT NOT NULL REFERENCES items(id),
    ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
    PRIMARY KEY (sequence_id, item_id),
    UNIQUE (sequence_id, ordinal)
) STRICT, WITHOUT ROWID;
PRAGMA user_version = 1;
