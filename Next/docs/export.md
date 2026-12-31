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
