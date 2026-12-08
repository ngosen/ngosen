# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import shutil
import stat
import tempfile
import unittest

from core.corrections import Correction, Corrections, drop_from_file, parse, read_file
from core.ngosen_call import NO_REPLY, NOT_RUNNING, TOO_OLD
from qtpy.QtWidgets import QPushButton
from support import FakeDBusHandler, app, shown  # noqa: F401
from ui.pages.dynamic_settings import DynamicSettingsPage, SettingsCategory

from core import corrections, learned

SAVED = "ngosen-corrections 1\nbaon\tbạn\ncvais\tcái\n"
BOTH = [Correction("baon", "bạn"), Correction("cvais", "cái")]


def write(file, text):
    with open(file, "w", encoding="utf-8") as f:
        f.write(text)


class FileTest(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.folder)
        self.file = os.path.join(self.folder, "learned-diacritics.corrections")

    def test_parse_sorts_and_skips_lines_that_are_no_pair(self):
        self.assertEqual(parse("cvais\tcái\n\nbad\nbaon\tbạn\nx\ty\tz\n\tcái"), BOTH)

    def test_a_file_reads_back_only_with_its_header(self):
        write(self.file, SAVED)
        self.assertEqual(read_file(self.file), BOTH)
        write(self.file, "cvais\tcái\n")
        self.assertEqual(read_file(self.file), [])
        self.assertEqual(read_file(os.path.join(self.folder, "none")), [])

    def test_dropping_from_the_file_keeps_the_others_private(self):
        write(self.file, SAVED)
        drop_from_file(self.file, "cvais")
        self.assertEqual(read_file(self.file), [Correction("baon", "bạn")])
        self.assertEqual(stat.S_IMODE(os.stat(self.file).st_mode), 0o600)
        drop_from_file(self.file, "baon")
        self.assertFalse(os.path.exists(self.file))

    def test_a_file_of_another_kind_is_left_alone(self):
        write(self.file, "other\ncvais\tcái\n")
        with self.assertRaises(OSError):
            drop_from_file(self.file, "cvais")
        with open(self.file, encoding="utf-8") as f:
            self.assertEqual(f.read(), "other\ncvais\tcái\n")

    def test_a_left_over_tmp_does_not_change_the_mode(self):
        write(self.file, SAVED)
        write(self.file + ".tmp", "")
        os.chmod(self.file + ".tmp", 0o644)
        drop_from_file(self.file, "cvais")
        self.assertEqual(stat.S_IMODE(os.stat(self.file).st_mode), 0o600)


class AskingTest(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.folder)
        self.file = os.path.join(self.folder, "learned-diacritics.corrections")
        write(self.file, SAVED)
        self.fake = FakeDBusHandler()

    def corrections(self):
        return Corrections(self.fake, self.file)

    def test_the_running_ngosen_lists_what_it_holds(self):
        self.fake.ngosen_answers = {"LearnedCorrections": (True, "cvais\tcái")}
        self.assertEqual(self.corrections().entries(), ([Correction("cvais", "cái")], None))

    def test_the_file_holds_them_all_when_nothing_holds_them_in_memory(self):
        self.fake.ngosen_answers = {"LearnedCorrections": (False, "")}
        self.assertEqual(self.corrections().entries(), (BOTH, None))
        self.fake.ngosen_answers = {"LearnedCorrections": NOT_RUNNING[0]}
        self.assertEqual(self.corrections().entries(), (BOTH, None))
        # Until it is used, fcitx5 has not loaded Ngó Sen.
        self.fake.ngosen_answers = {}
        self.assertEqual(self.corrections().entries(), (BOTH, None))

    def test_a_ngosen_that_cannot_be_asked_says_why(self):
        for answer, line in (
            (
                TOO_OLD,
                "The running Ngó Sen is older than this window. Restart fcitx5, then try again.",
            ),
            (NO_REPLY, "Ngó Sen did not answer. Try again."),
            (None, "No desktop session bus, so Ngó Sen cannot be reached."),
        ):
            self.fake.ngosen_answers = {"LearnedCorrections": answer}
            self.assertEqual(self.corrections().entries(), (None, line), answer)

    def test_dropping_goes_to_the_running_ngosen(self):
        self.fake.ngosen_answers = {"DropCorrection": ("dropped", "")}
        self.assertEqual(
            self.corrections().drop("cvais"), (True, "cvais stays as typed from now on.")
        )
        self.assertEqual(read_file(self.file), BOTH, "the engine writes the file")

    def test_dropping_says_why_it_failed(self):
        self.fake.ngosen_answers = {"DropCorrection": ("failed", "disk full")}
        self.assertEqual(
            self.corrections().drop("cvais"), (False, "Could not stop changing it: disk full")
        )
        self.fake.ngosen_answers = {"DropCorrection": TOO_OLD}
        done, _line = self.corrections().drop("cvais")
        self.assertFalse(done)
        self.assertEqual(read_file(self.file), BOTH, "an older Ngó Sen may write it back")

    def test_dropping_edits_the_file_when_nothing_holds_them_in_memory(self):
        for answer in (("closed", ""), NOT_RUNNING[0]):
            write(self.file, SAVED)
            self.fake.ngosen_answers = {"DropCorrection": answer}
            self.assertEqual(self.corrections().drop("cvais")[0], True)
            self.assertEqual(read_file(self.file), [Correction("baon", "bạn")], answer)

    def test_a_ngosen_that_opens_meanwhile_is_asked_again(self):
        # Đoán dấu turned on before the file is written loads the old file.
        self.fake.ngosen_answers = {"DropCorrection": ("closed", "")}
        asked = self.fake.call_ngosen

        def opening(method, *args):
            answer = asked(method, *args)
            self.fake.ngosen_answers = {"DropCorrection": ("dropped", "")}
            return answer

        self.fake.call_ngosen = opening
        self.assertEqual(self.corrections().drop("cvais")[0], True)
        self.assertEqual(self.fake.ngosen_calls, ["DropCorrection", "DropCorrection"])
        self.assertEqual(read_file(self.file), [Correction("baon", "bạn")])


class GuessingPageTest(unittest.TestCase):
    def setUp(self):
        self.dbus = FakeDBusHandler()
        self.file = corrections.path()
        os.makedirs(os.path.dirname(self.file), exist_ok=True)
        write(self.file, SAVED)
        self.addCleanup(learned.remove_files, learned.path())
        self.page = DynamicSettingsPage(self.dbus, category=SettingsCategory.GUESSING)
        self.page.resize(700, 900)
        self.page.show()
        app.processEvents()
        self.addCleanup(self.page.close)
        self.messages = []
        self.page._page_message = lambda text, error=False: self.messages.append((text, error))

    def button(self, text):
        return next(b for b in self.page.findChildren(QPushButton) if b.text() == text)

    def test_the_line_counts_them(self):
        self.assertEqual(self.page._corrections_hint.text(), "Words it changes: 2.")

    def test_view_lists_them_and_stop_drops_one(self):
        table = self.page._corrections_list
        self.assertTrue(table.isHidden())
        self.button("View the words it changes").click()
        self.assertTrue(shown(table))
        self.assertEqual([table.item(row, 0).text() for row in range(2)], ["baon", "cvais"])
        self.assertEqual(table.item(1, 1).text(), "cái")
        table.cellWidget(1, 2).click()
        self.assertEqual(read_file(self.file), [Correction("baon", "bạn")])
        self.assertEqual(self.messages, [("cvais stays as typed from now on.", False)])
        self.assertEqual(table.rowCount(), 1)
        self.assertEqual(self.page._corrections_hint.text(), "Words it changes: 1.")
        self.button("Hide the words it changes").click()
        self.assertTrue(table.isHidden())

    def test_an_unchanged_refresh_keeps_the_buttons(self):
        self.button("View the words it changes").click()
        button = self.page._corrections_list.cellWidget(1, 2)
        self.page._show_corrections()
        self.assertIs(self.page._corrections_list.cellWidget(1, 2), button)

    def test_an_empty_list_does_not_open(self):
        os.remove(self.file)
        self.page.refresh_status()
        self.button("View the words it changes").click()
        self.assertTrue(self.page._corrections_list.isHidden())
        self.assertEqual(
            self.page._corrections_hint.text(), "It changes no word you typed over yet."
        )

    def test_the_list_is_not_among_the_settings_to_find(self):
        self.assertFalse(getattr(self.page._corrections_list, "searchable", True))


if __name__ == "__main__":
    unittest.main()
