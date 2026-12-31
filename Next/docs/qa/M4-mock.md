# M4 acceptance · controlled generation

**S3 passed locally** on macOS 26.6 arm64, 2026-12-31. Application and
test revision [cfcfbb07](https://github.com/wotori/ImageGrid/commit/cfcfbb07bdac00e65874f5c54212698d7e2d749a).
Storage schema 10. Guarded request version 2. Synthetic adapter
[s3-fixture-v1](../../tests/fixtures/generation/recovery/s3.json).
The service double runs in process. There was no sign-in, external upload,
paid call or live capability discovery.

![Review the exact request, attachment digest and expiring test quote](m4-quote.png)

## Expected and observed

Each [case](../../tests/scenarios/S3.json) begins at 100 test credits with 40
spent, 20 already reserved and 40 available. These are fixture values.

| Case | Result |
| --- | --- |
| No consent | Opening a review or discarding a ticket made zero uploads, estimates and submissions. A changed draft, model, recipient or source invalidated the ticket. |
| Quote only | One approved attachment, one estimate, zero submissions. No re-use of a consumed ticket. The queue response excludes private notes. |
| Budget and expiry | A request for 41, a 120-second-old quote, an uncapped price, wrong currency, changed price, changed workspace or account, and a previous session’s offer all failed closed. |
| Double click | Confirming 40 twice reserved 40 once. Repeating dispatch submitted one single-slot request in total. Stopping waiting work released only its own reservation. |
| Concurrent approvals | Two separate SQLite connections requested 30 each. One approval and one submission succeeded. 10 remained available. |
| Lost acknowledgement | One submission, no restart submission, 10 held. Editing a private note could not turn this into a new attempt. A matching simulator record permits reconciliation without submission. |
| Partial series | Two ready, one explicit rejection with zero charge, one unknown. Series totals were 20 spent, 10 released, 10 held. Project totals were 60 spent, 30 reserved, 10 available. Two reopens produced no duplicate card or new submission. |
| Private restore | Two reopens of a restored unfinished series made zero provider calls. Receipts stayed historical and its budget started at 40 available. |
| Recovery | A child process exited after durable intent, after recording an ID and after an interrupted download. Two fresh opens preserved the unresolved hold or yielded one ready card. A 429 delayed the next read by 30 seconds across restart. A cancellation request alone released nothing. |
| Selection | Two initial results were selectable. A2 stayed focused in Final after restart and the later arrival of A4. A separate interrupted download resumed without a new estimate or generation. |
| Contract | Missing operations, mismatched versions, unauthorized fields and a fake local provider override failed. Drift after quote prevented reservation. The quote covered four results. Each submission requested one image with the approved content. |

![A1 and A2 are usable while A4 is unresolved](m4-queue.png)

## Transfer boundary and review fixes

- The [fault runner](../../tests/faults/provider/run.py) ran 18 Rust tests
  under a network-denying sandbox with fake environment credentials and a
  signed-link marker. The Playwright route allowed local Vite and blob images
  only. No outside request was observed. The installed build has no live
  transport. Its native commands accept no provider, price, URL or bearer.
- The [metadata test](../../crates/jobs/tests/egress.rs) starts with PNG
  text, EXIF, a GPS directory and an embedded thumbnail. Re-encoding removes
  the canaries. Original input and managed bytes match. No canaries or personal
  notes appeared in the projected request, audit events or PNG delivery.
  [Private history](../export.md) deliberately retains user notes and originals.
  Do not share that archive as a public delivery.
- A reviewed four-image request is split into four one-image calls. A change to
  the private part of a draft cannot bypass an unresolved attempt. The queue
  receives only the fields needed to render status. Payment labels in exported
  reports no longer rewrite matching phrases in a user’s prompt.

## Regression checks

A fresh checkout of the staged tree passed 116 workspace tests in each of
debug and release, formatting, Clippy, core checks for Windows and WebAssembly,
13 contract checks, two fixture path checks, two demo checks and the pinned
Classic baseline. The separate desktop workspace passed 13 native tests in
each profile and Clippy. TypeScript, the production web build, six unit tests
and 13 Playwright tests passed. S1 matched 32 selection snapshots. S2 matched
21 cards, 10 edges and 16 original hashes. S4 matched three selections,
27 originals and 23 placements. Sealed S2 histories at schemas 8, 9 and 10
each restored 21 cards into schema 10 with unchanged input hashes.

The local arm64 application passed ad hoc signature verification before
and after ZIP extraction. The sample verified 14 original references.
The native WebView opened the sample with A2 in Final, two ready results
and the historical queue offline. On a disposable copy a fresh B series
reproduced the four outcomes. No notarization, other desktop OS or live
provider was tested in this milestone.

## Reproduce

From `Next` with both locked Cargo workspaces cached, desktop dependencies
installed and Chrome available, run the following. The sandbox runner and
network denial flag require macOS.

```sh
cargo test --workspace --locked --offline
cargo test --workspace --locked --offline --release
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
python3 tests/faults/provider/run.py
python3 tests/e2e/s1/run.py
cd apps/desktop
(cd src-tauri && cargo test --locked --offline && cargo test --locked --offline --release)
npm run build
npm test
IG_S2_NO_NETWORK=1 npm run e2e
```

[Walk through the queue](../desktop.md#estimate-and-queue).
The [adapter map](../generation/higgsfield.md) lists the limits of the replay.
A lost ID with no matching service record stays unresolved across sessions.
Live usage remains outside the scope of M4.
