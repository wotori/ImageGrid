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
