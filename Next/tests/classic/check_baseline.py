"""Check the read-only Classic baseline from a clone with the pinned tag."""

import hashlib
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
NEXT = HERE.parents[1]


def git(*args):
    return subprocess.check_output(["git", *args], cwd=NEXT.parent, text=True).strip()


def main():
    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))
    revision = baseline["commit"]
    if git("rev-parse", baseline["tag"] + "^{}") != revision:
        raise SystemExit("Classic tag differs from the pinned revision")
    for path in baseline["inputs"]:
        git("cat-file", "-e", revision + ":" + path)
    if git("diff", "--name-only", revision, baseline["branch_point"], "--", "Viewer"):
        raise SystemExit("Unexpected Viewer changes between baseline and branch point")
    for name, digest in baseline["sketch_sha256"].items():
        data = (NEXT / "docs" / "prototypes" / name).read_bytes()
        if hashlib.sha256(data).hexdigest() != digest:
            raise SystemExit(f"Sketch changed: {name}")
    print("Classic baseline and sketch hashes verified")


if __name__ == "__main__":
    main()
