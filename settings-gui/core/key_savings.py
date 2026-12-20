# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""How many fewer keys the Quick typing settings take than typing in full, in percent of all keys.

Averages over Vietnamese articles, posts, chats and subtitles, with the tone key typed last. Measured
for Telex; VNI is within half a point.
Settings overlap, so the totals are looked up rather than added.
"""

SHORT_TYPING_KEYS = ("ShortFinals", "ToneEndsWord", "ShortOnsets")
VOWEL_KEYS = ("W2U", "BracketTransform")
KEYS = VOWEL_KEYS + SHORT_TYPING_KEYS

# By the key that types ư, then finals * 4 + tone ends * 2 + onsets. Brackets type all w does.
_PERCENT = {
    None: (0, 3, 10, 13, 3, 5, 13, 16),
    "W2U": (1, 3, 11, 14, 4, 6, 14, 16),
    "BracketTransform": (2, 5, 12, 15, 5, 8, 15, 18),
}


def _percent(on):
    vowels = next((key for key in reversed(VOWEL_KEYS) if key in on), None)
    index = 0
    for key in SHORT_TYPING_KEYS:
        index = index * 2 + (key in on)
    return _PERCENT[vowels][index]


def alone(key):
    return _percent({key})


def total(value_of):
    """What the settings save together; value_of(key) is None for one fcitx5 does not have."""
    on = {key for key in KEYS if str(value_of(key)) not in ("None", "False", "Disabled")}
    return _percent(on)
