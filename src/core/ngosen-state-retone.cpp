/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// TypingState: retoning a selected word with the tone key typed over it.
#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-keysym.h"
#include "ngosen-log.h"
#include "ngosen-state.h"
#include "ngosen-strings.h"
#include "ngosen-utf8.h"

#include <algorithm>
#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace ngosen {

    namespace {
        // Apps report a key they were handed within tens of milliseconds.
        constexpr uint64_t RetoneReportUs = 300000;

        std::string        charsOf(const std::string& text, size_t from, size_t count) {
            auto start = text.begin();
            for (size_t i = 0; i < from && start != text.end(); ++i)
                start = utf8::nextChar(start, text.end());
            auto end = start;
            for (size_t i = 0; i < count && end != text.end(); ++i)
                end = utf8::nextChar(end, text.end());
            return {start, end};
        }

        // A bare letter typed over is more often code or a form value than a word.
        bool isRetonable(const std::u32string& word) {
            return !word.empty() && std::all_of(word.begin(), word.end(), isWordChar) && (word.size() > 1 || word[0] >= 0x80);
        }

        // Where was held the text that after shows replaced by key, or nothing when after is anything
        // else. Only the text counts: Firefox and others report a selection as a bare cursor, or not at all.
        std::optional<std::pair<size_t, size_t>> replacedSpan(const std::u32string& was, const Surrounding& after, const std::string& key) {
            const std::u32string now    = utf8::decode(after.text());
            const std::u32string typed  = utf8::decode(key);
            const size_t         cursor = after.cursor();
            if (after.anchor() != cursor || cursor < typed.size() || cursor > now.size() || now.compare(cursor - typed.size(), typed.size(), typed) != 0)
                return std::nullopt;
            const size_t start = cursor - typed.size();
            const size_t tail  = now.size() - cursor;
            if (was.size() <= start + tail)
                return std::nullopt;
            const size_t end = was.size() - tail;
            if (was.compare(0, start, now, 0, start) != 0 || was.compare(end, tail, now, cursor, tail) != 0)
                return std::nullopt;
            return std::make_pair(start, end);
        }

        // The word that after shows replaced by key, or nothing when after is anything else.
        std::string replacedWord(const Surrounding& before, const Surrounding& after, const std::string& key) {
            const std::u32string was  = utf8::decode(before.text());
            const auto           span = replacedSpan(was, after, key);
            if (!span)
                return {};
            const auto [start, end]   = *span;
            const std::u32string word = was.substr(start, end - start);
            if (!isRetonable(word) || (start > 0 && isWordChar(was[start - 1])) || (end < was.size() && isWordChar(was[end])))
                return {};
            return charsOf(before.text(), start, word.size());
        }

        struct KeyInWord {
            std::string word;     // the word before the key
            std::string shown;    // the word with the key, as the field now has it
            size_t      tail = 0; // letters of the word after the key
        };

        // The word that key was typed into, when after shows before with just key added there; nothing
        // when the key went anywhere else, such as over a selection the app hides. Only a click can put
        // the key inside a word. GTK 3 reports no click, so without one or a backspace the app must have
        // reported after the previous key and the key must land away from that report's cursor.
        KeyInWord wordAroundKey(const Surrounding& before, const Surrounding& after, const std::string& key, bool clicked, bool backspaced, bool reportedSinceKey) {
            if (before.anchor() != before.cursor() || after.anchor() != after.cursor() || after.text().size() != before.text().size() + key.size())
                return {};
            if (!clicked && !backspaced && !reportedSinceKey)
                return {};
            const std::u32string was   = utf8::decode(before.text());
            const std::u32string typed = utf8::decode(key);
            if (after.cursor() < typed.size())
                return {};
            const size_t cursor = after.cursor() - typed.size();
            if (cursor > was.size())
                return {};
            if (!clicked && !backspaced && cursor == before.cursor())
                return {};
            std::u32string expected = was;
            expected.insert(cursor, typed);
            if (utf8::decode(after.text()) != expected)
                return {};
            size_t start = cursor;
            while (start > 0 && isWordChar(was[start - 1]))
                --start;
            size_t end = cursor;
            while (end < was.size() && isWordChar(was[end]))
                ++end;
            if (start == cursor || (end > cursor && !clicked) || (end - start == 1 && was[start] < 0x80))
                return {};
            return {.word = charsOf(before.text(), start, end - start), .shown = charsOf(after.text(), start, end - start + typed.size()), .tail = end - cursor};
        }
    } // namespace

    void TypingState::noteRetoneKey(uint32_t sym, uint32_t states, const std::string& keyUtf8, const std::optional<Surrounding>& preeditBefore) {
        if (bian())
            return;
        // A lagging report is fine here: only the text is compared, and the wait allows for it.
        const Field field = host_->field();
        if (!engine_->options().retoneSelection || outputCharset() != "Unicode" || field.password || ngosen::isGnomeSearch(field))
            return;
        // Only a key the engine keeps as typed goes to the app, which then types it over the selection.
        UniqueCPtr<char>  preedit(EnginePullPreedit(bambooEngine_.handle()));
        const std::string shown = preedit ? preedit.get() : "";
        if (shown.empty() || keyUtf8 != shown)
            return;
        // WPS's own fcitx4 module declares surrounding text but never sends any.
        const bool        inPreedit = preeditBefore.has_value();
        const Surrounding before    = !field.surroundingText ? Surrounding() : inPreedit ? *preeditBefore : host_->surrounding();
        if (!before.isValid() || before.text().empty()) {
            if (!inPreedit && ngosen::typesOverPrimarySelection(field))
                retoneAnnounced(sym, states, keyUtf8);
            return;
        }
        retoneKey_    = RetoneKey{.before           = before,
                                  .text             = shown,
                                  .sym              = sym,
                                  .states           = states,
                                  .afterClick       = clickBeforeKey_,
                                  .afterBackspace   = backspaceBeforeKey_,
                                  .reportedSinceKey = !keySinceReport_,
                                  .inPreedit        = inPreedit};
        retone_timer_ = host_->startTimer(monotonicUs() + RetoneReportUs, 0, [this](Timer&) {
            retoneKey_.reset();
            return false;
        });
    }

    void TypingState::dropSelectedGuesses(const Surrounding& before, bool deletesForward) {
        if (!before.isValid() || (before.anchor() == before.cursor() && !deletesForward))
            return;
        const std::u32string text = utf8::decode(before.text());
        size_t               from = std::min<size_t>(std::min(before.anchor(), before.cursor()), text.size());
        size_t               to   = std::min<size_t>(std::max(before.anchor(), before.cursor()), text.size());
        if (from == to && to < text.size())
            ++to;
        // Part of a word changed is the whole word changed.
        while (from > 0 && isWordChar(text[from - 1]))
            --from;
        while (to < text.size() && isWordChar(text[to]))
            ++to;
        EngineGuessChanged(bambooEngine_.handle(), charsOf(before.text(), from, to - from).c_str());
    }

    void TypingState::retoneAnnounced(uint32_t sym, uint32_t states, const std::string& keyUtf8) {
        if (bian())
            return;
        // The field cannot show which word the key replaced; the X server says what was selected.
        std::optional<std::string> word = std::exchange(selectedBeforeKey_, std::nullopt);
        if (!word)
            return;
        // A double click in WPS also selects the space after the word.
        const size_t end   = word->find_last_not_of(' ');
        std::string  after = end == std::string::npos ? std::string() : word->substr(end + 1);
        word->resize(word->size() - after.size());
        EngineGuessChanged(bambooEngine_.handle(), word->c_str());
        if (isRetonable(utf8::decode(*word)))
            offerRetone(*word, keyUtf8, 0, sym, states, keyUtf8, std::move(after));
    }

    void TypingState::noteBackspaceRun(const KeyPress& keyEvent, const Surrounding& before) {
        if (!key::isBackspace(keyEvent.sym()) || keyEvent.hasModifier() || keyEvent.accepted() || !before.isValid() || before.cursor() != before.anchor()) {
            backspaceRun_.reset();
            return;
        }
        if (!backspaceRun_)
            backspaceRun_ = BackspaceRun{utf8::decode(before.text()), before.cursor(), 0, 0};
        ++backspaceRun_->count;
        backspaceRun_->lastUs = monotonicUs();
    }

    namespace {
        bool isCombining(char32_t c) {
            return c >= 0x300 && c <= 0x36F;
        }

        // One Backspace may erase an emoji or a letter with all its marks, so the count tells nothing there.
        bool isErasedAlone(char32_t c) {
            return c < 0x300 || (c >= 0x1E00 && c <= 0x1EFF) || (c >= 0x2010 && c <= 0x2027);
        }
    } // namespace

    void TypingState::noteRepeatedText(const Surrounding& now) {
        if (host_->field().hidesText()) {
            lastPlainReport_.reset();
            return;
        }
        // The repeats stay after a selection or a change of focus, so the text on both sides of those is compared.
        if (!now.isValid() || now.cursor() != now.anchor())
            return;
        const std::u32string text   = utf8::decode(now.text());
        const size_t         cursor = std::min<size_t>(now.cursor(), text.size());
        if (lastPlainReport_ && lastPlainReport_->text == text && lastPlainReport_->cursor == cursor)
            return;
        const size_t repeated = std::exchange(repeatedLetters_, 0);
        const auto   last     = std::exchange(lastPlainReport_, PlainReport{text, cursor});
        if (!last)
            return;
        const auto& [before, at] = *last;
        const size_t added       = text.size() > before.size() ? text.size() - before.size() : 0;
        if (added > 0 && added <= at && text == before.substr(0, at) + before.substr(at - added)) {
            if (cursor + added == at) {
                repeatedLetters_ = added;
                return;
            }
            // The cursor going back is not always reported.
            if (cursor == at && onlyRepeatsAfter_)
                return;
        }
        if (text == before && cursor == at + repeated && !keySinceReport_ && !g_mouse_clicked.load(std::memory_order_acquire)) {
            // Letters added behind the cursor as it goes back over the same ones and on again are no edit a person can make.
            // Inside a line they go to its end, which looks the same when only the letter typed follows.
            if (text.compare(cursor + repeated, repeated, text, cursor, repeated) != 0)
                onlyRepeatsAfter_ = true;
            return;
        }
        // Typing and erasing leave what follows the cursor; anything else but our own edit may have moved it.
        if (text.substr(cursor) != before.substr(at) && unreportedCommitLength_ == 0)
            onlyRepeatsAfter_ = false;
    }

    std::string TypingState::wordErasedBackTo(uint32_t sym, uint32_t states) const {
        if (bian())
            return {};
        if ((states & (modifier::Ctrl | modifier::Alt | modifier::Super)) != 0U || !backspaceBeforeKey_ || !backspaceRun_ || g_mouse_clicked.load(std::memory_order_acquire) ||
            outputCharset() != "Unicode")
            return {};
        const Field field = host_->field();
        if (field.password || field.hidesText() || showsNoTypedText(field) || isGnomeSearch(field) || !field.surroundingText || surroundingUntrusted() || cellKeepsOwnText())
            return {};
        const std::string key = host_->keyText(sym);
        if (key.size() != 1 || !isWordChar(static_cast<unsigned char>(key[0])))
            return {};
        const Surrounding   s   = host_->surrounding();
        const BackspaceRun& run = *backspaceRun_;
        if (!s.isValid() || s.cursor() != s.anchor() || s.cursor() + run.count != run.cursor || run.cursor > run.text.size() || isAddressBar(s))
            return {};
        // A late report, another field or text the app added differs from the letters erased.
        const std::u32string text = utf8::decode(s.text());
        if (text != run.text.substr(0, s.cursor()) + run.text.substr(run.cursor) || (!onlyRepeatsAfter_ && s.cursor() < text.size() && isWordChar(text[s.cursor()])))
            return {};
        if (!std::all_of(run.text.begin() + s.cursor(), run.text.begin() + run.cursor, isErasedAlone))
            return {};
        size_t start = s.cursor();
        while (start > 0 && isWordChar(text[start - 1]))
            --start;
        if (start > 0 && isCombining(text[start - 1]))
            return {};
        const std::u32string letters = text.substr(start, s.cursor() - start);
        if (!isRetonable(letters))
            return {};
        std::string word      = charsOf(s.text(), start, letters.size());
        const bool  toneStays = !engine_->options().retoneSelection && inRawWord(text.substr(0, start));
        return keyChangesWord(word, sym, states, toneStays) ? word : std::string();
    }

    // A plain word is its own keys, so it may take any letter. One with marks could lose them if the word
    // came to be shown as typed.
    bool TypingState::keyChangesWord(const std::string& word, uint32_t sym, uint32_t states, bool toneStays) const {
        CGoObject engine(newBambooEngine());
        setOption(engine.handle());
        EngineRebuildFromText(engine.handle(), word.c_str());
        EngineProcessKeyEvent(engine.handle(), sym, states);
        const UniqueCPtr<char> preedit(EnginePullPreedit(engine.handle()));
        const std::string      shown = preedit ? preedit.get() : "";
        if (toneStays && withoutToneMark(shown) == withoutToneMark(word))
            return false;
        const size_t length = utf8::length(word);
        if (length == word.size())
            return true;
        if (shown == word || utf8::length(shown) != length)
            return false;
        // The end of the word restores one that is not Vietnamese, without the marks it had.
        EngineProcessKeyEvent(engine.handle(), key::space, 0);
        const UniqueCPtr<char> committed(EnginePullCommit(engine.handle()));
        return committed && shown + " " == committed.get();
    }

    // A click we miss would leave us changing text elsewhere, so such a field needs a sure sign of each one.
    bool TypingState::followsRecentText() const {
        const Field field       = host_->field();
        const bool  terminal    = inOwnTerminal();
        const bool  showsNoText = !field.surroundingText || (reportsNoTypedText(field) && !sinceFocus_.seenText) || (terminal && host_->surrounding().text().empty());
        return mode() == Mode::Sen && showsNoText && !field.password && !field.url && !selectsOverAutocompletion(field) && !isGnomeSearch(field) && !field.hidesText() &&
            !hiddenInput_ && (!terminal || (!escapedInLine_ && !keysUnedited_)) && !inEditorTerminal() && !vimOn() && outputCharset() == "Unicode" &&
            engine_->seesClicksIn(field) && !needEngineReset.load(std::memory_order_acquire) && !g_mouse_clicked.load(std::memory_order_acquire);
    }

    bool TypingState::inOwnTerminal() const {
        const Field field = host_->field();
        return field.terminal || runsShellOnPty(field);
    }

    // Before the key goes on, so that the terminal reading it can be told from the ones read earlier.
    void TypingState::noteTerminalKey(const KeyPress& keyEvent) {
        if (!inOwnTerminal())
            return;
        const bool ctrl = (keyEvent.states() & modifier::Ctrl) != 0U;
        // Shells and AI agents can have a vi mode, where letters after Escape are commands.
        if (keyEvent.sym() == key::Escape || (ctrl && keyEvent.sym() == key::bracketleft)) {
            escapedInLine_   = true;
            searchesHistory_ = false;
        } else if (keyEvent.sym() == key::Return || keyEvent.sym() == key::KP_Enter)
            escapedInLine_ = std::exchange(searchesHistory_, false);
        else if (escapedInLine_ && (keyEvent.sym() == '/' || keyEvent.sym() == '?'))
            searchesHistory_ = true; // Enter ends the search but stays among the commands.
        if (mode() != Mode::Sen && mode() != Mode::Preedit) {
            // Keys typed in English are not followed to the terminal they went to.
            terminalsBeforeKeys_.reset();
            return;
        }
        // A shortcut or a click may have switched to another tab or pane.
        const bool afterSwitch = !terminalsBeforeKeys_ || afterShortcut_;
        const bool newTerminal = afterSwitch || g_mouse_clicked.load(std::memory_order_acquire);
        keysUnedited_          = engine_->terminalReadsKeysUnedited(afterSwitch);
        afterShortcut_         = keyEvent.hasModifier();
        // The prompt shown next has none of these letters.
        if (keysUnedited_)
            recentWordUnsure_ = true;
        // Even when clicks are not seen yet: GNOME's extension only starts telling them at this key.
        const auto terminals = newTerminal ? engine_->terminalReads() : std::vector<TerminalRead>();
        if (!terminalsBeforeKeys_)
            terminalsBeforeKeys_ = terminals;
        engine_->watchTerminalReads(this, newTerminal ? &terminals : nullptr);
        followTerminalKey(keyEvent, newTerminal);
    }

    void TypingState::noteRecentText(const KeyPress& keyEvent, const std::string& wordBefore) {
        constexpr size_t MaxBytes = 400;
        const bool       known    = !recentWordUnsure_ && followsRecentText() && !keyEvent.hasModifier() && buffered_keys_.empty() &&
            (key::isBackspace(keyEvent.sym()) ? eraseFromRecentText(keyEvent, wordBefore) : addToRecentText(keyEvent, wordBefore));
        if (!known) {
            keepRecentWordStart();
            recentText_.clear();
            // After an arrow, Enter or a shortcut a word starts anew, as it does for the engine.
            recentTextWhole_ = recentTextWhole_ || keyEvent.hasModifier() || !(typesText(keyEvent, keyEvent.sym()) || key::isBackspace(keyEvent.sym()));
        }
        // Backspace can empty our word while the app still shows some of it.
        if (oldPreBuffer_.empty() && !editInFlight() && !key::isBackspace(keyEvent.sym()))
            recentWordUnsure_ = false;
        // Only the words near the end can be erased back to, so the rest is dropped a word at a time.
        if (recentText_.size() > MaxBytes)
            recentText_.erase(0, recentText_.find(' ', recentText_.size() - MaxBytes));
        // A password must not stay in memory.
        recentOpenWord_ = followsRecentText() ? oldPreBuffer_ : std::string();
        recentTextAtUs_ = monotonicUs();
    }

    // Forgets the words but keeps the space or symbol the next word starts after.
    void TypingState::keepRecentWordStart() {
        const std::u32string text = utf8::decode(recentText_);
        if (text.empty())
            return;
        recentText_      = isWordChar(text.back()) ? std::string() : charsOf(recentText_, text.size() - 1, 1);
        recentTextWhole_ = false;
    }

    bool TypingState::addToRecentText(const KeyPress& keyEvent, const std::string& wordBefore) {
        const std::string text = host_->keyText(keyEvent.sym());
        if (!typesText(keyEvent, keyEvent.sym()) || text.empty())
            return false;
        if (!oldPreBuffer_.empty())
            return true;
        if (lastWord_.empty() && (!wordBefore.empty() || keyEvent.accepted()))
            return false;
        const std::string    added = lastWord_.empty() ? text : lastWord_;
        const std::u32string shown = utf8::decode(recentText_ + added);
        // A symbol after a word may accept what an editor suggests, as . does in VS Code, so the word before it is unsure.
        const bool afterWord = shown.size() > 1 && isWordChar(shown[shown.size() - 2]);
        recentText_ += added;
        if (shown.back() != ' ' && !isWordChar(shown.back()) && afterWord)
            keepRecentWordStart();
        return added.find('\n') == std::string::npos;
    }

    bool TypingState::eraseFromRecentText(const KeyPress& keyEvent, const std::string& wordBefore) {
        if (keyEvent.accepted())
            return false;
        // A wide caret is a selection, such as a suggested rest of the word, which this Backspace erases instead.
        // A terminal draws a block over the next character.
        const Field field = host_->field();
        if (!inOwnTerminal() && field.caretWidth > 2 && field.caretWidth * 8 > field.caretHeight)
            return false;
        if (!wordBefore.empty()) {
            std::string shown = wordBefore;
            utf8::eraseLastCodepoint(shown);
            // The app erased one letter; the engine may also have moved the tone mark.
            recentWordUnsure_ = shown != oldPreBuffer_;
            return !recentWordUnsure_;
        }
        const std::u32string text = utf8::decode(recentText_);
        if (!text.empty() && !isErasedAlone(text.back()))
            return false;
        utf8::eraseLastCodepoint(recentText_);
        // Backspace may have reopened the last word, which is then no longer before the open one.
        if (!isEndsWith(recentText_, oldPreBuffer_)) {
            recentWordUnsure_ = true;
            return false;
        }
        recentText_.resize(recentText_.size() - oldPreBuffer_.size());
        return true;
    }

    std::string TypingState::recentWordErasedBackTo(uint32_t sym, uint32_t states) const {
        // BiAn opens its own words again, and its keys spell another word than these letters.
        if (bian())
            return {};
        const std::string key = host_->keyText(sym);
        if ((states & (modifier::Ctrl | modifier::Alt | modifier::Super)) != 0U || !backspaceBeforeKey_ || !followsRecentText() || key.size() != 1 ||
            !isWordChar(static_cast<unsigned char>(key[0])))
            return {};
        const std::u32string text  = utf8::decode(recentText_);
        size_t               start = text.size();
        while (start > 0 && isWordChar(text[start - 1]))
            --start;
        // Behind a symbol it may be part of a path or a command, which stays as typed.
        if (start > 0 ? text[start - 1] != ' ' : !recentTextWhole_)
            return {};
        const std::u32string letters = text.substr(start);
        if (!isRetonable(letters))
            return {};
        const std::string word = charsOf(recentText_, start, letters.size());
        if (!keyChangesWord(word, sym, states))
            return {};
        // Asked last, since it looks at every process.
        return !inOwnTerminal() || (terminalsBeforeKeys_ && engine_->keysReachLineEditor(this, *terminalsBeforeKeys_)) ? word : std::string();
    }

    void TypingState::reopenWordErasedBackTo(uint32_t sym, uint32_t states) {
        const bool        fromMemory = !recentText_.empty();
        const std::string word       = fromMemory ? recentWordErasedBackTo(sym, states) : wordErasedBackTo(sym, states);
        if (word.empty())
            return;
        // A new tone alone is offered as a retone, which Tab or Esc takes back. That deletes right after the key
        // shows, which VS Code drops while it still reports the letter. With retoning off nothing offers it.
        const std::string toned = retoned(word, sym, states);
        if (engine_->options().retoneSelection && !fromMemory && !onlyRepeatsAfter_ && !toned.empty() && toned != word && withoutToneMark(toned) == withoutToneMark(word))
            return;
        EngineReopenCommitted(bambooEngine_.handle(), word.c_str());
        const UniqueCPtr<char> shown(EnginePullPreedit(bambooEngine_.handle()));
        if (shown && word == shown.get()) {
            oldPreBuffer_ = word;
            hasHistory_   = true;
            if (fromMemory)
                recentText_.resize(recentText_.size() - word.size());
        } else
            EngineResetBetweenWords(bambooEngine_.handle());
    }

    void TypingState::forgetSelection() {
        selectedBeforeKey_.reset();
        host_->takeSelection();
    }

    void TypingState::offerRetone(const std::string& word, std::string typed, size_t tail, uint32_t sym, uint32_t states, const std::string& key, std::string after) {
        const std::string toned = retoned(word, sym, states);
        if (toned.empty() || toned == word || withoutToneMark(toned) != withoutToneMark(word))
            return;
        NGOSEN_INFO("Retone: " + logged(word) + " -> " + logged(toned));
        Retype retype{.typed = std::move(typed), .marked = toned, .atOnce = true, .retone = true, .inWord = tail > 0, .key = key, .after = std::move(after)};
        if (tail > 0) {
            retoneAtWordEnd(tail, std::move(retype));
            return;
        }
        retype_ = std::move(retype);
        applyRetypeSoon(host_->translate("Tab or Esc: put back the key"));
    }

    void TypingState::dropRetoneKey() {
        retoneKey_.reset();
        retoneMove_.reset();
        retone_timer_.reset();
    }

    void TypingState::retoneAtWordEnd(size_t tail, Retype retype) {
        const Surrounding at = host_->surrounding();
        retoneMove_          = RetoneMove{.text = at.text(), .cursor = at.cursor() + tail, .retype = std::move(retype)};
        for (size_t i = 0; i < tail; ++i)
            forwardTap(EditKey::Right);
        // A field that never shows the cursor there keeps the key as typed.
        retone_timer_ = host_->startTimer(monotonicUs() + RetoneReportUs, 0, [this](Timer&) {
            NGOSEN_DEBUG("Retone: the cursor never reached the word's end");
            retoneMove_.reset();
            return false;
        });
    }

    void TypingState::checkRetoneReport() {
        if (retoneMove_) {
            const Surrounding at = host_->surrounding();
            if (at.text() != retoneMove_->text || at.cursor() != retoneMove_->cursor || at.anchor() != at.cursor())
                return;
            retype_ = std::move(retoneMove_->retype);
            dropRetoneKey();
            applyRetypeSoon(host_->translate("Tab or Esc: put back the key"));
            return;
        }
        if (!retoneKey_)
            return;
        const Surrounding after = host_->surrounding();
        // Firefox repeats the old state before the new one.
        if (after == retoneKey_->before)
            return;
        if (retype_)
            return;
        if (retoneKey_->inPreedit) {
            retonePreedit(after);
            return;
        }
        // The replaced word is at least two bytes and the key one, so the text has to get shorter.
        // An app may report the deletion and the key separately.
        const bool  shorter = after.text().size() < retoneKey_->before.text().size();
        std::string word    = shorter ? replacedWord(retoneKey_->before, after, retoneKey_->text) : std::string();
        std::string typed   = retoneKey_->text;
        size_t      tail    = 0;
        // A click or backspace leaves nothing selected, so the key lands in the word.
        if (word.empty()) {
            const KeyInWord found = wordAroundKey(retoneKey_->before, after, retoneKey_->text, retoneKey_->afterClick, retoneKey_->afterBackspace, retoneKey_->reportedSinceKey);
            word                  = found.word;
            typed                 = found.shown;
            tail                  = found.tail;
        }
        if (word.empty())
            return;
        // Retoned or typed over, the word no longer shows as Đoán dấu left it.
        EngineGuessChanged(bambooEngine_.handle(), word.c_str());
        const RetoneKey key = std::move(*retoneKey_);
        dropRetoneKey();
        offerRetone(word, typed, tail, key.sym, key.states, key.text);
    }

    // GTK 4 erases a selection once the preedit shows, so the report tells which word the key went over,
    // whatever the report before the key showed.
    void TypingState::retonePreedit(const Surrounding& after) {
        const std::string word = replacedWord(retoneKey_->before, after, "");
        if (word.empty())
            return;
        EngineGuessChanged(bambooEngine_.handle(), word.c_str());
        const RetoneKey key = std::move(*retoneKey_);
        dropRetoneKey();
        const std::string toned = retoned(word, key.sym, key.states);
        if (toned.empty() || toned == word || withoutToneMark(toned) != withoutToneMark(word))
            return;
        // Not from inside the report being handled, which the app may still be waiting on.
        // Any key, reset or focus change drops the timer, so the preedit still shows the key alone.
        retone_timer_ = host_->startTimer(monotonicUs(), 0, [this, key, word, toned](Timer&) {
            // Typed again over the word, so the tone key once more undoes it as it would have.
            EngineRebuildFromText(bambooEngine_.handle(), word.c_str());
            EngineProcessKeyEvent(bambooEngine_.handle(), key.sym, key.states);
            UniqueCPtr<char> shown(EnginePullPreedit(bambooEngine_.handle()));
            if (!shown || toned != shown.get()) {
                EngineRebuildFromText(bambooEngine_.handle(), key.text.c_str());
                return false;
            }
            NGOSEN_INFO("Retone in the preedit: " + logged(word) + " -> " + logged(toned));
            preeditRetone_ = PreeditRetone{.sym = key.sym, .key = key.text, .toned = toned};
            host_->showPreedit(toned, false);
            host_->refreshPreedit();
            host_->setStatus(host_->translate("The tone key again: put back the key"));
            host_->refreshPanel();
            return false;
        });
    }

    // As after a retone in Sen; the engine would instead undo the tone and keep the key after the word.
    bool TypingState::putBackPreeditKey(ngosen::KeyPress& keyEvent, uint32_t sym) {
        if (keyEvent.isRelease() || keyEvent.isModifier())
            return false;
        const std::optional<PreeditRetone> retone = std::exchange(preeditRetone_, std::nullopt);
        // Ctrl+S is Save, not the tone key again.
        if (!retone || sym != retone->sym || keyEvent.hasModifier())
            return false;
        UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
        if (!preedit || retone->toned != preedit.get())
            return false;
        NGOSEN_INFO("Put back the key in the preedit");
        EngineRebuildFromText(bambooEngine_.handle(), retone->key.c_str());
        keyEvent.accept();
        host_->resetPanel();
        host_->showPreedit(retone->key, false);
        host_->refreshPreedit();
        host_->refreshPanel();
        return true;
    }

    bool TypingState::handleKeyAfterRetone(ngosen::KeyPress& keyEvent) {
        // Another tone key fixes the tone again; s, r and x also start words, so any other letter
        // means the selection was being typed over and the key goes back.
        const bool deleting = is_deleting_.load(std::memory_order_acquire);
        // The tone key twice undoes it, as typing it twice does in a word.
        const std::string key = host_->keyText(keyEvent.sym());
        if (!deleting && !key.empty() && key == retype_->key) {
            keyEvent.accept();
            applyRetype();
            return true;
        }
        const std::string& shown = retype_->marked;
        const std::string  toned = deleting ? std::string() : retoned(shown, keyEvent.sym(), keyEvent.states());
        if (!toned.empty() && toned != shown && withoutToneMark(toned) == withoutToneMark(shown)) {
            keyEvent.accept();
            NGOSEN_INFO("Retone: " + logged(shown) + " -> " + logged(toned));
            if (replaceRetyped(shown + retype_->after, toned + retype_->after))
                retype_->marked = toned;
            return true;
        }
        reopenTypedKey();
        return false;
    }

    std::string TypingState::retoned(const std::string& word, uint32_t sym, uint32_t states) const {
        // Its own engine, so the one typing in the field keeps the key whatever the user does next.
        CGoObject engine(newBambooEngine());
        setOption(engine.handle());
        EngineRebuildFromText(engine.handle(), word.c_str());
        EngineProcessKeyEvent(engine.handle(), sym, states);
        UniqueCPtr<char> early(EnginePullCommit(engine.handle()));
        if (early && *early.get() != 0)
            return {};
        // Ending the word applies the user's restore of invalid words, as typing it would.
        EngineProcessKeyEvent(engine.handle(), key::space, 0);
        UniqueCPtr<char> commit(EnginePullCommit(engine.handle()));
        std::string      toned = commit ? commit.get() : "";
        if (toned.empty() || toned.back() != ' ')
            return {};
        toned.pop_back();
        return toned;
    }

} // namespace ngosen
