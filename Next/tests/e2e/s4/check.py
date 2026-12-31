"""Independent S4 verification. Read the database only after the native bridge exits."""
import hashlib
import json
from pathlib import Path
import sqlite3
import sys

FIXTURES = Path(__file__).resolve().parents[2] / "fixtures"
CLASSIC = FIXTURES / "classic31"
SOURCE = CLASSIC / "Trip.ImageGrid backup"


def digest(path):
    assert path.is_file() and not path.is_symlink()
    return hashlib.sha256(path.read_bytes()).hexdigest()


def tree(path):
    return {p.relative_to(path): None if p.is_dir() else digest(p)
            for p in path.rglob("*")}


def check(root):
    assert tree(root / "offline") == tree(SOURCE)
    project = root / "project"
    path = (project / "project.sqlite3").resolve()
    db = sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)
    query = db.execute
    assert query("PRAGMA integrity_check").fetchall() == [("ok",)]
    assert not query("PRAGMA foreign_key_check").fetchall()
    raw, = query("SELECT snapshot FROM classic_import").fetchone()
    record = json.loads(raw)
    ids = record["ids"]
    assert len(set(ids.values())) == len(ids) == 5
    source = record["source"]
    date = "20261231080000102"
    expected = json.loads((CLASSIC / "expected.json").read_bytes())[date]
    assert source["date"] == date and not source["missing"]
    tags = dict(expected["tags"], marked=expected["marked"], bookmark=expected["bookmarks"])
    assert source["tags"]["main"] == tags
    for key, layout in expected["views"].items():
        assert source["views"][key] == dict({"groups": {}}, **layout)
        selection = record["selections"][key]
        actual = [r[0] for r in query(
            "SELECT item_id FROM sequence_items WHERE sequence_id=? ORDER BY ordinal",
            (selection,))]
        order = [ids[g] for g in layout["order"]]
        assert actual[:5] == order
        if key != "main":
            assert actual == order
        for gid in layout["order"]:
            row = query("SELECT value FROM annotations WHERE selection_id=? AND item_id=?",
                        (selection, ids[gid])).fetchone()
            note = json.loads(row[0]) if row else {}
            wanted = {k for k, members in tags.items() if gid in members}
            assert note.get("bookmarked", False) == ("bookmark" in wanted)
            assert set(note.get("tags", [])) == wanted - {"bookmark"}
    for gid, item in ids.items():
        rotation = expected["images"][gid].get("orientation")
        assert query("SELECT rotation FROM classic_images WHERE item=? AND gid=?",
                     (item, gid)).fetchone() == (rotation,)
        assert source["images"][gid]["digest"] == digest(SOURCE / (gid + ".png"))

    fixture = json.loads((FIXTURES / "generation/import/pages.json").read_bytes())
    placements = {(r["placement"], r["result"], r["folder"])
                  for page in fixture["pages"].values() for r in page["rows"]}
    assert len(placements) == 23
    assert set(query("SELECT placement,result,folder FROM external_placements "
                     "WHERE provider='higgsfield-demo' AND workspace='Exhibition' "
                     "AND project='Harbor'")) == placements
    works = {key: (item, json.loads(data)) for key, item, data in
             query("SELECT result,item,details FROM external_works")}
    assert len(works) == 22 and len(set(v[0] for v in works.values())) == 22
    assert set(works) == set(fixture["works"])
    for key, (_, details) in works.items():
        assert details == {k: v for k, v in fixture["works"][key].items() if k != "slot"}
    assert [key for key, (_, d) in works.items() if d["prompt"] is None] == ["r04"]
    item = works["r04"][0]
    assert query("SELECT focus_id FROM selections WHERE id='main'").fetchone() == (item,)
    assert query("SELECT ribbon_id FROM placements WHERE selection_id='main' AND item_id=?",
                 (item,)).fetchone() == ("final",)
    note = json.loads(query("SELECT value FROM annotations WHERE item_id=?", (item,)).fetchone()[0])
    assert note["tags"] == ["pick"] and note["comment"] == "Keep this light"
    assert query("SELECT count(*) FROM items").fetchone() == (27,)
    assert query("SELECT count(*) FROM imports").fetchone() == (1,)
    hashes = list(query("SELECT digest FROM originals"))
    assert len(hashes) == 27
    for (sha,) in hashes:
        assert digest(project / "objects" / sha) == sha
    db.close()
    print("S4 verified 3 views, 27 originals, p01–p23, r01–r22, one unavailable prompt and one import receipt.")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
