/*
 * SPDX-FileCopyrightText: 2022-2022 CSSlayer <wengxt@gmail.com>
 * SPDX-FileCopyrightText: 2025 Võ Ngô Hoàng Thành <thanhpy2009@gmail.com>
 * SPDX-FileCopyrightText: 2026 Nguyễn Hoàng Kỳ  <nhktmdzhg@gmail.com>
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 *
 */
// TypingState: macros, double space to period, double hyphen to em dash, and the key that locks a word.
#include "ngosen-state.h"
#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-log.h"
#include "ngosen-strings.h"
#include "ngosen-utf8.h"
#include "ngosen-xtest.h"

#include <algorithm>
#include <cstddef>
#include <string>
#include <utility>

namespace ngosen {

    namespace {
        constexpr uint64_t QuickTapUs = 300000;
        // Backspaces sent before the app sees the lock key go up would delete as Ctrl+BackSpace, the whole word.
        constexpr uint64_t LockKeyUpUs = 30000;
    } // namespace

    void TypingState::handleDoubleSpaceReplacement() {
        // Đoán dấu still expects the space it saw, so its next change would not find it.
        dropGuessRun();
        performReplacement(oldPreBuffer_, " ", ". ");
        EngineNoteTextPut(bambooEngine_.handle(), ". ");
        NGOSEN_INFO("Commit: . ");
        if (engine_->options().autoCapitalizeAfterPunctuation) {
            isPrevPunctuation_ = true;
            shouldCapitalize_  = true;
        }
    }

    void TypingState::handleDoubleHyphenReplacement() {
        // Em-dash (U+2014)
        std::string emDash = "—";
        performReplacement(oldPreBuffer_, "-", emDash);
        NGOSEN_INFO("Commit: — (em-dash)");
    }

    // A selection that starts where the word ends is the app's suggestion, such as an address bar completing a URL.
    bool TypingState::suggestsAfterWord() const {
        const Surrounding s = host_->surrounding();
        if (!s.isValid() || s.cursor() == s.anchor())
            return false;
        const unsigned int from = std::min(s.cursor(), s.anchor());
        return isEndsWith(textBeforeCursor(Surrounding(s.text(), from, from)), oldPreBuffer_);
    }

    bool TypingState::finishWordBeforeEnter(ngosen::KeyPress& keyEvent) {
        // Enter takes the suggestion, which any change to the word would erase (#1404).
        if (oldPreBuffer_.empty() || suggestsAfterWord())
            return false;
        EngineSetDropKeptTail(bambooEngine_.handle(), mayFixKeptWordBeforeEnter() ? 1 : 0);
        EngineProcessKeyEvent(bambooEngine_.handle(), ngosen::key::Return, keyEvent.states());
        const auto pulled = ngosen::UniqueCPtr<char>(EnginePullCommit(bambooEngine_.handle()));
        if (!pulled || *pulled.get() == 0)
            return false;
        // The Enter waits for the replacement, so the guess may still change earlier words.
        const auto        guess     = takeGuess(pulled.get(), oldPreBuffer_);
        const std::string expansion = spelledAtWordEnd(guess ? guess->text : pulled.get());
        const std::string inField   = (guess ? spelledAtWordEnd(guess->before) : "") + oldPreBuffer_;
        if (inField == expansion)
            return false;
        std::string deletedPart;
        std::string addedPart;
        ngosen::utf8::compareAndSplitStrings(inField, expansion, deletedPart, addedPart);
        // Same limits as a word a space ends: a field that cannot take the edit keeps the typed word. So does one
        // that takes no forwarded keys and deletes through XTEST (SDL), as the Enter sent after the edit is forwarded.
        const Field field      = host_->field();
        const bool  losesEnter = xtestAvailable() && !ngosen::forwardsBackspaces(field) && !ngosen::erasesWithCommittedDel(field) && !ngosen::takesSentKeyEvents(field) &&
            !field.shellPressesKeys && field.frontend != "xim";
        if (!deletedPart.empty() && (!canSendBackspaces() || keepsWordRaw(deletedPart) || losesEnter)) {
            if (guess)
                dropGuessRun();
            rawWord_ = false;
            lastWord_.clear();
            return false;
        }
        NGOSEN_INFO("Word before Enter: " + logged(inField) + " -> " + logged(expansion));
        hasHistory_ = false;
        ResetEngine(bambooEngine_.handle());
        oldPreBuffer_.clear();
        lastWord_.clear();
        if (deletedPart.empty()) {
            commit(addedPart);
            keyEvent.passToApp();
            return true;
        }
        enter_after_replacement_ = true;
        enter_after_key_         = ngosen::EditKey::Return;
        enter_key_live_          = true;
        performReplacement(inField, deletedPart, addedPart);
        enter_key_live_ = false;
        if (enter_after_replacement_)
            keyEvent.accept();
        // Done already, but a D-Bus or IBus app can take the Enter before the commit just sent.
        else if (ngosen::keyOvertakesCommit(host_->field()))
            holdEnterAfterCommit(keyEvent);
        else {
            keyEvent.passToApp();
            if (keysWaitForEnter())
                waitForEnterShown();
        }
        return true;
    }

    void TypingState::sendEnterAfterReplacement() {
        enter_after_replacement_ = false;
        if (!enter_key_live_)
            forwardTap(enter_after_key_);
    }

    void TypingState::handleOffModeMacro(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (bian()) {
            keyEvent.passToApp();
            return;
        }
        const std::string endedWord = std::exchange(offWordKeys_, {});
        reopenWordAfterReset();
        if (checkForwardSpecialKey(keyEvent, currentSym)) {
            keyEvent.passToApp();
            return;
        }

        if (ngosen::key::isBackspace(currentSym)) {
            const Surrounding field = host_->surrounding();
            // It only removes the selection, such as the rest of a suggested address.
            if (field.isValid() && field.cursor() != field.anchor()) {
                keyEvent.passToApp();
                return;
            }
            // The field loses the last key typed, where the engine would take a whole letter.
            std::string keys = keysInEngine();
            if (keys.empty())
                keys = fieldShowsEnded(endedWord) ? endedWord : "";
            else
                ngosen::utf8::eraseLastCodepoint(keys);
            EngineTypeKeysAgain(bambooEngine_.handle(), keys.c_str());
            oldPreBuffer_ = keysInEngine();
            keyEvent.passToApp();
            return;
        }

        if (currentSym == ngosen::key::Return) {
            if (!oldPreBuffer_.empty()) {
                ResetEngine(bambooEngine_.handle());
                oldPreBuffer_.clear();
            }
            keyEvent.passToApp();
            return;
        }

        bool processed = EngineProcessKeyEvent(bambooEngine_.handle(), currentSym, keyEvent.states()) != 0U;

        auto commitPtr = ngosen::UniqueCPtr<char>(EnginePullCommit(bambooEngine_.handle()));
        if (processed && commitPtr && (*commitPtr.get() != 0)) {
            expandOffModeMacro(keyEvent, commitPtr.get());
            oldPreBuffer_.clear();
            hasHistory_ = false;
            return;
        }

        // 8. No commit or engine rejected the key
        if (processed || (commitPtr && (*commitPtr.get() != 0))) {
            // Engine processed the key (building shadow state)
            // OR engine rejected the key but committed old text (non-processable key)
            oldPreBuffer_ = keysInEngine();
            if (!processed) {
                // Engine committed old text but didn't process the new key → forward the key
                oldPreBuffer_.clear();
                hasHistory_ = false;
            }
            keyEvent.passToApp();
        } else {
            // Engine didn't handle this key
            if (!oldPreBuffer_.empty()) {
                ResetEngine(bambooEngine_.handle());
                oldPreBuffer_.clear();
            }
            keyEvent.passToApp();
        }
    }

    // Backspace takes the key that ended the word only if the field took it. A field that reports nothing is trusted.
    bool TypingState::fieldShowsEnded(const std::string& word) const {
        const Surrounding field = host_->surrounding();
        if (!field.isValid())
            return true;
        std::string before = textBeforeCursor(field);
        ngosen::utf8::eraseLastCodepoint(before);
        return isEndsWith(before, word);
    }

    // Firefox resets after every key. The field must show the whole word, as a report one key behind shows its end only.
    void TypingState::reopenWordAfterReset() {
        const std::string keys = std::exchange(offKeysAtReset_, {});
        if (keys.empty() || !keysInEngine().empty())
            return;
        const Surrounding field = host_->surrounding();
        if (!field.isValid() || field.cursor() != field.anchor())
            return;
        const std::string before = textBeforeCursor(field);
        if (!isEndsWith(before, keys))
            return;
        const std::u32string ahead = ngosen::utf8::decode(before.substr(0, before.size() - keys.size()));
        if (!ahead.empty() && isWordChar(ahead.back()))
            return;
        EngineTypeKeysAgain(bambooEngine_.handle(), keys.c_str());
        oldPreBuffer_ = keysInEngine();
    }

    std::string TypingState::keysInEngine() const {
        const ngosen::UniqueCPtr<char> keys(EnginePullRawText(bambooEngine_.handle()));
        return keys ? keys.get() : "";
    }

    // A held key goes to the app as typed too, unless it ends an abbreviation.
    std::optional<bool> TypingState::replayKeyWhileOff(const std::vector<KeyEntry>& keys, size_t i, std::string& out) {
        const KeyEntry&   key       = keys[i];
        const std::string text      = host_->keyText(key.sym);
        const std::string endedWord = std::exchange(offWordKeys_, {});
        if (ngosen::key::isBackspace(key.sym)) {
            if (!endsInPlainCharacter(out))
                return std::nullopt;
            ngosen::utf8::eraseLastCodepoint(out);
            std::string typed = keysInEngine();
            if (typed.empty())
                typed = isEndsWith(out, endedWord) ? endedWord : "";
            else
                ngosen::utf8::eraseLastCodepoint(typed);
            EngineTypeKeysAgain(bambooEngine_.handle(), typed.c_str());
            oldPreBuffer_ = keysInEngine();
            return false;
        }
        if (text.empty() || replayedEditKey(key.sym, key.state))
            return std::nullopt;
        const std::string typed     = std::exchange(oldPreBuffer_, std::string());
        const bool        processed = expandsMacrosWhileOff() && EngineProcessKeyEvent(bambooEngine_.handle(), key.sym, key.state) != 0U;
        const auto        committed = ngosen::UniqueCPtr<char>(EnginePullCommit(bambooEngine_.handle()));
        if (committed && *committed.get() != 0) {
            if (processed && EngineCommittedMacro(bambooEngine_.handle()) != 0 && !typed.empty()) {
                if (isEndsWith(out, typed)) {
                    out.resize(out.size() - typed.size());
                    out += committed.get();
                    return false;
                }
                // The field already has the start of it.
                if (canReplaceInApp() && canSendBackspaces()) {
                    forgetKeysWhileOff();
                    oldPreBuffer_ = typed;
                    replaceDuringReplay(keys, i, out, typed, committed.get());
                    oldPreBuffer_.clear();
                    hasHistory_ = false;
                    return true;
                }
            }
            offWordKeys_ = processed ? typed : "";
        } else if (processed) {
            oldPreBuffer_ = keysInEngine();
        } else {
            ResetEngine(bambooEngine_.handle());
        }
        out += text;
        return false;
    }

    void TypingState::expandOffModeMacro(ngosen::KeyPress& keyEvent, const std::string& commitStr) {
        // The engine also completes marks, as in tiền for `tienf`, which English mode leaves alone.
        if (EngineCommittedMacro(bambooEngine_.handle()) != 0) {
            NGOSEN_INFO("Macro expansion: '" + logged(oldPreBuffer_) + "' -> '" + logged(commitStr) + "'");
            // The field now holds the expansion, not the keys noted for a retype.
            forgetKeysWhileOff();
            if (!canReplaceInApp()) {
                keyEvent.passToApp();
                return;
            }
            if (canSendBackspaces() && !oldPreBuffer_.empty()) {
                performReplacement(oldPreBuffer_, oldPreBuffer_, commitStr);
            } else if (host_->surrounding().isValid()) {
                const size_t oldLen = ngosen::utf8::length(oldPreBuffer_);
                if (oldLen > 0)
                    deleteBeforeCursor(oldLen);
                commit(commitStr);
            } else {
                // The abbreviation stays in the field, so the expansion would land after it.
                keyEvent.passToApp();
                return;
            }
            keyEvent.accept();
        } else {
            // No macro: typed text confirmed by engine, just forward trigger key
            offWordKeys_ = oldPreBuffer_;
            keyEvent.passToApp();
        }
    }

    bool TypingState::isLockWordModifier(uint32_t sym) const {
        switch (engine_->options().lockWordKey) {
            case ngosen::LockWordKey::Shift: return sym == ngosen::key::Shift_L || sym == ngosen::key::Shift_R;
            case ngosen::LockWordKey::Ctrl: return sym == ngosen::key::Control_L || sym == ngosen::key::Control_R;
            case ngosen::LockWordKey::Alt: return sym == ngosen::key::Alt_L || sym == ngosen::key::Alt_R;
            case ngosen::LockWordKey::None:
            default: return false;
        }
    }

    void TypingState::handleModifierTap(const ngosen::KeyPress& keyEvent) {
        if (!isLockWordModifier(keyEvent.sym())) {
            tracking_modifier_tap_ = false;
            // A waiting swap would go out with this modifier held.
            if (!keyEvent.isRelease()) {
                lockSwapDue_ = false;
                revertDue_   = false;
            }
            return;
        }
        if (!keyEvent.isRelease()) {
            // Releasing Ctrl first from a held Shift+Ctrl is a chord, not a tap.
            constexpr uint32_t held = ngosen::modifier::Shift | ngosen::modifier::Ctrl | ngosen::modifier::Alt | ngosen::modifier::Super;
            tracking_modifier_tap_  = (keyEvent.states() & held) == 0;
            // Pressed again before the swap ran: the swap would go out with Ctrl down, and this tap takes it back.
            tapTakesBackSwap_ = std::exchange(lockSwapDue_, false);
            revertDue_        = false;
            tapPressedUs_     = ngosen::monotonicUs();
            return;
        }
        if (!tracking_modifier_tap_)
            return;
        tracking_modifier_tap_ = false;
        tapWasQuick_           = ngosen::monotonicUs() - tapPressedUs_ < QuickTapUs;
        if (std::exchange(tapTakesBackSwap_, false)) {
            NGOSEN_INFO("Locked word swap taken back");
            return;
        }
        // Keys typed while a replacement is in flight replay after it; lock the word once they have.
        if (!is_deleting_.load(std::memory_order_acquire))
            lockWord();
        else if (lockedWord_)
            // Swapping again only once the app shows this swap keeps the deletion off text not there yet.
            NGOSEN_INFO("Tap during a swap dropped");
        else {
            lock_word_pending_ = true;
            if (bian())
                swapBianWordsOnceTyped();
        }
    }

    // Any other method waits for the next key, but this tap shows its change at once.
    void TypingState::swapBianWordsOnceTyped() {
        revert_timer_ = host_->startTimer(ngosen::monotonicUs() + LockKeyUpUs, 0, [this](ngosen::Timer& timer) {
            if (!lock_word_pending_)
                return false;
            if (is_deleting_.load(std::memory_order_acquire)) {
                timer.rearm(ngosen::monotonicUs() + LockKeyUpUs);
                return true;
            }
            flushDeferredCommit();
            lockWord();
            return false;
        });
    }

    void TypingState::cancelModifierTap() {
        tracking_modifier_tap_ = false;
    }

    void TypingState::lockWord() {
        lock_word_pending_ = false;
        if (lockedWord_ && lockedWordStillThere())
            swapLockedWordSoon();
        if (lockedWord_)
            return;
        if (bian()) {
            swapBianWords();
            return;
        }
        // A tap between words leaves the last word open to Backspace.
        const uintptr_t          engine = bambooEngine_.handle();
        ngosen::UniqueCPtr<char> preedit(EnginePullPreedit(engine));
        if (!preedit || *preedit.get() == 0) {
            if (tapWasQuick_)
                revertChangedWordsSoon();
            return;
        }
        ngosen::UniqueCPtr<char> keys(EnginePullRawText(engine));
        ngosen::UniqueCPtr<char> composed(EnginePullComposed(engine));
        LockedWord               word{.keys = keys ? keys.get() : "", .composed = composed ? composed.get() : "", .showsComposed = true};
        // A word shown as typed is locked with the marks its keys make, since keeping the keys needs no lock.
        word.showsComposed = word.composed.empty() || word.composed == word.keys || word.keys != preedit.get();
        if (!word.showsComposed && mode() == ngosen::Mode::Preedit)
            commitComposedPreedit(word.composed);
        else
            commitBuffer();
        // The word is already in the app; the engine only has to forget it. Off mode keeps a word for macros too.
        ResetEngine(engine);
        EngineNoteTextPut(engine, preedit.get());
        oldPreBuffer_.clear();
        lastWord_.clear();
        hasHistory_ = false;
        NGOSEN_INFO("Word locked");
        // A preedit field commits on the tap, so the word is no longer there to swap.
        if (mode() != ngosen::Mode::Sen)
            return;
        word.editedAtUs = ngosen::monotonicUs();
        lockedWord_     = word;
        if (!word.showsComposed)
            swapLockedWordSoon();
    }

    // The words since the last Space change to the keys typed, or the next one is typed in Telex.
    void TypingState::swapBianWords() {
        const uintptr_t                engine = bambooEngine_.handle();
        const ngosen::UniqueCPtr<char> pulled(EnginePullBianWords(engine));
        const std::string              words = pulled ? pulled.get() : "";
        const size_t                   tab   = words.find('\t');
        if (tab == std::string::npos) {
            if (tapWasQuick_) {
                if (const std::string space = shownAfterCommit(); mode() == ngosen::Mode::Preedit && !space.empty())
                    commitComposedPreedit(space);
                oldPreBuffer_.clear();
                EngineBianTelexWord(engine);
                NGOSEN_INFO("Next word in Telex");
            }
            return;
        }
        LockedWord word{.keys = words.substr(0, tab), .composed = spelledAtWordEnd(words.substr(tab + 1)), .showsComposed = true};
        if (mode() == ngosen::Mode::Preedit) {
            // Words a tone key ended are in the field already, so only an open one alone can change here.
            const ngosen::UniqueCPtr<char> open(EnginePullPreedit(engine));
            if (open && word.composed == open.get())
                commitComposedPreedit(word.keys);
            return;
        }
        if (!canSendBackspaces())
            return;
        ResetEngine(engine);
        oldPreBuffer_.clear();
        lastWord_.clear();
        hasHistory_     = false;
        word.editedAtUs = ngosen::monotonicUs();
        lockedWord_     = word;
        swapLockedWordSoon();
    }

    void TypingState::swapLockedWordSoon() {
        lockSwapDue_     = true;
        lock_swap_timer_ = host_->startTimer(ngosen::monotonicUs() + LockKeyUpUs, 0, [this](ngosen::Timer&) {
            runDueLockSwap();
            return false;
        });
    }

    void TypingState::runDueLockSwap() {
        if (!std::exchange(lockSwapDue_, false))
            return;
        // A tap right after the last key comes before the app reports the word.
        constexpr uint64_t WordShownUs = 300000;
        if (bian() && lockedWord_ && ngosen::monotonicUs() - lockedWord_->editedAtUs < WordShownUs && !g_mouse_clicked.load(std::memory_order_acquire)) {
            const LockedWord word = *lockedWord_;
            if (is_deleting_.load(std::memory_order_acquire) || !lockedWordStillThere()) {
                lockedWord_ = word;
                swapLockedWordSoon();
                return;
            }
        }
        if (lockedWord_ && !is_deleting_.load(std::memory_order_acquire) && lockedWordStillThere())
            swapLockedWord();
    }

    void TypingState::revertChangedWordsSoon() {
        revertDue_    = true;
        revert_timer_ = host_->startTimer(ngosen::monotonicUs() + LockKeyUpUs, 0, [this](ngosen::Timer&) {
            revertChangedWords();
            return false;
        });
    }

    void TypingState::revertChangedWords() {
        if (!std::exchange(revertDue_, false) || is_deleting_.load(std::memory_order_acquire) || g_mouse_clicked.load(std::memory_order_acquire) || !reportsTextInTime())
            return;
        const uintptr_t          engine = bambooEngine_.handle();
        ngosen::UniqueCPtr<char> shown(EngineRevertShown(engine));
        if (!shown)
            return;
        const std::string before = spelledAtWordEnd(shown.get());
        const Surrounding s      = host_->surrounding();
        // Putting words back teaches them as typed, so not when the field shows other text.
        if (!s.isValid() || s.cursor() != s.anchor() || !endsBeforeCursor(s, before, false)) {
            NGOSEN_INFO("Revert: the field shows other text");
            return;
        }
        ngosen::UniqueCPtr<char> reverted(EngineRevert(engine));
        if (!reverted)
            return;
        std::string deletedPart;
        std::string addedPart;
        ngosen::utf8::compareAndSplitStrings(before, spelledAtWordEnd(reverted.get()), deletedPart, addedPart);
        // Backspace must not reopen the last word as the field showed it before.
        lastWord_.clear();
        droppedWord_.clear();
        NGOSEN_INFO("Revert: changed words swapped");
        if (mode() == ngosen::Mode::Sen) {
            performReplacement(before, deletedPart, addedPart);
            return;
        }
        deleteBeforeCursor(ngosen::utf8::length(deletedPart));
        commit(addedPart);
    }

    void TypingState::commitComposedPreedit(const std::string& composed) {
        host_->resetPanel();
        commit(composed);
        ResetEngine(bambooEngine_.handle());
        host_->refreshPanel();
        host_->refreshPreedit();
    }

    // A click or a field that shows other text before the cursor means the word is no longer where it was.
    bool TypingState::lockedWordStillThere() {
        if (g_mouse_clicked.load(std::memory_order_acquire)) {
            lockedWord_.reset();
            return false;
        }
        const Surrounding s = host_->surrounding();
        // Konsole reports a valid empty text, which says nothing about the word.
        if (!host_->field().surroundingText || !s.isValid() || s.text().empty())
            return true;
        // A late report may still show the form before the last swap.
        if (endsBeforeCursor(s, lockedWord_->keys, false) || endsBeforeCursor(s, lockedWord_->composed, false))
            return true;
        lockedWord_.reset();
        return false;
    }

    // Each tap after the lock swaps the word between the keys typed and the marks they make.
    void TypingState::swapLockedWord() {
        LockedWord& word = *lockedWord_;
        if (word.composed.empty() || word.composed == word.keys)
            return;
        std::string deletedPart;
        std::string addedPart;
        ngosen::utf8::compareAndSplitStrings(word.showsComposed ? word.composed : word.keys, word.showsComposed ? word.keys : word.composed, deletedPart, addedPart);
        word.showsComposed = !word.showsComposed;
        word.editedAtUs    = ngosen::monotonicUs();
        NGOSEN_INFO(std::string("Locked word swapped to its ") + (word.showsComposed ? "marks" : "keys"));
        performReplacement(oldPreBuffer_, deletedPart, addedPart);
    }

} // namespace ngosen
