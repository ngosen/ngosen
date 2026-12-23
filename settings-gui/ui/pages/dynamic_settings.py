# SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""
Dynamic Settings Page with Card-based Layout matching modern guidelines.
"""

import html
import os

from core.catalog import (
    CONVERT_CHARSETS,
    DEPENDS,
    FOLDED,
    GROUPS_WITH_NAME_LINE,
    HINTS,
    LANGUAGE_NAMES,
    LEARNING_GROUP,
    LOOK_GROUP,
    MODE_BUTTON_ORDER,
    MODE_GROUP,
    MODE_HINTS,
    MORE,
    ON_OFF_ENUMS,
    PAGE_LINES,
    PAGE_LINKS,
    PAGE_TITLES,
    RETIRED_INPUT_METHODS,
    SETTINGS_MAP,
    SHORT_TYPING_GROUP,
    TRAY_IMAGE_BUTTONS,
    TRAY_IMAGE_KEYS,
    TRAY_KEYS,
    TYPING_EXAMPLES,
    TYPING_GROUP,
    SettingsCategory,
    group_size,
    offered_values,
    on_off_label,
    shown_mode,
)
from core.corrections import Corrections
from core.corrections import line as corrections_line
from core.dbus_handler import NgoSenDBusHandler
from core.learned import Learned, how_it_learns
from core.settings_model import SettingsModel
from core.teencode_apps import TeencodeApps, toggle_hint
from i18n import _
from qtpy.QtCore import QSize, Qt, QTimer
from qtpy.QtGui import QFontDatabase, QIcon
from qtpy.QtWidgets import (
    QWIDGETSIZE_MAX,
    QAbstractItemView,
    QButtonGroup,
    QCheckBox,
    QComboBox,
    QFileDialog,
    QFormLayout,
    QFrame,
    QHBoxLayout,
    QHeaderView,
    QLabel,
    QLineEdit,
    QMessageBox,
    QPlainTextEdit,
    QPushButton,
    QScrollArea,
    QSizePolicy,
    QStyle,
    QTableWidget,
    QTableWidgetItem,
    QToolButton,
    QVBoxLayout,
    QWidget,
)

from core import convert, key_savings, mode_page, page_status, per_app_page, tray_image
from ui import brand
from ui.components import (
    HotkeyEditorWidget,
    Lines,
    NoWheelComboBox,
    Row,
)
from ui.confirm import confirm
from ui.convert_box import ConvertBox
from ui.pages.learned_words import LearnedWords
from ui.toolkit_switch import toolkit_field
from ui.typography import mute, page_title

# Below this width the labels go above their fields.
NARROW_WIDTH = 620


class AppsOnLine(QWidget):
    """Which apps a mode menu key turned something on in, with a button to the Per app page.

    read_apps() gives the apps; hint(values) gives the text above the line.
    """

    def __init__(self, read_apps, hint):
        super().__init__()
        self._read_apps = read_apps
        self._hint = hint
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)
        self.hint = HintLabel(hint({}))
        mute(self.hint)
        layout.addWidget(self.hint)
        lines = Lines()
        lines.setMaximumWidth(460)
        row = Row()
        line = QHBoxLayout(row)
        line.setContentsMargins(10, 4, 6, 4)
        # App names are the user's own entries, not settings to find.
        self.text = QLabel()
        self.text.searchable = False
        self.text.setWordWrap(True)
        self.text.setTextFormat(Qt.PlainText)
        line.addWidget(self.text, 1)
        self.view = QPushButton(_("View"))
        self.view.setAccessibleName(_("View on the Per app page"))
        self.view.clicked.connect(self._open)
        # The line keeps its height when the keyboard turns the first app on.
        policy = self.view.sizePolicy()
        policy.setRetainSizeWhenHidden(True)
        self.view.setSizePolicy(policy)
        line.addWidget(self.view)
        lines.rows.addWidget(row)
        layout.addWidget(lines)
        self.show_apps(read_apps())

    def refresh(self, values):
        self.hint.setText(self._hint(values or {}))
        self.show_apps(self._read_apps())

    def show_apps(self, apps):
        self.text.setText(per_app_page.apps_on_text(apps))
        self.view.setVisible(bool(apps))

    def _open(self):
        getattr(self.window(), "show_page", lambda _name: None)("per-app")


class HintLabel(QLabel):
    """A hint that wraps when the page is too narrow for it, and is as tall as its lines."""

    def __init__(self, text):
        super().__init__(text)
        self.setWordWrap(True)

    # QFormLayout sizes a wrapping label for a guessed width, which left a blank line under short
    # hints; pin the height to the width the label really got.
    def resizeEvent(self, event):
        super().resizeEvent(event)
        # Pinning the height resizes the label again.
        if event.size().width() != event.oldSize().width():
            self._fit_height()

    def setText(self, text):
        if text == self.text():
            return
        super().setText(text)
        # The pinned height was for the old text, and a label that keeps its width gets no resize.
        self._fit_height()

    def _fit_height(self):
        # A pinned label measures no shorter than its pin.
        self.setMinimumHeight(0)
        self.setMaximumHeight(QWIDGETSIZE_MAX)
        height = self.heightForWidth(self.width())
        if height > 0:
            self.setFixedHeight(height)


def read_failed_line(text, failed):
    """A line telling why a change to a table does not save, shown until a reload reads it."""
    line = HintLabel(text)
    line.setObjectName("ReadFailedLine")
    line.searchable = False
    line.setVisible(failed)
    return line


def with_hint_below(widget, text):
    """Returns a widget holding the control and its hint, and the hint."""
    wrapper = QWidget()
    layout = QVBoxLayout(wrapper)
    layout.setContentsMargins(0, 0, 0, 0)
    layout.setSpacing(0)
    layout.addWidget(widget)
    hint = HintLabel(text)
    mute(hint)
    if isinstance(widget, QCheckBox):
        # Line the hint up with the checkbox text, not its box.
        style = widget.style()
        indent = style.pixelMetric(QStyle.PM_IndicatorWidth) + style.pixelMetric(
            QStyle.PM_CheckBoxLabelSpacing
        )
        hint.setContentsMargins(indent, 0, 0, 0)
    layout.addWidget(hint)
    return wrapper, hint


def _offer_more(hint, short, more):
    """Ends a hint with a link that shows the rest of it in place."""
    plain = hint.textInteractionFlags()
    hint.setTextFormat(Qt.RichText)
    hint.setText(f'{html.escape(short)} <a href="more">{html.escape(_("Learn more"))}</a>')
    hint.setTextInteractionFlags(Qt.LinksAccessibleByMouse | Qt.LinksAccessibleByKeyboard)
    hint.search_text = short

    def show_all(_link):
        hint.setTextFormat(Qt.PlainText)
        hint.setText(f"{short} {more}")
        # With no link left it is no longer a Tab stop.
        hint.setTextInteractionFlags(plain)

    hint.linkActivated.connect(show_all)


class GroupHeader(QToolButton):
    """Opens and folds the rows of one group; the arrow shows which it does."""

    def __init__(self, title, size):
        super().__init__()
        self.setObjectName("GroupHeader")
        self.setCheckable(True)
        self.setAutoRaise(True)
        self.setCursor(Qt.PointingHandCursor)
        self.setToolButtonStyle(Qt.ToolButtonTextBesideIcon)
        self.setText(f"{title} · {size}")
        self.setAccessibleName(title)
        font = self.font()
        font.setBold(True)
        self.setFont(font)
        self.toggled.connect(self._point)
        self._point(False)

    def _point(self, opened):
        self.setArrowType(Qt.DownArrow if opened else Qt.RightArrow)


class TipLine(QToolButton):
    """One typing tip on one line; the whole tip is in the tooltip and on the What's new page."""

    def __init__(self, text):
        super().__init__()
        self._text = text
        self.setObjectName("TipLine")
        self.setAutoRaise(True)
        self.setCursor(Qt.PointingHandCursor)
        self.setToolButtonStyle(Qt.ToolButtonTextBesideIcon)
        self.setIcon(brand.theme_icon("dialog-information"))
        self.setToolTip(text)
        # As wide as the tip, left-aligned, and no wider than the page.
        self.setSizePolicy(QSizePolicy.Maximum, QSizePolicy.Fixed)
        font = self.font()
        font.setPointSizeF(font.pointSizeF() * 0.9)
        self.setFont(font)
        self.setText(text)

    def _padding(self):
        return self.iconSize().width() + 24

    def sizeHint(self):
        # From the whole tip, so the line grows back after the window was narrow.
        hint = super().sizeHint()
        return QSize(
            self.fontMetrics().horizontalAdvance(self._text) + self._padding(), hint.height()
        )

    def minimumSizeHint(self):
        return QSize(0, super().minimumSizeHint().height())

    def resizeEvent(self, event):
        super().resizeEvent(event)
        room = self.width() - self._padding()
        metrics = self.fontMetrics()
        # elidedText rounds differently from horizontalAdvance, so it can cut a tip that fits exactly.
        fits = metrics.horizontalAdvance(self._text) <= room
        self.setText(self._text if fits else metrics.elidedText(self._text, Qt.ElideRight, room))


class CardWidget(QFrame):
    """A visual container (Card) for grouping related settings."""

    def __init__(self, parent=None):
        super().__init__(parent)
        self.setObjectName("SettingCard")

        self.main_layout = QVBoxLayout(self)
        self.main_layout.setContentsMargins(16, 16, 16, 16)
        self.main_layout.setSpacing(12)

        self.content_layout = QVBoxLayout()
        self.content_layout.setSpacing(10)
        self.main_layout.addLayout(self.content_layout)


class DynamicSettingsPage(QWidget):
    def __init__(
        self,
        dbus_handler: NgoSenDBusHandler,
        category: SettingsCategory = SettingsCategory.TYPING,
        parent=None,
        tip=None,
        on_tip=None,
        embedded=False,
        open_page=None,
    ):
        super().__init__(parent)
        self._open_page = open_page
        # An embedded page sits in another page's scroll area instead of its own.
        self._embedded = embedded
        self.dbus = dbus_handler
        self.category = category
        # A tip from the What's new page, shown above the form; clicking it opens that page.
        self._tip = tip
        self._on_tip = on_tip
        self.model = SettingsModel(dbus_handler)
        self.button_groups = []
        self._controls = {}
        self._fields = {}
        self._hidden_rows = []
        self._tray_image_shows = []
        self._custom_hint = None
        self._retone_note = None
        self._running_line = None
        self._convert_box = None
        self._teencode = None
        self._learned = None
        self._following = False
        self._switch_hints = {}
        # Rows of each folded group by its header, and which groups the user opened.
        self._groups = {}
        self._wanted = {}
        self._opened = set()

        self._setup_ui()
        self.load_config()

    @property
    def current_values(self):
        return self.model.current

    @property
    def modified_values(self):
        return self.model.modified

    @property
    def all_metadata(self):
        return self.model.metadata

    @property
    def controls(self):
        return self._controls

    def value_of(self, key):
        return self.model.value_of(key)

    def showEvent(self, event):
        """Force layout refresh when page becomes visible to fix initialization overflow."""
        super().showEvent(event)
        # A page sized while hidden measured a scroll area that had not been laid out yet.
        QTimer.singleShot(0, self._measure_shown_page)
        # Text typed in this window since, such as in Try it, is learned too.
        if self._learned is not None:
            self._show_learned()

    def _setup_ui(self):
        self.layout = QVBoxLayout(self)
        self.layout.setContentsMargins(0, 0, 0, 0)

        self.container = QWidget()
        self.container_layout = QVBoxLayout(self.container)
        self.container_layout.setSpacing(20)
        if self._embedded:
            self.container_layout.setContentsMargins(0, 0, 0, 0)
            self.layout.addWidget(self.container)
            return
        self.container_layout.setContentsMargins(30, 20, 30, 20)
        self.scroll = QScrollArea()
        self.scroll.setWidgetResizable(True)
        self.scroll.setFrameShape(QFrame.NoFrame)
        self.scroll.setWidget(self.container)
        self.layout.addWidget(self.scroll)

    def _scroll_area(self):
        if not self._embedded:
            return self.scroll
        parent = self.parentWidget()
        while parent and not isinstance(parent, QScrollArea):
            parent = parent.parentWidget()
        return parent

    def load_config(self, values=None):
        """Shows the saved settings, or `values` as unsaved changes on top of them.

        Returns whether the page was drawn again.
        """
        self.blockSignals(True)
        try:
            # Without fcitx5 the window already says it cannot be reached. Without metadata there
            # is nothing to draw.
            loaded = self.model.load(values) and bool(self.all_metadata)
            # Controls drawn before stay, since a page without them breaks on the next resize.
            if not loaded and self.container_layout.count():
                return False
            while self.container_layout.count():
                item = self.container_layout.takeAt(0)
                if item.widget():
                    item.widget().deleteLater()
            # A reload that fails leaves no form; a resize or show must not reach the deleted one.
            self.form = None
            self.button_groups.clear()
            self._switch_hints = {}
            self._controls.clear()
            self._fields.clear()
            self._hidden_rows = []
            self._groups = {}
            self._wanted = {}
            self._tray_image_shows = []
            self._custom_hint = None
            self._retone_note = None
            self._running_line = None
            self._savings_note = None
            self._short_typing_note = None
            self._saving_hints = {}
            self._convert_box = None
            self._teencode = None
            self._learned = None
            self._mode_hint = None
            self._mode_buttons = {}
            self._tray_preview = None
            if not loaded:
                return False

            if not self.property("inTab") and not self._embedded:
                title = PAGE_TITLES.get(self.category, self.category.name.capitalize())
                self.container_layout.addWidget(page_title(_(title)))
                if self.category in PAGE_LINES:
                    line = mute(HintLabel(_(PAGE_LINES[self.category])))
                    # About the page, not a setting.
                    line.searchable = False
                    self.container_layout.addWidget(line)
            if self.category == SettingsCategory.TYPING:
                self._render_running_line()
            if self._tip:
                line = TipLine(_("Tip: {}").format(_(self._tip["text"])))
                if self._on_tip:
                    line.clicked.connect(self._on_tip)
                # In a widget of its own, so a reload removes the button with it.
                holder = QWidget()
                row = QHBoxLayout(holder)
                row.setContentsMargins(0, 0, 0, 0)
                row.addWidget(line)
                row.addStretch()
                self.container_layout.addWidget(holder)
            if LEARNING_GROUP in SETTINGS_MAP.get(self.category, {}):
                self._table_note = HintLabel(
                    _("The guessing table is not installed, so Đoán dấu cannot add marks yet.")
                )
                self._table_note.searchable = False
                self._table_note.hide()
                self.container_layout.addWidget(self._table_note)
            if self.category == SettingsCategory.QUICK:
                self._savings_note = HintLabel("")
                self._savings_note.setObjectName("SavingsNote")
                self._savings_note.searchable = False
                self.container_layout.addWidget(self._savings_note)
            older = page_status.older_fcitx_line(self.model, self.category)
            if older:
                note = HintLabel(older)
                note.setObjectName("OlderFcitxNote")
                note.searchable = False
                self.container_layout.addWidget(note)

            form_widget = QWidget()
            self.form = QFormLayout(form_widget)
            self.form.setLabelAlignment(Qt.AlignRight | Qt.AlignVCenter)
            self.form.setFieldGrowthPolicy(QFormLayout.AllNonFixedFieldsGrow)
            self._update_wrap_policy()
            self.container_layout.addWidget(form_widget)

            folded = self.category in FOLDED
            for index, (group, keys) in enumerate(SETTINGS_MAP.get(self.category, {}).items()):
                if index:
                    self.form.addRow(self._separator())
                group_label = _(group) + ":"
                name_line = None
                shown = [k for k in keys if k in self.all_metadata]
                if folded:
                    size = len(shown) + len(PAGE_LINKS.get(group, []))
                    header = GroupHeader(_(group), group_size(size))
                    # Found by the group's name, it leads to the first setting, as the label did.
                    header.search_text = _(group)
                    self.form.addRow(header)
                    first_row = self.form.rowCount()
                    # The header names the group.
                    group_label = ""
                elif group in GROUPS_WITH_NAME_LINE and shown:
                    name_line = QLabel(group_label)
                    beside = QWidget()
                    if group == SHORT_TYPING_GROUP:
                        beside = self._short_typing_note = mute(HintLabel(""))
                        beside.searchable = False
                    self.form.addRow(name_line, beside)
                    group_label = ""
                for k in keys:
                    item = self.all_metadata.get(k)
                    if not item:
                        continue
                    if k == "ToggleKey":
                        self._render_toggle_key(item)
                    elif k == "SettingsToolkit":
                        self._render_toolkit(item)
                    elif item[1] in ("List|Key", "Hotkey"):
                        self._render_hotkey(item)
                    elif k == "Mode":
                        self._render_mode_buttons(item)
                    elif k in TRAY_IMAGE_KEYS:
                        self._render_tray_image(item)
                    elif k in ON_OFF_ENUMS:
                        self._render_on_off(item, group_label)
                        group_label = ""
                    elif "Enum" in item[4]:
                        self._render_combobox(item)
                    elif item[1] == "Boolean":
                        self._render_checkbox(item, group_label)
                        group_label = ""
                if name_line:
                    # Search opens the group at its first setting.
                    name_line.setBuddy(self._controls.get(shown[0]))
                for page, label, hint in PAGE_LINKS.get(group, []):
                    self._render_page_link(page, label, hint)
                if group == LOOK_GROUP:
                    self._render_tray_preview()
                if group == CONVERT_CHARSETS:
                    self._render_swap()
                if group == LEARNING_GROUP:
                    self.form.addRow(_("Learned") + ":", self._learned_section())
                if group == TYPING_GROUP and self.category == SettingsCategory.TYPING:
                    self._render_try_it()
                if group == MODE_GROUP:
                    self.form.addRow(_("Teencode") + ":", self._teencode_section())
                if folded:
                    self._fold(header, group, first_row)

            if self.category == SettingsCategory.CONVERT:
                self.form.addRow(self._separator())
                self._convert_box = ConvertBox(self.model, self.dbus)
                self.form.addRow(_("Convert here:"), self._convert_box)

            self._apply_locks()
            # Measured again once the new rows are shown, which Qt does on the next event loop pass.
            QTimer.singleShot(0, self._update_wrap_policy)
            self.refresh_status()
            self.container_layout.addStretch()
            return True
        finally:
            self.blockSignals(False)

    def _render_page_link(self, page, label, hint):
        if self._open_page is None:
            return
        field = QWidget()
        layout = QVBoxLayout(field)
        layout.setContentsMargins(0, 0, 0, 0)
        button = QPushButton(_(label))
        button.page_name = page
        button.clicked.connect(lambda _c=False, page=page: self._open_page(page))
        layout.addWidget(button, 0, Qt.AlignLeft)
        note = mute(HintLabel(_(hint)))
        # The page it opens is searched on its own.
        note.searchable = False
        layout.addWidget(note)
        self.form.addRow("", field)

    def _form_labels(self):
        items = (
            self.form.itemAt(row, QFormLayout.LabelRole) for row in range(self.form.rowCount())
        )
        return [item.widget() for item in items if item and isinstance(item.widget(), QLabel)]

    def _pin_label_column(self, pinned):
        # Sized for every label, hidden ones too, so turning a switch on does not move it sideways.
        # Labels above their fields are left as they are.
        labels = self._form_labels()
        width = max((label.sizeHint().width() for label in labels), default=0) if pinned else 0
        side = self.form.labelAlignment() if pinned else Qt.AlignLeft
        for label in labels:
            label.setMinimumWidth(width)
            # A label as wide as its column no longer gets placed by the form.
            vertical = label.alignment() & Qt.AlignVertical_Mask
            label.setAlignment(vertical | (side & Qt.AlignHorizontal_Mask))

    def _fold(self, header, group, first_row):
        rows = []
        for row in range(first_row, self.form.rowCount()):
            label = self.form.itemAt(row, QFormLayout.LabelRole)
            field = self.form.itemAt(row, QFormLayout.FieldRole) or self.form.itemAt(
                row, QFormLayout.SpanningRole
            )
            if field and field.widget():
                rows.append((label.widget() if label else None, field.widget()))
        self._groups[header] = rows
        keys = SETTINGS_MAP[self.category][group]
        header.setting_key = next((key for key in keys if self.control_for(key)), None)
        header.setChecked(group in self._opened)
        header.toggled.connect(lambda opened: self._open_group(header, group, opened))
        self._open_group(header, group, header.isChecked())

    def _open_group(self, header, group, opened):
        (self._opened.add if opened else self._opened.discard)(group)
        for label, field in self._groups[header]:
            shown = opened and self._wanted.get(field, True)
            field.setVisible(shown)
            if label:
                label.setVisible(shown)
        self._update_wrap_policy()

    def _folded(self, field):
        return any(
            not header.isChecked() and any(field is f for _l, f in rows)
            for header, rows in self._groups.items()
        )

    def open_group_of(self, widget):
        """Opens the folded group holding a widget, so the window can scroll to it."""
        for header, rows in self._groups.items():
            if header is widget or any(
                field is widget or field.isAncestorOf(widget) for _l, field in rows
            ):
                header.setChecked(True)
                self.container_layout.activate()

    def _show_row(self, field, visible):
        """Shows or hides a form row with its label; the form closes up the space either way."""
        self._wanted[field] = visible
        visible = visible and not self._folded(field)
        field.setVisible(visible)
        label = self.form.labelForField(field)
        if label:
            label.setVisible(visible)
        if field not in self._hidden_rows:
            self._hidden_rows.append(field)

    def _side_by_side_needs(self):
        labels = self._form_labels()
        label_width = max((label.sizeHint().width() for label in labels), default=0)
        # Side by side, the label column is pinned wide enough for hidden labels too, which a
        # rebuilt form has not done yet.
        in_use = max(
            (lb.minimumSizeHint().width() for lb in labels if not lb.isHidden()), default=0
        )
        width = self.container.minimumSizeHint().width() + max(0, label_width - in_use)
        # Rows a switch or a folded group can bring back count too, or showing them could
        # overflow the window.
        folded = [field for rows in self._groups.values() for _label, field in rows]
        hidden = [field for field in self._hidden_rows + folded if field.isHidden()]
        if not hidden:
            return width

        def needs(field):
            # A field-only row still sits in the field column, right of the labels.
            in_column = self.form.getWidgetPosition(field)[1] == QFormLayout.FieldRole
            return field.minimumSizeHint().width() + (label_width if in_column else 0)

        rows = (
            self.form.itemAt(row, role)
            for row in range(self.form.rowCount())
            for role in (QFormLayout.FieldRole, QFormLayout.SpanningRole)
        )
        shown = [
            item.widget()
            for item in rows
            if item and item.widget() and not item.widget().isHidden()
        ]
        widest_shown = max((needs(field) for field in shown), default=0)
        return width + max(0, max(needs(field) for field in hidden) - widest_shown)

    def control_for(self, key):
        """The widget that edits a setting, for the window to scroll to and focus."""
        return self._controls.get(key)

    def is_modified_from_default(self):
        return self.model.is_modified_from_default()

    def is_modified(self):
        return self.model.is_modified()

    def resizeEvent(self, event):
        super().resizeEvent(event)
        self._update_wrap_policy()

    def _measure_shown_page(self):
        self._update_wrap_policy()
        if self.form is not None:
            # Otherwise the new policy shows only on the next layout pass, after the first paint.
            self.form.activate()

    def _update_wrap_policy(self):
        if getattr(self, "form", None) is None:
            return
        # Measured side by side only, since labels above fields need less width.
        if self.form.rowWrapPolicy() == QFormLayout.DontWrapRows:
            self._side_by_side_width = self._side_by_side_needs()
        scroll = self._scroll_area()
        if scroll is None:
            return
        room = scroll.viewport().width()
        if not scroll.verticalScrollBar().isVisible():
            # A row a switch brings back can make the page scroll, and the scroll bar takes room.
            room -= self.style().pixelMetric(QStyle.PM_ScrollBarExtent)
        too_wide = room < getattr(self, "_side_by_side_width", 0)
        narrow = self.width() < NARROW_WIDTH or too_wide
        self.form.setRowWrapPolicy(QFormLayout.WrapAllRows if narrow else QFormLayout.DontWrapRows)
        self._pin_label_column(not narrow)

    @staticmethod
    def _separator():
        line = QFrame()
        line.setFrameShape(QFrame.HLine)
        line.setFrameShadow(QFrame.Sunken)
        return line

    def _with_hint(self, widget, key):
        hint_text = HINTS.get(key)
        self._fields[key] = widget
        if not hint_text:
            return widget
        wrapper, hint = with_hint_below(widget, _(hint_text))
        if key in MORE:
            _offer_more(hint, _(hint_text), _(MORE[key]))
        layout = wrapper.layout()
        if key in key_savings.KEYS:
            self._saving_hints[key] = hint
        if key in mode_page.SWITCH_TABLES:
            hint.setTextFormat(Qt.PlainText)
            self._switch_hints[key] = hint
        if key == "RetoneSelection":
            self._retone_note = HintLabel("")
            self._retone_note.setContentsMargins(hint.contentsMargins())
            self._retone_note.setObjectName("RetoneNote")
            self._retone_note.searchable = False
            mute(self._retone_note)
            self._retone_note.hide()
            layout.addWidget(self._retone_note)
        self._fields[key] = wrapper
        return wrapper

    def _menu_hint(self, toggle_hint, *keys):
        """toggle_hint for the mode menu key and keys, from values or else this page's settings."""
        return lambda values: toggle_hint(
            *(values.get(k, self.value_of(k)) for k in ("ModeMenuKey", *keys))
        )

    def _render_running_line(self):
        line = self._running_line = HintLabel(page_status.running_line(self.model))
        line.setObjectName("RunningLine")
        line.searchable = False
        link = HintLabel(f'<a href="check">{html.escape(_("Typing goes wrong in an app?"))}</a>')
        link.setObjectName("CheckLink")
        link.searchable = False
        link.linkActivated.connect(
            lambda _url: getattr(self.window(), "show_page", lambda _name: None)("check")
        )
        # In a widget, so a reload deletes the labels with it.
        box = QWidget()
        row = QVBoxLayout(box)
        row.setContentsMargins(0, 0, 0, 0)
        row.setSpacing(2)
        row.addWidget(line)
        row.addWidget(link)
        self.container_layout.addWidget(box)

    def _render_try_it(self):
        try_it = QLineEdit()
        try_it.setPlaceholderText(_("Type here to test"))
        try_it.setFont(brand.sized_font(17))
        self.form.addRow(_("Try it:"), try_it)

    def _teencode_section(self):
        self._teencode = AppsOnLine(
            TeencodeApps(self.dbus).read, self._menu_hint(toggle_hint, "ShowModeTeencode")
        )
        return self._teencode

    def _learned_section(self):
        # Not in DEPENDS: what was learned can be seen and forgotten with guessing off.
        section = QWidget()
        layout = QVBoxLayout(section)
        layout.setContentsMargins(0, 0, 0, 0)
        buttons = QHBoxLayout()
        self._view_button = QPushButton(_("View"))
        self._view_button.clicked.connect(self._toggle_learned_view)
        forget = QPushButton(_("Forget all…"))
        forget.clicked.connect(self._forget_learned)
        buttons.addWidget(self._view_button)
        buttons.addWidget(forget)
        buttons.addStretch()
        layout.addLayout(buttons)
        self._learned_line = HintLabel("")
        self._learned_line.searchable = False
        mute(self._learned_line)
        layout.addWidget(self._learned_line)
        self._learned_view = QPlainTextEdit()
        self._learned_view.setReadOnly(True)
        self._learned_view.setLineWrapMode(QPlainTextEdit.NoWrap)
        self._learned_view.setFont(QFontDatabase.systemFont(QFontDatabase.FixedFont))
        self._learned_view.setAccessibleName(_("What Đoán dấu learned"))
        self._learned_view.searchable = False
        self._learned_view.hide()
        layout.addWidget(self._learned_view)
        layout.addLayout(self._corrections_line())
        layout.addWidget(self._corrections_table())
        self._learned_words = LearnedWords(
            self.dbus, lambda text, error: self._page_message(text, error=error)
        )
        layout.addWidget(self._learned_words)
        layout.addWidget(self._how_it_learns())
        self._learned = Learned(self.dbus)
        self._corrections = Corrections(self.dbus)
        return section

    def _corrections_line(self):
        line = QHBoxLayout()
        self._corrections_button = QPushButton(_("View the words it changes"))
        self._corrections_button.clicked.connect(self._toggle_corrections)
        line.addWidget(self._corrections_button)
        self._corrections_hint = HintLabel("")
        self._corrections_hint.searchable = False
        mute(self._corrections_hint)
        line.addWidget(self._corrections_hint, 1)
        return line

    def _corrections_table(self):
        table = QTableWidget(0, 3)
        table.setHorizontalHeaderLabels([_("Typed"), _("Becomes"), ""])
        header = table.horizontalHeader()
        header.setSectionResizeMode(0, QHeaderView.ResizeToContents)
        header.setSectionResizeMode(1, QHeaderView.Stretch)
        header.setSectionResizeMode(2, QHeaderView.ResizeToContents)
        table.verticalHeader().setVisible(False)
        table.setShowGrid(False)
        table.setSelectionMode(QAbstractItemView.NoSelection)
        table.setEditTriggers(QAbstractItemView.NoEditTriggers)
        # Tab goes on to the buttons and out of the list; the arrow keys move between cells.
        table.setTabKeyNavigation(False)
        table.setAccessibleName(_("Words Đoán dấu changes"))
        table.setMaximumHeight(260)
        table.searchable = False
        table.hide()
        self._corrections_list = table
        self._corrections_shown = None
        return table

    def _show_corrections(self, opening=False):
        entries, why = self._corrections.entries()
        self._corrections_hint.setText(why or corrections_line(entries))
        if self._corrections_list.isHidden() and not opening:
            return
        if entries:
            self._fill_corrections(entries)
            return
        self._hide_corrections()
        if opening and why:
            self._page_message(why, error=True)

    def _fill_corrections(self, entries):
        table = self._corrections_list
        # Rebuilt buttons would take the keyboard focus away.
        if not table.isHidden() and entries == self._corrections_shown:
            return
        self._corrections_shown = entries
        table.setRowCount(0)
        table.setRowCount(len(entries))
        # A new button would be last on the page for Tab.
        before = table
        for row, entry in enumerate(entries):
            table.setItem(row, 0, QTableWidgetItem(entry.typed))
            table.setItem(row, 1, QTableWidgetItem(entry.meant))
            button = QPushButton(_("Stop changing"))
            button.setAccessibleName(_("Stop changing {}").format(entry.typed))
            button.clicked.connect(lambda _checked=False, typed=entry.typed: self._drop(typed))
            table.setCellWidget(row, 2, button)
            QWidget.setTabOrder(before, button)
            before = button
        table.show()
        self._corrections_button.setText(_("Hide the words it changes"))

    def _hide_corrections(self):
        self._corrections_shown = None
        self._corrections_list.hide()
        self._corrections_list.setRowCount(0)
        self._corrections_button.setText(_("View the words it changes"))

    def _toggle_corrections(self):
        if self._corrections_list.isHidden():
            self._show_corrections(opening=True)
        else:
            self._hide_corrections()

    def _drop(self, typed):
        # Its button goes with the row.
        self._corrections_button.setFocus()
        done, line = self._corrections.drop(typed)
        self._page_message(line, error=not done)
        self._show_corrections()

    def _how_it_learns(self):
        box = QWidget()
        layout = QVBoxLayout(box)
        layout.setContentsMargins(0, 4, 0, 0)
        toggle = QToolButton()
        toggle.setText(_("How it learns and where it is kept"))
        toggle.setToolButtonStyle(Qt.ToolButtonTextBesideIcon)
        toggle.setArrowType(Qt.RightArrow)
        toggle.setCheckable(True)
        toggle.setAutoRaise(True)
        layout.addWidget(toggle)
        lines = QWidget()
        lines_layout = QVBoxLayout(lines)
        lines_layout.setContentsMargins(toggle.iconSize().width() + 8, 0, 0, 0)
        for text in how_it_learns():
            line = HintLabel(text)
            line.searchable = False
            line.setTextInteractionFlags(Qt.TextSelectableByMouse)
            lines_layout.addWidget(line)
        lines.hide()
        layout.addWidget(lines)

        def show(on):
            toggle.setArrowType(Qt.DownArrow if on else Qt.RightArrow)
            lines.setVisible(on)

        toggle.toggled.connect(show)
        self._how_it_learns_toggle = toggle
        self._how_it_learns_lines = lines
        return box

    def _show_learned(self):
        status = self._learned.status()
        self._learned_line.setText(status.line)
        self._show_corrections()
        self._learned_words.refresh()
        self._table_note.setVisible(status.table_missing)
        if self._learned_view.isVisible():
            self._fill_learned_view()

    def _fill_learned_view(self):
        text, failed = self._learned.view()
        if failed:
            self._hide_learned_view()
            self._page_message(failed, error=True)
            return
        self._learned_view.setPlainText(text)
        self._learned_view.show()
        self._view_button.setText(_("Hide"))

    def _hide_learned_view(self):
        self._learned_view.hide()
        self._learned_view.clear()
        self._view_button.setText(_("View"))

    def _toggle_learned_view(self):
        if self._learned_view.isVisible():
            self._hide_learned_view()
        else:
            self._fill_learned_view()

    def _forget_learned(self):
        if not confirm(
            self,
            _("Forget what Đoán dấu learned?"),
            _(
                "Đoán dấu will guess from its table alone, as on a new machine, and keep only"
                " your own words. This cannot be undone."
            ),
            _("Forget all"),
        ):
            return
        forgot, line = self._learned.forget()
        self._page_message(line, error=not forgot)
        self._show_learned()

    def _page_message(self, text, error=False):
        window = self.window()
        if hasattr(window, "show_page_message"):
            window.show_page_message(text, error=error)

    def refresh_status(self):
        """Shows the notes that depend on what fcitx5 holds, without rebuilding the page."""
        self._show_switch_hints()
        if self._learned is not None:
            self._show_learned()
        if self._teencode is not None:
            # Another page keeps its own copy of the settings, so ask fcitx5.
            self._teencode.refresh((self.dbus.get_config() or {}).get("values"))
        # A switch can be turned on from another window while this one is open, and the
        # settings it shows or hides have to follow.
        follows = any(key in self._controls for key in DEPENDS)
        # So can automatic capitals, from fcitx5's own config window.
        follows = follows or "AutoCapitalizeAfterPunctuation" in self._controls
        notes = (self._custom_hint, self._retone_note, self._running_line)
        if all(note is None for note in notes) and not follows:
            return
        model = page_status.read(self.dbus)
        # What fcitx5 uses, so a change not saved yet, or refused, is not reported as running.
        running = page_status.running_line(model)
        if model is not None:
            if self.model.modified:
                model.current.update(self.model.modified)
            else:
                self.model.follow(model)
                self._show_values()
        if self._running_line is not None:
            self._running_line.setText(running)
        self._show_savings()
        for label, line in (
            (self._custom_hint, lambda: page_status.custom_without_keys_line(model, self.dbus)),
            (self._retone_note, lambda: page_status.retone_line(model)),
        ):
            if label is not None:
                text = line() if model is not None else ""
                label.setText(text)
                label.setVisible(bool(text))

    def _show_savings(self):
        if self._savings_note is None:
            return
        line = page_status.savings_line(self.model)
        self._savings_note.setText(line)
        self._savings_note.setVisible(bool(line))
        if self._short_typing_note is not None:
            self._short_typing_note.setText(page_status.short_typing_line(self.model))
        for key, hint in self._saving_hints.items():
            hint.setText(page_status.hint_with_saving(self.model, key))

    def _show_values(self):
        """Moves the controls to the model's values, as nothing the user changed."""
        self._following = True
        for key, control in self._controls.items():
            value = self.model.value_of(key)
            if key == "InputMethod" and value in RETIRED_INPUT_METHODS:
                if control.findData(value) < 0:
                    control.setSizeAdjustPolicy(QComboBox.AdjustToContents)
                    control.addItem(_(value), value)
            if key in ON_OFF_ENUMS:
                control.setChecked(value != ON_OFF_ENUMS[key][1])
                control.setText(on_off_label(key, value))
            elif isinstance(control, QCheckBox):
                control.setChecked(str(value).lower() == "true")
            elif isinstance(control, QComboBox) and control.findData(str(value)) >= 0:
                control.setCurrentIndex(control.findData(str(value)))
        self._show_mode()
        for show in self._tray_image_shows:
            show()
        self._update_tray_preview()
        self._following = False
        self._apply_locks()

    def _apply_locks(self):
        for key in DEPENDS:
            if key not in self._controls:
                continue
            field = self._fields.get(key, self._controls[key])
            self._show_row(field, self.model.locked_by(key) is None)

    def _render_hotkey(self, item):
        key, type_str, label, default, annotations = item
        val = self.current_values.get(key, default)
        hotkey_str = val.get("0", "") if isinstance(val, dict) else ""

        hk_btn = HotkeyEditorWidget(hotkey_str)
        hk_btn.setFixedWidth(235)
        self._controls[key] = hk_btn
        hk_btn.textChanged.connect(lambda text, k=key: self._set_first_hotkey(k, text))
        self.form.addRow(_(label) + ":", self._with_hint(hk_btn, key))

    def _render_toggle_key(self, item):
        key, type_str, label, default, annotations = item
        model = self.model

        editor = HotkeyEditorWidget(model.shown_toggle_key(key))
        editor.setFixedWidth(235)
        self._controls[key] = editor
        field = QWidget()
        layout = QVBoxLayout(field)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(0)
        layout.addWidget(editor)
        hint = HintLabel(_(HINTS[key]))
        mute(hint)
        layout.addWidget(hint)

        # Upgrades kept Ctrl+Space; UniKey's key is one click away.
        offer = QWidget()
        offer_layout = QHBoxLayout(offer)
        offer_layout.setContentsMargins(0, 4, 0, 0)
        offer_text = QLabel(_("Switch with Ctrl+Shift, as in UniKey?"))
        use_ctrl_shift = QPushButton(_("Use Ctrl+Shift"))
        offer_layout.addWidget(offer_text)
        offer_layout.addWidget(use_ctrl_shift)
        offer_layout.addStretch(1)
        # Placed first: a widget shown before it has a parent opens as a window of its own.
        layout.addWidget(offer)
        offer.setVisible(not model.toggle_is_ctrl_shift(key))

        def choose_ctrl_shift():
            model.use_ctrl_shift(key)
            self.update_config(key, model.current[key])
            editor.set_key(model.shown_toggle_key(key))
            offer.setVisible(False)

        def changed(text):
            model.set_toggle_key(text, key)
            self.update_config(key, model.current[key])
            if model.toggle_is_ctrl_shift(key):
                editor.set_key(model.shown_toggle_key(key))
            offer.setVisible(not model.toggle_is_ctrl_shift(key))

        editor.textChanged.connect(changed)
        use_ctrl_shift.clicked.connect(choose_ctrl_shift)

        others = [n for n in (self.dbus.input_method_names() or []) if n != "ngosen"]
        if others:
            hint = HintLabel(
                _("fcitx5 has other input methods too; its own key still switches to them.")
            )
            mute(hint)
            layout.addWidget(hint)
        self.form.addRow(_(label) + ":", field)

    def _set_first_hotkey(self, key, text):
        self.model.set_first_hotkey(key, text)
        self.update_config(key, self.model.current[key])

    def _render_swap(self):
        if not {"ConvertFrom", "ConvertTo"} <= self._controls.keys():
            return
        button = QPushButton(QIcon.fromTheme("object-flip-vertical"), _("S&wap"))
        button.setSizePolicy(QSizePolicy.Fixed, QSizePolicy.Fixed)

        def swap():
            source, target = self._controls["ConvertFrom"], self._controls["ConvertTo"]
            first, second = source.currentIndex(), target.currentIndex()
            source.setCurrentIndex(second)
            target.setCurrentIndex(first)

        button.clicked.connect(swap)
        self.form.addRow("", button)

    def _render_toolkit(self, item):
        field, button = toolkit_field(self.model)
        self._controls[item[0]] = button
        self.form.addRow(_(item[2]) + ":", self._with_hint(field, item[0]))

    def _render_combobox(self, item):
        key, type_str, label, default, annotations = item
        val = str(self.current_values.get(key, default))

        combo = NoWheelComboBox()
        combo.setSizePolicy(QSizePolicy.Fixed, QSizePolicy.Fixed)
        self._controls[key] = combo
        for rb_text in offered_values(key, annotations.get("Enum", {}), val):
            shown = LANGUAGE_NAMES.get(rb_text, rb_text) if key == "UiLanguage" else _(rb_text)
            combo.addItem(shown, rb_text)

        idx = combo.findData(val)
        if idx >= 0:
            combo.setCurrentIndex(idx)

        combo.currentIndexChanged.connect(
            lambda _index, k=key: self.update_config(k, combo.currentData())
        )
        field = self._with_example(combo) if key == "InputMethod" else combo
        self.form.addRow(_(label) + ":", self._with_hint(field, key))

    def _with_example(self, combo):
        wrapper = QWidget()
        layout = QVBoxLayout(wrapper)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(4)
        layout.addWidget(combo)
        example = QLabel()
        example.setObjectName("TypingExample")
        example.setFont(brand.sized_font(16))
        layout.addWidget(example)
        # Custom takes its keys only from the Keymap tab, so without one it types no marks.
        self._custom_hint = HintLabel("")
        self._custom_hint.setObjectName("CustomKeymapHint")
        self._custom_hint.searchable = False
        mute(self._custom_hint)
        self._custom_hint.hide()
        layout.addWidget(self._custom_hint)

        def show_example():
            text = TYPING_EXAMPLES.get(combo.currentData(), "")
            example.setText(text)
            example.setVisible(bool(text))

        combo.currentIndexChanged.connect(lambda _index: show_example())
        show_example()
        return wrapper

    def _render_mode_buttons(self, item):
        key, type_str, label, default, annotations = item
        row = QWidget()
        row.setObjectName("ModeButtons")
        row.setSizePolicy(QSizePolicy.Fixed, QSizePolicy.Fixed)
        layout = QHBoxLayout(row)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(0)
        group = QButtonGroup(row)
        modes = set(annotations.get("Enum", {}).values())
        for mode in MODE_BUTTON_ORDER:
            if mode not in modes:
                continue
            button = QPushButton(_(mode))
            button.setCheckable(True)
            button.clicked.connect(lambda _checked=False, m=mode: self.update_config(key, m))
            group.addButton(button)
            layout.addWidget(button)
            self._mode_buttons[mode] = button
        brand.follow_theme(row, self._style_mode_buttons, source=self)
        self.button_groups.append(group)
        wrapper, self._mode_hint = with_hint_below(row, "")
        # It changes with the mode, so search would find it only some of the time.
        self._mode_hint.searchable = False
        self._fields[key] = wrapper
        self._show_mode()
        self.form.addRow(_(label) + ":", wrapper)

    def _show_mode(self):
        if self._mode_hint is None:
            return
        mode = shown_mode(str(self.model.value_of("Mode")))
        if mode in self._mode_buttons:
            self._mode_buttons[mode].setChecked(True)
        self._mode_hint.setText(_(MODE_HINTS[mode]) if mode in MODE_HINTS else "")

    def _style_mode_buttons(self, row):
        enamel = brand.pick(self, brand.ENAMEL)
        row.setStyleSheet(
            f"QWidget#ModeButtons QPushButton:checked {{ background: {enamel};"
            f" color: {brand.ON_ENAMEL}; border: 1px solid {enamel}; border-radius: 4px;"
            " padding: 4px 12px; }"
        )

    def _render_checkbox(self, item, group_label):
        key, type_str, label, default, annotations = item
        val = self.current_values.get(key, default)

        cb = QCheckBox(_(label))
        self._controls[key] = cb
        cb.setChecked(str(val).lower() == "true")
        cb.toggled.connect(
            lambda checked, k=key: self.update_config(k, "True" if checked else "False")
        )
        field = self._with_hint(cb, key)
        self.form.addRow(group_label, field)

    def _render_on_off(self, item, group_label):
        key, _kind, _label, default, _annotations = item
        value = self.current_values.get(key, default)
        cb = QCheckBox(on_off_label(key, value))
        self._controls[key] = cb
        cb.setChecked(value != ON_OFF_ENUMS[key][1])
        cb.toggled.connect(lambda checked, k=key: self._toggle_on_off(k, checked))
        self.form.addRow(group_label, self._with_hint(cb, key))

    def _toggle_on_off(self, key, checked):
        on, off = ON_OFF_ENUMS[key]
        self.update_config(key, on if checked else off)
        self._controls[key].setText(on_off_label(key, on if checked else off))

    def _tray_icon_names(self):
        return self.model.tray_icons(brand.is_dark(self))

    def _render_tray_preview(self):
        preview = QLabel()
        preview.setObjectName("TrayIconPreview")
        preview.setAccessibleName(_("Tray icons for Vietnamese and English"))
        caption = HintLabel(_("Vietnamese, English"))
        mute(caption)
        row = QWidget()
        layout = QHBoxLayout(row)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(8)
        layout.addWidget(preview)
        layout.addWidget(caption)
        layout.addStretch()
        self._tray_preview = preview
        brand.follow_theme(preview, lambda _w: self._update_tray_preview())
        self.form.addRow(_("In the tray:"), row)

    def _update_tray_preview(self):
        preview = getattr(self, "_tray_preview", None)
        if preview is None:
            return
        names, dark = self._tray_icon_names()
        preview.setPixmap(brand.tray_preview(names, dark))

    def _render_tray_image(self, item):
        key, _type, label, _default, _annotations = item
        row = QWidget()
        layout = QHBoxLayout(row)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(8)
        pick = QPushButton(_("Choose…"))
        clear = QPushButton(_("Remove"))
        for button, name in zip((pick, clear), TRAY_IMAGE_BUTTONS[key]):
            button.setAccessibleName(_(name))
        shown = QLabel()
        shown.setObjectName("TrayImage")
        for widget in (pick, clear, shown):
            layout.addWidget(widget)
        layout.addStretch()
        self._controls[key] = pick

        def show():
            path = str(self.model.value_of(key) or "")
            if path:
                shown.setPixmap(QIcon(path).pixmap(22, 22))
            else:
                shown.setText(_("Default"))
            clear.setEnabled(bool(path))

        def choose():
            path, _filter = QFileDialog.getOpenFileName(
                self, _(label), os.path.expanduser("~"), _("Images (*.svg *.png)")
            )
            if path:
                self.use_tray_image(key, path)

        pick.clicked.connect(choose)
        clear.clicked.connect(lambda: self.update_config(key, ""))
        self._tray_image_shows.append(show)
        show()
        self.form.addRow(_(label) + ":", self._with_hint(row, key))

    def use_tray_image(self, key, path):
        """Copies the picked image where trays find it and points the setting at the copy."""
        try:
            saved = str(self.model.saved.get(key, ""))
            copy = tray_image.install(path, TRAY_IMAGE_KEYS[key], keep={saved})
        except (OSError, ValueError) as e:
            QMessageBox.warning(self, _("Tray icon"), _("Could not use this image: {}").format(e))
            return
        self.update_config(key, copy)

    def _show_switch_hints(self):
        if not self._switch_hints:
            return
        # Auto restore is set on another page, which saves without telling this one.
        values = (self.dbus.get_config() or {}).get("values") or self.current_values
        hints = mode_page.switch_hints(self.dbus, values)
        for key, hint in self._switch_hints.items():
            hint.setText(hints[key])

    def load_data(self):
        """Standardized reload method (alias for load_config)."""
        self.load_config()

    def restore_defaults(self):
        """Resets current values to engine defaults."""
        self.blockSignals(True)
        try:
            defaults = self.model.reset_values()
            if defaults is not None:
                self.load_config(values=defaults)
        finally:
            self.blockSignals(False)

    def save_data(self) -> bool:
        """Commits all staged changes to DBus."""
        return self.model.save()

    def change_label(self):
        return self.model.label(getattr(self, "_last_changed_key", None))

    def update_config(self, key: str, new_value):
        """Updates internal state and notifies parent window of change."""
        if self._following:
            return
        self.model.set(key, new_value)
        self._last_changed_key = key
        self._apply_locks()
        if key == "Mode":
            self._show_mode()
        if key in ("InputMethod", "OutputCharset", "RetoneSelection"):
            self.refresh_status()
        if key in key_savings.KEYS:
            self._show_savings()
        if key in TRAY_KEYS:
            self._update_tray_preview()
            for show in self._tray_image_shows:
                show()
        if key in convert.SETTING_KEYS and self._convert_box is not None:
            self._convert_box.refresh()

        # Notify the parent window (NgoSenSettingsWindow) if it exists
        main_win = self.window()
        if hasattr(main_win, "on_changed"):
            main_win.on_changed()
