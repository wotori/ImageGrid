"""Independent, read-only S2 checks against the test's three SQLite snapshots."""
import hashlib
import json
from pathlib import Path
import sqlite3
import sys
from contextlib import closing

TESTS = Path(__file__).resolve().parents[2]
spec = json.loads((TESTS / "scenarios/S2.json").read_text(encoding="utf-8"))
golden = json.loads((TESTS / "golden/s2/expected.json").read_text(encoding="utf-8"))


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inspect(path, archived):
    with closing(sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
        project, = db.execute("SELECT id FROM project").fetchone()
        rows = list(db.execute("""
            SELECT d.title,q.item_id,o.digest FROM sequence_items q
            JOIN item_details d USING(item_id)
            JOIN items i ON i.id=q.item_id JOIN originals o USING(source_id)
            ORDER BY q.ordinal"""))
        assert len(rows) == spec["expected"]["totalItems"]
        assert [title for title, _, _ in rows] == [
            f"{i:02}.png" for i in range(1, 13)
        ] + [label for run in spec["runs"] for label in run["expectedSlots"]]
        ids = {title.removesuffix(".png"): item for title, item, _ in rows}
        assert len(set(ids.values())) == len(rows)
        digests = {h for _, _, h in rows}
        assert len(digests) == golden["objects"]
        for h in digests:
            assert len(h) == 64 and all(c in "0123456789abcdef" for c in h)
            assert digest(path.parent / "objects" / h) == h
        assert list(db.execute("SELECT selection_id,item_id FROM placements WHERE ribbon_id='final'")) == [
            (spec["expected"]["outputSelection"], ids["C1"])
        ]
        note, = db.execute("SELECT value FROM annotations WHERE selection_id='working' AND item_id=?",
                           (ids["A2"],)).fetchone()
        assert json.loads(note)["reference"] == golden["annotation"]
        runs = list(db.execute("SELECT id,historical,snapshot FROM runs ORDER BY seq"))
        assert len(runs) == len(spec["runs"])
        edges = 0
        for (rid, frozen, snapshot), run in zip(runs, spec["runs"]):
            assert frozen == archived
            snap = json.loads(snapshot)
            assert snap["request"]["prompt"].encode() == run["prompt"].encode()
            assert snap["scope"]["provider"] == "mock"
            parents = list(db.execute("SELECT item,role FROM run_refs WHERE run=? ORDER BY position", (rid,)))
            assert parents == [(ids[r["item"]], r["role"]) for r in run["refs"]]
            events = list(db.execute("SELECT number,state FROM run_events WHERE run=? ORDER BY seq", (rid,)))
            assert [n for n, state in events if state == "ready"] == list(dict.fromkeys(run["arrival"]))
            slots = list(db.execute("SELECT number,item,attempt,ordinal,actual FROM slots WHERE run=? ORDER BY number", (rid,)))
            assert len(slots) == run["parameters"]["count"]
            edges += len(slots) * len(parents)
            for n, item, attempt, pos, actual in slots:
                assert [s for index, s in events if index == n] == golden["slotEvents"]
                assert attempt == 1 and json.loads(actual)["credits"] == 0
                assert item == ids[run["expectedSlots"][n-1]]
                assert rows[pos][1:] == (item, golden["slotDigests"][n-1])
        assert edges == 10
        return project, rows, [snapshot for _, _, snapshot in runs]


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Enable assertions before running acceptance tests")
    root = Path(sys.argv[1])
    live = inspect(root / "project/project.sqlite3", False)
    archive = inspect(root / "ImageGrid History/catalog.ig", True)
    restored = inspect(root / "restored/project.sqlite3", True)
    assert len({live[0], archive[0], restored[0]}) == 3
    assert live[1:] == archive[1:] == restored[1:]
    final = root / "ImageGrid Final"
    assert digest(final / "frame-000021.png") == golden["slotDigests"][0]
    print("S2 matched 3 independent IDs, 21 cards, 10 edges, 9 results and 16 original hashes.")
