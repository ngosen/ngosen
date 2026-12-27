# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import tempfile
import unittest
from unittest import mock

from qtpy.QtCore import Qt
from qtpy.QtGui import QCloseEvent
from qtpy.QtTest import QTest
from qtpy.QtWidgets import QAbstractButton, QPlainTextEdit
from support import FakeDBusHandler, app  # noqa: F401
from ui import main_window
from ui.components import for_macros
from ui.pages.macro_editor import KEY, VALUE

BANK = {"Key": "stk", "Value": "VCB 0123\nNGUYEN VAN A"}


class MacroTemplatesPageTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        patcher = mock.patch.dict(os.environ, {"XDG_DATA_HOME": tmp.name})
        patcher.start()
        self.addCleanup(patcher.stop)
        self.dbus = FakeDBusHandler(
            sub_configs={"ngosen-macro": [{"Key": "kg", "Value": "khô gà"}, dict(BANK)]}
        )
        self.window = main_window.NgoSenSettingsWindow(dbus_handler=self.dbus)
        self.window.resize(900, 700)
        self.window.show()
        self.addCleanup(self.window.deleteLater)
        self.addCleanup(self.window.hide)
        self.quick = self.window.show_page("quick")
        app.processEvents()

    def saved(self):
        return self.dbus.sub_configs["ngosen-macro"]

    def shown(self):
        return self.window.content_stack.currentWidget()

    def open(self, key=None):
        page = self.window.show_page("templates")
        if key:
            page.open_key(key)
        app.processEvents()
        return page

    def test_the_table_shows_one_line_and_saves_the_whole_text(self):
        self.assertEqual(self.quick.table.item(1, VALUE).text(), "VCB 0123 (2 lines)")
        self.quick.input_key.setText("hn")
        self.quick.input_val.setText("Hà Nội")
        self.quick.on_add()
        self.window.save_pending()
        self.assertEqual(self.saved()[1], BANK)

    def test_the_button_opens_the_page_and_back_returns(self):
        self.quick.btn_templates.click()
        self.assertIs(self.shown(), self.window.templates)
        self.window.back_button.click()
        self.assertIs(self.shown(), self.quick)

    def test_a_click_only_picks_the_row_and_a_double_click_opens_several_lines(self):
        self.quick.table.cellClicked.emit(1, KEY)
        self.assertIs(self.shown(), self.quick)
        self.quick.table.cellDoubleClicked.emit(1, KEY)
        self.assertIs(self.shown(), self.window.templates)
        self.assertEqual(self.window.templates.text.toPlainText(), BANK["Value"])

    def test_one_line_cannot_replace_a_text_of_several(self):
        self.quick.input_val.setText("đang gõ")
        self.quick.input_key.setText("stk")
        self.assertTrue(self.quick.input_val.isReadOnly())
        self.quick.input_key.setText("stka")
        self.assertEqual(self.quick.input_val.text(), "đang gõ")
        self.assertFalse(self.quick.input_val.isReadOnly())
        self.quick.input_key.setText("STK")
        self.quick.on_add()
        self.assertIs(self.shown(), self.window.templates)
        self.window.save_pending()
        self.assertEqual(self.saved()[1], BANK)

    def test_a_pasted_text_of_several_lines_moves_to_the_page(self):
        self.quick.input_key.setText("hen")
        self.quick.input_val.setText("Mai em ghé.\n9 giờ nhé.\n")
        page = self.window.templates
        self.assertIs(self.shown(), page)
        self.assertEqual(page.key.text(), "hen")
        self.assertEqual(page.text.toPlainText(), "Mai em ghé.\n9 giờ nhé.")
        self.assertEqual(self.quick.input_key.text(), "")
        self.assertEqual(self.quick.input_val.text(), "")
        self.window.show_page("quick")
        self.assertEqual(self.saved()[-1], {"Key": "hen", "Value": "Mai em ghé.\n9 giờ nhé."})

    def test_a_pasted_line_break_at_the_end_is_dropped(self):
        self.quick.input_val.setText("khô gà\n")
        self.assertIs(self.shown(), self.quick)
        self.assertEqual(self.quick.input_val.text(), "khô gà")

    def test_typing_saves_only_when_the_template_is_left(self):
        page = self.open("stk")
        QTest.keyClicks(page.text, "a")
        QTest.keyClick(page.text, Qt.Key_Return)
        QTest.keyClicks(page.text, "b")
        app.processEvents()
        self.assertEqual(self.saved()[1], BANK)
        page.list.setCurrentRow(0)
        self.assertEqual(self.saved()[1]["Value"], "a\nb" + BANK["Value"])

    def test_undo_puts_the_text_back_as_it_was_opened(self):
        page = self.open("stk")
        for text in ("một", "một\nhai"):
            page.text.setPlainText(text)
            page.commit()
        self.window.message_bar.undo_button.click()
        self.assertEqual(self.saved()[1], BANK)
        self.assertEqual(page.text.toPlainText(), BANK["Value"])

    def test_both_pages_show_the_same_macros(self):
        page = self.open()
        page.open_new("hen", "Mai em ghé.\n9 giờ nhé.")
        self.window.show_page("quick")
        self.assertEqual(self.quick.table.item(2, KEY).text(), "hen")
        self.quick.input_key.setText("hn")
        self.quick.input_val.setText("Hà Nội")
        self.quick.on_add()
        page = self.open()
        self.assertEqual([d.key for d in page.templates.drafts], ["kg", "stk", "hen", "hn"])

    def test_a_key_in_use_is_refused_and_the_draft_kept(self):
        page = self.open()
        page.open_new("KG", "một ký\nhai ký")
        self.assertFalse(page.key_note.isHidden())
        self.window.show_page("quick")
        self.assertEqual(len(self.saved()), 2)
        page = self.open()
        self.assertEqual(page.text.toPlainText(), "một ký\nhai ký")

    def test_closing_over_an_unsaved_template_asks_first(self):
        self.open().open_new("KG", "một ký")
        self.window.show_page("quick")
        for answer in (False, True):
            event = QCloseEvent()
            with mock.patch.object(main_window, "confirm", return_value=answer) as asked:
                self.window.closeEvent(event)
            asked.assert_called_once()
            self.assertEqual(event.isAccepted(), answer)

    def test_a_paste_into_an_empty_table_waits_until_it_is_left(self):
        self.quick.put([])
        self.quick.input_key.setText("hen")
        self.quick.input_val.setText("một\nhai")
        self.assertEqual(self.saved(), [])
        page = self.window.templates
        for text in ("ba\nbốn", "năm"):
            page.commit()
            page.text.setPlainText(text)
        page.commit()
        self.window.message_bar.undo_button.click()
        self.assertEqual(self.saved(), [])

    def test_undo_keys_stay_within_a_template(self):
        page = self.open("kg")
        page.text.selectAll()
        page.text.insertPlainText(BANK["Value"])
        page.list.setCurrentRow(1)
        self.assertEqual(page.key.text(), "stk")
        page.text.undo()
        self.assertEqual(page.text.toPlainText(), BANK["Value"])

    def test_the_scope_picked_goes_along(self):
        self.quick.input_key.setText("stk")
        self.quick.input_scope.setCurrentIndex(self.quick.input_scope.findData("English"))
        self.quick.on_add()
        self.window.show_page("quick")
        self.assertEqual(self.saved()[1], {**BANK, "Scope": "English"})

    def test_editing_again_keeps_the_scope_not_saved_yet(self):
        page = self.open("stk")
        page.templates.find("stk").key = "a b"
        page.templates.find("stk").scope = "English"
        self.window.show_page("quick")
        self.quick.input_key.setText("stk")
        self.quick.on_add()
        self.assertEqual(page.draft.scope, "English")

    def test_an_unreadable_table_is_not_written_over_a_file(self):
        page = self.open("kg")
        self.quick.macros.read_failed = True
        page.sync()
        self.assertFalse(page.export_action.isEnabled())
        with tempfile.NamedTemporaryFile("w+", suffix=".txt") as file:
            file.write("kg:khô gà\n")
            file.flush()
            self.quick.export_to(file.name)
            with open(file.name) as kept:
                self.assertEqual(kept.read(), "kg:khô gà\n")

    def test_with_no_macros_the_page_starts_one(self):
        self.quick.put([])
        self.quick.btn_templates.click()
        page = self.window.templates
        self.assertTrue(page.key.isEnabled())
        self.assertIs(self.window.focusWidget(), page.key)
        self.window.show_page("quick")
        self.assertEqual(self.saved(), [])
        self.assertEqual(page.unsaved_keys(), [])
        self.quick.put([dict(BANK)])
        self.quick.btn_templates.click()
        self.assertEqual([d.key for d in page.templates.drafts], ["stk"])
        self.assertEqual(page.key.text(), "stk")

    def test_macro_boxes_are_marked_for_fcitx5s_module(self):
        both = Qt.ImhUppercaseOnly | Qt.ImhLowercaseOnly
        for module, marked in (("fcitx", True), ("", False)):
            with mock.patch.dict(os.environ, QT_IM_MODULE=module, QT_IM_MODULES=""):
                hints = for_macros(QPlainTextEdit()).inputMethodHints()
            self.assertEqual(hints & both == both, marked)

    def test_renaming_keeps_no_break_spaces(self):
        self.quick.put([{"Key": "a", "Value": "một\u00a0hai\nba"}])
        page = self.open("a")
        page.key.clear()
        QTest.keyClicks(page.key, "b")
        page.commit()
        self.assertEqual(self.saved(), [{"Key": "b", "Value": "một\u00a0hai\nba"}])
        page.text.insertPlainText("x")
        page.commit()
        self.assertEqual(self.saved()[0]["Value"], "xmột\u00a0hai\nba")

    def test_a_paste_keeps_what_waits_to_be_saved(self):
        page = self.open("kg")
        page.text.setPlainText("a" * 2100)
        self.window.show_page("quick")
        self.quick.input_key.setText("kg")
        self.quick.input_val.setText("một\nhai")
        texts = [d.value for d in page.templates.drafts if d.key == "kg"]
        self.assertEqual(texts, ["a" * 2100, "một\nhai"])
        self.assertEqual(self.saved()[0]["Value"], "khô gà")

    def test_removing_a_row_leaves_the_text_box_usable(self):
        self.quick.table.selectRow(1)
        self.quick.table.cellClicked.emit(1, KEY)
        self.assertTrue(self.quick.input_val.isReadOnly())
        self.quick.btn_remove.click()
        self.assertFalse(self.quick.input_val.isReadOnly())
        self.assertNotEqual(self.quick.btn_add.text(), "Edit template…")

    def test_removing_can_be_undone(self):
        page = self.open("kg")
        page.btn_remove.click()
        self.assertEqual(self.saved(), [BANK])
        self.window.message_bar.undo_button.click()
        self.assertEqual([e["Key"] for e in self.saved()], ["kg", "stk"])

    def test_search_reads_the_texts(self):
        page = self.open()
        page.search.setText("nguyen van")
        self.assertEqual(page.list.count(), 1)
        self.assertEqual(page.key.text(), "stk")

    def test_the_smallest_window_shows_the_whole_page_across(self):
        page = self.open("stk")
        self.window.resize(self.window.minimumSize())
        app.processEvents()
        for button in page.findChildren(QAbstractButton):
            if button.isVisible():
                right = button.mapTo(page, button.rect().topRight()).x()
                self.assertLessEqual(right, page.width(), button.text())


if __name__ == "__main__":
    unittest.main()
