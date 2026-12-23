# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import re
import tempfile
import unittest
from unittest import mock

# isort: off
from support import FakeDBusHandler, app, shown, opened
from fake_fcitx import OlderFcitx
from qtpy.QtCore import QCoreApplication, QEvent
from qtpy.QtWidgets import QLabel
from ui.main_window import NgoSenSettingsWindow
from ui.pages.dict_editor import DictEditorPage
from ui.pages.dynamic_settings import DynamicSettingsPage, HintLabel, SettingsCategory
from ui.pages.keymap_editor import KeymapEditorPage
from ui.pages.macro_editor import MacroEditorPage

from core import page_status

# isort: on


class NoFcitx(FakeDBusHandler):
    down = False

    def get_config(self):
        return {} if self.down else super().get_config()


def model_of(values):
    return page_status.read(FakeDBusHandler(values))


def hint_shown(page, name):
    label = page.findChild(QLabel, name)
    return label is not None and not label.isHidden()


class LinesTest(unittest.TestCase):
    ALL_ON = {"EnableDictionary": "True", "AutoNonVnRestore": "True"}

    def test_the_dictionary_line_names_each_switch_in_the_way(self):
        self.assertEqual(page_status.dictionary_line(model_of(self.ALL_ON)), "")
        for key in self.ALL_ON:
            model = model_of({**self.ALL_ON, key: "False"})
            line = page_status.dictionary_line(model)
            self.assertIn(model.label(key), line)
            for other in set(self.ALL_ON) - {key}:
                self.assertNotIn(model.label(other), line)

    def test_the_dictionary_line_names_all_the_switches_in_the_way(self):
        model = model_of(dict.fromkeys(self.ALL_ON, "False"))
        line = page_status.dictionary_line(model)
        for key in self.ALL_ON:
            self.assertIn(model.label(key), line)

    def test_the_keymap_line_covers_the_switch_and_the_input_method(self):
        on = {"EnableCustomKeymap": "True", "InputMethod": "Custom"}
        self.assertEqual(page_status.keymap_line(model_of(on)), "")
        model = model_of({**on, "EnableCustomKeymap": "False"})
        self.assertIn(model.label("EnableCustomKeymap"), page_status.keymap_line(model))
        self.assertNotIn(model.label("InputMethod"), page_status.keymap_line(model))
        model = model_of({**on, "InputMethod": "Telex"})
        self.assertIn(model.label("InputMethod"), page_status.keymap_line(model))
        self.assertNotIn(model.label("EnableCustomKeymap"), page_status.keymap_line(model))
        model = model_of({"EnableCustomKeymap": "False", "InputMethod": "Telex"})
        self.assertIn(model.label("InputMethod"), page_status.keymap_line(model))
        self.assertIn(model.label("EnableCustomKeymap"), page_status.keymap_line(model))

    def test_what_one_app_uses_counts_as_in_use(self):
        values = {
            "InputMethod": "Telex + VNI",
            "OutputCharset": "TCVN3 (ABC)",
            "RetoneSelection": "True",
            "EnableCustomKeymap": "True",
        }
        fake = FakeDBusHandler(values)
        model = page_status.read(fake)
        self.assertTrue(page_status.keymap_line(model))
        self.assertTrue(page_status.retone_line(model))
        self.assertIn(model.label("InputMethod"), page_status.short_typing_line(model))
        fake.sub_configs["input_method_apps"] = [
            {"App": "kate", "Value": "Custom"},
            {"App": "zalo", "Value": "VNI"},
        ]
        fake.sub_configs["charset_apps"] = [{"App": "kate", "Value": "Unicode"}]
        self.assertEqual(page_status.keymap_line(model), "")
        self.assertEqual(page_status.retone_line(model), "")
        self.assertNotIn(model.label("InputMethod"), page_status.short_typing_line(model))

    def test_the_macro_line_follows_its_switch(self):
        self.assertEqual(page_status.macro_line(model_of({"EnableMacro": "True"})), "")
        self.assertNotEqual(page_status.macro_line(model_of({"EnableMacro": "False"})), "")

    def test_the_retone_line_shows_only_when_it_is_on_with_another_charset(self):
        line = page_status.retone_line
        self.assertEqual(
            line(model_of({"RetoneSelection": "True", "OutputCharset": "Unicode"})), ""
        )
        self.assertEqual(line(model_of({"RetoneSelection": "False", "OutputCharset": "VIQR"})), "")
        self.assertNotEqual(
            line(model_of({"RetoneSelection": "True", "OutputCharset": "VIQR"})), ""
        )

    def test_a_key_without_a_label_names_itself(self):
        model = model_of({"EnableMacro": "False", "InputMethod": "Telex"})
        model.metadata = {}
        self.assertIn("EnableMacro", page_status.macro_line(model))
        self.assertIn("InputMethod", page_status.keymap_line(model))

    def test_a_key_fcitx5_does_not_report_blocks_nothing(self):
        model = model_of({})
        model.metadata = {}
        model.current = {}
        self.assertEqual(page_status.dictionary_line(model), "")
        self.assertEqual(page_status.keymap_line(model), "")
        self.assertEqual(page_status.retone_line(model), "")


class TranslationTest(unittest.TestCase):
    def test_every_line_has_a_vietnamese_text(self):
        po = os.path.join(os.path.dirname(__file__), "..", "..", "po", "vi.po")
        with open(po, encoding="utf-8") as f:
            text = f.read()
        for msgid in (
            "Not in use now: turn on {}.",
            "Not in use now: turn on {} and choose Custom in {}.",
            "Not in use now: choose Custom in {}.",
            "Not in use now: Cứu dấu works only with Unicode.",
            "Custom has no keys yet: turn on Custom Keymap and add keys on the Keymap tab.",
        ):
            self.assertRegex(text, f'msgid "{re.escape(msgid)}"\nmsgstr "[^"]+"')


class HintLabelTest(unittest.TestCase):
    def test_new_text_gets_the_height_it_needs(self):
        label = HintLabel("short")
        label.resize(120, 20)
        app.processEvents()
        label.setText("tiny")
        short = label.height()
        label.setText("a much longer line of text that has to wrap over a few lines here " * 3)
        self.assertGreater(label.height(), short)
        label.setText("tiny")
        self.assertEqual(label.height(), short)


class EditorPageTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        patcher = mock.patch.dict(os.environ, {"XDG_DATA_HOME": tmp.name})
        patcher.start()
        self.addCleanup(patcher.stop)

    def dict_page(self, fake):
        page = DictEditorPage(fake)
        page.load_data()
        return page

    def test_each_page_says_why_it_is_not_in_use(self):
        off = {"EnableDictionary": "False", "EnableCustomKeymap": "False", "EnableMacro": "False"}
        fake = FakeDBusHandler(off)
        for page in (self.dict_page(fake), KeymapEditorPage(fake), MacroEditorPage(fake)):
            self.assertFalse(page.status_line.isHidden(), page)
            self.assertTrue(page.status_line.text(), page)

    def test_the_line_is_the_one_the_gtk_window_builds(self):
        fake = FakeDBusHandler({"EnableMacro": "False", "EnableCustomKeymap": "False"})
        model = page_status.read(fake)
        self.assertEqual(MacroEditorPage(fake).status_line.text(), page_status.macro_line(model))
        self.assertEqual(KeymapEditorPage(fake).status_line.text(), page_status.keymap_line(model))

    def test_the_page_switch_changes_the_line_at_once(self):
        page = MacroEditorPage(FakeDBusHandler({"EnableMacro": "True"}))
        self.assertTrue(page.status_line.isHidden())
        page.cb_enable.setChecked(False)
        self.assertFalse(page.status_line.isHidden())

    def test_the_switch_follows_a_change_from_the_tray(self):
        fake = FakeDBusHandler({"EnableMacro": "True", "EnableDictionary": "False"})
        macro, dictionary = MacroEditorPage(fake), self.dict_page(fake)
        fake.values.update(
            EnableMacro="False", ChatShorthandInTerminals="True", EnableDictionary="True"
        )
        macro.refresh_status()
        dictionary.refresh_status()
        self.assertFalse(macro.cb_enable.isChecked())
        self.assertTrue(macro.cb_chat_terminals.isChecked())
        self.assertFalse(shown(macro.input_time_format))
        self.assertFalse(macro.is_modified())
        self.assertTrue(dictionary.cb_enable.isChecked())
        self.assertFalse(dictionary.is_modified())

    def test_a_click_after_following_writes_the_new_value(self):
        fake = FakeDBusHandler({"EnableCustomKeymap": "False"})
        page = KeymapEditorPage(fake)
        fake.values["EnableCustomKeymap"] = "True"
        page.refresh_status()
        page.cb_enable.setChecked(False)
        self.assertTrue(page.is_modified())
        self.assertTrue(page.save_data())
        self.assertEqual(fake.values["EnableCustomKeymap"], "False")

    def test_a_change_waiting_to_be_saved_is_not_overwritten(self):
        fake = FakeDBusHandler({"EnableCustomKeymap": "False"})
        page = KeymapEditorPage(fake)
        page.cb_enable.setChecked(True)
        fake.values["InputMethod"] = "Telex"
        page.refresh_status()
        self.assertTrue(page.cb_enable.isChecked())
        self.assertTrue(page.is_modified())

    def test_following_does_not_ask_the_window_to_save(self):
        fake = FakeDBusHandler({"EnableMacro": "True"})
        page = MacroEditorPage(fake)
        fake.values["EnableMacro"] = "False"
        with mock.patch.object(page, "_on_item_changed") as changed:
            page.refresh_status()
        changed.assert_not_called()

    def test_a_switch_fcitx5_does_not_report_keeps_its_value(self):
        fake = FakeDBusHandler({"ChatShorthandInTerminals": "True"})
        page = MacroEditorPage(fake)
        with mock.patch("core.settings_model.SettingsModel.value_of", return_value=None):
            page.refresh_status()
        self.assertTrue(page.cb_chat_terminals.isChecked())
        self.assertFalse(page.is_modified())

    def test_the_line_hides_without_fcitx5(self):
        fake = NoFcitx({"EnableMacro": "False"})
        page = MacroEditorPage(fake)
        self.assertFalse(page.status_line.isHidden())
        fake.down = True
        page.refresh_status()
        self.assertTrue(page.status_line.isHidden())


class TypingPageTest(unittest.TestCase):
    def page(self, fake):
        return DynamicSettingsPage(fake, category=SettingsCategory.TYPING)

    def advanced(self, fake):
        return opened(DynamicSettingsPage(fake, category=SettingsCategory.ADVANCED))

    def test_the_quick_page_follows_a_change_made_elsewhere(self):
        key = "AutoCapitalizeAfterPunctuation"
        fake = FakeDBusHandler({key: "False"})
        page = DynamicSettingsPage(fake, category=SettingsCategory.QUICK)
        fake.values[key] = "True"
        page.refresh_status()
        self.assertTrue(page.control_for(key).isChecked())
        self.assertFalse(page.is_modified())

    def test_the_quick_typing_page_starts_with_the_savings(self):
        window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler())
        self.addCleanup(window.close)
        window.resize(900, 700)
        window.show()
        macros = window.show_page("macros")
        app.processEvents()
        quick = next(
            p
            for p in window._pages
            if p.findChild(QLabel, "SavingsNote") is None and getattr(p, "_savings_note", None)
        )

        def notes():
            return [w for w in macros.findChildren(QLabel, "SavingsNote") if not w.isHidden()]

        def top(widget):
            return widget.mapTo(macros, widget.rect().topLeft()).y()

        self.assertEqual(len(notes()), 1)
        self.assertIn("%", notes()[0].text())
        self.assertLess(top(notes()[0]), top(macros.cb_enable))
        quick.load_config()
        QCoreApplication.sendPostedEvents(None, QEvent.DeferredDelete)
        app.processEvents()
        self.assertEqual(len(notes()), 1)
        self.assertLess(top(notes()[0]), top(macros.cb_enable))

    def test_savings_follow_the_switches_and_the_input_method(self):
        fake = FakeDBusHandler()
        page = DynamicSettingsPage(fake, category=SettingsCategory.QUICK)

        def text():
            return [w.text() for w in page.findChildren(QLabel) if not w.isHidden()]

        note = page.findChild(QLabel, "SavingsNote")
        box = page.control_for("ShortFinals")
        self.assertIn("1%", note.text())
        box.setChecked(True)
        self.assertIn("4%", note.text())
        self.assertTrue(any("about 3% of the keys" in line for line in text()))
        self.assertTrue([line for line in text() if "khoog" in line])
        fake.values.update(InputMethod="VNI", ShortFinals="True")
        page.model.modified.clear()
        page.refresh_status()
        self.assertIn("4%", note.text())
        self.assertTrue([line for line in text() if "kho6g" in line])
        self.assertFalse([line for line in text() if "khoog" in line or "choose" in line])
        fake.values["InputMethod"] = "Telex + VNI"
        page.refresh_status()
        self.assertTrue(note.isHidden())
        self.assertFalse([line for line in text() if "%" in line])
        self.assertTrue([line for line in text() if "choose Telex or VNI" in line])
        self.assertTrue(shown(box) and box.isEnabled())

    def test_retone_note_follows_the_charset(self):
        page = opened(
            DynamicSettingsPage(
                FakeDBusHandler({"RetoneSelection": "True", "OutputCharset": "VIQR"}),
                category=SettingsCategory.ADVANCED,
            )
        )
        self.assertTrue(hint_shown(page, "RetoneNote"))
        page.control_for("RetoneSelection").setChecked(False)
        self.assertFalse(hint_shown(page, "RetoneNote"))

    def test_retone_note_follows_a_charset_saved_from_the_typing_page(self):
        fake = FakeDBusHandler({"RetoneSelection": "True", "OutputCharset": "Unicode"})
        page = opened(DynamicSettingsPage(fake, category=SettingsCategory.ADVANCED))
        self.assertFalse(hint_shown(page, "RetoneNote"))
        fake.values["OutputCharset"] = "VIQR"
        page.refresh_status()
        self.assertTrue(hint_shown(page, "RetoneNote"))

    def test_the_tone_and_retype_switches_left_the_typing_page(self):
        page = self.page(FakeDBusHandler())
        self.assertIsNone(page.control_for("RetoneSelection"))
        self.assertIsNone(page.control_for("RetypeAfterSwitch"))

    def test_the_notes_hide_without_fcitx5(self):
        fake = NoFcitx({"InputMethod": "Custom"})
        page = self.page(fake)
        self.assertTrue(hint_shown(page, "CustomKeymapHint"))
        fake.down = True
        page.refresh_status()
        self.assertFalse(hint_shown(page, "CustomKeymapHint"))

    def test_the_controls_follow_a_change_from_the_tray(self):
        fake = FakeDBusHandler({"AutoNonVnRestore": "True", "OutputCharset": "Unicode"})
        page = self.advanced(fake)
        written = dict(fake.values)
        fake.values.update(AutoNonVnRestore="False", OutputCharset="VIQR")
        written.update(AutoNonVnRestore="False", OutputCharset="VIQR")
        page.refresh_status()
        self.assertFalse(page.control_for("AutoNonVnRestore").isChecked())
        self.assertEqual(page.control_for("OutputCharset").currentData(), "VIQR")
        self.assertFalse(page.modified_values)
        self.assertEqual(fake.values, written)

    def test_a_choice_waiting_to_be_saved_is_not_overwritten(self):
        fake = FakeDBusHandler({"OutputCharset": "Unicode", "AutoNonVnRestore": "True"})
        page = self.advanced(fake)
        page.control_for("OutputCharset").setCurrentIndex(
            page.control_for("OutputCharset").findData("VIQR")
        )
        fake.values["AutoNonVnRestore"] = "False"
        page.refresh_status()
        self.assertEqual(page.control_for("OutputCharset").currentData(), "VIQR")
        self.assertTrue(page.control_for("AutoNonVnRestore").isChecked())

    def test_refreshing_keeps_the_page_widgets(self):
        page = self.advanced(FakeDBusHandler())
        control = page.control_for("AutoNonVnRestore")
        page.refresh_status()
        self.assertIs(page.control_for("AutoNonVnRestore"), control)


class WindowStatusTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        patcher = mock.patch.dict(os.environ, {"XDG_DATA_HOME": tmp.name})
        patcher.start()
        self.addCleanup(patcher.stop)

    def window(self, fake):
        window = NgoSenSettingsWindow(dbus_handler=fake)
        window.show()
        app.processEvents()
        self.addCleanup(window.close)
        window._build_all_pages()
        return window

    @staticmethod
    def show_another_page_and_back(window):
        row = window.sidebar.currentRow()
        window.sidebar.setCurrentRow(row + 1)
        window.sidebar.setCurrentRow(row)

    def test_the_custom_hint_goes_once_keys_were_added_elsewhere(self):
        fake = FakeDBusHandler({"InputMethod": "Custom"})
        window = self.window(fake)
        page = window.show_page("typing")
        self.assertTrue(hint_shown(page, "CustomKeymapHint"))
        fake.values["EnableCustomKeymap"] = "True"
        fake.sub_configs["custom_keymap"] = [{"Key": "q", "Value": "XoaDauThanh"}]
        self.show_another_page_and_back(window)
        self.assertFalse(hint_shown(page, "CustomKeymapHint"))

    def test_changing_page_saves_first_so_the_next_page_reads_the_change(self):
        fake = FakeDBusHandler({"AutoNonVnRestore": "True", "EnableDictionary": "True"})
        window = self.window(fake)
        advanced = window.show_page("advanced")
        advanced.control_for("AutoNonVnRestore").setChecked(False)
        self.assertTrue(window._save_timer.isActive())
        window.show_page("macros")
        self.assertEqual(fake.values["AutoNonVnRestore"], "False")
        words = next(p for p in window._pages if isinstance(p, DictEditorPage))
        words.load_data()
        self.assertIn(page_status.read(fake).label("AutoNonVnRestore"), words.status_line.text())

    def test_coming_back_to_the_window_reads_the_tray_change(self):
        fake = FakeDBusHandler({"EnableMacro": "True"})
        window = self.window(fake)
        page = next(p for p in window._pages if isinstance(p, MacroEditorPage))
        fake.values["EnableMacro"] = "False"
        with mock.patch.object(window, "isActiveWindow", return_value=True):
            app.sendEvent(window, QEvent(QEvent.ActivationChange))
        self.assertFalse(page.cb_enable.isChecked())
        self.assertFalse(page.status_line.isHidden())

    def test_a_status_line_is_not_a_search_result(self):
        window = self.window(FakeDBusHandler({"EnableMacro": "False"}))
        page = next(p for p in window._pages if isinstance(p, MacroEditorPage))
        window.search_field.setText(page.status_line.text())
        self.assertEqual(window.search_results.item(0).text(), "No settings found")

    def test_coming_back_updates_the_reset_button(self):
        fake = FakeDBusHandler({"EnableMacro": "True"})
        window = self.window(fake)
        with mock.patch.object(window, "update_reset_button_state") as update:
            with mock.patch.object(window, "isActiveWindow", return_value=True):
                app.sendEvent(window, QEvent(QEvent.ActivationChange))
        update.assert_called()

    def test_undo_and_the_defaults_refresh_the_lines(self):
        fake = FakeDBusHandler({"EnableMacro": "True"})
        window = self.window(fake)
        page = next(p for p in window._pages if isinstance(p, MacroEditorPage))
        page.cb_enable.setChecked(False)
        window.save_pending()
        self.assertFalse(page.status_line.isHidden())
        window.undo()
        self.assertTrue(page.status_line.isHidden())


class OldModeKeys(FakeDBusHandler):
    """An fcitx5 still running a Ngó Sen whose mode menu keys could be changed."""

    def get_config(self):
        config = super().get_config()
        config["metadata"][0][1].append(
            ["CycleModeKey", "List|Key", "Next Typing Style Hotkey", {}, {}]
        )
        return config


class OlderFcitxTest(unittest.TestCase):
    def test_the_line_names_a_restart_when_settings_are_missing(self):
        old = page_status.read(OlderFcitx())
        self.assertIn("Restart fcitx5", page_status.older_fcitx_line(old, SettingsCategory.CONVERT))
        self.assertEqual(page_status.older_fcitx_line(old, SettingsCategory.TYPING), "")
        self.assertEqual(page_status.older_fcitx_line(model_of({}), SettingsCategory.CONVERT), "")

    def test_the_line_names_a_restart_when_fcitx5_has_the_old_mode_keys(self):
        old = page_status.read(OldModeKeys())
        self.assertIn("Restart fcitx5", page_status.older_fcitx_line(old, SettingsCategory.PER_APP))
        self.assertEqual(page_status.older_fcitx_line(old, SettingsCategory.TYPING), "")
        current = page_status.read(FakeDBusHandler())
        self.assertEqual(page_status.older_fcitx_line(current, SettingsCategory.PER_APP), "")

    def test_the_convert_page_says_fcitx5_is_older(self):
        page = DynamicSettingsPage(OlderFcitx(), category=SettingsCategory.CONVERT)
        self.assertTrue(hint_shown(page, "OlderFcitxNote"))
        page = DynamicSettingsPage(FakeDBusHandler(), category=SettingsCategory.CONVERT)
        self.assertFalse(hint_shown(page, "OlderFcitxNote"))


if __name__ == "__main__":
    unittest.main()
