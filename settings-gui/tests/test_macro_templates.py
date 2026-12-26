# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import copy
import unittest

import fake_fcitx  # noqa: F401
from core.macro_templates import MOST_CHARS, Templates

from core import macros

BANK = {"Key": "stk", "Value": "VCB 0123\nNGUYEN VAN A"}


class Store:
    def __init__(self, *entries):
        self.saved = list(entries)
        self.fails = False
        self.saves = 0
        self.scopes = macros.SCOPES
        self.readable = True

    def entries(self):
        return copy.deepcopy(self.saved) if self.readable else []

    def can_read(self):
        return self.readable

    def put(self, entries):
        if self.fails:
            return False
        self.saved = copy.deepcopy(entries)
        self.saves += 1
        return True

    def can_save_scope(self, scope):
        return scope in self.scopes


class TemplatesTest(unittest.TestCase):
    def setUp(self):
        self.store = Store({"Key": "kg", "Value": "khô gà"}, BANK)
        self.templates = Templates(self.store)

    def test_a_whole_draft_is_saved_at_the_end(self):
        draft = self.templates.add()
        self.assertIsNone(self.templates.commit(draft))
        draft.key = "hen"
        self.assertIsNone(self.templates.commit(draft))
        draft.value = "Mai em ghé.\r\n9 giờ nhé.\n"
        self.assertTrue(self.templates.commit(draft))
        self.assertEqual(self.store.saved[-1], {"Key": "hen", "Value": "Mai em ghé.\n9 giờ nhé."})
        self.assertEqual(len(self.store.saved), 3)
        self.assertIsNone(self.templates.commit(draft))
        self.assertEqual(self.store.saves, 1)

    def test_an_edit_keeps_its_place_and_renames(self):
        draft = self.templates.find("KG")
        draft.key, draft.value = "khoga", "khô gà lá chanh"
        self.assertTrue(self.templates.commit(draft))
        self.assertEqual([e["Key"] for e in self.store.saved], ["khoga", "stk"])

    def test_undo_goes_back_to_when_the_macro_was_opened(self):
        draft = self.templates.find("stk")
        for value in ("một", "một\nhai"):
            draft.value = value
            self.assertTrue(self.templates.commit(draft))
        self.assertTrue(self.templates.undo_of(draft)())
        self.assertEqual(self.store.saved[1], BANK)
        self.assertEqual(self.templates.find("stk").value, BANK["Value"])

    def test_undo_of_a_new_macro_takes_it_out(self):
        draft = self.templates.add("hen", "Mai em ghé.")
        self.templates.commit(draft)
        self.assertTrue(self.templates.undo_of(draft)())
        self.assertIsNone(self.templates.find("hen"))
        self.assertEqual(len(self.store.saved), 2)

    def test_a_key_already_in_the_list_is_not_saved_over_the_other(self):
        draft = self.templates.add("KG", "một ký")
        self.assertIn("KG", self.templates.problem(draft))
        self.assertIsNone(self.templates.commit(draft))
        self.assertEqual(self.store.saved[0]["Value"], "khô gà")
        self.assertEqual(self.templates.unsaved(), [draft])

    def test_a_long_text_waits_until_it_is_shorter(self):
        draft = self.templates.add("dai", "a" * (MOST_CHARS + 5))
        self.assertIn("5", self.templates.text_problem(draft))
        self.assertIsNone(self.templates.commit(draft))
        draft.value = "a" * MOST_CHARS
        self.assertTrue(self.templates.commit(draft))

    def test_a_longer_text_saved_before_can_change_but_not_grow(self):
        self.store.saved.append({"Key": "cu", "Value": "a" * 3000})
        self.templates.sync()
        draft = self.templates.find("cu")
        draft.value = "b" + "a" * 2999
        self.assertTrue(self.templates.commit(draft))
        draft.value += "a"
        self.assertIsNone(self.templates.commit(draft))

    def test_a_failed_save_keeps_the_draft(self):
        self.store.fails = True
        draft = self.templates.find("kg")
        draft.value = "khác"
        self.assertIs(self.templates.commit(draft), False)
        self.assertEqual(self.templates.unsaved(), [draft])

    def test_a_scope_the_engine_drops_is_not_saved(self):
        self.store.scopes = ("Both",)
        draft = self.templates.find("kg")
        draft.scope = "English"
        self.assertEqual(self.templates.problem(draft), macros.older_engine_text())
        self.assertIsNone(self.templates.commit(draft))

    def test_line_breaks_around_a_text_stay_until_it_is_edited(self):
        self.store.saved.append({"Key": "sig", "Value": "\nVCB\nname\n"})
        self.templates.sync()
        draft = self.templates.find("sig")
        self.assertFalse(draft.is_changed())
        draft.scope = "English"
        self.templates.commit(draft)
        self.assertEqual(self.store.saved[-1]["Value"], "\nVCB\nname\n")
        draft.value = "VCB\nnew\n"
        self.templates.commit(draft)
        self.assertEqual(self.store.saved[-1]["Value"], "VCB\nnew")

    def test_taking_out_the_last_line_break_is_an_edit(self):
        self.store.saved.append({"Key": "sig", "Value": "Regards\n"})
        self.templates.sync()
        draft = self.templates.find("sig")
        draft.value = "Regards"
        self.assertTrue(self.templates.commit(draft))
        self.assertEqual(self.store.saved[-1]["Value"], "Regards")

    def test_a_text_saved_trimmed_is_no_edit_later(self):
        draft = self.templates.find("kg")
        draft.value = "khô bò\n"
        self.templates.commit(draft)
        draft.key = "stk"
        self.store.saved[0]["Value"] = "từ tệp"
        self.templates.sync()
        self.assertEqual(draft.value, "từ tệp")

    def test_a_table_that_cannot_be_read_keeps_every_draft_in_place(self):
        for rebuilt in (False, True):
            self.setUp()
            self.templates.find("kg").value = "đang gõ"
            self.store.readable = False
            if rebuilt:
                old, self.templates = self.templates, Templates(self.store)
                self.templates.adopt(old)
            self.templates.sync()
            self.store.readable = True
            self.templates.sync()
            self.assertEqual([d.key for d in self.templates.drafts], ["kg", "stk"])
            self.assertTrue(self.templates.commit(self.templates.find("kg")))

    def test_a_draft_does_not_take_the_key_of_a_saved_macro(self):
        self.templates.add("kg", "một ký")
        draft = self.templates.find("kg")
        draft.value = "khác"
        self.assertTrue(self.templates.commit(draft))

    def test_removing_can_be_taken_back_in_place(self):
        done, undo = self.templates.remove(self.templates.find("kg"))
        self.assertTrue(done)
        self.assertEqual([e["Key"] for e in self.store.saved], ["stk"])
        self.assertTrue(undo())
        self.assertEqual([e["Key"] for e in self.store.saved], ["kg", "stk"])
        self.assertIsNotNone(self.templates.find("kg"))

    def test_a_change_elsewhere_keeps_what_is_typed_here(self):
        typed, new = self.templates.find("kg"), self.templates.add("moi", "")
        typed.value = "đang gõ"
        self.store.saved = [{"Key": "kg", "Value": "khác"}, {"Key": "hn", "Value": "Hà Nội"}]
        self.templates.sync()
        self.assertEqual([d.key for d in self.templates.drafts], ["kg", "hn", "moi"])
        self.assertIs(self.templates.find("kg"), typed)
        self.assertEqual(typed.value, "đang gõ")
        self.assertIn(new, self.templates.drafts)

    def test_a_change_elsewhere_reaches_the_parts_not_edited_here(self):
        for rebuilt in (False, True):
            self.setUp()
            self.templates.find("kg").key = "stk"
            self.store.saved[0] = {"Key": "kg", "Value": "mới", "Scope": "English"}
            if rebuilt:
                old, self.templates = self.templates, Templates(self.store)
                self.templates.adopt(old)
            else:
                self.templates.sync()
            draft = self.templates.find("kg")
            self.assertEqual((draft.key, draft.value, draft.scope), ("stk", "mới", "English"))

    def test_a_page_built_again_takes_the_drafts_over(self):
        self.templates.find("kg").value = "đang gõ"
        self.templates.add("moi", "")
        again = Templates(self.store)
        again.adopt(self.templates)
        self.assertEqual(
            [(d.key, d.value) for d in again.unsaved()], [("kg", "đang gõ"), ("moi", "")]
        )

    def test_search_reads_keys_and_texts_without_marks(self):
        self.assertEqual([d.key for d in self.templates.matching("nguyen van")], ["stk"])
        self.assertEqual([d.key for d in self.templates.matching("kho ga")], ["kg"])
        self.assertEqual(len(self.templates.matching("")), 2)


class SummaryTest(unittest.TestCase):
    def test_a_text_of_several_lines_shows_its_first_and_how_many(self):
        self.assertEqual(macros.summary("khô gà"), "khô gà")
        self.assertEqual(macros.summary("một\rhai\r\nba"), "một (3 lines)")
        self.assertEqual(macros.summary(BANK["Value"]), "VCB 0123 (2 lines)")
        self.assertEqual(macros.summary("a" * 40 + "\n\nb"), "a" * 32 + "… (3 lines)")
