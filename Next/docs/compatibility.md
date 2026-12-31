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
