# Deliver a ribbon or move a private project

Start with the [local interview](cli.md). Use a new destination name in an existing
local directory outside the project. Both commands pin a single database revision
and return their manifest as JSON. Files are verified in a temporary directory on
the target volume. Only an exclusive directory move publishes the result. A busy
target, a missing original or a failed copy aborts publication. A crash may leave
an abandoned `.ig-export-*` directory. Inspect before removing anything.

## Share a cut

```sh
"$ig" export city teaser final screening
```

Add `--list` for JSON only, including the IDs and positions of photos without
their bytes. This still checks the originals. Add `--presentation` to use the
saved order instead of the default source order. The position field always
refers to the source. These modes are also in the [desktop dialog](desktop.md).

Open `screening/manifest.json`. IDs, one-based source positions and half-open time
intervals identify just the selected lines. Their titles and text are inline. No full
interview, original filenames, tags, comments or generation data accompany the cut.
Review the selected content itself before sharing. Photos receive numbered relative
filenames, orientation correction, a fresh PNG encoding and a SHA-256 digest.
Only append `--originals` if you intend to disclose the original photo files and
their embedded metadata. That switch never includes the rest of a transcript.

Canvas layouts, notes and group membership stay out of public image deliveries.
Both forms of private project copy include these records as of schema 11.
Treat a private copy as sensitive even if the public selection is safe to share.

## Continue on another computer

```sh
"$ig" portable city city-copy
"$ig" verify city-copy
"$ig" show city-copy teaser
```

This private folder is already a restored Next instance. It gets a fresh ID at
creation. The manifest records its parent ID, schema, revision and initial hashes.
After editing, the live database naturally diverges from its initial hash. Use
`verify` to check the current database and objects. To start another independent
instance, run `portable` again, with another unused destination.

The copy includes **all originals, annotations, history and selections**, including
private material embedded in user content. The importer stores no absolute input
paths. Only the current local schema's domain tables and referenced files transfer.
External files, caches, unknown tables, SQLite free pages, credentials and live jobs
have no place in this copy. Old command receipts retain their original scope.
Choose a new command ID for a new edit. No network activity occurs on opening.
Use a trusted destination on a local filesystem supporting hard links and atomic
directory moves. Avoid replacing or moving a project directory during a copy.

## Archive the history of a visual project

Select the work whose ancestry you want to read and choose **Экспорт… → История проекта**.
Keep this folder private. It includes every selection, original, note and rejected
variant. Read `history.txt` from the chosen work back to its references and briefs.
`history.json` contains drafts, exact requests, ordered references and simulator
events. The archive also includes the local selection undo and redo stacks.
Local demo series cost zero. For queued simulations the optional
`simulatedBudget` section holds the approved estimate and each variant’s
confirmed cost or outstanding reservation. An unknown seed stays unknown.
Copies retain this accounting as history only. Transfer tickets and pending
price offers remain in memory and cannot be restored.

```sh
"$ig" history harbor "$item" harbor-history
"$ig" restore-history harbor-history harbor-restored
"$ig" verify harbor-restored
```

On the home screen use **Восстановить историю…**, choose the archive, then choose
a parent for a fresh project. The archive itself has no live project database.
Sealed schema 8–11 catalogs require matching reports, object hashes, graph and
selection constraints. Older copies migrate in an isolated folder. All jobs from either type of private copy
are historical, even if a slot was still waiting for its receipt. Branch from
an image to start a new draft. Reconnect any missing originals before archiving.

Use a trusted archive. Its checksums detect damage and provide no sender
authentication. The app stores no provider credentials and rejects common pasted
bearer headers and signed-link parameters in text fields. Arbitrary user content,
including the bytes and metadata of originals, may still be sensitive.
