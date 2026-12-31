"""Negative fixture tests. No user paths or files are used."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import generate


class FixturePaths(unittest.TestCase):
    def test_bad_ids_are_rejected_before_output(self):
        for invalid in ("../../outside", "02", "1", ""):
            with self.subTest(invalid=invalid), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                case = json.loads(generate.S1.read_text(encoding="utf-8"))
                case["posters"]["items"][0]["id"] = invalid
                source = root / "case.json"
                source.write_text(json.dumps(case), encoding="utf-8")
                with patch.object(generate, "S1", source), self.assertRaises(ValueError):
                    generate.generate(root / "output")
                self.assertEqual(list(root.iterdir()), [source])

    def test_repeated_generation_never_overwrites(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "output"
            generate.generate(root)
            existing = root / "posters/01.png"
            existing.write_bytes(b"keep")
            with self.assertRaises(FileExistsError):
                generate.generate(root)
            self.assertEqual(existing.read_bytes(), b"keep")


if __name__ == "__main__":
    unittest.main()
