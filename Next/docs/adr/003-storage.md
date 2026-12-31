# 003 · Project metadata and migration boundary

K05 uses rusqlite 0.44.0 (MIT) with bundled SQLite and its backup feature, approved
for the Next branch. A bundled build gives every supported OS the same SQLite feature set.
It needs a native C compiler and a lockfile update when shipping SQLite fixes. A system
library would make migration support depend on the host. The Rust model stays independent
of both SQLite and the CLI.

## What is durable

One new local directory holds `project.sqlite3`. The singleton row stores an opaque project ID,
title and revision. Creating a project requires a new directory. Opening a missing project
never creates it. Read-only access never requests an upgrade. Only project metadata can be
written through the current public API. The rest of the schema prepares for K06 and K07.
Interactive selections, focus, history and command receipts are still in memory.

- [Schema 1](../../crates/storage/migrations/001_project.sql) stores sources, whole items or
  half-open intervals, and per-sequence positions. Both an item ID and an ordinal must be
  unique within a sequence. The index by source supports tracing all of its items.
- [Schema 2](../../crates/storage/migrations/002_selections.sql) adds selections, ribbons,
  placements, command receipts and history. Composite keys keep placements in their original
  sequence and ribbon. The ribbon index looks up membership. Join sequence positions for order.
  Deferred keys let the selection, its base and its focused member be inserted atomically.
  History is keyed by selection, stack and ordinal. Receipts outlive an abandoned redo branch.
  Encoding and replay of the payloads are reserved for K07.

## Opening, upgrades and recovery

The application ID is 0x49474E58. A read-only probe checks identity, schema version and
required tables. Opening a future version fails. Writes use an immediate transaction,
foreign keys and a bounded busy timeout. A stale title update reports the observed revision.
Renaming to the same value preserves the revision. The intended target is a local filesystem.

Opening schema 1 for writing reserves the writer lock and creates an exclusive
`before-v1-r<revision>.sqlite3` recovery copy. A second connection reads the committed
snapshot with the SQLite backup API. The copy must reopen, pass integrity and foreign-key
checks and match the original metadata before migration starts. The schema and its version
advance in the same transaction. On failure, retain the previous schema and the recovery
file. A collision stops the upgrade. Preserve and inspect any existing recovery file in a
separate directory before retrying. Never overwrite the original with an unverified copy.
A failed initial creation can leave a new, incomplete directory. It is never reused implicitly.

## K06 · Original files

[Schema 3](../../crates/storage/migrations/003_originals.sql) separates logical sources
from SHA-256 objects. The local filesystem must support hard links. Each copy is streamed
into an exclusive file, flushed, read back and linked to its final digest name without
replacement. Existing content is rechecked before reuse. An original is opened by
source ID and verified on read. Display names never become object paths.

Only a verified file can be registered in a transaction. The database and filesystem
have separate durability boundaries. A failure can leave an incoming file or an
unregistered digest. The read-only inventory reports these without deleting them.
A concurrent import can still be using a reported file. Never delete on this signal.
Directory entries are synced on Unix. This protocol does not protect against a
malicious process with write access to the project, physical media loss or faulty disks.
