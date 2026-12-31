# ImageGrid Next

An experiment in selecting material for different purposes while preserving its original context.
A line from an interview can belong in the teaser and remain undecided in the film.
A rejected poster can still be the source of the final palette.

The [roadmap](TODO.md) tracks the work. Start with the [acceptance scenarios](docs/scenarios.md)
and [project boundaries](docs/adr/001-boundaries.md).

## Explore the interaction

Open the two standalone HTML sketches locally in a browser. They use synthetic material and Russian sample text.

- [Selection](docs/prototypes/ImageGrid-Next.html) — move item 06 up with Shift + ↑, then switch selections.
- [Visual project](docs/prototypes/ImageGrid-Visual-Project.html) — branch a poster design from a previous choice and inspect the prompt.

These sketches illustrate interactions. Their demo exports are separate from the future project format.
The existing [Viewer](../Viewer/) remains independent of this experiment.

## Build the experiment

From this directory, run `cargo run --locked --offline -- --help` with the pinned Rust
toolchain installed. See [build and test instructions](CONTRIBUTING.md).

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

The CLI uses the Rust core on a built-in dataset. It never opens an archive or calls a provider.
State is in memory for one invocation. Storage, project import and the desktop client are still pending.
