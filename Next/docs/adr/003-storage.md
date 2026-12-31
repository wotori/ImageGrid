# 003 · Project metadata and migration boundary

K05 uses rusqlite 0.44.0 (MIT) with bundled SQLite and its backup feature, approved
for the Next branch. A bundled build gives every supported OS the same SQLite feature set.
It needs a native C compiler and a lockfile update when shipping SQLite fixes. A system
library would make migration support depend on the host. The Rust model stays independent
of both SQLite and the CLI.

## What is durable

One new local directory holds `project.sqlite3`. The singleton row stores an opaque project ID,
title and revision. Creating a project requires a new directory. Opening a missing project
never creates it. Read-only access never requests an upgrade. Read-only access never rolls back a hot journal.
Open for writing once to let SQLite recover after a crash.

- [Schema 1](../../crates/storage/migrations/001_project.sql) stores sources, whole items or
  half-open intervals, and per-sequence positions. Both an item ID and an ordinal must be
  unique within a sequence. The index by source supports tracing all of its items.
- [Schema 2](../../crates/storage/migrations/002_selections.sql) adds selections, ribbons,
  placements, command receipts and history. Composite keys keep placements in their original
  sequence and ribbon. The ribbon index looks up membership. Join sequence positions for order.
  Deferred keys let the selection, its base and its focused member be inserted atomically.
  History is keyed by selection, stack and ordinal. Receipts outlive an abandoned redo branch.
  Schema 4 defines typed receipt and inverse-edit payloads.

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

## K07 · Transaction and recovery

[Schema 4](../../crates/storage/migrations/004_session.sql) adds annotations and the
active selection. A write transaction checks the project and command ID before checking
the revision. Exact retries receive their saved receipt without changes. A different
request with that ID conflicts. Even no-ops have receipts but leave history and revision
untouched. New edits clear only the edited selection's redo stack.

The storage adapter reconstructs one selection and validates the required stack head
against it. The core computes the edit and its inverse. Changes, history, focus, receipt
and revision commit together before acknowledgement. Schema migrations must preserve
the typed JSON stored in the history and receipts or explicitly convert it. A client
checks the pending project, selection, operation ID and revision before accepting an
acknowledgement. Navigation changes the saved view without advancing the edit revision.

## K08 · Ordered import

[Schema 5](../../crates/storage/migrations/005_import.sql) stores receipts, source labels,
dimensions and transcript text. Choose files explicitly or a directory containing only
input material. A folder walk is depth-first in sorted native path order. Links, repeated
paths, hidden children, project directories and common build folders are skipped.
A JSON file in a chosen directory must be a transcript. Invalid files reject the batch.
Validate the complete batch and check any prior operation ID before copying. Read and
check new content again before publication. A filesystem or transaction failure during
publication can leave copies in the unreferenced inventory.

See the [UTF-8 example](../../tests/fixtures/transcript/demo.json). A transcript needs a
source label, positive durationMs and nonempty items. Each item needs a short unique ID,
title, text and a half-open interval in integer milliseconds within the source.
Overlapping intervals are allowed. Line and column identify parse errors. Item numbers
in validation messages start at one. Store the transcript itself as the original.
The source label does not cause a referenced media file to be opened or downloaded.

A source key hashes its canonical local path bytes and its content digest. No absolute
path is written to the import tables. Reimporting unchanged material at that path skips
it even under a new operation ID. A move, a second copy, or changed bytes make a new
source. Existing item IDs, placements, focus and undo stacks survive. On ID collisions
use the returned ID. Retry an operation with the same ordered set of readable sources
to retrieve its original report. A different set conflicts. New cards are appended
in material for every selection, including those created before the first import.

Limits per batch are 100,000 directory entries, 64 levels, 100,000 cards and 32 MiB
of transcripts with at most 8 MiB each. JPEG and PNG have a strict end marker, 64 MiB
input, 16,384 pixels per side, 40 million pixels and a 256 MiB decoder allocation
budget. The shared decoder checks output size before decoding. The caller stops waiting
after ten seconds. An overdue thread keeps one of four slots until it exits. The wait limit leaves
the worker running in the same process and does not cap total memory. Filesystem reads
are synchronous. Use stable local inputs during import.

[Schema 6](../../crates/storage/migrations/006_presentation.sql) stores a per-ribbon
presentation prefix. Items imported later follow it in source order. The prefix and its
history are updated in the same transaction as placement changes. Old annotations
deserialize with an empty reference note. Read-only schema 5 projects keep source
order. A writable open creates a verified backup before migration.

## M2 · Visual project state

[Schema 7](../../crates/storage/migrations/007_briefs.sql) separates the mutable
notebook from numbered revisions of the brief. Each save checks the project
revision. Restoring a brief appends a version. The composer uses the ordered
brief and draft keys, skips excluded or empty blocks and normalizes CRLF and
CR to LF. Personal decisions are separate from prompt blocks.

[Schema 8](../../crates/storage/migrations/008_runs.sql) stores the frozen input,
ordered parents, slot reservations and events. A reference must predate the first
reserved result position. A completed slot must occupy its reserved position.
The next ordinary import skips reserved ordinals, including failed slots.
The UI reads up to 24 nodes at a time. Reference roles, original digests and
metadata-free attachment hashes are recorded separately.

Only the zero-cost simulator may claim a slot. The transaction records the claim
before calling the adapter. A missing acknowledgement leaves the result unresolved.
Downloads can resume independently of submission. On successful validation the
card and ready transition commit together. Published bytes awaiting a transaction
may leave an orphan after a crash. Verification reports these for inspection.

A private copy rebinds editable references, preserves frozen snapshots and marks
prior jobs historical. Sealed archives have a separate catalog filename. Restoration
isolates the catalog from SQLite sidecars, checks the reports against the data
and copies domain rows through the current schema under a fresh project identity.
See [export formats](../export.md) and [acceptance evidence](../qa/M2.md).

## M4 · Simulated charges

[Schema 10](../../crates/storage/migrations/010_approvals.sql) follows the
[Classic and external provenance tables](../../crates/storage/migrations/009_provenance.sql).
The zero-cost demo and guarded simulation have separate snapshot versions
and provider scopes. Only native code can select the simulator.

A writer verifies the snapshot, project revision, recipient, bounded integer
price and available budget, then inserts the series, immutable approval and
per-slot ceilings together. A null spend holds the ceiling. An explicit zero
records a release. Settled charges cannot be revised. Recording intent precedes
each call. No database lock is held during the provider operation. A scoped job
ID is required to poll. A slot can already have a confirmed charge while its
file is still downloading. Download retries reuse the same result identity.

Unresolved attempts block duplicate requests, including changes to private
notes or batch size alone. Read deadlines survive restart. The application does
not infer a refund from an error, a missing response or a cancellation request.
Historical rows do not consume the destination's budget. Use the supported
portable copy or archive restore for a new instance. A raw filesystem clone
also copies instance identity and is unsuitable for independent job processing.

## Selection canvases

[Schema 11](../../crates/storage/migrations/011_canvases.sql) adds an optional
ordered layout to each selection. Existing selections start with an empty
canvas. An image placement points to one existing item in the selection.
Notes have independent IDs. Geometry and stacking order belong to the layout.
Grouping requires at least two members. Changing a layout never reorders the
sequence, updates a ribbon or writes an original.

The desktop keeps the camera, gesture preview and undo stack local. On a
completed edit it submits a snapshot with the last acknowledged project
revision. The writer validates the references, layout size, groups and
geometry in one transaction. A changed snapshot increments the revision once.
The client serializes writes and coalesces pending edits. After a lost reply,
it accepts a fresh read only if every node, including its order, matches
the attempted write. Copies validate layouts against the destination project.
