#!/usr/bin/env python3
"""Tests of `migrate-0.1.py`, on throwaway files only: `python3 tools/migrate-0.1-test.py`."""

import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("migrate-0.1.py")

OLD_SETTINGS = """\
# haptik: my toys, preamp_db: by ear
navidrome: { url: http://haptik:4533, user: "gain_db: x", plain_login: http://haptik:4533 }
dsp:
  preamp_db: -3.0   # was preamp_db: -6
  eq:
    bands:
    - kind: peak
      gain_db: 2.0
  compressor: {threshold_db: -20, attack_ms: 5, release_ms: 100, makeup_db: 3}
  upmix:
    surround_db: -3.0
    surround_delay_ms: 12.0
    lfe_hz: 120.0
    lfe_db: 0.0
  limiter:
    'ceiling_db': -1.0
haptik:
  url: ws://127.0.0.1:12345
"""

NEW_SETTINGS = """\
# haptik: my toys, preamp_db: by ear
navidrome: { url: http://haptik:4533, user: "gain_db: x", plain-login: http://haptik:4533 }
dsp:
  preamp-db: -3.0   # was preamp_db: -6
  eq:
    bands:
    - kind: peak
      gain-db: 2.0
  compressor: {threshold-db: -20, attack-ms: 5, release-ms: 100, makeup-db: 3}
  upmix:
    surround-db: -3.0
    surround-delay-ms: 12.0
    lfe-hz: 120.0
    lfe-db: 0.0
  limiter:
    'ceiling-db': -1.0
haptics:
  url: ws://127.0.0.1:12345
"""

OLD_QUEUE = """\
alike: [2]
invited:
- at: 1
  why: alike
- { at: 3, why: same-era }
songs:
- title: 'why: alike'
  album: same-era
"""

NEW_QUEUE = """\
alike: [2]
invited:
- at: 1
  why: similar
- { at: 3, why: same-time }
songs:
- title: 'why: alike'
  album: same-era
"""


class Migration(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        for name in ("config", "data", "proc"):
            (self.root / name).mkdir()

    def write(self, name, text):
        path = self.root / name
        path.write_text(text)
        return path

    def run_script(self):
        args = [sys.executable, "-B", str(SCRIPT)]
        for name in ("config", "data", "proc"):
            args += [f"--{name}", str(self.root / name)]
        return subprocess.run(args, capture_output=True, text=True)

    def service_runs(self):
        (self.root / "proc" / "42").mkdir()
        self.write("proc/42/comm", "klangd\n")

    def test_every_file_is_renamed_and_kept(self):
        settings = self.write("config/settings.yaml", OLD_SETTINGS)
        queue = self.write("data/queue.yaml", OLD_QUEUE)
        begun = self.write("data/begun.yaml", "- invited: [{at: 0, why: alike}]\n")

        ran = self.run_script()

        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(settings.read_text(), NEW_SETTINGS)
        self.assertEqual(queue.read_text(), NEW_QUEUE)
        self.assertEqual(begun.read_text(), "- invited: [{at: 0, why: similar}]\n")
        kept = self.root / "data/queue.yaml.before-0.1"
        self.assertEqual(kept.read_text(), OLD_QUEUE)
        self.assertEqual(stat.S_IMODE(kept.stat().st_mode), 0o600)
        self.assertEqual(stat.S_IMODE(settings.stat().st_mode), 0o600)

    def test_a_second_run_changes_nothing(self):
        queue = self.write("data/queue.yaml", OLD_QUEUE)
        self.run_script()
        before = sorted(os.listdir(self.root / "data")), queue.stat().st_mtime_ns

        ran = self.run_script()

        self.assertEqual((ran.returncode, ran.stdout), (0, ""))
        self.assertEqual((sorted(os.listdir(self.root / "data")), queue.stat().st_mtime_ns), before)
        self.assertEqual((self.root / "data/queue.yaml.before-0.1").read_text(), OLD_QUEUE)

    def test_nothing_is_done_while_klangd_runs(self):
        settings = self.write("config/settings.yaml", OLD_SETTINGS)
        self.service_runs()

        ran = self.run_script()

        self.assertNotEqual(ran.returncode, 0)
        self.assertIn("Quit klang", ran.stderr)
        self.assertEqual(settings.read_text(), OLD_SETTINGS)
        self.assertEqual(os.listdir(self.root / "config"), ["settings.yaml"])

    def test_a_running_klangd_does_not_matter_with_nothing_to_rename(self):
        self.write("config/settings.yaml", NEW_SETTINGS)
        self.service_runs()

        self.assertEqual(self.run_script().returncode, 0)

    def test_no_files_are_fine(self):
        ran = self.run_script()

        self.assertEqual((ran.returncode, ran.stdout, ran.stderr), (0, "", ""))
        self.assertEqual(os.listdir(self.root / "config"), [])

    def test_the_settings_are_never_copied(self):
        old = 'navidrome:\n  #password: hunter2\n  "pass\\u0077ord": hunter2\nhaptik: {url: x}\n'
        settings = self.write("config/settings.yaml", old)

        self.run_script()

        self.assertEqual(settings.read_text(), old.replace("haptik", "haptics"))
        self.assertEqual(os.listdir(self.root / "config"), ["settings.yaml"])

    def test_the_times_get_their_unit(self):
        old = "changed: 1793650000\nsongs:\n- title: 'changed: 1'\n  album: saved\n"
        queue = self.write("data/queue.yaml", old)
        begun = self.write("data/begun.yaml", "- at: 1\n  changed: 7  # changed: 8\n- changed: null\n")
        server = self.write("data/serverqueue.yaml", "saved: 1793650000000\nseen: null\n")

        self.assertEqual(self.run_script().returncode, 0)
        self.assertEqual(queue.read_text(), old.replace("changed: 1793650000", "changed-s: 1793650000"))
        self.assertEqual(begun.read_text(), "- at: 1\n  changed-s: 7  # changed: 8\n- changed-s: null\n")
        self.assertEqual(server.read_text(), "saved-ms: 1793650000000\nseen-ms: null\n")
        self.assertEqual(self.run_script().stdout, "")

    def test_the_other_files_keep_those_words(self):
        old = "changed: 1\nsaved: 2\nseen: 3\n"
        later = self.write("data/later.yaml", old)
        settings = self.write("config/settings.yaml", old)

        self.run_script()

        self.assertEqual((later.read_text(), settings.read_text()), (old, old))

    def test_a_fixed_length_of_the_mix_loses_its_tag(self):
        old = 'mix:\n  style:\n    bars: !fixed 16  # not !fixed 8\nx: "bars: !fixed 4"\n'
        settings = self.write("config/settings.yaml", old)

        self.assertEqual(self.run_script().returncode, 0)
        self.assertEqual(settings.read_text(), old.replace("bars: !fixed 16", "bars: 16"))

    def test_a_tag_in_one_line_with_its_section_goes_too(self):
        settings = self.write("config/settings.yaml", "mix: {style: {bars: !fixed 8, sweep_hz: 1}}\n")

        self.run_script()

        self.assertEqual(settings.read_text(), "mix: {style: {bars: 8, sweep_hz: 1}}\n")

    def test_two_sections_may_be_mixed(self):
        old = "dsp:\n  compressor: {release_ms: 80}\n  limiter: {release-ms: 50}\n"
        settings = self.write("config/settings.yaml", old)

        self.assertEqual(self.run_script().returncode, 0)
        self.assertEqual(settings.read_text(), old.replace("release_ms", "release-ms"))

    def test_a_title_with_a_line_separator_is_kept(self):
        old = 'songs:\n- title: "x, why: alike\u2028b"\nwhy: alike\n'
        queue = self.write("data/queue.yaml", old)

        self.run_script()

        self.assertEqual(queue.read_text(), old.replace("\nwhy: alike", "\nwhy: similar"))

    def test_a_file_with_both_names_is_left(self):
        old = "haptik: {url: a}\nhaptics: {url: b}\n"
        settings = self.write("config/settings.yaml", old)

        ran = self.run_script()

        self.assertEqual(ran.returncode, 1)
        self.assertIn("haptik and haptics", ran.stderr)
        self.assertEqual(settings.read_text(), old)

    def test_the_windows_memory_moves_and_the_style_with_it(self):
        settings = self.write("config/settings.yaml", "haptik: {url: x}\ntheme:\n  accent: red\n")
        (self.root / "shrippen").mkdir()
        old = self.write("shrippen/klang.conf", "[ui]\nmode=feuer\nstyle=3\n")

        ran = self.run_script()

        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual((self.root / "config/window.conf").read_text(), "[ui]\nmode=feuer\n")
        self.assertEqual(settings.read_text(), "haptics: {url: x}\ntheme:\n  style: own\n  accent: red\n")
        self.assertEqual(sorted(os.listdir(self.root / "config")), ["settings.yaml", "window.conf"])
        self.assertFalse(old.exists())
        self.assertEqual(self.run_script().stdout, "")

    def test_an_old_window_file_that_is_not_text_is_left(self):
        self.write("config/settings.yaml", "haptik: {url: x}\n")
        (self.root / "shrippen/klang").mkdir(parents=True)
        bad = self.root / "shrippen/klang.conf"
        bad.write_bytes(b"[ui]\nmode=\xff\n")
        self.write("shrippen/klang/globus.conf", "[globus]\nlat=54.5\n")

        ran = self.run_script()

        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn(f"{bad}: not text", ran.stderr)
        self.assertEqual((self.root / "config/window.conf").read_text(), "[globus]\nlat=54.5\n")
        self.assertEqual((self.root / "config/settings.yaml").read_text(), "haptics: {url: x}\n")

        # Nor does a later run take it, or need klang closed for it.
        self.service_runs()
        self.assertEqual(self.run_script().returncode, 0)
        self.assertEqual(bad.read_bytes(), b"[ui]\nmode=\xff\n")

    def test_the_windows_memory_stays_while_klangd_runs(self):
        (self.root / "shrippen").mkdir()
        old = self.write("shrippen/klang.conf", "[ui]\nmode=feuer\n")
        self.service_runs()

        self.assertEqual(self.run_script().returncode, 1)
        self.assertTrue(old.exists())

    def test_a_link_stays_a_link(self):
        aim = self.write("data/dotfile.yaml", OLD_SETTINGS)
        link = self.root / "config/settings.yaml"
        link.symlink_to(aim)

        self.run_script()

        self.assertTrue(link.is_symlink())
        self.assertEqual(aim.read_text(), NEW_SETTINGS)


if __name__ == "__main__":
    unittest.main()
