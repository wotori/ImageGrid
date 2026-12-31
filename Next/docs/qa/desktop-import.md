# Local desktop and export review

Tested code through `c54ebfb0` on macOS 26.6 arm64 using Rust 1.97.1 and Node 25.6.1.
Only synthetic examples and disposable projects were used. The production web assets
were embedded in an ad-hoc signed local app. No public release or notarization was attempted.

## Reproduce

From `Next/` follow [the build instructions](../../CONTRIBUTING.md). Use a new directory
for the [interview exercise](../cli.md). Run [the export commands](../export.md). See
[the desktop guide](../desktop.md) for native development and browser tests.

| Check | Result |
| --- | --- |
| Clean Git index export, workspace tests with locked offline dependencies | 62 passed in debug and 62 in release |
| Rust desktop adapter, separate workspace | 5 passed in debug and 5 in release |
| Formatting and Clippy with warnings denied | Passed in both workspaces |
| Core checks for Windows x64 and WebAssembly | Both compiled |
| Frontend after offline npm ci | Typecheck, production build and 5 Vitest tests passed |
| Playwright with Chrome | 2 passed, covering offline examples and a simulated delayed native reply and drop |
| Python contracts, fixture paths and demo | 13, 2 and 2 tests passed |
| S1 fixtures, Classic baseline and coverage inventory | Matched. The inventory maps 178 cases in 18 files |
| Tauri development launch and local macOS app build | Passed |

## Acceptance and review findings

**K12.** Selected 09, 02 and 06. Delivery contained only 02, 06 and 09 in source order
with the correct times. Equal photo names got distinct output names. A private PNG
text chunk disappeared in default output. Explicit originals retained the input
bytes. A missing original, existing target, link, late collision with an empty
directory and simulated storage exhaustion all prevented publication. A review
found that a damaged catalog could retain a source after its original relation
disappeared. Portable copy now rejects this case too. An independent copy reopened
with a new ID and preserved undo and redo with its inputs offline.

**D01 and D02.** Built and opened the native shell. A shared fixture checks move,
no-op, undo, redo and exact retries against the TypeScript sample and Rust adapter.
A blocked read from A was rejected after A → B → A. Two clients at one revision
produced a conflict and a refreshed view. Serialized sample windows at 100,000
items held at most 60 cards and stayed under 12,000 bytes for the test data.
Review exposed a saved focus outside the initial page. Reopening now follows
card 99,991 to offset 99,960 and restores the correct focus.

**D03.** In the native folder picker, selected the [fixture](../../tests/fixtures/import).
The preview distinguished two equally named PNGs and reported one unsupported file.
Confirmed two additions to a 12-line interview and selected one photo and line 06.
After closing the window, the CLI saw 14 cards, the same two finalists, three verified
originals and no unreferenced files. The final app reopened the project and restored
focus. Undo reduced the final ribbon to one item. Redo restored two.

All eight JPEG EXIF orientations matched independent pixel permutations. Tests covered
relinking by exact content, interrupted reads, cancellation between files and retry.
Review replaced idle drop polling with a session-specific notification. The renderer
receives a wake-up only. Paths stay native.

## Limits

The physical drag gesture and full disk failure were simulated. Only macOS ran the
native application. Real Windows and Linux execution, packaging for distribution,
large-library latency and sustained memory measurements remain open. The 100k case
checks page size and saved focus only. A timeout limits caller wait for the decoder.
The worker can finish later. This checkpoint covered CLI delivery. See the
[subsequent M1 review](M1.md) for desktop export and keyboard navigation.
