# Read a Classic 3.1 shoot

The read-only adapter accepts a single shoot directory or its literal
`.ImageGrid` child. It never searches a tree for more shoots. Use the complete
folder with original files. The reader reconstructs each section from its
newest base plus later shallow patches, using the same inclusive date for
collections. Dates have 14 or 17 digits. An undated base is called `root`.

An unfinished save that published any JSON blocks that revision and newer
ones. A staging directory alone is harmless. Choose an earlier revision
explicitly. Broken deltas, unknown versions and inconsistent membership fail
closed. No repair is attempted on the source.

Only regular, decodable JPEG and PNG originals beneath the selected shoot
are eligible. The reader rejects absolute paths, parent traversal and symlinks.
Cached previews and saved base paths are never used as substitutes. Unsupported
sections and missing originals are included in the preview. Limits include
64 MiB of index JSON, 100,000 index entries, 100,000 items per view and the
[media decoder limits](adr/003-storage.md).

## Reference

The oracle is [Viewer/imagegrid/file.js at 1116387f](https://github.com/wotori/ImageGrid/blob/1116387fa0c3623a8c8541f5a830c40f88ec31ab/Viewer/imagegrid/file.js).
In a disposable checkout of that revision with Viewer dependencies installed,
run the following from Next. The example uses synthetic artwork only.

```sh
node tests/classic/s4.cjs "$CLASSIC_VIEWER" > "$TMPDIR/s4-reference.json"
cmp "$TMPDIR/s4-reference.json" tests/fixtures/classic31/expected.json
cargo test --locked --offline -p imagegrid-compat --test reader
```

The script also opens the fixture in the headless Viewer and resolves both
lazy collections. Its storage, formats and collections suites are the reference
for interrupted saves, file shapes and time cutoffs.

## Preview and transfer

Use a fresh destination outside the source. Pick a date returned by the first
command. The example uses the newest fixture revision.

```sh
ig=target/debug/imagegrid-next
shoot="tests/fixtures/classic31/Trip.ImageGrid backup"
"$ig" classic revisions "$shoot"
"$ig" classic preview "$shoot/.ImageGrid" 20261231080000102
"$ig" classic import "$shoot" 20261231080000102 ./trip-next
"$ig" classic source ./trip-next
"$ig" show ./trip-next classic-p1
```

The source command reads the frozen layout, per-image rotation, tag maps
and ID correspondence from Next. Each transfer has new item IDs. Collections
keep their own order, focus and membership as independent selections. Ordinary
new imports join the main sequence. The editable board maps the top and bottom
ribbons to Final and Material, with any middle ribbons in Candidates. A single
ribbon becomes Material. The original ribbon IDs, base, order and group membership
remain in the frozen snapshot. Hidden group members become accessible in
Material. Nested groups fail validation. A mark becomes a `marked` tag and a
bookmark becomes a selection bookmark.

Missing originals leave labeled cards with no substitute file. Restore the
originals in the source and import again into a fresh destination for a complete
copy. The Next relink operation requires a previously verified digest.
Additional fields such as flips and preview maps are reported. Exporting original
bytes preserves the input as stored. Rendered thumbnails, PNG deliveries and
new attachments honor the imported rotation.
