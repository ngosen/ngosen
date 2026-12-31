# SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""
Main window assembling all configuration tabs with a modern layout.
"""

import os
from datetime import datetime

from core.brand import BIAN_ICON
from core.catalog import SUBPAGES, locked_by
from core.dbus_handler import NgoSenDBusHandler
from i18n import _
from qtpy.QtCore import QEvent, QObject, Qt, QTimer
from qtpy.QtGui import QIcon, QKeySequence
from qtpy.QtWidgets import (
    QApplication,
    QCheckBox,
    QFileDialog,
    QFrame,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QListWidget,
    QListWidgetItem,
    QMainWindow,
    QMessageBox,
    QPushButton,
    QScrollArea,
    QShortcut,
    QStackedWidget,
    QStyle,
    QTabWidget,
    QVBoxLayout,
    QWidget,
)

from core import (
    backup,
    check_reminder,
    defaults,
    macro_templates,
    page_status,
    settings_snapshot,
)
from ui import brand, search
from ui.components import without_auto_capitals
from ui.confirm import confirm
from ui.message_bar import MessageBar

try:
    from version import __version__
except ImportError:
    __version__ = "dev version"

# Lazy loading pages on demand


# How long a page may still be settling its height after a setting was opened on it.
SETTLE_MS = 300


class _InView(QObject):
    """Scrolls to a widget again each time its page changes height, for a short while.

    A group just opened has no height yet, and hints fit their height to their width over several
    passes, each of which moves what is below them. It goes with the widget.
    """

    def __init__(self, scroll, target):
        super().__init__(target)
        self._scroll = scroll
        scroll.ensureWidgetVisible(target)
        scroll.verticalScrollBar().rangeChanged.connect(self._follow)
        done = QTimer(self, singleShot=True, interval=SETTLE_MS)
        done.timeout.connect(self.deleteLater)
        done.start()

    def _follow(self, _low, _high):
        self._scroll.ensureWidgetVisible(self.parent())


class NgoSenSettingsWindow(QMainWindow):
    """Main entry window for the Ngó Sen settings."""

    def __init__(self, dbus_handler=None):
        super().__init__()
        self.setWindowTitle(_("Ngó Sen Settings"))

        self.dbus_handler = dbus_handler or NgoSenDBusHandler()
        self._pages = []
        self._page_rows = {}
        self._page_titles = {}
        self._page_names = {}
        # Whether an app has something of its own that Defaults clears, as fcitx5 last said.
        self._per_app_in_use = False
        # Saves once typing pauses instead of on every key in a text field.
        self._save_timer = QTimer(self)
        self._save_timer.setSingleShot(True)
        self._save_timer.setInterval(400)
        self._save_timer.timeout.connect(self.save_pending)
        self._undo_to = None
        self._undo_fix = None
        self._check_item = None

        self._setup_ui()
        self._setup_window_size()
        self.update_reset_button_state()
        # Defaults also resets pages not opened yet, so the button must see what they hold.
        QTimer.singleShot(0, self._check_all_pages)
        if not self.dbus_handler.get_config():
            self._show_message(_("Cannot reach fcitx5, so changes will not be saved."), error=True)

    def update_reset_button_state(self):
        self.btn_reset.setEnabled(
            self._per_app_in_use
            or any(
                (hasattr(p, "is_modified_from_default") and p.is_modified_from_default())
                or (hasattr(p, "is_modified") and p.is_modified())
                for p in self._pages
            )
        )

    def per_app_changed(self):
        """A page changed what an app has of its own: the other pages and Defaults follow."""
        self._refresh_statuses()
        self.read_per_app()

    def read_per_app(self):
        """Reads again what apps have of their own, after the tray menu or a page changed it."""
        self._per_app_in_use = defaults.per_app_in_use(self.dbus_handler)
        self.update_reset_button_state()

    def _setup_ui(self):
        central_widget = QWidget()
        self.setCentralWidget(central_widget)

        main_v_layout = QVBoxLayout(central_widget)
        main_v_layout.setContentsMargins(0, 0, 0, 0)
        main_v_layout.setSpacing(0)

        main_h_layout = QHBoxLayout()
        main_h_layout.setContentsMargins(0, 0, 0, 0)
        main_h_layout.setSpacing(0)

        self.sidebar = QListWidget()
        self.sidebar.setObjectName("Sidebar")
        self.sidebar.setFrameShape(QFrame.NoFrame)
        self.sidebar.setSpacing(3)

        self.content_stack = QStackedWidget()

        main_h_layout.addWidget(self._setup_navigation())
        content = QVBoxLayout()
        content.setSpacing(0)
        # Shown above a page opened from a row of another, to go back to that one.
        back = QIcon.fromTheme("go-previous", self.style().standardIcon(QStyle.SP_ArrowBack))
        self.back_button = QPushButton(back, "")
        self.back_button.setFlat(True)
        self.back_button.setContentsMargins(0, 0, 0, 0)
        self.back_button.clicked.connect(self._go_back)
        self.back_button.hide()
        content.addWidget(self.back_button, 0, Qt.AlignLeft)
        content.addWidget(self.content_stack, 1)
        main_h_layout.addLayout(content, 1)

        main_v_layout.addLayout(main_h_layout, 1)

        # Bottom Bar
        self._setup_bottom_bar(main_v_layout)

        self.message_bar = MessageBar(self.content_stack, self.undo)
        self.message_label = self.message_bar.label
        self.btn_undo = self.message_bar.undo_button

        # Pages Mapping
        self.templates = None
        self._setup_pages()
        self._fit_navigation()

        self.sidebar.currentRowChanged.connect(self._on_sidebar_changed)
        self.sidebar.setCurrentRow(0)

    def _setup_navigation(self):
        column = QWidget()
        column.setFixedWidth(200)
        self._navigation = column
        layout = QVBoxLayout(column)
        layout.setContentsMargins(10, 12, 0, 0)
        layout.setSpacing(4)

        # No logo here: the window manager already draws the app icon in the title bar above.
        header = QHBoxLayout()
        wordmark = QLabel("Ngó Sen")
        wordmark.setObjectName("Wordmark")
        wordmark.setFont(brand.sized_font(22))
        header.addWidget(wordmark)
        header.addStretch()
        layout.addLayout(header)
        layout.addSpacing(6)

        self.search_field = QLineEdit()
        without_auto_capitals(self.search_field)
        self.search_field.setPlaceholderText(_("Search settings"))
        self.search_field.setClearButtonEnabled(True)
        self.search_field.textChanged.connect(self._on_search)
        self.search_field.returnPressed.connect(self._open_first_result)
        find = QShortcut(QKeySequence.Find, self)
        find.activated.connect(self.search_field.setFocus)
        find.activated.connect(self.search_field.selectAll)
        layout.addWidget(self.search_field)

        self.search_results = QListWidget()
        self.search_results.setFrameShape(QFrame.NoFrame)
        self.search_results.setWordWrap(True)
        self.search_results.itemActivated.connect(self.open_search_result)
        self.search_results.itemClicked.connect(self.open_search_result)
        self.search_results.hide()

        layout.addWidget(self.sidebar, 1)
        layout.addWidget(self.search_results, 1)
        return column

    def _on_search(self, text):
        searching = bool(text.strip())
        self.sidebar.setVisible(not searching)
        self.search_results.setVisible(searching)
        self.search_results.clear()
        if not searching:
            return
        self._build_all_pages()
        pages = [
            p for p in self._pages if isinstance(p, QWidget) and getattr(p, "searchable", True)
        ]
        for label, target, page, key in search.find(pages, text):
            item = QListWidgetItem(f"{label} — {self._page_titles[page]}")
            item.setData(Qt.UserRole, (target, page, key))
            self.search_results.addItem(item)
        if not self.search_results.count():
            item = QListWidgetItem(_("No settings found"))
            item.setFlags(Qt.NoItemFlags)
            self.search_results.addItem(item)

    def _open_first_result(self):
        item = self.search_results.item(0)
        if item and item.data(Qt.UserRole):
            self.open_search_result(item)

    def open_search_result(self, item):
        """Shows the page and tab holding a found setting and puts the focus on it."""
        found = item.data(Qt.UserRole)
        if not found:
            return
        target, page, key = found
        self.search_field.clear()
        if self._opens_input_method_instead(page):
            return
        # Showing the page first lets it catch up with fcitx5, which can hide the target.
        self._select(page)
        self.reveal((self._control_to_open(page, key) if key else None) or target, page)

    def _select(self, page):
        self.sidebar.setCurrentRow(self._page_rows[page])
        tabs = self.content_stack.currentWidget()
        if isinstance(tabs, QTabWidget):
            tabs.setCurrentWidget(page)

    def reveal(self, target, page):
        """Shows the page and tab holding a widget, scrolls to it and puts the focus on it."""
        self._select(page)
        getattr(page, "open_group_of", lambda _widget: None)(target)
        parent = target.parentWidget()
        while parent and not isinstance(parent, QScrollArea):
            parent = parent.parentWidget()
        if parent:
            _InView(parent, target)
        target.setFocus(Qt.OtherFocusReason)

    def open_setting(self, key):
        """Shows the control of a setting, as the What's new page's buttons do.

        Returns False for a key no page renders; raising here would abort the window.
        """
        self._build_all_pages()
        for page in self._pages:
            control = getattr(page, "control_for", lambda _key: None)(key)
            if control is not None:
                if self._opens_input_method_instead(page):
                    return True
                self._select(page)
                self.reveal(self._control_to_open(page, key), page)
                return True
        return False

    @staticmethod
    def _control_to_open(page, key):
        # The dictionary and keymap pages hold their switch alone.
        if not hasattr(page, "control_for"):
            return None
        # A locked control takes no focus, so the user lands on what unlocks it.
        return page.control_for(locked_by(key, page.value_of) or key)

    def _show_bian_entry(self):
        """The BiAn page is in the sidebar while anything types BiAn; returns whether it is."""
        row, _index = self._page_names["bian"]
        model = page_status.read(self.dbus_handler)
        if model is None:
            # fcitx5 is restarting and says nothing about the input method.
            return not self.sidebar.item(row).isHidden()
        used = page_status.types_bian(model)
        self.sidebar.item(row).setHidden(not used)
        if not used and self.sidebar.currentRow() == row:
            self.show_page("typing")
        return used

    def _opens_input_method_instead(self, page):
        """Leads to the input method for a setting of the BiAn page while that page is hidden."""
        row, _index = self._page_names["bian"]
        if self._page_rows.get(page) != row or self._show_bian_entry():
            return False
        self.open_setting("InputMethod")
        return True

    def show_page(self, name):
        """Shows the page registered under `name` and returns it."""
        if name == "bian":
            # The page shows once BiAn is saved, which waits for a pause after choosing it.
            if self._save_timer.isActive():
                self.save_pending()
            if not self._show_bian_entry():
                self.open_setting("InputMethod")
                return self.content_stack.currentWidget()
        row, index = self._page_names[name]
        self.sidebar.setCurrentRow(row)
        widget = self.content_stack.currentWidget()
        if not isinstance(widget, QTabWidget):
            return widget
        widget.setCurrentIndex(index)
        return widget.widget(index)

    def show_tips(self):
        self.show_page("whats-new").show_tips()

    def start_on(self, page, after_install=False, app=""):
        """Opens on `page`, or on Check my machine when that is due; only the latter counts an open."""
        if page:
            shown = self.show_page(page)
            if app and page == "per-app":
                shown.open_app(app)
        else:
            # After the window shows, so the check does not hold it back.
            QTimer.singleShot(0, lambda: self.open_check_if_due(always=after_install))

    def open_check_if_due(self, path=None, always=False):
        """Lands on Check my machine the first time, and while a step that stops typing is undone."""
        page = self._page_for_item(self._check_item) if self._check_item else None
        if page is None:
            return
        due = check_reminder.should_open(page.found, path or check_reminder.state_file())
        if due or always:
            self.show_page("check")

    def _build_all_pages(self):
        # Pages are built when first opened; reset and search need all of them.
        for row in range(self.sidebar.count()):
            self._page_for_item(self.sidebar.item(row))

    def _check_all_pages(self):
        self._build_all_pages()
        self.read_per_app()

    def _setup_bottom_bar(self, layout):
        container = QFrame()
        container.setObjectName("BottomBar")
        self.bottom_bar = container
        bar_layout = QHBoxLayout(container)
        bar_layout.setContentsMargins(20, 12, 20, 12)
        bar_layout.setSpacing(10)

        bar_layout.addSpacing(180)

        self.btn_reset = QPushButton(QIcon.fromTheme("edit-undo"), _("Restore &defaults…"))
        self.btn_reset.clicked.connect(self.on_restore_defaults)
        bar_layout.addWidget(self.btn_reset)

        bar_layout.addStretch()

        btn_backup = QPushButton(QIcon.fromTheme("document-save-as"), _("Back U&p…"))
        btn_backup.clicked.connect(self.on_export_backup)
        bar_layout.addWidget(btn_backup)
        btn_restore = QPushButton(QIcon.fromTheme("document-open"), _("Res&tore…"))
        btn_restore.clicked.connect(self.on_restore_backup)
        bar_layout.addWidget(btn_restore)
        self._bottom_buttons = [self.btn_reset, btn_backup, btn_restore]

        layout.addWidget(container)

    def _show_message(self, text, undo=False, error=False, keep=False, action=None):
        self._undo_fix = None
        self.message_bar.show_message(text, undo=undo, error=error, keep=keep, action=action)

    def _setup_pages(self):
        def create_typing():
            from core import whats_new_content
            from ui.pages.dynamic_settings import DynamicSettingsPage, SettingsCategory

            return DynamicSettingsPage(
                self.dbus_handler,
                category=SettingsCategory.TYPING,
                tip=whats_new_content.random_tip(),
                on_tip=self.show_tips,
                open_page=self.show_page,
            )

        def create_bian():
            from ui.pages.dynamic_settings import DynamicSettingsPage, SettingsCategory

            return DynamicSettingsPage(self.dbus_handler, category=SettingsCategory.BIAN)

        def create_quick():
            from ui.pages.dynamic_settings import DynamicSettingsPage, SettingsCategory
            from ui.pages.macro_editor import MacroEditorPage

            macros = MacroEditorPage(
                self.dbus_handler, open_templates=lambda: self.show_page("templates")
            )
            quick = DynamicSettingsPage(
                self.dbus_handler, category=SettingsCategory.QUICK, embedded=True
            )
            macros.add_section(quick)
            return macros, quick

        def create_templates():
            from ui.pages.macro_templates import MacroTemplatesPage

            row, _index = self._page_names["quick"]
            self.templates = MacroTemplatesPage(self._page_for_item(self.sidebar.item(row)))
            return self.templates

        def create_dict():
            from ui.pages.dict_editor import DictEditorPage

            return DictEditorPage(self.dbus_handler)

        def create_learned():
            from ui.pages.learned_page import LearnedPage

            return LearnedPage(self.dbus_handler)

        def create_keymap():
            from ui.pages.keymap_editor import KeymapEditorPage

            return KeymapEditorPage(self.dbus_handler)

        def create_per_app():
            from ui.pages.dynamic_settings import DynamicSettingsPage, SettingsCategory
            from ui.pages.per_app import PerAppPage

            per_app = PerAppPage(self.dbus_handler)
            keys = DynamicSettingsPage(
                self.dbus_handler, category=SettingsCategory.PER_APP, embedded=True
            )
            per_app.add_section(keys)
            return per_app, keys

        def create_convert():
            from ui.pages.dynamic_settings import DynamicSettingsPage, SettingsCategory

            return DynamicSettingsPage(self.dbus_handler, category=SettingsCategory.CONVERT)

        def create_advanced():
            from ui.pages.dynamic_settings import DynamicSettingsPage, SettingsCategory

            return DynamicSettingsPage(
                self.dbus_handler, category=SettingsCategory.ADVANCED, open_page=self.show_page
            )

        def create_about():
            from ui.pages.about import AboutPage

            return AboutPage(self.dbus_handler)

        def create_check():
            from ui.pages.check import CheckPage

            return CheckPage(
                self.dbus_handler, __version__, self.show_check_message, self._show_count
            )

        def create_whats_new():
            from ui.pages.whats_new import WhatsNewPage

            return WhatsNewPage(self.open_setting, self.show_page)

        self._add_page(_("Typing"), "input-keyboard", (None, create_typing), names=["typing"])
        self._add_page(
            _("BiAn typing"),
            None,
            (None, create_bian),
            names=["bian"],
        )
        entry = self.sidebar.item(self._page_names["bian"][0])
        brand.follow_theme(
            self.sidebar,
            lambda sidebar: entry.setIcon(brand.symbolic_icon(BIAN_ICON, sidebar.palette())),
        )
        self._add_page(
            _("Quick typing"),
            ("media-seek-forward", "media-seek-forward-symbolic"),
            (None, create_quick),
            names=["quick", "macros"],
        )
        self._add_page(
            _("Advanced"),
            ("configure", "preferences-other-symbolic", "preferences-system"),
            (None, create_advanced),
            names=["advanced"],
        )
        self._add_page(
            _("Per app"),
            ("view-list-details", "view-list-symbolic"),
            (None, create_per_app),
            names=["per-app"],
        )
        self._add_page(
            _("Convert"),
            ("view-refresh", "view-refresh-symbolic"),
            (None, create_convert),
            names=["convert"],
        )
        self._add_page(
            _("What's new & tips"),
            ("dialog-information", "help-about-symbolic"),
            (None, create_whats_new),
            names=["whats-new"],
            bottom_bar=False,
        )
        self._add_page(
            _("Check my machine"),
            ("emblem-system", "emblem-system-symbolic", "preferences-system"),
            (None, create_check),
            names=["check"],
            bottom_bar=False,
        )
        # Opened from rows of the Advanced page, so out of the sidebar.
        self._add_page(
            _("Dictionary & keymap"),
            None,
            (_("Dictionary"), create_dict),
            (_("Keymap"), create_keymap),
            names=["dictionary", "keymap"],
        )
        self._add_page(
            _("Learned words"), None, (None, create_learned), names=["learned"], bottom_bar=False
        )
        self._add_page(
            _("Your macros"), None, (None, create_templates), names=["templates"], bottom_bar=False
        )
        self._add_page(
            _("About"),
            ("help-about", "help-about-symbolic", "dialog-information"),
            (None, create_about),
            names=["about"],
            bottom_bar=False,
        )

    def on_restore_defaults(self):
        """Resets all settings to their default values."""
        from core.settings_model import SettingsModel

        # The key the user just set is read back, so it must not wait for the timer. A reset after
        # a failed save would put back the old value of a setting it keeps, such as learning.
        if self.save_pending() is False:
            return
        model = SettingsModel(self.dbus_handler)
        model.load()
        question = _("Restore all settings to defaults?")
        if confirm(
            self,
            _("Confirm Reset"),
            f"{question}\n\n{defaults.warning(model)}",
            _("&Restore defaults"),
        ):
            self._replace_all(
                lambda: defaults.restore(self.dbus_handler),
                _("Defaults restored."),
                _("Could not restore every default. Check that fcitx5 is running."),
            )

    def _replace_all(self, write, done, failed, note=None, with_kept=False):
        """Runs a write that changes every page, with Undo back to what fcitx5 held just before.
        note() gives a line to add once the write is done. with_kept says that the write replaces
        the chat abbreviations turned off."""
        # Without it there is no way back from the write.
        before = settings_snapshot.take(self.dbus_handler, with_kept=with_kept)
        if before is None:
            self._show_message(failed, error=True)
            return
        ok = write()
        # Learned words go in only once the settings did, as Undo cannot take them out.
        extra = note() if note and ok else ""
        # Even a partial write changed fcitx5, so the pages show what it holds and undo stays.
        self.reload_pages()
        self._undo_to = settings_snapshot.without_untouched_apps(self.dbus_handler, before)
        # Undo is the only way back from replacing whole lists, so it stays until closed.
        line = " ".join(filter(None, [done if ok else failed, extra]))
        self._show_message(line, undo=True, error=not ok, keep=True)

    def _modified_pages(self):
        return [p for p in self._pages if hasattr(p, "is_modified") and p.is_modified()]

    def on_changed(self):
        """Saves the change once the user pauses."""
        self.update_reset_button_state()
        if self._modified_pages():
            self._save_timer.start()

    def save_pending(self):
        """Saves every changed page now; one saved message covers them all. False if one failed."""
        self._save_timer.stop()
        pages = self._modified_pages()
        if not pages:
            return
        label = None
        if len(pages) == 1:
            page = pages[0]
            label = page.change_label() if hasattr(page, "change_label") else None
            label = label or self._page_titles.get(page)
        # Taken now, since fcitx5 remembers app modes while the window is open.
        kept = any(getattr(page, "keeps_words_on_save", lambda: False)() for page in pages)
        before = settings_snapshot.take(self.dbus_handler, with_kept=kept)
        for page in pages:
            if page.save_data() is False:
                # Show what fcitx5 kept, so the window does not suggest an unsaved change took.
                if self.dbus_handler.get_config():
                    self.reload_pages()
                self._show_message(_("Could not save. Check that fcitx5 is running."), error=True)
                return False
        self._undo_to = settings_snapshot.without_untouched_apps(self.dbus_handler, before)
        text = _("Saved “{}”.").format(label) if label else _("Saved.")
        self._show_message(text, undo=before is not None)
        self._refresh_statuses()
        self.update_reset_button_state()

    def _refresh_statuses(self):
        self._show_bian_entry()
        for page in self._pages:
            if hasattr(page, "read_again") and page.read_again():
                continue
            if hasattr(page, "refresh_status"):
                page.refresh_status()

    def changeEvent(self, event):
        super().changeEvent(event)
        # The tray menu and the other pages can change what a status line says.
        if event.type() == QEvent.ActivationChange and self.isActiveWindow():
            self._refresh_statuses()
            self.read_per_app()
            self.update_reset_button_state()

    def show_check_message(self, text, undo):
        """A message from the check page, with Undo when its fix can be taken back."""
        self.show_page_message(text, undo)

    def show_page_message(self, text, undo=None, error=False, action=None, keep=False, brief=False):
        """A message about a change a page saved itself; undo() returns whether it worked.

        One with Undo stays until closed unless it is `brief`."""
        self._undo_to = None
        keep = keep or (undo is not None and not brief)
        self._show_message(text, undo=undo is not None, error=error, keep=keep, action=action)
        self._undo_fix = undo

    def _show_count(self, count):
        self.check_badge.setText(str(count))
        self.check_badge.setVisible(count > 0)
        self.check_badge.setAccessibleName(_("Steps left to fix: {}").format(count))

    def undo(self):
        """Puts back the settings from before the last save, or the last fix."""
        if self._undo_fix is not None:
            # A page's own Undo leaves the other changes waiting to save.
            result = self._undo_fix()
            if self.templates:
                self.templates.sync()
            # A text says what the undo could not put back.
            if isinstance(result, str):
                self._show_message(result)
            elif result:
                self._show_message(_("Change undone."))
            else:
                text = _("Could not undo. Check that fcitx5 is running.")
                self.show_page_message(text, undo=self._undo_fix, error=True)
            return
        self._save_timer.stop()
        if self._undo_to is None:
            return
        if not settings_snapshot.restore(self.dbus_handler, self._undo_to):
            self._show_message(_("Could not undo. Check that fcitx5 is running."), error=True)
            return
        self._undo_to = None
        self.reload_pages()
        self._show_message(_("Change undone."))

    def reload_pages(self):
        """Shows the saved settings again after they changed outside the pages."""
        for page in self._pages:
            if hasattr(page, "load_data"):
                page.load_data()
            elif hasattr(page, "load_config"):
                page.load_config()
        self.read_per_app()
        self._refresh_statuses()

    def ask_with_learned(self):
        """Whether the backup takes what Đoán dấu learned, None when cancelled. Unticked at first:
        a backup is often handed to others, and learned words can show what was typed."""
        box = QMessageBox(self)
        box.setWindowTitle(_("Export Backup"))
        box.setText(_("Back up all settings to a file."))
        box.setInformativeText(
            _(
                "What Đoán dấu learned can show sentences you typed. Leave it out of a file you"
                " give to others."
            )
        )
        tick = QCheckBox(_("Include what Đoán dấu learned"))
        box.setCheckBox(tick)
        box.setStandardButtons(QMessageBox.Ok | QMessageBox.Cancel)
        box.setDefaultButton(QMessageBox.Ok)
        if box.exec() != QMessageBox.Ok:
            return None
        return tick.isChecked()

    def on_export_backup(self):
        with_learned = self.ask_with_learned()
        if with_learned is None:
            return
        name = f"ngosen-backup-{datetime.now():%Y%m%d-%H%M%S}.json"
        path, _filter = QFileDialog.getSaveFileName(
            self,
            _("Export Backup"),
            os.path.join(os.path.expanduser("~"), name),
            _("JSON Backup (*.json);;All Files (*)"),
        )
        if path:
            self.export_backup(path, with_learned)

    def export_backup(self, path, with_learned=False):
        self.save_pending()
        try:
            backup.export(self.dbus_handler, path, with_learned)
        except (OSError, ValueError) as e:
            self._show_message(_("Failed to export backup:\n") + str(e), error=True)
            return
        self._show_message(_("Backed up to {}.").format(path))

    def on_restore_backup(self):
        path, _filter = QFileDialog.getOpenFileName(
            self,
            _("Select Backup File"),
            os.path.expanduser("~"),
            _("JSON Backup (*.json);;All Files (*)"),
        )
        if path:
            self.restore_backup(path)

    def restore_backup(self, path):
        """Applies a backup at once; Undo puts back what was there before."""
        self.save_pending()
        try:
            data = backup.load(path)
        except (OSError, ValueError) as e:
            self._show_message(_("Failed to open backup file:\n") + str(e), error=True)
            return
        refusal = backup.refusal(self.dbus_handler, data)
        if refusal:
            self._show_message(refusal, error=True)
            return
        self._replace_all(
            lambda: backup.apply(self.dbus_handler, data),
            backup.restored_line(path, data),
            _("Could not restore. Check that fcitx5 is running."),
            lambda: backup.learned_note(self.dbus_handler, data),
            with_kept="kept_shorthand" in data,
        )

    def closeEvent(self, event):
        self.save_pending()
        unsaved = self.templates.unsaved_keys() if self.templates else []
        if unsaved and not confirm(
            self,
            _("Templates not saved"),
            macro_templates.unsaved_text(unsaved),
            _("Close &without saving"),
        ):
            self.show_page("templates")
            event.ignore()
            return
        super().closeEvent(event)

    def _on_sidebar_changed(self, index):
        item = self.sidebar.item(index)
        if not item:
            return

        role = item.data(Qt.UserRole)
        if role == "page":
            # What the next page reads must include what this one has not saved yet.
            if self._save_timer.isActive():
                self.save_pending()
            widget = self._page_for_item(item)
            self.bottom_bar.setVisible(item.data(Qt.UserRole + 3))
            self._show_back_button(SUBPAGES.get(item.data(Qt.UserRole + 4)))
            self._refresh_statuses()
            if widget:
                self.content_stack.setCurrentWidget(widget)
                if item is self._check_item:
                    widget.run()
            self.update_reset_button_state()
        elif role == "header":
            # Don't allow selecting headers, move to next item
            if index + 1 < self.sidebar.count():
                self.sidebar.setCurrentRow(index + 1)

    def _go_back(self):
        leaves_templates = self.content_stack.currentWidget() is self.templates
        page = self.show_page(self.back_button.page_name)
        if leaves_templates:
            page.btn_templates.setFocus(Qt.OtherFocusReason)

    def _show_back_button(self, parent):
        self.back_button.setVisible(parent is not None)
        if parent:
            row, _index = self._page_names[parent]
            self.back_button.setText(self.sidebar.item(row).text())
            self.back_button.page_name = parent

    def _leave_room_for_message(self, page):
        layout = page.findChild(QScrollArea).widget().layout()
        margins = layout.contentsMargins()
        margins.setBottom(max(margins.bottom(), self.message_bar.room_needed()))
        layout.setContentsMargins(margins)

    def _page_for_item(self, item):
        if item.data(Qt.UserRole) != "page":
            return None
        widget = item.data(Qt.UserRole + 2)
        if widget is None:
            parts = [(tab, factory()) for tab, factory in item.data(Qt.UserRole + 1)]
            # A factory may give pages shown inside the first one, to be saved and searched too.
            inner = [page for _tab, made in parts if isinstance(made, tuple) for page in made[1:]]
            parts = [(tab, made[0] if isinstance(made, tuple) else made) for tab, made in parts]
            if len(parts) == 1:
                widget = parts[0][1]
            else:
                widget = QTabWidget()
                widget.setDocumentMode(True)
                for tab, page in parts:
                    widget.addTab(page, tab)
            for tab, page in parts:
                if len(parts) > 1:
                    # The tab already names the page.
                    page.setProperty("inTab", True)
                    for title in page.findChildren(QLabel, "CategoryTitle"):
                        title.hide()
                self._pages.append(page)
                self._leave_room_for_message(page)
                self._page_titles[page] = tab or item.text()
                self._page_rows[page] = self.sidebar.row(item)
            for page in inner:
                self._pages.append(page)
                self._page_titles[page] = item.text()
                self._page_rows[page] = self.sidebar.row(item)
            self.content_stack.addWidget(widget)
            item.setData(Qt.UserRole + 2, widget)
            self.keep_bottom_bar_last()
        return widget

    def keep_bottom_bar_last(self):
        """Puts the bottom bar back at the end of the Tab order after a page added widgets."""
        last = self.previousInFocusChain()
        # setTabOrder does nothing after a widget that takes no focus, such as a hint.
        while last.focusPolicy() == Qt.NoFocus:
            last = last.previousInFocusChain()
        if last in self._bottom_buttons:
            return
        for button in self._bottom_buttons:
            QWidget.setTabOrder(last, button)
            last = button

    def _setup_window_size(self):
        screen = QApplication.primaryScreen().availableGeometry()
        w = int(screen.width() * 0.45)
        h = int(screen.height() * 0.60)
        self.setMinimumSize(750, 500)
        self.resize(w, h)
        self.move((screen.width() - w) // 2, (screen.height() - h) // 2)

    def _fit_navigation(self):
        # Long names, as in English, would otherwise run under the check badge.
        metrics = self.sidebar.fontMetrics()
        widest = max(
            metrics.horizontalAdvance(self.sidebar.item(row).text())
            for row in range(self.sidebar.count())
        )
        icon = self.style().pixelMetric(QStyle.PM_SmallIconSize)
        badge = metrics.horizontalAdvance("99") + 2 * 6 + 8
        padding = 40
        self._navigation.setFixedWidth(max(200, widest + icon + badge + padding))

    def _badge_overlay(self):
        """Lies over the check entry, so the list still draws and selects the entry itself."""
        overlay = QWidget()
        overlay.setAttribute(Qt.WA_TransparentForMouseEvents)
        layout = QHBoxLayout(overlay)
        layout.setContentsMargins(0, 0, 8, 0)
        layout.addStretch()
        self.check_badge = QLabel()
        self.check_badge.setObjectName("CheckBadge")
        self.check_badge.setAlignment(Qt.AlignCenter)
        self.check_badge.hide()
        brand.follow_theme(self.check_badge, _paint_badge)
        layout.addWidget(self.check_badge)
        return overlay

    def _add_page(self, title: str, icon_name, *parts, names=(), bottom_bar=True):
        """Adds a sidebar entry; several (tab title, factory) parts show as tabs.

        `names` gives the parts internal names for show_page, one per part.
        """
        icon_names = (icon_name,) if isinstance(icon_name, str) else icon_name or ()
        icon = next((QIcon.fromTheme(n) for n in icon_names if QIcon.hasThemeIcon(n)), QIcon())
        item = QListWidgetItem(icon, title)
        item.setData(Qt.UserRole, "page")
        item.setData(Qt.UserRole + 1, list(parts))
        item.setData(Qt.UserRole + 2, None)
        item.setData(Qt.UserRole + 3, bottom_bar)

        self.sidebar.addItem(item)
        item.setData(Qt.UserRole + 4, names[0] if names else None)
        item.setHidden(names[0] in SUBPAGES)
        if "check" in names:
            self._check_item = item
            self.sidebar.setItemWidget(item, self._badge_overlay())
        for index, name in enumerate(names):
            self._page_names[name] = (self.sidebar.row(item), index)


def _paint_badge(label):
    label.setStyleSheet(
        f"QLabel#CheckBadge {{ background: {brand.pick(label, brand.ERROR_BORDER)}; color: white;"
        " border-radius: 8px; padding: 0 6px; font-weight: bold; min-width: 4px; }"
    )
