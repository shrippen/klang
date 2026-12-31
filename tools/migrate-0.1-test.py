#!/usr/bin/env python3
"""Tests of `migrate-0.1.py`, on throwaway files only: `python3 tools/migrate-0.1-test.py`."""

import json
import os
import shutil
import re
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("migrate-0.1.py")
# The fingerprint of the preset text `zoom=3\n`.
ZOOM_3 = "3a087d7e5f524da0"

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

    # A build from before 0.1, started once more, writes its own names beside the new ones.
    def test_names_doubled_with_the_same_value_become_one(self):
        new = (
            "dsp:\n  preamp-db: -3.0\n  limiter:\n    ceiling-db: -1.0\n    release-ms: 80.0\n"
            "  width: 1.0\nhaptics:\n  url: ''\n  prefs:\n    active: true\nnotify: true\n"
        )
        doubled = (
            new.replace("  width", "    ceiling_db: -1.0\n    release_ms: 80.0\n  width")
            .replace("haptics:", "  preamp_db: -3.0\nhaptics:")
            + "haptik:\n  url: ''\n  prefs:\n    active: true\n"
        )
        settings = self.write("config/settings.yaml", doubled)

        ran = self.run_script()

        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(settings.read_text(), new)
        self.assertEqual(self.run_script().stdout, "")

    def test_a_deeper_name_that_differs_is_left(self):
        old = "dsp:\n  preamp-db: -3.0\n  eq: {}\n  preamp_db: 0.0\n"
        settings = self.write("config/settings.yaml", old)

        ran = self.run_script()

        self.assertEqual(ran.returncode, 1)
        self.assertIn("preamp_db and preamp-db", ran.stderr)
        self.assertEqual(settings.read_text(), old)

    def test_a_gap_does_not_end_a_section(self):
        for gap in ("\n", "# mine\n"):
            section = "  url: ''\n" + gap + "  prefs:\n    active: {}\n"
            on, off = section.format("true"), section.format("false")
            settings = self.write("config/settings.yaml", f"haptics:\n{on}notify: true\n\nhaptik:\n{on}\n# end\n")

            self.assertEqual(self.run_script().returncode, 0)
            self.assertEqual(settings.read_text(), f"haptics:\n{on}notify: true\n\n\n# end\n")

            old = f"haptics:\n{on}haptik:\n{off}"
            settings.write_text(old)
            self.assertEqual(self.run_script().returncode, 1)
            self.assertEqual(settings.read_text(), old)

    def test_a_comment_between_two_names_hides_no_double(self):
        settings = self.write("config/settings.yaml", "dsp:\n  preamp-db: 1.0\n# mine\n  preamp_db: 1.0\n")

        self.assertEqual(self.run_script().returncode, 0)

        self.assertEqual(settings.read_text(), "dsp:\n  preamp-db: 1.0\n# mine\n")

    def test_the_same_name_in_two_bands_is_no_double(self):
        band = "    - kind: peak\n      {}: 2.0\n"
        settings = self.write("config/settings.yaml", "eq:\n  bands:\n" + band.format("gain-db") + band.format("gain_db"))

        self.assertEqual(self.run_script().returncode, 0)

        self.assertEqual(settings.read_text(), "eq:\n  bands:\n" + band.format("gain-db") * 2)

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

    def test_the_windows_memory_waits_for_a_file_that_is_not_text(self):
        self.write("config/settings.yaml", "haptik: {url: x}\n")
        (self.root / "shrippen/klang").mkdir(parents=True)
        bad = self.root / "shrippen/klang.conf"
        bad.write_bytes(b"[ui]\nmode=\xff\n")
        good = self.write("shrippen/klang/globus.conf", "[globus]\nlat=54.5\n")

        ran = self.run_script()

        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn(f"{bad}: not text", ran.stderr)
        # The rest is done; the window's files stay together as they were.
        self.assertEqual((self.root / "config/settings.yaml").read_text(), "haptics: {url: x}\n")
        self.assertEqual(os.listdir(self.root / "config"), ["settings.yaml"])
        self.assertEqual(good.read_text(), "[globus]\nlat=54.5\n")

        # Nor does it need klang closed.
        self.service_runs()
        self.assertEqual(self.run_script().returncode, 0)
        shutil.rmtree(self.root / "proc")

        # Repaired, the next run takes all of it.
        bad.write_text("[ui]\nmode=feuer\n")
        self.assertEqual(self.run_script().returncode, 0)
        window = (self.root / "config/window.conf").read_text()
        self.assertIn("mode=feuer", window)
        self.assertIn("lat=54.5", window)

    def test_an_older_copy_stays_and_is_not_passed_off_as_this_run_s(self):
        queue = self.write("data/queue.yaml", "changed: 7\n")
        older = self.write("data/queue.yaml.before-0.1", "why: alike\n")

        ran = self.run_script()

        self.assertEqual(queue.read_text(), "changed-s: 7\n")
        self.assertEqual(older.read_text(), "why: alike\n")
        self.assertNotIn("as before in", ran.stdout)
        self.assertIn("queue.yaml.before-0.1 is from an earlier run", ran.stdout)

    def test_the_copy_of_the_window_file_is_its_owners_alone(self):
        (self.root / "shrippen").mkdir()
        self.write("shrippen/klang.conf", "[ui]\nmode=feuer\n")
        window = self.write("config/window.conf", "[ui]\nmode=jetzt\n")
        window.chmod(0o644)

        self.assertEqual(self.run_script().returncode, 0)

        copy = self.root / "config/window.conf.bak"
        self.assertEqual(copy.read_text(), "[ui]\nmode=jetzt\n")
        self.assertEqual(stat.S_IMODE(copy.stat().st_mode), 0o600)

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

    def favorites(self, *paths):
        """A `[ui]` section with the favorites as Qt writes them."""
        listed = json.dumps(list(paths), ensure_ascii=False, separators=(",", ":"))
        quoted = listed.replace("\\", "\\\\").replace('"', '\\"')
        return f'[ui]\nmode=feuer\nmilkFavorites="{quoted}"\n'

    def preset(self, name, text):
        path = self.root / "data" / name
        path.write_bytes(text)
        return str(path)

    def kept(self):
        """The list in window.conf."""
        text = (self.root / "config/window.conf").read_text()
        value = next(line for line in text.splitlines() if line.startswith("milkFavorites="))
        value = value.split("=", 1)[1]
        if value.startswith('"'):
            value = re.sub(r"\\(.)", r"\1", value[1:-1])
        return json.loads(value)

    def test_favorites_become_fingerprints(self):
        # As `Preset::fingerprint` in crates/milkdrop: FNV-1a 64, CRLF as LF.
        one = self.preset('ä "1".milk', b"zoom=3\n")
        two = self.preset("two.milk", b"zoom=3\r\n")
        gone = str(self.root / 'data/gone "ö".milk')
        (self.root / "shrippen").mkdir()
        self.write("shrippen/klang.conf", self.favorites(one, gone, two))

        ran = self.run_script()

        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(self.kept(), [ZOOM_3, gone])

    def test_favorites_already_in_the_window_file_move_too(self):
        path = self.preset("one.milk", b"foobar")
        window = self.write("config/window.conf", self.favorites(path))

        self.assertEqual(self.run_script().returncode, 0)

        self.assertEqual(self.kept(), ["85944171f73967e8"])
        self.assertEqual((self.root / "config/window.conf.bak").read_text(), self.favorites(path))
        self.assertEqual(stat.S_IMODE(window.stat().st_mode), 0o600)
        before = window.read_text(), sorted(os.listdir(self.root / "config"))
        self.assertEqual(self.run_script().stdout, "")
        self.assertEqual((window.read_text(), sorted(os.listdir(self.root / "config"))), before)

    def test_a_surrogate_pair_is_one_sign(self):
        # An emoji as a file written by hand may spell it.
        one = self.preset("one\U0001F3B5.milk", b"zoom=3\n")
        spelled = one.replace("\U0001F3B5", "\\xd83c\\xdfb5")
        (self.root / "shrippen").mkdir()
        gone = "/gone \\xd83c\\xdfb5.milk"
        self.write("shrippen/klang.conf", f'[ui]\nmilkFavorites="[\\"{spelled}\\",\\"{gone}\\"]"\n')

        ran = self.run_script()

        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(self.kept(), [ZOOM_3, "/gone \U0001F3B5.milk"])
        self.assertEqual(os.listdir(self.root / "config"), ["window.conf"])

    def test_bad_favorites_do_not_stop_the_rest(self):
        one = self.preset("one.milk", b"zoom=3\n")
        for bad in ("/\\xd83c.milk", "/\\xffffffffff.milk", "/\\x0.milk", "/\\x110000.milk"):
            with self.subTest(bad=bad):
                (self.root / "shrippen").mkdir(exist_ok=True)
                value = f'"[\\"{one}\\",\\"{bad}\\"]"'
                self.write("shrippen/klang.conf", f"[ui]\nmode=feuer\nmilkFavorites={value}\n")

                ran = self.run_script()

                self.assertEqual(ran.returncode, 0, ran.stderr)
                window = self.root / "config/window.conf"
                self.assertIn("mode=feuer", window.read_text())
                self.assertEqual(os.listdir(self.root / "config"), ["window.conf"])
                window.unlink()
                for left in (self.root / "shrippen").iterdir():
                    left.unlink()

    def test_what_cannot_be_read_as_favorites_stays(self):
        for value in ('"[\\"/a.milk"', "nonsense", '"{}"', "[]"):
            with self.subTest(value=value):
                old = f"[ui]\nmilkFavorites={value}\n"
                window = self.write("config/window.conf", old)
                self.service_runs() if not (self.root / "proc/42").exists() else None

                ran = self.run_script()

                self.assertEqual((ran.returncode, window.read_text()), (0, old), ran.stderr)


if __name__ == "__main__":
    unittest.main()
