# Implementation decisions

## D01 · Location and scope

The fork owner requested an experimental branch based on
[feature/new-year-revision at fork time](https://github.com/wotori/ImageGrid/tree/f2aa367d5fbce4a45a2d6989321c1dfbbbc81004).
Keep the work in this repository under `Next/` on `feature/imagegrid-next`.
The [boundary record](adr/001-boundaries.md) captures the resulting layout and baseline.

## D02 · Dependency budget

The first increment uses the Rust standard library, workspace packages and Python's standard
library for test tooling. There are no new third-party dependencies to approve in this increment.
Rust 1.97.1 is the pinned development toolchain. The interpreter is only needed for test tooling.

Future decisions require the owner's approval **before** adding a production dependency.
Record the exact version, license, purpose, alternatives and maintenance cost in the corresponding proposal.

| Decision point | Candidate | Reason to consider it | Status |
| --- | --- | --- | --- |
| K05 | SQLite, public domain, via rusqlite 0.44.0, MIT | Local transactions and migrations | Approved for Next |
| K06 | sha2 0.11.3 and cap-std 4.0.3, both available under MIT | Stream hashes and confine file creation to an open directory | Adopted for Next |
| K07 | serde 1.0.230 and serde_json 1.0.158 | Persist typed commands and inverse edits with the schema version | Adopted for Next |
| K08 | image 0.25.10, MIT or Apache-2.0 | One bounded JPEG/PNG reader for import and future thumbnails | Adopted for Next |
| D01 | Tauri 2, MIT or Apache-2.0, React, MIT | Desktop integration and a replaceable web interface | Proposed |
| H05 | MCP client, OAuth and system credential storage | Discover authorized tools and protect tokens | Evaluate later |

## D03 · Storage and external access

The model stays in memory during each command. A [versioned database](adr/003-storage.md) persists projects, selections, history and import receipts. Keep serde optional in the core. Using JSON for typed receipts avoids a second hand-written command parser. The image crate shares one decoder API across the two supported formats. Keep other codecs disabled and review updates to the transitive codec dependencies. Keep data local by default. No automatic uploads, network credentials or paid
operations are part of this increment. Deployment, signing, CI updates and paid verification
each need separate authorization.
