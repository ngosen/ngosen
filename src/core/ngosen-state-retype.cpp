/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// TypingState: offering to retype, with marks, what was typed in English.
#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-log.h"
#include "ngosen-state.h"
#include "ngosen-strings.h"
#include "ngosen-utf8.h"

#include <string>

namespace ngosen {

    namespace {
        // Enough for a sentence; older text is dropped a word at a time.
        constexpr size_t MaxTypedWhileOff = 200;

        bool             isPrintableAscii(uint32_t sym) {
            return sym >= 0x20 && sym <= 0x7e;
        }

        // Shift only picks the character, so it does not count.
        bool isShortcut(const ngosen::KeyPress& key) {
            return (key.states() & (ngosen::modifier::Ctrl | ngosen::modifier::Alt | ngosen::modifier::Super)) != 0U;
        }

        bool isWordKey(const std::string& text) {
            const std::u32string chars = ngosen::utf8::decode(text);
            return chars.size() == 1 && isWordChar(chars[0]);
        }
    } // namespace

    void TypingState::noteKeyWhileOff(const ngosen::KeyPress& key) {
        if (key.isRelease() || key.isModifier())
            return;
        if (!engine_->options().retypeAfterSwitch) {
            typedWhileOff_.clear();
            return;
        }
        // A click moved the cursor, so the text before it is no longer what was typed.
        if (g_mouse_clicked.exchange(false, std::memory_order_acq_rel))
            typedWhileOff_.clear();
        const uint32_t sym = key.sym();
        // Another input method gets these keys, so passesHiddenInput never sees them.
        if (host_->field().password || isShortcut(key) || terminalHidesInput()) {
            typedWhileOff_.clear();
        } else if (ngosen::key::isBackspace(sym)) {
            if (!typedWhileOff_.empty())
                typedWhileOff_.pop_back();
        } else if (isPrintableAscii(sym)) {
            typedWhileOff_ += static_cast<char>(sym);
            if (typedWhileOff_.size() > MaxTypedWhileOff) {
                const size_t cut = typedWhileOff_.find(' ', typedWhileOff_.size() - MaxTypedWhileOff);
                typedWhileOff_.erase(0, cut == std::string::npos ? typedWhileOff_.size() : cut + 1);
            }
        } else {
            typedWhileOff_.clear();
        }
    }

    void TypingState::forgetKeysWhileOff() {
        typedWhileOff_.clear();
    }

    void TypingState::fieldResetWhileOff() {
        // Firefox resets after every key. Where the field reports its text, offerRetype checks it instead.
        if (!reportsTextInTime())
            forgetKeysWhileOff();
    }

    std::string TypingState::addMarks(const std::string& typed) {
        std::string out;
        ResetEngine(bambooEngine_.handle());
        // Its own engine, so Đoán dấu never learns keys typed while Vietnamese was off.
        CGoObject engine(newBambooEngine());
        setOption(engine.handle());
        for (const char c : typed) {
            const bool               processed = EngineProcessKeyEvent(engine.handle(), static_cast<unsigned char>(c), 0) != 0U;
            ngosen::UniqueCPtr<char> commit(EnginePullCommit(engine.handle()));
            if (commit)
                out += commit.get();
            if (!processed)
                out += c;
        }
        EngineCommitPreedit(engine.handle());
        ngosen::UniqueCPtr<char> rest(EnginePullCommit(engine.handle()));
        if (rest)
            out += rest.get();
        return out;
    }

    // Words with no Telex key in them can still take marks from Đoán dấu. Telex leaves each word
    // alone, so the result is only offered, never applied at once.
    std::string TypingState::guessMarks(const std::string& typed) {
        const uintptr_t diacritics = engine_->diacritics();
        if (diacritics == 0 || host_->field().hidesText() || !guessesHere())
            return typed;
        CGoObject engine(newBambooEngine());
        setOption(engine.handle());
        EngineSetDiacritics(engine.handle(), diacritics);
        const ngosen::UniqueCPtr<char> guessed(EngineRestoreText(engine.handle(), typed.c_str()));
        if (!guessed)
            return typed;
        NGOSEN_INFO("Guess: Cứu chữ offers marks");
        return guessed.get();
    }

    bool TypingState::everyWordTakesMarks(const std::string& typed) {
        size_t words = 0;
        for (size_t start = 0; start < typed.size();) {
            size_t end = typed.find(' ', start);
            if (end == std::string::npos)
                end = typed.size();
            if (end > start) {
                const std::string word = typed.substr(start, end - start);
                if (addMarks(word) == word)
                    return false;
                ++words;
            }
            start = end + 1;
        }
        return words > 0;
    }

    bool TypingState::reportsTextInTime() const {
        return host_->field().surroundingText && !ngosen::surroundingTextLags(host_->field());
    }

    bool TypingState::terminalHidesInput() const {
        return ngosen::runsShellOnPty(host_->field()) && engine_->anyTerminalHidesInput();
    }

    // mayDropStart also accepts a field that holds only the end of typed.
    bool TypingState::typedBeforeCursor(const std::string& typed, bool mayDropStart) const {
        const Surrounding s = host_->surrounding();
        // Some apps (kitty, Konsole) declare surrounding text but always send it empty.
        if (!reportsTextInTime() || !s.isValid() || s.text().empty())
            return true;
        return endsBeforeCursor(s, typed, mayDropStart);
    }

    bool TypingState::endsBeforeCursor(const Surrounding& s, const std::string& typed, bool mayDropStart) {
        const std::string& t  = s.text();
        auto               it = t.begin();
        for (unsigned int i = 0; i < s.cursor() && it != t.end(); ++i)
            it = ngosen::utf8::nextChar(it, t.end());
        std::string before(t.begin(), it);
        // Firefox contenteditable reports a trailing space as U+00A0.
        for (size_t pos = 0; (pos = before.find("\u00a0", pos)) != std::string::npos;)
            before.replace(pos, 2, " ");
        // xterm.js keeps only the last key in its hidden textarea: a field holding just the end of what we typed.
        if (mayDropStart && before.size() < typed.size() && it == t.end())
            return typed.compare(typed.size() - before.size(), before.size(), before) == 0;
        return before.size() >= typed.size() && before.compare(before.size() - typed.size(), typed.size(), typed) == 0;
    }

    void TypingState::offerRetype() {
        retype_.reset();
        // Still English: keep the text for the toggle key.
        if (mode() != ngosen::Mode::Sen && mode() != ngosen::Mode::Preedit)
            return;
        const std::string typed = std::move(typedWhileOff_);
        typedWhileOff_.clear();
        // A click since the last key moved the cursor away from the typed text.
        if (g_mouse_clicked.load(std::memory_order_acquire))
            return;
        if (!bambooEngine_ || !engine_->options().retypeAfterSwitch || typed.empty() || ngosen::isGnomeSearch(host_->field()))
            return;
        // The switch comes before the key that would tell a password prompt is showing.
        if (!canReplaceInApp() || terminalHidesInput())
            return;
        if (!typedBeforeCursor(typed, true))
            return;
        std::string marked = addMarks(typed);
        if (marked == typed)
            marked = guessMarks(typed);
        if (marked == typed)
            return;
        // A word Telex leaves alone is likely English typed on purpose, so then only offer.
        if (everyWordTakesMarks(typed)) {
            NGOSEN_INFO("Retype: " + logged(typed) + " -> " + logged(marked));
            retype_ = Retype{.typed = typed, .marked = marked, .atOnce = true};
            applyRetypeSoon(host_->translate("Tab or Esc: put back what was typed"));
            return;
        }
        NGOSEN_INFO("Offer retype: " + logged(typed) + " -> " + logged(marked));
        retype_ = Retype{.typed = typed, .marked = marked};
        host_->showCandidates(
            {typed + " → " + marked}, 1,
            [this](size_t) {
                if (retype_ && !retype_->applied)
                    acceptRetype(host_->translate("Tab or Esc: put back what was typed"));
            },
            ngosen::CandidateLayout::Column);
        host_->setStatus(host_->translate("Enter: retype in Vietnamese, Tab or Esc: keep"));
        host_->refreshPanel();
    }

    void TypingState::applyRetype() {
        if (!retype_)
            return;
        hideOffer();
        const bool        undo   = retype_->applied;
        const std::string marked = retype_->marked + retype_->after;
        const bool        edited = replaceRetyped(undo ? marked : retype_->typed, undo ? retype_->typed : marked);
        if (undo)
            retype_.reset();
        else
            retype_->applied = edited;
    }

    bool TypingState::replaceRetyped(const std::string& from, const std::string& to) {
        // A deletion would start from that cursor, so the word stays as the app shows it.
        if (cursorStaysPast()) {
            NGOSEN_INFO("Leave the word as it is" + loggedField(host_->field()) + ": the app's cursor is past its last commit");
            return false;
        }
        if (canSendBackspaces()) {
            performReplacement(oldPreBuffer_, from, to);
        } else {
            deleteBeforeCursor(ngosen::utf8::length(from));
            commit(to);
        }
        return true;
    }

    void TypingState::acceptRetype(const std::string& hint) {
        applyRetype();
        // Undone like a retype at once: only Tab or Esc takes it back, and the next Enter reaches the app.
        retype_->atOnce = true;
        if (asksRun()) {
            showRunAsk();
            return;
        }
        host_->setStatus(hint);
        host_->refreshPanel();
    }

    void TypingState::applyRetypeSoon(std::string hint) {
        // Not from inside the key or report being handled, which the app may still be waiting on.
        retype_timer_ = host_->startTimer(ngosen::monotonicUs(), 0, [this, hint = std::move(hint)](ngosen::Timer&) {
            if (retype_ && retype_->atOnce && !retype_->applied)
                acceptRetype(hint);
            return false;
        });
    }

    void TypingState::reopenTypedKey() {
        // The field still shows the retoned word, so the next key replaces it with the key and itself.
        // A key inside the word has no place at its end, where the cursor now is.
        // After a run the engine still holds the key as typed, which the field shows changed.
        if (!retype_->run)
            EngineRebuildFromText(bambooEngine_.handle(), (retype_->inWord ? retype_->marked : retype_->typed).c_str());
        oldPreBuffer_ = retype_->marked + retype_->after;
        dropRetype();
    }

    void TypingState::hideOffer() {
        host_->hideCandidates();
        host_->setStatus({});
        host_->refreshPanel();
    }

    void TypingState::dropRetype() {
        if (!retype_)
            return;
        if (!retype_->applied || retype_->atOnce)
            hideOffer();
        retype_.reset();
        retype_timer_.reset();
    }

    // Left and Right change the asked word, Enter keeps it and asks about the next. True when the key
    // was handled here, whether taken or passed on.
    bool TypingState::handleRunAskKey(ngosen::KeyPress& keyEvent) {
        const uint32_t sym   = keyEvent.sym();
        const bool     plain = !keyEvent.hasModifier();
        if (plain && (sym == ngosen::key::Left || sym == ngosen::key::Right || ngosen::key::isEnter(sym))) {
            // Our own edit is still on its way, and a change now would land inside it.
            if (is_deleting_.load(std::memory_order_acquire)) {
                keyEvent.accept();
                return true;
            }
            if (!runStillShown()) {
                dropRetype();
                return true;
            }
            keyEvent.accept();
            retype_->moved     = true;
            const size_t count = retype_->asks[retype_->asking].choices.size();
            const size_t at    = retype_->asks[retype_->asking].chosen;
            if (sym == ngosen::key::Right)
                chooseRunSpelling((at + 1) % count);
            else if (sym == ngosen::key::Left)
                chooseRunSpelling((at + count - 1) % count);
            else if (++retype_->asking < retype_->asks.size())
                showRunAsk();
            else
                dropRetype();
            return true;
        }
        // Once a spelling was picked, a letter starts a new word after the run.
        const std::string text = host_->keyText(sym);
        if (retype_->moved && !isShortcut(keyEvent) && text != retype_->key && isWordKey(text)) {
            dropRetype();
            return true;
        }
        return false;
    }

    bool TypingState::handleRetypeKey(ngosen::KeyPress& keyEvent) {
        if (keyEvent.isRelease() || keyEvent.isModifier())
            return false;
        // The click moved the cursor away from the text the offer would replace.
        if (g_mouse_clicked.load(std::memory_order_acquire) && !is_deleting_.load(std::memory_order_acquire)) {
            dropRetype();
            return false;
        }
        const uint32_t sym = keyEvent.sym();
        if (asksRun() && handleRunAskKey(keyEvent))
            return keyEvent.accepted();
        if (retype_->atOnce) {
            // Before the deletion check: a letter is the user's even while the retone is on its way.
            if (retype_->retone && retype_->applied && !isShortcut(keyEvent) && isWordKey(host_->keyText(sym)))
                return handleKeyAfterRetone(keyEvent);
            if (is_deleting_.load(std::memory_order_acquire))
                return false;
            if ((sym == ngosen::key::Escape || sym == ngosen::key::Tab) && !keyEvent.hasModifier()) {
                if (retype_->run && retype_->applied && !runStillShown()) {
                    dropRetype();
                    return false;
                }
                keyEvent.accept();
                if (retype_->applied)
                    applyRetype();
                else
                    dropRetype();
                return true;
            }
            dropRetype();
            return false;
        }
        // Keys arriving mid-replacement are our own: backspaces an XIM client hands back, or the
        // Shift+Left that selects text in Chromium. They are not the user moving on.
        if (is_deleting_.load(std::memory_order_acquire))
            return false;
        const bool plain = !keyEvent.hasModifier();
        if (ngosen::key::isEnter(sym) && plain) {
            keyEvent.accept();
            acceptRetype(host_->translate("Tab or Esc: put back what was typed"));
            return true;
        }
        if ((sym == ngosen::key::Tab || sym == ngosen::key::Escape) && plain) {
            keyEvent.accept();
            dropRetype();
            return true;
        }
        dropRetype();
        return false;
    }

} // namespace ngosen
