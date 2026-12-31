# Classic regression map

The [pinned Classic suite](../../tests/classic/baseline.json) at
`v4.0.16a` (`1116387fa0c3623a8c8541f5a830c40f88ec31ab`) ran in an isolated tree.
All **178 tests in 18 files passed**, with zero failures, cancellations, skips or todos.
The run used macOS 26.6 on arm64 and Node 24.19.0. The dependency directory came from
an existing Classic checkout with a matching lockfile. Installed packages were reused
without a clean installation. The tests used fixtures and temporary directories.
Desktop tests simulate native events. Physical display changes and other platforms
still need separate runs.

This is evidence for Classic only. Every Next test below is a proposal.
One Next test may cover several Classic rows. Use the row ID when adding evidence
to the [owning task](../../TODO.md), for example `K13/C001`.
Source links point to the exact file revision. The line and full name together
distinguish cases generated in loops.

| Status | Count | Review decision |
| --- | ---: | --- |
| Plan | 53 | Preserve the behavior under the indicated task. |
| Adapt | 95 | Keep the stated invariant in the new storage model or interaction. |
| Exclude | 19 | The original feature is out of scope. The owner reviews any change to that decision. |
| Gap | 11 | A product or platform decision is still needed. No task currently covers the full behavior. |

**Open gaps** include monitor recovery (C047), group visibility and focus (C050, C052),
ribbon and base edits (C063–C065) and XMP sidecar handling (C120–C124).
Separate tests are needed for features introduced by Next, including overlapping
transcript intervals, isolated selection histories, prompt provenance and billing.
See the [acceptance scenarios](../scenarios.md).

## Repeat the comparison

Check the table from `Next/` with `node tests/classic/coverage.mjs`.
To also compare actual results, use Node 24.19.0 and set `CLASSIC` to an absolute path
to a local Classic checkout with matching, already installed Viewer dependencies.
Use a scratch working directory outside the source checkout. The following subshell
starts from `Next/`, creates a fresh temporary tree and retains the reports there.
It needs the pinned Git object and local tools including Bash and ExifTool.
Classic skips archive checks on Windows and C018 when ExifTool is missing.
Any skip prevents the checker from declaring a full match.

```sh
(
  set -eu
  next=$PWD
  pin=$(node -p "require('./tests/classic/baseline.json').commit")
  nodebin=$(dirname "$(command -v node)")
  tmp=$(mktemp -d "${TMPDIR:-/tmp}/classic.XXXXXXXX")
  echo "$tmp"
  git -C "$next/.." archive "$pin" -- Viewer Archive/media/img/my/work \
    'legacy/ui (gen1)/images.js' > "$tmp/classic.tar"
  tar -xf "$tmp/classic.tar" -C "$tmp"
  mkdir "$tmp/home" "$tmp/tmp"
  cd "$tmp/Viewer"
  cmp package-lock.json "$CLASSIC/Viewer/package-lock.json"
  test -d "$CLASSIC/Viewer/node_modules"
  ln -s "$CLASSIC/Viewer/node_modules" node_modules
  sed -e 's/[$]VERSION/4.0.16a/g' -e "s/[$]COMMIT/$pin/g" version.js.tpl > version.js
  checker="$next/tests/classic/coverage.mjs"
  env -i HOME="$tmp/home" TMPDIR="$tmp/tmp" DISABLE_V8_COMPILE_CACHE=1 \
    LC_ALL=en_US.UTF-8 PATH="$nodebin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin" \
    node --test --test-reporter=tap --test-reporter-destination=../suite.tap \
      --test-reporter="$checker" --test-reporter-destination=../cases.jsonl
  node "$checker" ../cases.jsonl
)
```

The checker matches each observed file, line and name exactly once and requires
a pass. Review any baseline changes separately before editing this table.

## Test inventory

### [archive-workflows.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/archive-workflows.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C001 | 50 | 01 \| A first manual move after a full save must survive an ordinary save and reopen | Plan | K13 | Rust + React | Reopen after the first manual reorder and compare the entire display order. |
| C002 | 66 | read legacy initial sort deltas and save the first new order and cache as complete maps | Adapt | K10 | Rust compatibility | Replay the first sparse order delta. Flag unsupported sort caches in the import report. |
| C003 | 90 | 02 \| A preview rescan after merging cards must not export blue B when red A is selected | Adapt | K12 | Rust export | Import same-name red and blue files. Select red, refresh previews and verify red pixels in the final. |
| C004 | 124 | 03 \| Clean export must reject the source under another spelling on a case-insensitive volume | Adapt | R01 | QA + Rust | Reject an export destination aliasing the source on a case-insensitive volume. |
| C005 | 137 | 04 \| Saving dropped files to the default ./ must leave unrelated working files in place | Adapt | K12 | Rust export | Refuse an existing working directory as a destination. Compare all unrelated files. |
| C006 | 156 | 09 \| Moving an unprocessed frame during resize must not silently shorten the export | Adapt | K12 | Rust export | Remove a required original mid-export. Publish nothing and identify the missing item. |
| C007 | 181 | 10 \| An 800px index export must not carry a 1600px original via a hard-linked preview | Adapt | K12 | Rust export | Link a preview to an original. Default export must produce a sanitized derivative. |
| C008 | 196 | a size limit also excludes a mislabeled independent copy of the original | Adapt | K12 | Rust export | Mislabel a full copy as a thumbnail. Verify private metadata never reaches the default export. |
| C009 | 209 | absolute destinations cannot move the working directory or one of its parents | Adapt | R01 | QA + Rust | Refuse existing parent directories as destinations before staging any files. |
| C010 | 240 | 06 \| Full save of a historical revision must restore even an unopened collection | Adapt | K11 | Rust compatibility | Import a prior revision, then open a previously unvisited collection and compare its layout. |
| C011 | 253 | 07 \| A failed load must leave previously unopened collections accessible after recovery | Adapt | D07 | Desktop UX | Fail a preview of a damaged revision. Existing selections must remain accessible. |
| C012 | 265 | 08 \| A second Save during initial publication must not permanently block later saves | Adapt | K07 | Rust transactions | Race two commits on a fresh project. Retry the conflicted command and verify future writes succeed. |
| C013 | 290 | historic save refuses to substitute a newer collection when the chosen data is missing | Plan | K10 | Rust compatibility | Report a missing historical collection without substituting a later revision. |
| C014 | 305 | 05 \| Starting sync on A and switching to B must not remove unavailable records from B | Adapt | D02 | Tauri + Rust | Switch projects during a source check. Drop its stale result before touching the new session. |
| C015 | 334 | 11 \| A new collection on a fresh import must prompt before closing | Adapt | D05 | React input | Pending selection creation stays visibly unsaved until confirmed by the core. |
| C016 | 347 | a named order on a fresh import needs confirmation even with an empty journal | Adapt | K13 | Rust + React | Persist a presentation order on first edit even with no previous commands. |
| C017 | 362 | 12 \| Direct processing must refuse a shoot with an unfinished card before calling ig init | Exclude | — | Archive QA | Next has no shoot processor or implicit invocation of the Classic CLI. |
| C018 | 383 | 13 \| Low-resolution processing must keep a distinct preview when a legacy filename is taken | Adapt | D03 | Desktop media | Give two different inputs the same legacy thumbnail name. Verify independent cache entries. |

### [archive.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/archive.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C019 | 23 | collect previews twice without replacing legacy backups, originals or numbered files | Adapt | K06 | Rust files | Rebuild previews twice. Compare originals and unrelated files byte for byte. |
| C020 | 42 | skip-all, missing inputs, escaped paths, symlink destinations and cache errors | Adapt | K08 | Rust import | Report missing and unsupported inputs individually. A linked directory cannot escape the chosen tree. |
| C021 | 54 | a failed second card cannot start processing, resume checks content and keeps card one | Adapt | K08 | Rust import | Interrupt the second file, retry the same import and verify the first appears once. |
| C022 | 84 | compression keeps originals, quotes filenames and reports existing output | Exclude | — | Archive QA | Photo compression in the shoot directory is outside the import and export workflows. |
| C023 | 96 | EXIF update refuses ambiguous sources and preserves unrelated sidecars | Exclude | — | Archive QA | Next does not rewrite EXIF sidecars in place. |
| C024 | 107 | resume finishes an interrupted receipt without recopying a published card | Adapt | K06 | Rust files | Interrupt file publication before linking the record. Retry and verify a single complete blob. |
| C025 | 123 | resume refuses a hard link to an existing photo | Adapt | K06 | Rust files | Present a hard-linked staging target. Verify that publication cannot modify the other file. |
| C026 | 137 | process and compress a shoot by its original dash-prefixed folder name | Adapt | K09 | Rust CLI | Import a dash-prefixed path explicitly and verify that it is treated as data. |
| C027 | 151 | gathering previews cannot append through a hard link to a previous log | Adapt | R03 | Desktop security | A pre-existing hard link at a diagnostic output path must leave the linked original untouched. |
| C028 | 167 | resizing never adopts an unrelated preview and detects changed files on retry | Adapt | D03 | Desktop media | Change a file between thumbnail attempts and verify cache invalidation by content. |

### [cli.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/cli.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C029 | 30 | help never starts an update, and missing indexes set a failure status | Plan | K09 | Rust CLI | Help leaves the project untouched. Missing input returns a stable nonzero exit code. |
| C030 | 41 | ls reports roots once and can include nested indexes | Exclude | — | CLI QA | Recursive discovery of Classic indexes is outside the explicit project CLI. |
| C031 | 50 | CLI indexes a shoot, appends a photo once, checks and exports the result | Adapt | K09 | Rust CLI | Create a project, import twice, select one item and verify the final manifest. |
| C032 | 77 | repeating init preserves the existing edit and adds only new files | Adapt | K08 | Rust import | Retry an import after an edit and add one new input. Keep the edit and append only the new item. |
| C033 | 99 | update does not import photos from a parent into its only nested index | Adapt | K08 | Rust import | Import from a selected subdirectory and verify parent files are absent. |
| C034 | 114 | init refuses an unknown index version without creating a newer snapshot | Adapt | K05 | Rust storage | Open a newer database schema and verify that no migration or writes occur. |
| C035 | 125 | initializing an empty folder reports the missing input before writing | Adapt | K09 | Rust CLI | Give the CLI an empty input directory and check its diagnostic and unchanged item count. |
| C036 | 133 | CLI lists and exports a lazy collection by title or ID after two updates | Adapt | K11 | Rust compatibility | Import a collection after two deltas, reopen by ID and compare the selected item IDs. |

### [collections.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/collections.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C037 | 51 | ambiguous source collection titles are reported, never loaded from another card | Plan | K11 | Rust compatibility | Duplicate collection titles on separate cards must map to distinct selections by source and ID. |
| C038 | 69 | opening one card retains its collection path and order | Plan | K11 | Rust compatibility | Compare a single imported collection’s source mapping and order against the selected snapshot. |
| C039 | 80 | recovering an earlier edit also pins lazy collections to that edit | Plan | K10 | Rust compatibility | Apply the selected revision cutoff to every collection, including unopened ones. |

### [comments.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/comments.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C040 | 33 | saving immediately after opening preserves earlier comments and the new one | Adapt | K13 | Rust + React | Add a note immediately after reopening. Verify old and new notes on their respective items. |
| C041 | 48 | switching to a new folder cannot carry comments from another card | Adapt | K13 | Rust + React | Switch projects with overlapping item IDs. Check that their notes remain separate. |
| C042 | 62 | a broken comment file leaves the active edit and its notes intact | Adapt | K07 | Rust transactions | Abort a failed restore and verify the previous session still contains all annotations. |

### [desktop.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/desktop.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C043 | 68 | only the viewer main frame can control the splash and developer tools | Adapt | D01 | Desktop | Deny privileged window operations to embedded content and untrusted frames. |
| C044 | 87 | old splash callbacks cannot show or close a replacement window | Adapt | D02 | Tauri + Rust | Deliver a late open event after session replacement. The new session remains visible. |
| C045 | 104 | desktop content cannot start a second window or navigate the privileged preload | Adapt | D01 | Desktop | Block remote navigation, popups and arbitrary command execution from the webview. |
| C046 | 117 | only the viewer can open a sandboxed client review for local photos | Exclude | — | Desktop QA | The separate Electron client-review window is outside the desktop MVP. |
| C047 | 133 | unplugging a monitor recovers offscreen windows and respects fullscreen and minimize | Gap | — | Desktop QA | The roadmap lacks a physical display hot-plug and fullscreen recovery test. |

### [drop.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/drop.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C048 | 9 | a mixed drop preserves order, repeated names and the current session | Plan | D03 | Desktop media | Drop mixed inputs with repeated names. Preserve input order and existing decisions. |

### [editor.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/editor.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C049 | 32 | global navigation respects nested crops across ribbons and uncrops in order | Adapt | K03 | Rust navigation | Nest tag filters inside a ribbon view, then unwind each view and verify focus. |
| C050 | 48 | global navigation skips hidden members of collapsed groups | Gap | — | Navigation QA | Imported group relationships have a target. Live collapse and navigation rules are unspecified. |
| C051 | 70 | moving an explicit image to an edge preserves focus and global order | Plan | K02 | Rust model | Move an explicit item to the outer ribbon. Compare focus and source sequence. |
| C052 | 81 | moving the current image to the bottom keeps focus on its neighbour | Gap | — | Navigation QA | Decide which neighbour receives focus when the current item leaves its ribbon. |
| C053 | 100 | shiftImageUpNewRibbon is undone and redone one gesture at a time | Adapt | K04 | Rust history | Move an item up one ribbon. One undo and one redo replay exactly one gesture. |
| C054 | 100 | shiftImageDownNewRibbon is undone and redone one gesture at a time | Adapt | K04 | Rust history | Move an item down one ribbon. Check the same undo and redo boundary. |
| C055 | 119 | undo recreates the source ribbon and its base identity after the last image moves | Adapt | K04 | Rust history | Undo the last item leaving the base ribbon. Compare ID, focus and placement. |
| C056 | 134 | undoing a vertical move restores a removed middle ribbon | Adapt | K04 | Rust history | Undo a move that empties a middle ribbon and compare its original position. |
| C057 | 144 | batch redo replays dependent gestures in chronological order | Plan | K04 | Rust history | Undo two dependent gestures and verify that redo applies them in order. |
| C058 | 156 | undo restores an empty ribbon pruned by a vertical move | Adapt | K04 | Rust history | Verify the pre-move ribbon list including empty ribbons after undo. |
| C059 | 165 | visible endpoints do not materialize the complete sequence for navigation | Plan | K03 | Rust navigation | Request first and last visible windows on a large sequence. Bound the returned IDs. |
| C060 | 173 | shiftImageToTop on the destination ribbon leaves focus, history and edits untouched | Adapt | K04 | Rust history | Attempt to move above the first ribbon. Keep focus, revision and history unchanged. |
| C061 | 173 | shiftImageToBottom on the destination ribbon leaves focus, history and edits untouched | Adapt | K04 | Rust history | Attempt to move below the last ribbon. Keep focus, revision and history unchanged. |
| C062 | 189 | edge shortcuts on a single ribbon leave redo available | Plan | K04 | Rust history | Check that edge gestures on a one-ribbon selection preserve redo. |
| C063 | 202 | shiftRibbonUp ignores the boundary and undoes by ribbon ID | Gap | — | Navigation QA | Reordering whole ribbons upward and undoing by ribbon ID has no scheduled command. |
| C064 | 202 | shiftRibbonDown ignores the boundary and undoes by ribbon ID | Gap | — | Navigation QA | Reordering whole ribbons downward and undoing by ribbon ID has no scheduled command. |
| C065 | 222 | changing the base ribbon captures the previous base before the edit | Gap | — | Navigation QA | Changing the base ribbon interactively needs an undo contract beyond importing the base. |
| C066 | 236 | travelImageUp restores a removed middle ribbon and its base identity | Adapt | K04 | Rust history | Move upward with focus following the item. Undo restores focus, placement and base ID. |
| C067 | 236 | travelImageDown restores a removed middle ribbon and its base identity | Adapt | K04 | Rust history | Move downward with focus following the item. Undo restores focus, placement and base ID. |
| C068 | 258 | shiftImageLeft at the edge cannot move an image on undo | Adapt | K13 | Rust + React | A no-op move left at the display boundary creates no undo entry. |
| C069 | 270 | shiftImageLeft restores global order across sparse ribbons | Adapt | K13 | Rust + React | Undo a custom display reorder on a sparse ribbon and compare the untouched source sequence. |
| C070 | 258 | shiftImageRight at the edge cannot move an image on undo | Adapt | K13 | Rust + React | A no-op move right at the display boundary preserves pending redo. |
| C071 | 270 | shiftImageRight restores global order across sparse ribbons | Adapt | K13 | Rust + React | Reverse a rightward display reorder. Verify other ribbons retain their own order. |
| C072 | 285 | undo restores the separate origins of images moved together | Plan | K04 | Rust history | Move items from two ribbons together. One undo returns each item to its original ribbon. |

### [export.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/export.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C073 | 67 | copy best match uses the largest preview within the limit, including an exact match | Exclude | — | Export QA | Next defines sanitized derivatives and explicit originals. Classic best-fit preview selection is outside scope. |
| C074 | 78 | an explicit preview-only export excludes the original and its aliases | Adapt | K12 | Rust export | Verify that default output contains neither original aliases nor embedded EXIF. |
| C075 | 90 | default export preserves the original and all previews | Adapt | K12 | Rust export | Use a portable backup for originals. Reopen offline and regenerate previews from the verified blobs. |
| C076 | 98 | a hard link to the original does not qualify as a preview | Adapt | K12 | Rust export | A hard-linked preview cannot bypass the default metadata removal policy. |
| C077 | 105 | a failed copy does not publish an index or displace existing work | Plan | K12 | Rust export | Inject a failed copy. Leave the existing destination intact and publish no manifest. |
| C078 | 116 | a resize rejection aborts the export before publishing the index | Plan | K12 | Rust export | Fail derivative creation and verify no final directory becomes visible. |
| C079 | 123 | a clean export cannot move source photographs from a nested directory | Adapt | R01 | QA + Rust | Reject a destination that contains a nested source. Compare source bytes before and after. |
| C080 | 132 | read-only index checks report changes without saving | Plan | K10 | Rust compatibility | Read a snapshot with pending changes and compare a full directory hash before and after. |
| C081 | 142 | ribbon export waits for every selected real JPEG, including a rotated image | Adapt | K12 | Rust export | Delay a rotated JPEG. Verify the manifest appears only after all selected outputs validate. |
| C082 | 163 | a ribbon copy error reaches the caller and does not replace the target | Plan | K12 | Rust export | Propagate a selected-file write error and verify the destination is unchanged. |
| C083 | 172 | merged cards export independently readable files with distinct names and tags | Adapt | K12 | Rust export | Restore a portable copy of two same-name inputs and compare both files and their tags. |
| C084 | 201 | dropped files with identical names export as a self-contained index | Adapt | K12 | Rust export | Reopen a copy offline after dropping duplicate basenames. Confirm two distinct items. |
| C085 | 239 | clean export cannot replace a directory holding the only preview | Adapt | K12 | Rust export | Report a missing original and preserve its only remaining preview. |
| C086 | 253 | clean export through an alias cannot move the source card | Plan | R01 | QA + Rust | Exercise an alias of the source as an export destination and reject it. |
| C087 | 265 | clean export protects a photo reached through a linked folder | Plan | R01 | QA + Rust | Resolve a linked parent before staging. Confirm its target remains unchanged. |
| C088 | 276 | an existing export cannot redirect output through a linked subdirectory | Plan | R01 | QA + Rust | Substitute a symlink during export and check that no files appear outside the destination. |
| C089 | 288 | export cannot create a new folder through an alias of the source index | Plan | R01 | QA + Rust | Reject a nested output through an alias of the source archive. |
| C090 | 296 | merging files cannot silently replace an unrelated index with different names | Adapt | K12 | Rust export | Refuse an existing unrelated directory even when all planned filenames are unique. |
| C091 | 305 | all eight EXIF orientations export the same pixels as an oriented original | Plan | K12 | Rust export | Compare eight oriented JPEG fixtures against expected upright pixels in the metadata-free output. |
| C092 | 330 | switching archives while exporting cannot substitute a same-name photo | Plan | K12 | Rust export | Start export on A, switch to B with matching names and verify A’s bytes and revision. |
| C093 | 344 | resizing a dropped absolute path treats the photo name as literal | Adapt | K12 | Rust export | Treat percent escapes and pattern symbols in an absolute input name as literal data. |
| C094 | 356 | ribbon resize leaves pattern characters inside a filename alone | Adapt | K12 | Rust export | Export a selected item with brackets and placeholders in its name. Verify exact source identity. |
| C095 | 367 | changing archives after a resize keeps the existing export intact | Adapt | K12 | Rust export | Change session after decoding. Publish only the pinned revision or leave the target untouched. |

### [external-editor.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/external-editor.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C096 | 10 | external editors receive one literal filename per placeholder and no shell | Exclude | — | Desktop QA | Next has no command-template launcher for external editors. |

### [formats.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/formats.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C097 | 9 | a newer or unknown format cannot be silently rewritten as 3.1 | Plan | K10 | Rust compatibility | Reject newer and unknown archive versions without creating or changing any source files. |
| C098 | 17 | legacy image records are sorted by creation time and keep their selection | Exclude | — | Compatibility QA | Legacy image-list ordering predates the supported 3.1 reader. |
| C099 | 26 | the original Gen1 sample converts without dropping records or changing focus | Exclude | — | Compatibility QA | Gen1 conversion is outside the 3.1 import boundary. |
| C100 | 36 | Gen2 numeric ribbons retain their base and selected image | Exclude | — | Compatibility QA | Gen2 numeric ribbon conversion is outside the 3.1 import boundary. |
| C101 | 45 | v3.0 tags, the historical varsion spelling and unversioned image lists load | Exclude | — | Compatibility QA | v3.0, misspelled version fields and unversioned lists require separate migration support. |

### [keyboard.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/keyboard.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C102 | 17 | editing one window leaves default and other window bindings intact | Exclude | — | Desktop QA | Per-window customization of keyboard bindings is outside the current shortcut set. |
| C103 | 27 | reset restores independent nested bindings, even after a second edit | Exclude | — | Desktop QA | No editable binding profiles or nested reset operations are planned. |
| C104 | 42 | switching keyboard targets detaches the old handler and stopping detaches the new one | Adapt | D05 | React input | Switch active views twice. Each shortcut must fire once and only in the active view. |
| C105 | 103 | restarting the slideshow timer never duplicates the click handler | Exclude | — | Desktop QA | Next has no timed slideshow or slideshow click handler. |
| C106 | 113 | window focus resumes an automatic pause only and respects manual pauses | Exclude | — | Desktop QA | Automatic and manual pause states belong to the Classic slideshow. |
| C107 | 131 | a stopped slideshow never resumes from a late focus event | Exclude | — | Desktop QA | Resuming a stopped slideshow is outside the selection workflow. |
| C108 | 141 | macOS Command shortcuts follow the Viewer actions and survive reset | Adapt | D05 | React input | Exercise macOS Command undo and redo with focus both inside and outside text fields. |
| C109 | 154 | native window deactivation pauses once even if Chromium also reports blur | Exclude | — | Desktop QA | Duplicate blur handling for slideshow pausing needs a slideshow feature. |
| C110 | 167 | non-Latin shortcuts use physical keys without remapping a Latin layout | Plan | D05 | React input | Switch between Latin and Cyrillic layouts. Verify shortcuts still move the intended item. |
| C111 | 177 | repeating arrows do not eat a modifier change or a different physical key | Plan | D05 | React input | Hold an arrow, then change Shift or direction. Verify the correct navigation or move action. |

### [merge.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/merge.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C112 | 18 | marks, bookmarks and tags follow the incoming photo after a GID conflict | Plan | K11 | Rust compatibility | Import conflicting GIDs and verify that tags, marks and bookmarks follow their mapped items. |
| C113 | 35 | merging several cards keeps the source indexes reusable | Adapt | Q03 | Data QA | Import independent cards twice. Compare source trees and verify no duplicate item records. |
| C114 | 50 | a hidden conflict changes only the hidden GID in the global order | Plan | K11 | Rust compatibility | Remap a hidden member collision and compare every unaffected position with Classic. |
| C115 | 64 | joining a taller index keeps focus and aligns the base ribbons | Adapt | K11 | Rust compatibility | Compare base and focus for two imported layouts of different ribbon counts independently. |
| C116 | 77 | array joins resolve the same GID separately for each input | Plan | K11 | Rust compatibility | Reuse the same GID in three inputs. Verify three source-qualified mappings. |
| C117 | 90 | a collapsed group and its hidden members can both have conflicts | Plan | K11 | Rust compatibility | Collide both a cover and a hidden member. Check the relationship after remapping. |
| C118 | 108 | a later merge does not reuse an earlier conflict map | Plan | K11 | Rust compatibility | Repeat a conflicting import in a new project and verify its mapping is independent. |
| C119 | 118 | editing a merged view does not change nested records on either incoming photo | Adapt | K02 | Rust model | Edit nested annotations in a copied selection. Verify the original and the other selection remain intact. |

### [metadata.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/metadata.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C120 | 38 | a .xmp sidecar overrides EXIF on the requested image only | Gap | — | Media QA | No precedence rule is defined for lowercase XMP sidecars versus embedded metadata. |
| C121 | 38 | a .XMP sidecar overrides EXIF on the requested image only | Gap | — | Media QA | Uppercase XMP detection on case-sensitive volumes has no planned reader. |
| C122 | 58 | embedded metadata remains usable with the sidecar missing | Gap | — | Media QA | Missing XMP fallback needs a decision on which embedded fields to expose. |
| C123 | 58 | embedded metadata remains usable with the sidecar unreadable | Gap | — | Media QA | Inaccessible XMP fallback and its warning policy lack a target. |
| C124 | 58 | embedded metadata remains usable with the sidecar corrupt | Gap | — | Media QA | Corrupt sidecar handling has no target until the supported metadata set is defined. |
| C125 | 71 | reloading an index while a read is pending leaves the replacement image alone | Adapt | D02 | Tauri + Rust | Reload during a background decode and discard results from the old session. |
| C126 | 80 | an unavailable metadata reader preserves the partial cache for retry | Adapt | D03 | Desktop media | Simulate a failed thumbnail decoder. Keep prior valid entries and allow retry. |
| C127 | 90 | preview updates never move the original marks next to the dialog image | Adapt | D03 | Desktop media | Resolve a preview for a different focused item. Verify marks remain on their original IDs. |
| C128 | 110 | late metadata replies do not redraw a closed dialog or a replacement index | Adapt | D02 | Tauri + Rust | Close the view or switch projects. Late replies cannot update the replacement view. |
| C129 | 138 | the metadata dialog waits for individual background queue results | Adapt | D03 | Desktop media | Complete thumbnail jobs out of order. Resolve each pending card by its own ID. |
| C130 | 157 | both EXIF readers report the orientation written by the packaged version of sharp | Adapt | K08 | Rust import | Decode known orientation tags and compare the resulting geometry with the reference. |
| C131 | 166 | sharp cache completion cannot mark a replacement archive dirty | Adapt | D02 | Tauri + Rust | A cache completion from the previous project must leave the new revision unchanged. |

### [queue.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/queue.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C132 | 8 | a late preview batch starts a fresh queue after the first batch finishes | Plan | D03 | Desktop media | Submit a second thumbnail batch after the first drains and wait for all results. |
| C133 | 23 | failed input preparation reaches the caller without leaving an empty queue | Plan | D03 | Desktop media | Reject preparation for one job. Surface the error and keep worker capacity available. |
| C134 | 32 | empty asynchronous input completes without starting a queue | Plan | D03 | Desktop media | Submit an empty thumbnail list. Finish immediately without scheduling workers. |

### [sort.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/sort.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C135 | 26 | saving a manual edit keeps named sorts and the sort cache across an index round trip | Adapt | K13 | Rust + React | Reopen an edited project and compare the custom display order independently of source order. |
| C136 | 47 | partial saves can write order changes alone, using the default name | Adapt | K13 | Rust + React | Save a display-only change and compare untouched placement and source sequence. |
| C137 | 57 | an older saved order cannot drop new photos or resurrect removed ones | Plan | K13 | Rust + React | Apply saved display order to changed membership. Append new items and omit departed ones. |
| C138 | 74 | full sessions retain collection crop depth, focus, renamed tags and saved orders | Adapt | K13 | Rust + React | Reopen with edited tags and a custom order. Check that the selected view and focus still match. |
| C139 | 106 | group covers, focus and saved sequences survive an independent collection clone | Adapt | K11 | Rust compatibility | Import a collection with group covers and focus. Compare links and order after independent edits. |
| C140 | 127 | only actual moves switch to manual order and undo restores the named sort | Adapt | K13 | Rust + React | Check that a no-op preserves sort state and undo restores the prior display order. |

### [storage.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/storage.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C141 | 37 | a failed index write rejects with the file path and emits no success | Plan | K07 | Rust transactions | Inject a write failure. Surface a safe location and error without acknowledging the revision. |
| C142 | 51 | a failed save keeps edits and the history snapshot until retry succeeds | Plan | K07 | Rust transactions | Retry an uncommitted command by ID and verify exactly one edit and one history entry. |
| C143 | 70 | saving a merged index requires a separate target | Plan | K11 | Rust compatibility | Reject a destination inside either source and require a new project directory. |
| C144 | 91 | a damaged 20260101000000-images.json aborts the entire nested load with its path | Plan | K10 | Rust compatibility | Corrupt the full image map. Report the failing section and path and stop the read. |
| C145 | 91 | a damaged 20260102000000-images-diff.json aborts the entire nested load with its path | Plan | K10 | Rust compatibility | Corrupt the first delta. Refuse to skip ahead to later edits. |
| C146 | 91 | a damaged 20260103000000-images-diff.json aborts the entire nested load with its path | Plan | K10 | Rust compatibility | Corrupt the last delta. Reject the selected revision without returning a partial state. |
| C147 | 110 | open a historical snapshot before the bad delta and replay valid diffs in order | Plan | K10 | Rust compatibility | Select a time before corruption. Compare ordered valid deltas with the JS snapshot. |
| C148 | 121 | history distinguishes legacy saves and millisecond edits in the same second | Plan | K10 | Rust compatibility | Read second and millisecond revisions in the same second. Compare both states. |
| C149 | 147 | empty directories and inaccessible index files cannot replace the active index | Adapt | D07 | Desktop UX | Open an inaccessible or empty archive and retain the current project on failure. |
| C150 | 159 | a later file failing to publish rolls back only this save and permits retry | Adapt | R01 | QA + Rust | Fail the second publication step. Verify the last committed state and a clean retry. |
| C151 | 184 | interrupted publication is reported, and a complete earlier save still opens | Plan | K10 | Rust compatibility | Recognize interrupted publication and allow the user to select an earlier complete snapshot. |
| C152 | 196 | an explicit duplicate timestamp never overwrites an earlier save | Adapt | K07 | Rust transactions | Replay a duplicate command ID and ensure that the earlier revision stays unchanged. |
| C153 | 203 | editing the same section again during a save leaves the later edit dirty | Adapt | K07 | Rust transactions | Submit a second edit during commit. The first acknowledgment cannot confirm the second. |
| C154 | 219 | out-of-order saves in the same millisecond preserve history and latest content | Adapt | K07 | Rust transactions | Complete concurrent writes out of order. Check monotonic revisions and conflict detection. |
| C155 | 247 | a late background index cannot save a stale linked state over a foreground edit | Plan | K07 | Rust transactions | Submit stale background work after an edit and reject its old expected revision. |
| C156 | 263 | orphan image deltas are not silently loaded as a complete index | Plan | K10 | Rust compatibility | Reject a delta chain with no base and name the affected section. |
| C157 | 269 | a late load failure restores the dirty session, including unsaved tags | Adapt | D02 | Tauri + Rust | Resolve a failed background open after the active project was edited. Keep its notes and tags. |
| C158 | 281 | failed recovery preserves both errors and does not retry indefinitely | Adapt | R01 | QA + Rust | Force a failed write and failed restore. Report both causes and bound recovery attempts. |
| C159 | 294 | history and new edits stop at the first partly published revision | Plan | K10 | Rust compatibility | Stop the read at the first incomplete publication and identify the last usable cutoff. |
| C160 | 312 | abandoned staging files alone do not invalidate published edits | Plan | K10 | Rust compatibility | Ignore abandoned staging files when checking a complete published snapshot. |
| C161 | 324 | running out of space during staging keeps the old save and unsaved edits | Plan | R01 | QA + Rust | Simulate ENOSPC during staging. Verify the prior project reopens and a retry is possible. |
| C162 | 351 | a fresh folder scan cannot supersede a saved selection | Adapt | K08 | Rust import | Rescan selected inputs without replacing the existing selection or its focus. |
| C163 | 363 | editing during the first folder save still permits a second save | Adapt | K07 | Rust transactions | Apply a follow-up command after the first commit and reopen at the second revision. |
| C164 | 377 | a clock rollback cannot make an earlier edit look like a successful new save | Adapt | K07 | Rust transactions | Move the clock backward. Compare persisted order by revision independent of wall time. |
| C165 | 393 | old undated snapshots are only read as a fallback for the same section | Plan | K10 | Rust compatibility | Fall back to an undated section only when the chosen revision has no dated base for it. |
| C166 | 401 | a broken section cannot silently drop images or rebuild the edit from filenames | Plan | K10 | Rust compatibility | Fail on a broken required section and never infer a replacement edit from filenames. |
| C167 | 412 | an images-only snapshot does not turn its format version into a photo | Plan | K10 | Rust compatibility | Reject an incomplete structure or report missing sections. Never emit a version field as an item. |
| C168 | 421 | legacy archives survive a full disk save and a second independent load | Adapt | Q03 | Data QA | Import supported 3.1 data and compare two independent offline reopens with the JS state. |
| C169 | 458 | save to the same archive after opening by explicit index directory | Adapt | K10 | Rust compatibility | Read through the explicit index directory. Compare state with the shoot-root read and verify no writes. |
| C170 | 458 | save to the same archive after opening by relative archive path | Adapt | K10 | Rust compatibility | Read through a relative archive path. Resolve the same snapshot with no mutation. |
| C171 | 475 | first save after a relative folder import stays beside the original | Exclude | — | Compatibility QA | Saving beside imported originals conflicts with explicit new-project destinations. |

### [sync.test.js](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/test/sync.test.js)

| ID | Line | Classic test | Status | Task | Owner | Next check or reason |
| --- | ---: | --- | --- | --- | --- | --- |
| C172 | 44 | disconnected card cannot remove images from another root or lose tags | Adapt | Q03 | Data QA | Disconnect a source and reopen the project. Verify every other source and all tags. |
| C173 | 64 | inaccessible files abort removal before other missing files are cleared | Adapt | R01 | QA + Rust | Deny source access and check that records and stored copies remain intact. |
| C174 | 84 | a disconnected mount left as an empty directory is not an empty archive | Adapt | R01 | QA + Rust | Leave an empty mount directory after disconnect. Existing selections must survive. |
| C175 | 95 | a readable directory can still synchronize newly added and missing files | Adapt | K08 | Rust import | Re-import a changed folder. Add new items and report missing sources without pruning decisions. |
| C176 | 108 | repair drops broken references only, preserving live files and their marks | Exclude | — | Storage QA | Automatic destructive repair of broken references is outside explicit import and relinking. |
| C177 | 127 | literal card names containing brackets keep image stats and nested indexes | Plan | K10 | Rust compatibility | Read a card with literal brackets and compare its nested collection paths. |
| C178 | 142 | index-like text in a parent folder cannot truncate the archive or preview path | Plan | K10 | Rust compatibility | Resolve a parent containing index-like text and preserve the full original and preview paths. |
