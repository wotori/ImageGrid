"""Offline cross-client S1. Each native and CLI action starts a fresh process."""

import argparse
import difflib
import hashlib
import json
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
TAURI = ROOT / "apps/desktop/src-tauri"
RIBBONS = ["material", "candidates", "final"]
SCENARIO = json.loads((ROOT / "tests/scenarios/S1.json").read_text(encoding="utf-8"))
GOLDEN = ROOT / "tests/golden/s1"


def build(root, *args):
    log = subprocess.check_output(
        ["cargo", "build", "--locked", "--offline", "--message-format=json", *args],
        cwd=root, text=True)
    return Path(next(m["executable"] for m in map(json.loads, log.splitlines())
                     if m.get("executable")))


def compare(label, expected, actual):
    if actual != expected:
        def lines(v):
            return json.dumps(v, indent=2, sort_keys=True).splitlines()
        diff = difflib.unified_diff(lines(expected), lines(actual), "golden", label, lineterm="")
        raise SystemExit("\n".join(diff))


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


class Client:
    def __init__(self, tool, desktop, folder):
        self.tool, self.desktop, self.project = tool, desktop, folder
        self.names = {}

    def call(self, cmd, *args, fail=False):
        if self.desktop:
            words = [self.project, cmd, *args]
        else:
            words = ["--json", *cmd.split(), self.project, *args]
        result = subprocess.run([self.tool, *words], capture_output=True)
        if fail:
            error = result.stderr.decode("utf-8")
            if cmd == "import":
                expected = "broken.json" if self.desktop else "import_failed"
            else:
                expected = "сохранить проект" if self.desktop else "ConstraintViolation"
            if result.returncode == 0 or result.stdout or expected not in error:
                raise SystemExit(f"Expected {expected!r} from {cmd}, got {error!r}")
            return
        if result.returncode:
            raise SystemExit(result.stderr.decode("utf-8"))
        return json.loads(result.stdout)

    def request(self, sel, action, fail=False):
        payload = {"offset": 0, "selection": sel, "action": action}
        return self.call("request", json.dumps(payload), fail=fail)

    def import_file(self, path, fail=False):
        args = [path] if self.desktop else ["invalid" if fail else "first", path]
        self.call("import", *args, fail=fail)

    def snapshot(self):
        if self.desktop:
            result = self.call("snapshot")
            active, views = result["active"], result["views"]
        else:
            selections = self.call("selection list")["selections"]
            active = next(s["id"] for s in selections if s["active"])
            views = {s["id"]: self.call("show", s["id"]) for s in selections}
        self.rev = views[active]["revision"]
        state = {"active": active, "revision": self.rev}
        for sel, view in views.items():
            if self.desktop:
                lanes = {r["ribbon"]: r["ids"] for r in view["board"]["lanes"]}
            else:
                lanes = view["ribbons"]
            state[sel] = [self.names[view["focus"]]] + [
                " ".join(self.names[i] for i in lanes[k]) for k in RIBBONS]
        return state

    def focus(self, sel, pos):
        item = self.ids[pos - 1]
        if self.desktop:
            self.request(sel, dict(op="focus", revision=self.rev, item=item))
        else:
            self.call("focus", sel, item)

    def edit(self, sel, token, op, pos=6, ribbon=2, revision=None, fail=False):
        rev = self.rev if revision is None else revision
        item = self.ids[pos - 1]
        if self.desktop:
            edit = {"op": op}
            if op == "move":
                edit.update(item=item, target=RIBBONS[ribbon])
            reply = self.request(sel, dict(op="edit", id=token, revision=rev, edit=edit), fail)
        else:
            args = [RIBBONS[ribbon], item] if op == "move" else []
            reply = self.call(f"--id {token} --revision {rev} {op}", sel, *args, fail=fail)
        if not fail:
            self.rev = reply["revision"] if self.desktop else reply["receipt"]["revision"]
            return reply["replayed"]

    def seed(self, data, path):
        if self.desktop:
            self.call("create")
        else:
            self.call("project create", "city", "Sample")
            self.call("selection create", "main")
        self.import_file(path)
        if self.desktop:
            cards = self.call("snapshot")["views"]["main"]["cards"]
        else:
            cards = self.call("items")["items"]
        self.ids = [c["id"] for c in cards]
        self.names = {i: f"{n:02}" for n, i in enumerate(self.ids, 1)}
        compare("sequence length", 12, len(self.names))
        main, other = data["selections"]
        if self.desktop:
            self.request("main", dict(op="create_selection", revision=2, id=other, name=other))
        else:
            self.call("selection create", other)
        self.rev = 3
        for key, sel in [(main, "main"), (other, other)]:
            for n, dest in enumerate(data["selections"][key], 1):
                if dest:
                    self.edit(sel, f"seed-{sel}-{n}", "move", n, dest)
        self.focus(other, 3)
        self.focus("main", 6)
        return other

    def exercise(self, data, path, invalid):
        other = self.seed(data, path)
        states = {"initial": self.snapshot()}
        self.import_file(invalid, fail=True)
        states["bad-input"] = self.snapshot()
        rev = self.rev
        compare("first delivery", False, self.edit("main", "promote", "move"))
        states["promote"] = self.snapshot()
        compare("receipt", True, self.edit("main", "promote", "move", revision=rev))
        states["replay"] = self.snapshot()
        self.focus(other, 3)
        states["switch"] = self.snapshot()
        self.focus("main", 6)
        self.edit("main", "back", "undo")
        states["undo"] = self.snapshot()
        self.edit("main", "again", "redo")
        states["redo"] = self.snapshot()
        if self.desktop:
            neighbors = self.call("snapshot")["views"]["main"]["board"]["source"]
        else:
            neighbors = self.call("neighbors", "main", self.ids[5])["source"]
        compare("source", data["expected"]["neighbors"], [self.names[i] for i in neighbors])
        out = self.project.with_name(self.project.name + "-delivery")
        self.call("export", *([out] if self.desktop else ["main", "final", out]))
        manifest = json.loads((out / "manifest.json").read_bytes())
        compare("export", data["expected"]["final"], [self.names[i["id"]] for i in manifest["items"]])
        # Inject a write refusal only in an expendable copy, with both clients closed.
        fault = self.project.with_name(self.project.name + "-fault")
        self.project = shutil.copytree(self.project, fault)
        db = sqlite3.connect(self.project / "project.sqlite3")
        try:
            db.execute("CREATE TRIGGER refuse BEFORE INSERT ON selection_history "
                       "BEGIN SELECT RAISE(ABORT,'Write refused'); END")
        finally:
            db.close()
        self.edit("main", "refused", "move", pos=6, ribbon=0, fail=True)
        states["write-refused"] = self.snapshot()
        return states, {p.name: digest(p) for p in out.iterdir()}


def run(root):
    inputs = root / "inputs"
    subprocess.run(["python3", ROOT / "tests/fixtures/generate.py", inputs], check=True)
    invalid = inputs / "broken.json"
    invalid.write_bytes(b'{"items":[')

    def sources():
        return {p.relative_to(inputs): digest(p) for p in inputs.rglob("*") if p.is_file()}

    before = sources()
    cli = build(ROOT, "--bin", "imagegrid-next")
    desktop = build(TAURI, "--example", "s1_probe")
    count = 0
    for name, folder in [("interview", "transcript"), ("posters", "posters")]:
        expected = json.loads((GOLDEN / (name + ".json")).read_bytes())
        if not expected:
            raise SystemExit("Empty S1 fixture")
        outputs = []
        for native, binary in [(False, cli), (True, desktop)]:
            label = name + ("-desktop" if native else "-cli")
            states, files = Client(binary, native, root / label).exercise(
                SCENARIO[name], inputs / folder, invalid)
            compare(label, expected, states)
            compare("input hashes", before, sources())
            compare("stored originals", sorted(
                digest(p) for p in (inputs / folder).iterdir() if p.is_file()),
                sorted(digest(p) for p in (root / label / "objects").iterdir() if p.is_file()))
            outputs.append(files)
            count += len(states)
            print(label, len(states), "snapshots matched")
        compare(name + " delivery hashes", *outputs)
    if count != 32:
        raise SystemExit(f"Expected 32 snapshots, got {count}")
    print("S1 passed. All input and delivery hashes matched.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--keep", type=Path, help="retain the two profiles in a new directory")
    args = parser.parse_args()
    if args.keep:
        args.keep.mkdir()
        run(args.keep.resolve())
    else:
        with tempfile.TemporaryDirectory() as work:
            run(Path(work))
