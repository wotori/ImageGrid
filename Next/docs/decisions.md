# Implementation decisions

## D01 · Location and scope

The fork owner requested an experimental branch based on
[feature/new-year-revision at fork time](https://github.com/wotori/ImageGrid/tree/f2aa367d5fbce4a45a2d6989321c1dfbbbc81004).
Keep the work in this repository under `Next/` on `feature/imagegrid-next`.
The [boundary record](adr/001-boundaries.md) captures the resulting layout and baseline.

## D02 · Dependency budget

Rust 1.97.1 is the pinned development toolchain. Python is only needed for test tooling.
The standalone model has no default dependencies. Storage enables serialization.
The fork owner authorized dependencies for this branch. Record the version, license,
purpose, alternatives and maintenance cost when introducing a runtime dependency.

| Decision point | Candidate | Reason to consider it | Status |
| --- | --- | --- | --- |
| K05 | SQLite, public domain, via rusqlite 0.44.0, MIT | Local transactions and migrations | Approved for Next |
| K06 | sha2 0.11.3 and cap-std 4.0.3, both available under MIT | Stream hashes and confine file creation to an open directory | Adopted for Next |
| K07 | serde 1.0.230 and serde_json 1.0.158, both MIT or Apache-2.0 | Persist typed commands and inverse edits with the schema version | Adopted for Next |
| K08 | image 0.25.10, MIT or Apache-2.0 | One bounded JPEG/PNG reader for import and future thumbnails | Adopted for Next |
| D01 | Tauri 2, MIT or Apache-2.0, React, MIT | Desktop integration and a replaceable web interface | Proposed |
| H05 | MCP client, OAuth and system credential storage | Discover authorized tools and protect tokens | Evaluate later |

## D03 · Storage and external access

A [versioned database](adr/003-storage.md) persists projects, selections, history and
import receipts. The model stays in memory during each command. Using typed JSON for
receipts avoids a separate command parser. Changes to serialized types need a migration
or a compatibility test. The image crate shares one decoder API across the two supported
formats. Keep other codecs disabled and review updates to transitive codec dependencies.
The object store uses an open directory handle to confine writes and a streaming digest
to avoid name collisions. Track filesystem support for hard links and directory syncing.

Keep data local by default. No automatic uploads, network credentials or paid operations
are part of this increment. Deployment, signing and paid verification are separate work.
