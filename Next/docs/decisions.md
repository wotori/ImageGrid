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
| K12 | tempfile 3.27.0, rustix 1.1.7 and uuid 1.29.3, all available under MIT | Private staging, exclusive rename on Linux/macOS, fresh instance IDs | Adopted for Next |
| D01 | Tauri 2.13.1 (MIT or Apache-2.0), @tauri-apps/api 2.13.0, React and React DOM 19.3.1 (MIT) | Native window and replaceable web client | Adopted for Next |
| D01–D03 | rfd 0.17.2 (MIT) | Native pickers with paths kept in Rust | Adopted for Next |
| H05 | oauth2 5.0.0 without HTTP backends, url 2.5.8, macOS security-framework 3.7.0 (MIT or Apache-2.0) | PKCE and state, URL parsing, Keychain | [Offline protocol only](generation/higgsfield.md). No live transport |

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

## D04 · Desktop boundary and publication

The desktop workspace uses its own lockfiles so CLI builds do not need a platform
WebView. Maintain both lockfiles when shared crates change. Native file dialogs and
an explicit command allowlist keep the browser client independent of system paths.
The system WebView avoids shipping a browser engine and requires platform-specific
interaction testing. The desktop uses the same Rust operations as the CLI.

Public deliveries and private copies have different data policies. Temporary directories
keep incomplete outputs out of the destination. Exclusive moves close the race between
an existence check and publication. Exercise this again on each supported filesystem.

## D05 · Offline series

Keep selection independent of the provider. The provider crate describes capabilities
and scoped IDs. The creative crate owns the brief, draft and immutable snapshot.
Storage owns durable state transitions. The job runner accepts only the concrete
local simulator. This prevents a renderer from substituting a network adapter for
an offline action. No new third-party runtime dependency was needed in M2.

The S2 fixture launches a disposable Rust session over stdin in a test executable.
The packaged desktop app exposes only its normal session commands and native dialogs.
