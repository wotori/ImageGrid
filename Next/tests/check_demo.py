"""Cross-check every built-in CLI choice against the canonical S1 input."""
import json
from pathlib import Path
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[1]
CASE = json.loads((ROOT / "tests/scenarios/S1.json").read_text(encoding="utf-8"))
LEVELS = ("material", "candidates", "final")


def expected_rows(case, primary, secondary, index):
    ids = [row["id"] for row in case["items"]]
    levels = case["selections"][primary]
    other = case["selections"][secondary][index]
    item = ids[index]
    before = [value for value, level in zip(ids, levels) if level == 2]
    after = [value for value in ids if value == item or value in before]
    left = ids[index-1] if index else "boundary"
    right = ids[index+1] if index+1 < len(ids) else "boundary"
    return [
        f"  {primary} final: [{', '.join(before)}] -> [{', '.join(after)}]",
        f"  {item}: {LEVELS[levels[index]]} -> final",
        f"  {secondary}: {item} remains in {LEVELS[other]}",
        f"  source: {left} < {item} > {right}",
    ]


class Demo(unittest.TestCase):
    def test_review_transcript(self):
        lines = (ROOT / "apps/cli/src/interview.txt").read_text(encoding="utf-8").splitlines()
        self.assertEqual(lines, [cut["text"] for cut in CASE["interview"]["items"]])

    def test_all_items(self):
        for index, cut in enumerate(CASE["interview"]["items"]):
            with self.subTest(item=cut["id"]):
                expected = [
                    f"Interview [{cut['startMs']}, {cut['endMs']}) ms",
                    *expected_rows(CASE["interview"], "teaser", "film", index),
                    "Posters",
                    *expected_rows(CASE["posters"], "print", "screen", index),
                ]
                cmd = ["cargo", "run", "--quiet", "--offline", "--locked", "--", "demo", cut["id"]]
                actual = subprocess.check_output(cmd, cwd=ROOT, encoding="utf-8")
                self.assertEqual(actual.splitlines(), expected)


if __name__ == "__main__":
    unittest.main()
