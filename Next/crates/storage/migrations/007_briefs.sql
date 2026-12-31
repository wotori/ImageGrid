CREATE TABLE briefs (
    id INTEGER PRIMARY KEY,
    parent INTEGER REFERENCES briefs(id),
    restored_from INTEGER REFERENCES briefs(id),
    value BLOB NOT NULL
) STRICT;
CREATE TABLE notebook (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    value BLOB NOT NULL
) STRICT;
PRAGMA user_version=7;
