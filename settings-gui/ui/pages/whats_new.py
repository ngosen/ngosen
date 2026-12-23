# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The "What's new & tips" page: recent features and typing tips, each with a way to its setting."""

from core.whats_new_content import FEATURES, TIPS
from i18n import _
from qtpy.QtCore import Qt, QUrl
from qtpy.QtGui import QDesktopServices
from qtpy.QtWidgets import (
    QFrame,
    QHBoxLayout,
    QLabel,
    QPushButton,
    QScrollArea,
    QVBoxLayout,
    QWidget,
)

from ui import brand
from ui.pages.dynamic_settings import CardWidget, GroupHeader
from ui.typography import emphasize, page_title

# Sidebar pages the tips point at, named as they are in the window.
PAGE_TITLES = {
    "macros": _("Quick typing"),
    "check": _("Check my machine"),
    "per-app": _("Per app"),
}


class WhatsNewPage(QWidget):
    """Read-only, so the window neither saves it nor searches it for settings."""

    searchable = False

    def __init__(self, open_setting, show_page, parent=None):
        super().__init__(parent)
        self._open_setting = open_setting
        self._show_page = show_page
        self._setup_ui()

    def _setup_ui(self):
        root = QVBoxLayout(self)
        root.setContentsMargins(0, 0, 0, 0)
        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.NoFrame)
        content = QWidget()
        layout = QVBoxLayout(content)
        layout.setContentsMargins(30, 20, 30, 20)
        layout.setSpacing(16)
        layout.addWidget(page_title(_("What's new & tips")))

        newest = FEATURES[0]["version"]
        self._add_features(layout, [f for f in FEATURES if f["version"] == newest])

        self.tips_heading = self._heading(_("Tips"))
        layout.addWidget(self.tips_heading)
        for tip in TIPS:
            layout.addWidget(self._tip_row(tip))
        # Folded so the tips stay near the top.
        earlier = [f for f in FEATURES if f["version"] != newest]
        versions = f"{earlier[0]['version']} – {earlier[-1]['version']}"
        self.earlier_header = GroupHeader(_("Earlier versions"), versions)
        layout.addWidget(self.earlier_header)
        folded = QWidget()
        folded_layout = QVBoxLayout(folded)
        folded_layout.setContentsMargins(0, 0, 0, 0)
        folded_layout.setSpacing(16)
        self._add_features(folded_layout, earlier)
        folded.hide()
        self.earlier_header.toggled.connect(folded.setVisible)
        layout.addWidget(folded)
        layout.addStretch()
        scroll.setWidget(content)
        root.addWidget(scroll)
        self.scroll = scroll

    def _add_features(self, layout, features):
        version = None
        for feature in features:
            if feature["version"] != version:
                version = feature["version"]
                layout.addWidget(self._heading(_("New in {}").format(version)))
            layout.addWidget(self._card(feature))

    def show_tips(self):
        # Lays the page out first; alone it would stop with the heading at the bottom edge.
        self.scroll.ensureWidgetVisible(self.tips_heading)
        self.scroll.verticalScrollBar().setValue(self.tips_heading.y() - 20)

    @staticmethod
    def _heading(text):
        return emphasize(QLabel(text), 1.15)

    def _card(self, feature):
        card = CardWidget()
        card.content_layout.addWidget(emphasize(QLabel(_(feature["title"]))))
        how = QLabel(_(feature["how"]))
        how.setWordWrap(True)
        card.content_layout.addWidget(how)
        if feature["example"]:
            example = QLabel(feature["example"])
            example.setObjectName("TypingExample")
            example.setFont(brand.sized_font(16))
            card.content_layout.addWidget(example)
        buttons = QHBoxLayout()
        buttons.addStretch()
        if "link" in feature:
            label, url = feature["link"]
            link = QPushButton(_(label))
            link.setProperty("url", url)
            link.clicked.connect(lambda: QDesktopServices.openUrl(QUrl(url)))
            buttons.addWidget(link)
        button = self._open_button(feature["target"])
        if button:
            buttons.addWidget(button)
        card.content_layout.addLayout(buttons)
        return card

    def _tip_row(self, tip):
        row = QWidget()
        layout = QHBoxLayout(row)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(12)
        text = QLabel(_(tip["text"]))
        text.setWordWrap(True)
        layout.addWidget(text, 1)
        button = self._open_button(tip["target"])
        if button:
            layout.addWidget(button, alignment=Qt.AlignTop)
        return row

    def _open_button(self, target):
        if target is None:
            return None
        kind, name = target
        if kind == "setting":
            button = QPushButton(_("Open setting"))
            button.clicked.connect(lambda: self._open_setting(name))
        else:
            button = QPushButton(_("Open the {} page").format(PAGE_TITLES[name]))
            button.clicked.connect(lambda: self._show_page(name))
        button.setProperty("target", target)
        return button
