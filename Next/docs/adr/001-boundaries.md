# 001 · Separate the experiment from Classic

**Scope** — F01, initial local implementation. [Decision record](../decisions.md)

All new components live under `Next/`. Keep its build, lockfile, generated files and documentation
inside this directory. The regular Viewer build and Archive scripts do not depend on Next.
Use the fork's pinned Classic revision for behavioral comparisons. The additional commit at the
branch point only changes the top-level changelog. Future Classic commits do not silently change the oracle.

The reusable model owns identity, order and selection state. Storage, compatibility readers and
clients are separate consumers. The [desktop bridge](../../contracts/v1/desktop/) exchanges typed commands and bounded
views. The CLI must be able to exercise the model offline.

## Baseline and permissions

[Baseline manifest](../../tests/classic/baseline.json) records the exact commits, Classic input
paths and SHA-256 digests of the local interaction sketches. Compare against Git objects or
an isolated checkout. Never use a user's photo directory for compatibility or recovery tests.
The sketches and local scenarios use synthetic artwork and dialogue. No photographer's archive
or service credentials are required.

Classic Viewer is covered by its [existing license](../../../Viewer/LICENSE).
Retain its human attribution and license notices when redistributing covered material.
No Viewer code, fonts or third-party assets are vendored into this experiment.

From the repository root, verify the baseline with
`git rev-parse 'v4.0.16a^{}'` and `python3 Next/tests/classic/check_baseline.py`.
