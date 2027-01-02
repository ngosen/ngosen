# SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Which settings each page shows, in what order, and the line of help under each."""

from enum import Enum

from i18n import N_, _

from core.brand import BIAN_URL


class SettingsCategory(Enum):
    TYPING = "typing"
    BIAN = "bian"
    QUICK = "quick"
    ADVANCED = "advanced"
    CONVERT = "convert"
    PER_APP = "per-app"


TYPING_GROUP = N_("Typing")
TYPING_KEYS = N_("Typing keys")
SHORT_TYPING_GROUP = N_("Short typing")
MODE_GROUP = N_("Mode and charset")
FIXING_GROUP = N_("Fixing words")
LOOK_GROUP = N_("Appearance")
# Settings that would each be a group of one.
OTHER_GROUP = N_("Other")
KEYS_GROUP = N_("Keys")
MENU_GROUP = N_("Also shown in the mode menu")
LISTS_GROUP = N_("Dictionary and keymap")
CONVERT_CHARSETS = N_("Charsets")
LEARNING_GROUP = N_("Learning")
BIAN_LEARN_GROUP = N_("Learn BiAn")
BIAN_LEVEL_GROUP = N_("Level")
BIAN_HINTS_GROUP = N_("Hint box")
BIAN_TYPING_GROUP = N_("How it types")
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
    "EnableMacroInOffMode": "True",
    "GuessInTerminals": "False",
    # Shown again, but not described by a Ngó Sen from 1.21 to 1.23 that still runs after an update.
    "ShowModeTeencode": "False",
    "ShowModeVim": "False",
    "ShowModeLatex": "False",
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
    SettingsCategory.BIAN: N_("BiAn typing"),
    SettingsCategory.QUICK: N_("Quick typing"),
    SettingsCategory.ADVANCED: N_("Advanced"),
}

# A line under the title, for a page that holds what few people look for.
PAGE_LINES = {
    SettingsCategory.BIAN: N_("BiAn: about a third fewer keys than Telex."),
    SettingsCategory.ADVANCED: N_("Settings you seldom need. Search finds every one of them."),
}

# Pages whose groups start folded, so the few settings someone came for are easy to find.
FOLDED = {SettingsCategory.ADVANCED}


def starts_folded(category, group):
    return category in FOLDED and group != OTHER_GROUP


def group_size(count):
    return _("1 setting") if count == 1 else _("{} settings").format(count)


# Groups show in this order; the first checkbox of a group carries the group name.
SETTINGS_MAP = {
    SettingsCategory.TYPING: {
        TYPING_GROUP: ["InputMethod", "ToggleKey"],
        N_("Fixing typos"): ["FixMisspellings", "FixTypos"],
        LEARNING_GROUP: ["LearnDiacritics"],
    },
    SettingsCategory.BIAN: {
        BIAN_LEARN_GROUP: [],
        BIAN_LEVEL_GROUP: ["BiAnLevel"],
        BIAN_HINTS_GROUP: ["BiAnHints", "BiAnHintShorter"],
        BIAN_TYPING_GROUP: ["BiAnMendTone", "BiAnWriteY"],
    },
    SettingsCategory.QUICK: {
        TYPING_KEYS: ["W2U", "BracketTransform"],
        SHORT_TYPING_GROUP: ["ShortFinals", "ShortOnsets"],
        N_("Punctuation and capitals"): [
            "DoubleSpaceToPeriod",
            "AutoCapitalizeAfterPunctuation",
            "CapitalizeStartOfText",
        ],
    },
    SettingsCategory.ADVANCED: {
        # Not in DEPENDS among themselves: Cứu dấu and the lock key work with guessing off.
        FIXING_GROUP: [
            "GuessDiacritics",
            "AutoNonVnRestore",
            "PreferEnglish",
            "DropExtraKeys",
            "RetoneSelection",
            "LockWordModifier",
        ],
        MODE_GROUP: ["Mode", "OutputCharset"],
        LISTS_GROUP: [],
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
        OTHER_GROUP: ["DoubleHyphenToEmDash"],
    },
    SettingsCategory.PER_APP: {
        KEYS_GROUP: ["ModeMenuKey", "ToggleScope"],
        MENU_GROUP: ["ShowModeTeencode", "ShowModeVim", "ShowModeLatex"],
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
    "ChatShorthand": N_("To keep one as typed, turn off Expand for it in the macro list."),
    "ChatShorthandInTerminals": N_(
        "Commands get them too. Two keys swapped or one too many are fixed when sure."
    ),
    "CapitalizeStartOfText": N_(
        "Not in address bars, email fields or some apps; on GNOME 47 and later, Chrome and similar apps skip an"
        " empty field."
    ),
    "ModeMenuKey": N_("OFF keeps the app in English even when other apps type Vietnamese."),
    "OutputCharset": N_(
        "Unicode tổ hợp sends tone marks apart from their letters, which terminals and many apps"
        " handle badly. Cứu dấu works only with Unicode."
    ),
}

# Rows that open a page of their own, as (page name, button, hint): the tables need the room.
PAGE_LINKS = {
    LISTS_GROUP: [
        (
            "dictionary",
            N_("Custom dictionary…"),
            N_("Words Auto Restore leaves as you type them, such as names."),
        ),
        ("keymap", N_("Custom keymap…"), N_("Choose which key gives which mark.")),
    ],
}

LEARNED_LINK = N_("Learned words…")

# Buttons that open the BiAn site, as (button, hint, place on the page); without a place, the lesson
# of the level in use.
WEB_LINKS = {
    BIAN_LEARN_GROUP: [
        (
            N_("Learn from the start…"),
            N_(
                "New to BiAn? Learn level 1 first: 32 keys that change meaning, and the five tone"
                " keys of Telex."
            ),
            "bat-dau",
        ),
        (
            N_("Practise sentences…"),
            N_("With BiAn on, choose “Dùng bộ gõ của máy” on that page."),
            "luyen-cau",
        ),
        (N_("Look up how to type a word…"), "", "tra-ma"),
    ],
    BIAN_LEVEL_GROUP: [(N_("Lesson for this level…"), "", None)],
}
BIAN_LESSONS = {"1": "bai-1", "2": "bai-5", "3": "bai-7", "4": "bai-8"}


def bian_url(place, level):
    return f"{BIAN_URL}#{place or BIAN_LESSONS.get(str(level), 'bai-1')}"


# Pages reached from a row of another page rather than from the sidebar.
SUBPAGES = {
    "dictionary": "advanced",
    "keymap": "advanced",
    "learned": "typing",
    "templates": "quick",
}

# These groups have no checkbox always in sight to carry their name, so the Qt window gives it a
# line of its own.
GROUPS_WITH_NAME_LINE = {
    KEYS_GROUP,
    MENU_GROUP,
    TYPING_KEYS,
    SHORT_TYPING_GROUP,
    LOOK_GROUP,
    LEARNING_GROUP,
    BIAN_LEARN_GROUP,
}

# A line by the group name, for what its settings have in common.
GROUP_LINES = {
    MENU_GROUP: N_("Turns nothing on by itself. Open the menu in an app to turn one on there."),
}

# One line under a setting, saying what the user sees.
HINTS = {
    "ToggleKey": N_("Tap it alone to switch. The tray icon shows V while typing Vietnamese."),
    "BiAnHints": N_("A small box by the cursor. Never in password fields."),
    "BiAnHintShorter": N_(
        "From level 2, after a word typed the long way, the box shows its shorter one."
    ),
    "BiAnMendTone": N_(
        "A word left without the tone key it needs gets the tone it nearly always has."
    ),
    "BiAnWriteY": N_("On: lis gives lý and liys gives lí. Off: the other way round."),
    "ToggleScope": N_(
        "All apps switches English/Vietnamese everywhere except apps set to OFF; Each app remembers a separate choice for each app."
    ),
    "ChatShorthand": N_("Backspace right after the space gives back what you typed."),
    "ChatShorthandInTerminals": N_("For chatting in a terminal app, in Gõ Sen."),
    "AutoNonVnRestore": N_("Typing google still gives google, not gôgle."),
    "PreferEnglish": N_("is and of stay English. Off gives í and ò first."),
    "DropExtraKeys": N_(
        "Applies to every word when you press Space. When off, only Fix mistyped words may still"
        " drop a key, if it is on."
    ),
    "LockWordModifier": N_(
        "Tap the key alone to keep the word as shown, with no restore or macro."
    ),
    "UiLanguage": N_("The tray menu changes at once, this window the next time it opens."),
    "SettingsToolkit": N_(
        "GTK matches GNOME, Cinnamon and Xfce, Qt matches KDE and most other desktops."
    ),
    "OutputCharset": N_(
        "Keep Unicode unless an old document or app needs another one, such as TCVN3 (ABC)."
    ),
    "W2U": N_(
        "Non-Start: w alone stays w. Everywhere: w alone gives ư too. With Telex, uw always gives ư."
    ),
    "BracketTransform": N_("Non-Start leaves a bracket at the start of a word: [[ stays [[."),
    "ShortFinals": N_(
        "At the end of a word, g for ng, h for nh and k for ch. A few English words change too:"
        " log gives long."
    ),
    "ShortOnsets": N_(
        "At the start of a word, z for đ, f for ph, j for gi and q for qu. zalo and facebook stay"
        " as typed, but fair gives phải."
    ),
    "DoubleSpaceToPeriod": N_("ban and Space twice gives “ban. ”."),
    "AutoCapitalizeAfterPunctuation": N_("The first word after . ! or ?"),
    "CapitalizeStartOfText": N_(
        "The first word in an empty field too. Leave it off if sign-in names get a capital."
    ),
    "RetoneSelection": N_(
        "Select one word to change its tone. Press s again to get s back, or use Tab or Esc in Gõ Sen."
    ),
    "GuessDiacritics": N_(
        "Adds marks to words typed without them. It also changes words meant without marks, such"
        " as mac, so it is off by default."
    ),
    "FixMisspellings": N_(
        "Backspace right after the space gives back what you typed. Words you added to the"
        " dictionary stay."
    ),
    "FixTypos": N_(
        "Fixes a word whose keys slipped, keeping the marks you typed. Backspace right after a"
        " fixed word puts it back as typed."
    ),
    "LearnDiacritics": N_(
        "Words you type with marks are kept on this computer so guesses fit how you write. Never"
        " sent anywhere."
    ),
    "ModeMenuKey": N_(
        "Opens a menu to pick a mode for the app in use. Only while typing Vietnamese; in English"
        " the key types as usual."
    ),
    "ShowModeTeencode": N_("Key t in the menu. Keeps words like zậy, đag and nhữg."),
    "ShowModeVim": N_("Key v in the menu. Commands after Esc go through as typed."),
    "ShowModeLatex": N_("Key l in the menu. \\alpha gives α."),
    "ConvertKey": N_(
        "Select text in an app, then press this key. The text changes in place; Ctrl+Z brings it back."
    ),
    "ConvertFrom": N_("Old documents are often TCVN3."),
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
    # google comes out right in VNI with or without the setting.
    "AutoNonVnRestore": N_("Typing iphone17 still gives iphone17, not iphoné7."),
    "PreferEnglish": N_("Only for Telex: VNI types marks with digits, so is stays is."),
    "RetoneSelection": N_(
        "Select one word to change its tone. Press 1 again to get 1 back, or use Tab or Esc in Gõ Sen."
    ),
    "ShortFinals": N_(
        "At the end of a word, g for ng, h for nh and k for ch. A few English words and codes"
        " change too: log gives long, log2 gives lòng."
    ),
    "ShortOnsets": N_(
        "At the start of a word, z for đ, f for ph, j for gi and q for qu. zalo and facebook stay"
        " as typed, but fan1 gives phán."
    ),
}

# A line for the value in use, and its keys to try, for a setting whose values need one each.
VALUE_HINTS = {
    "BiAnLevel": {
        "1": (N_("One way to type each word."), "kkg␣ → không    vvtj → việt"),
        "2": (
            N_(
                "Adds one key for 151 common words, and Space twice for 24 more. A letter on its own"
                " becomes a word: x = 5 gives xem = 5."
            ),
            "k␣ → không    y␣␣ → anh",
        ),
        "3": (N_("Adds 9 keys that give the last consonant and the tone at once."), "w = ng + sắc"),
        "4": (
            N_(
                "Adds 300 phrases, each ended by a semicolon. In a terminal, commands such as ls; cd"
                " change too."
            ),
            "on; → thế nào",
        ),
    },
}

# The keys typed and what they give, on a line of its own under the hint.
EXAMPLES = {
    "FixTypos": "xem phmi → xem phim",
    "FixMisspellings": "chổ → chỗ    cũa → của",
    "ChatShorthand": "ko → không    dc → được",
    "ChatShorthandInTerminals": "cd ko → cd không    xin hcaof → xin chào",
    "W2U": "nhw → như",
    "BracketTransform": "ch]a → chưa    m[f → mờ",
    "ShortFinals": "khoog → không    ah → anh",
    "ShortOnsets": "zi → đi    jos → gió",
    "AutoCapitalizeAfterPunctuation": "ban. tooi → ban. Tôi",
    "CapitalizeStartOfText": "xin → Xin",
    "GuessDiacritics": "toi di hoc → toi đi học",
    "RetoneSelection": "nhanh + s → nhánh",
    "PreferEnglish": "is → is    em is → em í",
    "DropExtraKeys": "đượcd → được    côngty → công ty",
    "LockWordModifier": "tunx, Ctrl → tũn    virus, Ctrl → víu",
    "BiAnMendTone": "mkt␣ → một",
    "DoubleHyphenToEmDash": "a--b → a—b",
    "ConvertStripDiacritics": "Tiếng Việt → Tieng Viet",
}

# In place of EXAMPLES while the input method is VNI.
VNI_EXAMPLES = {
    "BracketTransform": "ch]a → chưa    m[2 → mờ",
    "ShortFinals": "kho6g → không    ah → anh",
    "ShortOnsets": "zi → đi    fai3 → phải",
    # A slip with a tone digit in it is left alone, so the word fixed here has none.
    "ChatShorthandInTerminals": "cd ko → cd không    hoc5 snih → học sinh",
    "AutoCapitalizeAfterPunctuation": "ban. to6i → ban. Tôi",
    "RetoneSelection": "nhanh + 1 → nhánh",
    "PreferEnglish": "is → is    now → now",
    "LockWordModifier": "tun4, Ctrl → tũn",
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

# What a list shows for values whose saved name says too little.
CHOICE_NAMES = {
    "UiLanguage": LANGUAGE_NAMES,
    "BiAnLevel": {
        "1": N_("1. Every word in full"),
        "2": N_("2. Short words"),
        "3": N_("3. Combined keys"),
        "4": N_("4. Phrases"),
    },
    "BiAnHints": {"Pause": N_("When you pause"), "Always": N_("Always"), "Off": N_("Never")},
}


def choice_name(key, value):
    name = CHOICE_NAMES.get(key, {}).get(value, value)
    return name if key == "UiLanguage" else _(name)


# What a word looks like while typing it, shown under the input method.
TYPING_EXAMPLES = {
    "Telex": "vieetj → việt",
    "VNI": "vie65t → việt",
    "BiAn": "vvtj → việt",
    "VIQR": "vie^.t → việt",
    "Telex + VNI": "vieetj → việt",
    "Telex + VNI + VIQR": "vieetj → việt",
}

# Input methods the engine still types but the window offers only to whoever already uses one.
RETIRED_INPUT_METHODS = (
    "Telex + VNI + VIQR",
    "VIQR",
    "Microsoft layout",
    "VNI Bàn phím tiếng Pháp",
)


def offered_values(key, enum, current):
    """The values of an fcitx5 enum to list for a setting, in fcitx5's order."""
    if not enum:
        return list(CHOICE_NAMES.get(key, ()))
    values = [str(enum[k]) for k in sorted(enum, key=lambda k: int(k) if str(k).isdigit() else k)]
    if key != "InputMethod":
        return values
    return [v for v in values if v == current or v not in RETIRED_INPUT_METHODS]


# Settings that do nothing unless another one, shown next to them, holds this value.
DEPENDS = {
    "BiAnHintShorter": ("BiAnHints", ("Pause", "Always")),
    "ChatShorthandInTerminals": ("ChatShorthand", "True"),
    "PreferEnglish": ("AutoNonVnRestore", "True"),
    "DropExtraKeys": ("AutoNonVnRestore", "True"),
    "IconTheme": ("TrayIconKind", ("V / E", "vi / en")),
    "TrayIconSize": ("TrayIconKind", "Colour icon"),
    "TrayImageVietnamese": ("TrayIconKind", "Custom image"),
    "TrayImageEnglish": ("TrayIconKind", "Custom image"),
    "TimeFormat": ("EnableMacro", "True"),
    "DateFormat": ("EnableMacro", "True"),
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
    # A controller locked itself cannot be changed, so what locks it comes first.
    return locked_by(controller, value_of) or (
        None if _holds(controller, needed, value_of) else controller
    )
