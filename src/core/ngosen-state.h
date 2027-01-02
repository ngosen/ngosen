/*
 * SPDX-FileCopyrightText: 2022-2022 CSSlayer <wengxt@gmail.com>
 * SPDX-FileCopyrightText: 2025 Võ Ngô Hoàng Thành <thanhpy2009@gmail.com>
 * SPDX-FileCopyrightText: 2026 Nguyễn Hoàng Kỳ  <nhktmdzhg@gmail.com>
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 *
 */

/**
 * @file ngosen-state.h
 * @brief The typing state of one input field.
 */

#pragma once

#include "ngosen-go-object.h"
#include "ngosen-globals.h"
#include "ngosen-engine-resources.h"
#include "ngosen-host.h"
#include "ngosen-key.h"
#include "ngosen-surrounding-check.h"
#include "ngosen-vim.h"

#include <bitset>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <unordered_map>
#include <utility>
#include <vector>

/**
 * @brief Key event entry for replay buffer.
 */
struct KeyEntry {
    uint32_t sym;                 ///< Key symbol
    uint32_t state;               ///< Key state (modifiers)
    bool     heldForCopy = false; ///< a Backspace that waited for the copy so it reaches the app after the edit
    uint32_t code        = 0;     ///< hardware keycode, for a key forwarded as pressed
    bool     actsOnField = false; ///< moves the cursor or runs a shortcut, so it follows the commit unchanged
    bool     released    = false; ///< released while it waited, so its replay need not wait for the release
    bool     inSymbolRun = false; ///< the symbol run counted it before it was held
};

namespace fcitx {
    class NgoSenEngine;
}

namespace ngosen::test {
    struct StateProbe;
}

namespace ngosen {

    // What convertSelection did, so the framework can tell the user.
    enum class ConvertResult {
        Converted,
        Unchanged,         // the text is the same after conversion
        NoSelection,       // nothing selected, or the app tells nothing of the selection
        Busy,              // a word is still in the preedit
        ConfirmRest,       // nothing selected, and the rest of the last conversion may belong to another field
        ConfirmLong,       // the selection may be longer than the part the app reports, and converting would lose the rest
        ConfirmUnreported, // a primary selection the app's last report may be older than
        Refused,           // a password field, or a charset the core does not know
    };

    /**
     * @brief Per-field typing state.
     *
     * Manages the input state, buffers, and mode-specific handling for each input context.
     */
    class TypingState final {
      public:
        /**
         * @brief Constructs a new state instance.
         * @param engine What all fields share through the engine.
         * @param host The input field this state types into.
         */
        TypingState(ngosen::EngineResources* engine, std::unique_ptr<ngosen::Host> host);

        /**
         * @brief Initializes the bamboo engine for this state.
         */
        void setEngine();

        /**
         * @brief Applies current options to the engine.
         */
        void setOption();
        void setOption(uintptr_t engine) const;
        // A new engine for this field's input method, which the caller owns.
        uintptr_t newBambooEngine() const;
        // Gives this field's engine Đoán dấu while it is on, typing Vietnamese, in a field that shows its text.
        void      syncDiacritics();
        void      syncShorthand();
        void      syncMacros();
        uintptr_t macrosHere(bool english) const;

        /**
         * @brief Main key event handler.
         * @param keyEvent The key event to process.
         */
        void keyEvent(ngosen::KeyPress& keyEvent);

        /**
         * @brief Resets the input state.
         * @param isFocusOut If true, indicates the reset is due to a focus-out event, which may trigger committing the preedit text.
         */
        void reset(bool isFocusOut = false);
        // Takes the box for BiAn learners off the panel, for the mode menu or another input method.
        void hideBianBox();
        // reset() for an app that commits the preedit by itself on a reset or focus out, as IBus clients
        // do with IBUS_ENGINE_PREEDIT_COMMIT: the word is dropped instead of committed a second time.
        void resetAfterAppCommit(bool isFocusOut);
        // The app reset the field it keeps focused, as Dolphin's search field does while the user types.
        void appReset();

        // The app runs Vim or Vim keys (#302): after Escape, letters are commands until Vim goes into
        // insert mode, and they reach the app untouched.
        void setVimKeys(bool on);
        // The user turned teencode on or off for the app (the t key in the mode menu).
        void setTeencodeOn(bool on);
        // What the app has of its own; an empty name follows the settings.
        struct OwnTyping {
            std::string inputMethod   = {};
            std::string outputCharset = {};

            bool        operator==(const OwnTyping& other) const {
                return inputMethod == other.inputMethod && outputCharset == other.outputCharset;
            }
        };
        // Set before activate() when a field comes in; a word being typed first ends as it began.
        void               setOwnTyping(const OwnTyping& own);
        const std::string& inputMethod() const;
        const std::string& outputCharset() const;
        void               syncShortTyping();
        bool               teencodeOn() const {
            return teencodeOn_;
        }
        // The user turned LaTeX symbols on or off for the app (#1445): \alpha and $\alpha$ give α.
        void setLatexOn(bool on);
        // The user picked Off for the app in the mode menu, as for a game: its keys go through untouched.
        void setAppKeptOff(bool off) {
            appKeptOff_ = off;
        }
        bool latexOn() const {
            return latexOn_;
        }

        // The field gained focus and its app rule asks for targetMode. Returns true for a focus
        // bounce: focus left and came back so soon that the word being typed is kept.
        void activate(ngosen::Mode targetMode, bool isFocusIn);
        // The field lost focus (isFocusOut), or the input method was switched away from it.
        void deactivate(bool isFocusOut);

        // Called for every surrounding text report of this input context.
        void surroundingUpdated();

        // A key this field got in English, from Ngó Sen or another input method of the group.
        void noteKeyWhileOff(const ngosen::KeyPress& key);
        // When Vietnamese comes on, by activate() or the toggle key: shows what the keys noted above
        // read as in Vietnamese, for Enter to retype them.
        void offerRetype();
        // The terminal program the last key went to, when that is sure.
        std::optional<ngosen::EngineResources::ProgramTyped> programTyped();
        // The next key goes to a program kept in English, as far as is known.
        bool typesInEnglishProgram() const;
        // The menu keeps that program in English, or gives it Vietnamese again.
        void keepInEnglish(const std::string& program);
        void takeVietnameseAgain(const std::string& program);
        // The cursor left the text noted above: focus moved or the app reset the field.
        void forgetKeysWhileOff();
        // The field now belongs to another app, so nothing typed before is Cứu chữ's to offer or undo.
        void leaveApp();
        // The app reset the field while typing English.
        void fieldResetWhileOff();

        /**
         * @brief Treats a cursor move within unchanged surrounding text, or a jump into another spreadsheet cell, as a mouse click.
         */
        void                  checkCursorJump();
        bool                  textAfterCursorChanged(const Surrounding& s) const;
        std::optional<size_t> ownDeletionCursor(const Surrounding& s) const;

        /**
         * @brief Records text another part of fcitx sent to the app, so its cursor moving past it is not
         * taken for a click. Called for every commit fcitx reports; our own are recorded by commit().
         */
        void noteCommit(const std::string& text);

        /**
         * @brief Commits the current buffer.
         */
        void commitBuffer();

        // Converts the selected text with the convert options and types the result over it (#655).
        ConvertResult convertSelection();

        /**
         * @brief Like commitBuffer(), but in Preedit the word is committed the way Enter leaves it.
         *
         * For a shell that lets Enter reach the app itself: the word is retoned or its macro expanded.
         */
        void commitBufferForEnter();

        /**
         * @brief Clears all internal buffers.
         */
        void clearAllBuffers(bool keepOpenWord = false, bool keepRun = false);

        /**
         * @brief Checks if history buffer is empty.
         * @return True if no history.
         */
        bool isEmptyHistory() const;
        void forgetRecentText() {
            keepRecentWordStart();
            recentText_.clear();
            recentOpenWord_.clear();
            recentWordUnsure_ = recentWordUnsure_ || !oldPreBuffer_.empty();
        }
        // Something no key shows may have changed the field, so a symbol run there cannot be counted by its keys.
        // The commit still to come holds a Space, which counts again if focus only bounced. An Enter may be dropped.
        void forgetTypedBreak(bool focusLeft = false) {
            wordBreakInEdit_ = focusLeft && (wordBreakInEdit_ || (typedWordBreak_ && typedSpace_ && is_deleting_.load()));
            typedWordBreak_  = false;
            forgetRecentText();
            symbolRunAfterBreak_     = false;
            wordAfterBreak_          = false;
            latexRunAfterTypedBreak_ = false;
        }
        // A word is still open, so setEngine() now would lose it.
        bool holdsWord() const {
            return !oldPreBuffer_.empty();
        }
        friend class fcitx::NgoSenEngine;
        friend struct ngosen::test::StateProbe;

        /**
         * @brief Commits text still waiting for the app before the input context loses focus.
         * Without it, a timer firing later sees is_deleting_ cleared and silently drops the text.
         */
        void flushPendingReplacement();

        // True while this field is a terminal whose shell reads input it does not show, as at a password
        // prompt; the caller then passes the key to the app untouched. Called for every key.
        bool passesHiddenInput();

      private:
        static constexpr size_t                  MAX_BUFFERED_KEYS = 50;

        ngosen::EngineResources*                 engine_;
        CGoObject                                bambooEngine_;
        std::string                              oldPreBuffer_;
        std::string                              offWordKeys_;                 ///< English mode: the word the key just typed ended, for Backspace to reopen
        std::string                              offKeysAtReset_;              ///< English mode: the open word when the app reset the field, until the next key
        std::string                              lastWord_;                    ///< The word and break we last committed, while only backspaces follow
        std::string                              recentText_;                  ///< What a field that reports no text shows before the open word, as far as we know
        bool                                     recentTextWhole_ = true;      ///< Nothing typed since the cursor was placed is missing before recentText_
        std::string                              recentOpenWord_;              ///< The open word after the last key; any other one means text changed between keys
        uint64_t                                 recentTextAtUs_   = 0;        ///< When the last key went into it
        bool                                     recentWordUnsure_ = false;    ///< The open word was typed over a replacement, so it ends unremembered
        bool                                     keySentBack_      = false;    ///< The key being handled is one the app already took
        bool                                     escapedInLine_    = false;    ///< Escape was pressed in this terminal, and no Enter since
        bool                                     keysUnedited_     = false;    ///< a terminal reads single keys without a line editor, as a silent prompt does
        bool                                     searchesHistory_  = false;    ///< a search was started among vi commands, and no Enter since
        bool                                     afterShortcut_    = false;    ///< the last key was a shortcut
        std::optional<std::vector<TerminalRead>> terminalsBeforeKeys_;         ///< When the user's terminals were read, before the first key since focus came in
        std::string                              droppedWord_;                 ///< lastWord_ as typed, before Space split it, dropped keys after it or expanded it
        bool                                     deletionFailed_      = false; ///< The field still holds the word from before the last replacement
        bool                                     changedEarlierWords_ = false; ///< The last commit changed words before its own, while only a plain Backspace follows
        std::optional<std::string>               textBeforeWord_;              ///< What the field showed before lastWord_, if it showed the word as typed
        uint64_t                                 lastWordAtUs_ = 0;            ///< When lastWord_ was committed
        std::string                              slipNotShownYet_;             ///< The text before the cursor when a key moved at once, until the field shows the move
        uint64_t                                 slipMovedAtUs_ = 0;           ///< When that key moved
        Surrounding                              lastWordReport_;              ///< What the field reported when lastWord_ was committed
        std::optional<Surrounding>               committedField_;              ///< What a field that reports the preedit as text, and not its commit, holds since
        Surrounding                              wordStartReport_;             ///< What the field reported before the preedit word's first key
        std::string                              lastWordAtFocusOut_;          ///< lastWord_ when focus left, given back if focus only bounced
        std::string                              droppedWordAtFocusOut_;       ///< droppedWord_ at the same time
        uint64_t                                 lastWordAtFocusOutUs_ = 0;    ///< lastWordAtUs_ at the same time
        bool                                     hasHistory_           = false;
        bool                                     preeditWord_          = false; ///< Sen is on, but this word goes into the preedit
        std::string                              wordModeNote_;                 ///< why the word switched, logged after the key's field line
        int                                      expected_backspaces_     = 0;  ///< backspaces the key paths still send; XTEST adds one that comes back
        int                                      current_backspace_count_ = 0;
        std::string                              pending_commit_string_;
        std::string                              symbolRun_;
        // Text reported around the cursor at the run's first key.
        std::string              symbolRunAhead_;
        std::string              symbolRunBehind_;
        std::string              symbolRunShown_; ///< words the run's symbols ended, as committed
        std::vector<KeyEntry>    buffered_keys_;  ///< Keystrokes buffered during replacement
        bool                     isPrevSpace_           = false;
        bool                     secondSpaceIsWord_     = false;
        bool                     isPrevHyphen_          = false;
        bool                     symbolRunMayStart_     = true;
        bool                     afterBackspace_        = false;
        bool                     symbolRunAfterBksp_    = false;
        bool                     symbolRunTracked_      = false;
        bool                     typedWordBreak_        = false; ///< the last key was Space or Enter, and nothing moved the cursor since
        bool                     typedSpace_            = false; ///< that key was Space
        bool                     wordBreakInEdit_       = false; ///< focus left while a replacement with a typed Space was on its way
        bool                     symbolRunAfterBreak_   = false;
        bool                     caretPlaced_           = false; ///< focus or a click put the cursor here, or erasing the word begun there did, and no key was typed since
        bool                     wordAfterBreak_        = false; ///< the open word began after a typed Space or Enter, or where the cursor was placed
        bool                     shouldCapitalize_      = false;
        bool                     isPrevPunctuation_     = false;
        int64_t                  lastDeactivateTime_    = 0;     ///< ms on CLOCK_MONOTONIC
        int64_t                  deletionInterruptedAt_ = 0;     ///< when deactivate() cut an in-flight replacement (0 = none)
        int64_t                  lastBounceAt_          = 0;     ///< ms on CLOCK_MONOTONIC
        int                      fieldBounces_          = 0;     ///< bounces since focus came in
        bool                     typedInUrl_            = false; ///< the last key went to an address bar
        int                      redrawBounces_         = 0;     ///< those not after a key that edits no text
        int                      waitBounces_           = 0;     ///< bounces during the wait that started at bouncedInWait_
        uint64_t                 bouncedInWait_         = 0;     ///< surr_wait_.startedAt of the wait those bounces came in
        int                      deletedChars_          = 0;     ///< characters the app holds to delete
        int                      editFocusOuts_         = 0;     ///< times focus left during the current replacement
        std::vector<std::string> earlierWords_;                  ///< the current word before each of its earlier replacements
        std::string              wordBeforeReplacement_;         ///< the word the last replacement started from
        std::string              wordAfterReplacement_;          ///< the word the last replacement left
        bool                     checkWordAfterBounce_ = false;  ///< focus came back too fast to tell whether it is the same field
        bool                     wordAwaitsStray_      = false;  ///< the word is kept only for a stray letter to join it
        std::string              wordAtBounce_;                  ///< the word kept through the last focus bounce
        bool                     tracking_modifier_tap_ = false; ///< Selected modifier held, waiting for consecutive keyup
        bool                     lock_word_pending_     = false; ///< The lock key was tapped during a replacement
        bool                     hiddenInput_           = false; ///< the terminal hid input at the last key
        uintptr_t                diacritics_            = 0;     ///< Đoán dấu handle the engine has, 0 for none
        uintptr_t                bianWords_             = 0;     ///< as diacritics_, for BiAn
        uintptr_t                shorthand_             = 0;     ///< chat abbreviations the engine has, 0 for none
        uintptr_t                macros_                = 0;     ///< macro table the engine has
        uintptr_t                shellFixing_           = 0;     ///< table fixing slips on a command line, 0 for none
        bool                     privateField_          = false; ///< the engine saw a field that hides its text
        bool                     hiddenInputSettled_    = true;  ///< what was open before the last change has been put down
        bool                     keySinceReport_        = false; ///< no changed report since the last key; reportAtKey_ is the text then
        bool                     clickBeforeKey_        = false; ///< the cursor was clicked since the last key
        Surrounding              reportAtKey_;

        struct LockedWord {
            std::string keys;
            std::string composed;
            bool        showsComposed = false;
            uint64_t    editedAtUs    = 0; ///< when the lock or the last swap went to the app
            /// Keys and text of the other words BiAn may give back, each tried once the last is taken back.
            std::vector<std::pair<std::string, std::string>> others;
        };
        std::optional<LockedWord>      lockedWord_; ///< the word just locked, which another tap swaps between its two forms
        std::unique_ptr<ngosen::Timer> lock_swap_timer_;
        bool                           lockSwapDue_      = false; ///< a swap waits for the app to see the lock key go up
        bool                           tapTakesBackSwap_ = false; ///< the lock key went down again while a swap waited
        std::unique_ptr<ngosen::Timer> revert_timer_;
        bool                           revertDue_    = false; ///< a revert waits for the app to see Ctrl go up
        uint64_t                       tapPressedUs_ = 0;
        bool                           tapWasQuick_  = false; ///< a held Ctrl let go on its own is no request to put words back

        enum class VimState : std::uint8_t {
            Insert,
            Normal,
            CommandLine
        };
        bool                 vimKeys_  = false; ///< The app rule says the field uses Vim keys
        bool                 vimAuto_  = false; ///< Vim was started from the shell in this field
        VimState             vimState_ = VimState::Insert;
        ngosen::VimKeyReader vimReader_;
        std::string          vimTyped_;                        ///< Keys let through since Escape, given to the engine if they turn out to be text
        std::string          vimLine_;                         ///< The shell line, or Vim's command line, typed so far
        VimState             vimInEnglish_ = VimState::Normal; ///< Where Vim is while it is kept in English
        std::string          vimLineInEnglish_;
        bool                 vimTookKey_   = false; ///< readVimKey let the key through as a Vim command
        bool                 vimMayStay_   = false; ///< a quit command just ran, and Vim may have refused it
        bool                 vimSuspended_ = false; ///< Ctrl+Z stopped Vim; fg at the shell brings it back

        struct Retype {
            std::string typed;
            std::string marked;
            bool        applied = false; // Tab or Esc then puts typed back
            bool        atOnce  = false; // retyped on switching on; only Tab or Esc undoes it
            bool        retone  = false; // a selected word retoned; a letter after it puts the key back
            bool        inWord  = false; // the key went inside the word, so a letter after it keeps the tone
            std::string key     = {};    // the tone key of a retone
            std::string after   = {};    // spaces selected after the retoned word, which the key typed over
        };
        std::string                    typedWhileOff_;
        std::optional<Retype>          retype_;
        std::unique_ptr<ngosen::Timer> retype_timer_;

        bool                           shortTypingOn_ = false; ///< whether the engine was given the short typing options
        bool                           teencodeOn_    = false; ///< true when the user turned teencode on for the app
        bool                           appKeptOff_    = false; ///< true when the mode menu set the app to Off

        OwnTyping                      own_;       ///< what the engine was made with
        OwnTyping                      ownWanted_; ///< what the next word starts with

        bool                           engineSpellsPrecomposed_ = false; ///< the engine types Unicode while Sen mode will decompose the word

        std::string                    openWord();
        bool                           focusMayReturn() const;    ///< focus left too recently to tell a bounce from a switch
        bool                           focusJustReturned() const; ///< a refocusing field came back too recently to stay
        uint64_t                       bouncingFieldWaitUs() const;
        bool                           needsBackspaceReport() const;
        bool                           fieldStillSettling() const;
        bool                           waitsForFieldToSettle(ngosen::Timer& t);
        bool                           inAddressBar() const;
        // What typed reads as with this field's input method, or typed when it changes nothing.
        std::string        addMarks(const std::string& typed);
        std::string        guessMarks(const std::string& typed);
        bool               everyWordTakesMarks(const std::string& typed);
        void               applyRetype();
        bool               replaceRetyped(const std::string& from, const std::string& to);
        void               acceptRetype(const std::string& hint);
        void               applyRetypeSoon(std::string hint);
        void               reopenTypedKey();
        void               dropRetype();
        void               hideOffer();
        bool               reportsTextInTime() const;
        bool               reportShows(const std::string& typed, const Surrounding& s) const;
        bool               terminalHidesInput() const;
        bool               typedBeforeCursor(const std::string& typed, bool mayDropStart = false) const;
        bool               typedBeforeCursor(const std::string& typed, const Surrounding& s, bool mayDropStart = false) const;
        bool               typedBeforeHiddenSpace(const std::string& typed) const; ///< the report leaves out the space typed ends with
        static bool        showsSpaceAtEnd(const Surrounding& s);
        static bool        endsBeforeCursor(const Surrounding& s, const std::string& typed, bool mayDropStart);
        static std::string textBeforeCursor(const Surrounding& s);
        static std::string trailingWord(const std::string& text);
        static std::string textAfterCursor(const Surrounding& s);
        static std::string plainSpaces(std::string text);
        static bool        cursorIsBeforeAutofill(const Surrounding& s);
        static bool        showsText(const Surrounding& s);
        static bool        showsTextBesidesMark(const Surrounding& s);
        static bool        showsTextAfterDeleting(const Surrounding& s, unsigned int chars);
        static std::string reportKey(const Surrounding& s); ///< "text\x1fcursor", empty for no report
        static std::string loggedField(const Field& field); ///< " (frontend program)"
        bool               handleRetypeKey(ngosen::KeyPress& keyEvent);

        // A key that started a word, until a report shows whether it replaced a selected word.
        struct RetoneKey {
            Surrounding before;
            std::string text;
            uint32_t    sym              = 0;
            uint32_t    states           = 0;
            bool        afterClick       = false;
            bool        afterBackspace   = false;
            bool        reportedSinceKey = false; ///< a changed report arrived after the previous key
            bool        inPreedit        = false; ///< the key went to the preedit, not to the app
        };
        // A retone inside a word waits for the cursor to reach the word's end.
        struct RetoneMove {
            std::string text;
            size_t      cursor = 0;
            Retype      retype;
        };
        std::optional<RetoneKey> retoneKey_;
        // A word retoned in the preedit, until the next key.
        struct PreeditRetone {
            uint32_t    sym = 0;
            std::string key;
            std::string toned;
        };
        std::optional<PreeditRetone>   preeditRetone_;
        std::optional<RetoneMove>      retoneMove_;
        std::unique_ptr<ngosen::Timer> retone_timer_;
        std::unique_ptr<ngosen::Timer> slip_search_timer_;
        bool                           backspaceBeforeKey_ = false;  ///< the last key was a backspace that left no word being typed
        bool                           backspaceInWord_    = false;  ///< the user pressed Backspace in the word being typed
        std::optional<unsigned int>    backspaceUnshownAt_;          ///< furthest cursor reported since a Backspace no report has shown yet
        std::vector<std::string>       wordsBeforeUnshownBackspace_; ///< the word before each of those Backspaces
        std::vector<std::string>       wordStates_;                  ///< the word being typed after each key, from its first letter
        bool                           wordStatesKept_    = true;    ///< no key of the word was held and replayed, so wordStates_ has them all
        ptrdiff_t                      reportedWordState_ = -1;      ///< the latest entry of wordStates_ a report has shown, -1 if none
        std::optional<std::string>     tailAtWordStart_;             ///< the text after the cursor when the word being typed began, if reported
        std::string                    textAtWordStart_;             ///< the whole text reported then
        std::optional<std::string>     selectedBeforeKey_;           ///< what the X server announced as selected right before this key
        void                           noteTailAtWordStart();
        bool                           completionFollowsWord(const Surrounding& s) const;
        struct BackspaceRun {
            std::u32string text; // the field as reported before the first of them
            size_t         cursor = 0;
            size_t         count  = 0;
            uint64_t       lastUs = 0;
        };
        std::optional<BackspaceRun> backspaceRun_; // Backspaces the app took one after another, nothing else between
        void                        noteBackspaceRun(const ngosen::KeyPress& keyEvent, const Surrounding& before);
        // VS Code on GNOME Wayland reports what is typed once more at the end of the line, where the line shows nothing.
        bool   onlyRepeatsAfter_ = false; // the cursor is at the end, so all it reports after it is such text
        size_t repeatedLetters_  = 0;     // how many the last report added so, with the cursor before them
        struct PlainReport {
            std::u32string text;
            size_t         cursor = 0;
        };
        std::optional<PlainReport> lastPlainReport_; // the last report without a selection
        void                       noteRepeatedText(const Surrounding& now);
        // The word the last Backspace left right before the cursor, for the key to go on with. Empty when
        // the field may not show it yet or the key would only add a letter to a word whose keys are unknown.
        std::string wordErasedBackTo(uint32_t sym, uint32_t states) const;
        bool        keyChangesWord(const std::string& word, uint32_t sym, uint32_t states, bool toneStays = false) const;
        // Goes on with that word in direct typing, unless the key only changes its tone.
        void        reopenWordErasedBackTo(uint32_t sym, uint32_t states);
        bool        followsRecentText() const;
        bool        inOwnTerminal() const;
        void        noteTerminalKey(const ngosen::KeyPress& keyEvent);
        void        noteRecentText(const ngosen::KeyPress& keyEvent, const std::string& wordBefore);
        bool        addToRecentText(const ngosen::KeyPress& keyEvent, const std::string& wordBefore);
        bool        eraseFromRecentText(const ngosen::KeyPress& keyEvent, const std::string& wordBefore);
        void        keepRecentWordStart();
        std::string recentWordErasedBackTo(uint32_t sym, uint32_t states) const;
        void        retoneAtWordEnd(size_t tail, Retype retype);
        void        noteRetoneKey(uint32_t sym, uint32_t states, const std::string& keyUtf8, const std::optional<Surrounding>& preeditBefore = std::nullopt);
        void        retoneAnnounced(uint32_t sym, uint32_t states, const std::string& keyUtf8);
        void        forgetSelection();
        void        offerRetone(const std::string& word, std::string typed, size_t tail, uint32_t sym, uint32_t states, const std::string& key, std::string after = {});
        void        dropRetoneKey();
        void        dropSelectedGuesses(const Surrounding& before, bool deletesForward = false);
        void        settleForHiddenInput();
        void        checkRetoneReport();
        void        retonePreedit(const Surrounding& after);
        bool        putBackPreeditKey(ngosen::KeyPress& keyEvent, uint32_t sym);
        bool        handleKeyAfterRetone(ngosen::KeyPress& keyEvent);
        std::string retoned(const std::string& word, uint32_t sym, uint32_t states) const;

        // A word that starts with '/', such as a chat command or a file path, goes to the app as typed.
        bool slashWord_       = false;
        int  slashWordLen_    = 0;    ///< characters typed after the '/'
        bool afterWordEnd_    = true; ///< the last key ended a word, for fields that do not report their text
        bool typedSinceFocus_ = false;
        bool selectedAll_     = false; ///< the last key was Ctrl+A
        bool handleRawWordKey(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        bool atRawWordStart() const;
        // Whether the word at the end of this text was typed behind a '/' that keeps it as typed.
        bool inRawWord(const std::u32string& before) const;
        bool followsUnseenSlash() const;
        void startWordAfterUnseenSlash(ngosen::KeyPress& keyEvent, uint32_t currentSym);

        // LaTeX commands (#1445).
        bool        latexOn_ = false;
        std::string latexRun_;                        ///< the \command or $\command typed so far; its keys reached the app as typed
        bool        latexAfterBreak_         = true;  ///< the last key ended a word, for fields that do not report their text
        bool        latexRunAfterTypedBreak_ = false; ///< the run began right after a typed Space or Enter
        bool        handleLatexKey(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        bool        atLatexStart();
        void        passLatexKey(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        bool        replacesLatex(const std::string& run, bool closingDollar);
        bool        replaceLatex(ngosen::KeyPress& keyEvent, const std::string& run, const std::string& command, const std::string& tail);

        // XIM, IBus and D-Bus clients queue forwarded keys, and XIM may hand one back; without a
        // surrounding text report the commit waits this long for them.
        static constexpr uint64_t ForwardWaitUs = 15000;
        // IBus clients, GNOME Shell above all, get forwarded keys and commits on separate paths, so a
        // commit sent sooner can still reach the app before the backspaces.
        static constexpr uint64_t ShellForwardWaitUs = 40000;
        // An app's state update follows a forwarded Backspace by about a frame; the commit goes after it.
        static constexpr uint64_t UpdateForwardWaitUs = 40000;
        // Wine takes a commit before the keys still in its input queue, so give it time to apply the ones we sent.
        static constexpr uint64_t WineSentKeysWaitUs = 25000;
        // A game reads its keys once per frame and drops all but one Backspace in it. A press that comes back shows
        // that a frame has started reading; this long after it, the frame is done.
        static constexpr uint64_t FrameKeyReadUs = 10000;
        static constexpr uint64_t FrameGapStepUs = 1500;
        // A press back sooner than this was not waiting for a frame.
        static constexpr uint64_t QuickReturnUs            = 3000;
        static constexpr int      QuickReplacementsToTrust = 4;
        // How long a commit waits for the rest of the state updates an app sends in a row.
        static constexpr uint64_t ReportBurstUs = 3000;
        // On wayland_v2 the backspaces go through a virtual keyboard, as typed keys, and a Firefox that has
        // not yet shown the word applies commits ahead of them once it catches up.
        static constexpr uint64_t UnseenWordForwardWaitUs = 300000;
        // A field that refocuses after each Backspace (voz.vn in Brave) applies them about 22 ms apart and
        // loses a commit that comes before the last one.
        static constexpr uint64_t BouncingFieldWaitUs = 150000;
        // Chrome on GNOME applies each backspace after its own refocus.
        static constexpr uint64_t BouncingFieldPerBackspaceUs = 50000;
        // Firefox declares its text again once a forwarded key reaches it; a commit before that can land
        // ahead of the backspaces.
        static constexpr uint64_t UndeclaredFieldWaitUs     = 100000;
        uint64_t                  backspacesToUndeclaredAt_ = 0;     ///< when backspaces went to a field that stopped declaring its text after our edit
        bool                      waitsForDeclaredText_     = false; ///< the commit is held until that field declares its text again
        bool                      waitsForFieldToDeclare(const char* reason) const;
        uint64_t                  forwardWaitUs() const;
        // A key sent back arrives at once; a held key repeats tens of milliseconds apart.
        static constexpr uint64_t SentBackWithinUs = 10000;

        // Notes the key, after the field and mode when they differ from the last noted ones.
        void recordKey(const ngosen::KeyPress& keyEvent);

        void handleKey(ngosen::KeyPress& keyEvent);
        void resetField(bool isFocusOut, bool commitPreedit, bool keepOpenWord = false, bool keepRun = false);
        bool keepsWordOnAppReset() const;
        // Typed text as a log line may show it: hidden in a password or private field.
        std::string logged(const std::string& text) const;
        // The steps of keyEvent, in order. A true result means the key needs nothing more.
        bool     skipsKey(ngosen::KeyPress& keyEvent);
        void     settleBeforeKey();
        void     keepKeyBehindCommit(ngosen::KeyPress& keyEvent);
        uint32_t trackCapitalization(ngosen::KeyPress& keyEvent);
        bool     atStartOfLine() const;
        void     forwardTap(ngosen::EditKey key);
        void     forwardKeyTap(const KeyEntry& key);
        bool     actsOnField(const ngosen::KeyPress& keyEvent, uint32_t currentSym) const;
        bool     handleKeyDuringReplacement(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        // Each kind of wait a key can arrive in, in the order handleKeyDuringReplacement asks them.
        bool holdKeyDuringSplitEdit(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        bool handleKeyDuringTimedWait(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        void sendPendingXimBackspaces();
        bool handleKeyDuringCopyWait(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        void finishSurroundingWaitOnBackspace(uint32_t currentSym);
        bool handleKeyDuringDeletion(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        bool holdsKeyDuringTimedWait(const ngosen::KeyPress& keyEvent, uint32_t currentSym) const;
        void noteHeldKeyForDoubling(const ngosen::KeyPress& keyEvent, uint32_t currentSym);
        bool handleDoubledKey(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        bool handleSymbolMacro(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        void noteSymbolRunKey(uint32_t sym, const std::string& text, bool shortcut);
        bool replacesSymbolMacro(const std::string& run, const std::string& open);
        bool expandsMacrosWhileOff();
        bool showsNothingTyped(const Surrounding& s) const;
        bool isPlainLetter(const KeyEntry& key) const;
        // The word being typed shows in the preedit, not in the field.
        bool opensInPreedit() const {
            return mode() == ngosen::Mode::Preedit || preeditWord_;
        }
        // With Vietnamese off no word is in the preedit, whatever the field did before the switch.
        bool wordInPreedit() const {
            return mode() != ngosen::Mode::Off && opensInPreedit();
        }
        // The word being typed when it is in the preedit, which the field does not report.
        std::string preeditShown();
        void        dropLetterForBackspace();

        // Presses real keys through XTEST, for frontends that cannot forward them.
        bool sendBackspaceKeys(int count) const;
        // Sends text to the app and records it as ours.
        void commit(const std::string& text);
        void countCommit(const std::string& text);
        void sendOwnCommit(const std::string& text);

        // A report while waiting for the app to apply backspaces or show a selection.
        void onWaitSurroundingUpdated();
        void onOvertypeSurroundingUpdated();

        // A replay can start the next wait from inside a wait timer's callback, and destroying that
        // timer there frees the callback while it runs. Such a timer is kept until a later replace.
        std::unique_ptr<ngosen::Timer> startWaitTimer(uint64_t deadlineUs, std::function<bool(ngosen::Timer&)> onTime);
        void                           replaceTimer(std::unique_ptr<ngosen::Timer>& slot, std::unique_ptr<ngosen::Timer> next = nullptr);
        const ngosen::Timer*           running_timer_ = nullptr;
        std::unique_ptr<ngosen::Timer> retired_timer_;

        // --- Sen mode: wait for the app instead of sleeping (see handleReplacementBackspace) ---
        // A deletion sent, waiting for the app's report to show it done.
        struct SurroundingWait {
            std::unique_ptr<ngosen::Timer> timer;
            bool                           watching     = false; ///< reports go to onWaitSurroundingUpdated once a wait has started
            uint64_t                       startedAt    = 0;
            uint64_t                       deliverAt    = 0; ///< planned commit time, CLOCK_MONOTONIC us
            bool                           pending      = false;
            bool                           timerOnly    = false; ///< waiting on a plain timer that replaces sleep_for
            int                            focusRetries = 0;     ///< timer fired while the field had lost focus
            std::string                    prefix;               ///< part of the word kept after deletion
            std::string                    deleted;              ///< part that must disappear
            std::string                    sentSnapshot;         ///< "text\x1fcursor" when the backspaces were sent
            int                            eventCount        = 0;
            bool                           deletionShown     = false;
            bool                           sawOtherSnapshot  = false; ///< an event differed from the send-time snapshot
            bool                           sentSnapshotFresh = false; ///< send-time snapshot still showed the text to delete
            bool                           leavesText        = false; ///< send-time snapshot keeps text once the deletion is done
            bool                           textAfterCursor   = false; ///< send-time snapshot has text after the cursor
            std::string                    afterAtSend;               ///< text after the cursor in a fresh send-time snapshot
            ptrdiff_t                      lateWordState  = -1;       ///< earlier state of the word equal to what the deletion leaves, its report still due
            ptrdiff_t                      shownWordState = -1;       ///< latest word state a report in this wait has shown
        };
        SurroundingWait surr_wait_;
        // Deletions sent one at a time, each followed by a press we swallow: once it is back, the app has read the deletion.
        struct KeyPacing {
            bool                           active   = false;
            bool                           checking = false; ///< the next press to come back is the swallowed one
            int                            out      = 0;     ///< presses sent and not back yet
            bool                           quick    = false; ///< every press of this replacement came straight back so far
            uint32_t                       gaps     = 0;     ///< gaps waited so far, to vary them
            uint64_t                       sentAt   = 0;     ///< when they were sent, 0 once one is back
            std::unique_ptr<ngosen::Timer> timer;
        };
        KeyPacing                      pacing_;
        void                           sendPacedKeys(int count);
        void                           noteKeyReturn();
        void                           stopPacingAfterClick();
        void                           dropTextAfterFocusLoss();
        void                           dropFailedDeletion(bool fromTimer);
        void                           dropReplacementText(const char* reason);
        bool                           queueTypedKey(const ngosen::KeyPress& keyEvent, uint32_t currentSym);
        std::unique_ptr<ngosen::Timer> held_backspace_timer_;
        int                            heldBackspaces_ = 0; ///< backspaces to forward once the user lets go of Backspace
        Surrounding                    heldAt_;             ///< what the app showed when they were held back
        // Longer than key repeat takes to start, which tells that Backspace is held to erase more.
        static constexpr uint64_t      HeldBackspaceWaitUs = 2100000;
        bool                           editKeyIsHeldInShell() const;
        bool                           cursorMayHaveMoved() const;
        void                           sendHeldBackspaces();
        void                           dropHeldBackspaces();
        void                           giveUpHeldBackspaces();
        void                           waitForForwardedBackspaces(int count);
        std::unique_ptr<ngosen::Timer> xim_forward_timer_; ///< forwards after the XIM sync reply
        bool                           xim_backspaces_pending_  = false;
        int                            xim_pending_backspaces_  = 0;
        bool                           xim_commit_with_forward_ = false;
        bool                           backspacesForUnseenWord_ = false;
        bool                           unseenWordShown_         = false;

        // "Frozen": a wait timed out and every event matched the send-time snapshot. After two in a
        // row, sleep instead and probe again every waitSurroundingProbeEvery replacements.
        int  surr_frozen_streak_      = 0;
        bool surr_frozen_             = false;
        int  surr_frozen_probe_count_ = 0;
        // GNOME Shell 46 declares surrounding text for apps that never send any. After two silent
        // waits, use the timed wait until a report arrives.
        int                            surr_silent_streak_    = 0;
        bool                           surr_silent_           = false;
        int                            surr_timeout_streak_   = 0;    ///< two or more switches to the short timeout
        bool                           surr_snapshot_trusted_ = true; ///< false after a timeout, true again on a matching event
        bool                           deletionLooksDone() const;

        void                           deliverAfterDeletion(const char* reason, bool fromTimer);
        std::unique_ptr<ngosen::Timer> settle_timer_;

        void                           finishReplacement(const char* reason, bool fromTimer);
        // fcitx5-gtk sends text committed while it processes a key event in the reply to that key.
        // The sentinel Backspace is consumed, and some clients (ghostty, foot) then drop the text.
        // Commit on the next event loop turn instead. Upstream fcitx5-lotus 2ca89a5.
        void deferCommit();
        void flushDeferredCommit();
        // A commit put off to the next turn of the event loop.
        struct DeferredCommit {
            std::unique_ptr<ngosen::Timer> timer;
            std::string                    text;
            bool                           pending      = false;
            int                            focusRetries = 0; ///< timer fired while the field had lost focus
        };
        DeferredCommit deferred_commit_;

        // Last surrounding text the app reported, to tell a click from an edit.
        std::string  lastSurroundingText_;
        unsigned int lastSurroundingCursor_  = 0;
        unsigned int lastSurroundingAnchor_  = 0;
        bool         hasLastSurrounding_     = false;
        unsigned int unreportedCommitLength_ = 0;
        // Characters a surrounding deletion took that the app has not reported yet; its report can
        // come between the deletion and the commit that follows it.
        unsigned int unreportedDeleteLength_ = 0;
        uint64_t     unreportedDeleteKey_    = 0;     ///< keyCount_ when that deletion was sent
        bool         unreportedOnFreshCopy_  = false; ///< the last deletion was counted on a copy showing the word
        uint64_t     lastInputAtUs_          = 0;     ///< last key or commit, CLOCK_MONOTONIC us
        uint64_t     textShownAtUs_          = 0;     ///< when a report last showed the text changed
        uint64_t     caretKeyAtUs_           = 0;     ///< last press of a key that types no text
        bool         caretSteppedBack_       = false; ///< the app reports the caret one step back since then
        bool         caretStepBackDue_       = false; ///< a field that steps back has not done so since then
        // A bounce after such a key is the app moving on, as a sheet does to the next cell, not a redraw.
        bool lastKeyLeftText_ = false;
        // Our commits fcitx has not reported back yet.
        int ownCommitsUnreported_ = 0;
        // Text we committed in Gõ Sen mode that the app has not shown before the cursor yet.
        std::string commitNotSeen_;

        // Text and cursor a move without an edit left, until the next key or focus change.
        std::optional<std::pair<std::string, unsigned int>> jumpedFrom_;

        // An editor can echo a letter in its copy while the caret settles.
        struct CursorEcho {
            unsigned int cursor;
            bool         repeatsWordEnd;
            uint64_t     key;
        };
        std::optional<CursorEcho> echoedFrom_;

        // Text and cursor when a reset kept the open word, until the app changes either or the next key.
        std::optional<std::pair<std::string, unsigned int>> fieldAtKeptReset_;
        void                                                checkFieldAfterKeptReset();

        // Last key press seen, to spot one the app sends twice.
        uint32_t lastPressCode_      = 0;
        uint32_t lastPressTime_      = 0;
        uint32_t forwardsSincePress_ = 0;

        // --- Select and overtype (Facebook composers) ---
        // Select with Shift+Left, wait for the snapshot to show the selection, then commit over it.
        // The field never becomes empty, so Messenger does not reload its placeholder.
        void sendSelectKeys(int charCount) const; // sent as a negative count
        void selectAndOvertype(const std::string& addedPart, int charCount, bool viaXTest = false);
        void finishOvertype(const char* reason, bool fromTimer);
        void abandonOvertype();
        void deleteOverIgnoredSelection();
        // An overtype of the word through a selection, while it waits for the app.
        struct Overtype {
            std::unique_ptr<ngosen::Timer> timer;
            bool                           watching      = false; ///< reports go to onOvertypeSurroundingUpdated once an overtype has started
            bool                           pending       = false;
            unsigned int                   cursorBefore  = 0;
            bool                           hadSnapshot   = false;
            int                            charCount     = 0;
            uint64_t                       startedAt     = 0;
            bool                           viaXTest      = false;
            bool                           shiftReleased = false;
            uint64_t                       releasedAt    = 0;
            bool                           focusBounced  = false;
            std::string                    deleted;
        };
        Overtype overtype_;
        bool     field_keeps_focus_on_selection_ = false; ///< until focus moves, so the next field is asked again

        // --- Wait for the app's report on a key before deleting ---
        // LibreOffice over the fcitx Qt module drops the surrounding text capability before each key
        // and reports the field right after it; over Wayland it reports only when a key reaches it. A
        // click on another cell shows only in that report. A frontend that counts the deletion on its copy
        // of the text (mutter) waits until that copy holds what the deletion needs.
        bool        waitsForKeyReport() const;
        bool        reportsItsEdits() const;
        void        startReportRequestTimer();
        void        startKeyReportWait(const std::string& deletedPart, const std::string& addedPart, bool untilCopyFits = false);
        Surrounding expectedCopyAfterReplay() const;
        void        finishKeyReportWait(bool sameField, bool fromTimer);
        void        forgetWaitingReplacement();
        void        dropReplacementAfterFocusLoss();
        void        deleteAndCommit(const std::string& deletedPart, const std::string& addedPart);
        // A replacement held until the app reports the key, or until its copy fits the deletion.
        struct KeyReportWait {
            std::unique_ptr<ngosen::Timer> timer;
            bool                           pending       = false;
            uint64_t                       startedUs     = 0;
            bool                           untilCopyFits = false;
            KeyEntry                       key{};
            bool                           copyFits = false;
            Surrounding                    expectedCopy;
            std::optional<size_t>          heldWithoutCopy; ///< first held key typed while the copy was missing
            std::string                    deleted;
            std::string                    added;
        };
        KeyReportWait              key_report_;
        std::optional<KeyEntry>    live_key_;   ///< key being handled, replayed if it landed in another field
        std::optional<KeyEntry>    passed_key_; ///< last key let through to the app as typed
        void                       startWordWithKey(const KeyEntry& key);
        std::optional<std::string> keysTakenOverCell(const Surrounding& s, const std::u32string& shownBefore) const;
        KeyEntry                   replayed_key_{};
        bool                       copyWaitLong_            = false; ///< the copy wait running now has the longer cap
        bool                       copyWaitTimedOut_        = false; ///< keeps replayed keys from each waiting out a copy that never fits
        int                        copyWaitsRunOut_         = 0;     ///< copy waits in a row that ran out in this field
        uint64_t                   unconfirmedBackspacesUs_ = 0;     ///< when backspaces went out that no report has shown yet, 0 if none
        static constexpr int       MaxCopyWaitsRunOut       = 2;
        static constexpr int       MinIgnoredCommits        = 2;

        // A field that reports one text whatever is typed is handled as one that reports nothing (#1410).
        struct StillReport {
            ngosen::Surrounding first;           ///< the first report since focus
            uint64_t            commits = 0;     ///< commitCount_ at the last report
            int                 ignored = 0;     ///< reports after our commits that still showed first
            bool                moved   = false; ///< a report differed from first
            bool                marked  = false;
        };
        StillReport stillReport_;

        struct PassedLetter {
            std::string text;
            uint64_t    key          = 0; ///< keyCount_ at its press
            uint64_t    pressedUs    = 0;
            bool        released     = false;
            bool        shown        = false;
            int         staleReports = 0;     ///< reports without it since its release
            bool        lostLate     = false; ///< reported without it after its release, too late for a slow report
            bool        freshAtPress = false; ///< the copy showed the word up to this letter when it was pressed
        };
        std::optional<PassedLetter> passedLetter_;            ///< last letter let through to the app as typed
        bool                        letterShownFast_ = false; ///< the field showed the last letter it showed right away
        void                        notePassedLetterReport();
        bool                        copyEndsWith(const std::string& word, const std::string& key) const;

        // HeldBack: the copy would give a wrong deletion, but this field's checks go unanswered.
        // Fits: no wait, as the copy already ends with the word as we know it.
        enum class CopyWait {
            No,
            Yes,
            HeldBack,
            Fits
        };
        CopyWait copyWaitNeed() const;
        bool     copyWaitDone() const {
            const CopyWait need = copyWaitNeed();
            return need == CopyWait::No || need == CopyWait::Fits;
        }
        bool                 waitsForCopy();
        void                 noteBackspaceUnshown(const std::string& wordBefore);
        bool                 copyMayPrecedeBackspace(const std::string& word) const;
        void                 noteBackspaceShown(const Surrounding& s);
        bool                 checksGetAnswered() const;
        bool                 copyWaitRetry_         = false; ///< this wait is the one tried again in a held-back field
        static constexpr int RecentChecks           = 8;
        static constexpr int CopyWaitsHeldBackLimit = 4;

        // A deletion already sent whose new text waits for the app to show it.
        struct SplitEdit {
            std::unique_ptr<ngosen::Timer> timer;
            bool                           pending = false;
            Surrounding                    surrounding;
            std::string                    retype;
        };
        SplitEdit split_edit_;
        // A space committed over a selected autocompletion, with the replacement to follow.
        struct TailClear {
            std::unique_ptr<ngosen::Timer> timer;
            bool                           pending = false;
            Surrounding                    copy;
        };
        TailClear   tail_clear_;
        bool        completion_cleared_ = false; ///< a Backspace was sent to take a completion shown as a selection
        Surrounding completion_report_;          ///< a completion shown as a selection in the first report after a letter
        KeyEntry    replacement_key_{};          ///< the key that started the replacement under way
        void        keepWordUnderCompletion();
        bool        completesLetter(const Surrounding& s) const;

        /**
         * @brief Checks if autofill is certain for surrounding text.
         * @param s The surrounding text.
         * @return True if autofill should proceed.
         */
        bool isAutofillCertain(const ngosen::Surrounding& s);

        /**
         * @brief Handles key events in preedit mode.
         * @param keyEvent The key event to process.
         * @param currentSym Current key symbol.
         */
        void handlePreeditMode(ngosen::KeyPress& keyEvent, uint32_t currentSym);

        // Web chats (Gemini) take an Enter in the same frame as the end of a composition as part of it,
        // so an Enter that commits the preedit reaches the app a moment later.
        static constexpr uint64_t      EnterAfterCommitUs     = 50000;
        static constexpr uint64_t      HeldEnterReleaseWaitUs = 450000;
        void                           holdEnterAfterCommit(ngosen::KeyPress& keyEvent);
        void                           holdEnter(bool untilRelease, ngosen::EditKey key = ngosen::EditKey::Return);
        void                           noteBufferedRelease(uint32_t sym);
        void                           forwardHeldEnter();
        bool                           forwardsEnterAfterCommit() const;
        bool                           holdsBackspace(const ngosen::KeyPress& keyEvent, uint32_t currentSym) const;
        bool                           holdBackspaceForCopy(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        bool                           holdKeyBehindHeldKey(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        bool                           queuesBehindHeldKey(const ngosen::KeyPress& keyEvent, uint32_t currentSym) const;
        void                           waitForEnterShown(bool afterBounce = false);
        bool                           keysWaitForEnter() const;
        void                           finishEnterShownWait();
        bool                           fieldShowsEnter() const;
        bool                           keys_wait_for_enter_   = false; ///< text keys queue until the field shows the Enter
        bool                           keys_after_focus_back_ = false; ///< those keys land if focus only bounces
        bool                           wait_after_bounce_     = false;
        std::unique_ptr<ngosen::Timer> enter_shown_timer_;
        bool                           dropsForwardedKeys() const;
        void                           sendHeldEnter();
        std::unique_ptr<ngosen::Timer> held_enter_timer_;
        bool                           held_enter_pending_ = false;
        bool                           held_enter_release_ = false;
        uint64_t                       held_enter_due_us_  = 0;
        ngosen::EditKey                held_key_           = ngosen::EditKey::Return;
        std::optional<KeyEntry>        held_field_key_; ///< held in place of held_key_
        bool                           heldKeyIs(uint32_t sym) const;
        bool                           waitsForHeldKeyRelease(const ngosen::KeyPress& keyEvent) const;

        void                           commitPulledText();

        // Enter after a word the engine changes at its end, such as a macro, reaches the app once the new text is in the field.
        bool            finishWordBeforeEnter(ngosen::KeyPress& keyEvent);
        bool            suggestsAfterWord() const;
        void            sendEnterAfterReplacement();
        bool            enter_after_replacement_ = false;
        ngosen::EditKey enter_after_key_         = ngosen::EditKey::Return;
        bool            enter_key_live_          = false;

        /**
         * @brief Counts a backspace that comes back while Sen mode replaces a word; the last one
         *        waits for the app to apply them, then commits the new text.
         * @param event The key event.
         * @param currentSym Current key symbol.
         * @param sleepTime Delay in microseconds.
         * @return True if event was handled.
         */
        bool handleReplacementBackspace(ngosen::KeyPress& event, uint32_t currentSym, int sleepTime);
        bool waitForDeletion(ngosen::KeyPress* event, int sleepTime);
        // Commits once the app reports the deletion, or at a timeout.
        bool startSurroundingWait(ngosen::KeyPress* event);
        // Commits after a fixed delay, for apps whose reports cannot be trusted.
        bool startTimedWait(ngosen::KeyPress* event, int sleepTime, bool skipFrozenWait);
        bool onTimedWaitTimer(ngosen::Timer& t);
        bool waitsForRedraw();
        bool reportFollowsBackspaces(const char* reason) const;
        // Under GNOME, leaves a finished deletion's commit to the timed wait until the fixed wait has
        // passed or a report shows the backspaces applied, and the field is back from a redraw (#175).
        bool deferLaggingCommit(const char* reason);
        void noteWaitOutcome(const char* reason);
        bool lostWordAfterBounce(const Surrounding& s, bool settling);
        bool showsPlaceOfLastEdit(const Surrounding& s) const;
        bool leftShownWord(const Surrounding& s) const;
        bool fieldEmptiedItself(const Surrounding& s);
        bool reportTrailsFirstWord(const Surrounding& s) const;
        bool reportShortOfWord(const Surrounding& s) const;
        void forwardBackspaces(int count);
        // True when a replacement can delete text: through backspaces the frontend forwards or XTEST presses, or, where
        // the app takes no keys, through its surrounding text or a DEL in a terminal.
        bool canSendBackspaces() const;
        // The mode the current word is typed in: Sen falls back to the preedit where nothing can delete.
        ngosen::Mode mode() const;
        void         chooseWordMode(const ngosen::KeyPress& keyEvent);
        // Moves the commit of a timer-only wait later, never earlier.
        void deferTimedCommit(uint64_t deliverAtUs);

        // Replaces deletedPart, the end of word, with addedPart. word is what the app shows of the word being edited.
        void performReplacement(const std::string& word, const std::string& deletedPart, const std::string& addedPart);
        void noteStillReport();
        // Deletes through the surrounding text with no wait or check, for edits outside a replacement.
        void deleteBeforeCursor(size_t chars);
        // A deletion is out, or keys are held back right after an edit.
        bool editInFlight() const;
        // Ends the waits a focus move leaves nothing to finish for.
        void dropWaitsAfterFocusMove();
        // Keeps an unfinished replacement for a focus that may only bounce.
        void noteReplacementAtFocusOut();
        // Keeps the finished word for Backspace to reopen, in case focus only bounces.
        void keepLastWordAtFocusOut();
        // Gives the kept word back after a bounce, and forgets it either way.
        void takeLastWordAtFocusIn(bool bounce);
        // Resets the counts a replacement is checked against.
        void beginReplacement(const std::string& deletedPart, const std::string& addedPart);
        // Remembers what the app showed when the replacement started, to tell when it is done.
        void recordSendSnapshot(const std::string& word, const std::string& deletedPart);
        bool deletesThroughSurrounding(const ngosen::Surrounding& surrounding);
        // What one replacement deletes and adds, and the app's text as read after any wait for it. The
        // strings are copies: callers pass members that a way may overwrite while it runs.
        struct ReplaceRequest {
            std::string deleted;
            std::string added;
            Surrounding copy;
        };
        // Each way to replace the word: whether this field can use it, and how it runs.
        bool overtypeXTestUsable(const ReplaceRequest& request);
        void runOvertypeXTest(const ReplaceRequest& request);
        bool overtypeUsable(const ReplaceRequest& request);
        void runOvertype(const ReplaceRequest& request);
        bool delUsable(const ReplaceRequest& request);
        void runDel(const ReplaceRequest& request);
        bool completionClearUsable(const ReplaceRequest& request);
        void runCompletionClear(const ReplaceRequest& request);
        bool surroundingUsable(const ReplaceRequest& request);
        void runSurrounding(const ReplaceRequest& request);
        bool forwardedBackspacesUsable(const ReplaceRequest& request);
        void runForwardedBackspaces(const ReplaceRequest& request);
        void runSystemBackspaces(const ReplaceRequest& request);
        void startBackspaces(const ReplaceRequest& request);
        // The word's characters plus the autofill a Backspace removes first.
        void                     countBackspaces(const ngosen::Surrounding& surrounding);
        void                     replaceThroughSurrounding(const Surrounding& surrounding, int extraBeforeCursor = 0);
        void                     clearSelectedTailThenReplace(const Surrounding& surrounding);
        void                     finishSurroundingEdit(const Surrounding& surrounding, const std::string& retype);
        void                     releaseKeysAfterSurroundingEdit();
        int                      surroundingDeletionCount(const Surrounding& surrounding, std::string& retype) const;
        bool                     copyShowsWord(const Surrounding& surrounding) const;
        std::vector<std::string> earlierWordsBeforeReplacement() const;
        void                     trackEarlierWords(const std::string& word, const std::string& addedPart);
        void                     replaceThroughForwardedKeys();
        void                     replaceThroughCommittedDel();

        // Keys typed before the app shows a surrounding edit wait, so the next edit cannot share its turn.
        void                           holdKeysUntilEditShown();
        void                           finishEditHold();
        bool                           holdKeyDuringEditHold(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        std::unique_ptr<ngosen::Timer> edit_hold_timer_;
        bool                           edit_hold_ = false;
        static constexpr uint64_t      EditHoldUs = 20000;
        std::unique_ptr<ngosen::Timer> report_timer_;
        int                            report_requests_left_ = 0;
        static constexpr int           ReportRequests        = 4;
        static constexpr uint64_t      EditOutWaitUs         = 80000;
        bool                           reportSinceEdit_      = true;
        bool                           report_request_waits_ = false;
        uint64_t                       editSentAtUs_         = 0;
        Surrounding                    editSentOnReport_; ///< what the field reported at that time
        std::vector<std::string>       sentSteps_;        ///< the text before the cursor after each edit sent since a report that was current
        std::string                    sentStepsTail_;    ///< the text after the cursor all along

        // What the app did with a deletion through its surrounding text, read from its next reports.
        struct SurroundingCheck {
            std::string prefix;
            std::string deleted;
            std::string added;
            std::string retype;     ///< committed again ahead of added
            std::string sentReport; ///< reportKey() when the deletion was sent
            std::string sentText;   ///< the whole text then
            std::string sentAfter;  ///< the text after the cursor then
            std::string program;    ///< the app's name then
            bool        hidden        = false;
            bool        waitsForKey   = false; ///< stays open for a report that comes with a later key
            uint64_t    keysAtSend    = 0;
            uint64_t    commitsAtSend = 0;
            uint64_t    sentAtUs      = 0;
            bool        onlyWay       = false; ///< surrounding text was the field's only way to delete then
        };
        bool               checkWaitsForLaterKey() const;
        void               openSurroundingCheck(const Surrounding& sent, const std::string& retype);
        void               checkSurroundingReport();
        void               closeCheckBeforeOtherEdit();
        SurroundingVerdict judgeOpenCheck(const Surrounding& report) const;
        void               closeSurroundingCheck(SurroundingVerdict verdict, const Surrounding* report, bool beforeNext = false);
        void               fixDroppedDeletion(const SurroundingCheck& check, const Surrounding& report);
        void               markSurroundingUntrusted(const std::string& why, bool dropped = false, bool unanswered = false);
        // The field takes no keys or applies them out of order, so surrounding text is its only way to delete.
        bool deletesOnlyThroughSurrounding() const;
        void askForReportAfterEdit();
        void requestReportWhileUnanswered();
        // That only way failed and the host has no preedit to fall back on: keys go to the app as they are.
        bool stopsReplacing() const;
        // Something can remove text already in the field, and the field has not been left raw.
        bool canReplaceInApp() const;
        // Passes the key on when this field or word is typed as it is; true when it did.
        bool typesRaw(ngosen::KeyPress& keyEvent, uint32_t sym);
        // Why the next word cannot be typed in the field, for a host that can type it in the preedit.
        std::vector<std::string> wordStartFails() const;
        // The first letters are already in the field and its copy does not show them: leave the word raw.
        bool keepsWordRaw(const std::string& deletedPart);
        void keepWordRaw(const std::string& why);
        bool keepsWordRawWhileCursorPast();
        // Backspaces erase at the app's real cursor, wherever it reports it.
        bool backspacesReachApp() const;
        bool erasesPastCursor() const;
        bool cursorPastBlocksEdit() const;
        bool knownToShowLettersLate() const;
        bool copyShowsWordAfterCursor(const std::string& deletedPart) const;
        bool wordMissesPassedLetter(std::string& shownWord) const;
        bool passesKeyWhileCursorPast(ngosen::KeyPress& keyEvent, uint32_t sym);
        bool belongsToRawWord(uint32_t sym, uint32_t states) const;
        void noteAutofill(const Surrounding& report);
        // The field's copy with the caret where the app keeps it while its report stays one step back.
        Surrounding copyAtCaret() const;
        // The app has shown a change and not yet the caret step back it reports after one.
        bool caretStepBackDue() const;
        // Why this word cannot be deleted through the surrounding text; chars is what the deletion would ask for.
        std::vector<std::string> surroundingPathFails(const Surrounding& surrounding, unsigned int& chars) const;
        bool                     copyShowsWordNow(const std::string& word) const;
        void                     noteWordStateReport(const Surrounding& s);
        ptrdiff_t                wordStateShownBy(const Surrounding& s, ptrdiff_t from) const;
        ptrdiff_t                unreportedRevisit(const std::string& word, const std::string& state) const;
        static std::string       joined(const std::vector<std::string>& parts); ///< "none" when empty
        // Logs a line when the path differs from the last replacement's in this field.
        void notePath(const char* path, const std::string& why);
        bool surroundingUntrusted() const;
        // A page that may keep its own text, before any report showed our backspaces taking effect.
        bool                            pageHidesBackspaces() const;
        bool                            cellKeepsOwnText() const;
        bool                            marksFieldOnly() const;
        bool                            keepsDropForSharedName() const;
        bool                            appMarkedUntrusted() const;
        const char*                     untrustedScope() const;
        std::optional<SurroundingCheck> surrCheck_;
        std::unique_ptr<ngosen::Timer>  surr_check_timer_;
        uint64_t                        keyCount_               = 0;            ///< key presses other than modifiers
        uint64_t                        keysAtLastSurrounding_  = 0;            ///< keyCount_ at the last report checkCursorJump saw
        std::optional<uint64_t>         cellStartedAtKey_       = std::nullopt; ///< keyCount_ when an empty report started a word with the key
        int                             surrUnanswered_         = 0;            ///< checks in a row left unanswered in this field
        bool                            onlyWayAtDelete_        = false;        ///< read when the path is chosen: Firefox then stops declaring its text
        static constexpr int            MinAnswersForPlainCount = 2;
        uint64_t                        commitCount_            = 0;
        Surrounding                     lastReport_;
        bool                            replaying_          = false; ///< replayBufferedKeys is on the stack
        bool                            replayOpensPreedit_ = false; ///< the keys held go on in the preedit, as typed ones do
        std::unique_ptr<ngosen::Timer>  replay_timer_;
        bool                            rawWord_ = false; ///< the rest of this word goes to the app as typed

        // What the app showed after a replacement through backspaces. Only logged: a commit that has not
        // shown yet may still be on its way, so nothing is sent again.
        struct BackspaceCheck {
            enum class Stage : std::uint8_t {
                Deleting,
                Finished,
                Committed
            };
            std::string        before; ///< the text before the deleted part when the backspaces went out
            std::string        deleted;
            std::string        added; ///< the commit that followed, keys replayed into it included
            Stage              stage         = Stage::Deleting;
            SurroundingVerdict shown         = SurroundingVerdict::NoAnswer; ///< what the last report looked like
            bool               commitMissing = false;                        ///< the last report showed the deletion but not the commit
            bool               overtaken     = false;                        ///< the last report showed backspaces landing after the commit
            uint64_t           keysAtStart   = 0;
            uint64_t           committedAtUs = 0;
        };
        std::optional<BackspaceCheck>  backspaceCheck_;
        std::unique_ptr<ngosen::Timer> backspace_check_timer_;
        void                           openBackspaceCheck(const ReplaceRequest& request);
        void                           noteBackspaceCommit(const std::string& text);
        void                           checkBackspaceReport();
        void                           closeBackspaceCheck(bool beforeNext);
        void                           dropBackspaceCheck();

        // A key whose release we got with no press: its press went to the app before the field had focus.
        std::vector<uint32_t>                           pressedKeys_;
        std::optional<std::pair<uint32_t, uint64_t>>    unseenPress_;    ///< the letter and keyCount_ at its release
        std::optional<std::pair<uint32_t, uint32_t>>    keyAfterUnseen_; ///< sym and states of the next key
        std::optional<std::pair<uint64_t, std::string>> cellMove_;       ///< keyCount_ after Enter, and the text then

        // A field that refocuses after our backspaces can hand a letter pressed meanwhile to the page.
        struct StrayWatch {
            std::string    head; ///< the start of the word our backspaces keep
            std::string    deleted;
            std::string    sent;  ///< our commit, once it went out
            std::string    base;  ///< the reported text before the cursor once the deletion is done
            std::u32string after; ///< the reported text after the cursor at base
            bool           hasBase    = false;
            bool           baseSeen   = false; ///< a report showed the deletion done
            bool           commitSeen = false; ///< a report showed our commit
            uint64_t       keys       = 0;
        };
        struct StrayLetter {
            uint32_t    sym = 0;
            std::string shown; ///< the word as the field shows it, stray letter included
            std::string word;  ///< the word the engine held when the letter showed
            bool        beforeCommit = false;
            bool        fixed        = false;
            bool        released     = false;
            uint64_t    keys         = 0;
            uint64_t    seenAtUs     = 0;
        };
        std::optional<StrayWatch>  strayWatch_;
        std::optional<StrayLetter> strayLetter_;
        bool                       retypeAtRelease_ = false;
        void                       watchForStrayKey(const ReplaceRequest& request);
        void                       noteStrayReport();
        void                       noteStrayCommit(const std::string& text);
        bool                       strayStillShown() const;
        bool                       fixStrayBeforeCommit();
        void                       fixStrayBeforeKey();
        bool                       takesStrayKey(uint32_t sym);
        bool                       retypeStrayKey();
        void                       dropStrayKey();

        // What each app's field held when it lost focus, to see a key typed there before focus came back.
        struct LeftField {
            std::string    program;
            std::u32string text;
            size_t         cursor = 0;
        };
        std::vector<LeftField> leftFields_;
        // Unlike sinceFocus_, this starts over on a bounce too: GNOME's shared context makes every window switch one.
        uint64_t keysAtFocusIn_  = 0;
        uint64_t keysAtFocusOut_ = 0;

        // What the field showed since it got focus. A focus-in that is not a bounce starts it over, and
        // nothing else does.
        struct FieldHistory {
            bool        reported        = false;   ///< any valid report, the copy at focus-in included
            bool        spaceAtEndShown = false;   ///< a report showed a space right before a cursor at the end
            bool        seenText        = false;   ///< a report with text while it had focus
            bool        seenEmpty       = false;   ///< reported itself empty before any key
            int         emptiedItself   = 0;       ///< went from one character to empty with no key between
            uint64_t    keysAtFocus     = 0;       ///< keyCount_ when it got focus
            bool        autofillMarked  = false;   ///< filled in text after the cursor without a key
            bool        untrusted       = false;   ///< the untrusted mark of an app GNOME Shell does not name
            bool        stepsCaretBack  = false;   ///< reported the caret one step back right after a change
            bool        mayStepBack     = false;   ///< did so while our backspace could explain it
            bool        steppedBack     = true;    ///< did so since the last change, or has shown no change yet
            bool        caretStays      = false;   ///< left the caret alone after a change
            std::string lastPath;                  ///< how its last replacement deleted
            bool        checkAnswered     = false; ///< a check came out correct
            bool        copyFitted        = false; ///< a copy wait ended on a copy that fits
            bool        longWaitRanOut    = false; ///< a longer copy wait ran out with no copy that fits
            int         answeredUnasked   = 0;     ///< checks answered with no key since the edit
            int         checksMissed      = 0;     ///< checks left unanswered
            int         quickReplacements = 0;     ///< paced replacements in a row whose presses all came straight back

            // For the copy wait: the last checks, newest in bit 0, set if answered at all.
            std::bitset<RecentChecks> recentAnswers;
            int                       recentChecks      = 0;     ///< how many bits of recentAnswers hold a check
            int                       copyWaitsHeldBack = 0;     ///< replacements while unanswered checks keep the copy wait off
            int                       retriesRunOut     = 0;     ///< waits tried again in a row that ran out
            bool                      showedBackspace   = false; ///< a report showed the deletion our backspaces made
            bool                      backspacesLate    = false; ///< our backspaces landed after a commit sent before they showed
            std::string               cursorPastReport;          ///< reportKey() of a report with the cursor past the last commit
            bool                      cursorPastSeen = false;    ///< some report showed that since focus
            std::vector<uint64_t>     echoesUs;                  ///< how long the last letters took to show, newest last
            std::string               lastReportText;            ///< text before the cursor in the last report
            std::string               passedSinceReport;         ///< letters let through to the app before our first commit since the last report
            std::string               passedAfterCommit;         ///< letters let through after that commit
            size_t                    passedAtLastCommit = 0;    ///< start of the letters after the most recent commit in passedAfterCommit
            std::string               committedSinceReport;      ///< our commits since the last report
            std::string               commitsShown;              ///< text our commits and spaces left in the last report
            int                       erasedSinceReport = 0;     ///< backspaces sent since the last report, -1 after any other deletion
            int                       lettersHidden     = 0;     ///< reports that left out letters typed into the field
            bool                      letterShown       = false; ///< a report showed letters typed into the field

            // A field whose first letters no report showed is taken for xterm.js until one does.
            bool     firstLettersHidden  = false;
            bool     firstLettersChecked = false;
            bool     textBeforeLetters   = false; ///< a report showed text before the first letter was let through
            char     firstLetter         = 0;     ///< the first letter other than a space let through since focus
            bool     firstLetterShown    = false; ///< a report showed text with that letter
            uint64_t firstPassedAtUs     = 0;     ///< when the first letter since focus was let through
        };
        FieldHistory sinceFocus_;

        // The text a split edit leaves, to tell a report whose cursor stayed past its commit.
        struct EditLeft {
            std::string  text;
            unsigned int cursor  = 0;
            unsigned int deleted = 0;
            bool         joined  = false; ///< the commit went with the deletion
        };
        std::optional<EditLeft> editLeft_;
        void                    noteEditLeft(const Surrounding& copy, int count, const std::string& committed);
        void                    noteCursorPast(const Surrounding& report);
        bool                    cursorStaysPast() const;

        // The field's text with the last edit's deletion in but not its commit, as a busy Firefox page
        // reports it while the cursor has already moved over the commit.
        std::optional<std::string> editHalfText_;
        bool                       editShowsHalf_ = false;
        bool                       editTextAsked_ = false;

        // A letter typed with no edit, to time how long the app takes to show it.
        uint64_t     echoKeyAtUs_   = 0;
        uint64_t     echoLastKeyUs_ = 0;
        std::string  echoText_;
        unsigned int echoCursor_ = 0;
        void         startEchoTimer(const ngosen::KeyPress& keyEvent);
        void         scheduleSlipSearch();
        void         noteEcho(const Surrounding& report);
        void         checkLettersInReport(const Surrounding& report);
        void         notePassedLetter(const ngosen::KeyPress& keyEvent, uint64_t commitsBefore);
        void         noteCommitForCheck(const std::string& text);
        bool         keepsOnlyCommits() const;
        bool         mayShowWebTerminal() const;
        bool         marksEachField() const;
        bool         isCommandLine() const;
        bool         mayBeCommandLine() const;
        bool         inEditorTerminal() const;
        bool         typesCommands() const;
        void         checkFirstLetters();
        bool         hidesFirstLetter() const;
        void         resetLetterCheckOnFieldChange();
        std::string  xtermText_; ///< surrounding text last reported while keepsOnlyCommits() held
        // A commit waiting for the app to start a composition on its preedit.
        std::string                    composedCommit_;
        std::unique_ptr<ngosen::Timer> composedCommitTimer_;
        bool                           composedWait_ = false; ///< the composed commit or keys held for it wait for their turn
        void                           flushComposedCommit();
        void                           dropComposedCommit();
        bool                           composedEndedByUs_ = false; ///< commitBuffer ended the word while its commit waited
        bool                           composedCommitStep();
        // Sends the lines an editor left out of a commit of several lines (ngosen-state-lines.cpp).
        struct LineRepair {
            enum class Stage {
                Commit,
                Cursor,
                LineBreak,
                Behind, ///< every line is there, with the cursor still inside the last ones
            };
            Stage       stage      = Stage::Commit;
            bool        reported   = false; ///< the field shows what the next step needs
            bool        newer      = false; ///< the field reported anything since the last step
            bool        afterClick = false; ///< a click was already known when it started
            std::string before;
            std::string after;
            std::string text;
            std::string firstLine;
            std::string rest;
            std::string textBehind(const std::string& nowBefore, const std::string& nowAfter) const;
            bool        cursorCountedFromCommit(const std::string& nowBefore, const std::string& nowAfter) const;
            size_t      passes = 0; ///< bytes of the text still behind the cursor once the last keys are in
        };
        std::optional<LineRepair>      lineRepair_; ///< composedWait_ holds the keys while it is set
        std::unique_ptr<ngosen::Timer> lineRepairTimer_;
        std::optional<LineRepair>      lineRepairFor(const std::string& text, unsigned int unreportedDeletion = 0) const;
        void                           startLineRepair(LineRepair repair);
        void                           waitForLines(uint64_t us);
        void                           noteLinesReport();
        bool                           lineRepairStep();
        bool                           moveBehindLines();
        void                           endLineRepair(std::string rest);
        void                           finishLineRepair(bool newer);
        bool                           repairsLinesFirst(const std::vector<KeyEntry>& keys, size_t i, std::string& out);
        void                           leaveLineRepair(bool isFocusOut);
        // The rest of a commit too long for one message, sent a part at a time.
        std::string                    commitRest_;
        std::string                    commitPartEnd_; ///< the end of the last part, which the field shows once it has it
        std::unique_ptr<ngosen::Timer> longCommitTimer_;
        size_t                         convertLeft_ = 0; ///< bytes at the start of commitRest_ that a conversion still has to send
        std::string                    convertPart_;     ///< the converted part sent last
        std::string                    convertApp_;      ///< the app it went to, as focus may be in another by the time it is kept
        uint64_t                       commitPartAtUs_      = 0;
        bool                           reportSincePart_     = false;
        bool                           longCommitWait_      = false; ///< commitRest_, or the keys held behind it, are still to go
        bool                           longCommitRefocused_ = false; ///< focus came back since the last part, maybe to another field
        bool                           needsParts(const std::string& text) const;
        std::string                    startLongCommit(const std::string& text);
        std::string                    takeLongCommitPart();
        void                           commitConverted(const std::string& text);
        ConvertResult                  sendConversionRest();
        bool                           askedForRest_ = false; ///< the next convert key puts the rest here
        static bool                    showsEndOf(const Surrounding& s, const std::string& part);
        void                           sendCommitPart(const std::string& text);
        bool                           commitPartShown() const;
        bool                           longCommitStep();
        void                           releaseKeysAfterLongCommit();
        void                           queueKeysAsTyped();
        void                           dropLongCommit();
        void                           holdKeyForLongCommit(ngosen::KeyPress& keyEvent, uint32_t currentSym, bool passed);
        uint64_t                       splitEditWaitUs() const;
        struct AskedSelection {
            std::string  text;
            unsigned int from;
            unsigned int to;
            uint64_t     key; ///< keyCount_ then
        };
        std::optional<AskedSelection> askedSelection_; ///< the selection the last press asked about
        bool                          confirmedSelection(const Surrounding& s, const std::string& selected);
        bool                          pressedAgain(const Surrounding& s, const std::string& selected);

        // One debug line per replacement: how it deleted, what it waited for first, how it ended.
        void        startReplaceLog(const char* wait);
        void        logReplaceEnd(const char* ended);
        bool        replace_logging_    = false;
        const char* replace_method_     = "none";
        const char* replace_wait_       = "none";
        uint64_t    replace_started_us_ = 0;

        /**
         * @brief Handles the double space to period replacement.
         */
        void handleDoubleSpaceReplacement();

        /**
         * @brief Handles the double hyphen to em-dash replacement.
         */
        void handleDoubleHyphenReplacement();

        /**
         * @brief Checks and forwards special keys.
         * @param keyEvent The key event.
         * @param currentSym Current key symbol (may be modified).
         * @return True if key was forwarded.
         */
        bool checkForwardSpecialKey(ngosen::KeyPress& keyEvent, uint32_t& currentSym);
        bool vimOn() const {
            return vimKeys_ || vimAuto_;
        }
        void enterVimNormalMode();
        void leaveVim();
        void keepVimInEnglish();
        void followVimInEnglish(const ngosen::KeyPress& keyEvent, uint32_t currentSym);
        void followVimTextInEnglish(const std::string& text);
        // Escape and the like that take Vim out of insert mode, or keys Vim reads that we cannot follow.
        void noteVimSpecialKey(const ngosen::KeyPress& keyEvent, uint32_t currentSym);
        // Follows the shell line in a field without surrounding text, to see Vim start.
        void noteShellKey(const ngosen::KeyPress& keyEvent, uint32_t currentSym);
        // Lets a key typed in Vim's normal mode or command line through; false when it is text for the engine.
        bool readVimKey(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        bool readVimCommandLineKey(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        bool resumesVimAfterQuit(uint32_t currentSym);
        void startWordAfterVimCommand();
        void takeUpVimTyped();

        /**
         * @brief Handles Sen mode processing.
         * @param keyEvent The key event.
         * @param currentSym Current key symbol.
         * @param sleepTime Delay in microseconds.
         */
        void handleSenMode(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        // The app sent this key before our last commit reached it.
        bool typedBeforeCommitArrived(const ngosen::KeyPress& keyEvent, uint32_t currentSym);
        // The key types text and is not part of a shortcut.
        bool typesText(const ngosen::KeyPress& keyEvent, uint32_t currentSym) const;
        // An arrow, Tab or the like: moves the cursor or focus without editing.
        bool movesWithoutEdit(const ngosen::KeyPress& keyEvent) const;
        // Backspace on a word with a tone mark: take off only the mark. False leaves the key as is.
        bool removeToneMark(ngosen::KeyPress& keyEvent);
        bool replaceKeysShownAsTyped(ngosen::KeyPress& keyEvent);
        // False when the Backspace only drops a letter. Otherwise `edited` holds the word to show instead of the
        // app's text less one character, if the field can take that edit.
        bool backspaceIntoKeysShownAsTyped(std::optional<std::string>& edited, std::string& deletedPart, std::string& addedPart);
        // Backspace from after lastWord_ into it: the engine takes up what is left of that word.
        bool reopenLastWord();
        // A key's press can reach the app before the input method has the field (a sheet opening a cell
        // editor, the first key after Alt+Tab): we get only its release, and the word starts from that letter.
        void takeLetterFieldOpenedWith(const ngosen::KeyPress& keyEvent);
        void guessLetterFieldOpenedWith(const ngosen::KeyPress& keyEvent);
        void rememberLeftField();
        void takeLetterTypedWhileAway();
        void takeLetterCellShows();
        void notePressOrRelease(const ngosen::KeyPress& keyEvent);
        // The field now holds what it held when it lost focus, plus one character at that cursor.
        static bool holdsOneMore(const LeftField& left, const Surrounding& s, const std::u32string& now);
        // Backspace right after a commit in Preedit: take the word back from the app as preedit.
        bool reopenWordInPreedit(ngosen::KeyPress& keyEvent);
        void showReopenedWord(const std::string& word);
        bool rebuildable(const std::string& committed) const;
        // Apps erase a combining tone mark either alone or with its letter, so Sen mode types a
        // decomposed word precomposed and decomposes it once the word ends.
        bool        decomposesAtWordEnd() const;
        std::string spelledAtWordEnd(const std::string& word) const;
        void        syncEngineCharset();
        void        syncOwnTyping();
        bool        wordOpen() const;
        // A key's commit as Đoán dấu changed it, with the text before it in the field that changes too.
        struct GuessedCommit {
            std::string before; ///< what the field shows before the commit from the first word changed; empty if only the commit changes
            std::string text;   ///< what replaces before and the commit
        };
        // The changes Đoán dấu made at this key, when the field still shows before and wordInField after it.
        std::optional<GuessedCommit> takeGuess(const std::string& commit, const std::string& wordInField, const Surrounding& s, uint32_t sym);
        bool                         fieldShowsGuessed(const std::string& before, const std::string& wordInField, const Surrounding& s) const;
        bool                         followsLetterInField(const std::string& typed, const Surrounding& s) const;
        bool                         guessesHere() const;
        void                         dropGuessRun();
        bool                         terminalHoldsLastWord() const;
        // The word as typed when Backspace may take back the fix Đoán dấu made to the last word.
        std::optional<std::string> takeBackFix(const Surrounding& s);
        // What the field shows, what was typed there, and the part of that still open as a word.
        struct TakenBack {
            std::string shown;
            std::string typed;
            std::string open;
        };
        std::optional<TakenBack> takeBackLastChange(const Surrounding& s);
        bool                     undoChangeInField(ngosen::KeyPress& keyEvent);
        // A change to take back once the app has taken the Backspace asking for it.
        struct LateReopen {
            TakenBack change;
            bool      inPreedit;
        };
        std::optional<LateReopen>      lateReopen_;
        std::unique_ptr<ngosen::Timer> lateReopenTimer_;
        bool                           reopenAfterOwnBackspace(const ngosen::KeyPress& keyEvent);
        std::optional<TakenBack>       reopenLastWordAsTyped();
        void                           reopenOnceErased(TakenBack change, bool inPreedit);
        void                           finishLateReopen();
        bool                           undoFixInPreedit(ngosen::KeyPress& keyEvent);
        // The change that takes back the fix the last word made Đoán dấu make to the word before it.
        std::optional<std::pair<std::string, std::string>> takeBackEarlierFix(const Surrounding& s);
        bool                                               undoEarlierFixInPreedit(ngosen::KeyPress& keyEvent);
        std::optional<std::pair<std::string, std::string>> takeBackSpaceSlip(const Surrounding& s);
        bool                                               fieldShowsWordsBefore() const;
        bool                                               moveSpaceSlipAtOnce(ngosen::KeyPress& keyEvent, bool inPreedit);
        bool                                               movesSpaceSlipAtOnce() const;
        bool                                               isAddressBar(const Surrounding& s) const;
        bool                                               undoSpaceSlipInPreedit(ngosen::KeyPress& keyEvent);
        // Commits a word from the preedit with Đoán dấu's changes; returns the word Backspace may reopen.
        std::string commitGuessInPreedit(const std::string& text, bool keyTaken, const std::string& shownPreedit, uint32_t sym);
        // The engine finished a word: send what differs from the text already typed.
        void commitWord(ngosen::KeyPress& keyEvent, uint32_t currentSym, const std::string& keyUtf8, const std::string& engineCommit, bool engineTook);
        // The field reports no text where the word stood, as after a click on another cell.
        bool fieldLostWord() const;
        // Whether the key ending a word may split a kept word or drop the keys after it, which replaces
        // the word in the field.
        void noteTextBeforeWord(const Surrounding& s);
        bool mayFixKeptWord(bool inPreedit, uint32_t sym) const;
        bool dotJoinsWords() const;
        void tellHowWordMayEnd(bool inPreedit, uint32_t sym);
        bool mayFixKeptWordBeforeEnter() const;
        bool restoreDroppedWord(ngosen::KeyPress& keyEvent);
        // Puts the engine back on the word Space fixed and returns it, empty when there is none;
        // the parts are what the app must change.
        std::string undoSpaceFix(std::string& deletedPart, std::string& addedPart);
        // The word just committed, with what it was before Space fixed it, for a Backspace right after.
        void rememberWord(const std::string& committed, const char* dropped);
        // GNOME Shell deletes on its copy of the field, which must hold the word before Backspace reopens it.
        void                           askReportForReopen();
        std::unique_ptr<ngosen::Timer> reopenAsk_;
        // The word is still open: bring the app's text in line with the new preedit.
        void replaceFromPreedit(ngosen::KeyPress& keyEvent, uint32_t currentSym, const std::string& keyUtf8);

        /**
         * @brief Handles Off mode with macro shadow processing.
         * @param keyEvent The key event.
         * @param currentSym Current key symbol.
         */
        void handleOffModeMacro(ngosen::KeyPress& keyEvent, uint32_t currentSym);
        // Replaces the typed abbreviation when the engine expanded a macro; otherwise lets the key through.
        void        expandOffModeMacro(ngosen::KeyPress& keyEvent, const std::string& commitStr);
        std::string keysInEngine() const;
        // Nothing if the key goes the usual way, else whether the replay stops there.
        std::optional<bool> replayKeyWhileOff(const std::vector<KeyEntry>& keys, size_t i, std::string& out);
        static bool         endsInPlainCharacter(const std::string& text); ///< one that Backspace erases alone
        std::string         openWord() const;                              ///< as the field shows it
        bool                fieldShowsEnded(const std::string& word) const;
        void                reopenWordAfterReset();

        /**
         * @brief Replays keystrokes buffered during replacement.
         *
         * When is_deleting_ is true, non-special keystrokes are buffered
         * instead of being discarded. This method replays them after the
         * replacement completes.
         * @param committed Text to commit first; it goes out in the same commit as the replayed keys.
         */
        void                           replayBufferedKeys(std::string committed = {});
        void                           commitReplayed(std::string& out);
        void                           commitLastReplayed(std::string& out); ///< nothing more goes out after it
        std::optional<ngosen::EditKey> replayedEditKey(uint32_t sym, uint32_t state) const;
        bool                           holdReplayedKey(const std::vector<KeyEntry>& keys, size_t i, std::string& out, ngosen::EditKey key);
        bool                           holdReplayedFieldKey(const std::vector<KeyEntry>& keys, size_t i, std::string& out);
        // Replays keys[i]; true when it started a replacement, which replays the rest later.
        bool replayKey(const std::vector<KeyEntry>& keys, size_t i, std::string& out);
        // What the field holds once it has taken the edits sent, or its report where that is not known.
        Surrounding         fieldAfterEdits() const;
        void                noteSentDeletion(const Surrounding& surrounding, size_t count);
        bool                reportIsSentStep(const Surrounding& s) const;
        bool                lacksSentSpace(const Surrounding& s) const;
        Surrounding         fieldWithUnsent(const std::string& out) const;
        std::optional<bool> takeBackInReplay(const std::vector<KeyEntry>& keys, size_t i, std::string& out);
        bool                eraseThroughTextInReplay(const std::vector<KeyEntry>& keys, size_t i, std::string& out, const std::string& wordBefore);
        void                replaceDuringReplay(const std::vector<KeyEntry>& keys, size_t i, std::string& out, const std::string& deletedPart, const std::string& addedPart);
        bool                foldIntoReplay(std::string& out, const std::string& deletedPart, const std::string& addedPart);

        /**
         * @brief Checks if the key symbol matches the configured lock-word modifier.
         * @param sym Key symbol to check.
         * @return True if the key is the configured modifier (left/right same).
         */
        bool isLockWordModifier(uint32_t sym) const;

        /**
         * @brief Tracks a modifier tap (keydown then consecutive keyup) to lock the word.
         * @param keyEvent The modifier key event.
         */
        void handleModifierTap(const ngosen::KeyPress& keyEvent);

        /**
         * @brief Cancels an in-progress modifier tap when another key arrives.
         */
        void cancelModifierTap();

        /**
         * @brief Keeps the word being typed: no more tone marks, restore or macro.
         *
         * A word shown as typed is kept with its marks, and each further tap swaps the two forms.
         */
        void lockWord();
        void commitComposedPreedit(const std::string& composed);
        void swapLockedWord();
        void swapLockedWordSoon();

        // BiAn (ngosen-state-bian.cpp).
        bool                           bian() const;
        std::string                    shownAfterCommit() const; ///< The Space BiAn shows after a word, which the next key may still take the place of
        bool                           bianWordsInField(const std::string& words) const;
        std::string                    openBianWordAgain(std::string& deletedPart, std::string& addedPart);
        bool                           reopenBianWord(ngosen::KeyPress& keyEvent);
        void                           openCutBianWord(uint32_t sym);
        void                           forgetBianWordsOfOtherField();
        std::optional<LockedWord>      keptEnglish() const;
        void                           swapBianWords();
        std::optional<LockedWord>      bianWordPassed_;        ///< The word a tap left alone, which the next tap gives back
        uint64_t                       bianWordPassedKey_ = 0; ///< keyCount_ at that tap
        void                           goOnAsTyped(const std::string& keys);
        void                           noteBianSwap(LockedWord& word);
        void                           swapBianWordsOnceTyped();
        void                           typeTelexWord();
        bool                           secondSpaceTypesWord() const;
        void                           beforeBianKey(const ngosen::KeyPress& keyEvent);
        bool                           bianBoxGoesWith(const ngosen::KeyPress& keyEvent) const;
        void                           showBianBox(const std::string& hints);
        void                           keepBianBox();
        std::string                    bianTapText() const; ///< What the last tap of Ctrl still does, empty for nothing
        void                           showBianTap();
        void                           showBianTapSoon();
        void                           noteBianKey(const ngosen::KeyPress& keyEvent);
        void                           remindShorterWay();
        std::string                    bianKeysToPress(const std::string& keys) const;
        std::string                    bianHintText() const;
        void                           followShellPrompt(const ngosen::KeyPress& keyEvent, bool mayBeAnotherTerminal);
        bool                           keepShellKey(ngosen::KeyPress& keyEvent, uint32_t sym);
        bool                           startVietnameseAtPrompt();
        bool                           replaysShellKey(const KeyEntry& key);
        bool                           shellLine_ = false;      ///< Keys go on as typed until one that is not text
        std::string                    lineTerminal_;           ///< Where shellLine_ or vietnameseLine_ is
        bool                           shellReplay_    = false; ///< So do those waiting for a replacement
        bool                           vietnameseLine_ = false; ///< Ctrl asked for Vietnamese at the prompt, until Enter
        std::unique_ptr<ngosen::Timer> bianHintTimer_;
        bool                           bianBoxShown_ = false;
        bool                           bianTapShown_ = false; ///< The box shown is that of bianTapText
        std::unique_ptr<ngosen::Timer> vietnameseLineTimer_;
        uint64_t                       vietnameseLineShownUntilUs_ = 0;
        std::string                    bianBoxText_;
        std::string                    bianReminder_;              ///< The shorter way of the last word, until the next one ends
        std::map<std::string, int>     bianReminded_;              ///< How often each shorter way was shown
        bool                           bianKeysOpen_      = false; ///< A word was open after the last key
        bool                           bianBackspaceHeld_ = false;
        uint64_t                       bianBackspaceAtUs_ = 0;
        uint64_t                       bianKeyAtUs_       = 0;
        bool                           bianFieldUnsure_   = false; // focus came back, maybe to another field
        uint64_t                       bianCommitAtUs_    = 0;     ///< When text was last committed
        void                           runDueLockSwap();
        // A quick Ctrl tap after a word ends puts the words Đoán dấu changed in the sentence back as typed, or back as changed.
        void revertChangedWordsSoon();
        void revertChangedWords();
        bool lockedWordStillThere();
        bool isOwnBackspace(uint32_t sym) const;

        // Everything sent to the app goes through here, so the typing logic does not call fcitx5 directly.
        std::unique_ptr<ngosen::Host> host_;

        // English programs in a terminal (ngosen-state-program.cpp).
        void                           followTerminalKey(const ngosen::KeyPress& keyEvent, bool mayBeAnotherTerminal);
        void                           followTypedProgram(const ngosen::KeyPress& keyEvent, bool mayBeAnotherTerminal);
        bool                           keysShowTerminal() const;
        bool                           keepProgramKey(ngosen::KeyPress& keyEvent, uint32_t sym);
        bool                           takeUpKeysBeforeProgram(ngosen::KeyPress& keyEvent, uint32_t sym);
        ngosen::TypedProgram           typedProgram_ = ngosen::TypedProgram::Unknown;
        std::string                    programTerminal_;   ///< Where typedProgram_ is
        std::vector<KeyEntry>          keysBeforeProgram_; ///< Of this word, typed before the program was known
        int                            keysWhileUnknown_ = 0;
        uint64_t                       programKeyAtUs_   = 0;
        uint64_t                       programEnterAtUs_ = 0;
        bool                           inEnglishProgram_ = false; ///< The last key went to one
        bool                           mayOpenTerminal_  = false; ///< The last key may have, as Enter does
        std::unique_ptr<ngosen::Timer> typedTerminalTimer_;
    };

} // namespace ngosen
