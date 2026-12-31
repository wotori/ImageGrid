# ImageGrid Next

An experiment in selecting material for different purposes while preserving its original context.
A line from an interview can belong in the teaser and remain undecided in the film.
A rejected poster can still be the source of the final palette.

The [roadmap](TODO.md) tracks the work. Start with the [acceptance scenarios](docs/scenarios.md)
and [project boundaries](docs/adr/001-boundaries.md).

## Compare the finalists on a canvas

A2 has the right silhouette. A1 has the better palette. Put both on the
canvas, pin a note beside them and jump back to A2 in the Final ribbon.
Changing the layout leaves your ranking and the originals alone.

![Two lighthouse posters and an art direction note on a selection canvas](docs/qa/canvas.png)

Open a local project and choose **Холст**. Each selection has its own layout.
[Try the controls](docs/desktop.md#selection-canvas) or [review the tests and limits](docs/qa/Canvas.md).

## Follow a poster back to its sources

![The final poster beside its palette reference, with both prompts](docs/qa/m2-history.png)

C1 made the final selection. Its warm palette came from A2 and its composition
from B3. Both began with image 07. A2 can leave the shortlist without losing
its place in that story.

Open a local desktop project and choose **Визуальный проект**. Write a brief,
choose references and review the exact request. Branch from a source, compare
versions, then [export](docs/export.md) the final or keep a private history.
The offline simulator returns four fixed sample designs. No prompt or image
leaves the device and no account is needed.

[Try it locally](docs/desktop.md#visual-projects) · [M2 acceptance and limits](docs/qa/M2.md)

## Start selecting before the series finishes

![Two usable posters, a declined job and a held charge in the simulator](docs/qa/m4-queue.png)

A2 is already in Final. The third job was declined and the fourth lost its
reply. You can compare the first two posters now. Check the last job later
without requesting a second generation. A late arrival leaves your selection
and focus in place.

Choose **Визуальный проект → Смета и очередь**. The [guided exercise](docs/desktop.md#estimate-and-queue)
uses a local simulator and a budget of test credits. Inspect exactly which
images would go out before requesting a quote. Reserve it separately and
watch each result arrive. [Test evidence and limitations](docs/qa/M4-mock.md).

## Bring an archive into a new project

![A date and a transfer summary before copying a Classic shoot](docs/qa/m3-classic.png)

Choose **Импорт Classic…** and select a [Classic 3.1 shoot](docs/compatibility.md).
Pick a revision, review missing originals and choose a separate destination.
Each collection keeps its membership, order and focus in the new project.

The **Higgsfield…** button opens a local practice catalog. One poster belongs
to two folders. Selecting both gives it one card and two source links. You
can move it to Final, add a note and import it again without losing that choice.
[See the offline walkthrough](docs/qa/M3.md). [Cloud access](docs/generation/higgsfield.md)
is disabled.

## Open the workspace

![Offline examples in the browser client](docs/qa/start-screen.png)

Start with the [desktop guide](docs/desktop.md). Choose **Город на плёнке**, select
line 06 and move it to **Финал**. Switch to **Фильм**. The line stays in the original
material there. Return to the teaser and undo the edit. The second sample explores
the same interaction with posters.

The browser preview above uses synthetic examples. The native window also offers
**Новый проект** and **Открыть проект…**. Import JPEG, PNG or a JSON transcript and
review the file counts before committing. Local project edits survive closing the
window. Press Shift+Up to promote an item, F2 to isolate its ribbon and Escape
to return. Add tags or save a presentation order without losing the source context.
Use **Экспорт…** or the [CLI](docs/export.md) to deliver a final selection or
make a private project copy.

[See the M1 results and remaining platform checks](docs/qa/M1.md).

![Selecting an interview in three ribbons](docs/qa/m1-board.png)

## Explore the interaction

Open the two standalone HTML sketches locally in a browser. They use synthetic material and Russian sample text.

- [Selection](docs/prototypes/ImageGrid-Next.html) — move item 06 up with Shift + ↑, then switch selections.
- [Visual project](docs/prototypes/ImageGrid-Visual-Project.html) — branch a poster design from a previous choice and inspect the prompt.

These sketches illustrate interactions. Their demo exports are separate from the future project format.
The existing [Viewer](../Viewer/) remains independent of this experiment.

## Build the experiment

From this directory, run `cargo fetch --locked` once with the pinned toolchain installed.
Use `cargo run --locked --offline -- --help` for the available commands. See [build and test instructions](CONTRIBUTING.md).

## Try a persistent selection

[Import the sample interview and make two cuts](docs/cli.md) using separate CLI
processes. Check source neighbors, switch to the film, undo a teaser edit and restart.
Local projects can also import JPEG and PNG files. The Rust engine keeps the originals
and the selection history in the project directory.

## Try a selection

```sh
cargo run --locked --offline -- demo
cargo run --locked --offline -- demo 05
```

The first command promotes 06 to the final ribbon. The second runs a fresh demonstration
with 05. Choose any ID from 01 through 12 to see both the transcript and poster examples.

```text
Interview [26000, 32000) ms
  teaser final: [02, 09] -> [02, 06, 09]
  06: candidates -> final
  film: 06 remains in material
  source: 05 < 06 > 07
Posters
  print final: [04, 10] -> [04, 06, 10]
  06: candidates -> final
  screen: 06 remains in final
  source: 05 < 06 > 07
```

The demo uses the Rust core on a built-in dataset. It never opens an archive or calls a provider.
Demo state lasts one invocation.

## Edit the interview in a terminal

```sh
cargo run --locked --offline -- review
cargo run --locked --offline -- review up next prev right film mark teaser undo redo
```

With no actions, type commands at the prompt. With actions, the command prints each state and exits.
The brackets mark the current item. The star marks a bookmark. Start at 06, pause at the first
full sentence and decide whether to promote it. The original sequence stays intact.

| Action | Result |
| --- | --- |
| `up`, `down` | Promote or demote the current item |
| `next`, `prev` | Move along the current ribbon |
| `right`, `left` | Visit adjacent transcript items in source order |
| `01` through `12` | Focus a specific item |
| `film`, `teaser` | Switch to the other selection with its own focus and history |
| `mark`, `undo`, `redo` | Toggle a bookmark or reverse/repeat the last local edit |
| `quit` | End the in-memory session |

After promoting 06, `next` goes to 09. Return with `prev` and use `right` to see 07.
The film keeps 06 in its original ribbon. This exercise runs entirely in memory.

## Create a local project

Use a fresh directory name. Run each command separately from `Next/`.

```sh
cargo run --locked --offline -- project create ./city-demo city "City"
cargo run --locked --offline -- project info ./city-demo
cargo run --locked --offline -- project rename ./city-demo 0 "City on film"
cargo run --locked --offline -- project info ./city-demo
```

The stable ID is `city`. The first edit changes the revision from 0 to 1. Reusing the
old revision for a different title returns exit code 3 and preserves the last edit.
Exit code 2 means invalid syntax. Other project errors return 1.

Use the [local commands](docs/cli.md) to save selections and undo history. `info` is read-only. Opening an older Next project
for editing can perform a [verified schema upgrade](docs/adr/003-storage.md).
