/*
 * SPDX-FileCopyrightText: 2022-2022 CSSlayer <wengxt@gmail.com>
 * SPDX-FileCopyrightText: 2025 Võ Ngô Hoàng Thành <thanhpy2009@gmail.com>
 * SPDX-FileCopyrightText: 2026 Nguyễn Hoàng Kỳ  <nhktmdzhg@gmail.com>
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 *
 */
#include "ngosen-state.h"
#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-keysym.h"
#include "ngosen-log.h"
#include "ngosen-strings.h"
#include "ngosen-utf8.h"

#include <algorithm>
#include <cctype>
#include <cstddef>
#include <cstdio>
#include <string>
#include <string_view>
#include <utility>

namespace ngosen {

    // Chromium asks the input method about each key before it handles the key, so our Shift release
    // coming back does not mean the Left presses before it have moved the selection yet.
    constexpr uint64_t XTestSelectSettleUs = 50000;
    // Covers what clicks we may still miss, such as a tap on a touch screen.
    constexpr uint64_t    RecentTextUs      = 5000000;
    constexpr const char* DecomposedCharset = "Unicode tổ hợp";

    TypingState::TypingState(ngosen::EngineResources* engine, std::unique_ptr<ngosen::Host> host) :
        engine_(engine), host_(ngosen::recordingHost(std::move(host), engine->recorder())) {
        setEngine();
    }

    void TypingState::setOwnTyping(const OwnTyping& own) {
        if (own == ownWanted_)
            return;
        ownWanted_ = own;
        // GNOME gives every app one context, so the word left there may be another app's.
        lastDeactivateTime_ = 0;
        syncOwnTyping();
    }

    // Only between words: a word must end in the input method and charset it started with.
    void TypingState::syncOwnTyping() {
        if (own_ == ownWanted_ || is_deleting_.load(std::memory_order_acquire) || wordOpen())
            return;
        lastWord_.clear();
        droppedWord_.clear();
        engineSpellsPrecomposed_ = false;
        setEngine();
    }

    const std::string& TypingState::inputMethod() const {
        return own_.inputMethod.empty() ? engine_->options().inputMethod : own_.inputMethod;
    }

    const std::string& TypingState::outputCharset() const {
        return own_.outputCharset.empty() ? engine_->options().outputCharset : own_.outputCharset;
    }

    bool TypingState::wordOpen() const {
        if (!oldPreBuffer_.empty())
            return true;
        const ngosen::UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
        return preedit && *preedit.get() != 0;
    }

    void TypingState::setEngine() {
        hideBianBox();
        own_ = ownWanted_;
        bambooEngine_.reset();
        bambooEngine_.reset(newBambooEngine());
        diacritics_   = 0;
        bianWords_    = 0;
        shorthand_    = 0;
        macros_       = engine_->macroTable();
        shellFixing_  = 0;
        privateField_ = false;
        setOption();
        tracking_modifier_tap_ = false;
        lock_word_pending_     = false;
    }

    uintptr_t TypingState::newBambooEngine() const {
        if (inputMethod() == "Custom") {
            const auto         keymaps = engine_->customKeymap();
            std::vector<char*> charArray;
            charArray.reserve((keymaps.size() * 2) + 1);
            for (const auto& keymap : keymaps) {
                charArray.push_back(const_cast<char*>(keymap.key.data()));   //NOLINT
                charArray.push_back(const_cast<char*>(keymap.value.data())); //NOLINT
            }
            charArray.push_back(nullptr);
            const uintptr_t engine = NewCustomEngine(charArray.data(), engine_->dictionary(), engine_->macroTable());
            EngineSetEnglishWords(engine, engine_->englishWords());
            EngineSetKeepGuard(engine, engine_->keepWords());
            EngineSetMovesSlippedKeys(engine, 0);
            return engine;
        }
        const uintptr_t engine = NewEngine(inputMethod().data(), engine_->dictionary(), engine_->macroTable());
        EngineSetEnglishWords(engine, engine_->englishWords());
        EngineSetKeepGuard(engine, engine_->keepWords());
        // Keys move across a Space only where a key just typed is handled, which applies the change.
        EngineSetMovesSlippedKeys(engine, 0);
        return engine;
    }

    void TypingState::setOption() {
        shortTypingOn_ = mode() != ngosen::Mode::Off;
        if (bambooEngine_)
            setOption(bambooEngine_.handle());
    }

    void TypingState::syncDiacritics() {
        const bool hidden = host_->field().hidesText() || hiddenInput_;
        // The private engine finishes the word it holds; the new one must never get that word back.
        if (privateField_ && !hidden && !wordOpen()) {
            lastWord_.clear();
            droppedWord_.clear();
            setEngine();
        }
        if (hidden && !privateField_) {
            EngineSetPrivate(bambooEngine_.handle(), 1);
            privateField_ = true;
        }
        syncShortTyping();
        const uintptr_t wanted = mode() == ngosen::Mode::Off || !guessesHere() || bian() ? 0 : engine_->diacritics();
        if (wanted != diacritics_) {
            EngineSetDiacritics(bambooEngine_.handle(), wanted);
            diacritics_ = wanted;
        }
        // BiAn changes no word by it. A terminal teaches it only the words given back with a tap.
        const uintptr_t bianWords = mode() == ngosen::Mode::Off || !bian() ? 0 : engine_->diacritics();
        if (bianWords != bianWords_) {
            EngineSetDiacritics(bambooEngine_.handle(), bianWords);
            bianWords_ = bianWords;
        }
        EngineSetBianLearnsWords(bambooEngine_.handle(), guessesHere() ? 1 : 0);
        const ngosen::Options& o = engine_->options();
        // The margin a fix must win by: 4, 3 or 2 from cautious to strong. Set without a store too, as
        // the engine fixes some typos alone.
        EngineSetDropsExtraKeys(bambooEngine_.handle(), o.dropExtraKeys ? 1 : 0);
        EngineSetPrefersEnglish(bambooEngine_.handle(), o.preferEnglish ? 1 : 0);
        EngineSetFixMisspellings(bambooEngine_.handle(), o.fixMisspellings ? 1 : 0, engine_->ownWords());
        const bool fixes = o.fixTypos && mode() != ngosen::Mode::Off && guessesHere() && !bian();
        EngineSetFixing(bambooEngine_.handle(), fixes ? static_cast<uint8_t>(4 - std::clamp(o.guessFixStrength, 0, 2)) : 0);
        if (diacritics_ == 0)
            return;
        EngineSetWideFixing(bambooEngine_.handle(), o.wideFixing ? 1 : 0);
        EngineSetAddingMarks(bambooEngine_.handle(), o.guessDiacritics ? 1 : 0);
        EngineSetChangesNothing(bambooEngine_.handle(), o.usesDiacritics() ? 0 : 1);
        // The revert key is a tap of Ctrl, so another lock key leaves it off. 1 puts back every
        // changed word of the sentence.
        EngineSetRevertScope(bambooEngine_.handle(), o.lockWordKey == ngosen::LockWordKey::Ctrl ? 1 : 0);
        // A command or a file name typed three times is not a word the user means in a sentence.
        EngineSetCountingPlainWords(bambooEngine_.handle(), mayBeCommandLine() ? 0 : 1);
        // Earlier words are replaced only where the field shows they are still there.
        const Surrounding s = host_->surrounding();
        EngineSetWholeRun(bambooEngine_.handle(), reportsTextInTime() && s.isValid() && !s.text().empty() ? 1 : 0);
    }

    // A terminal by its flag or name, or an app that is no editor and showed a terminal's field.
    bool TypingState::isCommandLine() const {
        const Field field = host_->field();
        return field.terminal || ngosen::runsShellOnPty(field) || engine_->showedWebTerminal(field.program);
    }

    // An editor's terminal reports a commit without the letters typed before it, as none of its other fields do.
    // A report that only comes late proves nothing, so this waits for one that came.
    bool TypingState::inEditorTerminal() const {
        return ngosen::isElectronCodeEditor(host_->field()) && !sinceFocus_.letterShown && sinceFocus_.lettersHidden > 0;
    }

    // An app that once showed a terminal has chat boxes too, so its field counts until a typed letter shows in it.
    bool TypingState::typesCommands() const {
        const Field field = host_->field();
        return field.terminal || ngosen::runsShellOnPty(field) || (marksEachField() && !sinceFocus_.letterShown);
    }

    // Before a field has shown how it behaves, an editor that holds a terminal counts as one throughout.
    bool TypingState::mayBeCommandLine() const {
        return isCommandLine() || marksEachField();
    }

    // The line breaks of a macro would run commands in a shell.
    uintptr_t TypingState::macrosHere(bool english) const {
        if (typesCommands() || keepsOnlyCommits() || hidesFirstLetter() || ngosen::writesMacros(host_->field()))
            return engine_->oneLineMacroTable(english);
        return english ? engine_->englishMacroTable() : engine_->macroTable();
    }

    // Abbreviations and corrections of words typed over belong to text written for people: a command, an
    // address or a password keeps its letters.
    // A new engine starts with the macros for Vietnamese, so this runs before each key, not on a mode change.
    void TypingState::syncMacros() {
        const uintptr_t wanted = macrosHere(mode() == ngosen::Mode::Off);
        if (wanted == macros_)
            return;
        EngineSetMacroTable(bambooEngine_.handle(), wanted);
        macros_ = wanted;
    }

    void TypingState::syncShorthand() {
        const Field field = host_->field();
        // Backspace gives the typed key back by deleting the expansion, which a preedit needs the field's text for.
        const bool givesBack = mode() != ngosen::Mode::Preedit || field.surroundingText;
        const bool mayExpand = mode() != ngosen::Mode::Off && !field.hidesText() && !hiddenInput_ && !inAddressBar() && givesBack;
        const bool forPeople = mayExpand && !isCommandLine() && !inEditorTerminal();
        // A correction learned is applied as a fix, so learning alone keeps none.
        EngineSetCorrecting(bambooEngine_.handle(), forPeople && engine_->options().usesDiacritics() ? 1 : 0);
        // Some people chat in a terminal. Only one whose pty is read shows when it asks for a password, and
        // only Sen can take an expansion back there.
        const ngosen::Options& o       = engine_->options();
        const bool             inShell = mode() == ngosen::Mode::Sen && ngosen::runsShellOnPty(field) && o.chatShorthandInTerminals;
        const bool             here    = o.chatShorthand && (forPeople || (mayExpand && inShell));
        const uintptr_t        wanted  = here ? engine_->chatShorthand() : 0;
        EngineSetInShell(bambooEngine_.handle(), here && !forPeople ? 1 : 0);
        // The table opens even with Đoán dấu off, and learns nothing from a command line.
        // Backspace gives a fix back by rebuilding the word, which Unicode tổ hợp does not allow.
        const bool      rebuilds = outputCharset() == "Unicode";
        const uintptr_t fixing   = here && !forPeople && rebuilds ? engine_->shellDiacritics() : 0;
        if (fixing != shellFixing_) {
            EngineSetShellFixing(bambooEngine_.handle(), fixing);
            shellFixing_ = fixing;
        }
        if (wanted == shorthand_)
            return;
        EngineSetShorthand(bambooEngine_.handle(), wanted);
        shorthand_ = wanted;
    }

    // An editor deletes exactly through its text, but in a terminal the shell decides what a Backspace
    // erases: bash takes a combining mark with its letter, zsh takes the mark alone.
    bool TypingState::decomposesAtWordEnd() const {
        if (mode() != ngosen::Mode::Sen || outputCharset() != DecomposedCharset)
            return false;
        const Field field = host_->field();
        return field.terminal || ngosen::runsShellOnPty(field) || mayShowWebTerminal();
    }

    std::string TypingState::spelledAtWordEnd(const std::string& word) const {
        if (!engineSpellsPrecomposed_)
            return word;
        ngosen::UniqueCPtr<char> out(ConvertText(word.c_str(), "Unicode", DecomposedCharset, 0, false));
        return out ? out.get() : word;
    }

    // Only between words: a word must end in the spelling it started with.
    void TypingState::syncEngineCharset() {
        if (decomposesAtWordEnd() == engineSpellsPrecomposed_ || wordOpen())
            return;
        engineSpellsPrecomposed_ = !engineSpellsPrecomposed_;
        setOption();
    }

    void TypingState::setTeencodeOn(bool on) {
        if (teencodeOn_ == on)
            return;
        teencodeOn_ = on;
        setOption();
    }

    // With Vietnamese off the field holds the keys typed, which a macro has to match.
    void TypingState::syncShortTyping() {
        const bool on = mode() != ngosen::Mode::Off;
        if (shortTypingOn_ != on)
            setOption();
    }

    void TypingState::setOption(uintptr_t engine) const {
        // With Vietnamese off a bracket is a bracket, not a letter of the word before it.
        const bool              shortTyping = mode() != ngosen::Mode::Off;
        FcitxBambooEngineOption option      = {
            .autoNonVnRestore    = engine_->options().autoNonVnRestore,
            .ddFreeStyle         = engine_->options().ddFreeStyle,
            .macroEnabled        = engine_->options().enableMacro,
            .autoCapitalizeMacro = engine_->options().capitalizeMacro,
            .spellCheckWithDicts = true,
            .outputCharset       = engineSpellsPrecomposed_ ? "Unicode" : outputCharset().data(),
            .modernStyle         = engine_->options().modernStyle,
            .freeMarking         = engine_->options().freeMarking,
            .w2u                 = static_cast<int>(engine_->options().w2u),
            .bracketTransform    = shortTyping ? static_cast<int>(engine_->options().bracketTransform) : 0,
            .timeFormat          = engine_->options().timeFormat.data(),
            .dateFormat          = engine_->options().dateFormat.data(),
            .teencode            = teencodeOn_,
            .shortFinals         = shortTyping && engine_->options().shortFinals,
            .shortOnsets         = shortTyping && engine_->options().shortOnsets,
            .fieldHoldsKeys      = !shortTyping,
        };

        EngineSetOption(engine, &option);
        const auto& o = engine_->options();
        EngineSetBian(engine, static_cast<uint8_t>(std::clamp(o.bianLevel, 1, 4)), o.bianMendTone ? 1 : 0, o.bianWriteY ? 1 : 0);
    }

    void TypingState::handlePreeditMode(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (vimOn() && vimState_ != VimState::Insert && readVimKey(keyEvent, currentSym))
            return;
        if (putBackPreeditKey(keyEvent, currentSym))
            return;
        ngosen::UniqueCPtr<char> shownBefore(EnginePullPreedit(bambooEngine_.handle()));
        if (!shownBefore || *shownBefore.get() == 0) {
            if (const std::string word = wordErasedBackTo(currentSym, keyEvent.states()); !word.empty()) {
                EngineReopenCommitted(bambooEngine_.handle(), word.c_str());
                shownBefore.reset(EnginePullPreedit(bambooEngine_.handle()));
                if (shownBefore && word == shownBefore.get())
                    deleteBeforeCursor(static_cast<int>(ngosen::utf8::length(word)));
                else {
                    EngineResetBetweenWords(bambooEngine_.handle());
                    shownBefore.reset();
                }
            }
        }
        const bool startsWord = !shownBefore || *shownBefore.get() == 0;
        // The app may change its text as soon as the preedit shows.
        const Surrounding beforeKey = startsWord ? host_->surrounding() : Surrounding();
        if (ngosen::key::isBackspace(currentSym) && startsWord && reopenAfterOwnBackspace(keyEvent)) {
            keyEvent.passToApp();
            return;
        }
        committedField_.reset();
        if (ngosen::key::isBackspace(currentSym) &&
            (undoSpaceSlipInPreedit(keyEvent) || undoFixInPreedit(keyEvent) || undoEarlierFixInPreedit(keyEvent) || reopenWordInPreedit(keyEvent)))
            return;
        // Backspace reopening a word compares against this, so only a key that went on is a word's start.
        if (startsWord)
            wordStartReport_ = beforeKey;
        if (startsWord)
            noteTextBeforeWord(beforeKey);
        if (ngosen::key::isBackspace(currentSym) && engine_->options().backspaceRemovesTone && !bian()) {
            ngosen::UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
            const std::string        shown   = preedit ? preedit.get() : "";
            const std::string        untoned = withoutToneMark(shown);
            if (untoned != shown) {
                EngineRebuildFromText(bambooEngine_.handle(), untoned.c_str());
                keyEvent.accept();
                host_->showPreedit(untoned, false);
                host_->refreshPreedit();
                return;
            }
        }
        // The word is still in the preedit, so Enter commits the fix with nothing to delete.
        if (ngosen::key::endsWord(currentSym) || ngosen::key::isEnter(currentSym))
            tellHowWordMayEnd(true, currentSym);
        if (startsWord)
            dropSelectedGuesses(beforeKey, currentSym == ngosen::key::Delete || currentSym == ngosen::key::KP_Delete);
        EngineSetMovesSlippedKeys(bambooEngine_.handle(), fieldShowsWordsBefore() ? 1 : 0);
        EngineSetSpaceSlipAtOnce(bambooEngine_.handle(), startsWord && movesSpaceSlipAtOnce() ? 1 : 0);
        const bool engineTook = EngineProcessKeyEvent(bambooEngine_.handle(), currentSym, keyEvent.states()) != 0U;
        EngineSetMovesSlippedKeys(bambooEngine_.handle(), 0);
        EngineSetSpaceSlipAtOnce(bambooEngine_.handle(), 0);
        const bool movedBack = startsWord && engineTook && moveSpaceSlipAtOnce(keyEvent, true);
        if (engineTook)
            keyEvent.accept();
        if (auto pulled = ngosen::UniqueCPtr<char>(EnginePullCommit(bambooEngine_.handle()))) {
            if (pulled && (*pulled.get() != 0)) {
                NGOSEN_INFO("Commit: " + logged(pulled.get()));
                // An Enter held until after the commit cannot overtake a change to earlier words.
                const bool holdsEnter = ngosen::key::isEnter(currentSym) && !engineTook && !keyEvent.hasModifier() && forwardsEnterAfterCommit();
                // Without the empty preedit the macro would end the composition and lose its line breaks.
                std::optional<LineRepair> repair;
                if ((engineTook || holdsEnter) && std::string_view(pulled.get()).find('\n') != std::string_view::npos && ngosen::joinsLinesOfComposition(host_->field())) {
                    host_->clearPreedit();
                    host_->refreshPreedit();
                    repair = lineRepairFor(pulled.get());
                }
                const std::string committed = commitGuessInPreedit(pulled.get(), engineTook || holdsEnter, shownBefore ? shownBefore.get() : "", currentSym);
                const bool        repairs   = repair && committed == pulled.get();
                if (repairs)
                    startLineRepair(std::move(*repair));
                // A key the engine leaves to the app (Enter, Ctrl+A, Tab) acts after the word, so it is not the break to take back.
                ngosen::UniqueCPtr<char> dropped(EnginePullDroppedWord(bambooEngine_.handle()));
                if (engineTook && !keyEvent.hasModifier()) {
                    rememberWord(committed, dropped.get());
                    askReportForReopen();
                }
                if (repairs && holdsEnter) {
                    buffered_keys_.push_back({.sym = currentSym, .state = keyEvent.states(), .code = keyEvent.code()});
                    keyEvent.accept();
                } else if (ngosen::key::isEnter(currentSym) && !engineTook && !keyEvent.hasModifier())
                    holdEnterAfterCommit(keyEvent);
            }
        }
        host_->resetPanel();
        keepBianBox();
        ngosen::UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
        if (preedit && (*preedit.get() != 0)) {
            std::string_view view = preedit.get();
            host_->showPreedit(ngosen::utf8::validate(view) ? std::string(view) : std::string(), false);
        }
        host_->refreshPreedit();
        host_->refreshPanel();
        // A word the user's own Preedit mode starts, not one Sen shows in a preedit.
        if (startsWord && !movedBack && realMode == ngosen::Mode::Preedit && currentSym == keyEvent.sym())
            noteRetoneKey(currentSym, keyEvent.states(), host_->keyText(currentSym), beforeKey);
        // Escape has committed the word; the letters typed next are Vim commands.
        if (!typesText(keyEvent, currentSym))
            noteVimSpecialKey(keyEvent, currentSym);
    }

    // WPS over D-Bus sets the same flags as fcitx5-gtk4 but never reports its text, takes forwarded
    // keys and ignores deletions through the surrounding text.
    bool TypingState::dropsForwardedKeys() const {
        return ngosen::ignoresForwardedKeys(host_->field()) && sinceFocus_.reported;
    }

    bool TypingState::forwardsEnterAfterCommit() const {
        // GPUI apps take only our backspaces forwarded; their Enter passes through as before.
        return ngosen::forwardsBackspaces(host_->field()) && !ngosen::commitsWithForwardedKeys(host_->field()) && !dropsForwardedKeys();
    }

    void TypingState::holdEnterAfterCommit(ngosen::KeyPress& keyEvent) {
        if (!forwardsEnterAfterCommit())
            return;
        keyEvent.accept();
        holdEnter(true);
    }

    void TypingState::noteBufferedRelease(uint32_t sym) {
        const auto pressed = std::find_if(buffered_keys_.rbegin(), buffered_keys_.rend(), [sym](const KeyEntry& k) { return k.sym == sym && !k.released; });
        if (pressed != buffered_keys_.rend())
            pressed->released = true;
    }

    void TypingState::holdEnter(bool untilRelease, ngosen::EditKey key) {
        held_key_ = key;
        held_field_key_.reset();
        held_enter_pending_ = true;
        held_enter_release_ = untilRelease;
        held_enter_due_us_  = ngosen::monotonicUs() + EnterAfterCommitUs;
        // The replay a held key releases can hold the next one, so the running timer is rearmed rather than replaced.
        if (held_enter_timer_) {
            held_enter_timer_->rearm(held_enter_due_us_);
            return;
        }
        held_enter_timer_ = host_->startTimer(held_enter_due_us_, 1000, [this](ngosen::Timer& timer) {
            if (!held_enter_pending_)
                return false;
            if (longCommitWait_) {
                timer.rearm(ngosen::monotonicUs() + EnterAfterCommitUs);
                return true;
            }
            // GNOME Shell loses a forwarded Enter while the user still holds Enter down, so the release sends it.
            // Not every app reports releases; by the time key repeat starts the Enter goes out anyway.
            if (held_enter_release_ && ngosen::monotonicUs() < held_enter_due_us_ + HeldEnterReleaseWaitUs) {
                timer.rearm(held_enter_due_us_ + HeldEnterReleaseWaitUs);
                return true;
            }
            held_enter_pending_ = false;
            forwardHeldEnter();
            return held_enter_pending_;
        });
    }

    void TypingState::sendHeldEnter() {
        if (!held_enter_pending_ || longCommitWait_)
            return;
        held_enter_pending_ = false;
        held_enter_timer_.reset();
        forwardHeldEnter();
    }

    void TypingState::forwardHeldEnter() {
        const bool lineBreak = !held_field_key_ && (held_key_ == ngosen::EditKey::Return || held_key_ == ngosen::EditKey::ShiftReturn);
        if (held_field_key_) {
            const KeyEntry key = *held_field_key_;
            held_field_key_.reset();
            forwardKeyTap(key);
        } else {
            forwardTap(held_key_);
        }
        // Keys typed after a replayed Enter waited for it, and wait until the app takes it.
        if (lineBreak && !buffered_keys_.empty() && keysWaitForEnter())
            waitForEnterShown();
        else if (!buffered_keys_.empty() && !is_deleting_.load(std::memory_order_acquire))
            replayBufferedKeys();
    }

    bool TypingState::checkForwardSpecialKey(ngosen::KeyPress& keyEvent, uint32_t& currentSym) {
        if (keyEvent.isCursorMove() || currentSym == ngosen::key::Tab || currentSym == ngosen::key::KP_Tab || currentSym == ngosen::key::ISO_Left_Tab ||
            currentSym == ngosen::key::Escape || keyEvent.hasModifier()) {
            is_deleting_.store(false, std::memory_order_release);
            expected_backspaces_     = 0;
            current_backspace_count_ = 0;
            pending_commit_string_.clear();
            hasHistory_ = false;
            if ((currentSym == ngosen::key::Tab || currentSym == ngosen::key::KP_Tab) && !keyEvent.hasModifier())
                EngineTypedOn(bambooEngine_.handle());
            if (ngosen::key::isBackspace(currentSym) && oldPreBuffer_.empty())
                EngineErasedBack(bambooEngine_.handle());
            ResetEngine(bambooEngine_.handle());
            oldPreBuffer_.clear();
            noteVimSpecialKey(keyEvent, currentSym);
            return true;
        }

        if ((currentSym == ngosen::key::Delete || currentSym == ngosen::key::KP_Delete) && host_->field().surroundingText)
            dropSelectedGuesses(host_->surrounding(), true);
        if (currentSym == ngosen::key::Delete) {
            return true;
        }

        if (currentSym >= ngosen::key::KP_0 && currentSym <= ngosen::key::KP_9) {
            currentSym = ngosen::key::Digit0 + (currentSym - ngosen::key::KP_0);
            return false;
        }

        switch (currentSym) {
            case ngosen::key::KP_Add: {
                currentSym = ngosen::key::plus;
                break;
            }
            case ngosen::key::KP_Subtract: {
                currentSym = ngosen::key::minus;
                break;
            }
            case ngosen::key::KP_Divide: {
                currentSym = ngosen::key::slash;
                break;
            }
            case ngosen::key::KP_Multiply: {
                currentSym = ngosen::key::asterisk;
                break;
            }
            case ngosen::key::KP_Decimal: {
                currentSym = ngosen::key::period;
                break;
            }
            case ngosen::key::KP_Enter: {
                currentSym = ngosen::key::Return;
                break;
            }
            case ngosen::key::KP_Equal: {
                currentSym = ngosen::key::equal;
                break;
            }
            case ngosen::key::KP_Space: {
                currentSym = ngosen::key::space;
                break;
            }
            default: break;
        }
        return false;
    }

    // fcitx gives BackSpace, Return and Tab their control characters, which are not text to commit.
    bool TypingState::typesText(const ngosen::KeyPress& keyEvent, uint32_t currentSym) const {
        const std::string text = host_->keyText(currentSym);
        return !text.empty() && static_cast<unsigned char>(text[0]) >= 0x20 && text[0] != '\x7f' &&
            (keyEvent.states() & (ngosen::modifier::Ctrl | ngosen::modifier::Alt | ngosen::modifier::Super)) == 0U;
    }

    bool TypingState::typedBeforeCommitArrived(const ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (keyEvent.isRelease() || commitNotSeen_.empty())
            return false;
        // There the key reaches the app after the composition the commit ends.
        if (keepsOnlyCommits()) {
            commitNotSeen_.clear();
            return false;
        }
        // A report of our deletion can come after the commit, so only the committed text itself shows it arrived.
        if (!ngosen::appliesEarlyKeysFirst(host_->field()) || !typesText(keyEvent, currentSym) || typedBeforeCursor(commitNotSeen_)) {
            commitNotSeen_.clear();
            return false;
        }
        return true;
    }

    void TypingState::dropLetterForBackspace() {
        hasHistory_ = true;
        if (!oldPreBuffer_.empty() || lastWord_.empty() || bian() || !reopenLastWord())
            EngineProcessKeyEvent(bambooEngine_.handle(), ngosen::key::BackSpace, 0);
        ngosen::UniqueCPtr<char> preeditC(EnginePullPreedit(bambooEngine_.handle()));
        oldPreBuffer_ = (preeditC && (*preeditC.get() != 0)) ? preeditC.get() : "";
    }

    void TypingState::handleSenMode(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        // The field kept the old text, which the engine no longer knows.
        if (std::exchange(deletionFailed_, false) && bian()) {
            ResetEngine(bambooEngine_.handle());
            oldPreBuffer_.clear();
        }
        if (checkForwardSpecialKey(keyEvent, currentSym)) {
            keyEvent.passToApp();
            return;
        }
        if (keepShellKey(keyEvent, currentSym))
            return;
        if (vimOn() && vimState_ != VimState::Insert && readVimKey(keyEvent, currentSym))
            return;

        if (ngosen::key::isBackspace(currentSym) && engine_->options().backspaceRemovesTone && removeToneMark(keyEvent))
            return;

        if (ngosen::key::isBackspace(currentSym) || currentSym == ngosen::key::Return) {
            if (ngosen::key::isBackspace(currentSym)) {
                if (undoChangeInField(keyEvent) || restoreDroppedWord(keyEvent) || replaceKeysShownAsTyped(keyEvent) || reopenBianWord(keyEvent))
                    return;
                dropLetterForBackspace();
            } else {
                if (finishWordBeforeEnter(keyEvent))
                    return;
                hasHistory_ = false;
                EngineTypedOn(bambooEngine_.handle());
                ResetEngine(bambooEngine_.handle());
                oldPreBuffer_.clear();
            }
            keyEvent.passToApp();
            return;
        }

        std::string keyUtf8 = host_->keyText(currentSym);
        if (keyUtf8.empty()) {
            keyEvent.passToApp();
            return;
        }

        if (unseenPress_)
            takeLetterFieldOpenedWith(keyEvent);
        if (cellMove_)
            takeLetterCellShows();
        if (!leftFields_.empty())
            takeLetterTypedWhileAway();
        if (oldPreBuffer_.empty() && canSendBackspaces())
            reopenWordErasedBackTo(currentSym, keyEvent.states());
        openCutBianWord(currentSym);
        const bool startsWord = oldPreBuffer_.empty();
        if (ngosen::key::endsWord(currentSym))
            tellHowWordMayEnd(false, currentSym);
        if (startsWord && host_->field().surroundingText)
            dropSelectedGuesses(host_->surrounding());
        if (startsWord)
            noteTextBeforeWord(host_->surrounding());
        EngineSetMovesSlippedKeys(bambooEngine_.handle(), fieldShowsWordsBefore() ? 1 : 0);
        EngineSetSpaceSlipAtOnce(bambooEngine_.handle(), startsWord && canSendBackspaces() && movesSpaceSlipAtOnce() ? 1 : 0);
        bool processed = EngineProcessKeyEvent(bambooEngine_.handle(), currentSym, keyEvent.states()) != 0U;
        EngineSetMovesSlippedKeys(bambooEngine_.handle(), 0);
        EngineSetSpaceSlipAtOnce(bambooEngine_.handle(), 0);

        auto commitF = ngosen::UniqueCPtr<char>(EnginePullCommit(bambooEngine_.handle()));
        if (commitF && (*commitF.get() != 0)) {
            commitWord(keyEvent, currentSym, keyUtf8, commitF.get(), processed);
            return;
        }
        if (startsWord && processed && moveSpaceSlipAtOnce(keyEvent, false))
            return;
        if (startsWord && currentSym == keyEvent.sym())
            noteRetoneKey(currentSym, keyEvent.states(), keyUtf8);

        if (!processed) {
            ngosen::UniqueCPtr<char> preeditC(EnginePullPreedit(bambooEngine_.handle()));
            if (!preeditC || (*preeditC.get() == 0)) {
                hasHistory_ = false;
                EngineResetBetweenWords(bambooEngine_.handle());
                oldPreBuffer_.clear();
                keyEvent.passToApp();
            }
            return;
        }

        replaceFromPreedit(keyEvent, currentSym, keyUtf8);
    }

    // Keys shown as typed can compose once one goes (`dduoxwc` gives đưỡ), but the app deletes one character.
    bool TypingState::replaceKeysShownAsTyped(ngosen::KeyPress& keyEvent) {
        std::optional<std::string> edited;
        std::string                deletedPart;
        std::string                addedPart;
        if (!backspaceIntoKeysShownAsTyped(edited, deletedPart, addedPart))
            return false;
        if (edited) {
            is_deleting_.store(false, std::memory_order_release);
            keyEvent.accept();
            performReplacement(oldPreBuffer_, deletedPart, addedPart);
            oldPreBuffer_ = *edited;
            return true;
        }
        keyEvent.passToApp();
        return true;
    }

    bool TypingState::backspaceIntoKeysShownAsTyped(std::optional<std::string>& edited, std::string& deletedPart, std::string& addedPart) {
        const uintptr_t engine = bambooEngine_.handle();
        if (oldPreBuffer_.empty() || (EngineShownAsTyped(engine) == 0U && !bian()))
            return false;
        ngosen::UniqueCPtr<char> shown(EnginePullPreedit(engine));
        if (!shown || oldPreBuffer_ != shown.get())
            return false;
        std::string appText = oldPreBuffer_;
        ngosen::utf8::eraseLastCodepoint(appText);
        EngineProcessKeyEvent(engine, ngosen::key::BackSpace, 0);
        ngosen::UniqueCPtr<char> preeditC(EnginePullPreedit(engine));
        const std::string        preedit = (preeditC && (*preeditC.get() != 0)) ? preeditC.get() : "";
        hasHistory_                      = true;
        ngosen::utf8::compareAndSplitStrings(oldPreBuffer_, preedit, deletedPart, addedPart);
        if (preedit != appText && canSendBackspaces() && !keepsWordRaw(deletedPart)) {
            edited = preedit;
            return true;
        }
        // The field cannot take the edit, so the engine follows what the app shows.
        if (preedit != appText && bian()) {
            ResetEngine(engine);
            oldPreBuffer_.clear();
            return true;
        }
        if (preedit != appText)
            EngineRebuildFromText(engine, appText.c_str());
        oldPreBuffer_ = appText;
        return true;
    }

    bool TypingState::removeToneMark(ngosen::KeyPress& keyEvent) {
        const std::string untoned = withoutToneMark(oldPreBuffer_);
        if (bian() || untoned == oldPreBuffer_ || !canSendBackspaces() || cursorPastBlocksEdit())
            return false;

        std::string deletedPart;
        std::string addedPart;
        ngosen::utf8::compareAndSplitStrings(oldPreBuffer_, untoned, deletedPart, addedPart);
        EngineRebuildFromText(bambooEngine_.handle(), untoned.c_str());
        is_deleting_.store(false, std::memory_order_release);
        hasHistory_ = true;
        keyEvent.accept();
        performReplacement(oldPreBuffer_, deletedPart, addedPart);
        oldPreBuffer_ = untoned;
        return true;
    }

    // Plain ASCII letters are written the same in every charset, so the engine can rebuild them.
    static bool isPlainLetters(std::string committed) {
        ngosen::utf8::eraseLastCodepoint(committed);
        return std::all_of(committed.begin(), committed.end(), [](char c) { return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'); });
    }

    bool TypingState::rebuildable(const std::string& committed) const {
        // The engine rebuilds a word from Unicode, not from a legacy charset's encoding of it.
        return outputCharset() == "Unicode" || isPlainLetters(committed);
    }

    std::string TypingState::trailingWord(const std::string& text) {
        const std::u32string chars   = ngosen::utf8::decode(text);
        const auto           letters = static_cast<size_t>(std::find_if_not(chars.rbegin(), chars.rend(), isWordChar) - chars.rbegin());
        auto                 start   = text.cbegin();
        for (size_t i = letters; i < chars.size(); ++i)
            start = ngosen::utf8::nextChar(start, text.cend());
        return std::string(start, text.cend());
    }

    bool TypingState::reopenLastWord() {
        // The user may have clicked elsewhere; only an app that reports its text can tell us.
        if ((!typedBeforeCursor(lastWord_, true) && !typedBeforeHiddenSpace(lastWord_)) || !ngosen::utf8::validate(lastWord_)) {
            lastWord_.clear();
            return false;
        }
        ngosen::utf8::eraseLastCodepoint(lastWord_);
        const std::string word = trailingWord(lastWord_);
        if (word.empty())
            return false;
        lastWord_.clear();
        EngineReopenCommitted(bambooEngine_.handle(), word.c_str());
        return true;
    }

    void TypingState::notePressOrRelease(const ngosen::KeyPress& keyEvent) {
        const uint32_t sym = keyEvent.sym() < 0x80 ? static_cast<uint32_t>(std::tolower(static_cast<int>(keyEvent.sym()))) : keyEvent.sym();
        const auto     at  = std::find(pressedKeys_.begin(), pressedKeys_.end(), sym);
        if (!keyEvent.isRelease()) {
            if (at == pressedKeys_.end() && pressedKeys_.size() < 16)
                pressedKeys_.push_back(sym);
            if (unseenPress_ && keyCount_ == unseenPress_->second)
                keyAfterUnseen_ = std::make_pair(keyEvent.sym(), keyEvent.states());
            if (keyEvent.sym() == ngosen::key::Return || keyEvent.sym() == ngosen::key::KP_Enter)
                cellMove_ = std::make_pair(keyCount_ + 1, host_->surrounding().text());
        } else if (at != pressedKeys_.end()) {
            pressedKeys_.erase(at);
        } else if (sym >= 'a' && sym <= 'z' && (keyEvent.states() & (ngosen::modifier::Ctrl | ngosen::modifier::Alt | ngosen::modifier::Super)) == 0U) {
            if (takesStrayKey(keyEvent.sym()))
                return;
            // A shortcut such as Ctrl+F moves focus while held, and its letter never reached the new field.
            unseenPress_ = std::make_pair(keyEvent.sym(), keyCount_);
            keyAfterUnseen_.reset();
        }
    }

    void TypingState::takeLetterFieldOpenedWith(const ngosen::KeyPress& keyEvent) {
        if (bian()) {
            unseenPress_.reset();
            return;
        }
        const Field    field     = host_->field();
        const uint64_t keysSince = keyCount_ - unseenPress_->second;
        // AG Grid reports the letter only with the change the next key makes.
        const bool late = keysSince == 2 && keyAfterUnseen_ && !oldPreBuffer_.empty();
        if (keysSince > 2 || (keysSince == 1 && !oldPreBuffer_.empty()))
            unseenPress_.reset();
        if (!unseenPress_ || (keysSince != 1 && !late) || field.url || field.password)
            return;
        if (!field.surroundingText) {
            guessLetterFieldOpenedWith(keyEvent);
            return;
        }
        const Surrounding s = host_->surrounding();
        if (!s.isValid() || s.cursor() != s.anchor())
            return;
        const std::string before   = textBeforeCursor(s);
        const std::string afterKey = late ? oldPreBuffer_ : std::string();
        if (before.size() < 1 + afterKey.size())
            return;
        const size_t at = before.size() - 1 - afterKey.size();
        const bool   sameLetter =
            std::tolower(static_cast<unsigned char>(before[at])) == std::tolower(static_cast<int>(unseenPress_->first)) && before.compare(at + 1, std::string::npos, afterKey) == 0;
        // Bytes from 0x80 up belong to Vietnamese letters, so only ASCII that is not a letter or digit ends a word.
        const bool startsWord = at == 0 || (static_cast<unsigned char>(before[at - 1]) < 0x80 && !std::isalnum(static_cast<unsigned char>(before[at - 1])));
        // A sheet's cell editor holds only the letter; after Alt+Tab the field keeps its text around it.
        const bool emptyCell = at == 0 && s.text().find_first_not_of('\n', before.size()) == std::string::npos;
        if (!sameLetter || !startsWord || (late && !emptyCell))
            return;
        NGOSEN_INFO("Word starts with the letter whose key went to the app before the field: " + logged(before.substr(at, 1)));
        EngineRebuildFromText(bambooEngine_.handle(), before.substr(at, 1).c_str());
        if (late)
            EngineProcessKeyEvent(bambooEngine_.handle(), keyAfterUnseen_->first, keyAfterUnseen_->second);
        oldPreBuffer_ = before.substr(at);
        unseenPress_.reset();
    }

    // A page shortcut can also move focus with a letter (GitHub's s), so a letter we can't see in the field is
    // taken only when this key changes it.
    void TypingState::guessLetterFieldOpenedWith(const ngosen::KeyPress& keyEvent) {
        const std::string letter(1, static_cast<char>(unseenPress_->first));
        unseenPress_.reset();
        // A try on its own engine, so Đoán dấu never learns from it.
        CGoObject trial(newBambooEngine());
        setOption(trial.handle());
        EngineRebuildFromText(trial.handle(), letter.c_str());
        EngineProcessKeyEvent(trial.handle(), keyEvent.sym(), keyEvent.states());
        const auto shown  = ngosen::UniqueCPtr<char>(EnginePullPreedit(trial.handle()));
        const auto commit = ngosen::UniqueCPtr<char>(EnginePullCommit(trial.handle()));
        // A key that ends the word, such as Space expanding a macro named after the letter, changes nothing in it.
        if (!shown || (commit && *commit.get() != 0) || letter + host_->keyText(keyEvent.sym()) == shown.get())
            return;
        NGOSEN_INFO("Word starts with the letter whose key went to the app before the field, as this key changes it: " + logged(letter));
        EngineRebuildFromText(bambooEngine_.handle(), letter.c_str());
        oldPreBuffer_ = letter;
    }

    // An empty field would match any field holding one letter.
    bool TypingState::holdsOneMore(const LeftField& left, const Surrounding& s, const std::u32string& now) {
        const size_t at = left.cursor;
        return !left.text.empty() && at <= left.text.size() && at < now.size() && s.cursor() == at + 1 && now.compare(0, at, left.text, 0, at) == 0 &&
            now.compare(at + 1, std::u32string::npos, left.text, at) == 0;
    }

    // On GNOME with IBus every window shares one context, so each app keeps its own entry.
    void TypingState::rememberLeftField() {
        const Field       field = host_->field();
        const Surrounding s     = host_->surrounding();
        const auto        same  = [&](const LeftField& f) { return f.program == field.program; };
        // A focus bounce before any key would save the missed letter as if the field had held it.
        const std::u32string now = s.isValid() ? ngosen::utf8::decode(s.text()) : std::u32string();
        if (keyCount_ == keysAtFocusIn_ && std::any_of(leftFields_.begin(), leftFields_.end(), [&](const LeftField& f) { return holdsOneMore(f, s, now); }))
            return;
        leftFields_.erase(std::remove_if(leftFields_.begin(), leftFields_.end(), same), leftFields_.end());
        if (!s.isValid() || s.cursor() != s.anchor() || field.url || field.hidesText())
            return;
        if (leftFields_.size() >= 4)
            leftFields_.erase(leftFields_.begin());
        leftFields_.push_back({field.program, ngosen::utf8::decode(s.text()), s.cursor()});
    }

    // Firefox can get both the press and the release of the first key after Alt+Tab before focus-in. The
    // field then holds one letter more, at the cursor it had when it lost focus.
    void TypingState::takeLetterTypedWhileAway() {
        if (bian()) {
            leftFields_.clear();
            return;
        }
        const Field field = host_->field();
        const auto  was   = std::find_if(leftFields_.begin(), leftFields_.end(), [&](const LeftField& f) { return f.program == field.program; });
        // A key we saw while focus was away was not missed, though a late report may not show it yet.
        if (keyCount_ != keysAtFocusIn_ + 1 || keysAtFocusIn_ != keysAtFocusOut_ || was == leftFields_.end())
            return;
        const LeftField left = std::move(*was);
        leftFields_.erase(was);
        const Surrounding    s   = host_->surrounding();
        const std::u32string now = s.isValid() ? ngosen::utf8::decode(s.text()) : std::u32string();
        if (!holdsOneMore(left, s, now) || !oldPreBuffer_.empty() || field.url || field.password || s.cursor() != s.anchor())
            return;
        const size_t   at     = left.cursor;
        const char32_t letter = now[at];
        if (!((letter >= 'a' && letter <= 'z') || (letter >= 'A' && letter <= 'Z')) || (at > 0 && isWordChar(now[at - 1])))
            return;
        const std::string typed(1, static_cast<char>(letter));
        NGOSEN_INFO("Word starts with the letter typed before focus came back: " + logged(typed));
        EngineRebuildFromText(bambooEngine_.handle(), typed.c_str());
        oldPreBuffer_ = typed;
    }

    // Firefox on KDE can hide both the press and the release of the key that opens the next cell: that cell
    // then holds just the letter, in place of what the last one showed. Only after Enter, since arrows and
    // Tab also recall history or complete words in place.
    void TypingState::takeLetterCellShows() {
        const auto move = std::move(cellMove_);
        cellMove_.reset();
        if (bian())
            return;
        const Field field = host_->field();
        if (keyCount_ != move->first + 1 || !oldPreBuffer_.empty() || field.url || field.password)
            return;
        const Surrounding s = host_->surrounding();
        if (!s.isValid() || s.cursor() != s.anchor() || s.text() == move->second)
            return;
        const std::string before = textBeforeCursor(s);
        const char        letter = before.size() == 1 ? static_cast<char>(std::tolower(static_cast<unsigned char>(before[0]))) : '\0';
        if (letter < 'a' || letter > 'z' || s.text().find_first_not_of('\n', 1) != std::string::npos)
            return;
        NGOSEN_INFO("Word starts with the letter the new cell shows: " + logged(before));
        EngineRebuildFromText(bambooEngine_.handle(), before.c_str());
        oldPreBuffer_ = before;
    }

    // Bytes in the last chars characters of text, or npos when it has fewer.
    static size_t bytesOfLastChars(const std::string& text, size_t chars) {
        const size_t length = ngosen::utf8::length(text);
        if (length < chars)
            return std::string::npos;
        auto start = text.begin();
        for (size_t i = 0; i < length - chars; ++i)
            start = ngosen::utf8::nextChar(start, text.end());
        return static_cast<size_t>(text.end() - start);
    }

    bool TypingState::reopenWordInPreedit(ngosen::KeyPress& keyEvent) {
        std::string committed = std::move(lastWord_);
        std::string dropped   = std::move(droppedWord_);
        lastWord_.clear();
        if (bian())
            return false;
        droppedWord_.clear();
        // Taking the word back deletes text, so the app must show it right before the cursor with nothing
        // selected. A late report is fine: a click resets the field, which forgets the word.
        const Surrounding s = host_->surrounding();
        // Some fields report nothing after a commit until the next key, so their last report predates the word.
        const bool reportedSinceCommit = !(s == lastWordReport_);
        if (committed.empty() || !s.isValid() || s.text().empty() || s.cursor() != s.anchor() || !ngosen::utf8::validate(committed) ||
            (reportedSinceCommit && !endsBeforeCursor(s, committed, false)))
            return false;
        const std::string typed = committed;
        // Space split or shortened the word, so all of it goes back to what was typed.
        auto length = static_cast<int>(ngosen::utf8::length(committed));
        ngosen::utf8::eraseLastCodepoint(committed);
        // A field that reported while the word was in the preedit, and holds it, counted the preedit as text
        // (LibreOffice), so the deletion would be applied to a copy that lacks the space and has the cursor before it.
        const bool copyHoldsWord = !reportedSinceCommit && !(s == wordStartReport_) && endsBeforeCursor(s, committed, false);
        if (copyHoldsWord)
            return false;
        const std::string word = dropped.empty() ? trailingWord(committed) : dropped;
        if (word.empty())
            return false;
        if (dropped.empty())
            length = static_cast<int>(ngosen::utf8::length(word)) + 1;
        // GNOME Shell turns the deletion into bytes on the copy it was last sent, which may predate the word.
        // Firefox holds a space at the end as U+00A0 in the field as well as in its reports.
        const std::string reported = textBeforeCursor(s);
        std::string       inField  = typed;
        if (isEndsWith(reported, "\u00a0") && isEndsWith(inField, " "))
            inField.replace(inField.size() - 1, 1, "\u00a0");
        if (!reportedSinceCommit && ngosen::keepsLastEditPerTurn(host_->field()) &&
            bytesOfLastChars(reported, static_cast<size_t>(length)) != bytesOfLastChars(inField, static_cast<size_t>(length)))
            return false;
        keyEvent.accept();
        deleteBeforeCursor(length);
        showReopenedWord(word);
        return true;
    }

    void TypingState::showReopenedWord(const std::string& word) {
        EngineReopenCommitted(bambooEngine_.handle(), word.c_str());
        ngosen::UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
        host_->showPreedit(preedit ? preedit.get() : "", false);
        host_->refreshPreedit();
    }

    void TypingState::commitWord(ngosen::KeyPress& keyEvent, uint32_t currentSym, const std::string& keyUtf8, const std::string& engineCommit, bool engineTook) {
        const auto               guess     = takeGuess(engineCommit, oldPreBuffer_, fieldAfterEdits(), currentSym);
        const std::string        shownNext = shownAfterCommit();
        const std::string        commitStr = spelledAtWordEnd(guess ? guess->text : engineCommit) + shownNext;
        const std::string        inField   = (guess ? spelledAtWordEnd(guess->before) : "") + oldPreBuffer_;
        ngosen::UniqueCPtr<char> dropped(EnginePullDroppedWord(bambooEngine_.handle()));
        std::string              deletedPart;
        std::string              addedPart;
        ngosen::utf8::compareAndSplitStrings(inField, commitStr, deletedPart, addedPart);
        std::optional<std::string> textBefore;
        if (const Surrounding s = host_->surrounding(); endsBeforeCursor(s, inField, false)) {
            textBefore = textBeforeCursor(s);
            textBefore->resize(textBefore->size() - inField.size());
        }

        if (!deletedPart.empty() && keepsWordRaw(deletedPart)) {
            if (guess)
                dropGuessRun();
            // This key ends the word, so the next one starts afresh, and the field never showed the word to reopen.
            rawWord_ = false;
            lastWord_.clear();
            droppedWord_.clear();
            keyEvent.passToApp();
            return;
        }
        if (!deletedPart.empty()) {
            performReplacement(inField, deletedPart, addedPart);
            keyEvent.accept();
        } else {
            bool wasAutoCapitalized = (currentSym != keyEvent.sym());
            if (!addedPart.empty() && (keyUtf8 != addedPart || wasAutoCapitalized)) {
                // The key is accepted, so the commit carries its text (#178).
                commit(addedPart);
                NGOSEN_INFO("Commit: " + logged(addedPart));
                keyEvent.accept();
            } else if (addedPart.empty() && engineTook) {
                // A second bracket ends `la]` as it shows, so the app must not type it.
                keyEvent.accept();
            } else {
                keyEvent.passToApp();
            }
        }

        hasHistory_ = false;
        // The word is in the field; the run Đoán dấu guesses goes on.
        EngineEndWord(bambooEngine_.handle());
        oldPreBuffer_ = shownNext;
        // Undoing the last word alone would take the changed earlier words with it.
        rememberWord(guess && !guess->before.empty() ? "" : commitStr, dropped.get());
        textBeforeWord_ = std::move(textBefore);
    }

    void TypingState::rememberWord(const std::string& committed, const char* dropped) {
        if (!symbolRun_.empty() && !host_->field().hidesText())
            symbolRunShown_ += committed;
        lastWord_    = rebuildable(committed) ? committed : std::string();
        droppedWord_ = !lastWord_.empty() && dropped != nullptr ? dropped : "";
        textBeforeWord_.reset();
        lastWordAtUs_   = ngosen::monotonicUs();
        lastWordReport_ = host_->surrounding();
    }

    // GNOME Shell deletes on the copy it was last sent, so Backspace can reopen the word only once the
    // field has reported it. GTK reports when a commit arrives, and an empty one changes nothing.
    void TypingState::askReportForReopen() {
        if (lastWord_.empty() || !host_->field().surroundingText || !lastWordReport_.isValid() || !ngosen::keepsLastEditPerTurn(host_->field()) || keepsOnlyCommits())
            return;
        // mutter keeps one commit per turn, so asking before the word has come out could replace it.
        replaceTimer(reopenAsk_, host_->startTimer(ngosen::monotonicUs() + EditOutWaitUs, 1000, [this](ngosen::Timer&) {
            const ngosen::UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
            // An edit still on its way could share the turn and lose its commit to this one.
            const bool editOpen = editInFlight() || (!reportSinceEdit_ && ngosen::monotonicUs() < editSentAtUs_ + EditOutWaitUs);
            if (lastWord_.empty() || !host_->hasFocus() || !(host_->surrounding() == lastWordReport_) || (preedit && *preedit.get() != 0) || editOpen)
                return false;
            sendOwnCommit("");
            NGOSEN_INFO("Ask the app for a report");
            return false;
        }));
    }

    void TypingState::noteTextBeforeWord(const Surrounding& s) {
        if (!s.isValid() || host_->field().hidesText())
            return;
        // The last word is enough; the engine skips a letter cut in two.
        constexpr size_t EnoughBytes = 64;
        // The word replaces a selection, whichever way it was made.
        const unsigned int start  = std::min(s.cursor(), s.anchor());
        const std::string  before = textBeforeCursor(Surrounding(s.text(), start, start));
        EngineNoteTextBefore(bambooEngine_.handle(), before.substr(before.size() - std::min(before.size(), EnoughBytes)).c_str());
    }

    // On a command line or in an address bar a dot or a colon goes on a file name or an address.
    bool TypingState::dotJoinsWords() const {
        return isCommandLine() || inEditorTerminal() || inAddressBar();
    }

    void TypingState::tellHowWordMayEnd(bool inPreedit, uint32_t sym) {
        EngineSetDropKeptTail(bambooEngine_.handle(), mayFixKeptWord(inPreedit, sym) ? 1 : 0);
        EngineSetDotJoinsWords(bambooEngine_.handle(), dotJoinsWords() ? 1 : 0);
    }

    bool TypingState::mayFixKeptWord(bool inPreedit, uint32_t sym) const {
        if (outputCharset() != "Unicode" || host_->field().password)
            return false;
        const bool space = sym == ngosen::key::space;
        if (!space && dotJoinsWords())
            return false;
        if (!inPreedit)
            return canSendBackspaces();
        // Backspace finds a word Space fixed through the surrounding text; punctuation gives none back.
        if (!space)
            return true;
        const Surrounding s = host_->surrounding();
        return s.isValid() && s.cursor() == s.anchor();
    }

    // The fix and the Enter after it reach the app in separate steps: not where the app can take the Enter before
    // the commit, nor in a field that bounced focus during an edit, as it may bounce again before the Enter.
    bool TypingState::mayFixKeptWordBeforeEnter() const {
        return mayFixKeptWord(false, ngosen::key::Return) && !ngosen::keyOvertakesCommit(host_->field()) && fieldBounces_ == 0;
    }

    // Backspace right after Space split a word, dropped keys after it or expanded a chat abbreviation
    // brings back what was typed.
    bool TypingState::restoreDroppedWord(ngosen::KeyPress& keyEvent) {
        std::string deletedPart;
        std::string addedPart;
        // A slow app may not show the fix yet; it still applies the edits in the order sent. Later, the
        // typed word before the cursor is other text: the page's, or where a click put the cursor.
        constexpr uint64_t FixShownUs = 250000;
        const uint64_t     now        = ngosen::monotonicUs();
        // An edit that waited for the page went out later; a click since then changes the report.
        const bool waitedEdit  = now - editSentAtUs_ < FixShownUs && editSentOnReport_.isValid() && host_->surrounding() == editSentOnReport_;
        const bool notShownYet = !droppedWord_.empty() && (now - lastWordAtUs_ < FixShownUs || waitedEdit) && typedBeforeCursor(droppedWord_, true);
        // One commit brought the changed letters and the space, so a report with those letters alone hides the
        // space. When only letters were dropped, it may be Calc, which has Writer's name, before that commit.
        const std::string fixed       = lastWord_.substr(0, lastWord_.find_last_not_of(' ') + 1);
        const bool        spaceHidden = !droppedWord_.empty() && !isStartsWith(droppedWord_, fixed) && typedBeforeHiddenSpace(lastWord_);
        const bool        inPlace     = typedBeforeCursor(lastWord_, true) || spaceHidden || notShownYet;
        const std::string restored    = inPlace ? undoSpaceFix(deletedPart, addedPart) : std::string();
        if (restored.empty()) {
            droppedWord_.clear();
            return false;
        }
        if (spaceHidden && isEndsWith(deletedPart, " "))
            deletedPart.pop_back();
        is_deleting_.store(false, std::memory_order_release);
        keyEvent.accept();
        performReplacement(oldPreBuffer_, deletedPart, addedPart);
        oldPreBuffer_ = restored;
        return true;
    }

    std::string TypingState::undoSpaceFix(std::string& deletedPart, std::string& addedPart) {
        std::string dropped = std::move(droppedWord_);
        droppedWord_.clear();
        if (dropped.empty() || lastWord_.empty() || !oldPreBuffer_.empty() || !canSendBackspaces())
            return {};
        ngosen::utf8::compareAndSplitStrings(lastWord_, dropped, deletedPart, addedPart);
        lastWord_.clear();
        EngineReopenCommitted(bambooEngine_.handle(), dropped.c_str());
        hasHistory_ = true;
        return dropped;
    }

    // Firefox stops declaring its text after a deletion through it until it reports the edit; Calc does so
    // during every key. A report of our edit still due tells Firefox apart, but only for a moment, since a
    // check can stay open long enough for a click into another cell.
    bool TypingState::fieldLostWord() const {
        constexpr uint64_t OwnEditReportUs = 250000;
        const bool         reportDue       = surrCheck_ && monotonicUs() - surrCheck_->sentAtUs < OwnEditReportUs;
        const Surrounding  s               = host_->surrounding();
        return hasLastSurrounding_ && !lastSurroundingText_.empty() && !reportDue && (!s.isValid() || s.text().empty());
    }

    // The copy shows the word as it stood before this key, so it is keeping up with the app.
    bool TypingState::copyEndsWith(const std::string& word, const std::string& key) const {
        const Surrounding s = host_->surrounding();
        if (!s.isValid() || !isEndsWith(word, key))
            return false;
        return isEndsWith(textBeforeCursor(s), word.substr(0, word.size() - key.size()));
    }

    void TypingState::replaceFromPreedit(ngosen::KeyPress& keyEvent, uint32_t currentSym, const std::string& keyUtf8) {
        hasHistory_ = true;
        realtextLen.fetch_add(1, std::memory_order_acq_rel);

        ngosen::UniqueCPtr<char> preeditC(EnginePullPreedit(bambooEngine_.handle()));
        std::string              preeditStr = (preeditC && (*preeditC.get() != 0)) ? preeditC.get() : "";

        std::string              deletedPart;
        std::string              addedPart;

        // Keeping the word sends no edit whose check would show that the key went to another cell.
        if (live_key_ && EngineKeptAtLastKey(bambooEngine_.handle()) && fieldLostWord()) {
            NGOSEN_INFO("Field no longer shows the word, starting a new word");
            ResetEngine(bambooEngine_.handle());
            EngineProcessKeyEvent(bambooEngine_.handle(), live_key_->sym, live_key_->state);
            preeditC.reset(EnginePullPreedit(bambooEngine_.handle()));
            preeditStr = (preeditC && (*preeditC.get() != 0)) ? preeditC.get() : "";
            oldPreBuffer_.clear();
        }

        if (ngosen::utf8::compareAndSplitStrings(oldPreBuffer_, preeditStr, deletedPart, addedPart) != 0) {
            // The engine took the key and the word shows the same: `is` at its second s.
            if (deletedPart.empty() && addedPart.empty() && !keyUtf8.empty()) {
                keyEvent.accept();
                return;
            }
            if (deletedPart.empty()) {
                bool isCommit           = false;
                bool wasAutoCapitalized = (currentSym != keyEvent.sym());
                if (!addedPart.empty()) {
                    oldPreBuffer_ = preeditStr;
                    if (wasAutoCapitalized || addedPart != keyUtf8) {
                        commit(addedPart);
                        NGOSEN_INFO("Commit: " + logged(addedPart));
                        keyEvent.accept();
                        isCommit = true;
                    }
                }
                if (!isCommit) {
                    passed_key_   = live_key_;
                    passedLetter_ = PassedLetter{.text = keyUtf8, .key = keyCount_, .pressedUs = monotonicUs(), .freshAtPress = copyEndsWith(preeditStr, keyUtf8)};
                    keyEvent.passToApp();
                }
            } else {
                if (std::string shown; wordMissesPassedLetter(shown)) {
                    NGOSEN_INFO("Key never shown" + loggedField(host_->field()) + ", editing the word the field shows");
                    engine_->recorder().add("unshown", passedLetter_->text);
                    oldPreBuffer_ = shown;
                    ngosen::utf8::compareAndSplitStrings(oldPreBuffer_, preeditStr, deletedPart, addedPart);
                    if (deletedPart.empty()) {
                        keyEvent.accept();
                        commit(addedPart);
                        oldPreBuffer_ = preeditStr;
                        return;
                    }
                }
                if (keepsWordRaw(deletedPart)) {
                    passed_key_ = live_key_;
                    keyEvent.passToApp();
                    return;
                }
                if (!canSendBackspaces()) {
                    NGOSEN_ERROR("Cannot send backspaces here, commit rawkey");
                    std::string rawKey = keyEvent.name();
                    if (!rawKey.empty()) {
                        commit(rawKey);
                    }
                    return;
                }

                if (is_deleting_.load()) {
                    is_deleting_.store(false, std::memory_order_release);
                }

                keyEvent.accept();
                performReplacement(oldPreBuffer_, deletedPart, addedPart);
                oldPreBuffer_ = preeditStr;
            }
        }
    }

    void TypingState::recordKey(const ngosen::KeyPress& keyEvent) {
        static const char* const modeNames[] = {"Off", "Sen", "Preedit"};
        const auto               f           = host_->field();
        const std::string        program     = f.reportedProgram.empty() ? f.program : f.program + " (" + f.reportedProgram + ")";
        std::string field = "frontend=" + f.frontend + " program=" + program + " surrounding=" + (f.surroundingText ? "1" : "0") + " preedit=" + (f.preedit ? "1" : "0") +
            (f.sendsNoKeys ? " sendsNoKeys=1" : "") + (f.newerKeysOnly ? " newerKeysOnly=1" : "") + (f.preeditFallback ? " preeditFallback=1" : "") +
            (f.password ? " password=1" : "") + (f.sensitive ? " sensitive=1" : "") + (f.terminal ? " terminal=1" : "") + (f.url ? " url=1" : "") +
            " mode=" + modeNames[static_cast<int>(mode())];
        auto& recorder = engine_->recorder();
        recorder.addField(field);
        if (f.hidesText()) {
            recorder.add("key", "hidden");
            return;
        }
        char sym[16];
        std::snprintf(sym, sizeof(sym), "0x%04x", keyEvent.sym());
        std::string detail = std::string(keyEvent.isRelease() ? "up " : "down ") + sym;
        if (const auto text = host_->keyText(keyEvent.sym()); !text.empty() && text != " ")
            detail += " " + text;
        if (keyEvent.states() != 0)
            detail += " states=" + std::to_string(keyEvent.states());
        if (g_mouse_clicked.load(std::memory_order_acquire))
            detail += " after-click";
        recorder.add("key", detail);
    }

    void TypingState::keyEvent(ngosen::KeyPress& keyEvent) {
        // A press reaches the app after anything sent before it; a release types nothing.
        if (!keyEvent.isRelease() && !keepsOnlyCommits())
            flushComposedCommit();
        if (!keyEvent.isRelease() && !isOwnBackspace(keyEvent.sym()))
            beforeBianKey(keyEvent);
        // The app got the Backspace before this key, so the change goes ahead of it.
        if (!keyEvent.isRelease() && !keyEvent.isModifier())
            finishLateReopen();
        if (!keyEvent.isRelease() && !keyEvent.isModifier() && !isOwnBackspace(keyEvent.sym()))
            lockedWord_.reset();
        if (!keyEvent.isModifier())
            notePressOrRelease(keyEvent);
        if (ngosen::key::isBackspace(keyEvent.sym())) {
            // With Ctrl down ours would erase whole words.
            if (keyEvent.isRelease() && !keyEvent.hasModifier())
                sendHeldBackspaces();
            else
                giveUpHeldBackspaces();
        } else if (!keyEvent.isRelease() && !keyEvent.isModifier() && !typesText(keyEvent, keyEvent.sym())) {
            // GNOME Shell would play a shortcut kept back without its modifiers.
            giveUpHeldBackspaces();
        }
        if (keyEvent.isRelease() && passedLetter_ && passedLetter_->key == keyCount_ && host_->keyText(keyEvent.sym()) == passedLetter_->text)
            passedLetter_->released = true;
        // Counted first, so a replacement this key starts does not count it as a later key.
        if (!keyEvent.isRelease() && !keyEvent.isModifier()) {
            ++keyCount_;
            if (!typesText(keyEvent, keyEvent.sym()) && !isOwnBackspace(keyEvent.sym()))
                caretKeyAtUs_ = ngosen::monotonicUs();
            fieldAtKeptReset_.reset();
            if (ngosen::key::isBackspace(keyEvent.sym()))
                closeCheckBeforeOtherEdit();
            if (oldPreBuffer_.empty()) {
                backspaceInWord_ = false;
                backspaceUnshownAt_.reset();
                wordStates_.clear();
                wordStatesKept_    = true;
                reportedWordState_ = -1;
            }
            startEchoTimer(keyEvent);
        }
        const bool        typedKey      = !keyEvent.isRelease() && !keyEvent.isModifier();
        const std::string wordBefore    = typedKey ? openWord() : std::string();
        const uint64_t    commitsBefore = commitCount_;
        const bool        userKey       = typedKey && !isOwnBackspace(keyEvent.sym());
        if (userKey && (!followsRecentText() || wordBefore != recentOpenWord_ || ngosen::monotonicUs() - recentTextAtUs_ > RecentTextUs))
            keepRecentWordStart();
        // The app may erase or type this key amid the letters being replaced, so it no longer shows the word as we know it.
        if (userKey && editInFlight())
            recentWordUnsure_ = true;
        keySentBack_ = false;
        if (userKey)
            noteTerminalKey(keyEvent);
        if (typedKey)
            fixStrayBeforeKey();
        const Surrounding beforeBackspace = typedKey && ngosen::key::isBackspace(keyEvent.sym()) ? host_->surrounding() : Surrounding();
        const bool        sendingBefore   = longCommitWait_;
        handleKey(keyEvent);
        if (typedKey && !keyEvent.accepted())
            sentSteps_.clear();
        // The app would take a key that goes on ahead of the rest of the text.
        if (!sendingBefore && longCommitWait_ && !keyEvent.accepted() && !keyEvent.isRelease() && !keyEvent.isModifier())
            holdKeyForLongCommit(keyEvent, keyEvent.sym(), true);
        if (userKey && !keySentBack_)
            noteRecentText(keyEvent, wordBefore);
        if (typedKey)
            noteBackspaceRun(keyEvent, beforeBackspace);
        if (std::exchange(retypeAtRelease_, false))
            retypeStrayKey();
        if (typedKey)
            notePassedLetter(keyEvent, commitsBefore);
        if (typedKey)
            scheduleSlipSearch();
        if (typedKey && !isOwnBackspace(keyEvent.sym()))
            noteBianKey(keyEvent);
        if (!keyEvent.isRelease() && !keyEvent.isModifier()) {
            keySinceReport_ = true;
            clickBeforeKey_ = false;
            // A backspace that leaves no word being typed can end right after an older word.
            backspaceBeforeKey_ = ngosen::key::isBackspace(keyEvent.sym()) && oldPreBuffer_.empty();
            // A held Backspace is counted when it replays, after the keys typed before it.
            const bool held = keyEvent.accepted() && !buffered_keys_.empty() && ngosen::key::isBackspace(buffered_keys_.back().sym);
            // One that gave back the last word as typed is an edit of ours, which the copy will show.
            const bool gaveBack = keyEvent.accepted() && wordBefore.empty();
            if (ngosen::key::isBackspace(keyEvent.sym()) && !oldPreBuffer_.empty() && !held && !gaveBack) {
                backspaceInWord_ = true;
                // Only a Backspace the app runs itself can be missing from its copy.
                if (!keyEvent.accepted())
                    noteBackspaceUnshown(wordBefore);
            }
            if (!oldPreBuffer_.empty())
                wordStates_.push_back(oldPreBuffer_);
            reportAtKey_ = host_->surrounding();
        }
        // A report with the cursor at the end of the text tells how long the text is.
        const ngosen::Surrounding s = host_->surrounding();
        if (ngosen::utf8::length(s.text()) == s.cursor())
            realtextLen.store(s.cursor(), std::memory_order_release);
        keepKeyBehindCommit(keyEvent);
    }

    // Commits stay in order among themselves, so the key goes as the text it types.
    void TypingState::keepKeyBehindCommit(ngosen::KeyPress& keyEvent) {
        if (keyEvent.accepted() || keyEvent.isRelease() || keyEvent.isModifier() || keyEvent.hasModifier() || !host_->commitOnItsWay())
            return;
        const uint32_t sym  = keyEvent.sym();
        std::string    text = host_->keyText(sym);
        if (ngosen::key::isBackspace(sym))
            text = "\x7f";
        else if (ngosen::key::isEnter(sym))
            text = "\r";
        // A bare ESC character could join the next key into an Alt shortcut, and the text of Delete is Backspace's DEL.
        if (text.empty() || sym == ngosen::key::Escape || sym == ngosen::key::Delete)
            return;
        keyEvent.accept();
        sendOwnCommit(text);
    }

    // The slip search Space makes after a word the table does not know runs while no key comes, a
    // slice at a time, so that Space finds it done.
    void TypingState::scheduleSlipSearch() {
        constexpr uint64_t IdleUs  = 30000;
        constexpr uint32_t SliceUs = 2000;
        constexpr uint64_t GapUs   = 1000;
        if (!bambooEngine_)
            return;
        slip_search_timer_ = host_->startTimer(ngosen::monotonicUs() + IdleUs, 0, [this](ngosen::Timer& timer) {
            // The engine learns a field turned private only at the next key.
            if (!bambooEngine_ || host_->field().hidesText() || hiddenInput_ || EnginePrepareSlips(bambooEngine_.handle(), SliceUs) != 0U)
                return false;
            timer.rearm(ngosen::monotonicUs() + GapUs);
            return true;
        });
    }

    ngosen::Mode TypingState::mode() const {
        return preeditWord_ && realMode == ngosen::Mode::Sen ? ngosen::Mode::Preedit : realMode.load();
    }

    void TypingState::chooseWordMode(const ngosen::KeyPress& keyEvent) {
        if (realMode != ngosen::Mode::Sen || !bambooEngine_ || keyEvent.isRelease() || keyEvent.isModifier() || is_deleting_.load())
            return;
        const Field field       = host_->field();
        const bool  sendsNoKeys = field.sendsNoKeys;
        // BiAn changes letters on most words, so a field nothing can delete in would keep half of each.
        const bool keepsHalves = bian() && field.preedit && !canSendBackspaces();
        if (!preeditWord_ && !sendsNoKeys && !field.preeditFallback && !keepsHalves)
            return;
        // Switching inside a word would leave its first letters on the other side. A click or reset
        // ends the word before this key is handled.
        if (!needEngineReset.load() && !g_mouse_clicked.load(std::memory_order_acquire)) {
            ngosen::UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
            if (!oldPreBuffer_.empty() || (preedit && *preedit.get() != 0))
                return;
        }
        std::string why;
        bool        toPreedit = keepsHalves || (sendsNoKeys && !canSendBackspaces());
        if (!toPreedit && field.preeditFallback && deletesOnlyThroughSurrounding()) {
            const auto fails = wordStartFails();
            toPreedit        = !fails.empty();
            why              = joined(fails);
        }
        if (toPreedit == preeditWord_)
            return;
        if (!toPreedit)
            NGOSEN_INFO("Type the word in the field");
        else if (why.empty())
            NGOSEN_INFO("Nothing can delete here, type the word in the preedit");
        else
            NGOSEN_INFO("Type the word in the preedit: " + why);
        // The field line then shows mode=Preedit while the user picked Sen.
        wordModeNote_ = !toPreedit ? "field" : "preedit: " + (why.empty() ? std::string("nothing can delete here") : why);
        preeditWord_  = toPreedit;
        ResetEngine(bambooEngine_.handle());
        hasHistory_ = false;
    }

    void TypingState::handleKey(ngosen::KeyPress& keyEvent) {
        chooseWordMode(keyEvent);
        recordKey(keyEvent);
        if (!wordModeNote_.empty())
            engine_->recorder().add("word", std::exchange(wordModeNote_, {}));
        const bool pressedAgain = waitsForHeldKeyRelease(keyEvent);
        if (heldKeyIs(keyEvent.sym())) {
            const bool heldRelease = keyEvent.isRelease() && held_enter_release_;
            held_enter_release_    = false;
            if (heldRelease) {
                keyEvent.accept();
                noteBufferedRelease(keyEvent.sym());
                if (ngosen::monotonicUs() >= held_enter_due_us_)
                    sendHeldEnter();
                return;
            }
        }
        if (keyEvent.isRelease())
            noteBufferedRelease(keyEvent.sym());
        else if (pressedAgain)
            held_enter_release_ = true;
        else
            sendHeldEnter();
        if (!keyEvent.isRelease() && !keyEvent.isModifier() && !queuesBehindHeldKey(keyEvent, keyEvent.sym()))
            finishEnterShownWait();
        if (!keyEvent.isRelease() && !keyEvent.isModifier()) {
            dropRetoneKey();
            // Taken on every key, so only the key right after the selection can use it.
            selectedBeforeKey_ = host_->takeSelection();
        }
        if (!bambooEngine_ || (retype_ && handleRetypeKey(keyEvent)) || skipsKey(keyEvent))
            return;
        if (longCommitWait_) {
            if (!keyEvent.isRelease() && !keyEvent.isModifier())
                holdKeyForLongCommit(keyEvent, trackCapitalization(keyEvent), false);
            return;
        }
        settleBeforeKey();
        if (!keyEvent.isRelease() && !keyEvent.isModifier()) {
            syncOwnTyping();
            syncDiacritics();
            syncShorthand();
            syncMacros();
        }
        if (!keyEvent.isRelease() && !keyEvent.isModifier() && oldPreBuffer_.empty())
            noteTailAtWordStart();
        const uint32_t currentSym = trackCapitalization(keyEvent);
        // Only plain backspaces typed after a finished commit may reopen the word; anything else changes the text after it.
        // Backspaces we press through XTEST come back here while we delete; they belong to the commit.
        const bool deleting     = is_deleting_.load(std::memory_order_acquire);
        const bool ownBackspace = isOwnBackspace(currentSym);
        // A key typed during the swap ends the word when it replays.
        if (!keyEvent.isRelease() && !keyEvent.isModifier() && !deleting)
            lockedWord_.reset();
        const std::string wordBefore    = lastWord_;
        const bool        changedBefore = changedEarlierWords_;
        const size_t      queuedBefore  = buffered_keys_.size();
        if (!ngosen::key::isBackspace(currentSym) || keyEvent.hasModifier() || (deleting && !ownBackspace)) {
            lastWord_.clear();
            changedEarlierWords_ = false;
        }
        if (holdKeyBehindHeldKey(keyEvent, currentSym) || handleKeyDuringReplacement(keyEvent, currentSym)) {
            // A key that waits ends the word only when it replays, after a Backspace that may wait before it.
            if (buffered_keys_.size() == queuedBefore + 1 && !keyEvent.isRelease() && buffered_keys_.back().sym == currentSym) {
                lastWord_            = wordBefore;
                changedEarlierWords_ = changedBefore;
            }
            return;
        }
        if (passesKeyWhileCursorPast(keyEvent, currentSym))
            return;
        if (keepProgramKey(keyEvent, currentSym))
            return;
        if (handleLatexKey(keyEvent, currentSym) || handleSymbolMacro(keyEvent, currentSym))
            return;
        // Before the doubled keys, so -- stays as typed in a path.
        // The shell line still sees the key, so /usr/bin/vim starts Vim mode.
        if ((realMode == ngosen::Mode::Sen || realMode == ngosen::Mode::Preedit) && handleRawWordKey(keyEvent, currentSym)) {
            noteShellKey(keyEvent, currentSym);
            return;
        }
        if (handleDoubledKey(keyEvent, currentSym))
            return;

        // Vietnamese typed since then, so the English noted is no longer right before the cursor.
        if (mode() != ngosen::Mode::Off)
            forgetKeysWhileOff();
        syncEngineCharset();
        switch (mode()) {
            case ngosen::Mode::Sen: {
                if (typesRaw(keyEvent, currentSym))
                    break;
                const bool beforeCommit = typedBeforeCommitArrived(keyEvent, currentSym);
                live_key_               = KeyEntry{.sym = currentSym, .state = keyEvent.states()};
                passed_key_.reset();
                handleSenMode(keyEvent, currentSym);
                live_key_.reset();
                // Firefox applies a key it let through ahead of a commit it already has; a commit keeps the order.
                if (beforeCommit && !keyEvent.accepted()) {
                    keyEvent.accept();
                    passed_key_.reset();
                    commit(host_->keyText(currentSym));
                }
                break;
            }
            case ngosen::Mode::Preedit: {
                handlePreeditMode(keyEvent, currentSym);
                break;
            }
            default: {
                noteKeyWhileOff(keyEvent);
                if (expandsMacrosWhileOff())
                    handleOffModeMacro(keyEvent, currentSym);
                break;
            }
        }
        if (mode() == ngosen::Mode::Sen || mode() == ngosen::Mode::Preedit)
            noteShellKey(keyEvent, currentSym);
    }

    bool TypingState::skipsKey(ngosen::KeyPress& keyEvent) {
        if (overtype_.pending && overtype_.viaXTest && keyEvent.sym() == ngosen::key::Shift_R) {
            keyEvent.passToApp();
            if (keyEvent.isRelease() && !overtype_.shiftReleased && overtype_.timer) {
                overtype_.shiftReleased = true;
                overtype_.releasedAt    = ngosen::monotonicUs();
                overtype_.timer->rearm(overtype_.releasedAt + XTestSelectSettleUs);
            }
            return true;
        }
        if (keyEvent.isModifier()) {
            handleModifierTap(keyEvent);
            // A tap of the lock key decides how the word is committed; a key held with it still commits the word first.
            if (mode() != ngosen::Mode::Preedit || keyEvent.isBareShift() || isLockWordModifier(keyEvent.sym()))
                return true;
        } else {
            cancelModifierTap();
            if (mode() == ngosen::Mode::Preedit && ngosen::key::isLockOrAltGr(keyEvent.sym()))
                return true;
        }
        if (keyEvent.isRelease())
            return true;
        const uint64_t lastPressAtUs = lastInputAtUs_;
        lastInputAtUs_               = ngosen::monotonicUs();
        // A page can take focus so soon after Enter in the address bar that it looks like a bounce.
        if (const bool url = host_->field().url; std::exchange(typedInUrl_, url) != url) {
            fieldBounces_  = 0;
            redrawBounces_ = 0;
        }
        // The doubt was about a word that has ended since.
        if (oldPreBuffer_.empty())
            checkWordAfterBounce_ = wordAwaitsStray_ = false;
        if (wordAwaitsStray_ && !strayLetter_ && !editInFlight()) {
            NGOSEN_INFO("A letter the page took can no longer join the word, starting a new one");
            checkWordAfterBounce_ = wordAwaitsStray_ = false;
            needEngineReset.store(true, std::memory_order_release);
            g_mouse_clicked.store(true, std::memory_order_release);
        }
        // An app may send a key we let through back to us: XIM clients as is, gnome-text-editor at once
        // and marked as repeated; let it through rather than count it twice. Some frontends stamp a held
        // key's repeats with its first second. Our XTEST backspaces share one time, and XIM marks them repeats.
        const bool ownBackspace = is_deleting_.load(std::memory_order_acquire) && ngosen::key::isBackspace(keyEvent.sym()) && !ngosen::forwardsBackspaces(host_->field());
        const bool sameAsLast   = keyEvent.time() != 0 && keyEvent.time() == lastPressTime_ && keyEvent.code() == lastPressCode_;
        const bool resentNow    = !ownBackspace && (keyEvent.states() & ngosen::modifier::Repeat) != 0 && lastInputAtUs_ - lastPressAtUs < SentBackWithinUs;
        const bool sentBack     = resentNow || (!is_deleting_.load(std::memory_order_acquire) && host_->field().frontend == "xim");
        if (sameAsLast && sentBack) {
            NGOSEN_INFO("App sent a key back: " + logged(keyEvent.name()));
            keySentBack_ = true;
            keyEvent.passToApp();
            return true;
        }
        lastPressCode_      = keyEvent.code();
        lastPressTime_      = keyEvent.time();
        forwardsSincePress_ = 0;
        if (const uint32_t rawSym = keyEvent.sym(); overtype_.pending && (rawSym == ngosen::key::Left || rawSym == ngosen::key::Shift_L || rawSym == ngosen::key::Shift_R)) {
            // Our own Shift+Left selection: it must reach the app and must not be treated as the user
            // moving the cursor (that would discard the pending commit).
            keyEvent.passToApp();
            return true;
        }
        lastKeyLeftText_ = movesWithoutEdit(keyEvent);
        return false;
    }

    bool TypingState::movesWithoutEdit(const ngosen::KeyPress& keyEvent) const {
        const uint32_t sym = keyEvent.sym();
        if (typesText(keyEvent, sym) || ngosen::key::isBackspace(sym) || ngosen::key::isEnter(sym) || sym == ngosen::key::Delete || sym == ngosen::key::KP_Delete)
            return false;
        // Shortcuts such as Ctrl+V edit the text too.
        return (keyEvent.states() & (ngosen::modifier::Ctrl | ngosen::modifier::Alt | ngosen::modifier::Super)) == 0U;
    }

    bool TypingState::heldKeyIs(uint32_t sym) const {
        if (held_field_key_)
            return sym == held_field_key_->sym;
        return held_key_ == ngosen::EditKey::BackSpace ? ngosen::key::isBackspace(sym) : ngosen::key::isEnter(sym);
    }

    // GNOME Shell drops a key forwarded while the user holds that key down, so the held one waits for this
    // press to come up and the press queues behind it.
    bool TypingState::waitsForHeldKeyRelease(const ngosen::KeyPress& keyEvent) const {
        const uint32_t sym = keyEvent.sym();
        return held_enter_pending_ && !held_field_key_ && !keyEvent.isRelease() && heldKeyIs(sym) && ngosen::surroundingTextLags(host_->field()) &&
            buffered_keys_.size() < MAX_BUFFERED_KEYS && (holdsBackspace(keyEvent, sym) || replayedEditKey(sym, keyEvent.states()));
    }

    void TypingState::forwardKeyTap(const KeyEntry& key) {
        flushComposedCommit();
        sentSteps_.clear();
        const uint32_t time = lastPressTime_ + ++forwardsSincePress_;
        host_->forwardKeyPress(key.sym, key.state, key.code, false, time);
        if (!ngosen::takesReleaseAsPress(host_->field()))
            host_->forwardKeyPress(key.sym, key.state, key.code, true, time);
    }

    // Replayed as text these would type a letter or nothing, so they wait for the commit and go out as pressed.
    bool TypingState::actsOnField(const ngosen::KeyPress& keyEvent, uint32_t currentSym) const {
        if (keyEvent.isModifier() || ngosen::key::isBackspace(currentSym))
            return false;
        const bool shortcut = (keyEvent.states() & (ngosen::modifier::Ctrl | ngosen::modifier::Alt | ngosen::modifier::Super)) != 0U;
        const bool editKey  = ngosen::key::isEnter(currentSym) || currentSym == ngosen::key::Tab || currentSym == ngosen::key::KP_Tab || currentSym == ngosen::key::ISO_Left_Tab;
        return shortcut || (!editKey && !typesText(keyEvent, currentSym));
    }

    void TypingState::forwardTap(ngosen::EditKey key) {
        // GLFW under XIM (Minecraft) drops a key press that is not newer than the last press of that key.
        flushComposedCommit();
        sentSteps_.clear();
        const uint32_t time = lastPressTime_ + ++forwardsSincePress_;
        host_->forwardKey(key, false, time);
        if (!ngosen::takesReleaseAsPress(host_->field()))
            host_->forwardKey(key, true, time);
    }

    void TypingState::settleBeforeKey() {
        // A key ends a bounce, also in Off mode, where the reset waits.
        jumpedFrom_.reset();
        if (heldBackspaces_ > 0 && cursorMayHaveMoved())
            dropHeldBackspaces();
        // This safety valve silently clears the flag on the next key. Skip it while a wait is pending,
        // otherwise the pending commit is thrown away.
        if (!surr_wait_.pending && !overtype_.pending && !composedWait_ && current_backspace_count_ >= expected_backspaces_ && is_deleting_.load()) {
            is_deleting_.store(false);
            current_backspace_count_ = 0;
            expected_backspaces_     = 0;
            if (!buffered_keys_.empty()) {
                replayBufferedKeys();
            }
        }
        // An app that sends no reset on a click (XIM) still shows the underlined word, which the reset
        // below would drop.
        if (mode() == ngosen::Mode::Preedit && g_mouse_clicked.load(std::memory_order_acquire) && !is_deleting_.load(std::memory_order_acquire))
            commitBuffer();
        if (needEngineReset.load() && mode() != ngosen::Mode::Off) {
            NGOSEN_INFO("Need engine reset");
            oldPreBuffer_.clear();
            hasHistory_ = false;
            ResetEngine(bambooEngine_.handle());
            is_deleting_.store(false);
            current_backspace_count_ = 0;
            isPrevSpace_             = false;
            shouldCapitalize_        = false;
            isPrevPunctuation_       = false;
            needEngineReset.store(false);
        }

        if (lock_word_pending_ && !is_deleting_.load(std::memory_order_acquire))
            lockWord();

        // A key that beats the deferred commit must not land before it.
        flushDeferredCommit();
        // Nothing is being replaced any more, so an Enter still owed belongs to a dropped replacement.
        if (!is_deleting_.load(std::memory_order_acquire) && !surr_wait_.pending && !overtype_.pending && !key_report_.pending)
            enter_after_replacement_ = false;
        if (g_mouse_clicked.load(std::memory_order_acquire) && !is_deleting_.load(std::memory_order_acquire)) {
            g_mouse_clicked.store(false, std::memory_order_release);
            clearAllBuffers();
            backspaceRun_.reset();
            symbolRun_.clear();
            symbolRunMayStart_ = true;
            caretPlaced_       = true;
            typedWordBreak_    = false;
            const Field field  = host_->field();
            if ((marksEachField() || ngosen::namesNoApp(field)) && (!keepsOnlyCommits() || host_->surrounding().text() != xtermText_))
                resetLetterCheckOnFieldChange();
            forgetKeysWhileOff();
            clickBeforeKey_ = true;
            slashWord_      = false;
            afterWordEnd_   = false;
            latexRun_.clear();
            latexAfterBreak_ = false;
            selectedAll_     = false;
        }
    }

    bool TypingState::atStartOfLine() const {
        const Field field = host_->field();
        // Only a field that reports its text can tell. A typed key arrives after the report of the key
        // before it, even over IBus; a key since the last report is caught below.
        if (!field.surroundingText || field.url || field.password)
            return false;
        // GTK over Wayland reports the text from before a paste or a new line it inserts itself.
        if (keySinceReport_)
            return false;
        // The app does not hold a word still being typed, so ask the engine whether one is.
        const ngosen::UniqueCPtr<char> word(EnginePullPreedit(bambooEngine_.handle()));
        if (word && *word.get() != 0)
            return false;
        const Surrounding s = host_->surrounding();
        if (!s.isValid())
            return false;
        const std::string& t  = s.text();
        auto               it = t.begin();
        for (unsigned int i = 0; i < s.cursor() && it != t.end(); ++i)
            it = ngosen::utf8::nextChar(it, t.end());
        std::string before(t.begin(), it);
        while (!before.empty() && (before.back() == ' ' || before.back() == '\t'))
            before.pop_back();
        return before.empty() || before.back() == '\n';
    }

    uint32_t TypingState::trackCapitalization(ngosen::KeyPress& keyEvent) {
        uint32_t       currentSym = keyEvent.sym();
        const Options& options    = engine_->options();
        if ((!options.autoCapitalizeAfterPunctuation && !options.capitalizeStartOfText) || mode() == ngosen::Mode::Off)
            return currentSym;
        // A capital is another Vim command: j moves down, J joins lines.
        if (vimOn() && vimState_ != VimState::Insert)
            return currentSym;
        // A shell command such as cd would not run as Cd.
        if (typesCommands() || host_->field().noAutoCapital)
            return currentSym;
        // Ignore auto-capitalize side-effects if we're processing automated replacement backspaces
        if (is_deleting_.load(std::memory_order_acquire) && ngosen::key::isBackspace(currentSym))
            return currentSym;

        if (!shouldCapitalize_ && options.capitalizeStartOfText && !keyEvent.hasModifier() && currentSym >= ngosen::key::a && currentSym <= ngosen::key::z)
            shouldCapitalize_ = atStartOfLine();
        const bool sentenceEnded = shouldCapitalize_;
        if (shouldCapitalize_) {
            if (currentSym >= ngosen::key::a && currentSym <= ngosen::key::z) {
                auto upperSym = currentSym - (ngosen::key::a - ngosen::key::A);
                currentSym    = upperSym;
                keyEvent.replaceSym(upperSym);
                shouldCapitalize_ = false;
            } else if (currentSym != ngosen::key::space) {
                shouldCapitalize_ = false;
            }
        }

        switch (currentSym) {
            case ngosen::key::period:
            case ngosen::key::exclam:
            case ngosen::key::question: isPrevPunctuation_ = options.autoCapitalizeAfterPunctuation; break;
            case ngosen::key::Return:
            case ngosen::key::KP_Enter:
                shouldCapitalize_  = options.capitalizeStartOfText || sentenceEnded || isPrevPunctuation_;
                isPrevPunctuation_ = false;
                break;
            case ngosen::key::space:
                if (isPrevPunctuation_) {
                    shouldCapitalize_  = true;
                    isPrevPunctuation_ = false;
                }
                break;
            default: isPrevPunctuation_ = false; break;
        }
        return currentSym;
    }

    // Any other key ends the hold; a replay that starts a new hold must not let this key go first.
    bool TypingState::holdKeyDuringEditHold(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (!edit_hold_ || keyEvent.isRelease())
            return false;
        if (typesText(keyEvent, currentSym) && buffered_keys_.size() < MAX_BUFFERED_KEYS) {
            buffered_keys_.push_back({.sym = currentSym, .state = keyEvent.states()});
            keyEvent.accept();
            return true;
        }
        while (edit_hold_)
            finishEditHold();
        return false;
    }

    bool TypingState::holdsKeyDuringTimedWait(const ngosen::KeyPress& keyEvent, uint32_t currentSym) const {
        const Field field = host_->field();
        if (!ngosen::keyOvertakesCommit(field))
            return false;
        if (typesText(keyEvent, currentSym) || actsOnField(keyEvent, currentSym))
            return true;
        if (field.frontend != "dbus") {
            if (ngosen::key::isEnter(currentSym))
                return replayedEditKey(currentSym, keyEvent.states()).has_value();
            return holdsBackspace(keyEvent, currentSym);
        }
        const bool plainEnter = ngosen::key::isEnter(currentSym) && (keyEvent.states() & (ngosen::modifier::Ctrl | ngosen::modifier::Alt | ngosen::modifier::Super)) == 0U;
        return plainEnter || replayedEditKey(currentSym, keyEvent.states()).has_value();
    }

    // Sent now, the Backspace would reach the app ahead of the edit's commit, so it follows the commit instead.
    // After an edit that ended the word, the replay could still let it overtake, except where the keys wait until
    // the edit shows. IBus only, as for the timed wait.
    bool TypingState::holdBackspaceForCopy(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        // LibreOffice takes the edit through the text, so a Backspace typed during the wait is the user's alone.
        const bool buffered =
            ngosen::buffersTypedLetters(host_->field()) && ngosen::key::isBackspace(currentSym) && !keyEvent.hasModifier() && !engine_->options().backspaceRemovesTone;
        const bool held = buffered || (host_->field().frontend == "ibus" && holdsBackspace(keyEvent, currentSym));
        if ((oldPreBuffer_.empty() && !ngosen::keepsLastEditPerTurn(host_->field())) || !held || buffered_keys_.size() >= MAX_BUFFERED_KEYS)
            return false;
        buffered_keys_.push_back({.sym = currentSym, .state = keyEvent.states(), .heldForCopy = true});
        keyEvent.accept();
        return true;
    }

    // The replay drops a whole letter, so a backspace that only removes the tone goes through as before.
    bool TypingState::holdsBackspace(const ngosen::KeyPress& keyEvent, uint32_t currentSym) const {
        return ngosen::key::isBackspace(currentSym) && !keyEvent.hasModifier() && forwardsEnterAfterCommit() && !engine_->options().backspaceRemovesTone;
    }

    // Sending the held key replayed the keys after it only up to the next held one, so this key queues behind them.
    bool TypingState::holdKeyBehindHeldKey(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        // A key can overtake the first browser edit while the page still reports the old text.
        const bool pageWait =
            surr_wait_.pending && !surr_wait_.timerOnly && is_deleting_.load(std::memory_order_acquire) && ngosen::surroundingTextLags(host_->field()) && pageHidesBackspaces();
        if ((!held_enter_pending_ && !keys_wait_for_enter_ && !pageWait) || keyEvent.isRelease() || keyEvent.isModifier() || !queuesBehindHeldKey(keyEvent, currentSym))
            return false;
        noteHeldKeyForDoubling(keyEvent, currentSym);
        buffered_keys_.push_back({.sym = currentSym, .state = keyEvent.states(), .code = keyEvent.code()});
        keyEvent.accept();
        return true;
    }

    bool TypingState::queuesBehindHeldKey(const ngosen::KeyPress& keyEvent, uint32_t currentSym) const {
        return buffered_keys_.size() < MAX_BUFFERED_KEYS &&
            (typesText(keyEvent, currentSym) || holdsBackspace(keyEvent, currentSym) || replayedEditKey(currentSym, keyEvent.states()));
    }

    // The app can take the Enter later than a letter committed right after it (Writer on Wayland), so the keys
    // typed next wait until the field shows the Enter, at most as long as a held Enter would.
    void TypingState::waitForEnterShown(bool afterBounce) {
        keys_wait_for_enter_ = true;
        wait_after_bounce_   = afterBounce;
        enter_shown_timer_   = host_->startTimer(ngosen::monotonicUs() + EnterAfterCommitUs, 0, [this](ngosen::Timer&) {
            keys_wait_for_enter_ = false;
            // After focus came back, a field that never shows the Enter may be another one.
            if (std::exchange(wait_after_bounce_, false))
                buffered_keys_.clear();
            else if (!buffered_keys_.empty() && !is_deleting_.load(std::memory_order_acquire))
                replayBufferedKeys();
            return false;
        });
    }

    // Calc reports a cell only on a key, so nothing would end the wait there. Through GNOME Shell a forwarded Enter
    // reaches the app after a commit sent just behind it.
    bool TypingState::keysWaitForEnter() const {
        const auto& field = host_->field();
        return field.frontend == "ibus" || (!ngosen::keyOvertakesCommit(field) && !ngosen::reportsFieldOnlyOnKey(field));
    }

    // Writer capitalises the word as it takes the Enter, so only a cursor at the start of a line shows it; after
    // focus came back, an empty field may be another one.
    bool TypingState::fieldShowsEnter() const {
        const Surrounding s = host_->surrounding();
        if (!host_->hasFocus() || !s.isValid())
            return false;
        const std::string& t  = s.text();
        auto               it = t.begin();
        for (unsigned int i = 0; i < s.cursor() && it != t.end(); ++i)
            it = ngosen::utf8::nextChar(it, t.end());
        return it == t.begin() ? !wait_after_bounce_ : *(it - 1) == '\n';
    }

    void TypingState::finishEnterShownWait() {
        if (!keys_wait_for_enter_)
            return;
        keys_wait_for_enter_ = false;
        wait_after_bounce_   = false;
        enter_shown_timer_.reset();
        if (!buffered_keys_.empty() && !is_deleting_.load(std::memory_order_acquire))
            replayBufferedKeys();
    }

    // A held key skips handleDoubledKey, but the next one still has to see it.
    void TypingState::noteHeldKeyForDoubling(const ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        isPrevSpace_  = !keyEvent.hasModifier() && (currentSym == ngosen::key::space || currentSym == ngosen::key::KP_Space);
        isPrevHyphen_ = !keyEvent.hasModifier() && (currentSym == ngosen::key::minus || currentSym == ngosen::key::KP_Subtract);
    }

    bool TypingState::handleKeyDuringReplacement(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (holdKeyDuringEditHold(keyEvent, currentSym) || holdKeyDuringSplitEdit(keyEvent, currentSym) || handleKeyDuringTimedWait(keyEvent, currentSym) ||
            handleKeyDuringCopyWait(keyEvent, currentSym))
            return true;
        finishSurroundingWaitOnBackspace(currentSym);
        return handleKeyDuringDeletion(keyEvent, currentSym);
    }

    bool TypingState::holdKeyDuringSplitEdit(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (!split_edit_.pending || !holdsBackspace(keyEvent, currentSym) || buffered_keys_.size() >= MAX_BUFFERED_KEYS)
            return false;
        // Sent now, it would reach the app between the deletion and its commit and take the letter before the word.
        buffered_keys_.push_back({.sym = currentSym, .state = keyEvent.states(), .code = keyEvent.code()});
        keyEvent.accept();
        return true;
    }

    bool TypingState::handleKeyDuringTimedWait(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (!is_deleting_.load(std::memory_order_acquire) || !surr_wait_.timerOnly)
            return false;
        // A GPUI app takes the backspaces and the commit in order even inside its request for this key, and the
        // key is then handled as typed; ending the wait first would drop the backspaces. A key means the field has focus.
        if (xim_backspaces_pending_ && ngosen::commitsWithForwardedKeys(host_->field())) {
            xim_commit_with_forward_ = true;
            sendPendingXimBackspaces();
            if (!is_deleting_.load(std::memory_order_acquire) || !surr_wait_.timerOnly)
                return false;
        }
        // Every press we sent is back by now, so this key is the user's. A Windows app can take a key let through
        // before the commit, or after a later one.
        if (ngosen::mayReadKeysPerFrame(host_->field()) && std::string_view(replace_method_) == "system backspaces" && queueTypedKey(keyEvent, currentSym)) {
            keyEvent.accept();
            return true;
        }
        // XTEST backspaces let through reach the client as XIM forwards too, and IBus's XIM server can get one back.
        const bool letThrough = ngosen::forwardsBackspaces(host_->field()) || std::string_view(replace_method_) == "system backspaces";
        if (ngosen::key::isBackspace(currentSym) && host_->field().frontend == "xim" && letThrough) {
            // The XIM client handed a forwarded backspace back unprocessed. Let it through so the
            // client applies it, and commit after it.
            NGOSEN_INFO("XIM handed back a forwarded backspace");
            deferTimedCommit(ngosen::monotonicUs() + forwardWaitUs());
            return true;
        }
        // A key arrived during a timer-only wait: finish the wait and commit. Where a key let
        // through can overtake that commit it goes out inside it; elsewhere it is handled normally
        // afterwards, since replaying it via commitString loses text on Chromium X11 outside IBus.
        const uint64_t nowUs = ngosen::monotonicUs();
        if (surr_wait_.deliverAt > nowUs) {
            ngosen::sleepUs(surr_wait_.deliverAt - nowUs);
        }
        if (holdsKeyDuringTimedWait(keyEvent, currentSym) && buffered_keys_.size() < MAX_BUFFERED_KEYS) {
            noteHeldKeyForDoubling(keyEvent, currentSym);
            buffered_keys_.push_back({.sym = currentSym, .state = keyEvent.states(), .code = keyEvent.code(), .actsOnField = actsOnField(keyEvent, currentSym)});
            keyEvent.accept();
            // The wait's own timer commits once the field is back and stays, with this key after it.
            const bool awayForNow = !host_->hasFocus() && focusMayReturn();
            if (!awayForNow && !fieldStillSettling())
                finishReplacement("key arrived", false);
            return true;
        }
        finishReplacement("key arrived", false);
        return false;
    }

    // A printable key with no shortcut modifier, which a Backspace can simply take back.
    static bool heldLetter(const KeyEntry& key) {
        const bool shortcut = (key.state & (ngosen::modifier::Ctrl | ngosen::modifier::Alt | ngosen::modifier::Super)) != 0U;
        return !shortcut && ((key.sym >= 0x20 && key.sym <= 0x7e) || (key.sym & 0xff000000U) == 0x01000000U);
    }

    bool TypingState::handleKeyDuringCopyWait(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (!key_report_.pending || !key_report_.untilCopyFits)
            return false;
        // A key typed in the new field must not be dropped with those from the previous one.
        if (key_report_.expectedCopy.isValid()) {
            const auto copy = host_->surrounding();
            // The copy from before the edit is this field lagging, not another field.
            const bool unknown = !copy.isValid() || (copy.anchor() == copy.cursor() && reportKey(copy) == surr_wait_.sentSnapshot);
            if (!unknown && !(copy == key_report_.expectedCopy)) {
                finishKeyReportWait(false, false);
                return false;
            }
            if (unknown && ngosen::key::isBackspace(currentSym) && !keyEvent.hasModifier()) {
                // After a letter held since, it takes that letter back; after a held field action it waits in
                // line behind it; alone, it cancels the pending key.
                const bool heldSince = key_report_.heldWithoutCopy && buffered_keys_.size() > *key_report_.heldWithoutCopy;
                if (heldSince && heldLetter(buffered_keys_.back()))
                    buffered_keys_.pop_back();
                else if (heldSince && buffered_keys_.size() < MAX_BUFFERED_KEYS)
                    buffered_keys_.push_back({.sym = currentSym, .state = keyEvent.states(), .code = keyEvent.code()});
                else
                    finishKeyReportWait(false, false);
                keyEvent.accept();
                return true;
            }
            // Other keys wait with the edit, as the copy is often missing only until the field reports again.
            if (unknown && !key_report_.heldWithoutCopy)
                key_report_.heldWithoutCopy = buffered_keys_.size();
        }
        if (!ngosen::key::isBackspace(currentSym) || !ngosen::forwardsBackspaces(host_->field()))
            return false;
        if (holdBackspaceForCopy(keyEvent, currentSym))
            return true;
        // The user's Backspace would be counted as one of the replacement's, so the edit goes out now.
        finishKeyReportWait(true, false);
        return false;
    }

    // Forwarded backspaces never come back, so this one is the user's: finish the replacement first,
    // then handle it normally.
    void TypingState::finishSurroundingWaitOnBackspace(uint32_t currentSym) {
        if (is_deleting_.load(std::memory_order_acquire) && ngosen::key::isBackspace(currentSym) && ngosen::forwardsBackspaces(host_->field()) && surr_wait_.pending)
            finishReplacement("backspace arrived", false);
    }

    bool TypingState::queueTypedKey(const ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        const bool fieldKey = actsOnField(keyEvent, currentSym);
        const bool replays  = fieldKey || !host_->keyText(currentSym).empty() || replayedEditKey(currentSym, keyEvent.states());
        if (!replays || buffered_keys_.size() >= MAX_BUFFERED_KEYS)
            return false;
        if (ngosen::mayReadKeysPerFrame(host_->field()))
            noteHeldKeyForDoubling(keyEvent, currentSym);
        buffered_keys_.push_back({.sym = currentSym, .state = keyEvent.states(), .code = keyEvent.code(), .actsOnField = fieldKey});
        return true;
    }

    bool TypingState::handleKeyDuringDeletion(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (!is_deleting_.load(std::memory_order_acquire))
            return false;
        // A Backspace waits too: it is the user's, and would otherwise reach the app before the commit.
        const bool betweenPaced = pacing_.active && pacing_.out == 0 && ngosen::key::isBackspace(currentSym);
        if (((composedWait_ || waitsForDeclaredText_) && !isOwnBackspace(currentSym)) || betweenPaced) {
            if (buffered_keys_.size() < MAX_BUFFERED_KEYS)
                buffered_keys_.push_back({.sym = currentSym, .state = keyEvent.states(), .code = keyEvent.code(), .actsOnField = actsOnField(keyEvent, currentSym)});
            keyEvent.accept();
            return true;
        }
        if (ngosen::key::isBackspace(currentSym)) {
            if (realtextLen.load(std::memory_order_acquire) > 0)
                realtextLen.fetch_sub(1, std::memory_order_acq_rel);
            handleReplacementBackspace(keyEvent, currentSym, 4);
        } else {
            if (queueTypedKey(keyEvent, currentSym))
                NGOSEN_WARN("Typing so fast, add key to queue");
            keyEvent.accept();
        }
        return true;
    }

    bool TypingState::handleDoubledKey(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        // Two spaces or two hyphens are motions, or a leader mapping, in Vim's normal mode.
        if (mode() == ngosen::Mode::Off || (vimOn() && vimState_ != VimState::Insert))
            return false;
        const Field field = host_->field();
        if (field.sendsNoKeys && !canSendBackspaces())
            return false;
        if (engine_->options().doubleSpaceToPeriod) {
            bool isSpaceKey = (currentSym == ngosen::key::space || currentSym == ngosen::key::KP_Space);
            if (isSpaceKey && !keyEvent.hasModifier()) {
                if (isPrevSpace_ && !secondSpaceIsWord_) {
                    keyEvent.accept();
                    handleDoubleSpaceReplacement();
                    isPrevSpace_ = false;
                    return true;
                }
                secondSpaceIsWord_ = !isPrevSpace_ && secondSpaceTypesWord();
                isPrevSpace_       = true;
            } else {
                isPrevSpace_ = false;
            }
        }

        if (engine_->options().doubleHyphenToEmDash) {
            bool isHyphenKey = (currentSym == ngosen::key::minus || currentSym == ngosen::key::KP_Subtract) && !ngosen::takesDoubleHyphenLiterally(field);
            if (isHyphenKey && !keyEvent.hasModifier()) {
                if (isPrevHyphen_) {
                    keyEvent.accept();
                    symbolRun_.clear();
                    handleDoubleHyphenReplacement();
                    isPrevHyphen_ = false;
                    return true;
                }
                isPrevHyphen_ = true;
            } else {
                isPrevHyphen_ = false;
            }
        }
        return false;
    }

    static bool isKeySymbol(char c) {
        return std::ispunct(static_cast<unsigned char>(c)) != 0;
    }

    // Nobody types # or ; right behind a word, so one typed where a click put the cursor starts a key even
    // if the field does not show what is before it.
    static bool opensMacroKey(char c) {
        return c == '#' || c == ';';
    }

    static bool isKeyLetter(char c) {
        return std::isalnum(static_cast<unsigned char>(c)) != 0;
    }

    // Capitals the app or auto-capitalizing made keep the key count, so they still match the keys.
    static std::string folded(std::string text) {
        for (char& c : text)
            c = static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
        return text;
    }

    // A macro key with symbols in it, as >= for ≥ or g.h for GitHub, is replaced once Space ends it, as
    // -- is by a dash: each symbol ends the word before the engine could look the key up.
    // A command typed in English is not an abbreviation. A code editor's terminal is one of its own
    // fields, and keys going straight to it leave nothing to tell it from the others.
    bool TypingState::expandsMacrosWhileOff() {
        return engine_->options().enableMacroInOffMode && engine_->options().enableMacro && !appKeptOff_ && !isCommandLine() && !ngosen::isElectronCodeEditor(host_->field());
    }

    bool TypingState::handleSymbolMacro(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (keyEvent.isRelease() || keyEvent.isModifier())
            return false;
        const std::string text = keyEvent.hasModifier() ? "" : host_->keyText(currentSym);
        const std::string run  = symbolRun_;
        noteSymbolRunKey(currentSym, text, keyEvent.hasModifier());
        if (text != " " || std::none_of(run.begin(), run.end(), isKeySymbol))
            return false;
        // The engine still holds the letters after the last symbol; with Vietnamese off the field shows their keys.
        const std::string open = openWord();
        if (!replacesSymbolMacro(run, open))
            return false;
        // Symbols before the key stay as typed, as ( before >=; letters before it belong to it.
        const size_t lastStart = std::min(run.size() - 1, static_cast<size_t>(std::find_if(run.begin(), run.end(), isKeyLetter) - run.begin()));
        for (size_t at = 0; at <= lastStart; ++at) {
            const ngosen::UniqueCPtr<char> expansion(EngineSymbolMacro(bambooEngine_.handle(), run.c_str() + at));
            if (!expansion || *expansion.get() == 0)
                continue;
            std::string typed = run.substr(at);
            // VIQR keeps marks typed before the key in its word, which then cannot be split from the key.
            if (!isEndsWith(typed, open))
                return false;
            keyEvent.accept();
            dropGuessRun();
            // The field now holds the expansion, not the keys noted for a retype.
            forgetKeysWhileOff();
            if (!open.empty()) {
                ResetEngine(bambooEngine_.handle());
                oldPreBuffer_.clear();
                lastWord_.clear();
                hasHistory_ = false;
                if (wordInPreedit()) {
                    host_->clearPreedit();
                    host_->refreshPreedit();
                    typed.resize(typed.size() - open.size());
                }
            }
            performReplacement(oldPreBuffer_, typed, spelledAtWordEnd(expansion.get()) + " ");
            NGOSEN_INFO("Commit: symbol macro");
            isPrevSpace_  = true;
            isPrevHyphen_ = false;
            // The punctuation that would start a sentence is gone.
            isPrevPunctuation_ = false;
            shouldCapitalize_  = false;
            return true;
        }
        return false;
    }

    // Firefox reports a space before the cursor as U+00A0 until something follows it.
    std::string TypingState::plainSpaces(std::string text) {
        for (size_t at = text.find("\u00a0"); at != std::string::npos; at = text.find("\u00a0", at + 1))
            text.replace(at, 2, " ");
        return text;
    }

    // The start of the text after the cursor: an app that reports a window of the text moves its far end.
    static std::string textJustAfter(const std::string& after) {
        size_t end = std::min<size_t>(after.find('\n'), 256);
        while (end > 0 && end < after.size() && (static_cast<unsigned char>(after[end]) & 0xC0) == 0x80)
            --end;
        return after.substr(0, end);
    }

    std::string TypingState::preeditShown() {
        if (!opensInPreedit())
            return "";
        const ngosen::UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
        return preedit ? preedit.get() : "";
    }

    std::string TypingState::openWord() const {
        if (mode() == ngosen::Mode::Off)
            return keysInEngine();
        const ngosen::UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
        return preedit ? preedit.get() : "";
    }

    void TypingState::noteSymbolRunKey(uint32_t sym, const std::string& text, bool shortcut) {
        // Vim's normal mode takes symbols as commands, which the field never shows.
        if (vimOn() && vimState_ != VimState::Insert) {
            symbolRun_.clear();
            symbolRunMayStart_ = false;
            afterBackspace_    = false;
            typedWordBreak_    = false;
            return;
        }
        const bool symbol = text.size() == 1 && isKeySymbol(text[0]);
        const bool letter = text.size() == 1 && isKeyLetter(text[0]);
        // The word this key adds to or erases from.
        const std::string open       = openWord();
        const bool        startsWord = letter && open.empty();
        const bool        erasedWord = ngosen::key::isBackspace(sym) && !shortcut && ngosen::utf8::length(open) == 1;
        const bool        afterBreak = typedWordBreak_ || caretPlaced_;
        // A slash may begin a path or a command, which keeps what follows as typed; one after a letter is in a key, as c/o.
        const bool slash = text == "/" && engine_->options().rawWordAfterSlash && std::none_of(symbolRun_.begin(), symbolRun_.end(), isKeyLetter);
        // A letter needs the report only in a run Backspace begins or began.
        const bool        reads = symbol || (letter && (symbolRun_.empty() ? afterBackspace_ : symbolRunAfterBksp_));
        const Surrounding s     = reads ? host_->surrounding() : Surrounding();
        // The word in the preedit is not in the report yet.
        const std::string before = reads ? plainSpaces(textBeforeCursor(s)) + preeditShown() : "";
        // An editor that closes brackets moves past its own ) instead of typing another; a report still
        // empty after the run's first key cannot show whether one is there.
        const bool closing   = text.size() == 1 && std::string_view(")]}>\"'`").find(text[0]) != std::string_view::npos;
        const bool stepsOver = closing && (isStartsWith(textAfterCursor(s), text) || (before.empty() && !symbolRun_.empty()));
        if ((symbol || letter) && !slash && !stepsOver && !rawWord_ && (symbolRunMayStart_ || !symbolRun_.empty())) {
            if (symbolRun_.empty()) {
                symbolRunAfterBksp_  = afterBackspace_;
                symbolRunAfterBreak_ = typedWordBreak_ || (caretPlaced_ && opensMacroKey(text[0]));
                symbolRunShown_.clear();
                symbolRunAhead_  = before;
                symbolRunBehind_ = textJustAfter(textAfterCursor(s));
            }
            // After Backspace only the report shows a word start, so it has to show each key in turn.
            symbolRunTracked_ = (symbolRun_.empty() || symbolRunTracked_) && before == symbolRunAhead_ + symbolRun_;
            symbolRun_ += text;
        } else {
            symbolRun_.clear();
        }
        // Keys that move the cursor are left out: the field may still report where it was.
        afterBackspace_    = ngosen::key::isBackspace(sym);
        const bool enter   = sym == ngosen::key::Return || sym == ngosen::key::KP_Enter;
        symbolRunMayStart_ = text == " " || enter || sym == ngosen::key::Tab || afterBackspace_;
        // Ctrl+Enter and the like may send a message or do nothing in the field.
        typedWordBreak_ = text == " " || (enter && !shortcut);
        typedSpace_     = text == " ";
        caretPlaced_    = erasedWord && wordAfterBreak_;
        if (startsWord || afterBackspace_)
            wordAfterBreak_ = startsWord ? afterBreak : wordAfterBreak_ && !open.empty() && !erasedWord;
    }

    bool TypingState::showsNothingTyped(const Surrounding& s) const {
        if (!s.isValid() || deletesOnlyThroughSurrounding())
            return false;
        // Google Docs types into a hidden field that always holds one _.
        if (s.text() == "_" && s.cursor() == 1 && s.anchor() == 1)
            return true;
        return s.text().empty() && !sinceFocus_.seenText && ngosen::reportsNoTypedText(host_->field());
    }

    // Where -- stays as typed, as on a command line, so does >=. A symbol the engine keeps in its word
    // is not in the app yet. A field that reports its text shows that the run is still right before the
    // cursor at a word start; one that does not is trusted only right after a typed Space or Enter, as Sen
    // trusts it when fixing a mark. Tab may take an editor's completion, so it does not count.
    bool TypingState::replacesSymbolMacro(const std::string& run, const std::string& open) {
        const bool typing = mode() == ngosen::Mode::Sen || mode() == ngosen::Mode::Preedit;
        if (!engine_->options().enableMacro || rawWord_ || (vimOn() && vimState_ != VimState::Insert) || !canSendBackspaces())
            return false;
        if (!typing && !expandsMacrosWhileOff())
            return false;
        const Field field = host_->field();
        if (field.password || stopsReplacing() || ngosen::takesDoubleHyphenLiterally(field))
            return false;
        const Surrounding s = host_->surrounding();
        // Deleting one character per key is right only if the words before each symbol went in as typed,
        // and if the first key was not a closing mark the editor may only have stepped over.
        if (!field.surroundingText || showsNothingTyped(s)) {
            // With Vietnamese off every key of the run went to the field as typed.
            const std::string shown = typing ? symbolRunShown_ + open : run;
            return symbolRunAfterBreak_ && !isCommandLine() && std::string_view(")]}\"'`").find(run[0]) == std::string_view::npos && folded(run) == folded(shown);
        }
        if (!s.isValid() || s.cursor() != s.anchor())
            return false;
        const std::string before = textBeforeCursor(s) + (wordInPreedit() ? open : "");
        if (!isEndsWith(before, run))
            return false;
        const std::string ahead = before.substr(0, before.size() - run.size());
        // A field that reports only the cursor's line may show another line with the same start.
        if (symbolRunAfterBksp_ && (!symbolRunTracked_ || plainSpaces(ahead) != symbolRunAhead_ || textJustAfter(textAfterCursor(s)) != symbolRunBehind_))
            return false;
        // Browsers report a space before the cursor as U+00A0, and web editors keep U+200B or U+FEFF in an empty line.
        return ahead.empty() || std::isspace(static_cast<unsigned char>(ahead.back())) != 0 || isEndsWith(ahead, "\u00a0") || isEndsWith(ahead, "\u200b") ||
            isEndsWith(ahead, "\ufeff");
    }

    void TypingState::reset(bool isFocusOut) {
        flushComposedCommit();
        resetField(isFocusOut, true);
    }

    std::string TypingState::logged(const std::string& text) const {
        return host_->field().hidesText() ? std::string("(hidden)") : text;
    }

    void TypingState::resetAfterAppCommit(bool isFocusOut) {
        resetField(isFocusOut, false);
    }

    void TypingState::appReset() {
        // Firefox resets right after each commit, the lock key's swap included, and over fcitx5-gtk it
        // hides its text just then. A later reset may be a click the report does not show yet.
        constexpr uint64_t        OwnEditResetUs = 50000;
        std::optional<LockedWord> locked;
        if (lockedWord_ && ngosen::monotonicUs() - lockedWord_->editedAtUs < OwnEditResetUs)
            locked = lockedWord_;
        // A Firefox that just opened resets well after our commit; Backspace still checks the field first.
        constexpr uint64_t SpaceFixResetUs = 250000;
        const bool         ownWordEnd      = ngosen::monotonicUs() - lastWordAtUs_ < SpaceFixResetUs;
        // Some apps reset after each Backspace; a reset well after one may be a click.
        if (backspaceRun_ && ngosen::monotonicUs() - backspaceRun_->lastUs >= SpaceFixResetUs)
            backspaceRun_.reset();
        const bool  ownCommit = ownWordEnd && !lastWord_.empty();
        std::string committed = ownCommit ? lastWord_ : std::string();
        std::string dropped   = ownCommit ? droppedWord_ : std::string();
        // Đoán dấu reads the words before, and Backspace takes its fix back. A word begun since may have
        // been committed by the app itself, so it is not kept.
        const ngosen::UniqueCPtr<char> openKeys(bambooEngine_ ? EnginePullRawText(bambooEngine_.handle()) : nullptr);
        const bool                     keep = keepsWordOnAppReset();
        fieldAtKeptReset_.reset();
        if (keep)
            fieldAtKeptReset_ = std::make_pair(host_->surrounding().text(), host_->surrounding().cursor());
        // A BiAn key often commits more than its own letter, and Firefox resets after that too.
        const bool  ownKeyCommit = bian() && mode() == ngosen::Mode::Sen && ngosen::monotonicUs() - bianCommitAtUs_ < OwnEditResetUs;
        const bool  keepRun      = (ownWordEnd && openKeys && *openKeys.get() == 0) || ownKeyCommit;
        const auto  keptWord     = ownKeyCommit ? oldPreBuffer_ : std::string();
        std::string offKeys      = mode() == ngosen::Mode::Off && openKeys && !host_->field().hidesText() ? openKeys.get() : "";
        const bool  keepsBianBox = bianBoxShown_ && ownKeyCommit;
        resetField(false, true, keep, keepRun);
        if (keepsBianBox) {
            bianBoxShown_ = true;
            keepBianBox();
            host_->refreshPanel();
        }
        if (ownKeyCommit)
            oldPreBuffer_ = keptWord;
        offKeysAtReset_ = std::move(offKeys);
        lockedWord_     = std::move(locked);
        if (ownCommit) {
            lastWord_    = std::move(committed);
            droppedWord_ = std::move(dropped);
        }
    }

    std::string TypingState::openWord() {
        if (!bambooEngine_)
            return {};
        if (mode() != ngosen::Mode::Preedit)
            return oldPreBuffer_;
        ngosen::UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
        return preedit ? preedit.get() : "";
    }

    // Qt reports the field unchanged after dropping the word; GTK, Firefox and Chromium commit it themselves.
    // Any change before the next key means the app did something with the field, so ours goes as before.
    void TypingState::checkFieldAfterKeptReset() {
        if (!fieldAtKeptReset_)
            return;
        const Surrounding s = host_->surrounding();
        if (!s.isValid() || (s.text() == fieldAtKeptReset_->first && s.cursor() == fieldAtKeptReset_->second))
            return;
        fieldAtKeptReset_.reset();
        if (!bambooEngine_)
            return;
        NGOSEN_INFO("App changed the field after the reset, dropping the kept word");
        ResetEngine(bambooEngine_.handle());
        oldPreBuffer_.clear();
        hasHistory_ = false;
        host_->showPreedit("", false);
        host_->refreshPreedit();
    }

    // Qt over the Wayland text-input protocol drops the preedit on a reset, so the word is lost unless
    // we keep it. fcitx5's own Qt and GTK modules commit it before the reset, so keeping it would type it twice.
    bool TypingState::keepsWordOnAppReset() const {
        if (realMode.load() != ngosen::Mode::Preedit || !bambooEngine_ || host_->field().frontend != "wayland")
            return false;
        const Surrounding s = host_->surrounding();
        if (!s.isValid() || s.cursor() != s.anchor())
            return false;
        const ngosen::UniqueCPtr<char> word(EnginePullPreedit(bambooEngine_.handle()));
        // Qt over text-input-v2 commits the word and reports it before the reset.
        return word && *word.get() != 0 && !endsBeforeCursor(s, word.get(), false);
    }

    void TypingState::resetField(bool isFocusOut, bool commitPreedit, bool keepOpenWord, bool keepRun) {
        echoKeyAtUs_ = 0;
        forgetTypedBreak(isFocusOut);
        // The field shows whether the run is still there; Firefox resets after each commit.
        if (isFocusOut) {
            symbolRun_.clear();
            symbolRunShown_.clear();
        }
        if (!keepOpenWord)
            fieldAtKeptReset_.reset();
        lockedWord_.reset();
        deletionFailed_ = false;
        // After focus out a forwarded key may reach the window that took focus.
        if (isFocusOut) {
            keepLastWordAtFocusOut();
            dropHeldBackspaces();
            held_enter_pending_ = false;
            held_enter_timer_.reset();
            if (lineRepair_)
                leaveLineRepair(true);
        }
        // A held Enter sends what waits before it, which the app may have committed already.
        if (!commitPreedit && !std::exchange(composedEndedByUs_, false))
            dropComposedCommit();
        sendHeldEnter();
        const auto  surrounding = host_->surrounding();
        const auto& text        = surrounding.text();
        size_t      textLen     = ngosen::utf8::length(text);
        realtextLen.store(textLen, std::memory_order_release);
        if (editInFlight()) {
            return;
        }
        // The cursor may have moved, so Enter or Esc must not replace text before it.
        dropRetype();
        tracking_modifier_tap_ = false;
        lock_word_pending_     = false;
        slashWord_             = false;
        if (isFocusOut) {
            keySinceReport_ = false;
            // A chat box is usually empty when it gets focus.
            afterWordEnd_ = true;
            latexRun_.clear();
            latexAfterBreak_ = true;
            typedSinceFocus_ = false;
        }
        // GTK resets the context when Enter inserts a new line; the sentence started there still capitalizes.
        const bool keepCapitalize = shouldCapitalize_ && !isFocusOut;

        if (bambooEngine_) {
            isPrevSpace_       = false;
            isPrevHyphen_      = false;
            shouldCapitalize_  = false;
            isPrevPunctuation_ = false;
            if (mode() == ngosen::Mode::Preedit && isFocusOut && commitPreedit) {
                EngineCommitPreedit(bambooEngine_.handle());
                ngosen::UniqueCPtr<char> pulled(EnginePullCommit(bambooEngine_.handle()));
                if (pulled && (*pulled.get() != 0)) {
                    commit(pulled.get());
                    NGOSEN_INFO("Commit: " + logged(pulled.get()));
                }
            }
            offWordKeys_.clear();
            offKeysAtReset_.clear();
            if (!keepOpenWord && !keepRun) {
                keysBeforeProgram_.clear();
                ResetEngine(bambooEngine_.handle());
                oldPreBuffer_.clear();
                hasHistory_       = false;
                recentWordUnsure_ = false;
                recentTextWhole_  = true;
            }
        }
        if (host_->field().frontend != "dbus")
            clearAllBuffers(keepOpenWord, keepRun);
        if (!isFocusOut && !keepOpenWord && host_->field().frontend == "wayland" && marksEachField())
            resetLetterCheckOnFieldChange();
        shouldCapitalize_ = keepCapitalize;
        bianBoxShown_     = false;

        switch (mode()) {
            case ngosen::Mode::Preedit: {
                host_->resetPanel();
                host_->refreshPanel();
                if (keepOpenWord) {
                    const ngosen::UniqueCPtr<char> word(EnginePullPreedit(bambooEngine_.handle()));
                    host_->showPreedit(word ? word.get() : "", false);
                    NGOSEN_INFO("Reset kept the open word");
                }
                host_->refreshPreedit();
                break;
            }
            case ngosen::Mode::Sen: {
                host_->resetPanel();
                host_->refreshPanel();
                break;
            }
            default: {
                break;
            }
        }
    }

    void TypingState::commitBuffer() {
        switch (mode()) {
            case ngosen::Mode::Preedit: {
                host_->resetPanel();
                if (bambooEngine_) {
                    EngineCommitPreedit(bambooEngine_.handle());
                    commitPulledText();
                }
                host_->refreshPanel();
                host_->refreshPreedit();
                break;
            }
            case ngosen::Mode::Sen: {
                // The app never committed this preedit, so the reset that follows leaves it to its turn.
                composedEndedByUs_ = !composedCommit_.empty();
                if (bambooEngine_) {
                    ResetEngine(bambooEngine_.handle());
                }
                break;
            }
            default: {
                break;
            }
        }
    }

    void TypingState::commitBufferForEnter() {
        if (mode() != ngosen::Mode::Preedit) {
            commitBuffer();
            return;
        }
        host_->resetPanel();
        if (bambooEngine_) {
            EngineProcessKeyEvent(bambooEngine_.handle(), ngosen::key::Return, 0);
            commitPulledText();
        }
        host_->refreshPanel();
        host_->refreshPreedit();
    }

    void TypingState::commitPulledText() {
        ngosen::UniqueCPtr<char> pulled(EnginePullCommit(bambooEngine_.handle()));
        if (pulled && (*pulled.get() != 0))
            commit(pulled.get());
        ResetEngine(bambooEngine_.handle());
    }

    bool TypingState::isOwnBackspace(uint32_t sym) const {
        return is_deleting_.load(std::memory_order_acquire) && ngosen::key::isBackspace(sym) && !ngosen::forwardsBackspaces(host_->field());
    }

    void TypingState::clearAllBuffers(bool keepOpenWord, bool keepRun) {
        NGOSEN_DEBUG("Clear all buffers");
        sentSteps_.clear();
        committedField_.reset();
        lateReopen_.reset();
        lockedWord_.reset();
        recentText_.clear();
        if (is_deleting_.load(std::memory_order_acquire) || longCommitWait_) {
            return;
        }
        keys_after_focus_back_ = false;
        // Preedit would take the next keys before the queued ones.
        if (realMode.load() != ngosen::Mode::Sen)
            finishEnterShownWait();
        tracking_modifier_tap_   = false;
        lock_word_pending_       = false;
        revertDue_               = false;
        enter_after_replacement_ = false;
        if (!keepOpenWord) {
            oldPreBuffer_.clear();
            hasHistory_ = false;
            dropStrayKey();
        }
        lastWord_.clear();
        offWordKeys_.clear();
        offKeysAtReset_.clear();
        earlierWords_.clear();
        rawWord_ = false;
        wordBeforeReplacement_.clear();
        wordAfterReplacement_.clear();
        if (!is_deleting_.load(std::memory_order_acquire)) {
            expected_backspaces_     = 0;
            current_backspace_count_ = 0;
            pending_commit_string_.clear();
        }
        // Keys waiting behind an Enter were typed into this field and still go out after it.
        if (!keys_wait_for_enter_)
            buffered_keys_.clear();
        edit_hold_            = false;
        report_requests_left_ = 0;
        shouldCapitalize_     = false;
        isPrevSpace_          = false;
        isPrevHyphen_         = false;
        isPrevPunctuation_    = false;
        if (bambooEngine_ && !keepOpenWord && !keepRun)
            ResetEngine(bambooEngine_.handle());
    }

    bool TypingState::passesHiddenInput() {
        const bool hidden = terminalHidesInput();
        if (hidden != hiddenInput_) {
            hiddenInput_        = hidden;
            hiddenInputSettled_ = false;
            NGOSEN_INFO(hidden ? "Terminal hides input: keys go to the app as typed" : "Terminal shows input again");
        }
        // A replacement in flight finishes on its own; what it leaves is cleared at a later key.
        if (hiddenInputSettled_ || editInFlight())
            return hidden;
        hiddenInputSettled_ = true;
        if (hidden)
            settleForHiddenInput();
        else
            clearAllBuffers();
        return hidden;
    }

    void TypingState::settleForHiddenInput() {
        // A word still in the preedit goes out as the keys typed, since they may already be the password.
        // One already in the field stays, as deleting it would race the keys passed straight to the app.
        if (bambooEngine_ && mode() == ngosen::Mode::Preedit) {
            ngosen::UniqueCPtr<char> raw(EnginePullRawText(bambooEngine_.handle()));
            if (raw && *raw.get() != 0)
                commit(raw.get());
        }
        dropRetype();
        dropRetoneKey();
        forgetKeysWhileOff();
        clearAllBuffers();
        // The Enter that ends a word typed as is, such as a path, may come while input is hidden.
        slashWord_    = false;
        afterWordEnd_ = true;
        if (mode() == ngosen::Mode::Preedit) {
            host_->resetPanel();
            host_->refreshPanel();
            host_->refreshPreedit();
        }
    }

    bool TypingState::isEmptyHistory() const {
        // A raw word keeps no history, yet an app reset after each of its keys must not end it.
        return !hasHistory_ && !slashWord_;
    }

} // namespace ngosen
