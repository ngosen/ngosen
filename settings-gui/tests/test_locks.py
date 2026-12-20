# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import unittest
from unittest import mock

# isort: off
from support import FakeDBusHandler, app, shown
from fake_fcitx import lock_groups, unlocker
from core.catalog import DEPENDS, MODE_SHORTCUT_KEYS, SETTINGS_MAP, locked_by
from core.settings_model import SettingsModel
from qtpy.QtCore import QPoint, Qt
from qtpy.QtTest import QTest
from qtpy.QtWidgets import QCheckBox, QFormLayout, QStyle
from ui.main_window import NgoSenSettingsWindow
from ui.pages.dynamic_settings import NARROW_WIDTH, DynamicSettingsPage, SettingsCategory
from ui.pages.emoji_page import EmojiPage
from ui.pages.macro_editor import MacroEditorPage

# isort: on

LOCK_GROUPS = lock_groups()
ALL_LOCKED = LOCK_GROUPS[0][0]


class LockedByTest(unittest.TestCase):
    def test_a_setting_without_a_dependency_is_never_locked(self):
        self.assertIsNone(locked_by("W2U", lambda _key: "False"))

    def test_locked_only_while_the_controller_holds_another_value(self):
        self.assertEqual(
            locked_by("EmojiBuiltinWords", {"EmojiSuggestions": "False"}.get), "EmojiSuggestions"
        )
        self.assertIsNone(locked_by("EmojiBuiltinWords", {"EmojiSuggestions": "True"}.get))
        self.assertEqual(
            locked_by("IconTheme", {"TrayIconKind": "Colour icon"}.get), "TrayIconKind"
        )
        self.assertIsNone(locked_by("IconTheme", {"TrayIconKind": "V / E"}.get))
        self.assertEqual(locked_by("TrayIconSize", {"TrayIconKind": "V / E"}.get), "TrayIconKind")
        self.assertIsNone(locked_by("TrayIconSize", {"TrayIconKind": "Colour icon"}.get))

    def test_the_macro_table_reads_its_switches_as_booleans(self):
        self.assertEqual(locked_by("TimeFormat", {"EnableMacro": False}.get), "EnableMacro")
        self.assertIsNone(locked_by("TimeFormat", {"EnableMacro": True}.get))

    def test_a_controller_fcitx5_does_not_report_locks_nothing(self):
        self.assertIsNone(locked_by("EmojiBuiltinWords", {}.get))

    def test_every_key_is_a_setting_fcitx5_reports(self):
        model = SettingsModel(FakeDBusHandler())
        model.load()
        for key, (controller, _needed) in DEPENDS.items():
            self.assertIn(key, model.metadata)
            self.assertIn(controller, model.metadata)

    def test_every_listed_setting_is_one_fcitx5_reports(self):
        model = SettingsModel(FakeDBusHandler())
        model.load()
        for groups in SETTINGS_MAP.values():
            for keys in groups.values():
                for key in keys:
                    self.assertIn(key, model.metadata)

    def test_a_lock_follows_the_chain_to_what_can_be_changed(self):
        def lock(**values):
            return locked_by("YahooEmoticons", values.get)

        on = {"EmojiSuggestions": "True"}
        self.assertEqual(lock(**on, EmojiBuiltinWords="False"), "EmojiBuiltinWords")
        self.assertIsNone(lock(**on, EmojiBuiltinWords="True"))

    def test_fixing_is_one_switch(self):
        listed = [
            key for groups in SETTINGS_MAP.values() for keys in groups.values() for key in keys
        ]
        for key in ("GuessFixStrength", "WideFixing"):
            self.assertNotIn(key, listed)
            self.assertNotIn(key, DEPENDS)

    def test_learning_needs_no_guessing(self):
        values = {"GuessDiacritics": "False", "FixTypos": "False"}
        self.assertIsNone(locked_by("LearnDiacritics", values.get))

    def test_fixing_alone_unlocks_what_it_shares_with_guessing(self):
        values = {"GuessDiacritics": "False", "FixTypos": "True", "LearnDiacritics": "True"}
        for key in (
            "LearnDiacritics",
            "GuessInTerminals",
            "PhraseSuggestions",
            "GuessSayings",
        ):
            self.assertIsNone(locked_by(key, values.get), key)

    def test_fixing_without_learning_unlocks_suggestions(self):
        values = {"GuessDiacritics": "False", "FixTypos": "True", "LearnDiacritics": "False"}
        for key in ("GuessInTerminals", "PhraseSuggestions", "GuessSayings"):
            self.assertIsNone(locked_by(key, values.get), key)

    def test_learning_alone_unlocks_suggestions(self):
        off = {"GuessDiacritics": "False", "FixTypos": "False"}
        for key in ("PhraseSuggestions", "GuessSayings"):
            self.assertIsNone(locked_by(key, {**off, "LearnDiacritics": "True"}.get), key)
            self.assertEqual(
                locked_by(key, {**off, "LearnDiacritics": "False"}.get), "GuessDiacritics"
            )

    def test_no_chain_comes_back_to_where_it_started(self):
        for key in DEPENDS:
            seen = [key]
            while seen[-1] in DEPENDS:
                seen.append(DEPENDS[seen[-1]][0])
                self.assertEqual(len(seen), len(set(seen)), seen)


class QtWindowLocksTest(unittest.TestCase):
    def window(self, values):
        window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler(values))
        window.show()
        app.processEvents()
        self.addCleanup(window.close)
        window._build_all_pages()
        return window

    @staticmethod
    def page_with(window, key):
        return next(
            p for p in window._pages if getattr(p, "control_for", lambda _k: None)(key) is not None
        )

    @staticmethod
    def reachable(page, key):
        """A mode key stays in place, greyed; any other locked setting is hidden."""
        control = page.control_for(key)
        return control.isEnabled() if key in MODE_SHORTCUT_KEYS else control.isVisibleTo(page)

    def test_every_locked_setting_is_out_of_the_way_and_opens_what_unlocks_it(self):
        for locked, _unlocked, keys in LOCK_GROUPS:
            window = self.window(locked)
            for key in keys:
                page = self.page_with(window, key)
                self.assertFalse(self.reachable(page, key), key)
                self.assertTrue(window.open_setting(key), key)
                self.assertIs(window.focusWidget(), page.control_for(unlocker(key)), key)

    def test_every_setting_shows_and_opens_itself_when_unlocked(self):
        for _locked, unlocked, keys in LOCK_GROUPS:
            window = self.window(unlocked)
            for key in keys:
                page = self.page_with(window, key)
                self.assertTrue(self.reachable(page, key), key)
                self.assertTrue(window.open_setting(key), key)
                self.assertIs(window.focusWidget(), page.control_for(key), key)

    def test_a_switch_turned_off_elsewhere_sends_the_user_to_it(self):
        window = self.window({"EmojiSuggestions": "True", "EmojiBuiltinWords": "True"})
        window.show_page("typing")
        window.dbus_handler.values["EmojiBuiltinWords"] = "False"
        self.assertTrue(window.open_setting("YahooEmoticons"))
        page = self.page_with(window, "YahooEmoticons")
        self.assertIs(window.focusWidget(), page.control_for("EmojiBuiltinWords"))

    def test_a_search_result_for_a_locked_setting_opens_what_unlocks_it(self):
        for locked, _unlocked, keys in LOCK_GROUPS:
            window = self.window(locked)
            box = window.search_results
            for key in keys:
                page = self.page_with(window, key)
                window.search_field.setText(self.shown_name(page, key))
                found = [
                    box.item(r)
                    for r in range(box.count())
                    if box.item(r).data(Qt.UserRole)[2] == key
                ]
                self.assertTrue(found, key)
                window.open_search_result(found[0])
                self.assertIs(window.focusWidget(), page.control_for(unlocker(key)), key)

    @staticmethod
    def shown_name(page, key):
        control = page.control_for(key)
        if isinstance(control, QCheckBox):
            return control.text()
        if isinstance(page, MacroEditorPage):
            label = page.time_label if key == "TimeFormat" else page.date_label
        else:
            label = page.shortcut_labels.get(key) or page.form.labelForField(page._fields[key])
        return label.text().rstrip(":")

    def test_a_hint_inside_a_hidden_card_opens_the_switch(self):
        window = self.window({"EnableMacro": "False"})
        window.search_field.setText("$TIME")
        window.open_search_result(window.search_results.item(0))
        page = self.page_with(window, "EnableMacro")
        self.assertIs(window.focusWidget(), page.control_for("EnableMacro"))

    def test_the_emoji_example_is_not_a_search_result(self):
        window = self.window({"EmojiSuggestions": "False"})
        page = self.page_with(window, "EmojiSuggestions")
        window.search_field.setText("Tab")
        box = window.search_results
        targets = [box.item(r).data(Qt.UserRole) for r in range(box.count())]
        inside = [t for t in targets if t and page._example.isAncestorOf(t[0])]
        self.assertEqual(inside, [])

    def test_a_search_result_whose_setting_is_gone_opens_its_label(self):
        window = self.window(ALL_LOCKED)
        window.search_field.setText("time format")
        item = window.search_results.item(0)
        self.page_with(window, "TimeFormat").controls.clear()
        window.open_search_result(item)
        self.assertEqual(window.search_field.text(), "")

    def test_a_form_label_finds_the_setting_inside_its_wrapper(self):
        window = self.window(ALL_LOCKED)
        page = self.page_with(window, "IconTheme")
        label = page.form.labelForField(page._fields["IconTheme"])
        window.search_field.setText(label.text().rstrip(":"))
        window.open_search_result(window.search_results.item(0))
        self.assertIs(window.focusWidget(), page.control_for("TrayIconKind"))


class QtPageLocksTest(unittest.TestCase):
    def test_a_controller_locks_and_unlocks_at_once(self):
        fake = FakeDBusHandler({"EmojiSuggestions": "True"})
        page = DynamicSettingsPage(fake, category=SettingsCategory.EMOJI)
        controller = page.control_for("EmojiSuggestions")
        locked = page.control_for("EmojiBuiltinWords")
        self.assertTrue(shown(locked))
        controller.setChecked(False)
        self.assertFalse(shown(locked))
        controller.setChecked(True)
        self.assertTrue(shown(locked))

    def test_turning_a_switch_on_does_not_move_it(self):
        page = DynamicSettingsPage(
            FakeDBusHandler({"GuessDiacritics": "False"}), category=SettingsCategory.GUESSING
        )
        page.resize(1100, 1100)
        page.show()
        self.addCleanup(page.close)
        app.processEvents()
        switch = page.control_for("GuessDiacritics")
        where = switch.mapTo(page, QPoint(0, 0))
        switch.setChecked(True)
        app.processEvents()
        self.assertEqual(switch.mapTo(page, QPoint(0, 0)), where)
        label = page.form.labelForField(page._fields["GuessDiacritics"])
        side = page.form.labelAlignment() & Qt.AlignHorizontal_Mask
        self.assertEqual(label.alignment() & Qt.AlignHorizontal_Mask, side)

    def test_a_narrow_page_leaves_its_labels_alone(self):
        page = DynamicSettingsPage(FakeDBusHandler(), category=SettingsCategory.TYPING)
        page.resize(550, 900)
        page.show()
        self.addCleanup(page.close)
        app.processEvents()
        self.assertEqual(page.form.rowWrapPolicy(), QFormLayout.WrapAllRows)
        label = page.form.labelForField(page._fields["AutoNonVnRestore"])
        self.assertEqual(label.minimumWidth(), 0)
        self.assertEqual(label.alignment() & Qt.AlignHorizontal_Mask, Qt.AlignLeft)

    def test_rows_that_can_appear_count_toward_the_width(self):
        # Side by side at any page width, so the test does not depend on how wide the font is.
        narrow_width = mock.patch("ui.pages.dynamic_settings.NARROW_WIDTH", 0)
        narrow_width.start()
        self.addCleanup(narrow_width.stop)
        # A long example makes the row the switch hides the widest on the page.
        many = mock.patch("ui.pages.emoji_page.EXAMPLE_EMOJI", ("😂", "🤣", "😄") * 3)
        many.start()
        self.addCleanup(many.stop)
        page = EmojiPage(FakeDBusHandler({"EmojiSuggestions": "False"}))
        page.resize(1100, 900)
        page.show()
        self.addCleanup(page.close)
        app.processEvents()
        hidden = page.container.minimumSizeHint().width()
        switch = page.control_for("EmojiSuggestions")
        switch.setChecked(True)
        shown_all = page.container.minimumSizeHint().width()
        switch.setChecked(False)
        self.assertLess(hidden + 4, shown_all)
        # A viewport that fits the page only while the rows are hidden.
        target = shown_all - 2
        page.resize(1100, 400)
        app.processEvents()
        page.resize(page.width() + target - page.scroll.viewport().width(), 400)
        app.processEvents()
        # Only the vertical scroll bar narrows the viewport.
        self.assertEqual(page.scroll.viewport().width(), target)
        switch.setChecked(True)
        app.processEvents()
        self.assertFalse(page.scroll.horizontalScrollBar().isVisible())

    def test_a_rebuilt_page_keeps_its_layout(self):
        page = self.emoji_page_between_widths()
        policy = page.form.rowWrapPolicy()
        page.load_config()
        app.processEvents()
        self.assertEqual(page.form.rowWrapPolicy(), policy)

    def test_a_scroll_bar_turning_up_does_not_overflow_the_page(self):
        page = EmojiPage(FakeDBusHandler({"EmojiSuggestions": "False"}))
        self.addCleanup(page.close)
        page.show()
        page.search.setText("no emoji has this word")
        page._apply_filter()
        page.resize(2000, 2000)
        app.processEvents()
        # Just wide enough for labels beside their fields, and as tall as the closed page.
        border = page.width() - page.scroll.viewport().width()
        width = max(page._side_by_side_width + border + 1, NARROW_WIDTH)
        page.resize(width, 2000)
        app.processEvents()
        page.resize(
            width,
            page.container.sizeHint().height() + page.height() - page.scroll.viewport().height(),
        )
        app.processEvents()
        self.assertFalse(page.scroll.verticalScrollBar().isVisible())
        bar = page.style().pixelMetric(QStyle.PM_ScrollBarExtent)
        self.assertLess(page.scroll.viewport().width() - bar, page._side_by_side_width)
        page.control_for("EmojiSuggestions").setChecked(True)
        app.processEvents()
        self.assertFalse(page.scroll.horizontalScrollBar().isVisible())

    def emoji_page_between_widths(self):
        page = EmojiPage(FakeDBusHandler({"EmojiSuggestions": "False"}))
        page.resize(1100, 400)
        page.show()
        self.addCleanup(page.close)
        app.processEvents()
        switch = page.control_for("EmojiSuggestions")
        switch.setChecked(True)
        shown_all = page.container.minimumSizeHint().width()
        switch.setChecked(False)
        page.resize(page.width() + shown_all - 2 - page.scroll.viewport().width(), 400)
        app.processEvents()
        return page

    def test_a_locked_setting_keeps_its_value(self):
        fake = FakeDBusHandler({"EmojiSuggestions": "True", "EmojiBuiltinWords": "True"})
        page = DynamicSettingsPage(fake, category=SettingsCategory.EMOJI)
        page.control_for("EmojiSuggestions").setChecked(False)
        self.assertTrue(page.control_for("EmojiBuiltinWords").isChecked())
        self.assertNotIn("EmojiBuiltinWords", page.modified_values)

    def test_locks_follow_a_reload_and_the_defaults(self):
        fake = FakeDBusHandler({"EmojiSuggestions": "False"})
        page = DynamicSettingsPage(fake, category=SettingsCategory.EMOJI)
        self.assertFalse(shown(page.control_for("EmojiBuiltinWords")))
        page.restore_defaults()
        self.assertTrue(shown(page.control_for("EmojiBuiltinWords")))
        page.load_data()
        self.assertFalse(shown(page.control_for("EmojiBuiltinWords")))

    def test_a_mode_key_and_its_label_lock_with_the_mode(self):
        fake = FakeDBusHandler({"ShowModeEmoji": "True"})
        page = DynamicSettingsPage(fake, category=SettingsCategory.MODES)
        page.control_for("ShowModeEmoji").setChecked(False)
        self.assertFalse(page.control_for("ShortcutEmoji").isEnabled())
        self.assertFalse(page.shortcut_labels["ShortcutEmoji"].isEnabled())
        self.assertTrue(page.control_for("ShowModeEmoji").isEnabled())

    def test_the_mode_keys_wait_for_a_reload_after_an_outside_change(self):
        fake = FakeDBusHandler({"ShowModeEmoji": "False"})
        page = DynamicSettingsPage(fake, category=SettingsCategory.MODES)
        self.addCleanup(page.close)
        fake.values["ShowModeEmoji"] = "True"
        page.refresh_status()
        # The key buttons are not redrawn here, so the checkbox beside them is not either.
        self.assertFalse(page.control_for("ShowModeEmoji").isChecked())

    def test_hiding_a_mode_ends_its_key_conflict(self):
        fake = FakeDBusHandler({"ShortcutPreedit": "w", "ShortcutEmoji": "w"})
        page = DynamicSettingsPage(fake, category=SettingsCategory.MODES)
        self.assertTrue(page.has_validation_errors())
        page.control_for("ShowModeEmoji").setChecked(False)
        self.assertFalse(page.has_validation_errors())

    def test_tab_skips_a_locked_setting(self):
        off = ("GuessDiacritics", "FixTypos", "LearnDiacritics")
        fake = FakeDBusHandler({key: "False" for key in off})
        page = DynamicSettingsPage(fake, category=SettingsCategory.GUESSING)
        self.assertFalse(shown(page.control_for("GuessSayings")))
        page.resize(750, 500)
        page.show()
        self.addCleanup(page.close)
        app.processEvents()
        controller = page.control_for("GuessDiacritics")
        controller.setFocus(Qt.OtherFocusReason)
        QTest.keyClick(controller, Qt.Key_Tab)
        self.assertIs(page.focusWidget(), page.control_for("FixTypos"))

    def test_the_macro_switch_locks_what_depends_on_it(self):
        page = MacroEditorPage(FakeDBusHandler({"EnableMacro": "True"}))
        locked = (
            page.cb_capitalize,
            page.cb_enable_off_mode,
            page.input_time_format,
            page.input_date_format,
            page.time_label,
            page.date_label,
        )
        self.assertTrue(all(shown(w) for w in locked))
        page.cb_enable.setChecked(False)
        self.assertFalse(any(shown(w) for w in locked))
        self.assertTrue(shown(page.cb_enable))
        self.assertTrue(shown(page.input_key))
        page.cb_enable.setChecked(True)
        self.assertTrue(all(shown(w) for w in locked))

    def test_the_macro_locks_follow_a_reload_and_the_defaults(self):
        fake = FakeDBusHandler({"EnableMacro": "False"})
        page = MacroEditorPage(fake)
        self.assertFalse(shown(page.input_time_format))
        page.restore_defaults()
        self.assertTrue(shown(page.input_time_format))
        page.load_data()
        self.assertFalse(shown(page.input_time_format))

    def test_the_formats_sit_right_under_the_macro_switches(self):
        page = MacroEditorPage(FakeDBusHandler())
        page.resize(750, 900)
        page.show()
        self.addCleanup(page.close)
        app.processEvents()
        self.assertLess(
            page.input_time_format.mapToGlobal(page.rect().topLeft()).y(),
            page.table.mapToGlobal(page.rect().topLeft()).y(),
        )


if __name__ == "__main__":
    unittest.main()
