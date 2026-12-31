# Building Next

From the repository root, enter `Next`. Its toolchain file pins the Rust compiler, rustfmt
and Clippy. Use rustup with a native linker on your platform. On macOS use the Xcode command line
tools, on Linux a system C toolchain, and on Windows the MSVC C++ build tools and Windows SDK.
Storage compiles bundled SQLite. Provision the pinned toolchain and run
`cargo fetch --locked` once before testing offline. The standalone core has no default dependencies. Storage enables its optional serde feature.

Use the same commands in a terminal or PowerShell, with one command per line.

```sh
cargo build --workspace --locked --offline
cargo build -p imagegrid-core --locked --offline
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo run --locked --offline -- --help
cargo run --locked --offline -- --version
```

The CLI integration suite must run actual tests. An empty suite in the reserved compatibility package does not establish coverage. Keep the model independent of disk, the
desktop UI and any network transport. Do not introduce production dependencies without approval.

Use synthetic inputs and a fresh temporary directory for file-based tests. For example, create a
`tempfile.TemporaryDirectory()` in Python, pass its path as the working directory to the test process
and clean up only that fixture. Never point tests at a real archive. Scripts use Python 3.9+
with the standard library unless specified. The Classic baseline check needs the pinned Git tag.

Run `python3 contracts/check.py` for the [v1 contract examples](docs/adr/002-contracts.md).
These tests exercise message validation and expected behavior independently of the Rust model.

Run `python3 tests/fixtures/generate.py` to regenerate the synthetic data twice in temporary
directories and compare with the committed SHA-256 manifest. Pass a new directory name to keep
one generated set. Review any intended changes to the golden data separately.
Run `node tests/classic/coverage.mjs` to check the [Classic regression map](docs/qa/coverage.md).
The map includes instructions for repeating the isolated Classic suite against the pinned source.

Run `python3 tests/fixtures/check_paths.py` for fixture path and overwrite regression cases.
Run `python3 tests/check_demo.py` to check every built-in CLI choice against the S1 JSON.
The demo exercises placement and source order. Run `cargo test --locked --offline --test navigation`,
`cargo test --locked --offline --test history` and `cargo test --locked --offline --test schema`
for navigation, in-memory undo/redo and SQLite metadata respectively.

For the [persistent CLI](docs/cli.md), run the storage unit tests as well as integrations.
The crash test launches its own test binary, waits for an explicit barrier, then kills
only that child before or after a SQLite commit.

```sh
cargo test --locked --offline -p imagegrid-media
cargo test --locked --offline -p imagegrid-storage
cargo test --locked --offline -p imagegrid-next --test local_flow
```

See the [K06–K09 verification record](docs/qa/local-workflow.md) for fault cases,
local results and the limits of these checks.

## Desktop

See the [desktop guide](docs/desktop.md). From `apps/desktop`, run `npm ci`,
`npm run typecheck`, `npm test`, `npm run build` and `npm run tauri dev`.
The browser preview needs only `npm run dev`. Use `npm run tauri -- --help` for
native commands. Run Cargo checks separately in `apps/desktop/src-tauri`.
