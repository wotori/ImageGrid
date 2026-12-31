"""Generate disposable S1 input directories from synthetic material only."""

import argparse
import hashlib
import json
from pathlib import Path
import struct
import tempfile
import zlib

HERE = Path(__file__).resolve().parent
S1 = HERE.parent / "scenarios" / "S1.json"
SEED = 1729


def chunk(kind, payload):
    crc = zlib.crc32(kind + payload)
    return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", crc)


def poster(ordinal):
    """16 by 16 RGB PNG. The pixel pattern is a pure function of the ordinal."""
    header = struct.pack(">IIBBBBB", 16, 16, 8, 2, 0, 0, 0)
    rows = bytearray()
    for y in range(16):
        rows.append(0)
        for x in range(16):
            rows.extend(((SEED + ordinal * 19) % 256, x * 16, (y * 16 + ordinal) % 256))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(bytes(rows), level=0)) + chunk(b"IEND", b""))


def encode(value):
    return (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")


def generate(root):
    source = S1.read_bytes()
    scenario = json.loads(source)
    expected_ids = [f"{i:02}" for i in range(1, 13)]
    for dataset in ("posters", "interview"):
        if [item["id"] for item in scenario[dataset]["items"]] != expected_ids:
            raise ValueError(f"{dataset} must contain 01 through 12 in order")
    # Exclusive creation protects existing directories, even if they look empty.
    root.mkdir()
    files = {}

    def add(name, data):
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as file:
            file.write(data)
        files[name] = hashlib.sha256(path.read_bytes()).hexdigest()

    interview = scenario["interview"]
    add("transcript/demo.json", encode({
        key: interview[key] for key in ("source", "durationMs", "items")
    }))
    for index in range(1, 13):
        add(f"posters/{index:02}.png", poster(index))
    for index, directory in enumerate(("a", "b"), start=1):
        add(f"edge/{directory}/Один кадр % #.png", poster(index))
    add("edge/cases.json", encode({
        "missing": "missing.png",
        "overlapMs": scenario["overlapTest"],
        "invalidMs": [[-1, 200], [100, 100], [200, 201 + interview["durationMs"]]],
    }))
    result = {
        "seed": SEED,
        "source_sha256": hashlib.sha256(source).hexdigest(),
        "files": files,
    }
    with (root / "manifest.json").open("xb") as file:
        file.write(encode(result))
    return result


def verify():
    expected = json.loads((HERE / "expected.json").read_text(encoding="utf-8"))
    with tempfile.TemporaryDirectory() as tmp:
        first = Path(tmp) / "first"
        second = Path(tmp) / "second"
        if generate(first) != expected or generate(second) != expected:
            raise SystemExit("Fixture manifest changed. Review the input and byte differences.")
        if (first / "manifest.json").read_bytes() != (second / "manifest.json").read_bytes():
            raise SystemExit("Manifest serialization differs")
        try:
            generate(first)
        except FileExistsError:
            pass
        else:
            raise SystemExit("Generator accepted an existing output directory")
        files = expected["files"]
        images = {v for k, v in files.items() if k.startswith("posters/")}
        same_names = {v for k, v in files.items() if k.endswith("/Один кадр % #.png")}
        if (first / "transcript/demo.json").read_bytes() != (HERE / "transcript/demo.json").read_bytes():
            raise SystemExit("CLI transcript fixture no longer matches S1")
        cuts = json.loads((first / "transcript/demo.json").read_text(encoding="utf-8"))
        if len(images) != 12 or len(cuts["items"]) != 12 or len(same_names) != 2:
            raise SystemExit("Incomplete S1 fixtures")
        if (first / "edge/missing.png").exists():
            raise SystemExit("The missing-file case is no longer missing")
    print("S1 fixtures matched twice. 12 distinct PNGs, 12 transcript items and edge cases.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", nargs="?", type=Path, help="new directory to create")
    args = parser.parse_args()
    if args.directory is None:
        verify()
    else:
        generate(args.directory)
