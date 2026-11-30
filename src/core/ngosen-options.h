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
        bool                       ddFreeStyle                    = true;
        bool                       backspaceRemovesTone           = false;
        bool                       enableMacro                    = true;
        bool                       enableMacroInOffMode           = false;
        bool                       capitalizeMacro                = true;
        bool                       chatShorthand                  = true;
        LockWordKey                lockWordKey                    = LockWordKey::Ctrl;
        bool                       autoCapitalizeAfterPunctuation = false;
        bool                       capitalizeStartOfText          = false;
        bool                       doubleSpaceToPeriod            = false;
        bool                       doubleHyphenToEmDash           = false;
        bool                       retypeAfterSwitch              = true;
        bool                       retoneSelection                = true;
        bool                       rawWordAfterSlash              = true;
        bool                       guessDiacritics                = false;
        bool                       guessFixesTypos                = false;
        int                        guessFixStrength               = 0; // FixStrength: cautious, medium, strong
        bool                       guessFixesMarks                = false;
        bool                       guessInTerminals               = false;
        bool                       learnDiacritics                = true;
        int                        revertWords                    = 1; // RevertWords: off, sentence, last three, unsure
        int                        keepAfter                      = 1; // KeepAfter: once, three, five times, never
        bool                       wordSuggestions                = false;
        bool                       emojiSuggestions               = true;
        bool                       yahooEmoticons                 = true;
        bool                       englishEmojiKeywords           = true;
        bool                       emojiReplacesWord              = false;
        bool                       emojiAtSentenceEnd             = false;
        std::vector<EmojiWordEdit> emojiWordEdits;

        // The conversion hotkey: charsets as named by GetCharsetNames, and ConvertText's letter case.
        std::string convertFrom            = "TCVN3 (ABC)";
        std::string convertTo              = "Unicode";
        int         convertCase            = 0;
        bool        convertStripDiacritics = false;

        // How old text is replaced in the app.
        bool messengerSelectOvertype          = true;
        bool copyWaitRecovery                 = true;
        bool foldReplayReplacement            = true;
        bool waitSurroundingEvent             = true;
        int  waitSurroundingMinPerKeyMs       = 8;
        int  waitSurroundingTimeoutMs         = 50;
        int  waitSurroundingShortMs           = 40;
        int  waitSurroundingSettleMs          = 40;
        int  waitSurroundingSettleFirstWordMs = 60;
        int  waitSurroundingProbeEvery        = 4;
    };

    inline const Options defaultOptions{};

} // namespace ngosen
