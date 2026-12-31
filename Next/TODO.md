# ImageGrid Next roadmap

Each ID is a unit of review. Check it only when its acceptance evidence is available.
Dependencies describe the order in which work can be accepted. Independent work can run in parallel.

The offline MVP ends at Q02 (35 tasks). R05 requires 53 tasks. H13 is a separate
opt-in check before enabling paid features. M6 contains five follow-up experiments.
No checkbox authorizes external access, a payment or a release.

See the [design decisions](docs/decisions.md) and [acceptance scenarios](docs/scenarios.md).

### M0 · Foundations (4/4)

- [x] F01 Isolate Next and pin the Classic comparison baseline
- [x] F02 Define v1 commands, responses, conflict rules and event scope · after F01
- [x] F03 Build a reproducible Rust workspace and a minimal CLI · after F01
- [x] F04 Reproduce the fixtures and map the Classic test suite · after F02, F03

### M1 · Local selection (18/18)

- [x] K01 Model stable sources, whole items, time ranges and sequence order · after F02, F03, F04
- [x] K02 Give each selection independent ribbons, placement and focus · after K01
- [x] K03 Navigate within ribbons, source order and nested views · after K02
- [x] K04 Apply revisioned commands with per-selection undo and redo · after K02, K03
- [x] K05 Create and migrate SQLite projects safely · after K02
- [x] K06 Copy and verify originals in a content-addressed store · after K05
- [x] K07 Restore state, focus and history after a crash · after K04, K05, K06
- [x] K08 Import JPEG, PNG and UTF-8 transcript segments · after K07, F04
- [x] K09 Run the complete local selection workflow from the CLI · after K08
- [x] K12 Export a final selection or a portable project copy · after K09
- [x] D01 Bootstrap the Tauri and React desktop client · after F02, F03
- [x] D02 Expose a narrow, session-scoped desktop bridge · after D01, K03, K04, K07
- [x] D03 Import material and generate bounded thumbnails · after D02, K08
- [x] D04 Virtualize ribbons and expose both navigation modes · after D02, K02, K03
- [x] D05 Switch selections and provide reversible keyboard actions · after D03, D04, K04, K07
- [x] K13 Persist annotations, bookmarks and custom presentation order · after K07, D02, K09, K12
- [x] D06 Export from the desktop without overwriting existing files · after D05, K12, K13
- [x] Q01 Compare CLI and desktop results for both S1 collections · after K09, K13, D06

### M2 · Visual projects and offline generation (13/13)

- [x] H01 Define a provider interface and capability checks · after F02, F03
- [x] H02 Exercise the full lifecycle with a local simulator · after H01
- [x] P01 Version the project brief and visual constraints · after F02, K07
- [x] P02 Compose prompts from ordered, versioned blocks · after P01, K01
- [x] P03 Keep a cycle-free graph of references and their roles · after P01, K06, K07
- [x] P04 Freeze each request and preserve actual result metadata · after P02, P03, H01
- [x] H03 Persist jobs, attempts and ordered result slots · after H01, K07, P04
- [x] H04 Ingest verified downloads exactly once · after H02, H03, K02, K08
- [x] P05 Edit briefs, references and draft series · after P04, D05
- [x] P06 Produce complete offline series through the simulator · after P05, H02, H03, H04
- [x] P07 Compare versions and explore both parent paths · after P06, P03
- [x] P08 Separate final delivery from a full creative archive · after P07, D06
- [x] Q02 Reopen the S2 project offline and trace both branches · after Q01, P08

### M3 · Compatibility and import (6/6)

- [x] K10 Read a Classic 3.1 revision without modifying the index · after K01, F04
- [x] K11 Map supported Classic data into a new project via the CLI · after K09, K10, K13
- [x] D07 Preview and import Classic data from the desktop · after K11, D05
- [x] H05 Verify read-only MCP authentication and discovery against a test server · after H01, D02
- [x] H06 Import existing works and available prompts from a synthetic Higgsfield catalog · after H04, H05, D01, P07
- [x] Q03 Verify S4 import fidelity, deduplication and offline access · after D07, H06, Q02

[S4 evidence](docs/qa/M3.md) covers local inputs. [Live discovery](docs/generation/higgsfield.md)
remains blocked. The application cannot access a real account.

### M4 · Controlled remote generation (7/7)

- [x] H07 Preview and authorize data transfer before upload or quote · after H02, P04, D02, D01, P06, H05
- [x] H08 Confirm a binding quote and reserve budget atomically · after H03, H07
- [x] H09 Dispatch a confirmed attempt once · after H04, H08
- [x] H10 Reconcile partial results, uncertain submissions and charges · after H09
- [x] H11 Show per-slot progress and recovery actions · after H10, D02, D01
- [x] H12 Connect verified MCP operations to the guarded queue · after H05, H11
- [x] Q04 Exercise S3 consent, failure and budget cases on a fake server · after H12, Q03

[S3 evidence and screenshots](docs/qa/M4-mock.md) cover the controlled
[Higgsfield replay](docs/generation/higgsfield.md). Live generation stays disabled.

### Spatial canvas preview · additional work outside the original 59 tasks

| Work | Evidence |
| --- | --- |
| Store one layout per selection and protect revisions | Schema 11, validated references, private copy and restore |
| Edit references on a free canvas and return to the same selection | Shelf, zoom, arrange, groups, notes and session undo |
| Exercise restart, conflict recovery and warm pan | [Canvas walkthrough and limits](docs/qa/Canvas.md) |

Follow-up testing covers large original files, memory pressure and physical
trackpads on all three platforms. M5 remains the distribution gate.

### M5 · Reliability and distribution (0/6)

- [ ] R01 Run S5 migration, disk failure and recovery tests · after Q02, K11
- [ ] R02 Measure S6 navigation and memory on 100,000 items · after Q02
- [ ] R03 Review desktop capabilities, data access, exports and logs · after Q02, H05, Q04, H12
- [ ] R04 Build and smoke-test macOS, Windows and Linux packages · after Q02, Q03, R03
- [ ] H13 Verify a single live request with explicit data and spend approval **Conditional** · after H06, H12, Q04, R03
- [ ] R05 Review the release matrix, restore instructions and default-off features · after R01, R02, R03, R04, Q04

### M6 · Later experiments (0/5)

- [ ] A01 Select an explicit subset of material for a helper · after Q02, R03
- [ ] A02 Review proposed style rules before applying them · after A01
- [ ] A03 Turn approved suggestions into drafts only · after A02, H07, H08
- [ ] X01 Exercise provider replacement with a second local adapter · after Q04, R05
- [ ] X02 Test audio and video segment selection · after R05
