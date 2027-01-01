# ImageGrid upstream patch queue

**Next up — review S1 and E1 in the fork.** One fix per PR.
Keep this checklist in the fork and branch each patch from `flynx/master`.

## Fork review · 2027-01-01

Both drafts start at `fe8d8b1d`. Neither patch has been submitted upstream.

| Patch | Local evidence on macOS arm64 | Remaining limits |
| --- | --- | --- |
| [S1 · #4](https://github.com/wotori/ImageGrid/pull/4/files) · `76048fe3` | Both tests failed on master and passed on Node 24 and 25 with the patch. Electron 37 kept the comment and edit through a failed write and retry. CLI exit codes were 0 and 1. | Completed sections can remain on disk after a failed save. S2 is separate. |
| [E1 · #5](https://github.com/wotori/ImageGrid/pull/5/files) · `18123db8` | Checked rotated PNG, Unicode path and tag retention across save and reopen on Electron 37 and 45. CLI indexing ran without a runtime download. | Both versions failed with spaces in the installation path and native sharp in the stock ASAR. Check these separately. Windows and Linux remain untested. |

## Before proposing a patch upstream

- [x] Read Alex’s [design constraints](https://github.com/flynx/ImageGrid/pull/14#issuecomment-8267650591)
  and [review questions](https://github.com/flynx/ImageGrid/pull/14#issuecomment-8268096494).
- [x] Reproduce S1 and R1 on [upstream fe8d8b1d](https://github.com/flynx/ImageGrid/tree/fe8d8b1d11816c80d56d6ff7675986b9b2486553)
  and compare with [the fork at 8a83081f](https://github.com/wotori/ImageGrid/tree/8a83081ff75514e67c07912f006e6fc76c9184c7)
  on 2027-01-01 using Node 24.19.0, synthetic data and temporary directories.
- [ ] Offer S1 to Alex and ask which issues matter most to his workflow.
  Leave [draft #14](https://github.com/flynx/ImageGrid/pull/14) intact during review.
  Explain the [packaged Node mode](https://github.com/wotori/ImageGrid/blob/8a83081ff75514e67c07912f006e6fc76c9184c7/Viewer/archive.js#L40-L46),
  standalone Node requirement and changed compression defaults. State exactly
  which paths we tested and where we still need his input.

## S1 · FIX · Keep edits pending after a failed save

**Branch** `fix/index-save-failure`. A photographer must be able to retry a save.
The [writer](Viewer/imagegrid/file.js#L752-L798) catches a failed write and
continues to report success. The [save handler](Viewer/features/filesystem.js#L2652-L2662)
then clears the change flag. A retry can skip the missing image record.

- [x] Turn the reproduction into a small regression test. Enable `lifecycle`,
  `fs-writer`, `cache`, `changes` and `tags`. On the first save of a one-photo
  index, create a directory at `.ImageGrid/<save-id>-images.json` just before
  the real writer runs. Upstream reports `error` followed by `written` and `done`.
- [x] Propagate the write error. Preserve the last successful save ID, pending
  edits, save comment and recovery snapshot. Check both [history](Viewer/features/filesystem.js#L1426-L1443)
  and [UI](Viewer/features/filesystem.js#L1645-L1650) handlers. Make the failure
  visible to the user and handle rejected promises at callers.
- [x] Move the obstructing directory aside, retry without editing, then reopen.
  Check the image ID **and path**. On upstream the order survived but the image
  record was missing. Also test an ordinary save and a failed directory creation.
- [x] Keep the existing file layout. Treat crash recovery and concurrent edits
  separately. [Related tests](https://github.com/wotori/ImageGrid/blob/8a83081ff75514e67c07912f006e6fc76c9184c7/Viewer/test/storage.test.js#L37-L68).

## R1 · FIX · Move an explicit photo to the bottom ribbon

- [ ] On `fix/ribbon-bottom-target`, start with `[a] / [b,c,d] / [e]`, focus
  `b`, call `shiftImageToBottom('c')`. Upstream puts `c` beside `a`. Expect
  `[a] / [b,d] / [c,e]` with the same focus and global order.
- [ ] Change only the [explicit target](Viewer/features/base.js#L995-L1004)
  from ribbon `0` to `-1`. Check the no-argument action and move-to-top too.

## Verify before proposing further fixes

Each item needs a failing end-to-end example on current upstream. Drop cases
that only fail in the fork. Use disposable copies throughout.

- [ ] **S2 · FIX** Delay a save, add a second tag, finish the first save.
  The second edit must remain pending and survive another save and reopen.
- [ ] **C1 · FIX** Run [repair --ro](Viewer/features/cli.js#L738-L758) on a
  repairable index. Compare all names and bytes before and after, including
  caches. Trace the implicit [save](Viewer/features/filesystem.js#L838-L851).
- [ ] **S3 · FIX** Disconnect a simulated card by renaming its root. Compare
  [missing-image cleanup](Viewer/features/filesystem.js#L900-L960) with a single
  deleted file on an available drive. Reconnect and verify picks and tags.
- [ ] **X1 · FIX** Put same-named export folders under the working directory
  and the shoot. With [Clean target](Viewer/features/filesystem.js#L2189-L2203),
  only the selected destination may move. Check original hashes and history.

## E1 · DEVEL · Minimal Electron compatibility

- [ ] Agree on the target version and supported systems. Compare Electron 37
  and 45 with the same shoot. Record which calls actually break.
- [x] On `feature/electron-45-compat`, limit changes to the runtime, required
  lockfile updates and demonstrated incompatibilities. Check [Copy](Viewer/features/app.js#L362-L387),
  CLI startup, paths with spaces, native image loading and packaged launch.
- [ ] Check PNG orientation and text path, open → edit → save → reopen and
  launch from extracted ZIPs on Linux, Windows and macOS. Report skipped checks,
  runner cancellations and local results separately.

## Decisions to keep separate

- [ ] **ARCH** Keep the local editor’s existing trust model for E1. Revisit
  isolation only with a concrete risk, alternatives and maintenance cost.
- [ ] **ARCH · WORKFLOW** Keep archive tools independent. Discuss an optional
  plugin before porting them. Compare single and multi-card imports, compression
  defaults, interactive controls and snapshot timing. Check real Btrfs and
  Windows compression before claiming parity. An isolated PATH only tests
  the packaged command. It does not establish a clean OS or real RAW coverage.
- [ ] **FORMAT** Discuss history IDs, index publication and receipts first.
  Any accepted format change needs a migration function, legacy fixtures,
  round-trip checks and rollback instructions.

Client review, promotional material, release automation and ImageGrid Next
stay outside this queue.

## For each patch

1. Fetch upstream. Start a fresh branch at `upstream/master`. Read the original
   code and its callers. Reproduce the problem before porting any fix.
2. Keep the existing style. Run the same failing case, a normal case and a
   neighbouring case. Check `git diff --check upstream/master...HEAD` and
   `git diff --numstat upstream/master...HEAD`. Separate source and test counts.
3. Give Alex the old behaviour and its purpose, concrete failure, smallest
   remedy, cost and reproduction steps. Use `FIX` or `TWEAK`, `WORKFLOW` for
   photographers, `DEVEL` for developers, `ARCH` or `FORMAT` when applicable.
4. Record the base SHA, tested systems, result, PR link and decision here.
   Recheck the next item against the updated upstream branch.
