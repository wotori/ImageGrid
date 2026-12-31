# Select an interview from a fresh directory

From the repository root, enter `Next`. Install the [toolchain and compiler](../CONTRIBUTING.md)
and fetch the locked packages once. This POSIX shell example creates a temporary directory.
Keep its path to inspect the project. Every invocation below runs in a new process.

```sh
cargo fetch --locked
cargo build --locked --offline
ig="$PWD/target/debug/imagegrid-next"
sample="$PWD/tests/fixtures/transcript/demo.json"
work=$(mktemp -d)
cd "$work"
"$ig" --json project create city city "City on film"
"$ig" import city first "$sample"
"$ig" items city
"$ig" selection create city teaser "Trailer"
"$ig" selection create city film "Feature"
"$ig" move city teaser final 02 09
"$ig" move city teaser candidates 06
"$ig" focus city teaser 06
"$ig" --id promote --revision 5 move city teaser final 06
"$ig" neighbors city teaser 06
"$ig" show city teaser
"$ig" focus city film
"$ig" selection list city
"$ig" show city film
"$ig" undo city teaser
"$ig" show city teaser
"$ig" redo city teaser
"$ig" show city teaser
"$ig" verify city
```

The [sample](../tests/fixtures/transcript/demo.json) creates 12 cards from one source.
Card 06 spans [26000,32000) ms. After promotion its neighbors are

```json
{"revision":6,"selection":"teaser","item":"06","source":["05","07"],"ribbon":["02","09"]}
```

The film still has all 12 cards in material. Undo restores 06 to candidates and leaves
02 and 09 in final. Redo restores 02, 06, 09. The original source order never changes.

## Private annotations and presentation

After the interview example, try these edits on the teaser.

```sh
"$ig" annotate city teaser 06 '{"tags":["pause"],"bookmarked":true,"comment":"Hold","reference":"Still 4"}'
"$ig" filter city teaser pause
"$ig" order city teaser final 09 02 06
"$ig" show city teaser
"$ig" export city teaser final ordered --presentation
```

Annotate replaces the private fields on one item in one selection. An empty
object clears them. Filter uses an exact tag and never changes membership.
Order requires every current member exactly once. Subsequent arrivals append.
Show returns private annotations, source-ordered ribbons and presentation
order. Delivery uses source order by default. Both edits support undo, redo
and the same retry prefix as move.

## Command reference

Use `imagegrid-next --help` for syntax. Persistent commands print one JSON value on stdout.
Use `--json project ...` for structured metadata results. Plain `project`, `demo` and
`review` retain their human-readable output. The last two use a separate in-memory example.

| Action | Behavior |
| --- | --- |
| `project create DIR ID TITLE` | Require an unused directory, start at revision zero |
| `project info DIR`, `project rename DIR REV TITLE` | Inspect metadata or edit the title at the expected revision |
| `import DIR OP_ID PATH...` | Add JPEG, PNG and UTF-8 transcript files or folders in order. Return the added IDs and skipped file count |
| `items DIR` | Read titles, text, dimensions, intervals and source IDs in original order |
| `selection create DIR ID [NAME]` | Start a new independent selection with all cards in material |
| `selection list DIR`, `focus DIR SELECTION [ITEM]` | Inspect saved selections, switch to one or set its focus without editing history |
| `move DIR SELECTION RIBBON ID...` | Move a group into material, candidates or final as a single undo step |
| `show DIR SELECTION` | Return ordered membership, base ribbon, revision and focus |
| `neighbors DIR SELECTION ITEM` | Return previous and next in each order. A missing neighbor is null |
| `undo DIR SELECTION`, `redo DIR SELECTION` | Change only one selection. An empty stack returns an empty affected list |
| `verify DIR` | Check SQLite integrity and foreign keys, hash every referenced original and report unreferenced files. No deletion |

### Import and recovery

For example, run `"$ig" import city shoot1 "/path to photos"` in the same shell.
Select a folder containing material only. Every JSON file in it must be a transcript.
The [storage notes](adr/003-storage.md) explain file limits, ID collisions, skipped paths,
hard links, journal recovery and verified backups before schema upgrades. Inputs stay
local. Once imported, disconnecting the original directory does not affect review.

Supply a stable, project-unique ID and the original revision for edits that may need retry.
Repeat the exact `--id ... --revision ... move|annotate|order|undo|redo ...` request after losing its
response. An exact retry returns the saved receipt with `replayed: true`, even if a later
edit changed the project. Read the current view separately. Without this prefix the CLI
chooses a fresh ID and reads the current revision. Never retry an unkeyed undo blindly.
Import IDs have a separate namespace and require the same ordered sources for replay.

### Exit status

JSON commands write errors to stderr and keep stdout empty on failure.

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | Filesystem, database, schema, integrity or recovery error |
| 2 | Invalid syntax or input |
| 3 | Revision conflict or ID reused with different content |
| 4 | Unknown selection, ribbon or item |
| 5 | File or transcript rejected. Inspect the issues array |

On a failed import no new cards are committed. A verified file can remain in staging
or in the unreferenced inventory. Preserve these files while investigating.

See [delivery and private copies](export.md) for the export and portable commands.

## Visual project history

`history DIR ITEM DEST` writes a private, read-only snapshot and a readable
account of the selected item's ancestry. `restore-history ARCHIVE DEST` checks
the snapshot and creates a project at an unused path. See [exports](export.md).
