#!/usr/bin/env python3
"""python3 tools/test_migrate_window.py: migrate_window on throwaway files."""

import shutil
import tempfile
import unittest
from pathlib import Path

from migrate_window import migrate

# As Qt wrote them.
MAIN = r"""[feuer]
day=2026-12-30
ids="[\"a\"]"

[ui]
mode=feuer
style=3
albumFilters="[{\"name\":\"J\xe4zz\"}]"
"""
BONSAI = '[bonsai]\ncut="[\\"x\\"]"\n'


class Migration(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.old = root / "shrippen"
        self.window = root / "klang" / "window.conf"
        self.settings = root / "klang" / "settings.yaml"

    def tearDown(self):
        self.tmp.cleanup()

    def put(self, path, text):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def run_it(self):
        migrate(self.old, self.window, self.settings)

    def snapshot(self):
        root = Path(self.tmp.name)
        return {str(p): p.read_bytes() for p in sorted(root.rglob("*")) if p.is_file()}

    def test_all_files_become_one_with_the_values_as_written(self):
        self.put(self.old / "klang.conf", MAIN)
        self.put(self.old / "klang" / "bonsai.conf", BONSAI)
        self.put(self.old / "klang" / "globus.conf", "[globus]\nlat=54.5\n")
        self.put(self.old / "klang" / "dieeine.conf", "[dieeine]\ndone=3\n")
        self.run_it()

        text = self.window.read_text()
        for line in ["[feuer]", r'ids="[\"a\"]"', "[ui]", "mode=feuer", "[bonsai]", "lat=54.5",
                     "done=3", r'albumFilters="[{\"name\":\"J\xe4zz\"}]"']:
            self.assertIn(line, text.splitlines())
        self.assertNotIn("style=", text)

    def test_the_old_files_stay_as_backups(self):
        self.put(self.old / "klang.conf", MAIN)
        self.run_it()

        self.assertFalse((self.old / "klang.conf").exists())
        self.assertEqual((self.old / "klang.conf.bak").read_text(), MAIN)

    def test_twice_changes_nothing(self):
        self.put(self.old / "klang.conf", MAIN)
        self.put(self.settings, "theme:\n  accent: red\n")
        self.run_it()
        first = self.snapshot()
        self.run_it()

        self.assertEqual(self.snapshot(), first)

    def test_nothing_old_makes_nothing(self):
        self.run_it()

        self.assertEqual(self.snapshot(), {})

    # An older build started once more writes its defaults to the old place.
    def test_moved_once_what_is_new_stays(self):
        self.put(self.old / "klang.conf", MAIN)
        self.run_it()
        moved = self.window.read_text()
        self.put(self.old / "klang.conf", "[ui]\nmode=jetzt\nstyle=1\n")
        self.run_it()

        self.assertEqual(self.window.read_text(), moved)
        self.assertIn("style: own", self.settings.read_text())
        self.assertFalse((self.old / "klang.conf").exists())

    def test_a_line_separator_does_not_part_a_value(self):
        self.put(self.old / "klang.conf", '[a]\nname="x\u2028y"\n\n[ui]\nmode=feuer\n')
        self.run_it()

        self.assertEqual(self.window.read_text(), '[a]\nname="x\u2028y"\n\n[ui]\nmode=feuer\n')

    def test_settings_that_are_no_text_are_left(self):
        self.put(self.old / "klang.conf", MAIN)
        self.settings.parent.mkdir()
        self.settings.write_bytes(b"theme: \xff\n")
        self.run_it()

        self.assertEqual(self.settings.read_bytes(), b"theme: \xff\n")
        self.assertIn("mode=feuer", self.window.read_text())

    # A start of the new klang before the migration writes defaults: the old values are the person's.
    def test_a_new_file_that_is_no_text_stops_nothing(self):
        self.put(self.old / "klang.conf", MAIN)
        self.window.parent.mkdir(parents=True, exist_ok=True)
        self.window.write_bytes(b"[ui]\nmode=\xff\n")
        before = self.snapshot()
        self.run_it()
        self.assertEqual(self.snapshot(), before)

    def test_the_old_value_wins_over_a_new_default(self):
        self.put(self.old / "klang.conf", MAIN)
        self.put(self.window, "[ui]\nmode=jetzt\ndisplay=wave\n")
        self.run_it()

        lines = self.window.read_text().splitlines()
        self.assertIn("mode=feuer", lines)
        self.assertNotIn("mode=jetzt", lines)
        self.assertIn("display=wave", lines)
        self.assertEqual((self.window.parent / "window.conf.bak").read_text(),
                         "[ui]\nmode=jetzt\ndisplay=wave\n")

    def test_the_style_becomes_a_word_beside_the_colours(self):
        cases = [
            (None, "theme:\n  style: own\n"),
            ("notify: false\n", "notify: false\ntheme:\n  style: own\n"),
            ("theme:\n    accent: red\nnotify: false\n",
             "theme:\n    style: own\n    accent: red\nnotify: false\n"),
            ("theme: {accent: red}\n", "theme: {style: own, accent: red}\n"),
            ("theme: {}\n", "theme: {style: own}\n"),
            ("theme:\nnotify: false\n", "theme:\n  style: own\nnotify: false\n"),
            ("theme: pink\n", "theme:\n  style: own\n"),
            # A new klang's default gives way, another word stays.
            ("theme:\n  style: kante\n  accent: red\n", "theme:\n  style: own\n  accent: red\n"),
            ("theme: {accent: red, style: kante}\n", "theme: {accent: red, style: own}\n"),
            ("theme:\n  style: neon\n", "theme:\n  style: neon\n"),
        ]
        for before, after in cases:
            with self.subTest(before=before):
                shutil.rmtree(self.old, ignore_errors=True)
                self.put(self.old / "klang.conf", "[ui]\nstyle=3\n")
                self.settings.unlink(missing_ok=True)
                if before is not None:
                    self.put(self.settings, before)
                self.run_it()

                self.assertEqual(self.settings.read_text(), after)

    def test_each_number_has_its_word(self):
        for number, word in enumerate(["system", "kante", "kante-light", "own"]):
            shutil.rmtree(self.old, ignore_errors=True)
            self.put(self.old / "klang.conf", f"[ui]\nstyle={number}\n")
            self.settings.unlink(missing_ok=True)
            self.run_it()

            self.assertIn(f"style: {word}", self.settings.read_text())


if __name__ == "__main__":
    unittest.main()
