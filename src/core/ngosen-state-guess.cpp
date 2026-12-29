/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-log.h"
#include "ngosen-state.h"
#include "ngosen-strings.h"
#include "ngosen-utf8.h"
#include <string>
#include <utility>

namespace ngosen {

    std::optional<TypingState::GuessedCommit> TypingState::takeGuess(const std::string& commit, const std::string& wordInField, uint32_t sym) {
        changedEarlierWords_ = false;
        if (diacritics_ == 0 && !bian())
            return std::nullopt;
        const UniqueCPtr<char> pulled(EnginePullChanges(bambooEngine_.handle()));
        // The old text's byte length comes first, since a macro can put a tab in either text.
        const std::string_view changes = pulled ? pulled.get() : "";
        const size_t           tab     = changes.find('\t');
        if (tab == std::string_view::npos)
            return std::nullopt;
        const size_t           oldSize = std::stoul(std::string(changes.substr(0, tab)));
        const std::string_view texts   = changes.substr(tab + 1);
        const std::string      old(texts.substr(0, oldSize));
        if (!isEndsWith(old, commit)) {
            NGOSEN_INFO("Guess: kept as typed, the commit is not where the changes end");
            dropGuessRun();
            return std::nullopt;
        }
        GuessedCommit guess{.before = old.substr(0, old.size() - commit.size()), .text = std::string(texts.substr(old.size()))};
        if (bian()) {
            if (bianWordsInField(spelledAtWordEnd(guess.before) + wordInField))
                return guess;
            NGOSEN_INFO("BiAn: the words before stay as they are");
            // The commit and the open Space go with the change, so what the keys give without it is put
            // together here, and the engine forgets the words the field does not show.
            std::string text = commit + shownAfterCommit();
            // For an English word the engine has the Vietnamese whole, with its Space and the key typed.
            const UniqueCPtr<char> pulled(EnginePullBianKeptEnglish(bambooEngine_.handle()));
            const std::string      kept       = pulled ? pulled.get() : "";
            const std::string      vietnamese = kept.substr(kept.find('\t') + 1);
            const std::string      shown      = guess.before.substr(std::min(guess.before.find_first_not_of(' '), guess.before.size()));
            if (!kept.empty() && isStartsWith(vietnamese, shown))
                text = vietnamese.substr(shown.size());
            else if (sym == ';')
                text = (commit == " " ? "" : commit) + ";";
            ResetEngine(bambooEngine_.handle());
            return GuessedCommit{.before = {}, .text = text};
        }
        if (!fieldShowsGuessed(guess.before, wordInField)) {
            NGOSEN_INFO("Guess: kept as typed, the field no longer shows the words");
            dropGuessRun();
            return std::nullopt;
        }
        NGOSEN_INFO(guess.before.empty() ? "Guess: the last word" : "Guess: earlier words");
        changedEarlierWords_ = !guess.before.empty();
        return guess;
    }

    // The last word may change wherever the field could still show it; earlier words only where it does.
    bool TypingState::fieldShowsGuessed(const std::string& before, const std::string& wordInField) const {
        if (before.empty())
            return typedBeforeCursor(wordInField) && !followsLetterInField(wordInField);
        const Surrounding s     = host_->surrounding();
        const std::string words = spelledAtWordEnd(before) + wordInField;
        return reportsTextInTime() && s.isValid() && !s.text().empty() && s.cursor() == s.anchor() && endsBeforeCursor(s, words, false) && !followsLetterInField(words);
    }

    // After Backspace into an earlier word the engine holds only the letters typed since, which the
    // field shows joined to the rest of that word.
    bool TypingState::followsLetterInField(const std::string& typed) const {
        const Surrounding s = host_->surrounding();
        if (!reportsTextInTime() || !s.isValid() || s.cursor() != s.anchor())
            return false;
        const std::u32string before = utf8::decode(textBeforeCursor(s));
        size_t               start  = utf8::decode(typed).size();
        if (before.size() <= start)
            return false;
        start = before.size() - start;
        // Decomposed text puts the marks of the letter before after it.
        while (start > 0 && before[start - 1] >= 0x300 && before[start - 1] <= 0x36F)
            --start;
        return start > 0 && isWordChar(before[start - 1]);
    }

    bool TypingState::guessesHere() const {
        return engine_->options().guessInTerminals || (!ngosen::showsNoTypedText(host_->field()) && !inEditorTerminal());
    }

    // The engine believes its changes reached the field; ending the run keeps it from building on them.
    void TypingState::dropGuessRun() {
        if (diacritics_ == 0)
            return;
        EngineSetDiacritics(bambooEngine_.handle(), 0);
        EngineSetDiacritics(bambooEngine_.handle(), diacritics_);
        EngineSetChangesNothing(bambooEngine_.handle(), engine_->options().usesDiacritics() ? 0 : 1);
    }

    // A terminal never shows its text, yet words are fixed there too. The last commit is trusted only for
    // a moment, since a click in Vim or tmux moves the cursor without telling us. GNOME Shell drops the
    // backspaces we forward while the user still holds Backspace down, and Minecraft erases before we see
    // the key.
    bool TypingState::terminalHoldsLastWord() const {
        constexpr uint64_t NoticeFixUs = 5000000;
        const Field        field       = host_->field();
        const bool         erases      = ngosen::erasesWithCommittedDel(field) || !(ngosen::keepsLastEditPerTurn(field) || field.unnamedClient || field.newerKeysOnly);
        return ngosen::monotonicUs() - lastWordAtUs_ < NoticeFixUs && mode() == Mode::Sen && ngosen::showsNoTypedText(field) && erases && typedBeforeCursor(lastWord_);
    }

    // Backspace right after a fixed word: the field takes the fix back and the word reopens as typed.
    std::optional<std::string> TypingState::takeBackFix() {
        const Surrounding s          = host_->surrounding();
        const bool        fieldShows = reportsTextInTime() && s.isValid() && s.cursor() == s.anchor() && endsBeforeCursor(s, lastWord_, false);
        if (diacritics_ == 0 || lastWord_.empty() || (!fieldShows && !terminalHoldsLastWord()))
            return std::nullopt;
        const UniqueCPtr<char> shown(EngineUndoFix(bambooEngine_.handle()));
        if (!shown)
            return std::nullopt;
        // The engine already reopened the word; it must not stay open over text the field does not
        // show. Backspace still reopens the commit as it would without Đoán dấu.
        if (spelledAtWordEnd(shown.get()) != lastWord_) {
            NGOSEN_INFO("Undo fix: kept, the field shows another word");
            ResetEngine(bambooEngine_.handle());
            return std::nullopt;
        }
        lastWord_.clear();
        droppedWord_.clear();
        NGOSEN_INFO("Undo fix");
        const UniqueCPtr<char> typed(EnginePullPreedit(bambooEngine_.handle()));
        return std::string(typed ? typed.get() : "");
    }

    bool TypingState::undoFixInField(ngosen::KeyPress& keyEvent) {
        if (!oldPreBuffer_.empty() || !canSendBackspaces())
            return false;
        const std::string committed = lastWord_;
        const auto        typed     = takeBackFix();
        if (!typed)
            return false;
        std::string deletedPart;
        std::string addedPart;
        utf8::compareAndSplitStrings(committed, *typed, deletedPart, addedPart);
        is_deleting_.store(false, std::memory_order_release);
        keyEvent.accept();
        performReplacement(oldPreBuffer_, deletedPart, addedPart);
        oldPreBuffer_ = *typed;
        hasHistory_   = true;
        return true;
    }

    bool TypingState::undoFixInPreedit(ngosen::KeyPress& keyEvent) {
        const size_t length = utf8::length(lastWord_);
        const auto   typed  = takeBackFix();
        if (!typed)
            return false;
        keyEvent.accept();
        deleteBeforeCursor(length);
        host_->showPreedit(*typed, false);
        host_->refreshPreedit();
        return true;
    }

    // Backspace right after a word that made Đoán dấu fix the word before it: what the field shows
    // from the fixed word to the cursor, and what was typed there.
    std::optional<std::pair<std::string, std::string>> TypingState::takeBackEarlierFix() {
        // The engine does not see every key, such as Delete, that may come between.
        if (!std::exchange(changedEarlierWords_, false) || diacritics_ == 0 || !reportsTextInTime())
            return std::nullopt;
        const UniqueCPtr<char> shown(EngineEarlierFixShown(bambooEngine_.handle()));
        if (!shown)
            return std::nullopt;
        const std::string fixed = spelledAtWordEnd(shown.get());
        const Surrounding s     = host_->surrounding();
        // Taking the fix back teaches the word as typed, so not when the field shows other words.
        if (!s.isValid() || s.cursor() != s.anchor() || !endsBeforeCursor(s, fixed, false))
            return std::nullopt;
        const UniqueCPtr<char> typed(EngineUndoEarlierFix(bambooEngine_.handle()));
        if (!typed)
            return std::nullopt;
        lastWord_.clear();
        droppedWord_.clear();
        NGOSEN_INFO("Undo fix: the word before");
        return std::pair{fixed, spelledAtWordEnd(typed.get())};
    }

    bool TypingState::undoEarlierFixInField(ngosen::KeyPress& keyEvent) {
        if (!oldPreBuffer_.empty() || !canSendBackspaces())
            return false;
        const auto change = takeBackEarlierFix();
        if (!change)
            return false;
        std::string deletedPart;
        std::string addedPart;
        utf8::compareAndSplitStrings(change->first, change->second, deletedPart, addedPart);
        is_deleting_.store(false, std::memory_order_release);
        keyEvent.accept();
        performReplacement(change->first, deletedPart, addedPart);
        return true;
    }

    bool TypingState::undoEarlierFixInPreedit(ngosen::KeyPress& keyEvent) {
        const auto change = takeBackEarlierFix();
        if (!change)
            return false;
        std::string deletedPart;
        std::string addedPart;
        utf8::compareAndSplitStrings(change->first, change->second, deletedPart, addedPart);
        keyEvent.accept();
        deleteBeforeCursor(utf8::length(deletedPart));
        commit(addedPart);
        return true;
    }

    // A key moved across a Space changes the word before it, which only a field that reports its text in time lets us check.
    bool TypingState::fieldShowsWordsBefore() const {
        const Surrounding s = host_->surrounding();
        return diacritics_ != 0 && reportsTextInTime() && s.isValid() && !s.text().empty() && s.cursor() == s.anchor();
    }

    // A key passed on right after the move, as Enter, must not reach the app before the move does, and
    // the field must take a deletion through its text.
    bool TypingState::movesSpaceSlipAtOnce() const {
        // An address bar takes its deletions as forwarded keys.
        return !ngosen::keyOvertakesCommit(host_->field()) && !isAddressBar(host_->surrounding()) && !surroundingUntrusted() && !pageHidesBackspaces() && !cellKeepsOwnText();
    }

    // A key that went back to the word before the Space at once: the field shows that word changed, or,
    // where it no longer shows the word, the key stays where it was typed.
    bool TypingState::moveSpaceSlipAtOnce(ngosen::KeyPress& keyEvent, bool inPreedit) {
        const uintptr_t engine = bambooEngine_.handle();
        if (EngineSpaceSlipMoved(engine) == 0U)
            return false;
        const UniqueCPtr<char> pulled(EnginePullChanges(engine));
        const std::string_view change = pulled ? pulled.get() : "";
        const size_t           tab    = change.find('\t');
        if (tab == std::string_view::npos)
            return false;
        const size_t           oldSize = std::stoul(std::string(change.substr(0, tab)));
        const std::string_view texts   = change.substr(tab + 1);
        const std::string      old     = spelledAtWordEnd(std::string(texts.substr(0, oldSize)));
        const std::string      moved   = spelledAtWordEnd(std::string(texts.substr(oldSize)));
        const Surrounding      s       = host_->surrounding();
        std::string            deletedPart;
        std::string            addedPart;
        utf8::compareAndSplitStrings(old, moved, deletedPart, addedPart);
        if (!s.isValid() || s.cursor() != s.anchor() || !endsBeforeCursor(s, old, false) || followsLetterInField(old)) {
            NGOSEN_INFO("Space slip: kept as typed, the field no longer shows the word");
            EngineEditDropped(engine);
            return false;
        }
        // A field the deletion empties can leave focus before the commit lands.
        const Field field = host_->field();
        if (ngosen::dropsCommitsWithoutFocus(field) && !ngosen::keepsFocusWhenEmptied(field) && !showsTextAfterDeleting(s, utf8::length(deletedPart))) {
            NGOSEN_INFO("Space slip: kept as typed, the deletion would empty the field");
            EngineEditDropped(engine);
            return false;
        }
        keyEvent.accept();
        if (inPreedit) {
            deleteBeforeCursor(utf8::length(deletedPart));
            commit(addedPart);
        } else {
            is_deleting_.store(false, std::memory_order_release);
            performReplacement(old, deletedPart, addedPart);
            oldPreBuffer_.clear();
            hasHistory_ = false;
        }
        lastWord_.clear();
        droppedWord_.clear();
        changedEarlierWords_ = true;
        slipNotShownYet_     = textBeforeCursor(s);
        slipMovedAtUs_       = ngosen::monotonicUs();
        // An app that resets after the commit must not end the run Backspace can still take back.
        lastWordAtUs_ = slipMovedAtUs_;
        NGOSEN_INFO("Space slip: moved at once");
        return true;
    }

    // Backspace right after a key moved across a Space: what the field shows from the first word
    // moved to the cursor, and what was typed there.
    std::optional<std::pair<std::string, std::string>> TypingState::takeBackSpaceSlip() {
        // The engine does not see every key, such as Delete, that may come between.
        if (!changedEarlierWords_ || diacritics_ == 0 || !reportsTextInTime())
            return std::nullopt;
        const UniqueCPtr<char> shown(EngineSpaceSlipShown(bambooEngine_.handle()));
        if (!shown)
            return std::nullopt;
        const std::string moved = spelledAtWordEnd(shown.get());
        const Surrounding s     = host_->surrounding();
        // A slow app may not show the move yet; it still applies the edits in the order sent, though a
        // deletion through the text it counts on its old copy would then take the wrong letters.
        constexpr uint64_t MoveShownUs     = 250000;
        const bool         countsOnOldCopy = realMode == ngosen::Mode::Preedit && ngosen::countsDeletionOnCopy(host_->field());
        const bool         notShownYet =
            !slipNotShownYet_.empty() && !countsOnOldCopy && ngosen::monotonicUs() - slipMovedAtUs_ < MoveShownUs && s.isValid() && textBeforeCursor(s) == slipNotShownYet_;
        slipNotShownYet_.clear();
        if (!s.isValid() || s.cursor() != s.anchor() || (!endsBeforeCursor(s, moved, false) && !notShownYet))
            return std::nullopt;
        const UniqueCPtr<char> pulled(EngineUndoSpaceSlip(bambooEngine_.handle()));
        const std::string_view change = pulled ? pulled.get() : "";
        const size_t           tab    = change.find('\t');
        if (tab == std::string_view::npos)
            return std::nullopt;
        const size_t           oldSize = std::stoul(std::string(change.substr(0, tab)));
        const std::string_view texts   = change.substr(tab + 1);
        lastWord_.clear();
        droppedWord_.clear();
        changedEarlierWords_ = false;
        NGOSEN_INFO("Undo space slip");
        return std::pair{moved, spelledAtWordEnd(std::string(texts.substr(oldSize)))};
    }

    bool TypingState::undoSpaceSlipInField(ngosen::KeyPress& keyEvent) {
        if (!oldPreBuffer_.empty() || !canSendBackspaces())
            return false;
        const auto change = takeBackSpaceSlip();
        if (!change)
            return false;
        const UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
        const std::string      typing = preedit ? preedit.get() : "";
        std::string            deletedPart;
        std::string            addedPart;
        utf8::compareAndSplitStrings(change->first, change->second + typing, deletedPart, addedPart);
        is_deleting_.store(false, std::memory_order_release);
        keyEvent.accept();
        performReplacement(change->first, deletedPart, addedPart);
        oldPreBuffer_ = typing;
        hasHistory_   = !typing.empty();
        return true;
    }

    bool TypingState::undoSpaceSlipInPreedit(ngosen::KeyPress& keyEvent) {
        const auto change = takeBackSpaceSlip();
        if (!change)
            return false;
        std::string deletedPart;
        std::string addedPart;
        utf8::compareAndSplitStrings(change->first, change->second, deletedPart, addedPart);
        keyEvent.accept();
        deleteBeforeCursor(utf8::length(deletedPart));
        commit(addedPart);
        const UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
        if (preedit && *preedit.get() != 0) {
            host_->showPreedit(preedit.get(), false);
            host_->refreshPreedit();
        }
        return true;
    }

    std::string TypingState::commitGuessInPreedit(const std::string& text, bool keyTaken, uint32_t sym) {
        auto guess = takeGuess(text, "", sym);
        // A key the app gets would land before the replacement finishes.
        if (guess && !guess->before.empty() && !keyTaken) {
            NGOSEN_INFO("Guess: kept as typed, the key goes to the app");
            dropGuessRun();
            guess.reset();
        }
        if (!guess) {
            commit(text);
            return text;
        }
        if (guess->before.empty()) {
            commit(guess->text);
            return guess->text;
        }
        std::string deletedPart;
        std::string addedPart;
        utf8::compareAndSplitStrings(guess->before, guess->text, deletedPart, addedPart);
        // At once, as Backspace into a word does here: a replacement that waits would queue the next
        // keys, and their replay knows nothing of the preedit.
        deleteBeforeCursor(utf8::length(deletedPart));
        commit(addedPart);
        // Undoing the last word alone would take the changed earlier words with it.
        return "";
    }

} // namespace ngosen
