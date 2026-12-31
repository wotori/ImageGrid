-- Defer circular references so a selection and its base can be created in one edit.
CREATE TABLE selections (
    id TEXT PRIMARY KEY CHECK (length(id) > 0),
    sequence_id TEXT NOT NULL REFERENCES sequences(id),
    name TEXT NOT NULL,
    base_id TEXT NOT NULL,
    focus_id TEXT,
    UNIQUE (id, sequence_id),
    FOREIGN KEY (id, base_id) REFERENCES ribbons(selection_id, id) DEFERRABLE INITIALLY DEFERRED,
    FOREIGN KEY (id, focus_id) REFERENCES placements(selection_id, item_id) DEFERRABLE INITIALLY DEFERRED
) STRICT;
CREATE TABLE ribbons (
    selection_id TEXT NOT NULL REFERENCES selections(id),
    id TEXT NOT NULL CHECK (length(id) > 0),
    name TEXT NOT NULL,
    ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
    PRIMARY KEY (selection_id, id),
    UNIQUE (selection_id, ordinal)
) STRICT, WITHOUT ROWID;
CREATE TABLE placements (
    selection_id TEXT NOT NULL,
    sequence_id TEXT NOT NULL,
    item_id TEXT NOT NULL,
    ribbon_id TEXT NOT NULL,
    PRIMARY KEY (selection_id, item_id),
    FOREIGN KEY (selection_id, sequence_id) REFERENCES selections(id, sequence_id),
    FOREIGN KEY (sequence_id, item_id) REFERENCES sequence_items(sequence_id, item_id),
    FOREIGN KEY (selection_id, ribbon_id) REFERENCES ribbons(selection_id, id)
) STRICT, WITHOUT ROWID;
CREATE INDEX by_ribbon ON placements(selection_id, ribbon_id);

-- Project-wide receipts survive even when a selection's redo branch is abandoned.
CREATE TABLE command_receipts (
    command_id TEXT PRIMARY KEY CHECK (length(command_id) > 0),
    selection_id TEXT NOT NULL REFERENCES selections(id),
    revision INTEGER NOT NULL CHECK (revision BETWEEN 0 AND 9007199254740991),
    request BLOB NOT NULL,
    response BLOB NOT NULL,
    UNIQUE (selection_id, command_id)
) STRICT;
CREATE TABLE selection_history (
    selection_id TEXT NOT NULL,
    stack TEXT NOT NULL CHECK (stack IN ('undo', 'redo')),
    ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
    command_id TEXT NOT NULL,
    delta BLOB NOT NULL,
    PRIMARY KEY (selection_id, stack, ordinal),
    FOREIGN KEY (selection_id, command_id) REFERENCES command_receipts(selection_id, command_id)
) STRICT, WITHOUT ROWID;
PRAGMA user_version = 2;
