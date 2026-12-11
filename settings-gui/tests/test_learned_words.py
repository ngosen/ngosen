# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import shutil
import tempfile
import unittest

from learned_sample import SAVED, write
from support import FakeDBusHandler, app  # noqa: F401
from ui.pages.learned_words import LearnedWords

from core import learned, my_words


class LearnedWordsTest(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.folder)
        self.learned_file = os.path.join(self.folder, "learned-diacritics")
        self.mine_file = os.path.join(self.folder, "my-words")
        self.fake = FakeDBusHandler()
        self.fake.ngosen_answers = {
            "LearnedNewWords": (True, "côg\t2\ngemini\t5"),
            "ForgetLearnedWord": ("forgotten", ""),
            "ReloadMyWords": ("loaded", ""),
            "SaveLearned": ("unchanged", ""),
        }
        self.messages = []
        self.section = LearnedWords(
            self.fake,
            lambda text, error: self.messages.append((text, error)),
            self.learned_file,
            self.mine_file,
        )

    def test_the_new_words_show_with_a_button_each(self):
        self.section.refresh()
        self.assertEqual(self.section.hint.text(), "New words learned: 2.")
        self.section.toggle.click()
        self.assertEqual(self.section.list.rowCount(), 2)
        self.section.search.setText("CÔ")
        self.assertEqual(self.section.list.rowCount(), 1)
        self.assertEqual(self.section.list.item(0, 0).text(), "côg")

    def test_forget_asks_ngosen_for_that_word(self):
        self.section.toggle.click()
        self.section.list.cellWidget(0, 2).click()
        self.assertIn("ForgetLearnedWord", self.fake.ngosen_calls)
        self.assertFalse(self.messages[-1][1])

    def test_with_guessing_closed_the_list_stays_hidden(self):
        self.fake.ngosen_answers["LearnedNewWords"] = (False, "")
        self.section.toggle.click()
        self.assertTrue(self.section.list.isHidden())
        self.assertIn("Turn on", self.section.hint.text())

    def test_own_words_are_added_and_removed(self):
        self.section.phrase.setText("công ty  Ngó Sen")
        self.section.phrase.returnPressed.emit()
        self.assertEqual(my_words.read(self.mine_file), ["công ty Ngó Sen"])
        self.assertEqual(self.section.phrase.text(), "")
        self.assertEqual(self.section.mine_list.item(0, 0).text(), "công ty Ngó Sen")
        self.section.mine_list.cellWidget(0, 1).click()
        self.assertEqual(my_words.read(self.mine_file), [])
        self.assertTrue(self.section.mine_list.isHidden())

    def test_a_file_saved_here_adds_back(self):
        write(self.learned_file, SAVED)
        my_words.write(self.mine_file, ["gemini"])
        path = os.path.join(self.folder, "learned.json")
        self.section.export_to(path)
        self.assertEqual(learned.load(path)["dictionary"], SAVED)
        self.fake.ngosen_answers["ImportLearned"] = ("imported", "")
        self.section.import_from(path)
        self.assertFalse(self.messages[-1][1], self.messages[-1][0])
        self.assertIn("ImportLearned", self.fake.ngosen_calls)

    def test_a_file_that_is_not_one_is_refused(self):
        path = os.path.join(self.folder, "other.json")
        with open(path, "w") as f:
            f.write("{}")
        self.section.import_from(path)
        self.assertTrue(self.messages[-1][1])


if __name__ == "__main__":
    unittest.main()
