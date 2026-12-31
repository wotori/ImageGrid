-- One spatial view per selection. Images stay in the managed object store.
CREATE TABLE canvases (
    selection_id TEXT PRIMARY KEY REFERENCES selections(id),
    layout BLOB NOT NULL CHECK(length(layout) BETWEEN 2 AND 2097152)
) STRICT, WITHOUT ROWID;
PRAGMA user_version=11;
