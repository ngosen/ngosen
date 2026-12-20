# SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Which settings each page shows, in what order, and the line of help under each."""

from enum import Enum

from i18n import N_, _


class SettingsCategory(Enum):
    APPEARANCE = "appearance"
    TYPING = "typing"
    QUICK = "quick"
    SHORTCUTS = "shortcuts"
    MODES = "modes"
    CONVERT = "convert"
    EMOJI = "emoji"
    GUESSING = "guessing"


TYPING_GROUP = N_("Typing")
TYPING_KEYS = N_("Typing keys")
SHORT_TYPING_GROUP = N_("Short typing")
MODE_MENU_GROUP = N_("Mode menu")
TYPING_STYLES_GROUP = N_("Typing styles")
MODE_SWITCHES_GROUP = N_("Per-app switches")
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
PAGE_TITLES = {
    SettingsCategory.GUESSING: N_("Word guessing"),
    SettingsCategory.QUICK: N_("Quick typing"),
}

# Groups show in this order; the first checkbox of a group carries the group name.
SETTINGS_MAP = {
    SettingsCategory.TYPING: {
        TYPING_GROUP: ["Mode", "InputMethod", "OutputCharset"],
        N_("Fixing words"): ["AutoNonVnRestore", "RawWordAfterSlash", "LockWordModifier"],
        N_("Tone marks"): ["ModernStyle", "FreeMarking", "BackspaceRemovesTone"],
    },
    SettingsCategory.QUICK: {
        TYPING_KEYS: ["W2U", "BracketTransform"],
        SHORT_TYPING_GROUP: ["ShortFinals", "ToneEndsWord", "ShortOnsets"],
        N_("Punctuation and capitals"): [
            "DoubleSpaceToPeriod",
            "DoubleHyphenToEmDash",
            "AutoCapitalizeAfterPunctuation",
        ],
    },
    SettingsCategory.GUESSING: {
        N_("Adding marks"): ["GuessDiacritics", "GuessSayings"],
        N_("Fixing typos"): ["FixTypos", "GuessInTerminals"],
        LEARNING_GROUP: ["LearnDiacritics"],
        SUGGESTIONS_GROUP: ["PhraseSuggestions"],
        # Not in DEPENDS: it works with guessing off.
        N_("Cứu dấu"): ["RetoneSelection"],
    },
    SettingsCategory.EMOJI: {
        EMOJI_GROUP: [
            "EmojiSuggestions",
            "EmojiOfferAt",
            "EmojiPlacement",
            "EmojiBuiltinWords",
            "YahooEmoticons",
            "EnglishEmojiKeywords",
        ],
    },
    SettingsCategory.SHORTCUTS: {
        N_("Hotkeys"): ["ToggleKey", "ToggleScope"],
    },
    SettingsCategory.MODES: {
        MODE_MENU_GROUP: ["ModeMenuKey", "CycleModeKey"],
        TYPING_STYLES_GROUP: ["ShortcutSen", "ShortcutPreedit", "ShortcutOff"],
        MODE_SWITCHES_GROUP: [
            "ShortcutEmoji",
            "ShortcutSuggest",
            "ShortcutTeencode",
            "ShortcutVim",
            "ShortcutLatex",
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
GROUPS_WITH_NAME_LINE = {TYPING_KEYS, SHORT_TYPING_GROUP, TRAY_ICON, LEARNING_GROUP}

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
    "ModernStyle": N_("hoà, khoẻ, thuý, tuỳ. Off: hòa, khỏe, thúy, tùy."),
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
    "ToneEndsWord": N_(
        "No Space after a word that ends with its tone key: cosnhaf → có nhà. Only for people who"
        " type the tone last; typed right after the vowel, it cuts the word in two. Words that are"
        " also English, such as bus, still need Space."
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
        "Select one word to change its tone (nhanh + s → nhánh). Press s again to get s back, or use Tab or Esc in Gõ Sen. In Gõ Sen, select two or more words and press w (Telex) or 7/8 (VNI) to add missing marks."
    ),
    "EmojiSuggestions": N_(
        "cười shows ; 😂 Tab 🤣 … next to the cursor; press a key to put that emoji in, and Backspace"
        " right after to take it back. Esc keeps the word, so ; can be typed. haha and :) are"
        " replaced. Only where the hint is known to show."
    ),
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
        " mọi mguoifw becomes mọi người. With Telex, a word with two or three keys slipped to a key"
        " next to them is fixed too, as on phone keyboards: rhyws becomes thứ. Now and then it"
        " changes a word that was right, such as env to ven. With Đoán dấu off, a word you typed"
        " without marks, such as mac, is given none. Backspace right after a fixed word puts it back"
        " as typed."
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
    "PhraseSuggestions": N_(
        "Also offers the word being typed with the word that often follows it, such as công ty"
        " for cong."
    ),
    "LearnDiacritics": N_(
        "Words you type with marks are kept on this computer so guesses fit how you write, even"
        " while adding marks and fixing typos are off. A word you put back twice, with Backspace"
        " or Ctrl, is then typed as it was. Never in password fields, and never sent anywhere."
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
        "Moves the app in use to the next of the typing styles below, and remembers it for that app. "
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

# In place of HINTS while the input method is VNI.
VNI_HINTS = {
    "BracketTransform": N_(
        "ch]a → chưa, m[2 → mờ. Non-Start leaves a bracket at the start of a word: [[ stays [[."
    ),
    "ShortFinals": N_(
        "At the end of a word, g for ng, h for nh and k for ch: kho6g → không, ah → anh."
        " A few English words and codes change too: log gives long, log2 gives lòng."
    ),
    "ToneEndsWord": N_(
        "No Space after a word that ends with its tone key: co1nha2 → có nhà. Only for people who"
        " type the tone last; typed right after the vowel, it cuts the word in two. Codes such as"
        " co2a are cut too."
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


MODE_SHORTCUT_TO_VISIBILITY = {
    "ShortcutSen": "ShowModeSen",
    "ShortcutPreedit": "ShowModePreedit",
    "ShortcutEmoji": "ShowModeEmoji",
    "ShortcutSuggest": "ShowModeSuggest",
    "ShortcutTeencode": "ShowModeTeencode",
    "ShortcutOff": "ShowModeOff",
    "ShortcutVim": "ShowModeVim",
    "ShortcutLatex": "ShowModeLatex",
}


# An app picks one typing style; the switches are turned on for an app alongside it.
TYPING_STYLES = ("Sen", "Preedit", "Off")
MODE_SWITCHES = ("Emoji", "Suggest", "Teencode", "Vim", "Latex")


def mode_group(name):
    return TYPING_STYLES if name in TYPING_STYLES else MODE_SWITCHES


def mode_order(saved):
    """The mode menu order as the engine shows it: typing styles first, then the switches.

    Each group keeps the saved order; a mode missing from it goes last in its group, and names no
    longer known are left out.
    """
    saved = list(dict.fromkeys(str(saved).split(",")))
    order = []
    for group in (TYPING_STYLES, MODE_SWITCHES):
        order += [n for n in saved if n in group] + [n for n in group if n not in saved]
    return order


# The two lists on the Modes page, and the line under each.
MODE_LISTS = {TYPING_STYLES_GROUP: TYPING_STYLES, MODE_SWITCHES_GROUP: MODE_SWITCHES}
MODE_LIST_HINTS = {
    TYPING_STYLES_GROUP: HINTS["ModeOrder"],
    MODE_SWITCHES_GROUP: N_(
        "Each one is turned on for an app on its own; an app can have several."
    ),
}

MODE_LIST_HELP = N_(
    "Drag the handle on the left, or press Alt+Up or Alt+Down, to reorder modes in the menu. Use checkboxes to toggle visibility, and click the buttons to reassign shortcuts."
)

# The engine leaves these switches out of the mode menu until one of the settings is on.
HIDDEN_FROM_MENU = {
    "Emoji": (
        ("EmojiSuggestions",),
        N_("Not in the mode menu while Suggest emoji while typing is off."),
    ),
    "Suggest": (
        ("GuessDiacritics", "FixTypos", "LearnDiacritics"),
        N_(
            "Not in the mode menu while adding marks, fixing mistyped words and learning are all off."
        ),
    ),
    "Teencode": (
        ("AutoNonVnRestore",),
        N_("Not in the mode menu while Auto Restore Invalid Words is off."),
    ),
}


MODE_KEY_TO_INTERNAL_NAME = {
    "ShortcutSen": "Sen",
    "ShortcutPreedit": "Preedit",
    "ShortcutOff": "Off",
    "ShortcutEmoji": "Emoji",
    "ShortcutSuggest": "Suggest",
    "ShortcutTeencode": "Teencode",
    "ShortcutVim": "Vim",
    "ShortcutLatex": "Latex",
}

MODE_SHORTCUT_KEYS = list(MODE_SHORTCUT_TO_VISIBILITY.keys())

# Settings that do nothing unless another one, shown next to them, holds this value.
DEPENDS = {
    "GuessInTerminals": ("GuessDiacritics", "True"),
    "GuessSayings": ("GuessDiacritics", "True"),
    "ChatShorthandInTerminals": ("ChatShorthand", "True"),
    "PhraseSuggestions": ("GuessDiacritics", "True"),
    "IconTheme": ("TrayIconKind", ("V / E", "vi / en")),
    "TrayIconSize": ("TrayIconKind", "Colour icon"),
    "TrayImageVietnamese": ("TrayIconKind", "Custom image"),
    "TrayImageEnglish": ("TrayIconKind", "Custom image"),
    "CapitalizeMacro": ("EnableMacro", "True"),
    "EnableMacroInOffMode": ("EnableMacro", "True"),
    "TimeFormat": ("EnableMacro", "True"),
    "YahooEmoticons": ("EmojiBuiltinWords", "True"),
    "EmojiBuiltinWords": ("EmojiSuggestions", "True"),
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
    "PhraseSuggestions": [("FixTypos", "True"), ("LearnDiacritics", "True")],
}

# A second value that also makes a setting count, next to the one in DEPENDS.
# fcitx5 stores TrayIconKind by the name it shows; these name the letters each one draws.
TRAY_LETTERS = {
    "V / E": ("fcitx-ngosen", "fcitx-ngosen-off"),
    "vi / en": ("fcitx-ngosen-text-vi", "fcitx-ngosen-text-en"),
}


def emoji_offer_example(emoji):
    """The offer as it shows next to the cursor: ; and Tab pick the first two, digits the rest."""
    labels = [";", "Tab", *(f"{i}." for i in range(1, len(emoji) - 1))]
    return "  ".join(f"{k} {e}" for k, e in zip(labels, emoji))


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
