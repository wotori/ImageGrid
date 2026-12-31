-- Frozen source facts are separate from editable placements and annotations.
CREATE TABLE classic_import (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    snapshot BLOB NOT NULL
) STRICT;
CREATE TABLE classic_images (
    item TEXT PRIMARY KEY REFERENCES items(id),
    gid TEXT NOT NULL UNIQUE,
    rotation INTEGER CHECK(rotation IN (0,90,180,270))
) STRICT;
CREATE TABLE external_works (
    provider TEXT NOT NULL, workspace TEXT NOT NULL, result TEXT NOT NULL,
    item TEXT NOT NULL UNIQUE REFERENCES items(id), details BLOB NOT NULL,
    PRIMARY KEY(provider,workspace,result)
) STRICT;
CREATE TABLE external_placements (
    provider TEXT NOT NULL, workspace TEXT NOT NULL, placement TEXT NOT NULL,
    result TEXT NOT NULL, project TEXT NOT NULL, folder TEXT NOT NULL,
    PRIMARY KEY(provider,workspace,placement),
    FOREIGN KEY(provider,workspace,result) REFERENCES external_works(provider,workspace,result)
) STRICT;
PRAGMA user_version=9;
