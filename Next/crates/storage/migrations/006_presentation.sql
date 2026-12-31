CREATE TABLE presentation (
    selection_id TEXT NOT NULL,
    ribbon_id TEXT NOT NULL,
    items BLOB NOT NULL,
    PRIMARY KEY (selection_id, ribbon_id),
    FOREIGN KEY (selection_id, ribbon_id) REFERENCES ribbons(selection_id, id)
) STRICT, WITHOUT ROWID;
PRAGMA user_version=6;
