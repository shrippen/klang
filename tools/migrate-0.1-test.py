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
        args = [sys.executable, "-I", str(SCRIPT)]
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
        kept = self.root / "config/settings.yaml.before-0.1"
        self.assertEqual(kept.read_text(), OLD_SETTINGS)
        self.assertEqual(stat.S_IMODE(kept.stat().st_mode), 0o600)
        self.assertEqual(stat.S_IMODE(settings.stat().st_mode), 0o600)

    def test_a_second_run_changes_nothing(self):
        settings = self.write("config/settings.yaml", OLD_SETTINGS)
        self.run_script()
        before = sorted(os.listdir(self.root / "config")), settings.stat().st_mtime_ns

        ran = self.run_script()

        self.assertEqual((ran.returncode, ran.stdout), (0, ""))
        self.assertEqual((sorted(os.listdir(self.root / "config")), settings.stat().st_mtime_ns), before)
        self.assertEqual((self.root / "config/settings.yaml.before-0.1").read_text(), OLD_SETTINGS)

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

    def test_the_copy_holds_no_secret(self):
        old = "navidrome: {password: 'hunter2', plain_login: x}\naudiomuse:\n  token: t0ken # mine\n"
        settings = self.write("config/settings.yaml", old)

        self.run_script()

        kept = (self.root / "config/settings.yaml.before-0.1").read_text()
        self.assertNotIn("hunter2", kept)
        self.assertNotIn("t0ken", kept)
        # klang itself moves them to the key store.
        self.assertIn("password: 'hunter2'", settings.read_text())

    def test_a_link_stays_a_link(self):
        aim = self.write("data/dotfile.yaml", OLD_SETTINGS)
        link = self.root / "config/settings.yaml"
        link.symlink_to(aim)

        self.run_script()

        self.assertTrue(link.is_symlink())
        self.assertEqual(aim.read_text(), NEW_SETTINGS)


if __name__ == "__main__":
    unittest.main()
