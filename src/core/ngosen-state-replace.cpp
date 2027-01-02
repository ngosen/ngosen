/*
 * SPDX-FileCopyrightText: 2022-2022 CSSlayer <wengxt@gmail.com>
 * SPDX-FileCopyrightText: 2025 Võ Ngô Hoàng Thành <thanhpy2009@gmail.com>
 * SPDX-FileCopyrightText: 2026 Nguyễn Hoàng Kỳ  <nhktmdzhg@gmail.com>
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 *
 */
// TypingState: replacing the typed word in the app, by backspaces or by selecting over it.
#include "ngosen-state.h"

#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-keysym.h"
#include "ngosen-log.h"
#include "ngosen-strings.h"
#include "ngosen-surrounding-count.h"
#include "ngosen-utf8.h"
#include "ngosen-xtest.h"

#include <cstddef>
#include <algorithm>
#include <utility>
#include <string>
#include <vector>

namespace ngosen {

    // Gives up on a selection whose Shift release never comes back.
    constexpr uint64_t XTestSelectTimeoutUs = 500000;
    // A field that has not dropped focus this long after Shift is released keeps it.
    constexpr uint64_t SelectionBounceWaitUs = 150000;

    namespace {
        const char* matchName(SurroundingDeletion::Match match) {
            switch (match) {
                case SurroundingDeletion::Match::Fresh: return "current";
                case SurroundingDeletion::Match::OldTail: return "earlier";
                case SurroundingDeletion::Match::None: break;
            }
            return "unrelated";
        }

        // Firefox's address bar sets no Url flag and reports its autofill suffix as unselected, so
        // recognise it by shape: one line, and only URL characters after the cursor.
        bool isUrlChar(uint32_t c) {
            if ((c >= '0' && c <= '9') || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')) {
                return true;
            }
            switch (c) {
                case '-':
                case '.':
                case '_':
                case '~':
                case ':':
                case '/':
                case '?':
                case '#':
                case '[':
                case ']':
                case '@':
                case '!':
                case '$':
                case '&':
                case '\'':
                case '(':
                case ')':
                case '*':
                case '+':
                case ',':
                case ';':
                case '=':
                case '%': return true;
                default: return false;
            }
        }

        // LibreOffice reports a selection in place of the text around it, the cursor at its start. GTK
        // passes on no anchor, so there it looks like text after a cursor at the start.
        bool showsSelectionAlone(const ngosen::Surrounding& s) {
            return s.isValid() && s.cursor() == 0 && !s.text().empty() && (s.anchor() == 0 || s.anchor() == ngosen::utf8::length(s.text()));
        }

        // A selection running on to the end of the text starts at the cursor, as an autocompletion does.
        bool selectsToTheEnd(const ngosen::Surrounding& s) {
            return s.isValid() && s.anchor() > s.cursor() && s.anchor() == ngosen::utf8::length(s.text());
        }

        bool textAfterCursorLooksLikeUrl(const ngosen::Surrounding& s) {
            if (!s.isValid() || s.cursor() != s.anchor()) {
                return false;
            }
            const unsigned cursor = s.cursor();
            unsigned       i      = 0;
            size_t         after  = 0;
            for (char32_t c : ngosen::utf8::decode(s.text())) {
                if (c == U'\n') {
                    return false;
                }
                if (i >= cursor) {
                    if (!isUrlChar(c)) {
                        return false;
                    }
                    ++after;
                }
                ++i;
            }
            return after > 0;
        }
    } // namespace

    namespace {
        // The word being typed starts the field, so an extra backspace for a wrong autofill guess
        // deletes nothing. realtextLen is stale here after the address bar is cleared.
        bool onlyCurrentWordBeforeCursor(const ngosen::Surrounding& s, const std::string& buff) {
            if (!s.isValid() || buff.empty() || s.cursor() != ngosen::utf8::length(buff)) {
                return false;
            }
            const std::string& t = s.text();
            return t.size() > buff.size() && t.compare(0, buff.size(), buff) == 0;
        }

        bool onlyStaleCopy(const std::vector<std::string>& fails) {
            return std::all_of(fails.begin(), fails.end(),
                               [](const std::string& fail) { return fail == "no copy" || fail == "copy shows another word" || fail == "copy older than the last commit"; });
        }
    } // namespace

    bool TypingState::isAutofillCertain(const ngosen::Surrounding& s) {
        if (!s.isValid() || oldPreBuffer_.empty()) {
            return false;
        }

        const std::u32string u32Text         = ngosen::utf8::decode(s.text());
        const std::u32string u32OldPreBuffer = ngosen::utf8::decode(oldPreBuffer_);

        const unsigned int   cursor  = s.cursor();
        const unsigned int   anchor  = s.anchor();
        const size_t         textLen = u32Text.length();

        // Fix that surrounding text is delay update
        const size_t buffLen    = u32OldPreBuffer.length();
        const size_t pb         = u32Text.find(u32OldPreBuffer);
        size_t       rangeStart = static_cast<size_t>(cursor) >= buffLen ? static_cast<size_t>(cursor) - buffLen : 0;
        const bool   sameprefix = pb != std::u32string::npos && pb >= rangeStart && pb <= static_cast<size_t>(cursor);

        // Detect browser autofill/autocomplete suggestions via selection.
        if (cursor != anchor) {
            unsigned int selectionStart = std::min(anchor, cursor);
            unsigned int selectionEnd   = std::max(anchor, cursor);

            // Only consider it browser autofill if the selection starts at the cursor
            // and extends to the end of the line (common address bar behavior).
            if (selectionStart >= cursor || (selectionStart < cursor && selectionEnd > cursor)) {
                if (!sameprefix)
                    return false;
                // If the selection contains a newline, it's likely a multiline editor (AI ghost text),
                // not a single-line URL/Search bar.
                size_t p = u32Text.find(U'\n', selectionStart);
                return p == std::u32string::npos || p >= static_cast<size_t>(selectionEnd);
            }
        }

        if (textLen == static_cast<size_t>(cursor)) {
            realtextLen.store(textLen, std::memory_order_release);
            return false;
        }

        // Heuristic: rapid text growth in a single-line context.
        // Applied only when no newline is present after the cursor to distinguish from AI text in editors.
        // Gecko/Firefox: if buffLen > textLen, surrounding text is stale (async update race)
        if (buffLen > textLen) {
            return false;
        }
        if (textLen > static_cast<size_t>(cursor) + 1 && cursor == realtextLen.load(std::memory_order_acquire) && u32Text.find(U'\n', cursor) == std::u32string::npos && sameprefix)
            return true;

        for (auto v = realtextLen.load(std::memory_order_acquire); v < cursor && !realtextLen.compare_exchange_weak(v, cursor, std::memory_order_acq_rel);)
            ;
        return false;
    }

    // The wait returns to the event loop, so focus can move while a commit is pending. deactivate()
    // clears is_deleting_ and a later timer would drop the text, so commit now.
    void TypingState::flushPendingReplacement() {
        // Held keys stay too: focus bouncing after the edit comes back, and the keys land then.
        if (!surr_wait_.pending) {
            return;
        }
        // Committing before a timer-only wait ends would land before the backspaces. The focus loss is
        // usually Chromium X11 bouncing focus, so let the timer commit.
        if (surr_wait_.timerOnly) {
            return;
        }
        // Committing now would be lost; a field that empties itself refocuses within a few ms (#93),
        // and under GNOME an editor that redraws after our backspaces does too (#175).
        if (ngosen::dropsCommitsWithoutFocus(host_->field()) || ngosen::surroundingTextLags(host_->field())) {
            return;
        }
        finishReplacement("focus lost", false);
    }

    namespace {
        // The Messenger composer has "\n\n" right after the cursor, or is just "\n" when empty.
        bool looksLikeMessengerComposer(const ngosen::Surrounding& s) {
            if (!s.isValid()) {
                return false;
            }
            const std::string& t = s.text();
            if (t == "\n") {
                return true;
            }
            auto it = t.begin();
            for (unsigned int i = 0; i < s.cursor() && it != t.end(); ++i) {
                it = ngosen::utf8::nextChar(it, t.end());
            }
            return std::string(it, t.end()) == "\n\n";
        }

        // Facebook composers (message and post box) report text ending in "\n\n" wherever the cursor
        // is, or just "\n" when empty. Check the whole field so mid-text edits match too.
        bool looksLikeFacebookComposer(const ngosen::Surrounding& s) {
            if (!s.isValid()) {
                return false;
            }
            const std::string& t = s.text();
            return t == "\n" || (t.size() >= 2 && t.compare(t.size() - 2, 2, "\n\n") == 0);
        }

        // No space or newline before the cursor: the first word of the message is being typed.
        bool isFirstWordOfMessage(const ngosen::Surrounding& s) {
            const std::string& t   = s.text();
            auto               end = t.begin();
            for (unsigned int i = 0; i < s.cursor() && end != t.end(); ++i) {
                end = ngosen::utf8::nextChar(end, t.end());
            }
            return std::find_if(t.begin(), end, [](char c) { return c == ' ' || c == '\n'; }) == end;
        }
    } // namespace

    void TypingState::deliverAfterDeletion(const char* reason, bool fromTimer) {
        surr_wait_.deletionShown    = true;
        sinceFocus_.showedBackspace = true;
        if (deferLaggingCommit(reason))
            return;
        finishReplacement(reason, fromTimer);
    }

    void TypingState::noteWaitOutcome(const char* reason) {
        const auto elapsedMs = (ngosen::monotonicUs() - surr_wait_.startedAt) / 1000;
        NGOSEN_INFO("Surr wait " + std::string(reason) + " after " + std::to_string(elapsedMs) + " ms");
        // A send that failed started no wait, and the start time left belongs to an earlier edit.
        engine_->recorder().add("wait", surr_wait_.pending ? std::string(reason) + " after " + std::to_string(elapsedMs) + " ms" : std::string(reason));
        if (std::string(reason) == "timeout") {
            surr_snapshot_trusted_ = false;
            ++surr_timeout_streak_;
            if (surr_wait_.eventCount == 0 && ngosen::surroundingTextLags(host_->field()) && ++surr_silent_streak_ >= 2 && !surr_silent_) {
                surr_silent_ = true;
                NGOSEN_INFO("Surr silent: use the timed wait");
            }
            // Frozen means at least two events, all identical to the send-time snapshot. A Firefox that
            // is merely lagging usually sends nothing or a snapshot that is still moving.
            if (surr_wait_.eventCount >= 2 && !surr_wait_.sawOtherSnapshot && surr_wait_.sentSnapshotFresh) {
                if (++surr_frozen_streak_ >= 2 && !surr_frozen_) {
                    surr_frozen_             = true;
                    surr_frozen_probe_count_ = 0;
                    NGOSEN_INFO("Surr frozen: stop waiting");
                }
            } else {
                surr_frozen_streak_ = 0;
            }
        } else if (std::string(reason) == "event" || std::string(reason) == "threshold") {
            unconfirmedBackspacesUs_ = 0;
            surr_snapshot_trusted_   = true;
            surr_timeout_streak_     = 0;
            surr_frozen_streak_      = 0;
            if (surr_frozen_) {
                surr_frozen_ = false;
                NGOSEN_INFO("Surr frozen: resume waiting");
            }
        }
    }

    std::unique_ptr<ngosen::Timer> TypingState::startWaitTimer(uint64_t deadlineUs, std::function<bool(ngosen::Timer&)> onTime) {
        // Accuracy 0 means sd-event's default 250 ms slack, so pass 1 ms.
        return host_->startTimer(deadlineUs, 1000, [this, onTime = std::move(onTime)](ngosen::Timer& t) {
            running_timer_  = &t;
            const bool keep = onTime(t);
            running_timer_  = nullptr;
            return keep && retired_timer_.get() != &t;
        });
    }

    void TypingState::replaceTimer(std::unique_ptr<ngosen::Timer>& slot, std::unique_ptr<ngosen::Timer> next) {
        if (slot && slot.get() == running_timer_)
            retired_timer_ = std::move(slot);
        else if (retired_timer_ && retired_timer_.get() != running_timer_)
            retired_timer_.reset();
        slot = std::move(next);
    }

    bool TypingState::waitsForFieldToDeclare(const char* reason) const {
        const std::string why = reason;
        return backspacesToUndeclaredAt_ != 0 && why != "focus lost" && why != "backspaces not sent" && !host_->field().surroundingText && host_->hasFocus() &&
            ngosen::monotonicUs() - backspacesToUndeclaredAt_ < UndeclaredFieldWaitUs;
    }

    void TypingState::finishReplacement(const char* reason, bool fromTimer) {
        waitsForDeclaredText_ = waitsForFieldToDeclare(reason);
        if (waitsForDeclaredText_) {
            surr_wait_.pending      = true;
            surr_wait_.timerOnly    = true;
            surr_wait_.focusRetries = 0;
            replaceTimer(settle_timer_, startWaitTimer(ngosen::monotonicUs() + 2000, [this](ngosen::Timer& t) { return onTimedWaitTimer(t); }));
            return;
        }
        backspacesToUndeclaredAt_ = 0;
        noteWaitOutcome(reason);
        logReplaceEnd(reason);
        if (backspaceCheck_ && backspaceCheck_->stage == BackspaceCheck::Stage::Deleting) {
            if (std::string(reason) == "focus lost" || std::string(reason) == "backspaces not sent")
                dropBackspaceCheck();
            else
                backspaceCheck_->stage = BackspaceCheck::Stage::Finished;
        }
        surr_wait_.pending   = false;
        surr_wait_.timerOnly = false;
        if (!fromTimer)
            replaceTimer(surr_wait_.timer);
        // A previous replacement still waiting for its turn goes out first, keeping the text in order.
        flushDeferredCommit();
        // wlroots drops a commit sent while the app's report is still arriving, as answering an old state.
        // Focus loss is not inside a key event, and the field is going away, so it commits at once.
        const bool defer = (host_->field().frontend == "dbus" || std::string(reason) == "event") && std::string(reason) != "focus lost";
        if (defer)
            deferCommit();
        std::string text         = defer ? std::string() : std::move(pending_commit_string_);
        expected_backspaces_     = 0;
        current_backspace_count_ = 0;
        pending_commit_string_.clear();
        is_deleting_.store(false);
        if (!defer) {
            replayBufferedKeys(std::move(text));
        }
    }

    void TypingState::deferCommit() {
        // An app sends a few state updates in a row for one deletion, and the commit has to follow the last.
        const uint64_t holdUs         = ngosen::commitCanCrossStateUpdate(host_->field()) ? ReportBurstUs : 0;
        deferred_commit_.text         = pending_commit_string_;
        deferred_commit_.pending      = true;
        deferred_commit_.focusRetries = 0;
        deferred_commit_.timer        = host_->startTimer(ngosen::monotonicUs() + holdUs, 0, [this, holdUs](ngosen::Timer& t) {
            // A commit into a field without focus is lost, and a field that bounces is back within a few ms.
            if (holdUs > 0 && !host_->hasFocus() && ++deferred_commit_.focusRetries <= 5) {
                t.rearm(ngosen::monotonicUs() + 2000);
                return true;
            }
            flushDeferredCommit();
            return false; // never reset a timer from inside its own callback
        });
    }

    void TypingState::flushDeferredCommit() {
        if (!deferred_commit_.pending) {
            return;
        }
        deferred_commit_.pending = false;
        std::string text         = std::move(deferred_commit_.text);
        deferred_commit_.text.clear();
        replayBufferedKeys(std::move(text));
    }

    void TypingState::sendSelectKeys(int charCount) const {
        sendBackspaceKeys(-charCount);
    }

    void TypingState::selectAndOvertype(const std::string& addedPart, int charCount, bool viaXTest) {
        is_deleting_.store(true, std::memory_order_release);
        overtype_.viaXTest       = viaXTest;
        overtype_.shiftReleased  = false;
        overtype_.focusBounced   = false;
        pending_commit_string_   = addedPart;
        expected_backspaces_     = 0;
        current_backspace_count_ = 0;
        overtype_.charCount      = charCount;
        overtype_.pending        = true;
        {
            const auto snapshot    = host_->surrounding();
            overtype_.hadSnapshot  = snapshot.isValid();
            overtype_.cursorBefore = overtype_.hadSnapshot ? snapshot.cursor() : 0;
        }
        overtype_.startedAt      = ngosen::monotonicUs();
        overtype_.watching       = true;
        const uint64_t timeoutUs = viaXTest ? XTestSelectTimeoutUs : 150000ULL;
        overtype_.timer          = host_->startTimer(overtype_.startedAt + timeoutUs, 1000, [this](ngosen::Timer& timer) {
            if (!overtype_.pending || !is_deleting_.load()) {
                return false;
            }
            if (!overtype_.shiftReleased) {
                abandonOvertype();
            } else if (overtype_.focusBounced || !ngosen::focusChangeShowsBrowserField(host_->field())) {
                finishOvertype("selection settled", true);
            } else if (const uint64_t deadline = overtype_.releasedAt + SelectionBounceWaitUs; ngosen::monotonicUs() < deadline) {
                timer.rearm(deadline);
                return true;
            } else {
                deleteOverIgnoredSelection();
            }
            return false;
        });
        // forwardKey does not carry Shift into the selection, so press the keys like a real keyboard.
        sendSelectKeys(charCount);
        NGOSEN_INFO("Select " + std::to_string(charCount) + " chars");
    }

    // The field did not report the selection in time. Do not type over it: the cursor has moved and
    // the text would land in the wrong place. Move the cursor back and drop this replacement; the
    // user loses one tone mark and sees it immediately.
    void TypingState::abandonOvertype() {
        const auto snapshot     = host_->surrounding();
        int        rightPresses = 1; // a real but unreported selection collapses with one Right
        if (overtype_.hadSnapshot && snapshot.isValid() && snapshot.cursor() == snapshot.anchor() &&
            snapshot.cursor() + static_cast<unsigned int>(overtype_.charCount) == overtype_.cursorBefore) {
            rightPresses = overtype_.charCount; // the field only moved the cursor, nothing selected
        }
        for (int i = 0; i < rightPresses; ++i) {
            forwardTap(ngosen::EditKey::Right);
        }
        NGOSEN_INFO("Overtype gave up after " + std::to_string((ngosen::monotonicUs() - overtype_.startedAt) / 1000) + " ms, moved cursor right " + std::to_string(rightPresses));
        logReplaceEnd("overtype gave up");
        overtype_.pending  = false;
        overtype_.viaXTest = false;
        pending_commit_string_.clear();
        expected_backspaces_     = 0;
        current_backspace_count_ = 0;
        hasHistory_              = false;
        ResetEngine(bambooEngine_.handle());
        oldPreBuffer_.clear();
        is_deleting_.store(false);
        // Keys typed during the wait are user input; the cursor is back, so replay them.
        replayBufferedKeys();
    }

    // Not the address bar, and a commit would not replace the selection there: delete like any page field.
    void TypingState::deleteOverIgnoredSelection() {
        NGOSEN_INFO("No focus change after selecting, deleting with backspaces");
        replace_wait_                   = "selection";
        field_keeps_focus_on_selection_ = true;
        overtype_.pending               = false;
        overtype_.viaXTest              = false;
        forwardTap(ngosen::EditKey::Right);
        expected_backspaces_     = static_cast<int>(ngosen::utf8::length(overtype_.deleted));
        deletedChars_            = expected_backspaces_;
        current_backspace_count_ = 0;
        const std::string added  = pending_commit_string_;
        deleteAndCommit(overtype_.deleted, added);
    }

    void TypingState::finishOvertype(const char* reason, bool fromTimer) {
        const auto elapsedMs = (ngosen::monotonicUs() - overtype_.startedAt) / 1000;
        NGOSEN_INFO("Overtype " + std::string(reason) + " after " + std::to_string(elapsedMs) + " ms");
        logReplaceEnd(reason);
        overtype_.pending  = false;
        overtype_.viaXTest = false;
        if (!fromTimer && overtype_.timer) {
            overtype_.timer.reset(); // never reset a timer from inside its own callback
        }
        std::string text = std::move(pending_commit_string_);
        pending_commit_string_.clear();
        expected_backspaces_     = 0;
        current_backspace_count_ = 0;
        is_deleting_.store(false);
        replayBufferedKeys(std::move(text));
    }

    void TypingState::deleteBeforeCursor(size_t chars) {
        flushComposedCommit();
        sentSteps_.clear();
        sinceFocus_.erasedSinceReport = -1;
        host_->deleteSurrounding(-static_cast<int>(chars), static_cast<unsigned int>(chars));
    }

    bool TypingState::editInFlight() const {
        return is_deleting_.load(std::memory_order_acquire) || edit_hold_ || longCommitWait_;
    }

    void TypingState::beginReplacement(const std::string& deletedPart, const std::string& addedPart) {
        // The deletion changes text we committed; the replacement's own commit is what to look for.
        commitNotSeen_.clear();
        current_backspace_count_ = 0;
        pending_commit_string_   = addedPart;
        expected_backspaces_     = static_cast<int>(ngosen::utf8::length(deletedPart));
        deletedChars_            = expected_backspaces_;
        editFocusOuts_           = 0;
        surr_wait_.deletionShown = false;
    }

    void TypingState::performReplacement(const std::string& word, const std::string& deletedPart, const std::string& addedPart) {
        NGOSEN_INFO("Perform replacement: " + logged(deletedPart) + " -> " + logged(addedPart)); //NOLINT
        completion_cleared_ = false;
        replacement_key_    = live_key_ ? *live_key_ : replayed_key_;
        checkFirstLetters();
        beginReplacement(deletedPart, addedPart);
        recordSendSnapshot(word, deletedPart);
        trackEarlierWords(word, addedPart);
        startReplaceLog("none");
        sinceFocus_.copyWaitsHeldBack = checksGetAnswered() ? 0 : sinceFocus_.copyWaitsHeldBack + 1;
        if (live_key_) {
            const bool forKey = waitsForKeyReport();
            if (forKey || waitsForCopy()) {
                replace_wait_ = forKey ? "key report" : "copy";
                startKeyReportWait(deletedPart, addedPart, !forKey);
                return;
            }
        } else if (replaying_ && !copyWaitTimedOut_ && waitsForCopy()) {
            // The commit just before this replayed key cannot be in the copy yet.
            replace_wait_ = "copy";
            startKeyReportWait(deletedPart, addedPart, true);
            return;
        }
        deleteAndCommit(deletedPart, addedPart);
    }

    // A BackSpace in the Chromium address bar would only remove the selected autocompletion. XTEST,
    // unlike forwardKey, keeps Shift, so widen the selection over the old text and type over both.
    bool TypingState::overtypeXTestUsable(const ReplaceRequest& request) {
        return xtestAvailable() && ngosen::selectsOverAutocompletion(host_->field()) && !field_keeps_focus_on_selection_ && !request.deleted.empty();
    }

    void TypingState::runOvertypeXTest(const ReplaceRequest& request) {
        overtype_.deleted = request.deleted;
        selectAndOvertype(request.added, static_cast<int>(ngosen::utf8::length(request.deleted)), true);
    }

    // Facebook composers only: other fields do not report a selection-only change, so the
    // overtype would time out and drop the tone mark.
    bool TypingState::overtypeUsable(const ReplaceRequest& request) {
        return engine_->options().messengerSelectOvertype && !ngosen::forwardsBackspaces(host_->field()) && !host_->field().sendsNoKeys && looksLikeFacebookComposer(request.copy);
    }

    void TypingState::runOvertype(const ReplaceRequest& request) {
        selectAndOvertype(request.added, static_cast<int>(ngosen::utf8::length(request.deleted)));
    }

    bool TypingState::delUsable(const ReplaceRequest& /*request*/) {
        return ngosen::erasesWithCommittedDel(host_->field());
    }

    void TypingState::runDel(const ReplaceRequest& /*request*/) {
        replaceThroughCommittedDel();
    }

    // Calc's AutoInput selects the rest of a word from its column, and LibreOffice then reports only that
    // selection, so the word cannot be edited through the text. A Backspace takes the completion alone.
    bool TypingState::completionClearUsable(const ReplaceRequest& request) {
        const Field field = host_->field();
        return !completion_cleared_ && field.surroundingText && !field.sendsNoKeys && !dropsForwardedKeys() && !oldPreBuffer_.empty() && completion_report_.isValid() &&
            request.copy == completion_report_;
    }

    // AutoInput shows its completion in the first report after a letter; a selection made with the mouse, or
    // an older report of the text after the cursor, comes with no letter.
    bool TypingState::completesLetter(const Surrounding& s) const {
        return ngosen::reportsSelectionAlone(host_->field()) && showsSelectionAlone(s) && keySinceReport_ && !(s == reportAtKey_) && passedLetter_ &&
            passedLetter_->key == keyCount_;
    }

    void TypingState::runCompletionClear(const ReplaceRequest& request) {
        completion_cleared_ = true;
        engine_->recorder().add("clear completion", "");
        NGOSEN_INFO("Take the selected completion away before the edit");
        forwardTap(ngosen::EditKey::BackSpace);
        startKeyReportWait(request.deleted, request.added, true);
        key_report_.key = replacement_key_;
    }

    void TypingState::keepWordUnderCompletion() {
        // A Space or a mark ends the word it would have edited, so the next word is typed as usual.
        if (belongsToRawWord(replacement_key_.sym, replacement_key_.state)) {
            keepWordRaw("the copy never showed it after the completion went");
        } else {
            ResetEngine(bambooEngine_.handle());
            hasHistory_ = false;
            oldPreBuffer_.clear();
        }
        pending_commit_string_ = host_->keyText(replacement_key_.sym);
        finishReplacement("completion stayed", false);
    }

    // Also logs a change of path, so it runs only once the ways before it were turned down.
    bool TypingState::surroundingUsable(const ReplaceRequest& request) {
        return deletesThroughSurrounding(request.copy);
    }

    void TypingState::runSurrounding(const ReplaceRequest& request) {
        is_deleting_.store(true, std::memory_order_release);
        replaceThroughSurrounding(request.copy);
    }

    bool TypingState::forwardedBackspacesUsable(const ReplaceRequest& /*request*/) {
        return ngosen::forwardsBackspaces(host_->field());
    }

    void TypingState::startBackspaces(const ReplaceRequest& request) {
        sentSteps_.clear();
        countBackspaces(request.copy);
        const bool undeclared     = !host_->field().surroundingText && sinceFocus_.lastPath == "surrounding";
        backspacesToUndeclaredAt_ = undeclared ? ngosen::monotonicUs() : 0;
        is_deleting_.store(true, std::memory_order_release);
        closeCheckBeforeOtherEdit();
        openBackspaceCheck(request);
        watchForStrayKey(request);
    }

    void TypingState::runForwardedBackspaces(const ReplaceRequest& request) {
        startBackspaces(request);
        replaceThroughForwardedKeys();
    }

    void TypingState::runSystemBackspaces(const ReplaceRequest& request) {
        startBackspaces(request);
        // Two presses are one deletion and the sentinel, and a swallowed sentinel leaves nothing to drop.
        pacing_.active   = expected_backspaces_ > 2 && ngosen::mayReadKeysPerFrame(host_->field()) && sinceFocus_.quickReplacements < QuickReplacementsToTrust;
        pacing_.quick    = pacing_.active;
        pacing_.checking = false;
        pacing_.out      = 0;
        replaceTimer(pacing_.timer);
        // No sentinel will come back, and waiting for it would swallow everything typed next.
        if (!sendBackspaceKeys(pacing_.active ? 1 : expected_backspaces_)) {
            dropFailedDeletion(false);
            return;
        }
        pacing_.out    = pacing_.active ? 1 : 0;
        pacing_.sentAt = ngosen::monotonicUs();
        NGOSEN_INFO("Send " + std::to_string(expected_backspaces_) + " backspaces");
    }

    void TypingState::deleteAndCommit(const std::string& deletedPart, const std::string& addedPart) {
        struct Method {
            const char* name;
            bool (TypingState::*usable)(const ReplaceRequest&);
            void (TypingState::*run)(const ReplaceRequest&);
        };
        // Tried in this order; system backspaces run when no other way can.
        static constexpr Method methods[] = {
            {"overtype xtest", &TypingState::overtypeXTestUsable, &TypingState::runOvertypeXTest},
            {"overtype", &TypingState::overtypeUsable, &TypingState::runOvertype},
            {"del", &TypingState::delUsable, &TypingState::runDel},
            {"clear completion", &TypingState::completionClearUsable, &TypingState::runCompletionClear},
            {"surrounding", &TypingState::surroundingUsable, &TypingState::runSurrounding},
            {"forwarded backspaces", &TypingState::forwardedBackspacesUsable, &TypingState::runForwardedBackspaces},
        };
        const ReplaceRequest request{.deleted = deletedPart, .added = addedPart, .copy = host_->surrounding()};
        backspacesForUnseenWord_ = false;
        // Without the word in the copy, an edit could take letters next to it, or a late Backspace one after it.
        if (completion_cleared_ && !copyWaitDone()) {
            keepWordUnderCompletion();
            return;
        }
        if (backspaceCheck_) {
            backspace_check_timer_.reset();
            closeBackspaceCheck(true);
        }
        for (const Method& method : methods) {
            if ((this->*method.usable)(request)) {
                replace_method_ = method.name;
                (this->*method.run)(request);
                return;
            }
        }
        replace_method_ = "system backspaces";
        runSystemBackspaces(request);
    }

    void TypingState::recordSendSnapshot(const std::string& word, const std::string& deletedPart) {
        surr_wait_.deleted      = deletedPart;
        const auto snapshot     = host_->surrounding();
        surr_wait_.sentSnapshot = reportKey(snapshot);
        surr_wait_.prefix       = (word.size() >= deletedPart.size()) ? word.substr(0, word.size() - deletedPart.size()) : std::string();
        // Only a fresh send-time snapshot (text before the cursor ends with prefix + deleted) may
        // count towards "frozen"; a lagging app sends a stale one.
        surr_wait_.sentSnapshotFresh = false;
        surr_wait_.leavesText        = snapshot.isValid() && showsTextAfterDeleting(snapshot, static_cast<unsigned int>(utf8::length(deletedPart)));
        surr_wait_.textAfterCursor   = snapshot.isValid() && utf8::length(snapshot.text()) > snapshot.cursor();
        surr_wait_.afterAtSend.clear();
        surr_wait_.lateWordState  = unreportedRevisit(word, surr_wait_.prefix);
        surr_wait_.shownWordState = reportedWordState_;
        if (snapshot.isValid()) {
            const std::string before     = textBeforeCursor(snapshot);
            const std::string expected   = surr_wait_.prefix + surr_wait_.deleted;
            surr_wait_.sentSnapshotFresh = before.size() >= expected.size() && before.compare(before.size() - expected.size(), expected.size(), expected) == 0;
            surr_wait_.afterAtSend       = surr_wait_.sentSnapshotFresh ? snapshot.text().substr(before.size()) : std::string();
        }
    }

    bool TypingState::isAddressBar(const Surrounding& s) const {
        const Field field = host_->field();
        return field.url || (ngosen::hidesAddressBarFlag(field) && textAfterCursorLooksLikeUrl(s));
    }

    // A plain word after the cursor must keep the split, so the tail needs what only an address holds.
    bool TypingState::cursorIsBeforeAutofill(const Surrounding& s) {
        return textAfterCursorLooksLikeUrl(s) && s.text().find_first_of("./:", textBeforeCursor(s).size()) != std::string::npos;
    }

    std::string TypingState::textBeforeCursor(const Surrounding& s) {
        const std::string& t  = s.text();
        auto               it = t.begin();
        for (unsigned int i = 0; i < s.cursor() && it != t.end(); ++i)
            it = utf8::nextChar(it, t.end());
        return std::string(t.begin(), it);
    }

    std::string TypingState::textAfterCursor(const Surrounding& s) {
        return s.isValid() ? s.text().substr(textBeforeCursor(s).size()) : std::string();
    }

    void TypingState::noteTailAtWordStart() {
        const Surrounding s = host_->surrounding();
        tailAtWordStart_    = s.isValid() ? std::optional<std::string>(textAfterCursor(s)) : std::nullopt;
        textAtWordStart_    = s.text();
    }

    // GTK reports a completion it selects before the selection, so it looks like plain text. Text that was after
    // the cursor when the word began, or is left of a selection typed over, is no completion. An app may not
    // report a cursor move before the word, so the whole text is compared too.
    bool TypingState::completionFollowsWord(const Surrounding& s) const {
        if (!s.isValid() || s.cursor() != s.anchor() || !tailAtWordStart_ || oldPreBuffer_.empty())
            return false;
        const std::string tail   = textAfterCursor(s);
        const std::string before = textBeforeCursor(s);
        if (tail.empty() || tail.find('\n') != std::string::npos || isEndsWith(*tailAtWordStart_, tail) || !isEndsWith(before, oldPreBuffer_))
            return false;
        return before.substr(0, before.size() - oldPreBuffer_.size()) + tail != textAtWordStart_;
    }

    bool TypingState::showsTextAfterDeleting(const Surrounding& s, unsigned int chars) {
        std::u32string text = utf8::decode(s.text());
        const size_t   end  = std::min<size_t>(s.cursor(), text.size());
        text.erase(end - std::min<size_t>(chars, end), std::min<size_t>(chars, end));
        // Edge reports an empty composer as "\n".
        return text.find_first_not_of(U" \t\n") != std::u32string::npos;
    }

    bool TypingState::showsText(const Surrounding& s) {
        // Edge reports an empty composer as "\n".
        return s.text().find_first_not_of(" \t\n") != std::string::npos;
    }

    // Some composers put a U+200B in the line a deletion empties.
    bool TypingState::showsTextBesidesMark(const Surrounding& s) {
        return utf8::decode(s.text()).find_first_not_of(U" \t\n\u200b") != std::u32string::npos;
    }

    std::string TypingState::reportKey(const Surrounding& s) {
        return s.isValid() ? s.text() + "\x1f" + std::to_string(s.cursor()) : std::string();
    }

    std::string TypingState::loggedField(const Field& field) {
        return " (" + field.frontend + " " + field.program + ")";
    }

    static bool endsInWordChar(const std::string& text) {
        if (text.empty())
            return false;
        size_t at = text.size() - 1;
        while (at > 0 && (static_cast<unsigned char>(text[at]) & 0xC0) == 0x80)
            --at;
        const std::string last = text.substr(at);
        return !utf8::validate(last) || isWordChar(utf8::decode(last).front());
    }

    // After a Backspace the word can be back in an earlier state, and a late report of that visit looks like
    // a report of this one. Reports come in order, so once one showed a state reached after that visit, the
    // copy is newer.
    // LibreOffice can report the word from before a Backspace, which looks like the word typed again.
    void TypingState::noteBackspaceUnshown(const std::string& wordBefore) {
        if (!ngosen::buffersTypedLetters(host_->field()) || !host_->surrounding().isValid())
            return;
        if (!backspaceUnshownAt_)
            wordsBeforeUnshownBackspace_.clear();
        backspaceUnshownAt_ = host_->surrounding().cursor();
        wordsBeforeUnshownBackspace_.push_back(wordBefore);
    }

    // A copy from before those Backspaces ends with one of the words then or with the start of one.
    bool TypingState::copyMayPrecedeBackspace(const std::string& word) const {
        return backspaceUnshownAt_ &&
            std::any_of(wordsBeforeUnshownBackspace_.begin(), wordsBeforeUnshownBackspace_.end(), [&word](const std::string& w) { return isStartsWith(w, word); });
    }

    void TypingState::noteBackspaceShown(const Surrounding& s) {
        if (!backspaceUnshownAt_ || !s.isValid())
            return;
        if (s.cursor() < *backspaceUnshownAt_)
            backspaceUnshownAt_.reset();
        else
            backspaceUnshownAt_ = s.cursor();
    }

    bool TypingState::copyShowsWordNow(const std::string& word) const {
        if (!wordStatesKept_ || wordStates_.empty() || wordStates_.back() != word)
            return false;
        const auto now     = wordStates_.end() - 1;
        const auto earlier = std::find(std::make_reverse_iterator(now), wordStates_.rend(), *now);
        return earlier == wordStates_.rend() || reportedWordState_ > wordStates_.rend() - earlier - 1;
    }

    // Counts only reports with no forwarded backspaces in flight, as those can show the word half deleted.
    void TypingState::noteWordStateReport(const Surrounding& s) {
        if (wordStates_.empty() || !s.isValid() || surr_wait_.pending || unconfirmedBackspacesUs_ != 0)
            return;
        const auto shown = wordStateShownBy(s, reportedWordState_);
        if (shown >= 0)
            reportedWordState_ = shown;
    }

    // A Backspace can bring the word back to a state it had before. Until a report shows that visit, a report of
    // it can still arrive and look like the deletion done. Gives the visit's entry in wordStates_, or -1.
    ptrdiff_t TypingState::unreportedRevisit(const std::string& word, const std::string& state) const {
        if (!wordStatesKept_ || wordStates_.empty() || wordStates_.back() != word || reportedWordState_ < 0)
            return -1;
        const auto latest = std::find(wordStates_.rbegin() + 1, wordStates_.rend(), state);
        if (latest == wordStates_.rend() || std::find(latest + 1, wordStates_.rend(), state) == wordStates_.rend())
            return -1;
        const ptrdiff_t at = wordStates_.rend() - latest - 1;
        return at > reportedWordState_ ? at : -1;
    }

    ptrdiff_t TypingState::wordStateShownBy(const Surrounding& s, ptrdiff_t from) const {
        const std::string before = textBeforeCursor(s);
        for (auto i = static_cast<size_t>(std::max<ptrdiff_t>(from, 0)); i < wordStates_.size(); ++i) {
            if (isEndsWith(before, wordStates_[i]) && !endsInWordChar(before.substr(0, before.size() - wordStates_[i].size())))
                return static_cast<ptrdiff_t>(i);
        }
        return -1;
    }

    std::vector<std::string> TypingState::surroundingPathFails(const Surrounding& surrounding, unsigned int& chars) const {
        const Field              field = host_->field();
        std::vector<std::string> fails;
        if (!sinceFocus_.seenText)
            fails.emplace_back("no text since focus");
        chars             = static_cast<unsigned int>(deletedChars_);
        bool copyIsNewest = false;
        if (!surrounding.isValid()) {
            fails.emplace_back("no copy");
        } else {
            const auto deletion = countSurroundingDeletion(textBeforeCursor(surrounding), surr_wait_.prefix, surr_wait_.deleted, earlierWords_);
            copyIsNewest        = deletion.match == SurroundingDeletion::Match::Fresh && copyShowsWordNow(surr_wait_.prefix + surr_wait_.deleted);
            if (ngosen::countsDeletionOnCopy(field))
                chars = deletion.chars;
            if (surrounding.cursor() < chars)
                fails.emplace_back("cursor too close to the start");
            if (surrounding.cursor() != surrounding.anchor())
                fails.emplace_back("selection");
            if (deletion.match == SurroundingDeletion::Match::None || deletion.pastLineBreak)
                fails.emplace_back("copy shows another word");
        }
        // Some apps report nothing after a commit, or repeat the old text, until the next key; a deletion
        // counted on that copy would take characters already gone.
        if (unreportedCommitLength_ > 0)
            fails.emplace_back("copy older than the last commit");
        // A late report can match the word a Backspace left while the app holds other text.
        if (backspaceInWord_ && !copyIsNewest)
            fails.emplace_back("Backspace in this word");
        if (surroundingUntrusted())
            fails.emplace_back("marked untrusted");
        // Chromium's address bar under GNOME reports nothing after our backspaces, so each wait for them runs
        // out. It ignores a deletion only while it shows a suggestion after the cursor. A session where GNOME
        // Shell names no app can drop every deletion (#816).
        const bool addressBar = isAddressBar(surrounding);
        const bool plainAddress =
            addressBar && field.relayedByShell && !ngosen::namesNoApp(field) && surrounding.cursor() == surrounding.anchor() && textAfterCursor(surrounding).empty();
        if (addressBar && !plainAddress)
            fails.emplace_back("address bar");
        // A field the deletion empties can leave focus before the commit lands, and fcitx5 drops commits
        // without focus (Zed, #93); the backspace path waits for focus to come back.
        if (ngosen::dropsCommitsWithoutFocus(field) && !ngosen::keepsFocusWhenEmptied(field) && surrounding.isValid() && !showsTextAfterDeleting(surrounding, chars))
            fails.emplace_back("deletion empties the field");
        // Antigravity's editor drops a deletion through its text that reaches it before its own caret step back (#362).
        if (caretStepBackDue())
            fails.emplace_back("caret step back due");
        // The backspace path waits for such a field to settle before it commits. Ctrl+L into the address bar
        // looks like a bounce too.
        if (fieldBounces_ > 0 && !plainAddress)
            fails.emplace_back("field refocuses after edits");
        if (pageHidesBackspaces() || cellKeepsOwnText())
            fails.emplace_back("page may keep its own text");
        return fails;
    }

    std::vector<std::string> TypingState::wordStartFails() const {
        const Field              field       = host_->field();
        const Surrounding        surrounding = host_->surrounding();
        std::vector<std::string> fails;
        // An empty field has no text to show, so its empty report counts for the first key typed there.
        // Some apps report an empty copy whatever they hold; their later words still wait for text.
        const bool firstKey      = keyCount_ == sinceFocus_.keysAtFocus + 1;
        const bool reportedEmpty = firstKey && sinceFocus_.seenEmpty && !showsText(surrounding);
        if (!sinceFocus_.seenText && !reportedEmpty)
            fails.emplace_back("no text since focus");
        if (!surrounding.isValid())
            fails.emplace_back("no copy");
        else if (surrounding.cursor() != surrounding.anchor())
            fails.emplace_back("selection");
        if (surroundingUntrusted())
            fails.emplace_back("marked untrusted");
        // GNOME Shell stands in for every app over IBus, so the shape is all that tells an address bar apart.
        if (field.url || textAfterCursorLooksLikeUrl(surrounding))
            fails.emplace_back("address bar");
        return fails;
    }

    void TypingState::keepWordRaw(const std::string& why) {
        NGOSEN_INFO("Keep the word as typed" + loggedField(host_->field()) + ": " + why);
        engine_->recorder().add("raw", "keep the word as typed: " + why);
        rawWord_    = true;
        hasHistory_ = false;
        ResetEngine(bambooEngine_.handle());
        oldPreBuffer_.clear();
    }

    bool TypingState::backspacesReachApp() const {
        return ngosen::forwardsBackspaces(host_->field()) && !deletesOnlyThroughSurrounding();
    }

    // In other apps such a report can mean the user moved the cursor, where a backspace would hit other text.
    bool TypingState::erasesPastCursor() const {
        return cursorStaysPast() && ngosen::leavesCursorPastJoinedEdit(host_->field()) && backspacesReachApp();
    }

    // A deletion would start from that cursor, and only a key moves it.
    bool TypingState::cursorPastBlocksEdit() const {
        return cursorStaysPast() && !erasesPastCursor();
    }

    bool TypingState::keepsWordRawWhileCursorPast() {
        if (!cursorPastBlocksEdit())
            return false;
        keepWordRaw("the app's cursor is past its last commit");
        return true;
    }

    // A key outside the word can start an edit of its own: a doubled space or hyphen, a macro.
    bool TypingState::passesKeyWhileCursorPast(ngosen::KeyPress& keyEvent, uint32_t sym) {
        if (keyEvent.isRelease() || keyEvent.isModifier() || (mode() != ngosen::Mode::Sen && mode() != ngosen::Mode::Off))
            return false;
        if (belongsToRawWord(sym, keyEvent.states()) || host_->keyText(sym).empty() || !keepsWordRawWhileCursorPast())
            return false;
        rawWord_      = false;
        isPrevSpace_  = false;
        isPrevHyphen_ = false;
        keyEvent.passToApp();
        return true;
    }

    // Antigravity's editor may leave its caret report one step back until the next key, which still lands
    // after the letter (#362), so the word ends where the caret stood before that report.
    Surrounding TypingState::copyAtCaret() const {
        const Surrounding s = host_->surrounding();
        if (!caretSteppedBack_ || !s.isValid() || s.cursor() != s.anchor() || s.cursor() + 1 != lastSurroundingCursor_)
            return s;
        return {s.text(), lastSurroundingCursor_, lastSurroundingCursor_};
    }

    // The field shows the word after the cursor: the user clicked back before it, and the app told us only
    // in a report that also carried our last edit, as Firefox's snap does.
    bool TypingState::copyShowsWordAfterCursor(const std::string& deletedPart) const {
        const Surrounding s = copyAtCaret();
        if (!host_->field().surroundingText || !s.isValid() || s.cursor() != s.anchor() || oldPreBuffer_.empty())
            return false;
        // Its old text after the cursor is no sign of a click (#1410).
        if (stillReport_.marked)
            return false;
        const std::string before = textBeforeCursor(s);
        const size_t      at     = s.text().find(oldPreBuffer_, before.size());
        if (at == std::string::npos)
            return false;
        // A delayed copy can still contain an earlier occurrence from before this word began.
        if (at > before.size() && tailAtWordStart_ && ngosen::surroundingTextLags(host_->field()) && isEndsWith(*tailAtWordStart_, s.text().substr(at)))
            return false;
        // An echo before the caret can hide the word there while an older occurrence remains after it.
        if (echoedFrom_ && echoedFrom_->repeatsWordEnd && echoedFrom_->key + 1 == keyCount_ && s.cursor() == echoedFrom_->cursor && s.text() == lastSurroundingText_)
            return false;
        // A copy one key late still shows this word before the cursor (ngosen/ibus-ngosen#248).
        if (wordStateShownBy(s, 0) >= 0)
            return false;
        // Before any report has shown this word, a copy one key behind its first letter ends where it starts.
        if (wordStatesKept_ && reportedWordState_ < 0 && !endsInWordChar(before))
            return false;
        const std::string prefix = oldPreBuffer_.substr(0, oldPreBuffer_.size() - deletedPart.size());
        return countSurroundingDeletion(before, prefix, deletedPart, earlierWordsBeforeReplacement()).match == SurroundingDeletion::Match::None;
    }

    // The field reported the word without the letter we let through, long after its key: the app never took it
    // (voz.vn in Brave), so an edit counted on the word as typed would delete a letter too many.
    bool TypingState::wordMissesPassedLetter(std::string& shownWord) const {
        if (!passedLetter_ || !passedLetter_->lostLate || !letterShownFast_ || !passedLetter_->freshAtPress || passedLetter_->key + 1 != keyCount_ ||
            !isEndsWith(oldPreBuffer_, passedLetter_->text))
            return false;
        const Surrounding s = host_->surrounding();
        if (!s.isValid() || s.cursor() != s.anchor())
            return false;
        const std::string word   = oldPreBuffer_.substr(0, oldPreBuffer_.size() - passedLetter_->text.size());
        const std::string before = textBeforeCursor(s);
        if (word.empty() || isEndsWith(before, oldPreBuffer_) || !isEndsWith(before, word))
            return false;
        // The word must start there, not end a longer one that happens to match.
        const std::u32string head = utf8::decode(before.substr(0, before.size() - word.size()));
        if (!head.empty() && head.back() != U'\u200b' && (head.back() >= 0x80 || std::isalnum(static_cast<int>(head.back())) != 0))
            return false;
        shownWord = word;
        return true;
    }

    bool TypingState::keepsWordRaw(const std::string& deletedPart) {
        if (keepsWordRawWhileCursorPast())
            return true;
        // The reported cursor is not where the word ends, so what follows it may only look like the word.
        if (!erasesPastCursor() && copyShowsWordAfterCursor(deletedPart)) {
            keepWordRaw("the field shows it after the cursor");
            return true;
        }
        const Field field = host_->field();
        if (!field.preeditFallback || !deletesOnlyThroughSurrounding())
            return false;
        const Surrounding        surrounding = host_->surrounding();
        const std::string        prefix      = oldPreBuffer_.substr(0, oldPreBuffer_.size() - deletedPart.size());
        std::vector<std::string> fails;
        if (surroundingUntrusted())
            fails.emplace_back("marked untrusted");
        if (!surrounding.isValid()) {
            fails.emplace_back("no copy");
        } else {
            // The replacement has not been tracked yet, so the copy may still show the word before the last one.
            const auto deletion = countSurroundingDeletion(textBeforeCursor(surrounding), prefix, deletedPart, earlierWordsBeforeReplacement());
            if (deletion.match == SurroundingDeletion::Match::None || deletion.pastLineBreak)
                fails.emplace_back("copy shows another word");
            else if (surrounding.cursor() < deletion.chars)
                fails.emplace_back("cursor too close to the start");
        }
        if (fails.empty())
            return false;
        keepWordRaw(joined(fails));
        return true;
    }

    bool TypingState::typesRaw(ngosen::KeyPress& keyEvent, uint32_t sym) {
        if (stopsReplacing()) {
            hasHistory_ = false;
            ResetEngine(bambooEngine_.handle());
            oldPreBuffer_.clear();
            keyEvent.passToApp();
            return true;
        }
        if (!rawWord_)
            return false;
        if (belongsToRawWord(sym, keyEvent.states())) {
            keyEvent.passToApp();
            return true;
        }
        rawWord_ = false;
        return false;
    }

    bool TypingState::belongsToRawWord(uint32_t sym, uint32_t states) const {
        const std::u32string chars = ngosen::utf8::decode(host_->keyText(sym));
        // Telex types ư and ơ with the bracket keys, so they belong to the word too.
        const bool wordChar  = chars.size() == 1 && (isWordChar(chars[0]) || chars[0] == U'[' || chars[0] == U']');
        const bool shiftOnly = (states & ~(ngosen::modifier::Shift | ngosen::modifier::Locks | ngosen::modifier::Repeat)) == 0;
        return shiftOnly && (wordChar || ngosen::key::isBackspace(sym));
    }

    void TypingState::noteAutofill(const Surrounding& report) {
        const Field field = host_->field();
        if (!field.preeditFallback)
            return;
        const Surrounding previous = lastReport_;
        lastReport_                = report;
        // A key's own report can carry the suggestion too; only one that comes on its own is told apart.
        if (sinceFocus_.autofillMarked || oldPreBuffer_.empty() || keySinceReport_ || !previous.isValid() || !report.isValid())
            return;
        const std::string before = textBeforeCursor(report);
        if (before != textBeforeCursor(previous) || !isEndsWith(before, oldPreBuffer_))
            return;
        if (report.text().size() - before.size() <= previous.text().size() - before.size())
            return;
        sinceFocus_.autofillMarked = true;
        NGOSEN_INFO("Text appeared after the cursor without a key" + loggedField(field) + "; type the next words in the preedit");
    }

    std::string TypingState::joined(const std::vector<std::string>& parts) {
        std::string out;
        for (const auto& part : parts)
            out += (out.empty() ? "" : ", ") + part;
        return out.empty() ? "none" : out;
    }

    void TypingState::notePath(const char* path, const std::string& why) {
        if (sinceFocus_.lastPath != path)
            NGOSEN_INFO(std::string("Path changed to ") + path + loggedField(host_->field()) + ": " + why);
        sinceFocus_.lastPath = path;
        engine_->recorder().add("path", std::string(path) + ": " + why);
    }

    void TypingState::startReplaceLog(const char* wait) {
        logReplaceEnd("superseded");
        replace_logging_    = true;
        replace_method_     = "none";
        replace_wait_       = wait;
        replace_started_us_ = monotonicUs();
    }

    void TypingState::logReplaceEnd(const char* ended) {
        if (!replace_logging_)
            return;
        replace_logging_      = false;
        const std::string how = std::string("method=") + replace_method_ + " wait=" + replace_wait_ + " ended=" + ended + " after " +
            std::to_string((monotonicUs() - replace_started_us_) / 1000) + " ms";
        NGOSEN_DEBUG("Replace: " + how);
        engine_->recorder().add("edit", how);
    }

    bool TypingState::deletesThroughSurrounding(const ngosen::Surrounding& surrounding) {
        onlyWayAtDelete_ = deletesOnlyThroughSurrounding() && !host_->field().preeditFallback;
        // The field there is a hidden copy of what xterm.js sent; backspaces reach the terminal.
        if (keepsOnlyCommits()) {
            notePath("backspaces", "the field keeps only commits");
            return false;
        }
        if (deletesOnlyThroughSurrounding()) {
            notePath("surrounding", "the field takes no keys");
            return true;
        }
        // Firefox takes the deletion in that state but can drop the commit, so a field that takes
        // backspaces gets them instead (#951).
        if (!host_->field().surroundingText && sinceFocus_.lastPath == "surrounding" && !ngosen::forwardsBackspaces(host_->field())) {
            onlyWayAtDelete_ = !host_->field().preeditFallback;
            notePath("surrounding", "the field stopped declaring its text after our edit");
            return true;
        }
        if (erasesPastCursor()) {
            notePath("backspaces", "the app's cursor is past its last commit");
            return false;
        }
        if (host_->field().surroundingText) {
            unsigned int chars = 0;
            const auto   fails = surroundingPathFails(surrounding, chars);
            if (ngosen::deletesThroughSurroundingFirst(host_->field())) {
                if (fails.empty()) {
                    notePath("surrounding", "the field reports this word");
                    return true;
                }
                // A copy may lag our own deletion, but not a letter the deletion could overtake.
                const bool letterUnshown = passedLetter_ && !passedLetter_->shown && ngosen::deletionOvertakesPassedKey(host_->field());
                if (sinceFocus_.lastPath == "surrounding" && ngosen::takesDeletionOnStaleCopy(host_->field()) && onlyStaleCopy(fails) && !letterUnshown) {
                    NGOSEN_INFO("Delete through the surrounding text again though the copy lags: " + joined(fails));
                    notePath("surrounding", "again though the copy lags: " + joined(fails));
                    return true;
                }
                notePath("backspaces", joined(fails));
            } else {
                NGOSEN_INFO("Surrounding path would delete " + std::to_string(chars) + loggedField(host_->field()) + "; fails: " + joined(fails));
            }
        }
        return false;
    }

    void TypingState::countBackspaces(const ngosen::Surrounding& surrounding) {
        ++expected_backspaces_;
        // Sen skips the autofill guard except in address bars (#190): the Url flag on Chromium,
        // the autofill shape on Firefox.
        // A suggestion appears as the word is typed; text already there, like a link, is not one.
        const bool tailIsNew           = !tailAtWordStart_ || textAfterCursor(surrounding) != *tailAtWordStart_;
        const bool isFirefoxAddressBar = ngosen::hidesAddressBarFlag(host_->field()) && textAfterCursorLooksLikeUrl(surrounding) && tailIsNew;
        const bool checkAutofill       = mode() != ngosen::Mode::Sen || host_->field().url || isFirefoxAddressBar;
        if (checkAutofill) {
            // Enable Autofill detection for all frontends (Wayland/IBus).
            // This fixes the "toôi" duplication bug in Chromium-based search bars.
            // The isAutofillCertain function has been optimized to differentiate
            // between browser autofill and AI ghost text.
            // isAutofillCertain runs first so its realtextLen update still happens.
            if (isAutofillCertain(surrounding) || (isFirefoxAddressBar && onlyCurrentWordBeforeCursor(surrounding, oldPreBuffer_)) ||
                (host_->field().url && completionFollowsWord(surrounding))) {
                ++expected_backspaces_;
            }
        }
    }

    std::vector<std::string> TypingState::earlierWordsBeforeReplacement() const {
        // Raw keys after a replacement extend the word it left; anything else starts a new word.
        // trackEarlierWords keeps the same rule.
        if (wordAfterReplacement_.empty() || !isStartsWith(oldPreBuffer_, wordAfterReplacement_))
            return {};
        std::vector<std::string> words = earlierWords_;
        words.push_back(wordBeforeReplacement_);
        return words;
    }

    void TypingState::trackEarlierWords(const std::string& word, const std::string& addedPart) {
        if (!wordAfterReplacement_.empty() && isStartsWith(word, wordAfterReplacement_))
            earlierWords_.push_back(wordBeforeReplacement_);
        else
            earlierWords_.clear();
        wordBeforeReplacement_ = word;
        wordAfterReplacement_  = surr_wait_.prefix + addedPart;
    }

    bool TypingState::inAddressBar() const {
        const Field field = host_->field();
        return field.url || (ngosen::hidesAddressBarFlag(field) && textAfterCursorLooksLikeUrl(host_->surrounding()));
    }

    // The frontend turns a deletion into bytes on its copy of the text, which can still lack what the
    // app holds when keys come faster than the app reports. Other fields take backspaces in that case.
    TypingState::CopyWait TypingState::copyWaitNeed() const {
        const auto surrounding = host_->surrounding();
        if (!surrounding.isValid() || stillReport_.marked)
            return CopyWait::No;
        const auto deletion = countSurroundingDeletion(textBeforeCursor(surrounding), surr_wait_.prefix, surr_wait_.deleted, earlierWords_);
        // The word stays out of the copy until the completion is taken away, and must be back in it after.
        if (completion_cleared_)
            return deletion.match == SurroundingDeletion::Match::Fresh ? CopyWait::Fits : CopyWait::Yes;
        if (completion_report_.isValid() && surrounding == completion_report_ && !oldPreBuffer_.empty())
            return CopyWait::No;
        // The deletion would go ahead of keys and commits the copy does not show yet. Backspaces gain
        // nothing from waiting.
        if (ngosen::appliesDeletionsEarly(host_->field()) && sinceFocus_.seenText && !surroundingUntrusted())
            return deletion.match == SurroundingDeletion::Match::Fresh ? CopyWait::Fits : CopyWait::Yes;
        // LibreOffice holds our one-letter commits with typed letters, so its copy lacks either kind. A copy
        // from before a typed Backspace can show the word as it is again.
        if (ngosen::buffersTypedLetters(host_->field()) && sinceFocus_.reported && !surroundingUntrusted()) {
            const bool newest = !copyMayPrecedeBackspace(surr_wait_.prefix + surr_wait_.deleted);
            return deletion.match == SurroundingDeletion::Match::Fresh && newest ? CopyWait::Fits : CopyWait::Yes;
        }
        if (!ngosen::countsDeletionOnCopy(host_->field()))
            return CopyWait::No;
        // A copy that ends at the earlier word is about to catch up in an app that reports, and a deletion
        // counted on it would leave part of the word in place.
        if (deletesOnlyThroughSurrounding())
            return deletion.wrongBytes || deletion.behind || (deletion.match == SurroundingDeletion::Match::OldTail && reportsItsEdits()) ? CopyWait::Yes : CopyWait::No;
        // These go to backspaces whatever the copy shows, so waiting for it gains nothing.
        const Field field = host_->field();
        // That copy stays wrong until a letter moves the cursor, and one typed since is still on its way.
        if (erasesPastCursor())
            return keyCount_ > unreportedDeleteKey_ + 1 ? CopyWait::Yes : CopyWait::No;
        if (keepsOnlyCommits() || surroundingUntrusted() || fieldBounces_ > 0 || pageHidesBackspaces() || field.url ||
            (ngosen::hidesAddressBarFlag(field) && textAfterCursorLooksLikeUrl(surrounding)))
            return CopyWait::No;
        // Backspaces are there to fall back on, and a field that leaves checks unanswered would only
        // make every replacement late. Over IBus a backspace can reach the app ahead of the commit before
        // it, and the answer counts include keys we hold, so waits that keep running out here decide.
        const bool overIbus = ngosen::reportsReplacementsWithLaterKey(field);
        if (overIbus && !ngosen::forwardsBackspaces(field))
            return CopyWait::No;
        if (!sinceFocus_.seenText || backspaceInWord_)
            return CopyWait::No;
        // A deletion sent without a commit leaves no other trace that the copy is behind.
        if (overIbus && reportIsSentStep(surrounding) && !(fieldAfterEdits() == surrounding))
            return copyWaitsRunOut_ < MaxCopyWaitsRunOut ? CopyWait::Yes : CopyWait::No;
        if (unreportedCommitLength_ == 0 && deletion.match != SurroundingDeletion::Match::None)
            return deletion.match == SurroundingDeletion::Match::Fresh ? CopyWait::Fits : CopyWait::No;
        // A caret report left one step back hides the word from that count, and no wait brings it back.
        if (unreportedCommitLength_ == 0 && caretSteppedBack_ &&
            countSurroundingDeletion(textBeforeCursor(copyAtCaret()), surr_wait_.prefix, surr_wait_.deleted, earlierWords_).match == SurroundingDeletion::Match::Fresh)
            return CopyWait::Fits;
        if (overIbus)
            return copyWaitsRunOut_ < MaxCopyWaitsRunOut ? CopyWait::Yes : CopyWait::No;
        return checksGetAnswered() || copyWaitRetry_ ? CopyWait::Yes : CopyWait::HeldBack;
    }

    bool TypingState::pageHidesBackspaces() const {
        return ngosen::pageMayKeepOwnText(host_->field()) && !sinceFocus_.showedBackspace;
    }

    // Lark Base's cells keep a U+200B in the text and their own copy, which takes backspaces but no
    // deletion through the text, even though the browser's report shows the backspaces.
    bool TypingState::cellKeepsOwnText() const {
        return ngosen::pageMayKeepOwnText(host_->field()) && host_->surrounding().text().find("\u200b") != std::string::npos;
    }

    bool TypingState::checksGetAnswered() const {
        if (!engine_->options().copyWaitRecovery)
            return sinceFocus_.answeredUnasked >= sinceFocus_.checksMissed;
        const int answered = static_cast<int>(sinceFocus_.recentAnswers.count());
        return answered >= sinceFocus_.recentChecks - answered;
    }

    // Backspaces bring no checks, so a field held back by unanswered ones waits again now and then to
    // show whether it has caught up. One that never answered, or stayed behind on the last tries, gains nothing.
    bool TypingState::waitsForCopy() {
        const CopyWait need = copyWaitNeed();
        // The app has caught up, as a starved one does once the load is gone, so waits that ran out
        // before no longer count (#362).
        if (need == CopyWait::Fits) {
            if (copyWaitsRunOut_ >= MaxCopyWaitsRunOut)
                NGOSEN_INFO("Copy shows the word again: wait for the copy from now");
            copyWaitsRunOut_ = 0;
            return false;
        }
        if (need != CopyWait::HeldBack)
            return need == CopyWait::Yes;
        if (!engine_->options().copyWaitRecovery || !sinceFocus_.checkAnswered || sinceFocus_.retriesRunOut >= MaxCopyWaitsRunOut ||
            sinceFocus_.copyWaitsHeldBack <= CopyWaitsHeldBackLimit)
            return false;
        NGOSEN_INFO("Wait for the copy again after " + std::to_string(sinceFocus_.copyWaitsHeldBack - 1) + " replacements without it");
        sinceFocus_.copyWaitsHeldBack = 0;
        copyWaitRetry_                = true;
        return true;
    }

    bool TypingState::reportsItsEdits() const {
        return sinceFocus_.seenEmpty || (sinceFocus_.answeredUnasked >= MinAnswersForPlainCount && sinceFocus_.answeredUnasked > sinceFocus_.checksMissed);
    }

    bool TypingState::copyShowsWord(const Surrounding& surrounding) const {
        const auto deletion = countSurroundingDeletion(textBeforeCursor(surrounding), surr_wait_.prefix, surr_wait_.deleted, earlierWords_);
        return deletion.match == SurroundingDeletion::Match::Fresh;
    }

    int TypingState::surroundingDeletionCount(const Surrounding& surrounding, std::string& retype) const {
        if (!ngosen::countsDeletionOnCopy(host_->field()) || !surrounding.isValid())
            return deletedChars_;
        const auto deletion = countSurroundingDeletion(textBeforeCursor(surrounding), surr_wait_.prefix, surr_wait_.deleted, earlierWords_);
        // An app that reports its edits unasked turns the bytes back into characters on the same old
        // copy, so the count it needs is the plain one. Qt applies the bytes to its real text, answers rarely
        // and reports no copy until the field has text.
        if (deletion.match == SurroundingDeletion::Match::OldTail && reportsItsEdits()) {
            NGOSEN_INFO("Surrounding copy shows the earlier word in an app that reports: delete " + std::to_string(deletedChars_));
            return deletedChars_;
        }
        NGOSEN_INFO(std::string("Surrounding copy shows the ") + matchName(deletion.match) + " word: delete " + std::to_string(deletion.chars) + " of " +
                    std::to_string(deletedChars_));
        retype = deletion.retype;
        return static_cast<int>(deletion.chars);
    }

    constexpr uint64_t SplitEditWaitUs    = 30000;
    constexpr uint64_t SplitEditMinWaitUs = 8000;
    // A page slow enough to leave Firefox's cursor past a commit can take this long over a deletion.
    constexpr uint64_t SplitEditMaxWaitUs = 120000;
    constexpr size_t   EchoesKept         = 6;
    // Enough that one stale report does not mark the whole app.
    constexpr int      LettersHiddenForApp = 3;
    constexpr uint64_t FirstLetterShownUs  = 60000;
    // A field that never shows our commits at the cursor is not xterm.js; stop collecting them.
    constexpr size_t MaxCommitsChecked = 64;
    // As long as a focus bounce lasts; the deletion is out, so giving up loses the word's letters.
    constexpr int SplitEditFocusRetries = 50;

    void          TypingState::replaceThroughSurrounding(const Surrounding& surrounding, int extraBeforeCursor) {
        if (ngosen::keepsLastEditPerTurn(host_->field()) && selectsToTheEnd(surrounding)) {
            clearSelectedTailThenReplace(surrounding);
            return;
        }
        std::string retype;
        const int   count = surroundingDeletionCount(surrounding, retype);
        // Set first: a host may deliver the deletion's report from inside the call.
        reportSinceEdit_        = false;
        editSentAtUs_           = monotonicUs();
        editSentOnReport_       = host_->surrounding();
        unreportedDeleteLength_ = static_cast<unsigned int>(count);
        unreportedDeleteKey_    = keyCount_;
        unreportedOnFreshCopy_  = surrounding.isValid() && copyShowsWord(surrounding);
        editHalfText_.reset();
        editShowsHalf_ = false;
        if (ngosen::keepsLastEditPerTurn(host_->field()) && extraBeforeCursor == 0) {
            const std::string committed = retype + pending_commit_string_;
            noteEditLeft(surrounding, count, committed);
            if (editLeft_ && !committed.empty()) {
                const size_t after = surrounding.text().size() - textBeforeCursor(surrounding).size();
                editHalfText_      = editLeft_->text;
                editHalfText_->erase(editHalfText_->size() - after - committed.size(), committed.size());
            }
        }
        flushComposedCommit();
        noteSentDeletion(surrounding, static_cast<size_t>(count + extraBeforeCursor));
        sinceFocus_.erasedSinceReport = -1;
        host_->deleteSurrounding(-(count + extraBeforeCursor), static_cast<unsigned int>(count + extraBeforeCursor));
        NGOSEN_INFO("Delete using surrounding text");
        // Firefox's cursor can stay past the real one when a deletion and a commit arrive together, and the
        // next deletion then takes what follows the word, so they go apart unless backspaces can do that one.
        // An address bar keeps its autocompletion unless the commit comes in the deletion's turn.
        uint64_t holdUs = 0;
        if (!(retype + pending_commit_string_).empty()) {
            const Field field = host_->field();
            // A just-emptied Messenger composer drops a commit sent with the deletion.
            const bool messengerFirst   = looksLikeMessengerComposer(surrounding) && isFirstWordOfMessage(surrounding);
            const bool clearsCompletion = extraBeforeCursor != 0;
            // noteCursorPast() takes a cursor further past than the deletion for a click.
            const bool seenIfPast     = ngosen::utf8::length(retype + pending_commit_string_) <= static_cast<size_t>(count);
            const bool cursorRecovers = !ngosen::leavesCursorPastJoinedEdit(field) || (backspacesReachApp() && seenIfPast && !knownToShowLettersLate());
            const bool joins          = ngosen::takesJoinedEdit(field) && cursorRecovers && !clearsCompletion && !messengerFirst;
            if (ngosen::keepsLastEditPerTurn(field) && joins) {
                NGOSEN_INFO("Join the deletion and the commit for " + field.program);
                engine_->recorder().add("join", "");
                if (editLeft_)
                    editLeft_->joined = true;
            } else if (ngosen::keepsLastEditPerTurn(field) && !cursorIsBeforeAutofill(surrounding))
                holdUs = splitEditWaitUs();
        }
        if (holdUs > 0) {
            engine_->recorder().add("hold", std::to_string(holdUs / 1000) + " ms");
            split_edit_.pending     = true;
            surr_wait_.focusRetries = 0;
            split_edit_.surrounding = surrounding;
            split_edit_.retype      = retype;
            const uint64_t until    = monotonicUs() + holdUs;
            // A replay from the timer can start the next split, so the timer is rearmed rather than replaced.
            if (split_edit_.timer) {
                split_edit_.timer->rearm(until);
                return;
            }
            split_edit_.timer = host_->startTimer(until, 1000, [this](Timer& t) {
                if (!host_->hasFocus()) {
                    if (++surr_wait_.focusRetries <= SplitEditFocusRetries) {
                        t.rearm(monotonicUs() + 2000);
                        return true;
                    }
                    split_edit_.pending = false;
                    dropReplacementAfterFocusLoss();
                    is_deleting_.store(false);
                    return false;
                }
                split_edit_.pending    = false;
                const Surrounding copy = split_edit_.surrounding;
                const std::string text = split_edit_.retype;
                finishSurroundingEdit(copy, text);
                return split_edit_.pending;
            });
            return;
        }
        finishSurroundingEdit(surrounding, retype);
    }

    // Chromium's address bar ignores deletions while its autocompletion is selected, and only a commit
    // removes that. The space cannot complete to anything, and goes with the word's old letters.
    void TypingState::clearSelectedTailThenReplace(const Surrounding& surrounding) {
        tail_clear_.pending     = true;
        surr_wait_.focusRetries = 0;
        tail_clear_.copy        = Surrounding(textBeforeCursor(surrounding), surrounding.cursor(), surrounding.cursor());
        flushComposedCommit();
        sendOwnCommit(" ");
        NGOSEN_INFO("Commit a space over the selected text after the cursor");
        const uint64_t until = monotonicUs() + SplitEditWaitUs;
        // A replay from the timer can select again, so the timer is rearmed rather than replaced.
        if (tail_clear_.timer) {
            tail_clear_.timer->rearm(until);
            return;
        }
        tail_clear_.timer = host_->startTimer(until, 1000, [this](Timer& t) {
            if (!host_->hasFocus()) {
                if (++surr_wait_.focusRetries <= SplitEditFocusRetries) {
                    t.rearm(monotonicUs() + 2000);
                    return true;
                }
                tail_clear_.pending = false;
                dropReplacementAfterFocusLoss();
                is_deleting_.store(false);
                return false;
            }
            tail_clear_.pending    = false;
            const Surrounding copy = tail_clear_.copy;
            replaceThroughSurrounding(copy, 1);
            return tail_clear_.pending;
        });
    }

    void TypingState::noteEditLeft(const Surrounding& copy, int count, const std::string& committed) {
        editLeft_.reset();
        if (!copy.isValid() || copy.cursor() < static_cast<unsigned int>(count))
            return;
        const std::string before = textBeforeCursor(copy);
        std::string       left   = before;
        for (int i = 0; i < count; ++i)
            utf8::eraseLastCodepoint(left);
        left += committed;
        editLeft_ =
            EditLeft{.text = left + copy.text().substr(before.size()), .cursor = static_cast<unsigned int>(utf8::length(left)), .deleted = static_cast<unsigned int>(count)};
    }

    // Only a key typed after a pause, so no report of an earlier key can still be on its way.
    void TypingState::startEchoTimer(const ngosen::KeyPress& keyEvent) {
        const uint64_t now         = monotonicUs();
        const bool     paused      = now >= echoLastKeyUs_ + SplitEditMaxWaitUs;
        echoLastKeyUs_             = now;
        echoKeyAtUs_               = 0;
        const Surrounding& copy    = host_->surrounding();
        const std::string  key     = host_->keyText(keyEvent.sym());
        const bool         editing = is_deleting_.load(std::memory_order_acquire) || split_edit_.pending || key_report_.pending || !buffered_keys_.empty();
        if (!ngosen::keepsLastEditPerTurn(host_->field()) || !paused || keySinceReport_ || editing || !copy.isValid() || copy.cursor() != copy.anchor())
            return;
        if ((keyEvent.states() & ~(ngosen::modifier::Shift | ngosen::modifier::Locks)) != 0 || key.size() != 1)
            return;
        const std::string before = textBeforeCursor(copy);
        echoText_                = before + key + copy.text().substr(before.size());
        echoCursor_              = copy.cursor() + 1;
        echoKeyAtUs_             = now;
    }

    void TypingState::noteEcho(const Surrounding& report) {
        if (echoKeyAtUs_ == 0 || !report.isValid() || report.text() != echoText_ || report.cursor() != echoCursor_)
            return;
        auto& echoes = sinceFocus_.echoesUs;
        echoes.push_back(monotonicUs() - echoKeyAtUs_);
        echoKeyAtUs_ = 0;
        if (echoes.size() > EchoesKept)
            echoes.erase(echoes.begin());
    }

    // xterm.js sends typed letters and backspaces to its terminal and keeps only our commits in the field
    // it reports, so the letters left after the backspaces are missing in front of the commit.
    void TypingState::checkLettersInReport(const Surrounding& report) {
        auto&       h   = sinceFocus_;
        std::string now = textBeforeCursor(report);
        // WebKitGTK reports a space it shows at the end as a no-break space.
        for (size_t at = now.find("\u00a0"); at != std::string::npos; at = now.find("\u00a0", at + 1))
            now.replace(at, 2, " ");
        // xterm.js leaves a space typed after the commit in the field.
        const bool laterShown = !h.committedSinceReport.empty() && !h.passedAfterCommit.empty() && isEndsWith(now, h.committedSinceReport + h.passedAfterCommit);
        if (h.firstLetter != 0) {
            std::string typed = now;
            if (laterShown)
                typed.resize(typed.size() - h.committedSinceReport.size() - h.passedAfterCommit.size());
            else if (!h.committedSinceReport.empty() && isEndsWith(typed, h.committedSinceReport))
                typed.resize(typed.size() - h.committedSinceReport.size());
            if (!h.commitsShown.empty() && isStartsWith(typed, h.commitsShown))
                typed.erase(0, h.commitsShown.size());
            if (typed.find(h.firstLetter) != std::string::npos)
                h.firstLetterShown = true;
        }
        const bool changed = now != std::exchange(h.lastReportText, now);
        if (h.committedSinceReport.empty()) {
            // A letter or deletion that shows in the field changes it; xterm.js shows only spaces.
            if (changed) {
                if (now == h.commitsShown + " ")
                    h.commitsShown = now;
                const std::string passed = std::exchange(h.passedSinceReport, std::string());
                h.letterShown            = h.letterShown || (passed.find_first_not_of(' ') != std::string::npos && isEndsWith(now, passed));
                h.erasedSinceReport      = 0;
            }
            return;
        }
        // GNOME Shell repeats its last report until the commit comes out.
        if (!laterShown && !isEndsWith(now, h.committedSinceReport) && h.committedSinceReport.size() < MaxCommitsChecked)
            return;
        if (now == h.commitsShown + h.committedSinceReport || (laterShown && now == h.commitsShown + h.committedSinceReport + h.passedAfterCommit))
            h.commitsShown = now;
        if (laterShown)
            now.resize(now.size() - std::exchange(h.passedAfterCommit, std::string()).size());
        std::string       kept    = std::exchange(h.passedSinceReport, std::exchange(h.passedAfterCommit, std::string()));
        const std::string commits = std::exchange(h.committedSinceReport, std::string());
        const int         erased  = std::exchange(h.erasedSinceReport, 0);
        if (erased < 0 || ngosen::utf8::length(kept) <= static_cast<size_t>(erased) || !isEndsWith(now, commits))
            return;
        for (int i = 0; i < erased; ++i)
            ngosen::utf8::eraseLastCodepoint(kept);
        if (isEndsWith(now, kept + commits)) {
            h.letterShown = true;
            return;
        }
        if (h.letterShown)
            return;
        const Field field = host_->field();
        if (++h.lettersHidden == 1)
            NGOSEN_INFO("Typed letters do not show in the copy" + loggedField(field) + ": commit through a composition");
        if (ngosen::namesNoApp(field))
            return;
        // Learning an app only turns on the check for each of its fields, so one sign is enough; an app may hold
        // normal fields too, and a mark on the whole app would reach them. One page's terminal says nothing about
        // a browser's other pages.
        if (!field.program.empty() && !ngosen::mayShowWebTerminal(field) && !ngosen::isWebBrowser(field))
            engine_->noteWebTerminal(field.program);
        else if (h.lettersHidden == LettersHiddenForApp && !ngosen::isElectronCodeEditor(field))
            engine_->noteKeepsOnlyCommits(field.frontend, field.program);
    }

    void TypingState::notePassedLetter(const ngosen::KeyPress& keyEvent, uint64_t commitsBefore) {
        const std::string key = host_->keyText(keyEvent.sym());
        if (keyEvent.accepted() || commitCount_ != commitsBefore || is_deleting_.load(std::memory_order_acquire) || !buffered_keys_.empty())
            return;
        if (mode() != ngosen::Mode::Sen || !host_->field().surroundingText)
            return;
        std::string& passed = sinceFocus_.committedSinceReport.empty() ? sinceFocus_.passedSinceReport : sinceFocus_.passedAfterCommit;
        if (ngosen::key::isBackspace(keyEvent.sym())) {
            // Taking back part of a commit leaves nothing to compare.
            if (passed.empty())
                sinceFocus_.erasedSinceReport = -1;
            else {
                passed.pop_back();
                if (!sinceFocus_.committedSinceReport.empty())
                    sinceFocus_.passedAtLastCommit = std::min(sinceFocus_.passedAtLastCommit, passed.size());
            }
            return;
        }
        if ((keyEvent.states() & ~(ngosen::modifier::Shift | ngosen::modifier::Locks)) != 0 || key.size() != 1 || static_cast<unsigned char>(key[0]) < ' ' || key[0] == '\x7f')
            return;
        // A late report may not show a letter typed after our commit yet, so it counts for the next one.
        if (passed.size() >= MaxCommitsChecked) {
            passed.erase(0, 1);
            if (!sinceFocus_.committedSinceReport.empty() && sinceFocus_.passedAtLastCommit)
                --sinceFocus_.passedAtLastCommit;
        }
        passed += key;
        if (sinceFocus_.firstLetter == 0 && key != " ") {
            sinceFocus_.firstLetter       = key[0];
            sinceFocus_.firstPassedAtUs   = monotonicUs();
            sinceFocus_.textBeforeLetters = sinceFocus_.seenText;
        }
    }

    void TypingState::noteCommitForCheck(const std::string& text) {
        if (mode() != ngosen::Mode::Sen || !host_->field().surroundingText)
            return;
        auto& h = sinceFocus_;
        // A field that stopped reporting leaves nothing to compare.
        if (h.committedSinceReport.size() > 4 * MaxCommitsChecked) {
            h.committedSinceReport.clear();
            h.erasedSinceReport = -1;
        }
        if (!text.empty())
            h.passedAtLastCommit = h.passedAfterCommit.size();
        h.committedSinceReport += text;
    }

    // WebKitGTK ends a commit made outside a composition as a composition that never started, and xterm.js
    // then sends it again with the text before it (#816). Firefox inserts it after xterm.js has looked.
    bool TypingState::keepsOnlyCommits() const {
        if (sinceFocus_.letterShown || !host_->field().preedit)
            return false;
        const Field field = host_->field();
        return sinceFocus_.lettersHidden > 0 || (sinceFocus_.firstLettersHidden && !sinceFocus_.firstLetterShown) ||
            (!ngosen::namesNoApp(field) && engine_->keepsOnlyCommits(field.frontend, field.program));
    }

    bool TypingState::mayShowWebTerminal() const {
        const Field field = host_->field();
        return ngosen::mayShowWebTerminal(field) || engine_->showedWebTerminal(field.program);
    }

    // In an editor the terminal shares its window with normal fields, which a mark on the whole app would reach.
    bool TypingState::marksEachField() const {
        const Field field = host_->field();
        return ngosen::isElectronCodeEditor(field) || engine_->showedWebTerminal(field.program);
    }

    // No report has shown the first letter typed, in an app whose field may be an xterm.js terminal.
    bool TypingState::hidesFirstLetter() const {
        const auto& h = sinceFocus_;
        return mode() == ngosen::Mode::Sen && h.firstLetter != 0 && !h.textBeforeLetters && !h.firstLetterShown && !h.letterShown && host_->field().surroundingText &&
            host_->surrounding().isValid() && mayShowWebTerminal();
    }

    // A browser shows a typed letter within tens of milliseconds, while xterm.js never reports one; without this
    // the first words after fcitx5 starts go wrong until the app is remembered.
    void TypingState::checkFirstLetters() {
        auto&       h     = sinceFocus_;
        const Field field = host_->field();
        // xterm.js keeps our commits but never a typed letter, so text that is only our commits does not count.
        if (h.firstLettersChecked || h.textBeforeLetters || h.firstLetterShown || h.letterShown || h.firstLetter == 0 || mode() != ngosen::Mode::Sen)
            return;
        // Too soon to tell; the next replacement asks again.
        if (monotonicUs() - h.firstPassedAtUs < FirstLetterShownUs)
            return;
        h.firstLettersChecked = true;
        const Surrounding s   = host_->surrounding();
        // Such a field is deleted with backspaces, which some fields drop; and no report of a field that hides its
        // text is read for letters, so nothing would undo the mark there.
        if (!field.preedit || !field.surroundingText || field.sendsNoKeys || dropsForwardedKeys() || field.hidesText() || !mayShowWebTerminal() || !s.isValid())
            return;
        h.firstLettersHidden = true;
        NGOSEN_INFO("No report shows the first letters" + loggedField(field) + ": commit through a composition");
    }

    void TypingState::resetLetterCheckOnFieldChange() {
        auto&             h = sinceFocus_;
        const Surrounding s = host_->surrounding();
        h.passedSinceReport.clear();
        h.passedAfterCommit.clear();
        h.committedSinceReport.clear();
        h.commitsShown        = s.isValid() && s.text() == xtermText_ ? xtermText_ : std::string();
        h.erasedSinceReport   = 0;
        h.lettersHidden       = 0;
        h.letterShown         = false;
        h.firstLettersHidden  = false;
        h.firstLettersChecked = false;
        h.firstLetterShown    = false;
        h.firstLetter         = 0;
        h.firstPassedAtUs     = 0;
        h.seenText            = s.isValid() && showsText(s) && s.text() != xtermText_;
    }

    // A busy page shows typed letters late and takes as long over a deletion, which the commit must not overtake.
    uint64_t TypingState::splitEditWaitUs() const {
        const auto& echoes = sinceFocus_.echoesUs;
        if (sinceFocus_.cursorPastSeen)
            return SplitEditMaxWaitUs;
        if (echoes.empty())
            return SplitEditWaitUs;
        return std::clamp<uint64_t>(2 * *std::max_element(echoes.begin(), echoes.end()), SplitEditMinWaitUs, SplitEditMaxWaitUs);
    }

    // On a slow page later letters are still on their way when the next edit has to find a cursor left past.
    bool TypingState::knownToShowLettersLate() const {
        constexpr uint64_t LateEchoUs = 30000;
        const auto&        echoes     = sinceFocus_.echoesUs;
        return !echoes.empty() && *std::max_element(echoes.begin(), echoes.end()) > LateEchoUs;
    }

    // Firefox moves its cursor over a commit before the page has taken the deletion ahead of it, and
    // keeps it there until a typed key moves it.
    void TypingState::noteCursorPast(const Surrounding& report) {
        const std::string key = reportKey(report);
        if (key != sinceFocus_.cursorPastReport)
            sinceFocus_.cursorPastReport.clear();
        if (!editLeft_ || !report.isValid() || report.cursor() != report.anchor() || report.text() != editLeft_->text)
            return;
        const unsigned int expected = editLeft_->cursor;
        if (report.cursor() == expected) {
            editLeft_.reset();
            return;
        }
        if (report.cursor() < expected || report.cursor() > expected + editLeft_->deleted)
            return;
        const bool joined = editLeft_->joined;
        editLeft_.reset();
        sinceFocus_.cursorPastReport = key;
        // After a joined edit this says nothing about how long the page needs for a deletion.
        if (joined)
            return;
        if (!sinceFocus_.cursorPastSeen)
            NGOSEN_INFO("The app shows its cursor " + std::to_string(report.cursor() - expected) + " past the last commit; wait longer before commits here");
        sinceFocus_.cursorPastSeen = true;
    }

    bool TypingState::cursorStaysPast() const {
        return !sinceFocus_.cursorPastReport.empty() && reportKey(host_->surrounding()) == sinceFocus_.cursorPastReport;
    }

    void TypingState::finishSurroundingEdit(const Surrounding& surrounding, const std::string& retype) {
        reportSinceEdit_       = false;
        editSentAtUs_          = monotonicUs();
        const std::string text = retype + pending_commit_string_;
        // LibreOffice holds a one-letter commit with typed letters, so the longer replay commit after it would
        // go ahead; they go as one.
        const bool leadsReplay =
            ngosen::buffersTypedLetters(host_->field()) && ngosen::utf8::length(text) == 1 && !buffered_keys_.empty() && !replaying_ && !enter_after_replacement_;
        // Until the app reports the deletion, the copy still ends with the word.
        const unsigned int unreported = host_->surrounding() == editSentOnReport_ ? unreportedDeleteLength_ : 0;
        auto               repair     = leadsReplay ? std::nullopt : lineRepairFor(text, unreported);
        if (!text.empty() && !leadsReplay) {
            commit(text);
            NGOSEN_INFO("Commit: " + logged(text));
        }
        openSurroundingCheck(surrounding, retype);
        // The keys replayed with the commit show after it.
        if (leadsReplay && surrCheck_)
            surrCheck_->keysAtSend -= std::min<uint64_t>(surrCheck_->keysAtSend, buffered_keys_.size());
        logReplaceEnd("committed");
        expected_backspaces_     = 0;
        current_backspace_count_ = 0;
        pending_commit_string_.clear();
        // KWin keeps both edits of a turn, so here no hold has to come first.
        if (ngosen::keepsOldCopyAfterEdit(host_->field())) {
            report_requests_left_ = ReportRequests;
            startReportRequestTimer();
        }
        if (repair) {
            startLineRepair(std::move(*repair));
            return;
        }
        // An Enter still owed goes out as a real key, which mutter delivers only after the edit.
        if (ngosen::keepsLastEditPerTurn(host_->field()) && !enter_after_replacement_) {
            is_deleting_.store(false);
            holdKeysUntilEditShown();
            return;
        }
        if (leadsReplay) {
            is_deleting_.store(false);
            replayBufferedKeys(text);
            return;
        }
        releaseKeysAfterSurroundingEdit();
    }

    // Keys already buffered stay for the release, so the replayed text cannot share the edit's turn.
    // A replay from the timer can start the next hold, so the timer is rearmed rather than replaced.
    void TypingState::holdKeysUntilEditShown() {
        edit_hold_           = true;
        editTextAsked_       = false;
        const uint64_t until = monotonicUs() + EditHoldUs;
        if (edit_hold_timer_) {
            edit_hold_timer_->rearm(until);
            return;
        }
        edit_hold_timer_ = host_->startTimer(until, 1000, [this](Timer& t) {
            const bool open = edit_hold_ && monotonicUs() < editSentAtUs_ + EditOutWaitUs;
            // The turn can still be open, and a commit sent now would replace the edit's.
            if (open && !reportSinceEdit_) {
                t.rearm(monotonicUs() + 5000);
                return true;
            }
            // Firefox can show the commit's text only once asked.
            if (open && editShowsHalf_) {
                if (!std::exchange(editTextAsked_, true))
                    askForReportAfterEdit();
                t.rearm(monotonicUs() + 5000);
                return true;
            }
            askForReportAfterEdit();
            finishEditHold();
            return edit_hold_;
        });
    }

    // Firefox on GNOME applies an edit a moment after it reports, then stays silent, while GTK 3 turns
    // the next deletion's bytes into characters on that old copy. GTK asks for a new copy when a commit
    // arrives, and an empty one changes nothing in the field.
    void TypingState::askForReportAfterEdit() {
        report_requests_left_ = ReportRequests;
        requestReportWhileUnanswered();
    }

    void TypingState::requestReportWhileUnanswered() {
        if ((!surrCheck_ && !(key_report_.pending && key_report_.untilCopyFits)) || report_requests_left_ == 0 || !host_->hasFocus())
            return;
        // mutter keeps one commit per turn and a busy shell can hold a turn open, so asking before the
        // edit has come out could replace its commit.
        if (split_edit_.pending || tail_clear_.pending || !composedCommit_.empty() || longCommitWait_ ||
            (ngosen::keepsLastEditPerTurn(host_->field()) && !reportSinceEdit_ && monotonicUs() < editSentAtUs_ + EditOutWaitUs)) {
            report_request_waits_ = true;
            startReportRequestTimer();
            return;
        }
        // xterm.js sends its last commit to the terminal again on an empty one, and never reports typed letters.
        if (keepsOnlyCommits())
            return;
        --report_requests_left_;
        // Not input: it must not look like a key to the checks timed from the last one.
        sendOwnCommit("");
        NGOSEN_INFO("Ask the app for a report");
        startReportRequestTimer();
    }

    void TypingState::startReportRequestTimer() {
        const uint64_t until = monotonicUs() + EditHoldUs;
        if (report_timer_) {
            report_timer_->rearm(until);
            return;
        }
        report_timer_ = host_->startTimer(until, 1000, [this](Timer&) {
            const int left        = report_requests_left_;
            report_request_waits_ = false;
            requestReportWhileUnanswered();
            return report_requests_left_ != left || report_request_waits_;
        });
    }

    void TypingState::finishEditHold() {
        if (!edit_hold_)
            return;
        edit_hold_ = false;
        if (!is_deleting_.load(std::memory_order_acquire))
            replayBufferedKeys();
    }

    void TypingState::releaseKeysAfterSurroundingEdit() {
        if (replaying_) {
            // The replay that led here resets the engine once this returns, so the keys after this
            // one wait for the next turn; new keys queue behind them meanwhile.
            replay_timer_ = host_->startTimer(monotonicUs(), 0, [this](Timer&) {
                is_deleting_.store(false);
                replayBufferedKeys();
                return false;
            });
            return;
        }
        is_deleting_.store(false);
        replayBufferedKeys();
    }

    void TypingState::replaceThroughCommittedDel() {
        NGOSEN_INFO("Erase " + std::to_string(expected_backspaces_) + " characters with DEL");
        std::string out(static_cast<size_t>(expected_backspaces_), '\x7f');
        out += pending_commit_string_;
        expected_backspaces_     = 0;
        current_backspace_count_ = 0;
        pending_commit_string_.clear();
        logReplaceEnd("committed");
        // A timer can send this too, with no key after it to end the edit.
        is_deleting_.store(false, std::memory_order_release);
        replayBufferedKeys(std::move(out));
    }

    void TypingState::replaceThroughForwardedKeys() {
        // The XTEST count includes a sentinel that comes back to us; forwarded keys never do.
        const int count = expected_backspaces_ - 1;
        // A slow app can show these backspaces only after our commit; that report is our edit, not a click.
        unreportedDeleteLength_ = static_cast<unsigned int>(count);
        unreportedDeleteKey_    = keyCount_;
        unreportedOnFreshCopy_  = false;
        if (host_->field().frontend == "xim") {
            // We are inside the client's synchronous XIM request for the key that triggered this
            // replacement. Keys forwarded now reach the client before its reply, and libX11 may
            // hand them back to us unprocessed. Forward them once the reply has gone out.
            xim_backspaces_pending_  = true;
            xim_pending_backspaces_  = count;
            xim_commit_with_forward_ = ngosen::commitsWithForwardedKeys(host_->field());
            xim_forward_timer_       = host_->startTimer(ngosen::monotonicUs(), 0, [this](ngosen::Timer&) {
                sendPendingXimBackspaces();
                return false;
            });
        } else if (editKeyIsHeldInShell()) {
            heldAt_               = host_->surrounding();
            heldBackspaces_       = count;
            held_backspace_timer_ = host_->startTimer(ngosen::monotonicUs() + HeldBackspaceWaitUs, 1000, [this](ngosen::Timer&) {
                giveUpHeldBackspaces();
                return false;
            });
            return;
        } else {
            forwardBackspaces(count);
        }
        waitForForwardedBackspaces(count);
    }

    // GNOME Shell drops a key forwarded while the user holds that key down.
    bool TypingState::editKeyIsHeldInShell() const {
        return ngosen::keepsLastEditPerTurn(host_->field()) && ngosen::key::isBackspace(replacement_key_.sym) &&
            std::any_of(pressedKeys_.begin(), pressedKeys_.end(), ngosen::key::isBackspace);
    }

    bool TypingState::cursorMayHaveMoved() const {
        if (needEngineReset.load() || g_mouse_clicked.load(std::memory_order_acquire))
            return true;
        // A late report of the word itself moves the cursor by no more than the word.
        const Surrounding now = host_->surrounding();
        return now.isValid() && heldAt_.isValid() &&
            std::max(now.cursor(), heldAt_.cursor()) - std::min(now.cursor(), heldAt_.cursor()) > static_cast<unsigned int>(heldBackspaces_);
    }

    void TypingState::sendHeldBackspaces() {
        if (heldBackspaces_ == 0)
            return;
        if (cursorMayHaveMoved()) {
            dropHeldBackspaces();
            return;
        }
        const int count = std::exchange(heldBackspaces_, 0);
        forwardBackspaces(count);
        waitForForwardedBackspaces(count);
    }

    void TypingState::dropHeldBackspaces() {
        if (std::exchange(heldBackspaces_, 0) == 0)
            return;
        dropReplacementAfterFocusLoss();
        is_deleting_.store(false, std::memory_order_release);
    }

    // Backspace is held to erase more, so the word stays as shown for its repeats to erase.
    void TypingState::giveUpHeldBackspaces() {
        if (heldBackspaces_ == 0)
            return;
        auto typed = cursorMayHaveMoved() ? decltype(buffered_keys_){} : std::exchange(buffered_keys_, {});
        dropHeldBackspaces();
        buffered_keys_ = std::move(typed);
        if (!buffered_keys_.empty())
            replayBufferedKeys();
    }

    void TypingState::waitForForwardedBackspaces(int count) {
        NGOSEN_INFO("Forward " + std::to_string(count) + " backspaces");
        // If the copy never showed the word, a report from before its last key looks like one after the backspaces.
        backspacesForUnseenWord_ = host_->field().frontend == "wayland_v2" && sinceFocus_.seenText && host_->surrounding().isValid() &&
            !isEndsWith(textBeforeCursor(host_->surrounding()), surr_wait_.prefix + surr_wait_.deleted);
        unseenWordShown_ = false;
        waitForDeletion(nullptr, 4);
        // XIM, IBus and D-Bus clients queue forwarded keys, and on wayland_v2 they travel apart from the
        // commit, so the commit can overtake them.
        if (host_->field().frontend != "wayland" && surr_wait_.timerOnly && surr_wait_.timer) {
            deferTimedCommit(surr_wait_.startedAt + forwardWaitUs());
        }
    }

    void TypingState::sendPendingXimBackspaces() {
        if (!xim_backspaces_pending_)
            return;
        xim_backspaces_pending_ = false;
        if (!is_deleting_.load())
            return;
        forwardBackspaces(xim_pending_backspaces_);
        // Waiting would let the app draw the word without its letter first.
        if (xim_commit_with_forward_ && surr_wait_.pending)
            finishReplacement("immediate", false);
    }

    void TypingState::replayBufferedKeys(std::string committed) {
        if (fixStrayBeforeCommit())
            return;
        // Under GNOME, mutter sends one text-input "done" per main-loop turn and clients keep only the
        // last commit_string before it, so back-to-back commits lose all but the last ("đ" then "i"
        // shows "i"). Send the replacement and the replayed keys as one commit.
        std::string out = std::move(committed);
        // The held keys go out once the whole text has.
        if (longCommitWait_ || (needsParts(out) && !buffered_keys_.empty())) {
            commitReplayed(out);
            return;
        }
        if (enter_after_replacement_) {
            commitLastReplayed(out);
            if (longCommitWait_ || lineRepair_)
                return;
            // A key that edits the field after the commit leaves later reports nothing to compare.
            dropBackspaceCheck();
            const bool forwarded = !enter_key_live_;
            sendEnterAfterReplacement();
            if (forwarded && keysWaitForEnter()) {
                waitForEnterShown();
                if (!buffered_keys_.empty())
                    return;
            }
        }
        // The keys typed during the swap end the word.
        if (!buffered_keys_.empty())
            lockedWord_.reset();
        NGOSEN_INFO("Starting replay buffered keys");
        // Keys left for a later replay go on in the preedit too.
        const auto drained = std::unique_ptr<TypingState, void (*)(TypingState*)>(this, [](TypingState* state) {
            if (state->buffered_keys_.empty())
                state->replayOpensPreedit_ = false;
        });
        replaying_         = true;
        const auto guard   = std::unique_ptr<bool, void (*)(bool*)>(&replaying_, [](bool* flag) { *flag = false; });
        if (buffered_keys_.empty()) {
            commitLastReplayed(out);
            return;
        }
        auto keys = std::move(buffered_keys_);
        buffered_keys_.clear();
        // Letters go on with the symbol run; a replayed symbol ends its word unseen by the run, and a replayed
        // Backspace may remove the Space it trusted.
        const bool letters = std::all_of(keys.begin(), keys.end(), [this](const KeyEntry& key) { return isPlainLetter(key); });
        if (!letters)
            forgetTypedBreak();
        for (size_t i = 0; i < keys.size(); ++i) {
            if (needsParts(out)) {
                buffered_keys_.assign(keys.begin() + static_cast<std::ptrdiff_t>(i), keys.end());
                break;
            }
            if (letters && !keys[i].inSymbolRun)
                noteSymbolRunKey(keys[i].sym, host_->keyText(keys[i].sym), false);
            if (replayKey(keys, i, out))
                return;
        }
        // A word still open goes on in the preedit, where the next key shows all of it.
        std::string open;
        if (replayOpensPreedit_) {
            open = std::exchange(oldPreBuffer_, std::string());
            if (isEndsWith(out, open))
                out.resize(out.size() - open.size());
            else
                open.clear();
        }
        commitLastReplayed(out);
        if (!open.empty()) {
            host_->showPreedit(open, false);
            host_->refreshPreedit();
        }
        NGOSEN_INFO("Replay buffered keys done");
    }

    bool TypingState::isPlainLetter(const KeyEntry& key) const {
        const std::string text     = host_->keyText(key.sym);
        const bool        shortcut = (key.state & (ngosen::modifier::Ctrl | ngosen::modifier::Alt | ngosen::modifier::Super)) != 0U;
        return !shortcut && !key.actsOnField && text.size() == 1 && std::isalnum(static_cast<unsigned char>(text[0])) != 0;
    }

    std::optional<ngosen::EditKey> TypingState::replayedEditKey(uint32_t sym, uint32_t state) const {
        const bool forwards = forwardsEnterAfterCommit() || ngosen::mayReadKeysPerFrame(host_->field());
        if ((state & (ngosen::modifier::Ctrl | ngosen::modifier::Alt | ngosen::modifier::Super)) != 0U || !forwards)
            return std::nullopt;
        const bool shift = (state & ngosen::modifier::Shift) != 0U;
        if (ngosen::key::isEnter(sym))
            return shift ? ngosen::EditKey::ShiftReturn : ngosen::EditKey::Return;
        if (sym == ngosen::key::Tab || sym == ngosen::key::KP_Tab || sym == ngosen::key::ISO_Left_Tab)
            return shift || sym == ngosen::key::ISO_Left_Tab ? ngosen::EditKey::ShiftTab : ngosen::EditKey::Tab;
        return std::nullopt;
    }

    // Lines an editor leaves out have to be sent again before a key goes to the app.
    bool TypingState::repairsLinesFirst(const std::vector<KeyEntry>& keys, size_t i, std::string& out) {
        auto repair = lineRepairFor(out);
        if (!repair)
            return false;
        buffered_keys_.insert(buffered_keys_.begin(), keys.begin() + static_cast<std::ptrdiff_t>(i), keys.end());
        commitReplayed(out);
        startLineRepair(std::move(*repair));
        return true;
    }

    // Holds an Enter or Backspace after the commit as a typed Enter is, and leaves the keys after it for then.
    bool TypingState::holdReplayedKey(const std::vector<KeyEntry>& keys, size_t i, std::string& out, ngosen::EditKey key) {
        if (repairsLinesFirst(keys, i, out))
            return true;
        for (size_t j = i + 1; j < keys.size() && buffered_keys_.size() < MAX_BUFFERED_KEYS; ++j)
            buffered_keys_.push_back(keys[j]);
        commitReplayed(out);
        dropBackspaceCheck();
        // A Backspace held for the copy is never one GNOME Shell drops while it is down: its fields drop all forwarded keys.
        holdEnter(ngosen::surroundingTextLags(host_->field()) && !keys[i].heldForCopy && !keys[i].released, key);
        return true;
    }

    // The word ends here as on a typed cursor move.
    bool TypingState::holdReplayedFieldKey(const std::vector<KeyEntry>& keys, size_t i, std::string& out) {
        if (repairsLinesFirst(keys, i, out))
            return true;
        hasHistory_ = false;
        ResetEngine(bambooEngine_.handle());
        oldPreBuffer_.clear();
        lastWord_.clear();
        for (size_t j = i + 1; j < keys.size() && buffered_keys_.size() < MAX_BUFFERED_KEYS; ++j)
            buffered_keys_.push_back(keys[j]);
        commitReplayed(out);
        dropBackspaceCheck();
        // The key was released during the wait, so waiting for its release would only add delay.
        holdEnter(false);
        held_field_key_ = keys[i];
        return true;
    }

    void TypingState::commitReplayed(std::string& out) {
        if (!out.empty()) {
            // A report request sent while this commit's turn is open would replace it.
            reportSinceEdit_ = false;
            editSentAtUs_    = monotonicUs();
            editHalfText_.reset();
            editShowsHalf_ = false;
            commit(out);
            NGOSEN_INFO("Commit: " + logged(out));
            out.clear();
        }
    }

    void TypingState::commitLastReplayed(std::string& out) {
        auto repair = lineRepairFor(out);
        commitReplayed(out);
        if (repair)
            startLineRepair(std::move(*repair));
    }

    void TypingState::replaceDuringReplay(const std::vector<KeyEntry>& keys, size_t i, std::string& out, const std::string& deletedPart, const std::string& addedPart) {
        // Re-buffer remaining keys for next replay cycle.
        for (size_t j = i + 1; j < keys.size(); ++j) {
            if (buffered_keys_.size() < MAX_BUFFERED_KEYS) {
                buffered_keys_.push_back(keys[j]);
            }
        }
        // In xterm.js out would start a composed commit that has not reached the terminal yet; drop the unsent
        // tail instead of sending it only to backspace over it before it lands.
        if (!out.empty() && keepsOnlyCommits() && isEndsWith(deletedPart, out)) {
            const std::string unsent  = std::exchange(out, std::string());
            const std::string onField = deletedPart.substr(0, deletedPart.size() - unsent.size());
            if (isEndsWith(oldPreBuffer_, unsent))
                oldPreBuffer_.resize(oldPreBuffer_.size() - unsent.size());
            if (!wordAfterReplacement_.empty() && isStartsWith(oldPreBuffer_ + unsent, wordAfterReplacement_)) {
                wordAfterReplacement_ = oldPreBuffer_;
            } else {
                earlierWords_.clear();
                wordBeforeReplacement_.clear();
                wordAfterReplacement_.clear();
            }
            replayed_key_ = keys[i];
            performReplacement(oldPreBuffer_, onField, addedPart);
            return;
        }
        commitReplayed(out);
        replayed_key_ = keys[i];
        performReplacement(oldPreBuffer_, deletedPart, addedPart);
    }

    // Text the replay has not sent yet can change in place: nothing to delete, so nothing to wait for.
    bool TypingState::foldIntoReplay(std::string& out, const std::string& deletedPart, const std::string& addedPart) {
        if (!engine_->options().foldReplayReplacement || deletedPart.empty() || !isEndsWith(out, deletedPart))
            return false;
        NGOSEN_INFO("Fold replacement into the replay: " + logged(deletedPart) + " -> " + logged(addedPart));
        out.resize(out.size() - deletedPart.size());
        out += addedPart;
        // Counted as a replacement the user typed, so a field held back is tried again after as many words.
        sinceFocus_.copyWaitsHeldBack = checksGetAnswered() ? 0 : sinceFocus_.copyWaitsHeldBack + 1;
        // As trackEarlierWords, but the app never sees the form before the fold, so it is not an earlier word.
        if (!wordAfterReplacement_.empty() && isStartsWith(oldPreBuffer_, wordAfterReplacement_)) {
            wordAfterReplacement_ = oldPreBuffer_.substr(0, oldPreBuffer_.size() - deletedPart.size()) + addedPart;
        } else {
            earlierWords_.clear();
            wordBeforeReplacement_.clear();
            wordAfterReplacement_.clear();
        }
        return true;
    }

    void TypingState::noteSentDeletion(const Surrounding& surrounding, size_t count) {
        sentSteps_.clear();
        if (!unreportedOnFreshCopy_ || surrounding.cursor() != surrounding.anchor() || surrounding.cursor() < count)
            return;
        const std::string before = textBeforeCursor(surrounding);
        std::string       left   = before;
        for (size_t i = 0; i < count; ++i)
            utf8::eraseLastCodepoint(left);
        sentSteps_     = {before, left};
        sentStepsTail_ = textAfterCursor(surrounding);
    }

    bool TypingState::reportIsSentStep(const Surrounding& s) const {
        // Firefox reports a space at the end as U+00A0.
        // An app that still reports the old text after this long may have refused the edit.
        constexpr uint64_t EditShownUs = 300000;
        return !sentSteps_.empty() && monotonicUs() - editSentAtUs_ < EditShownUs && s.isValid() && s.cursor() == s.anchor() && textAfterCursor(s) == sentStepsTail_ &&
            std::any_of(sentSteps_.begin(), sentSteps_.end(), [&](const std::string& step) { return plainSpaces(step) == plainSpaces(textBeforeCursor(s)); });
    }

    // LibreOffice leaves a space at the end of a sentence out of the text it reports.
    bool TypingState::lacksSentSpace(const Surrounding& s) const {
        return keepsLastEditPerTurn(host_->field()) && !sentSteps_.empty() && sentStepsTail_.empty() && s.isValid() && s.cursor() == s.anchor() && textAfterCursor(s).empty() &&
            textBeforeCursor(s) + " " == sentSteps_.back();
    }

    Surrounding TypingState::fieldAfterEdits() const {
        const Surrounding s = host_->surrounding();
        if (!reportIsSentStep(s))
            return s;
        const auto cursor = static_cast<unsigned int>(utf8::length(sentSteps_.back()));
        return Surrounding(sentSteps_.back() + sentStepsTail_, cursor, cursor);
    }

    // The field as it will be once the text the replay holds is in it.
    Surrounding TypingState::fieldWithUnsent(const std::string& out) const {
        const Surrounding s = fieldAfterEdits();
        if (out.empty() || !s.isValid() || s.cursor() != s.anchor())
            return s;
        const std::string before = textBeforeCursor(s) + out;
        const auto        cursor = static_cast<unsigned int>(utf8::length(before));
        return Surrounding(before + textAfterCursor(s), cursor, cursor);
    }

    // Backspace right after a word Đoán dấu changed, where both keys waited for the app.
    std::optional<bool> TypingState::takeBackInReplay(const std::vector<KeyEntry>& keys, size_t i, std::string& out) {
        const auto change = takeBackLastChange(fieldWithUnsent(out));
        if (!change)
            return std::nullopt;
        std::string deletedPart;
        std::string addedPart;
        utf8::compareAndSplitStrings(change->shown, change->typed, deletedPart, addedPart);
        oldPreBuffer_     = change->shown;
        const bool folded = foldIntoReplay(out, deletedPart, addedPart);
        if (!folded)
            replaceDuringReplay(keys, i, out, deletedPart, addedPart);
        oldPreBuffer_ = change->open;
        hasHistory_   = !change->open.empty();
        return !folded;
    }

    // GNOME Shell can deliver a forwarded Backspace after the commits that follow it. Where the field is known
    // to take our edits through its text, the Backspace goes that way and keeps its place.
    bool TypingState::eraseThroughTextInReplay(const std::vector<KeyEntry>& keys, size_t i, std::string& out, const std::string& wordBefore) {
        const Surrounding field = fieldWithUnsent(out);
        if (!ngosen::keepsLastEditPerTurn(host_->field()) || !reportIsSentStep(host_->surrounding()) || field.cursor() == 0)
            return false;
        const std::string before = textBeforeCursor(field);
        std::string       left   = before;
        utf8::eraseLastCodepoint(left);
        const std::string erased = before.substr(left.size());
        const std::string word   = wordBefore.empty() ? erased : wordBefore;
        if (erased == "\n" || !isEndsWith(before, word))
            return false;
        const std::string open = std::exchange(oldPreBuffer_, word);
        replaceDuringReplay(keys, i, out, erased, "");
        oldPreBuffer_ = open;
        return true;
    }

    bool TypingState::replayKey(const std::vector<KeyEntry>& keys, size_t i, std::string& out) {
        backspaceBeforeKey_ = false;
        const bool shellKey = replaysShellKey(keys[i]);
        if (keys[i].actsOnField)
            return holdReplayedFieldKey(keys, i, out);
        auto        sym     = keys[i].sym;
        uint32_t    state   = keys[i].state;
        std::string keyUtf8 = host_->keyText(sym);
        // Google Docs ignores a line break inside a commit, and Tab must move focus, so these go as keys.
        const std::optional<ngosen::EditKey> sent = replayedEditKey(sym, state);
        if (mode() == ngosen::Mode::Off) {
            if (const auto stops = replayKeyWhileOff(keys, i, out))
                return *stops;
        }
        // As for a typed key: a word that ended in the replay takes no Backspace into the next one.
        if (oldPreBuffer_.empty())
            backspaceInWord_ = false;
        wordStatesKept_ = false;
        if (rawWord_ && !ngosen::key::isBackspace(sym)) {
            if (belongsToRawWord(sym, state)) {
                out += keyUtf8;
                return false;
            }
            rawWord_ = false;
        }
        if (ngosen::key::isBackspace(sym)) {
            // Nothing of it has reached the app yet, where the preedit would show the word a second time.
            if (replayOpensPreedit_ && endsInPlainCharacter(out)) {
                if (oldPreBuffer_.empty() || !isEndsWith(out, oldPreBuffer_)) {
                    ngosen::utf8::eraseLastCodepoint(out);
                    return false;
                }
                out.resize(out.size() - oldPreBuffer_.size());
                dropLetterForBackspace();
                out += oldPreBuffer_;
                return false;
            }
            if (const auto stops = takeBackInReplay(keys, i, out))
                return *stops;
            changedEarlierWords_ = false;
            // The Space fix still on its way can be taken back like one already shown.
            std::string       deletedPart;
            std::string       addedPart;
            const std::string restored = undoSpaceFix(deletedPart, addedPart);
            if (!restored.empty()) {
                const bool folded = foldIntoReplay(out, deletedPart, addedPart);
                if (!folded)
                    replaceDuringReplay(keys, i, out, deletedPart, addedPart);
                oldPreBuffer_ = restored;
                return !folded;
            }
            std::optional<std::string> edited;
            const std::string          wordBefore = oldPreBuffer_;
            const bool                 reopened   = !openBianWordAgain(deletedPart, addedPart).empty();
            if (reopened && (!addedPart.empty() || ngosen::utf8::length(deletedPart) > 1))
                edited = oldPreBuffer_;
            if (reopened || backspaceIntoKeysShownAsTyped(edited, deletedPart, addedPart)) {
                if (edited) {
                    const bool folded = foldIntoReplay(out, deletedPart, addedPart);
                    if (!folded)
                        replaceDuringReplay(keys, i, out, deletedPart, addedPart);
                    oldPreBuffer_    = *edited;
                    backspaceInWord_ = true;
                    return !folded;
                }
            } else {
                // Like a typed backspace: the engine drops a letter and the app deletes it after the commit.
                dropLetterForBackspace();
            }
            if (realtextLen.load(std::memory_order_acquire) > 0)
                realtextLen.fetch_sub(1, std::memory_order_acq_rel);
            // A forwarded Backspace could arrive after the next letter and erase that instead.
            if (!out.empty() && ((out.find('\n') != std::string::npos && endsInPlainCharacter(out)) || needsBackspaceReport() || ngosen::mayReadKeysPerFrame(host_->field()))) {
                ngosen::utf8::eraseLastCodepoint(out);
                return false;
            }
            // LibreOffice runs a Backspace after commits sent later, so it takes the last character itself: from the
            // text not sent yet, or through the text.
            if (ngosen::buffersTypedLetters(host_->field()) && keys[i].heldForCopy) {
                if (!out.empty()) {
                    ngosen::utf8::eraseLastCodepoint(out);
                    return false;
                }
                host_->deleteSurrounding(-1, 1);
                NGOSEN_INFO("Delete one character using surrounding text");
                return false;
            }
            if (eraseThroughTextInReplay(keys, i, out, wordBefore))
                return true;
            // Counted against the word as it is now, which keys replayed before it may have ended or reopened.
            if (!oldPreBuffer_.empty()) {
                backspaceInWord_ = true;
                noteBackspaceUnshown(wordBefore);
            }
            // At the press the word still held the letter this Backspace drops.
            backspaceBeforeKey_ = oldPreBuffer_.empty();
            return holdReplayedKey(keys, i, out, ngosen::EditKey::BackSpace);
        }
        if (keyUtf8.empty() && !sent) {
            return false;
        }
        if (sent == ngosen::EditKey::Tab || sent == ngosen::EditKey::ShiftTab) {
            if (repairsLinesFirst(keys, i, out))
                return true;
            // Like a typed Tab: it ends the word as it is and goes out at once, before focus moves on.
            commitReplayed(out);
            hasHistory_ = false;
            ResetEngine(bambooEngine_.handle());
            oldPreBuffer_.clear();
            forwardTap(*sent);
            return false;
        }

        lastWord_.clear();
        changedEarlierWords_ = false;
        if (shellKey) {
            out += keyUtf8;
            return false;
        }
        openCutBianWord(sym);
        if (ngosen::key::endsWord(sym))
            tellHowWordMayEnd(false, sym);
        else if (sent == ngosen::EditKey::Return)
            EngineSetDropKeptTail(bambooEngine_.handle(), mayFixKeptWordBeforeEnter() ? 1 : 0);
        const Surrounding field = fieldWithUnsent(out);
        if (oldPreBuffer_.empty())
            noteTextBeforeWord(field);
        EngineSetMovesSlippedKeys(bambooEngine_.handle(), diacritics_ != 0 && reportShows("", field) ? 1 : 0);
        bool processed = EngineProcessKeyEvent(bambooEngine_.handle(), sym, state) != 0U;
        EngineSetMovesSlippedKeys(bambooEngine_.handle(), 0);

        auto commitF = ngosen::UniqueCPtr<char>(EnginePullCommit(bambooEngine_.handle()));
        if (commitF && (*commitF.get() != 0)) {
            // A key sent on could reach the app before the change does.
            const bool        mayGuess  = processed && !sent;
            const auto        guess     = bian() || mayGuess ? takeGuess(commitF.get(), oldPreBuffer_, field, sym) : std::nullopt;
            const std::string shownNext = shownAfterCommit();
            const std::string committed = spelledAtWordEnd(guess ? guess->text : commitF.get()) + shownNext;
            if (guess)
                oldPreBuffer_ = spelledAtWordEnd(guess->before) + oldPreBuffer_;
            std::string deletedPart;
            std::string addedPart;
            ngosen::utf8::compareAndSplitStrings(oldPreBuffer_, committed, deletedPart, addedPart);
            const bool replacing = !deletedPart.empty();
            // The engine ends the word on Enter without taking it, so the Enter still has to go out.
            const std::string owed   = !processed && !sent && ngosen::key::isEnter(sym) ? keyUtf8 : std::string();
            const bool        folded = replacing && !sent && foldIntoReplay(out, deletedPart, addedPart);
            if (folded) {
                out += owed;
            } else if (replacing && keepsWordRawWhileCursorPast()) {
                if (guess)
                    dropGuessRun();
                rawWord_ = false;
                lastWord_.clear();
                if (sent)
                    return holdReplayedKey(keys, i, out, *sent);
                out += keyUtf8;
                return false;
            } else if (replacing) {
                if (sent) {
                    enter_after_replacement_ = true;
                    enter_after_key_         = *sent;
                }
                replaceDuringReplay(keys, i, out, deletedPart, addedPart + owed);
            } else {
                out += addedPart;
            }
            hasHistory_ = false;
            if (mayGuess && !bian())
                EngineEndWord(bambooEngine_.handle());
            else
                EngineResetAfterWord(bambooEngine_.handle());
            oldPreBuffer_ = shownNext;
            ngosen::UniqueCPtr<char> dropped(EnginePullDroppedWord(bambooEngine_.handle()));
            // Undoing the last word alone would take the changed earlier words with it.
            rememberWord(guess && !guess->before.empty() ? "" : committed, dropped.get());
            if (sent && !replacing)
                return holdReplayedKey(keys, i, out, *sent);
            if (!replacing)
                out += owed;
            return replacing && !folded;
        }

        if (sent)
            return holdReplayedKey(keys, i, out, *sent);
        if (!processed) {
            out += keyUtf8;
            return false;
        }

        hasHistory_ = true;
        realtextLen.fetch_add(1, std::memory_order_acq_rel);

        ngosen::UniqueCPtr<char> preeditC(EnginePullPreedit(bambooEngine_.handle()));
        std::string              preeditStr = (preeditC && (*preeditC.get() != 0)) ? preeditC.get() : "";

        std::string              deletedPart;
        std::string              addedPart;
        if (ngosen::utf8::compareAndSplitStrings(oldPreBuffer_, preeditStr, deletedPart, addedPart) == 0)
            return false;
        if (deletedPart.empty()) {
            if (!addedPart.empty()) {
                out += addedPart;
                oldPreBuffer_ = preeditStr;
            }
            return false;
        }
        if (!canSendBackspaces()) {
            out += keyUtf8;
            return false;
        }
        if (foldIntoReplay(out, deletedPart, addedPart)) {
            oldPreBuffer_ = preeditStr;
            return false;
        }
        if (keepsWordRawWhileCursorPast()) {
            out += keyUtf8;
            return false;
        }
        if (is_deleting_.load()) {
            is_deleting_.store(false, std::memory_order_release);
        }
        replaceDuringReplay(keys, i, out, deletedPart, addedPart);
        oldPreBuffer_ = preeditStr;
        return true;
    }

} // namespace ngosen
