/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// TypingState: emoji offered for the words just typed (#110).
#include "ngosen-clock.h"
#include "ngosen-emoji-keywords.h"
#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-log.h"
#include "ngosen-state.h"
#include "ngosen-strings.h"
#include "ngosen-utf8.h"

#include <algorithm>
#include <cctype>
#include <string>
#include <vector>

namespace ngosen {

    namespace {
        // Enough for a sentence where the field reports no text; older text is dropped a word at a time.
        constexpr size_t   MaxEmojiTail = 256;
        constexpr uint64_t RecheckUs    = 20000;
        // The field shows the hint only once typing stops, as a hint that changes under typed keys
        // can reach the app after them.
        constexpr uint64_t PauseUs = 700000;
        // A list nobody uses goes away instead of covering the text.
        constexpr uint64_t IdleHideUs = 4000000;
        // Emoji per keyword when a sentence has more than one.
        constexpr size_t PerKeyword = 3;
        constexpr size_t MostShown  = 5;

        size_t           shownCount(const ngosen::Options& options) {
            return static_cast<size_t>(std::clamp(options.emojiShown, 1, static_cast<int>(MostShown)));
        }

        std::vector<uint32_t> pickKeys(ngosen::EmojiPickKeys keys) {
            switch (keys) {
                case ngosen::EmojiPickKeys::SemicolonThenTab: return {ngosen::key::semicolon, ngosen::key::Tab};
                case ngosen::EmojiPickKeys::TabThenSemicolon: return {ngosen::key::Tab, ngosen::key::semicolon};
                case ngosen::EmojiPickKeys::Semicolon: return {ngosen::key::semicolon};
                case ngosen::EmojiPickKeys::Tab: return {ngosen::key::Tab};
                case ngosen::EmojiPickKeys::TabOpensList: break;
            }
            return {};
        }

        bool isShortcut(const ngosen::KeyPress& key) {
            return (key.states() & (ngosen::modifier::Ctrl | ngosen::modifier::Alt | ngosen::modifier::Super)) != 0U;
        }

        std::vector<std::string> splitWords(const std::string& text) {
            std::vector<std::string> words;
            size_t                   start = 0;
            while (start < text.size()) {
                size_t end = text.find(' ', start);
                if (end == std::string::npos)
                    end = text.size();
                if (end > start)
                    words.push_back(text.substr(start, end - start));
                start = end + 1;
            }
            return words;
        }

        bool replacesTyped(const ngosen::EmojiSuggestion& suggestion) {
            return suggestion.kind == ngosen::EmojiKind::Sound || suggestion.kind == ngosen::EmojiKind::Emoticon;
        }

        // What follows the last ". ", "! " or "? ".
        std::string lastSentence(const std::string& text) {
            for (size_t i = text.size(); i > 1; --i) {
                if (text[i - 1] == ' ' && (text[i - 2] == '.' || text[i - 2] == '!' || text[i - 2] == '?'))
                    return text.substr(i);
            }
            return text;
        }

        // "mèo." and "vui!!" end a sentence; ":-?", "...", "3.5" and "bước 1." do not.
        bool endsSentence(const std::string& word) {
            const size_t last = word.find_last_not_of(".!?");
            if (last == std::string::npos || last + 1 == word.size())
                return false;
            const auto c = static_cast<unsigned char>(word[last]);
            return c >= 0x80 || std::isalpha(c);
        }

        // The typed text the last n words take up, with the spaces between them.
        size_t startOfLastWords(const std::string& text, size_t n) {
            size_t start = text.size();
            for (size_t i = 0; i < n; ++i) {
                start = text.find_last_not_of(' ', start - 1);
                start = text.find_last_of(' ', start);
                start = start == std::string::npos ? 0 : start + 1;
            }
            return start;
        }
    } // namespace

    std::string TypingState::openWord() {
        if (!bambooEngine_)
            return {};
        if (mode() != ngosen::Mode::Preedit)
            return oldPreBuffer_;
        ngosen::UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
        return preedit ? preedit.get() : "";
    }

    bool TypingState::offersEmojiHere() const {
        if (!bambooEngine_ || !engine_->options().emojiSuggestions || !emojiOn_ || retype_)
            return false;
        if (mode() != ngosen::Mode::Sen && mode() != ngosen::Mode::Preedit)
            return false;
        if (vimOn() && vimState_ != VimState::Insert)
            return false;
        // Tab is held only where the hint is known to show, so it never vanishes unseen.
        const Field field = host_->field();
        return (field.drawsCandidates || hintsInField(field)) && !field.hidesText() && !field.terminal && !inAddressBar();
    }

    // The word is already in the app, so the field's preedit holds nothing but the hint.
    bool TypingState::hintsInField(const ngosen::Field& field) const {
        return !field.drawsCandidates && field.preedit && mode() == ngosen::Mode::Sen && !preeditWord_;
    }

    void TypingState::setEmojiOn(bool on) {
        emojiOn_ = on;
        if (!on) {
            emojiTail_.clear();
            dropEmojiOffer();
        }
    }

    void TypingState::noteTypedForEmoji(const ngosen::KeyPress& keyEvent, const std::string& wordBefore) {
        const uint32_t sym = keyEvent.sym();
        if (clickBeforeKey_ || isShortcut(keyEvent)) {
            // The muted sentence is no longer known, as after Ctrl+A.
            emojiTail_.clear();
            emojiMuted_ = false;
            return;
        }
        if (ngosen::key::isBackspace(sym)) {
            if (wordBefore.empty()) {
                ngosen::utf8::eraseLastCodepoint(emojiTail_);
                // Erasing the muted sentence starts a new one.
                if (emojiTail_.empty())
                    emojiMuted_ = false;
            }
            return;
        }
        const std::string text = host_->keyText(sym);
        if (text.empty() || static_cast<unsigned char>(text[0]) < 0x20) {
            if (ngosen::key::isEnter(sym))
                emojiMuted_ = false;
            emojiTail_.clear();
            return;
        }
        // The key ended the word, or typed a character outside one, as the ) of :).
        // A space held until the app shows an edit ends the word only when it replays.
        const bool heldBreak = !buffered_keys_.empty() && buffered_keys_.back().sym == sym && !std::isalnum(static_cast<unsigned char>(text[0])) && text[0] < 0x80;
        if (openWord().empty() || heldBreak)
            emojiTail_ += wordBefore + text;
        if (emojiTail_.size() > MaxEmojiTail) {
            const size_t cut = emojiTail_.find(' ', emojiTail_.size() - MaxEmojiTail);
            emojiTail_.erase(0, cut == std::string::npos ? emojiTail_.size() : cut + 1);
        }
    }

    bool TypingState::replacementPending() const {
        return editInFlight() || key_report_.pending || split_edit_.pending || surr_wait_.pending || overtype_.pending;
    }

    void TypingState::panelWasCleared(bool rebuild) {
        emojiOffer_.reset();
        offeredWords_.reset();
        emojiPause_.reset();
        if (rebuild && previewsSentence())
            offerForSentence(true, true);
    }

    void TypingState::updateEmojiOffer() {
        emojiRecheck_.reset();
        // The hint waits for the word to reach the app, so the emoji cannot land inside it. A preview
        // shown stays but is not redrawn: fcitx5 sends our forwarded keys only after drawing the panel.
        if (replacementPending()) {
            if (!previewsSentence())
                dropEmojiOffer();
            emojiRecheck_ = host_->startTimer(ngosen::monotonicUs() + RecheckUs, RecheckUs, [this](ngosen::Timer& timer) {
                if (!replacementPending()) {
                    offerForTypedText();
                    return false;
                }
                timer.rearm(ngosen::monotonicUs() + RecheckUs);
                return true;
            });
            return;
        }
        offerForTypedText();
    }

    void TypingState::offerForTypedText() {
        if (!offersEmojiHere()) {
            emojiTail_.clear();
            dropEmojiOffer();
            return;
        }
        const std::string word  = openWord();
        const std::string text  = emojiTail_ + word;
        const auto        words = splitWords(text);
        if (offersForSentence()) {
            if (hintsInField(host_->field())) {
                dropEmojiOffer();
                startEmojiPause();
                return;
            }
            if (emojiMuted_) {
                if (lastSentence(text) == text) {
                    dropEmojiOffer();
                    return;
                }
                emojiMuted_ = false;
            }
            emojiPause_.reset();
            if (!text.empty() && text.back() != ' ' && endsSentence(words.back())) {
                if (offerForSentence(false, false) != SentenceOffer::Shown)
                    dropEmojiOffer();
                return;
            }
            previewSentence();
            startEmojiPause();
            return;
        }
        auto found = text.empty() || text.back() == ' ' ? std::nullopt : suggestEmoji(words, engine_->options());
        if (!found) {
            dropEmojiOffer();
            return;
        }
        const std::string& covered = words.back();
        // A sound or an emoticon is deleted, which needs it all in the preedit or a way to delete in the app.
        if (replacesTyped(*found) && (mode() == ngosen::Mode::Preedit ? covered != word : !canReplaceInApp())) {
            dropEmojiOffer();
            return;
        }
        if (found->emoji.size() > shownCount(engine_->options()))
            found->emoji.resize(shownCount(engine_->options()));
        // As typed, with every space between its words, for the length to delete.
        std::string keyword = text.substr(startOfLastWords(text, found->words));
        emojiOffer_         = EmojiOffer{.suggestion = std::move(*found), .covered = covered, .keyword = std::move(keyword), .inField = hintsInField(host_->field())};
        showEmojiOffer();
    }

    bool TypingState::previewsSentence() const {
        return offersEmojiHere() && engine_->options().emojiAtSentenceEnd && !hintsInField(host_->field()) && !emojiMuted_;
    }

    void TypingState::previewSentence() {
        const SentenceOffer shown = offerForSentence(false, true);
        if (shown == SentenceOffer::None)
            dropEmojiOffer();
        // The panel was cleared along with the preedit of the open word.
        else if (shown == SentenceOffer::Later && emojiOffer_)
            showEmojiOffer();
    }

    void TypingState::startEmojiPause() {
        emojiPause_ = host_->startTimer(ngosen::monotonicUs() + PauseUs, RecheckUs, [this](ngosen::Timer& timer) {
            if (replacementPending()) {
                timer.rearm(ngosen::monotonicUs() + RecheckUs);
                return true;
            }
            // A word list showing keeps its keys; ; and Tab would pick an emoji instead.
            if (offeredWords_ && picksAtOnce())
                return false;
            if (offersEmojiHere() && offersForSentence() && !emojiMuted_ && offerForSentence(true, false) == SentenceOffer::None)
                hideEmojiOffer();
            return false;
        });
    }

    bool TypingState::offersForSentence() const {
        return engine_->options().emojiAtSentenceEnd || hintsInField(host_->field());
    }

    // The keyword nearest the cursor comes first; only a sound or an emoticon right before the cursor is replaced.
    TypingState::SentenceOffer TypingState::offerForSentence(bool settled, bool preview) {
        // The open word is not in the app yet, so an emoji at the cursor would land before it.
        if (mode() == ngosen::Mode::Preedit && !openWord().empty())
            return SentenceOffer::Later;
        // Keys held during edits skip the typed text, and the field is settled once typing stops;
        // right after a key it may not show that key yet.
        const Surrounding s     = host_->surrounding();
        std::string       typed = emojiTail_ + openWord();
        if (settled && s.isValid() && s.cursor() == s.anchor()) {
            std::string inApp = textBeforeCursor(s);
            const auto  line  = inApp.rfind('\n');
            if (line != std::string::npos)
                inApp.erase(0, line + 1);
            // Firefox on GNOME shows its text from before our last deletion, without the word's tone.
            const auto typedWords = splitWords(typed);
            const auto appWords   = splitWords(inApp);
            if (typedWords.empty() || (!appWords.empty() && appWords.back() == typedWords.back()))
                typed = std::move(inApp);
        }
        const std::string text       = lastSentence(typed);
        auto              words      = splitWords(text);
        const bool        afterSpace = !text.empty() && text.back() == ' ';
        // After the full stop the emoji goes at the cursor, and nothing before the stop is replaced.
        const bool ended = !afterSpace && !words.empty() && endsSentence(words.back());
        if (ended)
            words.back().erase(words.back().find_last_not_of(".!?") + 1);
        const bool                            inField = hintsInField(host_->field());
        EmojiOffer                            offer{.preview = preview, .inField = inField, .afterSpace = afterSpace};
        std::vector<std::vector<std::string>> earlier;
        for (size_t n = words.size(); n > 0; --n) {
            const std::vector<std::string> head(words.begin(), words.begin() + static_cast<std::ptrdiff_t>(n));
            auto                           found = suggestEmoji(head, engine_->options());
            if (!found)
                continue;
            if (n == words.size() && !afterSpace && !ended) {
                // A word just started matches one-letter keywords ("c", "m") that the next letter drops.
                if (preview && ngosen::utf8::length(words.back()) == 1)
                    continue;
                if (replacesTyped(*found) && !canReplaceInApp())
                    continue;
                offer.covered    = words.back();
                offer.keyword    = text.substr(startOfLastWords(text, found->words));
                offer.suggestion = std::move(*found);
            } else if (found->kind != ngosen::EmojiKind::Emoticon) {
                earlier.push_back(std::move(found->emoji));
            }
        }
        const size_t keywords = earlier.size() + (offer.suggestion.emoji.empty() ? 0 : 1);
        if (keywords == 0)
            return SentenceOffer::None;
        const size_t shown      = shownCount(engine_->options());
        const size_t perKeyword = keywords > 1 ? std::min(PerKeyword, shown) : shown;
        if (offer.suggestion.emoji.size() > perKeyword)
            offer.suggestion.emoji.resize(perKeyword);
        std::vector<std::string> seen = offer.suggestion.emoji;
        for (auto& list : earlier) {
            size_t taken = 0;
            for (auto& e : list) {
                if (taken == perKeyword || seen.size() == shown)
                    break;
                if (std::find(seen.begin(), seen.end(), e) != seen.end())
                    continue;
                seen.push_back(e);
                offer.earlier.push_back(std::move(e));
                ++taken;
            }
        }
        emojiOffer_ = std::move(offer);
        showEmojiOffer();
        return SentenceOffer::Shown;
    }

    std::vector<std::string> TypingState::offeredEmoji() const {
        std::vector<std::string> emoji = emojiOffer_->suggestion.emoji;
        emoji.insert(emoji.end(), emojiOffer_->earlier.begin(), emojiOffer_->earlier.end());
        return emoji;
    }

    bool TypingState::picksAtOnce() const {
        return engine_->options().emojiPickKeys != ngosen::EmojiPickKeys::TabOpensList;
    }

    // The keys set for the first emoji, then digits as for words; none the input method types marks with.
    uint32_t TypingState::emojiPickKey(size_t index) {
        const auto     keys = pickKeys(engine_->options().emojiPickKeys);
        const uint32_t key  = index < keys.size() ? keys[index] : ngosen::key::Digit1 + static_cast<uint32_t>(index - keys.size());
        // A digit right after one letter is often meant as typed, as in "x2".
        if (index >= keys.size() && (key > ngosen::key::Digit9 || utf8::length(openWord()) == 1))
            return 0;
        return EngineComposesWith(bambooEngine_.handle(), key) != 0 ? 0 : key;
    }

    void TypingState::showEmojiOffer() {
        // The panel holds one list, and the word list gives it up.
        offeredWords_.reset();
        const auto emoji = offeredEmoji();
        if (picksAtOnce() && !emojiOffer_->preview) {
            std::vector<std::string> labels;
            for (size_t i = 0; i < emoji.size(); ++i) {
                const uint32_t    key  = emojiPickKey(i);
                const std::string name = key == ngosen::key::Tab ? "Tab " : key == 0 ? "" : host_->keyText(key) + (key == ngosen::key::semicolon ? " " : ". ");
                labels.push_back(name + emoji[i]);
            }
            if (emojiOffer_->inField) {
                // Nothing in the field can be clicked, so an emoji without a key is left out.
                std::string hint;
                for (size_t i = 0; i < labels.size(); ++i)
                    if (emojiPickKey(i) != 0)
                        hint += " " + labels[i];
                host_->showHint(emojiOffer_->afterSpace ? hint.substr(1) : hint);
                hideEmojiWhenIdle();
                return;
            }
            host_->showCandidates(
                labels, static_cast<int>(labels.size()),
                [this](size_t index) {
                    if (emojiOffer_ && !replacementPending() && index < offeredEmoji().size())
                        insertEmoji(index);
                },
                ngosen::CandidateLayout::Row);
            // A row starts with no highlight; the first key takes the first emoji.
            host_->highlightCandidate(0);
            host_->refreshPanel();
            hideEmojiWhenIdle();
            return;
        }
        if (emojiOffer_->inField) {
            const auto& all  = emoji;
            std::string hint = emojiOffer_->picking ? "" : " Tab:";
            for (size_t i = 0; i < all.size(); ++i)
                hint += !emojiOffer_->picking ? " " + all[i] :
                    i == emojiOffer_->chosen  ? " [" + std::to_string(i + 1) + "." + all[i] + "]" :
                                                " " + std::to_string(i + 1) + "." + all[i];
            host_->showHint(emojiOffer_->afterSpace ? hint.substr(1) : hint);
            hideEmojiWhenIdle();
            return;
        }
        if (emojiOffer_->preview) {
            std::string hint;
            for (const auto& e : emoji)
                hint += (hint.empty() ? "" : " ") + e;
            // Nothing is picked from a preview; a click on it is on our own panel, not in the field.
            host_->showCandidates(
                {hint}, 1,
                [](size_t) {
                    g_mouse_clicked.store(false, std::memory_order_release);
                    needEngineReset.store(false, std::memory_order_release);
                },
                ngosen::CandidateLayout::Row);
        } else if (!emojiOffer_->picking) {
            std::string hint = "Tab:";
            for (const auto& e : emoji)
                hint += " " + e;
            host_->showCandidates(
                {hint}, 1,
                [this](size_t) {
                    if (emojiOffer_ && !replacementPending())
                        insertEmoji(0);
                },
                ngosen::CandidateLayout::Column);
        } else {
            std::vector<std::string> labels;
            for (size_t i = 0; i < emoji.size(); ++i)
                labels.push_back(std::to_string(i + 1) + ". " + emoji[i]);
            host_->showCandidates(
                labels, static_cast<int>(labels.size()),
                [this](size_t index) {
                    if (emojiOffer_ && !replacementPending() && index < offeredEmoji().size())
                        insertEmoji(index);
                },
                ngosen::CandidateLayout::Column);
            host_->highlightCandidate(static_cast<int>(emojiOffer_->chosen));
            const std::string numbers = emoji.size() > 1 ? "1–" + std::to_string(emoji.size()) : "1";
            host_->setStatus(numbers + ": " + host_->translate("pick, or arrows then Enter, Esc: keep the word"));
        }
        host_->refreshPanel();
        hideEmojiWhenIdle();
    }

    void TypingState::hideEmojiWhenIdle() {
        emojiIdle_ = host_->startTimer(ngosen::monotonicUs() + IdleHideUs, RecheckUs, [this](ngosen::Timer& timer) {
            if (replacementPending()) {
                timer.rearm(ngosen::monotonicUs() + RecheckUs);
                return true;
            }
            dropHintBeforeKey();
            return false;
        });
    }

    void TypingState::dropEmojiOffer() {
        emojiPause_.reset();
        hideEmojiOffer();
    }

    void TypingState::hideEmojiOffer() {
        if (!emojiOffer_ || (holdEmojiPreview_ && emojiOffer_->preview))
            return;
        if (emojiOffer_->inField) {
            emojiOffer_.reset();
            host_->showHint({});
            return;
        }
        if (emojiOffer_->picking)
            host_->setStatus({});
        emojiOffer_.reset();
        host_->hideCandidates();
        host_->refreshPanel();
    }

    // Keeps a preview, which takes no key, and the pause that turns it into a list.
    void TypingState::dropPickableEmoji() {
        if (emojiOffer_ && !emojiOffer_->preview)
            hideEmojiOffer();
    }

    void TypingState::takeEmojiKey(ngosen::KeyPress& keyEvent) {
        keyEvent.accept();
        // The symbol run never sees this key, and a pick edits the field.
        forgetTypedBreak();
        emojiTookPress_ = true;
        emojiTakenSyms_.push_back(keyEvent.sym());
    }

    bool TypingState::handleEmojiOfferKey(ngosen::KeyPress& keyEvent) {
        const uint32_t sym = keyEvent.sym();
        if (keyEvent.isRelease()) {
            const auto taken = std::find(emojiTakenSyms_.begin(), emojiTakenSyms_.end(), sym);
            if (taken == emojiTakenSyms_.end())
                return false;
            emojiTakenSyms_.erase(taken);
            keyEvent.accept();
            return true;
        }
        if (keyEvent.isModifier() || !emojiOffer_)
            return false;
        // A click moved the cursor away from the word, and the mode or field may have changed since.
        const bool clicked = g_mouse_clicked.load(std::memory_order_acquire) && !is_deleting_.load(std::memory_order_acquire);
        if (clicked || (replacementPending() && !emojiOffer_->preview) || !offersEmojiHere()) {
            dropEmojiOffer();
            return false;
        }
        const bool plain = !keyEvent.hasModifier();
        if (!emojiOffer_->picking && plain && sym == ngosen::key::Escape) {
            emojiMuted_ = true;
            dropHintBeforeKey();
            return false;
        }
        // Keys go on to the app, and the preview follows what they type.
        if (emojiOffer_->preview)
            return false;
        if (picksAtOnce())
            return pickEmojiAtOnce(keyEvent);
        const size_t count = offeredEmoji().size();
        // Digits pick only after Tab, so a number typed after a word stays a number.
        if (!emojiOffer_->picking) {
            if (sym != ngosen::key::Tab || !plain) {
                dropHintBeforeKey();
                return false;
            }
            takeEmojiKey(keyEvent);
            emojiOffer_->picking = true;
            showEmojiOffer();
            return true;
        }
        if (plain && sym >= ngosen::key::Digit1 && sym < ngosen::key::Digit1 + count) {
            takeEmojiKey(keyEvent);
            insertEmoji(sym - ngosen::key::Digit1, sym);
            return true;
        }
        if (plain && (sym == ngosen::key::Tab || sym == ngosen::key::space || ngosen::key::isEnter(sym))) {
            takeEmojiKey(keyEvent);
            insertEmoji(emojiOffer_->chosen, sym);
            return true;
        }
        if (plain && (sym == ngosen::key::Left || sym == ngosen::key::Up || sym == ngosen::key::Right || sym == ngosen::key::Down)) {
            takeEmojiKey(keyEvent);
            const bool back     = sym == ngosen::key::Left || sym == ngosen::key::Up;
            emojiOffer_->chosen = (emojiOffer_->chosen + (back ? count - 1 : 1)) % count;
            showEmojiOffer();
            return true;
        }
        if (plain && sym == ngosen::key::Escape) {
            takeEmojiKey(keyEvent);
            dropEmojiOffer();
            return true;
        }
        // Any other key closes the list and is typed as usual.
        dropHintBeforeKey();
        return false;
    }

    bool TypingState::pickEmojiAtOnce(ngosen::KeyPress& keyEvent) {
        const uint32_t sym = keyEvent.sym();
        if (!keyEvent.hasModifier()) {
            const size_t count = offeredEmoji().size();
            const size_t slots = std::max(count, pickKeys(engine_->options().emojiPickKeys).size());
            for (size_t i = 0; i < slots; ++i) {
                if (emojiPickKey(i) != sym)
                    continue;
                takeEmojiKey(keyEvent);
                // With one emoji offered, either key picks it.
                insertEmoji(std::min(i, count - 1), sym);
                return true;
            }
        }
        // Any other key closes the list and is typed as usual.
        dropHintBeforeKey();
        return false;
    }

    // A key typed right after the field drops its hint waits for the app to show that, or the
    // edit it makes can reach the app first.
    void TypingState::dropHintBeforeKey() {
        const bool inField = emojiOffer_ && emojiOffer_->inField;
        dropEmojiOffer();
        if (!inField)
            return;
        editSentAtUs_    = ngosen::monotonicUs();
        reportSinceEdit_ = false;
        editHalfText_.reset();
        editShowsHalf_ = false;
        holdKeysUntilEditShown();
    }

    void TypingState::insertEmoji(size_t index, uint32_t key) {
        // A click on the panel picks too, with no key the symbol run sees.
        forgetTypedBreak();
        EmojiOffer offer = std::move(*emojiOffer_);
        dropEmojiOffer();
        // A take-back types the key again, unless it types nothing seen, as Tab and Enter.
        const std::string text = key != 0 ? host_->keyText(key) : "";
        emojiPick_             = EmojiPick{.key = !text.empty() && static_cast<unsigned char>(text[0]) >= 0x20 ? text : "", .atKey = keyCount_};
        if (!offer.inField) {
            placeEmoji(offer, index);
            return;
        }
        // The edit goes once the app has dropped the hint, or it can land inside it.
        editSentAtUs_    = ngosen::monotonicUs();
        reportSinceEdit_ = false;
        emojiAfterHint_  = [this, offer = std::move(offer), index] { placeEmoji(offer, index); };
        editHalfText_.reset();
        editShowsHalf_ = false;
        holdKeysUntilEditShown();
    }

    void TypingState::placeEmoji(const EmojiOffer& offer, size_t index) {
        if (index >= offer.suggestion.emoji.size()) {
            const std::string& emoji = offer.earlier[index - offer.suggestion.emoji.size()];
            NGOSEN_INFO("Emoji: " + emoji + " at the cursor");
            ResetEngine(bambooEngine_.handle());
            hasHistory_ = false;
            lastWord_.clear();
            emojiTail_.clear();
            oldPreBuffer_.clear();
            const std::string added = offer.afterSpace ? emoji : " " + emoji;
            commit(added);
            notePlacedEmoji({}, added);
            return;
        }
        const std::string& emoji    = offer.suggestion.emoji[index];
        const bool         replaces = replacesTyped(offer.suggestion);
        const std::string  word     = openWord();
        const bool         preedit  = mode() == ngosen::Mode::Preedit;
        NGOSEN_INFO("Emoji: " + logged(offer.covered) + " -> " + emoji);
        ResetEngine(bambooEngine_.handle());
        hasHistory_ = false;
        lastWord_.clear();
        emojiTail_.clear();
        if (preedit) {
            host_->clearPreedit();
            host_->refreshPreedit();
            if (replaces) {
                commit(emoji);
                notePlacedEmoji(word, emoji);
            } else if (replacesKeyword(offer, word, emoji)) {
                notePlacedEmoji(offer.keyword, emoji);
            } else {
                commit(word + " " + emoji);
                notePlacedEmoji(word, word + " " + emoji);
            }
            return;
        }
        // The word is already in the app.
        oldPreBuffer_.clear();
        if (replaces) {
            if (replaceRetyped(offer.covered, emoji))
                notePlacedEmoji(offer.covered, emoji);
        } else if (replacesKeyword(offer, {}, emoji)) {
            notePlacedEmoji(offer.keyword, emoji);
        } else {
            commit(" " + emoji);
            notePlacedEmoji({}, " " + emoji);
        }
    }

    void TypingState::notePlacedEmoji(const std::string& before, const std::string& after) {
        if (!emojiPick_)
            return;
        emojiPick_->before = before;
        emojiPick_->after  = after;
    }

    // Backspace right after a pick puts back what the emoji took, and the key that picked it.
    bool TypingState::takeBackEmoji(ngosen::KeyPress& keyEvent) {
        if (keyEvent.isRelease() || keyEvent.isModifier() || !emojiPick_)
            return false;
        const EmojiPick pick = std::move(*std::exchange(emojiPick_, std::nullopt));
        if (!ngosen::key::isBackspace(keyEvent.sym()) || keyEvent.hasModifier() || keyCount_ != pick.atKey + 1 || pick.after.empty())
            return false;
        const Surrounding s       = host_->surrounding();
        const bool        clicked = g_mouse_clicked.load(std::memory_order_acquire);
        if (clicked || !canReplaceInApp() || !s.isValid() || s.cursor() != s.anchor() || !endsBeforeCursor(s, pick.after, false))
            return false;
        std::string deletedPart;
        std::string addedPart;
        utf8::compareAndSplitStrings(pick.after, pick.before + pick.key, deletedPart, addedPart);
        NGOSEN_INFO("Emoji: taken back");
        takeEmojiKey(keyEvent);
        emojiTail_.clear();
        if (mode() == ngosen::Mode::Preedit) {
            deleteBeforeCursor(utf8::length(deletedPart));
            commit(addedPart);
        } else {
            performReplacement(pick.after, deletedPart, addedPart);
        }
        return true;
    }

    // With the emoji set to stand in for the word, takes out what the app holds of the keyword.
    bool TypingState::replacesKeyword(const EmojiOffer& offer, const std::string& inPreedit, const std::string& emoji) {
        if (!engine_->options().emojiReplacesWord || !isEndsWith(offer.keyword, inPreedit))
            return false;
        const std::string inApp = offer.keyword.substr(0, offer.keyword.size() - inPreedit.size());
        if (inApp.empty()) {
            commit(emoji);
            return true;
        }
        return canReplaceInApp() && replaceRetyped(inApp, emoji);
    }

} // namespace ngosen
