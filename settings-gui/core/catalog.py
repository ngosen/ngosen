# SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Which settings each page shows, in what order, and the line of help under each."""

from enum import Enum

from i18n import N_, _


class SettingsCategory(Enum):
    APPEARANCE = "appearance"
    TYPING = "typing"
    SHORTCUTS = "shortcuts"
    CONVERT = "convert"
    EMOJI = "emoji"
    GUESSING = "guessing"


TYPING_GROUP = N_("Typing")
TYPING_KEYS = N_("Typing keys")
MODE_SWITCHING = N_("Mode switching")
TRAY_ICON = N_("Tray icon")
TRAY_MENU = N_("Show in the tray menu")
CONVERT_CHARSETS = N_("Charsets")
EMOJI_GROUP = N_("Emoji")
LEARNING_GROUP = N_("Learning")
SUGGESTIONS_GROUP = N_("Word suggestions")
# Restoring defaults leaves these as the user set them: LearnDiacritics decides what is kept about
# them, and RetypeAfterSwitch has no switch left, though an older running Ngó Sen still lists it.
KEPT_ON_RESET = ("LearnDiacritics", "RetypeAfterSwitch")


def menu_entry_count(shown, total):
    """The line on the closed tray menu group: how many of its entries the menu shows."""
    return _("{} of {} entries").format(shown, total)


# A light and a dark panel, behind the tray icon preview.
TRAY_PANEL = ("#e6e6e6", "#2d2d2d")

# Under "Show in the tray menu" each checkbox names the menu entry and shows its icon.
MENU_ENTRIES = {
    "ShowMenuInputMethod": (N_("Input Method"), "input-keyboard"),
    "ShowMenuCharset": (N_("Charset"), "character-set"),
    "ShowMenuMacro": (N_("Macro"), "document-edit"),
    "ShowMenuCapitalizeMacro": (N_("Capitalize Macro"), "format-text-uppercase"),
    "ShowMenuAutoCapitalize": (N_("Auto Capitalize"), "format-text-capitalize"),
    "ShowMenuAutoRestore": (N_("Auto Restore Invalid Words"), "edit-undo"),
    "ShowMenuDictionary": (N_("Custom Dictionary"), "accessories-dictionary"),
}

# Only Breeze has these three; elsewhere (Adwaita, Yaru) the window shows the copies Ngó Sen installs.
MENU_ICON_FALLBACKS = {
    "character-set": "ngosen-charset",
    "format-text-uppercase": "ngosen-capitalize-macro",
    "format-text-capitalize": "ngosen-auto-capitalize",
}

# A page whose title is not its category's name.
PAGE_TITLES = {SettingsCategory.GUESSING: N_("Word guessing")}

# Groups show in this order; the first checkbox of a group carries the group name.
SETTINGS_MAP = {
    SettingsCategory.TYPING: {
        TYPING_GROUP: ["Mode", "InputMethod", "OutputCharset"],
        # The switch others depend on comes first.
        N_("Fixing words"): [
            "AutoNonVnRestore",
            "DdFreeStyle",
        ],
        N_("Tone marks"): ["ModernStyle", "FreeMarking", "BackspaceRemovesTone"],
        TYPING_KEYS: ["W2U", "BracketTransform", "LockWordModifier"],
        N_("Quick typing"): [
            "DoubleSpaceToPeriod",
            "DoubleHyphenToEmDash",
            "AutoCapitalizeAfterPunctuation",
            "CapitalizeStartOfText",
            "RawWordAfterSlash",
        ],
    },
    SettingsCategory.GUESSING: {
        N_("Adding marks"): ["GuessDiacritics", "GuessSayings"],
        N_("Fixing typos"): ["FixTypos", "GuessFixStrength", "WideFixing", "GuessInTerminals"],
        LEARNING_GROUP: ["LearnDiacritics", "KeepAfter"],
        SUGGESTIONS_GROUP: ["WordPhrases"],
        # Not in DEPENDS: it works with guessing off.
        N_("Cứu dấu"): ["RetoneSelection"],
    },
    SettingsCategory.EMOJI: {
        EMOJI_GROUP: [
            "EmojiSuggestions",
            "EmojiOfferAt",
            "EmojiPickKeys",
            "EmojiShown",
            "EmojiPlacement",
            "EmojiBuiltinWords",
            "YahooEmoticons",
            "EnglishEmojiKeywords",
        ],
    },
    SettingsCategory.SHORTCUTS: {
        N_("Hotkeys"): ["ToggleKey", "ToggleScope", "ModeMenuKey", "CycleModeKey"],
        MODE_SWITCHING: [
            "ShortcutSen",
            "ShortcutPreedit",
            "ShortcutEmoji",
            "ShortcutSuggest",
            "ShortcutTeencode",
            "ShortcutOff",
            "ShortcutVim",
        ],
    },
    SettingsCategory.CONVERT: {
        N_("Hotkey"): ["ConvertKey"],
        CONVERT_CHARSETS: ["ConvertFrom", "ConvertTo"],
        N_("After converting"): ["ConvertStripDiacritics", "ConvertCase"],
    },
    SettingsCategory.APPEARANCE: {
        N_("Language"): ["UiLanguage"],
        TRAY_ICON: [
            "TrayIconKind",
            "TrayImageVietnamese",
            "TrayImageEnglish",
            "TrayIconSize",
            "IconTheme",
        ],
        TRAY_MENU: list(MENU_ENTRIES),
        N_("Settings Window"): ["SettingsToolkit"],
    },
}

# These groups have no checkbox always in sight to carry their name, so the Qt window gives it a
# line of its own.
GROUPS_WITH_NAME_LINE = {TYPING_KEYS, TRAY_ICON, LEARNING_GROUP}

# One line under a setting, saying what the user sees.
HINTS = {
    "ToggleKey": N_("Tap it alone to switch. The tray icon shows V while typing Vietnamese."),
    "ToggleScope": N_(
        "All apps switches English/Vietnamese everywhere except apps set to OFF; Each app remembers a separate choice for each app."
    ),
    "CapitalizeMacro": N_("kg gives khô gà, Kg gives Khô gà, KG gives KHÔ GÀ."),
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
        "Tap the key alone to keep the word as shown: tunx, Ctrl → tũn, with no restore or macro. Alt also shows the menu bar in some apps."
    ),
    "FreeMarking": N_("Tone marks can also go at the end of the word."),
    "UiLanguage": N_("The tray menu changes at once, this window the next time it opens."),
    "SettingsToolkit": N_(
        "GTK matches GNOME, Cinnamon and Xfce, Qt matches KDE and most other desktops."
    ),
    "BackspaceRemovesTone": N_(
        "z in Telex (0 in VNI) removes the tone mark even with this off. On a word without one, Backspace deletes as usual."
    ),
    "OutputCharset": N_(
        "Keep Unicode unless an old document or app needs another one, such as TCVN3 (ABC). "
        "Unicode tổ hợp sends tone marks apart from their letters, which terminals and many apps "
        "handle badly. Cứu dấu works only with Unicode."
    ),
    "DdFreeStyle": N_("dd and Space stays đ instead of going back to dd."),
    "ModernStyle": N_("hoà, khoẻ, thuý, tuỳ. Off: hòa, khỏe, thúy, tùy."),
    "W2U": N_(
        "Non-Start: nhw → như, but w alone stays w. Everywhere: w alone gives ư too. uw always gives ư."
    ),
    "BracketTransform": N_(
        "ch]a → chưa, m[f → mờ. Non-Start leaves a bracket at the start of a word: [[ stays [[."
    ),
    "DoubleSpaceToPeriod": N_("ban and Space twice gives “ban. ”."),
    "DoubleHyphenToEmDash": N_("a--b → a—b."),
    "AutoCapitalizeAfterPunctuation": N_("ban. tooi → ban. Tôi. The same after Enter."),
    "CapitalizeStartOfText": N_(
        "xin → Xin in an empty field or on a new line. Not in address bars or some apps; on GNOME 47 and later, Chrome and similar apps skip an empty field."
    ),
    "RetoneSelection": N_(
        "Select one word to change its tone (nhanh + s → nhánh). Press s again to get s back, or use Tab or Esc in Gõ Sen. In Gõ Sen, select two or more words and press w (Telex) or 7/8 (VNI) to add missing marks."
    ),
    "EmojiSuggestions": N_(
        "cười shows ; 😂 Tab 🤣 … next to the cursor; press a key to put that emoji in, and Backspace"
        " right after to take it back. Esc keeps the word. haha and :) are replaced. Only where the"
        " hint is known to show."
    ),
    "EmojiPickKeys": N_(
        "Each emoji shows its key; the ones after those take 1, 2, 3. With one emoji, ; and Tab"
        " both pick it. Tab numbers them: Tab, then a digit, as with VNI, whose digits add marks."
    ),
    "EmojiShown": N_("A keyword has at most 5 emoji."),
    "EmojiBuiltinWords": N_(
        "Off: only the words you turn on below offer emoji. Click a word to turn it on, or Turn all"
        " on for every word of that emoji."
    ),
    "YahooEmoticons": N_(
        "=)) and :x offer 🤣 and 😍, like on Yahoo Messenger; picking one swaps the code for the emoji."
    ),
    "EnglishEmojiKeywords": N_(
        "cat and thumbs up also offer 🐈 and 👍, from the Unicode list of English words. Words that"
        " are also Vietnamese, like can, are left out."
    ),
    "EmojiOfferAt": N_(
        "At the end of a sentence: the emoji of the sentence show while you type. After . ! ? or a"
        " short pause, press the key of the one you want; it goes at the cursor. Esc hides them until"
        " the next sentence."
        " After each word: the list shows as soon as a keyword is typed."
    ),
    "EmojiPlacement": N_(
        "After the word: cười 😂. Instead of the word: 😂. haha and :) are always replaced."
    ),
    "GuessDiacritics": N_(
        "Adds marks to words typed without them: toi di hoc becomes toi đi học,"
        " tôi khong biet becomes tôi không biết. It also changes words meant without marks, such as"
        " mac, so it is off by default. Once a sentence has a word you"
        " typed with marks, a plain word that is a word as it is stays so: tôi thay pin keeps thay."
        " The first word of a sentence keeps the marks you typed: nothing before it tells which"
        " it needs. Made for everyday typing; do not expect much from whole sentences typed without marks"
        " or tricky sentences made to be hard to guess. A word can change again as the next ones"
        " come; Backspace right after a word puts it back as typed. Never in password fields. Tap"
        " Ctrl right after a space and the words it changed in the sentence go back as typed; tap"
        " again for its words. In a sentence typed without marks only the words it fixed go back,"
        " or its marks when it fixed none. Ctrl does this while it is the key to keep a word as typed."
    ),
    "FixTypos": N_(
        "Fixes a word whose keys slipped, keeping the marks you typed: xem phmi becomes xem phim,"
        " mọi mguoifw becomes mọi người. With Đoán dấu off, a word you typed without marks, such as"
        " mac, is given none. Backspace right after a fixed word puts it back as typed."
    ),
    "GuessFixStrength": N_(
        "Stronger fixes more typos, and now and then changes a word that was right. A new level"
        " applies from the next thing you type."
    ),
    "WideFixing": N_(
        "An experiment, with Telex only. Also fixes a word with two or three keys slipped to a key"
        " next to them, as phone keyboards do: rhyws becomes thứ, ffuwowhgf becomes trường. It may"
        " change a short word it does not know, such as env to ven. In most apps, Backspace right"
        " after a fixed word puts it back as typed."
    ),
    "GuessInTerminals": N_(
        "Adds marks and fixes typos in terminals too. A terminal does not let Ngó Sen read back"
        " what you typed, so changes there are wrong more often and Backspace cannot bring back"
        " what you typed."
    ),
    "GuessSayings": N_(
        "Ca dao, tục ngữ and verse typed without marks get the marks of a list of about 43,000"
        " lines once four words in a row match. With Đoán dấu off, they keep the marks you typed,"
        " and Word suggestions still offer the rest of a line typed with marks. Uses about 8 MB"
        " more memory, which stays taken until Ngó Sen restarts even after you turn this off."
    ),
    "KeepAfter": N_(
        "A word put back this many times, with Backspace or Ctrl, is typed as it was from then on."
    ),
    "WordPhrases": N_(
        "Also offers the word being typed with the words that often follow it, such as công ty"
        " for cong. With 3 words, a third word comes only when it is likely."
    ),
    "LearnDiacritics": N_(
        "Words you type with marks are kept on this computer so guesses fit how you write, even"
        " while adding marks and fixing typos are off. Never in password fields, and never sent"
        " anywhere."
    ),
    "RawWordAfterSlash": N_(
        "/cost and /usr/share stay as typed, at the start of a line or after a space, so chat commands and file paths work. và/hoặc and @tên still get tones."
    ),
    "ModeMenuKey": N_(
        "Opens a menu to pick a mode for the app in use. Only while typing Vietnamese; in English the key types as usual."
    ),
    "ConvertKey": N_(
        "Select text in an app, then press this key. The text changes in place; Ctrl+Z brings it back."
    ),
    "ConvertFrom": N_("Old documents are often TCVN3."),
    "ConvertStripDiacritics": N_("Tiếng Việt becomes Tieng Viet."),
    "CycleModeKey": N_(
        "Moves the app in use to the next mode in the list below, and remembers it for that app. "
        "With All apps, choosing Sen or Preedit while in English turns Vietnamese on for all apps."
    ),
    "ModeOrder": N_(
        "With the mode menu open, press a mode's key to pick it for the app in use. Pick the app's default mode (usually Sen, sometimes Preedit) "
        "to follow the global setting and switch key again; OFF stays set for the app and keeps it in English even when other apps type Vietnamese. "
        "With All apps, the switch key in an OFF app opens the mode menu; pick Sen or Preedit there to type Vietnamese in that app."
    ),
    "TrayIconKind": N_("Picking V / E or vi / en adds a choice of colour for them."),
    "TrayImageVietnamese": N_("Square SVG, or PNG from 64×64, on a transparent background."),
    "TrayIconSize": N_(
        "Large draws the Ngó Sen icon bigger in its tray slot. No change on GNOME, where it already fills the slot."
    ),
    "IconTheme": N_(
        "Light suits a light panel, Dark a dark one; Auto follows the light or dark setting of the desktop."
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


MODE_SHORTCUT_TO_VISIBILITY = {
    "ShortcutSen": "ShowModeSen",
    "ShortcutPreedit": "ShowModePreedit",
    "ShortcutEmoji": "ShowModeEmoji",
    "ShortcutSuggest": "ShowModeSuggest",
    "ShortcutTeencode": "ShowModeTeencode",
    "ShortcutOff": "ShowModeOff",
    "ShortcutVim": "ShowModeVim",
}


def mode_order(saved):
    """The mode menu order as the window shows it: known modes only, missing ones at the end."""
    known = list(MODE_KEY_TO_INTERNAL_NAME.values())
    # An order saved before a mode was dropped still names it.
    order = [n for n in dict.fromkeys(str(saved).split(",")) if n in known]
    return order + [n for n in known if n not in order]


MODE_KEY_TO_INTERNAL_NAME = {
    "ShortcutSen": "Sen",
    "ShortcutPreedit": "Preedit",
    "ShortcutEmoji": "Emoji",
    "ShortcutSuggest": "Suggest",
    "ShortcutTeencode": "Teencode",
    "ShortcutOff": "Off",
    "ShortcutVim": "Vim",
}

MODE_SHORTCUT_KEYS = list(MODE_SHORTCUT_TO_VISIBILITY.keys())

# Settings that do nothing unless another one, shown next to them, holds this value.
DEPENDS = {
    "DdFreeStyle": ("AutoNonVnRestore", "True"),
    "GuessFixStrength": ("FixTypos", "True"),
    "WideFixing": ("FixTypos", "True"),
    "GuessInTerminals": ("GuessDiacritics", "True"),
    "GuessSayings": ("GuessDiacritics", "True"),
    "ChatShorthandInTerminals": ("ChatShorthand", "True"),
    "KeepAfter": ("LearnDiacritics", "True"),
    "WordPhrases": ("GuessDiacritics", "True"),
    "IconTheme": ("TrayIconKind", ("V / E", "vi / en")),
    "TrayIconSize": ("TrayIconKind", "Colour icon"),
    "TrayImageVietnamese": ("TrayIconKind", "Custom image"),
    "TrayImageEnglish": ("TrayIconKind", "Custom image"),
    "CapitalizeMacro": ("EnableMacro", "True"),
    "EnableMacroInOffMode": ("EnableMacro", "True"),
    "TimeFormat": ("EnableMacro", "True"),
    "YahooEmoticons": ("EmojiBuiltinWords", "True"),
    "EmojiBuiltinWords": ("EmojiSuggestions", "True"),
    "EmojiPickKeys": ("EmojiSuggestions", "True"),
    "EmojiShown": ("EmojiSuggestions", "True"),
    "EmojiPlacement": ("EmojiSuggestions", "True"),
    "EmojiOfferAt": ("EmojiSuggestions", "True"),
    "EnglishEmojiKeywords": ("EmojiBuiltinWords", "True"),
    "DateFormat": ("EnableMacro", "True"),
    **{shortcut: (shown, "True") for shortcut, shown in MODE_SHORTCUT_TO_VISIBILITY.items()},
}

# Other settings that also make one in DEPENDS count: fixing typos reads Đoán dấu's table, and
# suggestions, sayings among them, come from that table, which learning opens too.
ALSO_DEPENDS = {
    "GuessInTerminals": [("FixTypos", "True")],
    "GuessSayings": [("FixTypos", "True"), ("LearnDiacritics", "True")],
    "WordPhrases": [("FixTypos", "True"), ("LearnDiacritics", "True")],
}

# A second value that also makes a setting count, next to the one in DEPENDS.
# fcitx5 stores TrayIconKind by the name it shows; these name the letters each one draws.
TRAY_LETTERS = {
    "V / E": ("fcitx-ngosen", "fcitx-ngosen-off"),
    "vi / en": ("fcitx-ngosen-text-vi", "fcitx-ngosen-text-en"),
}

# The EmojiPickKeys value where Tab numbers the list and a digit picks.
EMOJI_TAB_NUMBERS = "Tab numbers them, then a digit"
_EMOJI_KEYS = {
    "; the first, Tab the second": (";", "Tab"),
    "Tab the first, ; the second": ("Tab", ";"),
    "; the first": (";",),
    "Tab the first": ("Tab",),
}


def emoji_pick_example(value, emoji):
    """The offer as it shows with the keys chosen, and the key that then picks the second emoji."""
    keys = _EMOJI_KEYS.get(value, _EMOJI_KEYS["; the first, Tab the second"])
    labels = [*keys, *(f"{i}." for i in range(1, len(emoji) - len(keys) + 1))]
    return "  ".join(f"{k} {e}" for k, e in zip(labels, emoji)), labels[1].rstrip(".")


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
