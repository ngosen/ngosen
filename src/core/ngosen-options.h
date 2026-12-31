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

    // When the box that helps someone learning BiAn shows the keys that can follow.
    enum class BianHints {
        Pause,
        Always,
        Off,
    };

    // The settings the typing logic reads, as plain values. The framework copies them from its own
    // configuration each time that changes. The initial values are the defaults every frontend starts from.
    struct Options {
        std::string inputMethod                    = "Telex";
        std::string outputCharset                  = "Unicode";
        bool        modernStyle                    = true;
        bool        freeMarking                    = true;
        int         w2u                            = 1;
        int         bracketTransform               = 0;
        std::string timeFormat                     = "%H:%M";
        std::string dateFormat                     = "%d/%m/%Y";
        bool        autoNonVnRestore               = true;
        bool        preferEnglish                  = false;
        bool        dropExtraKeys                  = true;
        bool        ddFreeStyle                    = true; // users get no choice, tests pin one
        bool        backspaceRemovesTone           = false;
        bool        enableMacro                    = true;
        bool        enableMacroInOffMode           = true;
        bool        capitalizeMacro                = true;
        bool        chatShorthand                  = false;
        bool        chatShorthandInTerminals       = false;
        LockWordKey lockWordKey                    = LockWordKey::Ctrl;
        bool        autoCapitalizeAfterPunctuation = false;
        bool        capitalizeStartOfText          = false; // also after Enter
        bool        doubleSpaceToPeriod            = false;
        bool        doubleHyphenToEmDash           = false;
        bool        shortFinals                    = false; // g, h, k end a word for ng, nh, ch
        bool        shortOnsets                    = false; // z, f, j, q start a word for đ, ph, gi, qu
        int         bianLevel                      = 1;     // each level to 4 adds shorter ways to type
        BianHints   bianHints                      = BianHints::Pause;
        bool        bianHintShorter                = true;
        bool        bianMendTone                   = true;
        bool        bianWriteY                     = false;
        bool        retypeAfterSwitch              = true;
        bool        retoneSelection                = true;
        bool        rawWordAfterSlash              = true;
        bool        guessDiacritics                = false;
        bool        fixMisspellings                = true;
        bool        fixTypos                       = false;
        bool        wideFixing                     = true;
        int         guessFixStrength               = 2; // 0 cautious to 2 strong; users get no choice, tests pin one
        bool        guessInTerminals               = false;
        bool        learnDiacritics                = true;
        int         keepAfter                      = 1; // once, two or three times; users get two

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
