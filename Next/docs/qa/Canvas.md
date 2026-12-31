# Reference canvas review

The canvas belongs to an existing selection. Ranking changes still happen in
the ribbons. Open **Холст**, put the alternatives together and use **В ленте ↗**
to reveal a single poster. [Controls and recovery](../desktop.md#selection-canvas)

![Two posters, final indicator, ribbon filter and a private note](canvas.png)

The screenshot uses locally generated test posters. All examples and tests
run without a provider account. There is no external board format dependency.

## Reproduce

From the Next workspace with the [desktop prerequisites](../desktop.md)
and dependency caches in place, run the following commands.

```sh
cargo test --locked --offline -p imagegrid-storage --test canvas
cd apps/desktop
npm run build
npm test
npm run e2e -- canvas.e2e.ts
(cd src-tauri && cargo test --locked --offline)
```

- [Storage](../../crates/storage/tests/canvas.rs) checks missing and repeated
  references, invalid geometry and groups, stale revisions, read-only projects,
  transcript exclusion and isolation between selections. Layouts and focus
  survive reopening, portable copy and history restore. Public delivery
  excludes the private note.
- [Geometry](../../apps/desktop/src/features/canvas/model.test.ts) checks
  cursor-anchored zoom, rotation, scaling limits, packing and snapshot equality.
- [Desktop](../../apps/desktop/e2e/canvas.e2e.ts) runs Playwright in Chrome
  against a real Rust adapter and a temporary project. It checks click, drag
  cancellation, drop coordinates, resize, turn, group, move, note, undo and
  process restart. Pointer movement within a drag and camera moves leave the
  write count unchanged. A missing success reply triggers readback. A second
  write behind the UI changes the stacking order. The stale editor reports
  the conflict and leaving requires explicit discard. The other write survives.
- On macOS arm64, native drag handling initially intercepted the shelf gesture.
  With pointer capture, dragging a thumbnail from the shelf increased the
  saved count from five to six and undo restored five. Fit left all four
  poster captions visible above the controls. The recent project path also
  blocked once in an OS directory open. The read-only probe now times out
  and lets the user choose a folder again. A unit test holds back the response
  until the caller has already returned. The packaged macOS build returned to the folder picker after the timeout and reopened the same project successfully.

## What the timing covers

The second browser test places 512 items in a 32 by 16 grid. The files reuse
12 small synthetic 16 by 16 PNG patterns. After 512 small preview replies
and 12 warm-up frames, the test alternates horizontal wheel deltas and samples
120 consecutive animation frame intervals. In a local headless Chrome run,
the median was 16.7 ms and p95 was 16.8 ms. No native calls occurred during
this pan. Only the absence of calls is asserted. Timing varies by environment.

This measures callback spacing with a warm cache. It leaves cold decoding,
large and distinct sources, physical trackpads, other operating systems,
native WebView frame delivery, GPU time and sustained memory use unmeasured.

## Limits

- A selection can hold 512 objects in one layout, including notes. A given
  item can appear once per layout. Coordinates are bounded to ±100 million.
- The shelf shows 24 items per page. Only images already in this selection
  can be added. External clipboard paste and third-party board import are
  outside this preview. Import new files through the project first.
- Visible images use 128 or 512 pixel previews. Unknown dimensions use a
  square container. Inspect the original separately for pixel-level decisions.
- Notes have a 400-character limit. Use the editor to see long text in full.
  Canvas history lasts for one session. Wait for the saved status before
  quitting. Simultaneous edits require manual reconciliation.
