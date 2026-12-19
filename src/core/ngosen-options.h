/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include <string>
#include <vector>

namespace ngosen {

    // The modifier whose tap keeps the word being typed as it is.
    enum class LockWordKey {
        None,
        Shift,
        Ctrl,
        Alt,
    };

    // The keys that pick an offered emoji; emoji past them take digits.
    enum class EmojiPickKeys {
        SemicolonThenTab, // ; the first, Tab the second
        TabThenSemicolon,
        Semicolon,
        Tab,
        TabOpensList, // Tab numbers the list, then a digit picks
    };

    // The settings the typing logic reads, as plain values. The framework copies them from its own
    // configuration each time that changes. The initial values are the defaults every frontend starts from.
    // A change to the default emoji keywords: an emoji added to a keyword, or a default pair turned off.
    struct EmojiWordEdit {
        std::string keyword; // lower case, as the settings window saves it
        std::string emoji;
        bool        on = true;
    };

    struct Options {
        std::string                inputMethod                    = "Telex";
        std::string                outputCharset                  = "Unicode";
        bool                       modernStyle                    = true;
        bool                       freeMarking                    = true;
        int                        w2u                            = 1;
        int                        bracketTransform               = 0;
        std::string                timeFormat                     = "%H:%M";
        std::string                dateFormat                     = "%d/%m/%Y";
        bool                       autoNonVnRestore               = true;
        bool                       ddFreeStyle                    = true; // users get no choice, tests pin one
        bool                       backspaceRemovesTone           = false;
        bool                       enableMacro                    = true;
        bool                       enableMacroInOffMode           = false;
        bool                       capitalizeMacro                = true;
        bool                       chatShorthand                  = true;
        bool                       chatShorthandInTerminals       = false;
        LockWordKey                lockWordKey                    = LockWordKey::Ctrl;
        bool                       autoCapitalizeAfterPunctuation = false;
        bool                       capitalizeStartOfText          = false; // follows autoCapitalizeAfterPunctuation
        bool                       doubleSpaceToPeriod            = false;
        bool                       doubleHyphenToEmDash           = false;
        bool                       shortTelexFinals               = false; // g, h, k end a word for ng, nh, ch
        bool                       shortTelexOnsets               = false; // z, f, j, q start a word for đ, ph, gi, qu
        bool                       shortTelexToneEnds             = false; // the tone key ends the word
        bool                       retypeAfterSwitch              = true;
        bool                       retoneSelection                = true;
        bool                       rawWordAfterSlash              = true;
        bool                       guessDiacritics                = false;
        bool                       fixTypos                       = true;
        bool                       wideFixing                     = true;
        int                        guessFixStrength               = 2; // 0 cautious to 2 strong; users get no choice, tests pin one
        bool                       guessInTerminals               = false;
        bool                       guessSayings                   = false;
        bool                       learnDiacritics                = true;
        int                        keepAfter                      = 1; // once, two or three times; users get two
        int                        wordSuggestions                = 5; // words in the suggestion box
        int                        phraseWords                    = 2; // most words of a phrase in the box; under 2 offers none
        bool                       emojiSuggestions               = true;
        bool                       yahooEmoticons                 = true;
        bool                       englishEmojiKeywords           = true;
        bool                       emojiReplacesWord              = false;
        bool                       emojiAtSentenceEnd             = false;
        bool                       emojiBuiltinWords              = true;                            // the keywords Ngó Sen ships, beside the user's own
        int                        emojiShown                     = 5;                               // users get no choice, tests pin one
        EmojiPickKeys              emojiPickKeys                  = EmojiPickKeys::SemicolonThenTab; // users get no choice, tests pin one
        std::vector<EmojiWordEdit> emojiWordEdits;

        // The conversion hotkey: charsets as named by GetCharsetNames, and ConvertText's letter case.
        std::string convertFrom            = "TCVN3 (ABC)";
        std::string convertTo              = "Unicode";
        int         convertCase            = 0;
        bool        convertStripDiacritics = false;

        // How old text is replaced in the app.
        bool messengerSelectOvertype    = true;
        bool copyWaitRecovery           = true;
        bool foldReplayReplacement      = true;
        bool waitSurroundingEvent       = true;
        int  waitSurroundingMinPerKeyMs = 8;
        int  waitSurroundingTimeoutMs   = 50;
        int  waitSurroundingShortMs     = 40;
        int  waitSurroundingProbeEvery  = 4;

        bool learnsWords() const {
            return learnDiacritics;
        }
        // Whether Đoán dấu's table may change a word: fixing reads it too.
        bool usesDiacritics() const {
            return guessDiacritics || fixTypos;
        }
        // Learning alone needs the table as well, though it changes no word.
        bool opensDiacritics() const {
            return usesDiacritics() || learnDiacritics;
        }
    };

    inline const Options defaultOptions{};

} // namespace ngosen
