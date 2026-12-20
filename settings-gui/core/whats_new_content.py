# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""What the "What's new & tips" page says: the one file to update before a feature release.

An optional link is a (label, url) pair opened in the browser.
A target names what the "Open setting" button shows: ("setting", key) for a setting on the
Typing, Keys or Appearance page, ("page", name) for a whole page, or None.
"""

import random

from i18n import N_

from core.brand import AI_HELP_URL

# Newest release first. A release with no entry gets no section.
FEATURES = [
    {
        "version": "1.19",
        "title": N_("Short typing"),
        "how": N_(
            "A new group on the Quick typing page, with three settings that are all off, for Telex and"
            " VNI. khoog (VNI kho6g) gives không, zuowcj (zuo7c5) gives được, and cosnhaf (co1nha2) gives"
            " có nhà if you type the tone last. A few English words change too, such as log to long. All"
            " three with w for ư take about 16% fewer keys on sample texts, with the tone typed last."
        ),
        "example": "",
        "target": ("setting", "ShortFinals"),
    },
    {
        "version": "1.19",
        "title": N_("The Quick typing page"),
        "how": N_(
            "w for ư, [ ] for ơ ư, two spaces for a period, -- for — and automatic capitals moved from"
            " Typing to Quick typing. Keep words after / as typed and the key that keeps a word as"
            " typed are in Fixing words on the Typing page. Your settings stay as they were."
        ),
        "example": "",
        "target": ("setting", "W2U"),
    },
    {
        "version": "1.18",
        "title": N_("Ngó Sen for Windows"),
        "how": N_(
            "Ngó Sen now runs on Windows 10 (1903 or later) and Windows 11, 64-bit, with the same typing"
            " core as here. It types through the Text Services Framework, the input method system built"
            " into Windows. Download it at ngosen.github.io/ngo-sen-cho-windows."
        ),
        "example": "",
        "target": None,
        "link": (N_("Open the Windows page"), "https://ngosen.github.io/ngo-sen-cho-windows/"),
    },
    {
        "version": "1.18",
        "title": N_("Orange tray dot"),
        "how": N_(
            "Type Vietnamese with an older encoding such as TCVN3 or VNI to see a small orange dot at the"
            " bottom right of the tray icon. English mode and decomposed Unicode use the usual icon. If"
            " you chose a custom tray icon, the tray shows your image."
        ),
        "example": "",
        "target": ("setting", "TrayIconKind"),
    },
    {
        "version": "1.18",
        "title": N_("The Modes page"),
        "how": N_(
            "Open Modes in Settings to find shortcuts, typing modes, and extras you can turn on per app."
            " Typing modes come first in the ` menu. Focus a mode or extra’s switch or key button and"
            " press Alt+↑ or Alt+↓ to move it within its list."
        ),
        "example": "",
        "target": ("setting", "ModeMenuKey"),
    },
    {
        "version": "1.18",
        "title": N_("LaTeX symbols"),
        "how": N_(
            "Turn on LaTeX symbols for an app from the ` menu, then type a LaTeX command and press"
            " Space, or wrap it in $: \\alpha gives α, $\\leq$ gives ≤, \\mathcal{H} gives ℋ and"
            " \\tilde{G} gives G̃. It is off by default, so apps where you write LaTeX itself keep"
            " what you type. It works in apps that let Ngó Sen read the text in the field."
        ),
        "example": "\\alpha → α",
        "target": ("setting", "ShortcutLatex"),
    },
    {
        "version": "1.17",
        "title": N_("A space slipped by one key"),
        "how": N_(
            "With Fix mistyped words on and Telex, a space pressed one key too early or too late is put"
            " right once you type the next word: truowc sddi gives trước đi, lamfv ieecj gives làm việc."
            " Words typed without marks, such as biet sao, stay as typed. Backspace right after puts both"
            " words back."
        ),
        "example": "truowc sddi → trước đi",
        "target": ("setting", "FixTypos"),
    },
    {
        "version": "1.17",
        "title": N_("Macros with symbols"),
        "how": N_(
            "On the Macros page, a macro key can be keyboard symbols, such as >= for ≥ or +- for ±, or"
            " symbols mixed with letters, such as g.h for GitHub. Type it at the start of a word and press"
            " Space. In apps that do not let Ngó Sen read the text in the field, type a Space or Enter right"
            " before it. Terminals and password fields keep what you typed."
        ),
        "example": "",
        "target": ("page", "macros"),
    },
    {
        "version": "1.16",
        "title": N_("Import and export macros"),
        "how": N_(
            "On the Macros page, click “Add from a file…” (“Add…” in the GTK window) to import macros"
            " from Unikey, EVKey, or ibus-bamboo, or “Save to a file…” (“Save…”) to save a file all"
            " three can open. If the file gives a shortcut different text, Ngó Sen keeps yours unless"
            " you choose “Use the File's Text”. Click “Undo” to restore the previous list."
        ),
        "example": "",
        "target": ("page", "macros"),
    },
    {
        "version": "1.15",
        "title": N_("Marks as you type"),
        "how": N_(
            "Đoán dấu adds marks to words typed without them and learns from what you type. It is off "
            "by default, as it also changes words meant without marks; turn it on on the Word "
            "guessing page. Fixing slipped keys, such as xem phmi to xem phim, is on by default and has a "
            "switch of its own there. In most apps, Backspace right after the space gives back what "
            "you typed."
        ),
        "example": "toi di hoc → toi đi học",
        "target": ("setting", "GuessDiacritics"),
    },
    {
        "version": "1.15",
        "title": N_("Word suggestions"),
        "how": N_(
            "With Đoán dấu, Fix mistyped words or Learning on, press ` and then g in an app to see up to five words "
            "for the one you are "
            "typing, and the word that often comes next after a space. ; takes the first, Tab the "
            "second. Turn on Know sayings and old verse to get the rest of a line once four words of it "
            "are typed."
        ),
        "example": "",
        "target": ("setting", "GuessSayings"),
    },
    {
        "version": "1.15",
        "title": N_("Chat abbreviations"),
        "how": N_(
            "Abbreviations people type in chat, such as ko for không, expand as you type. Backspace "
            "right after the space gives back what you typed that once. They are listed with your "
            "macros on the Macros page, where you can turn each one off."
        ),
        "example": "",
        "target": ("page", "macros"),
    },
    {
        "version": "1.15",
        "title": N_("Marks for a whole sentence"),
        "how": N_(
            "Select a sentence typed without marks and press w (Telex) or 7 or 8 (VNI). Words Đoán "
            "dấu is not sure of stay as typed and are offered in a box to choose from."
        ),
        "example": "toi go phim → tôi gõ phím",
        "target": None,
    },
    {
        "version": "1.14",
        "title": N_("Emoji in the apps you choose"),
        "how": N_(
            "Emoji suggestions are off until you turn them on for an app: press ` and then w in it. "
            "; picks the first emoji, Tab the second and a number the rest. Left alone for 4 seconds, "
            "the list hides."
        ),
        "example": "",
        "target": ("page", "emoji"),
    },
    {
        "version": "1.14",
        "title": N_("Pick what the tray shows"),
        "how": N_(
            "The tray can show vi / en instead of the icon, or a picture of your own for each "
            "language. Pick one under Tray Icon Shows. If you had turned the Ngó Sen status icon "
            "off, pick V / E again."
        ),
        "example": "",
        "target": ("setting", "TrayIconKind"),
    },
    {
        "version": "1.14",
        "title": N_("Change a tone in Preedit"),
        "how": N_(
            "In Preedit, select a typed word and press a tone key: the word comes back underlined "
            "with the new tone, as in Sen. Press the key again to keep it as typed. This works in "
            "GTK 4 apps and Chromium."
        ),
        "example": "tiềng + s → tiếng",
        "target": ("setting", "RetoneSelection"),
    },
    {
        "version": "1.14",
        "title": N_("Help from an AI assistant"),
        "how": N_(
            "When typing goes wrong, send an AI assistant the guide below with what you see. It "
            "reads Check my machine and the typing log with you and leaves the fixes to you. The "
            "ngosen-check command prints Check my machine in a terminal."
        ),
        "example": "",
        "target": ("page", "check"),
        "link": (N_("Guide for AI assistants"), AI_HELP_URL),
    },
    {
        "version": "1.13",
        "title": N_("One switch for every app"),
        "how": N_(
            "New installs start in Vietnamese, and the switch key now changes all apps at once, "
            "as in UniKey. Apps set to OFF stay in English; the switch key there opens the ` menu "
            "to pick Sen or Preedit. For the old behavior, choose Each app under Switch Applies "
            "To on the Shortcuts page."
        ),
        "example": "",
        "target": ("setting", "ToggleScope"),
    },
    {
        "version": "1.13",
        "title": N_("Emoji at the end of a sentence"),
        "how": N_(
            "Emoji now wait for the end of a sentence: type . ! ? or pause, then press the key "
            "shown beside one. On GNOME without the Input Method Panel extension they "
            "show right in the field. English words such as cat or thumbs up count too, and the Emoji "
            "page can export and import your words."
        ),
        "example": "",
        "target": ("page", "emoji"),
    },
    {
        "version": "1.13",
        "title": N_("Drawn-out letters"),
        "how": N_(
            "Repeat the last letter of a marked word to draw it out: the word keeps its marks and "
            "the repeated letters have none, as in UniKey, instead of bringing back the keys you "
            "typed. English words such as besttt stay as typed."
        ),
        "example": "afaaa → àaaa, ddusngggg → đúngggg",
        "target": None,
    },
    {
        "version": "1.13",
        "title": N_("Teencode for chosen apps"),
        "how": N_(
            "Turn teencode on for one app with the teencode key in the ` menu. Words like zậy, đag "
            "and nhưg then keep their marks. It is off by default."
        ),
        "example": "nhuwgx → nhữg",
        "target": ("setting", "ShortcutTeencode"),
    },
    {
        "version": "1.13",
        "title": N_("A command for your own shortcut"),
        "how": N_(
            "Bind the ngosen-toggle command to a desktop shortcut to switch between English and "
            "Vietnamese, even when no text field has focus."
        ),
        "example": "",
        "target": None,
    },
    {
        "version": "1.12",
        "title": N_("Emoji while typing"),
        "how": N_(
            "After a word such as cười, con mèo or haha, emoji show next to the cursor. Press the "
            "key shown beside one to pick it. The Emoji page lists every emoji with its words, which you can change."
        ),
        "example": "",
        "target": ("page", "emoji"),
    },
    {
        "version": "1.12",
        "title": N_("Check my machine opens by itself"),
        "how": N_(
            "When a step that stops Vietnamese typing is left, the settings window opens on Check "
            "my machine, then reminds you less and less often until it is fixed. After a first "
            "install it opens once to show what is left."
        ),
        "example": "",
        "target": ("page", "check"),
    },
    {
        "version": "1.11",
        "title": N_("Convert selected text"),
        "how": N_(
            "Select text typed in TCVN3, VNI or another charset and press the convert hotkey to "
            "change it to the charset you chose. Set the hotkey on the Convert tab of the Keys page, "
            "which also converts text pasted into it."
        ),
        "example": "",
        "target": ("setting", "ConvertKey"),
    },
    {
        "version": "1.11",
        "title": N_("Extra keys after a word"),
        "how": N_(
            "A key that does not fit the word no longer undoes its marks. Space then drops the "
            "extra keys, or splits them off when they make a word; BackSpace right after brings "
            "back what you typed."
        ),
        "example": "dduowjcd → được, coongty → công ty",
        "target": None,
    },
    {
        "version": "1.11",
        "title": N_("g for ng"),
        "how": N_(
            "After a word that already has its marks, a final g becomes ng when you press Space."
        ),
        "example": "nhuwg → nhưng, khoog → không",
        "target": None,
    },
    {
        "version": "1.11",
        "title": N_("Vietnamese in the tray menu"),
        "how": N_(
            "The tray menu starts with an item that turns Vietnamese on or off, for when "
            "Ctrl + Shift does not work."
        ),
        "example": "",
        "target": None,
    },
    {
        "version": "1.10",
        "title": N_("Vim mode"),
        "how": N_(
            "Turn on Vim mode for an app from the ` menu: Vim commands after Esc go through as "
            "typed, and the first word after entering insert mode gets its marks. For nvim, "
            "Claude Code and the Vim plugins of Obsidian and JetBrains IDEs."
        ),
        "example": "",
        "target": ("setting", "ShortcutVim"),
    },
    {
        "version": "1.10",
        "title": N_("Commands and paths"),
        "how": N_(
            "A word that starts with / at the start of a line or after a space stays as typed, "
            "for chat commands and paths in a terminal."
        ),
        "example": "/cost, cd /usr/share",
        "target": ("setting", "RawWordAfterSlash"),
    },
    {
        "version": "1.10",
        "title": N_("Forgotten circumflex or horn"),
        "how": N_(
            "In Telex, a word typed without its circumflex or horn still comes out right where "
            "the vowel always takes one."
        ),
        "example": "tienf → tiền, Nguyenx → Nguyễn",
        "target": None,
    },
    {
        "version": "1.10",
        "title": N_("More place and people names"),
        "how": N_(
            "Names such as plông, Mnông and Đakrông now type instead of turning back into the "
            "keys you typed."
        ),
        "example": "ddakroong → đakrông",
        "target": None,
    },
    {
        "version": "1.9",
        "title": N_("GNOME without the extension"),
        "how": N_(
            "On GNOME, typing modes and per-app settings now work with the Ngó Sen extension off, "
            "for apps that have a .desktop file. Check my machine says when the extension is still "
            "needed."
        ),
        "example": "",
        "target": ("page", "check"),
    },
    {
        "version": "1.8",
        "title": N_("Check my machine"),
        "how": N_(
            "Shows what keeps Vietnamese typing from working on this machine, with a button to fix "
            "each item. Test typing in an app and send a bug report from the same page."
        ),
        "example": "",
        "target": ("page", "check"),
    },
    {
        "version": "1.7",
        "title": N_("GTK look for GNOME"),
        "how": N_(
            "A new GTK look that fits GNOME. Prefer the Qt look? Switch on the Appearance page."
        ),
        "example": "",
        "target": ("setting", "SettingsToolkit"),
        # Pictures of the GTK look for people still in the Qt one; the GTK page leaves it out.
        "link": (N_("See the GTK look"), "https://ngosen.github.io/huong-dan/cua-so-cai-dat/"),
    },
    {
        "version": "1.6",
        "title": N_("Cứu chữ"),
        "how": N_(
            "Forgot to switch Vietnamese on? Press the English/Vietnamese key and the word is "
            "fixed; Tab or Esc gives back what you typed."
        ),
        "example": "tieengs vieetj → tiếng việt",
        # No switch to open: it stays on unless turned off before the switch was hidden.
        "target": None,
    },
    {
        "version": "1.6",
        "title": N_("Cứu dấu"),
        "how": N_(
            "Select a word, or click right after it, and type a tone key to change its tone "
            "mark; Tab or Esc gives it back."
        ),
        "example": "nhanh + s → nhánh",
        "target": ("setting", "RetoneSelection"),
    },
    {
        "version": "1.6",
        "title": N_("English/Vietnamese key"),
        "how": N_(
            "A new install switches with Ctrl+Shift, an older one keeps Ctrl+Space; Ngó Sen "
            "remembers the mode across logouts."
        ),
        "example": "",
        "target": ("setting", "ToggleKey"),
    },
]

TIPS = [
    {
        "text": N_(
            "Press ` to pick Sen, Preedit or OFF for the app in use, or to turn emoji or Vim keys on or off for it."
        ),
        "target": ("setting", "ModeMenuKey"),
    },
    {
        "text": N_("Tap Ctrl alone to keep the word as typed: tunx, Ctrl, Space keeps tũn."),
        "target": ("setting", "LockWordModifier"),
    },
    {
        "text": N_("A macro ko → không also types Không when you type Ko."),
        "target": ("page", "macros"),
    },
    {
        "text": N_("] types ư and [ types ơ, so ch]a gives chưa. Off by default."),
        "target": ("setting", "BracketTransform"),
    },
    {
        "text": N_("Space twice types a period. Off by default."),
        "target": ("setting", "DoubleSpaceToPeriod"),
    },
    {
        "text": N_("-- types an em dash (—). Off by default."),
        "target": ("setting", "DoubleHyphenToEmDash"),
    },
    {
        "text": N_(
            "A capital letter after . ! ? and Enter. On for new installs; the tray menu's Auto "
            "Capitalize pauses it."
        ),
        "target": ("setting", "AutoCapitalizeAfterPunctuation"),
    },
    {
        "text": N_("hoà or hòa? Pick with “Use oà, uý (Instead Of òa, úy)”."),
        "target": ("setting", "ModernStyle"),
    },
    {
        "text": N_("$DATE and $TIME in a macro type today's date and time: hn → Hôm nay $DATE."),
        "target": ("page", "macros"),
    },
    {
        "text": N_("With the word list showing, tap Ctrl first to type ; right after a word."),
        "target": ("setting", "PhraseSuggestions"),
    },
    {
        "text": N_("Typing wrong in some app? The Check my machine page says why."),
        "target": ("page", "check"),
    },
    {
        "text": N_(
            "“Save typing log” in the tray menu records what you type, to attach to a bug report."
        ),
        "target": None,
    },
    {
        "text": N_(
            "“Back Up…” and “Restore…” at the bottom of the settings pages keep your settings, macros and dictionary."
        ),
        # The GTK window has these in its header menu, not along the bottom.
        "gtk_text": N_(
            "“Back Up…” and “Restore…” in the window menu keep your settings, macros and dictionary."
        ),
        "target": None,
    },
]


def random_tip():
    """A different tip each time the window opens."""
    return random.choice(TIPS)
