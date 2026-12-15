/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// TypingState: the words the one being typed may grow into, and picking one with Tab.
#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-log.h"
#include "ngosen-state.h"
#include "ngosen-strings.h"
#include "ngosen-utf8.h"

#include <algorithm>
#include <array>
#include <cstdlib>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace ngosen {

    namespace {
        constexpr uint64_t RecheckUs = 20000;

        bool               closesWord(const std::string& text) {
            static const std::array<std::string_view, 9> marks{".", ",", "!", "?", ")", "]", "”", "’", "»"};
            return std::find(marks.begin(), marks.end(), text) != marks.end();
        }
    } // namespace

    // Only where a pick can replace the typed letters and Backspace can take it back, and where a list
    // under the cursor cannot be mistaken for the field's own.
    bool TypingState::suggestsHere() const {
        const Options& o = engine_->options();
        if (!suggestOn_ || diacritics_ == 0 || !o.opensDiacritics() || retype_ || privateField_ || hiddenInput_ || o.outputCharset != "Unicode" || !reportsTextByNextKey())
            return false;
        if (mode() != ngosen::Mode::Sen && mode() != ngosen::Mode::Preedit)
            return false;
        if (vimOn() && vimState_ != VimState::Insert)
            return false;
        const Field field = host_->field();
        if (!field.drawsCandidates || field.hidesText() || inAddressBar() || isCommandLine() || inEditorTerminal())
            return false;
        // A terminal in an editor or a page shows itself only by hiding the letters typed into it.
        if ((ngosen::isElectronCodeEditor(field) || mayShowWebTerminal()) && !sinceFocus_.letterShown)
            return false;
        return mode() == ngosen::Mode::Preedit || canSendBackspaces();
    }

    // IBus reports a few ms after each edit, late for the edit's own checks but in time for the next key,
    // which is all a pick and its take-back need.
    bool TypingState::reportsTextByNextKey() const {
        return host_->field().surroundingText;
    }

    // A replacement still on its way, its commit included, would land after the pick.
    bool TypingState::pickWaits() const {
        return replacementPending() || deferred_commit_.pending;
    }

    // A click may have moved the cursor away from the typed letters a pick replaces.
    bool TypingState::fieldShowsOpenWord() const {
        if (mode() != ngosen::Mode::Sen)
            return true;
        const Surrounding s = host_->surrounding();
        return s.isValid() && s.cursor() == s.anchor() && endsBeforeCursor(s, oldPreBuffer_, false);
    }

    // ; picks the first word and Tab the second, both on the home row; 1 and up pick the rest. Digits
    // wait for a second letter, as "x2" and "t5" are often meant as typed. No key the input method types
    // marks with picks.
    uint32_t TypingState::pickKey(size_t index) {
        if (index == 1)
            return ngosen::key::Tab;
        const uint32_t key = index == 0 ? ngosen::key::semicolon : ngosen::key::Digit1 + static_cast<uint32_t>(index - 2);
        if (index > 1 && (key > ngosen::key::Digit9 || digitsTyped_ || utf8::length(openWord()) < 2))
            return 0;
        return EngineComposesWith(bambooEngine_.handle(), key) != 0 ? 0 : key;
    }

    static std::string pickLabel(uint32_t key) {
        if (key == ngosen::key::semicolon)
            return "; ";
        if (key == ngosen::key::Tab)
            return "Tab ";
        return std::string(1, static_cast<char>(key)) + ". ";
    }

    // A list left showing could still be clicked.
    void TypingState::setSuggestOn(bool on) {
        suggestOn_ = on;
        if (!on)
            hideWordOffer();
    }

    void TypingState::syncSuggesting() {
        const bool wanted = suggestsHere();
        if (wanted == suggesting_)
            return;
        EngineSetSuggesting(bambooEngine_.handle(), wanted ? 1 : 0);
        suggesting_ = wanted;
    }

    // Taken before the first key reaches the app, whose report would show it after the letters.
    void TypingState::noteWordStart() {
        const Surrounding    s      = host_->surrounding();
        const std::u32string before = s.isValid() && s.cursor() == s.anchor() ? utf8::decode(textBeforeCursor(s)) : std::u32string();
        joinsLetter_                = !before.empty() && isWordChar(before.back());
    }

    void TypingState::updateWordOffer() {
        wordsRecheck_.reset();
        // As with the emoji list: fcitx5 sends our forwarded keys only after drawing the panel.
        if (pickWaits()) {
            hideWordOffer();
            wordsRecheck_ = host_->startTimer(ngosen::monotonicUs() + RecheckUs, RecheckUs, [this](ngosen::Timer& timer) {
                if (!pickWaits()) {
                    offerWords();
                    return false;
                }
                timer.rearm(ngosen::monotonicUs() + RecheckUs);
                return true;
            });
            return;
        }
        offerWords();
    }

    void TypingState::offerWords() {
        const std::string word = openWord();
        if (word.empty())
            wordsMuted_ = digitsTyped_ = false;
        // The emoji list takes the panel; a sentence preview gives it up while a word is typed.
        const bool emojiShown = emojiOffer_ && !emojiOffer_->preview;
        // Before a letter, only right after a word ends: the engine offers what may come next.
        const bool unwanted = word.empty() ? !nextWordsKey_ : wordsMuted_ || joinsLetter_;
        if (unwanted || emojiShown || !suggesting_ || !suggestsHere()) {
            hideWordOffer();
            return;
        }
        if (const int phrases = engine_->options().phraseWords; phrases != phraseWords_) {
            EngineSetPhraseWords(bambooEngine_.handle(), static_cast<uint8_t>(phrases));
            phraseWords_ = phrases;
        }
        auto words = takeStrings(EngineSuggestions(bambooEngine_.handle()));
        words.resize(std::min(words.size(), static_cast<size_t>(std::max(engine_->options().wordSuggestions, 1))));
        if (words.empty()) {
            hideWordOffer();
            return;
        }
        std::vector<std::string> labels;
        for (size_t i = 0; i < words.size(); ++i) {
            const uint32_t key = pickKey(i);
            labels.push_back(key != 0 ? pickLabel(key) + words[i] : words[i]);
        }
        offeredWords_ = words;
        host_->showCandidates(
            labels, static_cast<int>(labels.size()),
            [this](size_t index) {
                // The click was on our own panel, not in the field.
                g_mouse_clicked.store(false, std::memory_order_release);
                needEngineReset.store(false, std::memory_order_release);
                if (offeredWords_ && !pickWaits() && fieldShowsOpenWord() && index < offeredWords_->size())
                    pickWord(index);
                else
                    hideWordOffer();
            },
            ngosen::CandidateLayout::Row);
        // A row starts with no highlight; ; takes the first word.
        host_->highlightCandidate(0);
        host_->refreshPanel();
    }

    void TypingState::hideWordOffer() {
        if (!offeredWords_)
            return;
        offeredWords_.reset();
        host_->hideCandidates();
        if (emojiOffer_ && emojiOffer_->preview)
            showEmojiOffer();
        else
            host_->refreshPanel();
    }

    bool TypingState::handleWordOfferKey(ngosen::KeyPress& keyEvent) {
        if (keyEvent.isRelease() || keyEvent.isModifier() || !offeredWords_)
            return false;
        const uint32_t sym = keyEvent.sym();
        // Another list may have taken the panel since, and a pick must never be unseen.
        const bool shown   = host_->candidates().has_value();
        const bool clicked = g_mouse_clicked.load(std::memory_order_acquire) && !is_deleting_.load(std::memory_order_acquire);
        if (!shown || clicked || pickWaits() || !suggestsHere() || !fieldShowsOpenWord() || keyEvent.hasModifier()) {
            hideWordOffer();
            return false;
        }
        // Esc still reaches the app, which may be Vim.
        if (sym == ngosen::key::Escape) {
            wordsMuted_ = true;
            hideWordOffer();
            return false;
        }
        size_t index = 0;
        while (index < offeredWords_->size() && pickKey(index) != sym)
            ++index;
        if (index == offeredWords_->size() || !pickWord(index))
            return false;
        keyEvent.accept();
        // The emoji list's key handling takes the release too.
        emojiTookPress_ = true;
        emojiTakenSyms_.push_back(sym);
        pickedByDigit_ = sym >= ngosen::key::Digit1 && sym <= ngosen::key::Digit9;
        pickedByKey_   = true;
        return true;
    }

    // False when the engine refuses the list: shown for another word, before a forget, or in a private field.
    bool TypingState::pickWord(size_t index) {
        hideWordOffer();
        const uintptr_t engine = bambooEngine_.handle();
        // In the preedit the typed word lives in the engine, which the pick clears.
        const std::string typed = openWord();
        if (EnginePick(engine, static_cast<uint32_t>(index)) == 0)
            return false;
        const UniqueCPtr<char> pulled(EnginePullCommit(engine));
        const std::string      picked = pulled ? pulled.get() : "";
        NGOSEN_INFO("Suggestion: " + logged(typed) + " -> " + logged(picked));
        if (mode() == ngosen::Mode::Preedit) {
            host_->clearPreedit();
            host_->refreshPreedit();
            commitGuessInPreedit(picked, true);
        } else {
            const auto        guess = takeGuess(picked, oldPreBuffer_);
            const std::string text  = spelledAtWordEnd(guess ? guess->text : picked);
            const std::string inApp = (guess ? spelledAtWordEnd(guess->before) : "") + oldPreBuffer_;
            std::string       deletedPart;
            std::string       addedPart;
            utf8::compareAndSplitStrings(inApp, text, deletedPart, addedPart);
            if (deletedPart.empty())
                commit(addedPart);
            else
                performReplacement(inApp, deletedPart, addedPart);
            EngineEndWord(engine);
            oldPreBuffer_.clear();
            hasHistory_ = false;
        }
        // Backspace right after takes the pick back, not a fix the run made before it.
        lastWord_.clear();
        droppedWord_.clear();
        pickedWord_  = spelledAtWordEnd(picked);
        pickedFrom_  = typed;
        pickedAtKey_ = keyCount_;
        // The space before a pick made with nothing typed is not the first of two.
        isPrevSpace_   = false;
        pickedAtUs_    = ngosen::monotonicUs();
        pickLostRun_   = false;
        pickedByDigit_ = false;
        return true;
    }

    // The pick ended with a space: a space right after it adds nothing, and a closing mark takes its place.
    bool TypingState::handleKeyAfterPick(ngosen::KeyPress& keyEvent) {
        if (keyEvent.isRelease() || keyEvent.isModifier() || pickedWord_.empty() || keyCount_ != pickedAtKey_ + 1)
            return false;
        const uint32_t    sym      = keyEvent.sym();
        const bool        space    = sym == ngosen::key::space && !keyEvent.hasModifier();
        const bool        shortcut = (keyEvent.states() & (ngosen::modifier::Ctrl | ngosen::modifier::Alt | ngosen::modifier::Super)) != 0U;
        const std::string mark     = host_->keyText(sym);
        if (!space && (shortcut || !closesWord(mark)))
            return false;
        const Surrounding s       = host_->surrounding();
        const bool        clicked = g_mouse_clicked.load(std::memory_order_acquire);
        if (clicked || !reportsTextByNextKey() || !s.isValid() || s.cursor() != s.anchor() || !endsBeforeCursor(s, pickedWord_, false))
            return false;
        // VIQR types marks with . and ?; after an app reset the engine no longer holds the pick.
        const uintptr_t engine = bambooEngine_.handle();
        if (!space && (EngineComposesWith(engine, sym) != 0 || (!pickLostRun_ && EngineClosePick(engine, sym) == 0)))
            return false;
        pickedWord_.clear();
        takeEmojiKey(keyEvent);
        trackCapitalization(keyEvent);
        if (space)
            return true;
        const UniqueCPtr<char> pulled(EnginePullCommit(engine));
        const std::string      committed = pulled ? pulled.get() : "";
        const auto             guess     = takeGuess(committed, " ");
        const std::string      text      = (guess ? spelledAtWordEnd(guess->text) : committed) + (committed.empty() ? mark : "");
        const std::string      inApp     = (guess ? spelledAtWordEnd(guess->before) : "") + " ";
        std::string            deletedPart;
        std::string            addedPart;
        utf8::compareAndSplitStrings(inApp, text, deletedPart, addedPart);
        if (mode() == ngosen::Mode::Preedit) {
            deleteBeforeCursor(utf8::length(deletedPart));
            commit(addedPart);
        } else {
            performReplacement(inApp, deletedPart, addedPart);
        }
        return true;
    }

    // Backspace right after a pick: the engine reopens what was typed, once the field shows the pick.
    std::optional<std::string> TypingState::takeBackPick() {
        const std::string picked = std::exchange(pickedWord_, {});
        if (picked.empty() || keyCount_ != pickedAtKey_ + 1 || !reportsTextByNextKey())
            return std::nullopt;
        const Surrounding s = host_->surrounding();
        if (!s.isValid() || s.cursor() != s.anchor() || !endsBeforeCursor(s, picked, false))
            return std::nullopt;
        // A digit that took a word was meant as typed, so the next one is.
        digitsTyped_ = pickedByDigit_;
        if (pickLostRun_) {
            // The engine forgot the pick with the run, so the typed letters reopen as a new word.
            NGOSEN_INFO("Suggestion: taken back after a reset");
            EngineRebuildFromText(bambooEngine_.handle(), pickedFrom_.c_str());
            return pickedFrom_;
        }
        const UniqueCPtr<char> shown(EngineTakeBackPick(bambooEngine_.handle()));
        if (!shown)
            return std::nullopt;
        if (spelledAtWordEnd(shown.get()) != picked) {
            NGOSEN_INFO("Suggestion: kept, the field shows another word");
            ResetEngine(bambooEngine_.handle());
            return std::nullopt;
        }
        NGOSEN_INFO("Suggestion: taken back");
        const UniqueCPtr<char> typed(EnginePullPreedit(bambooEngine_.handle()));
        return std::string(typed ? typed.get() : "");
    }

    bool TypingState::takeBackPickInField(ngosen::KeyPress& keyEvent) {
        if (!oldPreBuffer_.empty() || !canSendBackspaces())
            return false;
        const std::string picked = pickedWord_;
        const auto        typed  = takeBackPick();
        if (!typed)
            return false;
        std::string deletedPart;
        std::string addedPart;
        utf8::compareAndSplitStrings(picked, *typed, deletedPart, addedPart);
        is_deleting_.store(false, std::memory_order_release);
        keyEvent.accept();
        performReplacement(oldPreBuffer_, deletedPart, addedPart);
        oldPreBuffer_ = *typed;
        hasHistory_   = true;
        return true;
    }

    bool TypingState::takeBackPickInPreedit(ngosen::KeyPress& keyEvent) {
        const size_t length = utf8::length(pickedWord_);
        const auto   typed  = takeBackPick();
        if (!typed)
            return false;
        keyEvent.accept();
        deleteBeforeCursor(length);
        host_->showPreedit(*typed, false);
        host_->refreshPreedit();
        return true;
    }

} // namespace ngosen
