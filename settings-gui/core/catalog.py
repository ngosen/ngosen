# SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Which settings each page shows, in what order, and the line of help under each."""

from enum import Enum

from i18n import N_, _


class SettingsCategory(Enum):
    TYPING = "typing"
    QUICK = "quick"
    ADVANCED = "advanced"
    CONVERT = "convert"


TYPING_GROUP = N_("Typing")
TYPING_KEYS = N_("Typing keys")
SHORT_TYPING_GROUP = N_("Short typing")
MODE_GROUP = N_("Modes and the ` menu")
FIXING_GROUP = N_("Fixing words")
LOOK_GROUP = N_("Appearance")
APPS_GROUP = N_("Apps set apart")
LISTS_GROUP = N_("Dictionary and keymap")
CONVERT_CHARSETS = N_("Charsets")
LEARNING_GROUP = N_("Learning")
# Restoring defaults leaves these as the user set them: LearnDiacritics decides what is kept about
# them, and RetypeAfterSwitch has no switch left, though an older running Ngó Sen still lists it.
KEPT_ON_RESET = ("LearnDiacritics", "RetypeAfterSwitch")
# Settings the window no longer shows but fcitx5 still reads, with their defaults: fcitx5 leaves
# them out of what it describes, so Restore defaults and the report name them here.
HIDDEN_DEFAULTS = {
    "ModernStyle": "True",
    "FreeMarking": "True",
    "CapitalizeMacro": "True",
    "RawWordAfterSlash": "True",
}
# Choices shown as one checkbox: the value it sets when ticked, and when not.
ON_OFF_ENUMS = {"LockWordModifier": ("Ctrl", "Disabled")}


def on_off_label(key, value):
    """An older version could set Shift or Alt, which stays until the box is ticked again."""
    held = value if value in ("Shift", "Alt") else "Ctrl"
    return _("Tap {key} to keep the word as typed").format(key=held)


# A light and a dark panel, behind the tray icon preview.
TRAY_PANEL = ("#e6e6e6", "#2d2d2d")

# A page whose title is not its category's name.
PAGE_TITLES = {
    SettingsCategory.QUICK: N_("Quick typing"),
    SettingsCategory.ADVANCED: N_("Advanced"),
}

# A line under the title, for a page that holds what few people look for.
PAGE_LINES = {
    SettingsCategory.ADVANCED: N_("Settings you seldom need. Search finds every one of them."),
}

# Pages whose groups start folded, so the few settings someone came for are easy to find.
FOLDED = {SettingsCategory.ADVANCED}


def group_size(count):
    return _("1 setting") if count == 1 else _("{} settings").format(count)


# Groups show in this order; the first checkbox of a group carries the group name.
SETTINGS_MAP = {
    SettingsCategory.TYPING: {
        TYPING_GROUP: ["InputMethod", "ToggleKey"],
        N_("Fixing typos"): ["FixTypos"],
        LEARNING_GROUP: ["LearnDiacritics"],
    },
    SettingsCategory.QUICK: {
        TYPING_KEYS: ["W2U", "BracketTransform"],
        SHORT_TYPING_GROUP: ["ShortFinals", "ShortOnsets"],
        N_("Punctuation and capitals"): [
            "DoubleSpaceToPeriod",
            "AutoCapitalizeAfterPunctuation",
        ],
    },
    SettingsCategory.ADVANCED: {
        # Not in DEPENDS among themselves: Cứu dấu and the lock key work with guessing off.
        FIXING_GROUP: [
            "GuessDiacritics",
            "GuessInTerminals",
            "AutoNonVnRestore",
            "RetoneSelection",
            "LockWordModifier",
        ],
        APPS_GROUP: [],
        MODE_GROUP: [
            "Mode",
            "ModeMenuKey",
            "ToggleScope",
            "ShowModeTeencode",
            "ShowModeVim",
            "ShowModeLatex",
        ],
        N_("Charset"): ["OutputCharset"],
        LISTS_GROUP: [],
        N_("Macros"): ["DoubleHyphenToEmDash"],
        # The tray preview follows the last of these.
        LOOK_GROUP: [
            "UiLanguage",
            "SettingsToolkit",
            "TrayIconKind",
            "TrayImageVietnamese",
            "TrayImageEnglish",
            "TrayIconSize",
            "IconTheme",
        ],
    },
    SettingsCategory.CONVERT: {
        N_("Hotkey"): ["ConvertKey"],
        CONVERT_CHARSETS: ["ConvertFrom", "ConvertTo"],
        N_("After converting"): ["ConvertStripDiacritics", "ConvertCase"],
    },
}

# The rest of a hint, shown in place on asking, so the line under a setting stays short.
MORE = {
    "GuessDiacritics": N_(
        "tôi khong biet becomes tôi không biết. Once a sentence has a word you typed with marks, a plain word that is a word as it is"
        " stays so: tôi thay pin keeps thay. The first word of a sentence keeps the marks you"
        " typed: nothing before it tells which it needs. Made for everyday typing; do not expect"
        " much from whole sentences typed without marks or tricky sentences made to be hard to"
        " guess. A word can change again as the next ones come; Backspace right after a word puts"
        " it back as typed. Never in password fields. Tap Ctrl right after a space and the words it"
        " changed in the sentence go back as typed; tap again for its words. In a sentence typed"
        " without marks only the words it fixed go back, or its marks when it fixed none. Ctrl does"
        " this while it is the key to keep a word as typed."
    ),
    "FixTypos": N_(
        "mọi mguoifw becomes mọi người. With Telex, a word with two or three keys slipped to a key"
        " next to them is fixed too, as on phone keyboards: rhyws becomes thứ. Now and then it"
        " changes a word that was right, such as env to ven. With Đoán dấu off, a word you typed"
        " without marks, such as mac, is given none."
    ),
    "LearnDiacritics": N_(
        "This goes on while adding marks and fixing typos are off. A word you put back twice, with"
        " Backspace or Ctrl, is then typed as it was. Never in password fields."
    ),
    "OutputCharset": N_(
        "Unicode tổ hợp sends tone marks apart from their letters, which terminals and many apps"
        " handle badly. Cứu dấu works only with Unicode."
    ),
}

# Rows that open a page of their own, as (page name, button, hint): the tables need the room.
PAGE_LINKS = {
    APPS_GROUP: [
        (
            "per-app",
            N_("Open the app list…"),
            N_("What each app keeps of its own, such as its mode or language."),
        )
    ],
    LISTS_GROUP: [
        (
            "dictionary",
            N_("Custom dictionary…"),
            N_("Words Auto Restore leaves as you type them, such as names."),
        ),
        ("keymap", N_("Custom keymap…"), N_("Choose which key gives which mark.")),
    ],
}

# Pages reached from a row of another page rather than from the sidebar.
SUBPAGES = {"per-app": "advanced", "dictionary": "advanced", "keymap": "advanced"}

# These groups have no checkbox always in sight to carry their name, so the Qt window gives it a
# line of its own.
GROUPS_WITH_NAME_LINE = {TYPING_KEYS, SHORT_TYPING_GROUP, LOOK_GROUP, LEARNING_GROUP}

# One line under a setting, saying what the user sees.
HINTS = {
    "ToggleKey": N_("Tap it alone to switch. The tray icon shows V while typing Vietnamese."),
    "ToggleScope": N_(
        "All apps switches English/Vietnamese everywhere except apps set to OFF; Each app remembers a separate choice for each app."
    ),
    "EnableMacroInOffMode": N_("Abbreviations also expand while the mode is Off."),
    "ChatShorthand": N_(
        "ko gives không, dc gives được. Backspace right after the space gives back what you typed."
        " To keep one as typed, turn off Expand for it in the macro list."
    ),
    "ChatShorthandInTerminals": N_(
        "For chatting in a terminal app, in Gõ Sen. Commands get them too: cd ko becomes cd không. "
        "Two keys swapped or one too many are fixed when sure: xin hcaof becomes xin chào."
    ),
    "AutoNonVnRestore": N_("Typing windows still gives windows."),
    "LockWordModifier": N_(
        "Tap the key alone to keep the word as shown: tunx, Ctrl → tũn, with no restore or macro."
    ),
    "UiLanguage": N_("The tray menu changes at once, this window the next time it opens."),
    "SettingsToolkit": N_(
        "GTK matches GNOME, Cinnamon and Xfce, Qt matches KDE and most other desktops."
    ),
    "OutputCharset": N_(
        "Keep Unicode unless an old document or app needs another one, such as TCVN3 (ABC)."
    ),
    "W2U": N_(
        "Non-Start: nhw → như, but w alone stays w. Everywhere: w alone gives ư too. With Telex, uw always gives ư."
    ),
    "BracketTransform": N_(
        "ch]a → chưa, m[f → mờ. Non-Start leaves a bracket at the start of a word: [[ stays [[."
    ),
    "ShortFinals": N_(
        "At the end of a word, g for ng, h for nh and k for ch: khoog → không, ah → anh."
        " A few English words change too: log gives long."
    ),
    "ShortOnsets": N_(
        "At the start of a word, z for đ, f for ph, j for gi and q for qu: zi → đi, jos → gió."
        " zalo and facebook stay as typed, but fair gives phải."
    ),
    "DoubleSpaceToPeriod": N_("ban and Space twice gives “ban. ”."),
    "DoubleHyphenToEmDash": N_("a--b → a—b."),
    "AutoCapitalizeAfterPunctuation": N_(
        "ban. tooi → ban. Tôi, and xin → Xin in an empty field or on a new line. Not in address bars or some apps; on GNOME 47 and later, Chrome and similar apps skip an empty field."
    ),
    "RetoneSelection": N_(
        "Select one word to change its tone (nhanh + s → nhánh). Press s again to get s back, or use Tab or Esc in Gõ Sen."
    ),
    "GuessDiacritics": N_(
        "Adds marks to words typed without them: toi di hoc becomes toi đi học. It also changes"
        " words meant without marks, such as mac, so it is off by default."
    ),
    "FixTypos": N_(
        "Fixes a word whose keys slipped, keeping the marks you typed: xem phmi becomes xem phim."
        " Backspace right after a fixed word puts it back as typed."
    ),
    "GuessInTerminals": N_(
        "Adds marks and fixes typos in terminals too. A terminal does not let Ngó Sen read back"
        " what you typed, so changes there are wrong more often and Backspace cannot bring back"
        " what you typed."
    ),
    "LearnDiacritics": N_(
        "Words you type with marks are kept on this computer so guesses fit how you write. Never"
        " sent anywhere."
    ),
    "ModeMenuKey": N_(
        "Opens a menu to pick a mode for the app in use. Only while typing Vietnamese; in English the key types as usual. "
        "OFF keeps the app in English even when other apps type Vietnamese."
    ),
    "ShowModeTeencode": N_(
        "Key t in the mode menu. Words like zậy, đag and nhữg keep their marks in the apps where it is on."
    ),
    "ShowModeVim": N_(
        "Key v in the mode menu. For Vim and Vim plugins: commands after Esc go through as typed."
    ),
    "ShowModeLatex": N_(
        "Key l in the mode menu. A LaTeX command and Space give its symbol: \\alpha gives α."
    ),
    "ConvertKey": N_(
        "Select text in an app, then press this key. The text changes in place; Ctrl+Z brings it back."
    ),
    "ConvertFrom": N_("Old documents are often TCVN3."),
    "ConvertStripDiacritics": N_("Tiếng Việt becomes Tieng Viet."),
    "TrayIconKind": N_("Picking V / E or vi / en adds a choice of colour for them."),
    "TrayImageVietnamese": N_("Square SVG, or PNG from 64×64, on a transparent background."),
    "TrayIconSize": N_(
        "Large draws the Ngó Sen icon bigger in its tray slot. No change on GNOME, where it already fills the slot."
    ),
    "IconTheme": N_(
        "Light suits a light panel, Dark a dark one; Auto follows the light or dark setting of the desktop."
    ),
}

# In place of HINTS while the input method is VNI.
VNI_HINTS = {
    "BracketTransform": N_(
        "ch]a → chưa, m[2 → mờ. Non-Start leaves a bracket at the start of a word: [[ stays [[."
    ),
    "ShortFinals": N_(
        "At the end of a word, g for ng, h for nh and k for ch: kho6g → không, ah → anh."
        " A few English words and codes change too: log gives long, log2 gives lòng."
    ),
    "ShortOnsets": N_(
        "At the start of a word, z for đ, f for ph, j for gi and q for qu: zi → đi, fai3 → phải."
        " zalo and facebook stay as typed, but fan1 gives phán."
    ),
}

MODE_BUTTON_ORDER = ["Sen", "Preedit"]
MODE_HINTS = {
    "Sen": N_("Text goes straight into the app as you type."),
    "Preedit": N_(
        "The word is underlined until it is done. Use it in an app that Sen does not work with."
    ),
}


def shown_mode(saved):
    """The switch key picks English, so a saved OFF types as Sen."""
    return "Sen" if saved == "OFF" else saved


# Each language is named in itself, so it can be found whichever one the window is in.
LANGUAGE_NAMES = {"Vietnamese": "Tiếng Việt", "English": "English"}

# What a word looks like while typing it, shown under the input method.
TYPING_EXAMPLES = {
    "Telex": "vieetj → việt",
    "VNI": "vie65t → việt",
    "VIQR": "vie^.t → việt",
    "Telex + VNI": "vieetj → việt",
    "Telex + VNI + VIQR": "vieetj → việt",
}


# Settings that do nothing unless another one, shown next to them, holds this value.
DEPENDS = {
    "GuessInTerminals": ("GuessDiacritics", "True"),
    "ChatShorthandInTerminals": ("ChatShorthand", "True"),
    "IconTheme": ("TrayIconKind", ("V / E", "vi / en")),
    "TrayIconSize": ("TrayIconKind", "Colour icon"),
    "TrayImageVietnamese": ("TrayIconKind", "Custom image"),
    "TrayImageEnglish": ("TrayIconKind", "Custom image"),
    "EnableMacroInOffMode": ("EnableMacro", "True"),
    "TimeFormat": ("EnableMacro", "True"),
    "DateFormat": ("EnableMacro", "True"),
}

# Other settings that also make one in DEPENDS count.
ALSO_DEPENDS = {
    "GuessInTerminals": [("FixTypos", "True")],
}

# A second value that also makes a setting count, next to the one in DEPENDS.
# fcitx5 stores TrayIconKind by the name it shows; these name the letters each one draws.
TRAY_LETTERS = {
    "V / E": ("fcitx-ngosen", "fcitx-ngosen-off"),
    "vi / en": ("fcitx-ngosen-text-vi", "fcitx-ngosen-text-en"),
}


TRAY_IMAGE_KEYS = {"TrayImageVietnamese": "vi", "TrayImageEnglish": "en"}
# Screen readers hear these, as both rows have the same two buttons.
TRAY_IMAGE_BUTTONS = {
    "TrayImageVietnamese": (
        N_("Choose the tray image for Vietnamese"),
        N_("Remove the tray image for Vietnamese"),
    ),
    "TrayImageEnglish": (
        N_("Choose the tray image for English"),
        N_("Remove the tray image for English"),
    ),
}
TRAY_KEYS = ("TrayIconKind", *TRAY_IMAGE_KEYS, "TrayIconSize", "IconTheme")


def _holds(controller, needed, value_of):
    value = value_of(controller)
    if value is None:
        return True
    allowed = (needed,) if isinstance(needed, str) else needed
    return str(value).lower() in (v.lower() for v in allowed)


def locked_by(key, value_of):
    """The setting that keeps key from doing anything right now, or None.

    value_of(name) gives a setting's value, or None when fcitx5 does not report that setting.
    """
    controller, needed = DEPENDS.get(key, (None, None))
    if controller is None:
        return None
    for also, also_needed in ALSO_DEPENDS.get(key, ()):
        if not locked_by(also, value_of) and _holds(also, also_needed, value_of):
            return None
    # A controller locked itself cannot be changed, so what locks it comes first.
    return locked_by(controller, value_of) or (
        None if _holds(controller, needed, value_of) else controller
    )
