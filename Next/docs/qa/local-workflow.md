# K06–K09 verification record

Tested revision `5f2ac470` on macOS 26.6 arm64 using Rust 1.97.1 and synthetic data.
The test run started from a clean export of the Git index. The earlier Classic baseline
check ran in the worktree to access its pinned Git tag. All package builds used the
lockfile and offline mode. See [build instructions](../../CONTRIBUTING.md) and the
[standalone CLI example](../cli.md).

## Findings from review

| Reproduction | Observed before the fix | Expected and observed after the fix |
| --- | --- | --- |
| Kill a writer after dirty pages spill, before commit | The read-only probe hit SQLITE_READONLY_ROLLBACK and blocked a writable reopen | Writable reopen lets SQLite roll back the journal. Both members stay in material. Read-only access never performs recovery |
| Change the base ribbon of an empty selection, import its first items, then undo | A valid inverse without an earlier focus was rejected | The base returns to material, focus stays on 01 and redo succeeds |
| Reuse an import operation ID after editing its input file | Conflict left a redundant object on disk | Conflict leaves no extra file. A new ID adds another source while preserving the original |
| Submit one valid image and several invalid files | Early copies survived validation failure | Validation reports the errors before any object is published |

## Acceptance evidence

- **K06** — two files named IMG_0001.jpg with different bytes survive independently.
  Matching content shares a single file across source IDs. Simulated short reads,
  disk-full writes, damaged files and linked paths fail without publishing a dangling
  reference. The inventory reports incomplete copies and transaction orphans.
- **K07** — a subprocess stops at a pipe barrier before commit or after commit but
  before acknowledgement. The parent kills it, reopens the project and checks both
  placements, the revision, replay flag, history count and undo. Failed history insertion
  rolls back the edit and receipt. Late acknowledgements fail context and revision checks.
  In 25 additional races between two CLI writers at one revision, every pair produced
  one successful edit, one conflict and one reversible change.
- **K08** — the example transcript matches the fixture generator byte for byte.
  Twelve cards retain one source and exact text and time bounds. Same-name PNGs with
  spaces, Cyrillic, percent and hash characters remain readable after the input folder
  moves away. The media tests decode both JPEG and PNG and reject truncated data.
- **K09** — the separate-process [CLI test](../../apps/cli/tests/local_flow.rs)
  confirms teaser final 02, 06, 09, source neighbors 05 and 07, and film 06 in material.
  Undo restores 06 to candidates. Redo restores the final order. Invalid requests and
  reads leave the database byte-for-byte unchanged. The documented shell example ran
  in a temporary directory and verified one original with no unreferenced files.
- **Additional CLI run** — the 12 generated posters gave print final 04, 06, 10,
  source neighbors 05 and 07, and screen final 06. All 12 originals verified with the
  input folder disconnected. After appending 1,000 overlapping transcript items, the
  earlier poster edit remained reversible and all 13 originals verified.

## Results and limits

| Check | Result |
| --- | --- |
| `cargo test --workspace --locked --offline` | 53 passed |
| Same command with `--release` | 53 passed |
| Standalone core with default features | 17 passed |
| Workspace rustfmt and all-target Clippy with warnings denied | Passed |
| Standalone core check for x86_64-pc-windows-msvc and wasm32-unknown-unknown | Both compiled |
| Python contracts, fixture paths and demo | 13, 2 and 2 tests passed |
| S1 fixture regeneration, baseline and sketches | Matched |
| Classic coverage inventory | 18 files, 178 mapped cases. This checks the inventory only |

The fork workflow exercises Classic. These Next results are local. Windows and Linux
runtime behavior, physical power loss, removable media failures, long-duration memory
use and packaged desktop interaction remain untested. The decoder bounds the caller's
wait and available worker slots. A timed-out worker can continue running. See
[storage requirements](../adr/003-storage.md) before testing other filesystems.
