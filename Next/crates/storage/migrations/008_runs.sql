CREATE TABLE runs(
    seq INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    owner TEXT NOT NULL,
    first_ordinal INTEGER NOT NULL UNIQUE CHECK(first_ordinal>=0),
    fingerprint TEXT NOT NULL CHECK(length(fingerprint)=64),
    snapshot BLOB NOT NULL,
    historical INTEGER NOT NULL CHECK(historical IN (0,1))
) STRICT;
CREATE TABLE run_refs(
    run TEXT NOT NULL REFERENCES runs(id),
    position INTEGER NOT NULL CHECK(position BETWEEN 0 AND 1),
    item TEXT NOT NULL REFERENCES items(id),
    role TEXT NOT NULL,
    version TEXT NOT NULL REFERENCES blobs(digest),
    PRIMARY KEY(run,position)
) STRICT, WITHOUT ROWID;
CREATE INDEX children_by_item ON run_refs(item,run);
-- A parent must already exist before the first reserved result position.
-- This also applies to rows copied when an archive is restored.
CREATE TRIGGER validate_parent BEFORE INSERT ON run_refs BEGIN
 SELECT CASE WHEN NOT EXISTS(
  SELECT 1 FROM runs r JOIN sequence_items q ON q.sequence_id='main' AND q.item_id=NEW.item
  JOIN items i ON i.id=q.item_id JOIN originals o ON o.source_id=i.source_id
  WHERE r.id=NEW.run AND q.ordinal<r.first_ordinal AND o.digest=NEW.version)
 THEN RAISE(ABORT,'invalid reference') END;
END;
CREATE TABLE slots(
    run TEXT NOT NULL REFERENCES runs(id),
    number INTEGER NOT NULL CHECK(number BETWEEN 1 AND 4),
    ordinal INTEGER NOT NULL UNIQUE,
    state TEXT NOT NULL,
    attempt INTEGER NOT NULL DEFAULT 0,
    job TEXT UNIQUE,
    result TEXT UNIQUE,
    item TEXT UNIQUE REFERENCES items(id),
    actual BLOB,
    PRIMARY KEY(run,number)
) STRICT, WITHOUT ROWID;
CREATE TABLE run_events(
    seq INTEGER PRIMARY KEY,
    run TEXT NOT NULL,
    number INTEGER NOT NULL,
    state TEXT NOT NULL,
    FOREIGN KEY(run,number) REFERENCES slots(run,number)
) STRICT;
PRAGMA user_version=8;
CREATE TRIGGER validate_slot BEFORE INSERT ON slots BEGIN
 SELECT CASE WHEN NOT EXISTS(
  SELECT 1 FROM runs r WHERE r.id=NEW.run AND NEW.ordinal=r.first_ordinal+NEW.number-1)
 OR (NEW.item IS NOT NULL AND NOT EXISTS(
  SELECT 1 FROM sequence_items q WHERE q.sequence_id='main' AND q.item_id=NEW.item AND q.ordinal=NEW.ordinal))
 THEN RAISE(ABORT,'invalid slot') END;
END;
CREATE TRIGGER finalize_slot BEFORE UPDATE OF item ON slots BEGIN
 SELECT CASE WHEN OLD.item IS NOT NULL OR NOT EXISTS(
  SELECT 1 FROM sequence_items q WHERE q.sequence_id='main' AND q.item_id=NEW.item AND q.ordinal=NEW.ordinal)
 THEN RAISE(ABORT,'invalid result') END;
END;
CREATE TRIGGER frozen_references BEFORE UPDATE ON run_refs BEGIN
 SELECT RAISE(ABORT,'frozen reference');
END;
