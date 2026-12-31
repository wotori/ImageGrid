CREATE TABLE annotations (
    selection_id TEXT NOT NULL,
    item_id TEXT NOT NULL,
    value BLOB NOT NULL,
    PRIMARY KEY (selection_id,item_id),
    FOREIGN KEY (selection_id,item_id) REFERENCES placements(selection_id,item_id)
) STRICT, WITHOUT ROWID;
CREATE TABLE active_view (
    singleton INTEGER PRIMARY KEY CHECK (singleton=1),
    selection_id TEXT NOT NULL REFERENCES selections(id)
) STRICT;
INSERT INTO sequences(id) VALUES('main') ON CONFLICT(id) DO NOTHING;
PRAGMA user_version=4;
