/*
 * SPDX-FileCopyrightText: 2022-2022 CSSlayer <wengxt@gmail.com>
 * SPDX-FileCopyrightText: 2025 Võ Ngô Hoàng Thành <thanhpy2009@gmail.com>
 * SPDX-FileCopyrightText: 2026 Nguyễn Hoàng Kỳ  <nhktmdzhg@gmail.com>
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 *
 */
// Sending backspaces and waiting for the app to apply them.
#include "ngosen-state.h"
#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-keysym.h"
#include "ngosen-log.h"
#include "ngosen-strings.h"
#include "ngosen-utf8.h"
#include "ngosen-xtest.h"

#include <algorithm>
#include <cctype>
#include <string>
#include <string_view>

namespace ngosen {

    namespace {
        constexpr int LaggingReportWaitMs = 100;
        // A busy app over IBus can send its copy late, and backspaces sent instead overtake the commit (#362).
        constexpr int SlowCopyWaitMs = 700;
        // Long enough for WebKitGTK, and GNOME Shell before it, to take a preedit in a turn of its own.
        constexpr uint64_t ComposedCommitTurnUs = 15000;
        // A Wayland message holds 4096 bytes with its header, and mutter keeps one commit per turn.
        constexpr size_t   MaxCommitBytes   = 4000;
        constexpr uint64_t LongCommitTurnUs = 15000;
        // For an app that never shows a part as sent.
        constexpr uint64_t PartShownWaitUs = 200000;
        // Enough for an app that applies forwarded keys promptly to take them before the commit.
        constexpr int ForwardedKeysLandMs = 15;

        // The IBus copy can repeat the last letter of the active word before the reported caret.
        bool echoesWordEnd(std::u32string_view before, std::u32string_view after, size_t cursor, const std::string& word) {
            if (word.empty() || after.size() != before.size() + 1)
                return false;
            const size_t at = std::mismatch(before.begin(), before.end(), after.begin()).first - before.begin();
            if (!at || at >= cursor || after[at] != before[at - 1] || before.substr(at) != after.substr(at + 1))
                return false;
            const auto typed = ngosen::utf8::decode(word);
            return at >= typed.size() && before.substr(at - typed.size(), typed.size()) == typed;
        }
    } // namespace

    bool TypingState::sendBackspaceKeys(int count) const {
        if (!host_->pressSystemKeys(count)) {
            NGOSEN_ERROR("Cannot send backspaces");
            return false;
        }
        return true;
    }

    bool TypingState::deletionLooksDone() const {
        const auto s = host_->surrounding();
        // Until the app shows the word, its reports come from before the backspaces.
        if (!s.isValid() || (backspacesForUnseenWord_ && !unseenWordShown_)) {
            return false;
        }
        // A field that refocuses after edits reports itself empty for a moment each time (voz.vn in
        // Brave). With no prefix that empty report would pass the checks below.
        if (fieldBounces_ > 0 && surr_wait_.leavesText && !showsText(s))
            return false;
        // Deleting before the cursor keeps what follows it, so a wholly empty report is that refocus too.
        if (fieldBounces_ > 0 && surr_wait_.textAfterCursor && s.text().empty())
            return false;
        const std::string& t = s.text();
        // A snapshot identical to the one taken when the backspaces were sent cannot mean "done" by
        // content alone: when the app lags by a couple of keys, the stale snapshot looks exactly like
        // the finished state.
        if (!surr_wait_.sentSnapshot.empty() && t + "\x1f" + std::to_string(s.cursor()) == surr_wait_.sentSnapshot) {
            // Firefox may never send another state, so accept it after waitSurroundingMinPerKeyMs per
            // backspace, as long as a plain sleep. The immediate check still rejects it.
            const auto waited  = (ngosen::monotonicUs() - surr_wait_.startedAt) / 1000;
            const auto minimum = static_cast<uint64_t>(engine_->options().waitSurroundingMinPerKeyMs) * static_cast<uint64_t>(std::max(expected_backspaces_, 1));
            if (waited < minimum) {
                return false;
            }
        }
        auto it = t.begin();
        for (unsigned int i = 0; i < s.cursor() && it != t.end(); ++i) {
            it = ngosen::utf8::nextChar(it, t.end());
        }
        const std::string before(t.begin(), it);
        // Stale or half done: some of the text to delete is still there. Qt reports after each backspace.
        for (auto d = surr_wait_.deleted.begin(); d != surr_wait_.deleted.end();) {
            d = ngosen::utf8::nextChar(d, surr_wait_.deleted.end());
            if (isEndsWith(before, surr_wait_.prefix + std::string(surr_wait_.deleted.begin(), d)))
                return false;
        }
        // Messenger moves the cursor before it removes the text, so a snapshot can look done while
        // deleted chars still follow the cursor. Treat that as in progress (#267), unless the text after
        // the cursor is what it was when the backspaces were sent.
        if (!surr_wait_.deleted.empty() && it != t.end() && !(surr_wait_.sentSnapshotFresh && std::string(it, t.end()) == surr_wait_.afterAtSend)) {
            const std::string charAfter(it, ngosen::utf8::nextChar(it, t.end()));
            std::string       passed = surr_wait_.prefix;
            for (auto d = surr_wait_.deleted.begin(); d != surr_wait_.deleted.end();) {
                const auto next = ngosen::utf8::nextChar(d, surr_wait_.deleted.end());
                if (charAfter == std::string(d, next) && isEndsWith(before, passed)) {
                    return false;
                }
                passed.append(d, next);
                d = next;
            }
        }
        return isEndsWith(before, surr_wait_.prefix);
    }

    bool TypingState::handleReplacementBackspace(ngosen::KeyPress& event, uint32_t currentSym, int sleepTime) {
        if (!is_deleting_.load()) {
            return false;
        }
        if (ngosen::key::isBackspace(currentSym)) {
            noteKeyReturn();
            if (pacing_.active)
                --pacing_.out;
            if (pacing_.checking) {
                pacing_.checking = false;
                event.accept();
                // The sentinel goes with the last deletion.
                const int left = expected_backspaces_ - current_backspace_count_;
                sendPacedKeys(left == 2 ? 2 : 1);
                return true;
            }
            current_backspace_count_ += 1;
            if (current_backspace_count_ < expected_backspaces_) {
                if (pacing_.active && expected_backspaces_ - current_backspace_count_ > 1) {
                    pacing_.checking = true;
                    sendPacedKeys(1);
                }
                return false; // Allow intermediate backspaces to reach the app to clear autofill/old text.
            }
            if (std::exchange(pacing_.active, false) && pacing_.quick)
                ++sinceFocus_.quickReplacements;
            return waitForDeletion(&event, sleepTime);
        }
        return false;
    }

    // One quick return can be a press that went out just before a frame. Those of a paced replacement are spread
    // over several frames, so all of them are quick only where the app reads keys as they come.
    void TypingState::noteKeyReturn() {
        if (pacing_.sentAt == 0)
            return;
        if (ngosen::monotonicUs() - pacing_.sentAt >= QuickReturnUs) {
            pacing_.quick                 = false;
            sinceFocus_.quickReplacements = 0;
        }
        pacing_.sentAt = 0;
    }

    void TypingState::sendPacedKeys(int count) {
        surr_wait_.focusRetries = 0;
        // Frames can fall into step with one fixed gap, so that every press comes back quickly.
        const uint64_t gapUs = FrameKeyReadUs + (pacing_.gaps++ % 4) * FrameGapStepUs;
        replaceTimer(pacing_.timer, startWaitTimer(ngosen::monotonicUs() + gapUs, [this, count](ngosen::Timer& t) {
                         if (!pacing_.active || !is_deleting_.load())
                             return false;
                         // A key sent now would go to the window that has the focus.
                         if (!host_->hasFocus()) {
                             if (focusMayReturn() || ++surr_wait_.focusRetries <= 5) {
                                 t.rearm(ngosen::monotonicUs() + 2000);
                                 return true;
                             }
                             dropTextAfterFocusLoss();
                             return false;
                         }
                         if (g_mouse_clicked.exchange(false, std::memory_order_acq_rel)) {
                             stopPacingAfterClick();
                             return false;
                         }
                         if (!sendBackspaceKeys(count)) {
                             pacing_.active = false;
                             dropFailedDeletion(true);
                             return false;
                         }
                         pacing_.out    = count;
                         pacing_.sentAt = ngosen::monotonicUs();
                         return false;
                     }));
    }

    // The cursor may be in other text now, which the next press would erase.
    void TypingState::stopPacingAfterClick() {
        NGOSEN_INFO("Clicked during a replacement, dropping the rest of it");
        dropReplacementText("clicked, text dropped");
        is_deleting_.store(false);
        auto typedMeanwhile = std::move(buffered_keys_);
        clearAllBuffers();
        buffered_keys_ = std::move(typedMeanwhile);
        replayBufferedKeys();
    }

    // The old field can no longer take the text. Reset only this field's state; is_deleting_ is shared and the
    // new field may be replacing.
    void TypingState::dropTextAfterFocusLoss() {
        NGOSEN_INFO("Timer: input context lost focus, dropping text");
        dropReplacementText("focus lost, text dropped");
    }

    // The old text is still in the field, so the new text would come out twice.
    void TypingState::dropFailedDeletion(bool fromTimer) {
        if (!bian()) {
            finishReplacement("backspaces not sent", fromTimer);
            return;
        }
        deletionFailed_ = true;
        dropBackspaceCheck();
        dropReplacementText("backspaces not sent, text dropped");
        is_deleting_.store(false);
        replayBufferedKeys();
    }

    void TypingState::dropReplacementText(const char* reason) {
        logReplaceEnd(reason);
        pacing_.active           = false;
        surr_wait_.pending       = false;
        surr_wait_.timerOnly     = false;
        expected_backspaces_     = 0;
        current_backspace_count_ = 0;
        pending_commit_string_.clear();
        EngineEditDropped(bambooEngine_.handle());
    }

    // Waits until the app has applied the backspaces, then commits. `event` is the returning sentinel
    // backspace on the XTEST path, or null when the backspaces were forwarded.
    bool TypingState::waitForDeletion(ngosen::KeyPress* event, int sleepTime) {
        // Some apps (Konsole) declare surrounding text but always send it empty, and xterm.js never shows
        // backspaces in its copy; nothing can match, so use the timed wait.
        const bool emptySnapshot = host_->surrounding().text().empty() || surr_silent_ || keepsOnlyCommits() || stillReport_.marked;
        const bool waitEvent     = engine_->options().waitSurroundingEvent;
        if (waitEvent && emptySnapshot) {
            NGOSEN_INFO(surr_silent_ ? "Surr wait skip: silent app" : "Surr wait skip: empty snapshot");
        }
        bool skipFrozenWait = false;
        if (waitEvent && !emptySnapshot && surr_frozen_) {
            const int probeEvery = std::max(engine_->options().waitSurroundingProbeEvery, 1);
            ++surr_frozen_probe_count_;
            if (surr_frozen_probe_count_ % probeEvery != 0) {
                skipFrozenWait = true;
            }
        }
        if (waitEvent && !emptySnapshot && !skipFrozenWait)
            return startSurroundingWait(event);
        return startTimedWait(event, sleepTime, skipFrozenWait);
    }

    bool TypingState::startSurroundingWait(ngosen::KeyPress* event) {
        // Sleeping blocks the single event loop, so no update could arrive. Return to the loop
        // and watch for updates from now on; a fresh watcher ignores the previous replacement's
        // late events. Keys typed meanwhile go to buffered_keys_.
        if (event != nullptr) {
            event->accept();
        }
        surr_wait_.startedAt = ngosen::monotonicUs();
        // After a timeout the app is lagging (Firefox) and its snapshot is stale: skip the
        // immediate check.
        if (surr_snapshot_trusted_ && deletionLooksDone()) {
            NGOSEN_INFO("Skip retry");
            deliverAfterDeletion("immediate", false);
            return true;
        }
        surr_wait_.pending          = true;
        surr_wait_.eventCount       = 0;
        surr_wait_.sawOtherSnapshot = false;
        surr_wait_.watching         = true;
        // Two timeouts in a row: this app does not update while deleting. Use the short timeout
        // until an event matches again.
        // Behind GNOME Shell's IBus bridge a slow app can apply our backspace after the commit sent once we stop
        // waiting, and the backspace then erases the new letter (#362), so the short timeout is no shorter there.
        const ngosen::Options& options   = engine_->options();
        const int              floorMs   = ngosen::surroundingTextLags(host_->field()) ? LaggingReportWaitMs : 0;
        int                    timeoutMs = std::max(surr_timeout_streak_ >= 2 ? options.waitSurroundingShortMs : options.waitSurroundingTimeoutMs, floorMs);
        // Only with a check open on this replacement: it is what notices backspaces overtaking the commit,
        // after which this field is too busy for the short wait.
        if (std::string_view(replace_method_) == "forwarded backspaces" && ngosen::reportsLateAfterForwardedKeys(host_->field()) && backspaceCheck_ && !sinceFocus_.backspacesLate)
            timeoutMs = std::min(timeoutMs, ForwardedKeysLandMs);
        const auto timeout = static_cast<uint64_t>(timeoutMs) * 1000ULL;
        // Check once at the threshold first: many apps report "done" before it and then go quiet.
        const auto threshold     = static_cast<uint64_t>(engine_->options().waitSurroundingMinPerKeyMs) * static_cast<uint64_t>(std::max(expected_backspaces_, 1)) * 1000ULL;
        const auto firstDeadline = threshold < timeout ? surr_wait_.startedAt + threshold : surr_wait_.startedAt + timeout;
        replaceTimer(surr_wait_.timer, startWaitTimer(firstDeadline, [this, timeout](ngosen::Timer& t) {
                         if (!surr_wait_.pending || surr_wait_.timerOnly || !is_deleting_.load()) {
                             return false;
                         }
                         const auto waited = ngosen::monotonicUs() - surr_wait_.startedAt;
                         if (waited + 1000 < timeout) {
                             if (deletionLooksDone()) {
                                 deliverAfterDeletion("threshold", true);
                                 return false;
                             }
                             t.rearm(surr_wait_.startedAt + timeout);
                             return true;
                         }
                         if (backspacesForUnseenWord_ && waited + 1000 < UnseenWordForwardWaitUs) {
                             NGOSEN_INFO("Copy has not shown the word, wait longer before the commit");
                             t.rearm(surr_wait_.startedAt + UnseenWordForwardWaitUs);
                             return true;
                         }
                         // Also behind IBus: Chrome on GNOME can apply the last backspace, and report any, after its wait.
                         const uint64_t bounceUs = bouncingFieldWaitUs();
                         if (fieldBounces_ > 0 && waited + 1000 < bounceUs && !deletionLooksDone()) {
                             NGOSEN_INFO("Field refocuses after edits, wait longer before the commit");
                             t.rearm(surr_wait_.startedAt + bounceUs);
                             return true;
                         }
                         if (waitsForFieldToSettle(t))
                             return true;
                         if (deferLaggingCommit("timeout"))
                             return false;
                         finishReplacement("timeout", true);
                         return false;
                     }));
        return true;
    }

    bool TypingState::startTimedWait(ngosen::KeyPress* event, int sleepTime, bool skipFrozenWait) {
        // Frozen snapshot: sleep at least waitSurroundingMinPerKeyMs x (N - 1) instead of, not on
        // top of, the normal sleep.
        const int perKeyMs = skipFrozenWait ? std::max(sleepTime, engine_->options().waitSurroundingMinPerKeyMs) : sleepTime;
        int       waitMs   = perKeyMs * (expected_backspaces_ - 1);
        // A backspace the client hands back can reach the text a few ms after the sentinel: XIM clients,
        // and WPS Spreadsheets on its cell after keys sent to its window.
        const ngosen::Field field = host_->field();
        if ((field.frontend == "xim" || ngosen::takesSentKeyEvents(field)) && std::string_view(replace_method_) == "system backspaces")
            waitMs = std::max(waitMs, static_cast<int>((ngosen::commitCanPassSentKeys(field) ? WineSentKeysWaitUs : ForwardWaitUs) / 1000));
        // Validate surr cursor pos should match realtextLen after all BS applied
        const auto surr = host_->surrounding();
        if (skipFrozenWait) {
            NGOSEN_INFO("Skip retry (frozen)"); // retrying 3 x 2 ms is pointless on a frozen snapshot
        } else if (surr.isValid() && surr.cursor() == realtextLen.load(std::memory_order_acquire)) {
            NGOSEN_INFO("Skip retry");
        } else if (!host_->field().surroundingText) {
            // No surrounding text capability (gnome-terminal, Chromium on X11): retrying cannot help.
            NGOSEN_INFO("Skip retry (no surrounding capability)");
        } else {
            // Retry x3 (2 ms each) for apps whose snapshot is not valid yet. Use a timer, not
            // sleep_for, so the event loop can deliver a fresh snapshot.
            waitMs += 3 * 2;
        }
        if (event != nullptr) {
            event->accept(); // filter out the returning sentinel backspace
        }
        if (waitMs <= 0) {
            finishReplacement("immediate", false);
            return true;
        }
        // Wait on a timer rather than sleep_for, which would block the fcitx5 event loop. Keys
        // arriving meanwhile go to buffered_keys_ because is_deleting_ is set.
        surr_wait_.pending      = true;
        surr_wait_.timerOnly    = true;
        surr_wait_.eventCount   = 0;
        surr_wait_.focusRetries = 0;
        surr_wait_.startedAt    = ngosen::monotonicUs();
        surr_wait_.deliverAt    = surr_wait_.startedAt + (static_cast<uint64_t>(waitMs) * 1000ULL);
        replaceTimer(surr_wait_.timer, startWaitTimer(surr_wait_.deliverAt, [this](ngosen::Timer& t) { return onTimedWaitTimer(t); }));
        return true;
    }

    bool TypingState::onTimedWaitTimer(ngosen::Timer& t) {
        if (!surr_wait_.pending || !surr_wait_.timerOnly) {
            return false;
        }
        if (!is_deleting_.load()) { // the replacement was cancelled elsewhere (navigation key...)
            surr_wait_.pending   = false;
            surr_wait_.timerOnly = false;
            return false;
        }
        if (waitsForRedraw()) {
            t.rearm(ngosen::monotonicUs() + 2000);
            return true;
        }
        if (!host_->hasFocus()) {
            // Chromium X11 leaves and re-enters the field within ~0.3 ms; a commit in that gap is
            // lost. Give it a moment to come back.
            if (focusMayReturn() || ++surr_wait_.focusRetries <= 5) {
                t.rearm(ngosen::monotonicUs() + 2000);
                return true;
            }
            dropTextAfterFocusLoss(); // the user really switched windows
            return false;
        }
        if (waitsForFieldToSettle(t))
            return true;
        finishReplacement("timer", true);
        return false;
    }

    uint64_t TypingState::bouncingFieldWaitUs() const {
        return std::max<uint64_t>(BouncingFieldWaitUs, BouncingFieldPerBackspaceUs * static_cast<uint64_t>(expected_backspaces_));
    }

    bool TypingState::needsBackspaceReport() const {
        if (!fieldBounces_ || !sinceFocus_.seenText || surr_wait_.sentSnapshotFresh)
            return false;
        const auto field = host_->field();
        return field.surroundingText && ngosen::surroundingTextLags(field) && !pageHidesBackspaces();
    }

    // A commit sent while a refocusing field is only passing through lands after it has left again.
    bool TypingState::fieldStillSettling() const {
        const auto elapsed = ngosen::monotonicUs() - surr_wait_.startedAt;
        if (focusJustReturned() && elapsed < bouncingFieldWaitUs() + BouncingFieldWaitUs)
            return true;
        // Even a field that hides commits can be slow to process the next Backspace.
        if (unreportedCommitLength_ && surr_wait_.eventCount > 0)
            return false;
        return surr_wait_.timerOnly && !surr_wait_.deletionShown && elapsed < LaggingReportWaitMs * 1000ULL && needsBackspaceReport();
    }

    bool TypingState::waitsForFieldToSettle(ngosen::Timer& t) {
        if (!fieldStillSettling())
            return false;
        t.rearm(ngosen::monotonicUs() + 2000);
        return true;
    }

    uint64_t TypingState::forwardWaitUs() const {
        const Field field = host_->field();
        if (ngosen::surroundingTextLags(field))
            return ShellForwardWaitUs;
        // With no copy nothing reports the deletion, so only time keeps the commit clear of that update.
        const bool noCopy = (!sinceFocus_.seenText && !host_->surrounding().isValid()) || stillReport_.marked;
        return noCopy && ngosen::commitCanCrossStateUpdate(field) ? UpdateForwardWaitUs : ForwardWaitUs;
    }

    // A report that differs from a send-time copy still showing the word can only come after the
    // backspaces reached the app. An app GNOME Shell has not named yet may be one whose reports run ahead
    // of it; a page that keeps its own text, as Lark does, never reports the deletion done.
    bool TypingState::reportFollowsBackspaces(const char* reason) const {
        const Field field = host_->field();
        return std::string_view(reason) == "event" && surr_wait_.sentSnapshotFresh && surr_wait_.sawOtherSnapshot && field.appNameCurrent && !ngosen::namesNoApp(field);
    }

    bool TypingState::deferLaggingCommit(const char* reason) {
        if (!ngosen::surroundingTextLags(host_->field()))
            return false;
        // A report from before the forwarded keys were applied can look like the finished deletion.
        const uint64_t nowUs   = ngosen::monotonicUs();
        const bool     early   = nowUs < surr_wait_.startedAt + forwardWaitUs() && reportFollowsBackspaces(reason);
        const uint64_t floorUs = early ? nowUs : surr_wait_.startedAt + forwardWaitUs();
        if (nowUs >= floorUs && host_->hasFocus() && !waitsForRedraw())
            return false;
        noteWaitOutcome(reason);
        surr_wait_.pending      = true;
        surr_wait_.timerOnly    = true;
        surr_wait_.focusRetries = 0;
        surr_wait_.deliverAt    = std::max(floorUs, nowUs + 1000);
        replaceTimer(settle_timer_, startWaitTimer(surr_wait_.deliverAt, [this](ngosen::Timer& t) { return onTimedWaitTimer(t); }));
        return true;
    }

    void TypingState::forwardBackspaces(int count) {
        if (count > 0)
            unconfirmedBackspacesUs_ = ngosen::monotonicUs();
        if (sinceFocus_.erasedSinceReport >= 0)
            sinceFocus_.erasedSinceReport += count;
        // A release costs nothing when the key is up, and lets the press through when it is not.
        if (count > 0 && ngosen::mayHoldForwardedKeyDown(host_->field()))
            host_->forwardKey(ngosen::EditKey::BackSpace, true, lastPressTime_ + forwardsSincePress_);
        for (int i = 0; i < count; ++i) {
            forwardTap(ngosen::EditKey::BackSpace);
        }
    }

    bool TypingState::canSendBackspaces() const {
        const Field field = host_->field();
        if (field.sendsNoKeys)
            return field.surroundingText || ngosen::erasesWithCommittedDel(field);
        return ngosen::forwardsBackspaces(field) || ngosen::erasesWithCommittedDel(field) || xtestAvailable() || ngosen::takesSentKeyEvents(field) || field.shellPressesKeys;
    }

    void TypingState::deferTimedCommit(uint64_t deliverAtUs) {
        if (surr_wait_.timer && deliverAtUs > surr_wait_.deliverAt) {
            surr_wait_.deliverAt = deliverAtUs;
            surr_wait_.timer->rearm(deliverAtUs);
        }
    }

    // A field that shows letters within a few ms and, as Brave does at every key event, still reports the word
    // without one twice after its release lost it; a single late report may only be held up.
    void TypingState::notePassedLetterReport() {
        constexpr uint64_t LetterShownUs = 40000;
        constexpr uint64_t LetterLostUs  = 100000;
        if (!passedLetter_ || passedLetter_->shown)
            return;
        const Surrounding s          = host_->surrounding();
        const uint64_t    sincePress = monotonicUs() - passedLetter_->pressedUs;
        if (s.isValid() && isEndsWith(oldPreBuffer_, passedLetter_->text) && isEndsWith(textBeforeCursor(s), oldPreBuffer_)) {
            passedLetter_->shown = true;
            letterShownFast_     = sincePress < LetterShownUs;
        } else if (passedLetter_->released) {
            ++passedLetter_->staleReports;
            passedLetter_->lostLate = passedLetter_->staleReports >= 2 && sincePress >= LetterLostUs;
        }
    }

    // A report that our commits never change only tells where the field stood, so waiting for it only delays.
    void TypingState::noteStillReport() {
        StillReport&      still  = stillReport_;
        const Surrounding report = host_->surrounding();
        if (!report.isValid())
            return;
        if (!still.first.isValid())
            still.first = report;
        else if (!(report == still.first))
            still.moved = true;
        else if (commitCount_ > still.commits)
            ++still.ignored;
        still.commits = commitCount_;
        // An empty field has its own waits.
        const bool marked = !still.moved && !report.text().empty() && still.ignored >= MinIgnoredCommits;
        if (marked == still.marked)
            return;
        still.marked = marked;
        NGOSEN_INFO(marked ? "Report never changes: edit without waiting for it" : "Report changed: wait for it again");
        engine_->recorder().add("still", marked ? "the app reports the same text after our commits; edit without waiting for it" : "the report changed; wait for it again");
    }

    void TypingState::surroundingUpdated() {
        notePassedLetterReport();
        if (surr_wait_.pending && surr_wait_.timerOnly && host_->hasFocus())
            ++surr_wait_.eventCount;
        // A wait that starts while this report is handled sees only the next report.
        const bool        waiting    = surr_wait_.watching;
        const bool        overtyping = overtype_.watching;
        const std::string report     = host_->field().hidesText() ? "hidden" : ngosen::describeSurrounding(host_->surrounding());
        sinceFocus_.reported         = sinceFocus_.reported || host_->surrounding().isValid();
        reportSinceEdit_             = true;
        reportSincePart_             = true;
        editShowsHalf_               = editHalfText_ && host_->surrounding().text() == *editHalfText_;
        sinceFocus_.spaceAtEndShown  = sinceFocus_.spaceAtEndShown || showsSpaceAtEnd(host_->surrounding());
        // The page moved on, so the same text later is another line.
        if (!(host_->surrounding() == editSentOnReport_))
            editSentOnReport_ = {};
        if (!reportIsSentStep(host_->surrounding()) && !lacksSentSpace(host_->surrounding()))
            sentSteps_.clear();
        // Another selection, even if the user comes back to the same one later.
        const Surrounding& now = host_->surrounding();
        if (askedSelection_ && (std::min(now.cursor(), now.anchor()) != askedSelection_->from || std::max(now.cursor(), now.anchor()) != askedSelection_->to))
            askedSelection_.reset();
        noteStillReport();
        if (host_->hasFocus() && host_->surrounding().isValid() && !host_->field().hidesText())
            checkLettersInReport(host_->surrounding());
        if (ngosen::keepsLastEditPerTurn(host_->field())) {
            noteCursorPast(host_->surrounding());
            noteEcho(host_->surrounding());
        }
        // A repeat that a wait acts on stays in the log for its timing.
        if (waiting || overtyping || key_report_.pending)
            engine_->recorder().add("app", report);
        else
            engine_->recorder().addSurrounding(report);
        if (host_->hasFocus()) {
            checkFieldAfterKeptReset();
            noteRepeatedText(host_->surrounding());
            checkCursorJump();
            checkRetoneReport();
        }
        if (host_->hasFocus() && host_->surrounding().isValid()) {
            // A field that was emptied before focus left should still be empty on return.
            const bool emptied = surr_wait_.deletionShown && surr_wait_.sentSnapshotFresh && !surr_wait_.leavesText;
            if (editFocusOuts_ && emptied && surr_wait_.pending && surr_wait_.timerOnly && is_deleting_.load(std::memory_order_acquire) &&
                ngosen::surroundingTextLags(host_->field()) && showsTextBesidesMark(host_->surrounding()) &&
                // The text from before the deletion is this field catching up.
                !(host_->surrounding().anchor() == host_->surrounding().cursor() && reportKey(host_->surrounding()) == surr_wait_.sentSnapshot)) {
                surr_wait_.pending   = false;
                surr_wait_.timerOnly = false;
                dropReplacementAfterFocusLoss();
                is_deleting_.store(false, std::memory_order_release);
            }
            if (keepsOnlyCommits() && showsText(host_->surrounding()))
                xtermText_ = host_->surrounding().text();
            if (!xtermText_.empty() && host_->surrounding().text() == xtermText_ && sinceFocus_.firstLetter == 0) {
                sinceFocus_.seenText     = false;
                sinceFocus_.commitsShown = xtermText_;
            } else if (showsText(host_->surrounding()))
                sinceFocus_.seenText = true;
            else if (keyCount_ == sinceFocus_.keysAtFocus)
                sinceFocus_.seenEmpty = true;
        }
        noteAutofill(host_->surrounding());
        if (host_->hasFocus()) {
            noteWordStateReport(host_->surrounding());
            noteBackspaceShown(host_->surrounding());
            noteLinesReport();
        }
        checkSurroundingReport();
        checkBackspaceReport();
        noteStrayReport();
        surr_silent_        = false;
        surr_silent_streak_ = 0;
        if (completesLetter(host_->surrounding()))
            completion_report_ = host_->surrounding();
        else if (!(host_->surrounding() == completion_report_))
            completion_report_ = Surrounding{};
        if (!(host_->surrounding() == reportAtKey_))
            keySinceReport_ = false;
        // A report with focus away may be another app's; the next report or the timer ends the wait.
        // wlroots drops an edit sent before the done event that follows this report, so the timer sends it.
        if (key_report_.pending && key_report_.untilCopyFits && host_->hasFocus() && !host_->surrounding().isValid()) {
            if (!key_report_.expectedCopy.isValid()) {
                key_report_.expectedCopy = expectedCopyAfterReplay();
                if (!key_report_.expectedCopy.isValid())
                    finishKeyReportWait(false, false);
            }
        } else if (key_report_.pending && key_report_.untilCopyFits && host_->hasFocus() && copyWaitDone() &&
                   // A stale copy can come before the one the replay leads to; only that one ends the wait.
                   (!key_report_.expectedCopy.isValid() || host_->surrounding() == key_report_.expectedCopy)) {
            key_report_.copyFits   = true;
            sinceFocus_.copyFitted = true;
            if (!ngosen::namesNoApp(host_->field()))
                engine_->noteCopyFitted(host_->field().frontend, host_->field().program);
            key_report_.timer->rearm(ngosen::monotonicUs());
        } else if (key_report_.pending && !key_report_.untilCopyFits && host_->hasFocus()) {
            // Calc answers our Shift with an empty field when the key went to a cell not being edited.
            const auto s = host_->surrounding();
            finishKeyReportWait(s.isValid() && !(ngosen::reportsFieldOnlyOnKey(host_->field()) && s.text().empty()), false);
        }
        if (waiting)
            onWaitSurroundingUpdated();
        if (overtyping)
            onOvertypeSurroundingUpdated();
        // The check closes once the app shows the edit, which it can only do after mutter sent it.
        if (edit_hold_ && !surrCheck_)
            finishEditHold();
        // Not from inside the report: a commit sent while wayland_v2 handles one can be dropped.
        if (keys_wait_for_enter_ && fieldShowsEnter()) {
            wait_after_bounce_ = false;
            enter_shown_timer_->rearm(ngosen::monotonicUs());
        }
    }

    // IBus can lose its copy before showing a letter sent with or just after a timed-out edit.
    Surrounding TypingState::expectedCopyAfterReplay() const {
        const auto& h = sinceFocus_;
        if (!ngosen::surroundingTextLags(host_->field()) || !copyWaitsRunOut_ || !unreportedCommitLength_ || editFocusOuts_ || key_report_.deleted.empty() ||
            h.committedSinceReport.empty() || h.passedAtLastCommit > h.passedAfterCommit.size())
            return {};
        // Earlier passed letters can already have been replaced by a later commit.
        const std::string inserted = h.committedSinceReport + h.passedAfterCommit.substr(h.passedAtLastCommit);
        if (!isEndsWith(inserted, surr_wait_.prefix + key_report_.deleted))
            return {};
        // The same word may already occur earlier in the field.
        const Surrounding last{lastSurroundingText_, lastSurroundingCursor_, lastSurroundingAnchor_};
        if (!unreportedDeleteLength_ || last.cursor() < unreportedDeleteLength_ || last.anchor() != last.cursor() || last.cursor() > utf8::length(last.text()) ||
            reportKey(last) != surr_wait_.sentSnapshot)
            return {};
        const unsigned int at     = last.cursor() - unreportedDeleteLength_;
        const unsigned int cursor = at + utf8::length(inserted);
        return {textBeforeCursor({last.text(), at, at}) + inserted + textAfterCursor(last), cursor, cursor};
    }

    constexpr uint64_t KeyReportWaitUs = 20000;

    // The app reported text before this key but not with it, or it reports the field only on a key.
    bool TypingState::waitsForKeyReport() const {
        return hasLastSurrounding_ && (!host_->field().surroundingText || ngosen::reportsFieldOnlyOnKey(host_->field()));
    }

    void TypingState::startKeyReportWait(const std::string& deletedPart, const std::string& addedPart, bool untilCopyFits) {
        key_report_.expectedCopy    = {};
        key_report_.heldWithoutCopy = std::nullopt;
        key_report_.untilCopyFits   = untilCopyFits;
        key_report_.copyFits        = false;
        key_report_.key             = live_key_ ? *live_key_ : replayed_key_;
        key_report_.deleted         = deletedPart;
        key_report_.added           = addedPart;
        key_report_.pending         = true;
        key_report_.startedUs       = ngosen::monotonicUs();
        surr_wait_.focusRetries     = 0;
        is_deleting_.store(true, std::memory_order_release);
        if (ngosen::reportsFieldOnlyOnKey(host_->field())) {
            // The key itself never reaches the app, so give it one that types nothing.
            forwardTap(ngosen::EditKey::Shift);
        }
        // Firefox over GTK 3 can stay quiet about typed keys after an edit until something asks, and
        // LibreOffice about letters it lets out of its buffer.
        if (untilCopyFits && (ngosen::keepsOldCopyAfterEdit(host_->field()) || ngosen::keepsLastEditPerTurn(host_->field()) || ngosen::buffersTypedLetters(host_->field())))
            askForReportAfterEdit();
        // A field that never sent a fitting copy may not report at all, so it keeps the short wait.
        const Field field       = host_->field();
        const bool  appFitted   = !ngosen::namesNoApp(field) && engine_->copyFitted(field.frontend, field.program);
        const bool  waitsLonger = (((sinceFocus_.copyFitted || appFitted) && ngosen::reportsReplacementsWithLaterKey(field)) || ngosen::appliesDeletionsEarly(field) ||
                                   ngosen::buffersTypedLetters(field)) &&
            !sinceFocus_.longWaitRanOut;
        copyWaitLong_ = untilCopyFits && waitsLonger;
        // The Backspace that takes a completion away runs late in LibreOffice, like any Backspace there.
        const int      copyWaitMs = waitsLonger || completion_cleared_ ? SlowCopyWaitMs : 2 * LaggingReportWaitMs;
        const uint64_t waitUs     = untilCopyFits ? static_cast<uint64_t>(copyWaitMs) * 1000ULL : KeyReportWaitUs;
        // LibreOffice lets the letters out whenever its queue runs dry, so keep asking until then.
        if (untilCopyFits && ngosen::buffersTypedLetters(field))
            report_requests_left_ = static_cast<int>(waitUs / EditHoldUs);
        // A replay from the timer can start the next wait, so the timer is rearmed rather than replaced.
        if (key_report_.timer) {
            key_report_.timer->rearm(ngosen::monotonicUs() + waitUs);
            return;
        }
        key_report_.timer = host_->startTimer(ngosen::monotonicUs() + waitUs, 1000, [this](ngosen::Timer& t) {
            if (!host_->hasFocus()) {
                // A bounce can span the deadline, so give it a moment to come back.
                if (focusMayReturn() || ++surr_wait_.focusRetries <= 5) {
                    t.rearm(ngosen::monotonicUs() + 2000);
                    return true;
                }
                dropReplacementAfterFocusLoss();
                return false;
            }
            if (key_report_.untilCopyFits && !key_report_.expectedCopy.isValid()) {
                if (!key_report_.copyFits)
                    NGOSEN_INFO("Copy of the text still short, deleting anyway");
                // One field of an app can lack what another reports; it should stall once, not on every word.
                if (!key_report_.copyFits && copyWaitLong_) {
                    sinceFocus_.longWaitRanOut = true;
                    NGOSEN_INFO("Longer copy wait ran out: short waits in this field");
                }
                copyWaitTimedOut_ = !key_report_.copyFits;
                engine_->recorder().add(
                    "copy", std::string(key_report_.copyFits ? "fits" : "timeout") + " after " + std::to_string((ngosen::monotonicUs() - key_report_.startedUs) / 1000) + " ms");
                copyWaitsRunOut_ = copyWaitTimedOut_ ? copyWaitsRunOut_ + 1 : 0;
                if (copyWaitRetry_)
                    sinceFocus_.retriesRunOut = copyWaitTimedOut_ ? sinceFocus_.retriesRunOut + 1 : 0;
            }
            finishKeyReportWait(true, true);
            return key_report_.pending;
        });
    }

    // A field with no text to edit means the key went to a cell that is not being edited, so the word
    // before it is gone.
    void TypingState::finishKeyReportWait(bool sameField, bool fromTimer) {
        if (!key_report_.pending)
            return;
        key_report_.pending = false;
        copyWaitRetry_      = false;
        if (!fromTimer) {
            key_report_.timer.reset(); // never reset a timer from inside its own callback
            copyWaitTimedOut_ = false;
        }
        // A timer or a typed Backspace can end the wait after the caret moved without a focus change.
        if (key_report_.expectedCopy.isValid()) {
            const auto field    = host_->field();
            const auto copy     = host_->surrounding();
            const auto expected = std::exchange(key_report_.expectedCopy, {});
            const bool matches  = field.surroundingText && !field.hidesText() && !g_mouse_clicked.load(std::memory_order_acquire) && copy == expected &&
                reportKey(copy) != surr_wait_.sentSnapshot && copyShowsWord(copy);
            copyWaitTimedOut_ = false;
            // A page can switch fields without a focus event. Keys held before the copy went missing belong
            // to the old field; those typed since go to whichever field has the caret, unless a click moved it.
            if (!matches) {
                std::vector<KeyEntry> later;
                const auto            from = std::exchange(key_report_.heldWithoutCopy, std::nullopt);
                if (from && host_->hasFocus() && !g_mouse_clicked.load(std::memory_order_acquire) && *from <= buffered_keys_.size())
                    later.assign(buffered_keys_.begin() + static_cast<std::ptrdiff_t>(*from), buffered_keys_.end());
                dropReplacementAfterFocusLoss();
                is_deleting_.store(false, std::memory_order_release);
                if (!later.empty()) {
                    buffered_keys_ = std::move(later);
                    replayBufferedKeys();
                }
                return;
            }
            sameField = sameField && !editFocusOuts_;
        }
        if (sameField) {
            deleteAndCommit(key_report_.deleted, key_report_.added);
            return;
        }
        NGOSEN_INFO("Key went to another field, starting a new word");
        logReplaceEnd("key went to another field");
        forgetWaitingReplacement();
        is_deleting_.store(false, std::memory_order_release);
        // An Enter that waited for the edit replays here, so it is no longer owed after it.
        if (ngosen::key::isEnter(key_report_.key.sym))
            enter_after_replacement_ = false;
        buffered_keys_.insert(buffered_keys_.begin(), key_report_.key);
        buffered_keys_.front().inSymbolRun = true;
        replayBufferedKeys();
    }

    void TypingState::forgetWaitingReplacement() {
        pending_commit_string_.clear();
        expected_backspaces_     = 0;
        current_backspace_count_ = 0;
        hasHistory_              = false;
        EngineEditDropped(bambooEngine_.handle());
        ResetEngine(bambooEngine_.handle());
        oldPreBuffer_.clear();
    }

    // The word stays as typed, since its edit would land in whatever has focus now. is_deleting_ is
    // left alone because it is shared and the new field may be replacing.
    void TypingState::dropReplacementAfterFocusLoss() {
        // Only the count: the keys are text the user typed.
        NGOSEN_INFO("Focus left during the wait, dropping the replacement and " + std::to_string(buffered_keys_.size()) + " held keys");
        logReplaceEnd("focus lost, text dropped");
        key_report_.expectedCopy = {};
        key_report_.pending      = false;
        copyWaitRetry_           = false;
        forgetWaitingReplacement();
        buffered_keys_.clear();
    }

    void TypingState::onWaitSurroundingUpdated() {
        if (!surr_wait_.pending || surr_wait_.timerOnly || !is_deleting_.load()) {
            return;
        }
        // After a timeout, an early event is the app's stale buffer catching up, not the
        // finished deletion. Ignore events before waitSurroundingMinPerKeyMs per backspace.
        const auto waitedUs  = ngosen::monotonicUs() - surr_wait_.startedAt;
        const auto minimumUs = static_cast<uint64_t>(engine_->options().waitSurroundingMinPerKeyMs) * static_cast<uint64_t>(std::max(expected_backspaces_, 1)) * 1000ULL;
        {
            const auto current = host_->surrounding();
            ++surr_wait_.eventCount;
            if (current.text() + "\x1f" + std::to_string(current.cursor()) != surr_wait_.sentSnapshot) {
                surr_wait_.sawOtherSnapshot = true;
            }
            if (backspacesForUnseenWord_ && isEndsWith(textBeforeCursor(current), surr_wait_.prefix + surr_wait_.deleted))
                unseenWordShown_ = true;
            if (surr_wait_.lateWordState >= 0 && current.isValid()) {
                const auto shown = wordStateShownBy(current, surr_wait_.shownWordState);
                if (shown >= 0)
                    surr_wait_.shownWordState = shown;
            }
        }
        if (surr_wait_.lateWordState >= 0 && surr_wait_.shownWordState <= surr_wait_.lateWordState) {
            // This may be the report of the user's Backspace that left the word as the deletion will.
        } else if (!surr_snapshot_trusted_ && waitedUs < minimumUs) {
            // Stale buffer catching up after a timeout: ignore.
        } else if (deletionLooksDone()) {
            deliverAfterDeletion("event", false);
        }
        // Not done yet: keep waiting silently. Anything worth printing here is text the user
        // just typed, which must not go into the log.
    }

    void TypingState::onOvertypeSurroundingUpdated() {
        if (!overtype_.pending || !is_deleting_.load()) {
            return;
        }
        const auto s = host_->surrounding();
        if (!s.isValid()) {
            return;
        }
        const int selected = static_cast<int>(s.anchor()) - static_cast<int>(s.cursor());
        if (selected != overtype_.charCount && selected != -overtype_.charCount) {
            return;
        }
        finishOvertype("selected", false);
    }
    // Some apps move the caret back and forth for a few ms after a key (VS Code's EditContext on
    // Wayland). Nobody clicks that soon after typing, so such moves are not clicks.
    constexpr uint64_t CaretSettleUs = 30000;
    // A browser reports the step into its suggestion right after the key; a click takes longer.
    constexpr uint64_t SuggestionStepUs = 100000;
    // Longer than a busy app takes to report a cursor key.
    constexpr uint64_t CaretKeyReportUs = 1000000;
    // Longer than an editor on a busy desktop takes to step its caret back, shorter than between two typed letters.
    constexpr uint64_t CaretStaysUs = 60000;

    static bool        endsNewText(const std::u32string& before, const std::u32string& after, size_t cursor) {
        if (after.size() <= before.size())
            return false;
        const auto same = static_cast<size_t>(std::mismatch(before.begin(), before.end(), after.begin()).first - before.begin());
        return cursor == same + after.size() - before.size() && after.substr(cursor) == before.substr(same);
    }

    // Our own edits only touch the text before the cursor, even while their report is still on the way.
    bool TypingState::textAfterCursorChanged(const Surrounding& s) const {
        const std::u32string before = ngosen::utf8::decode(lastSurroundingText_);
        const std::u32string now    = ngosen::utf8::decode(s.text());
        return before.substr(std::min<size_t>(lastSurroundingCursor_, before.size())) != now.substr(std::min<size_t>(s.cursor(), now.size()));
    }

    // The report of a surrounding deletion alone: the same text with only the deleted characters gone
    // before the cursor. The commit sent with the deletion is still to come, or the cursor is still to pass
    // it. Gives the cursor after the deletion.
    std::optional<size_t> TypingState::ownDeletionCursor(const Surrounding& s) const {
        // A key since then may be the user's own BackSpace, which reports the same shape.
        if ((unreportedDeleteLength_ == 0 && unreportedCommitLength_ == 0) || keyCount_ != unreportedDeleteKey_ || s.cursor() != s.anchor() ||
            lastSurroundingCursor_ < unreportedDeleteLength_)
            return std::nullopt;
        // CKEditor in Firefox shows the deletion with the cursor still past our commit.
        const bool   pastCommit = unreportedCommitLength_ > 0 && s.cursor() == lastSurroundingCursor_ + unreportedCommitLength_;
        const size_t at         = lastSurroundingCursor_ - unreportedDeleteLength_;
        if (s.cursor() != at && !pastCommit)
            return std::nullopt;
        const std::u32string before = ngosen::utf8::decode(lastSurroundingText_);
        const std::u32string now    = ngosen::utf8::decode(s.text());
        if (at > now.size() || s.cursor() > now.size() || lastSurroundingCursor_ > before.size() || before.compare(0, at, now, 0, at) != 0)
            return std::nullopt;
        const std::u32string rest = before.substr(lastSurroundingCursor_);
        if (rest == now.substr(at))
            return at;
        // Firefox may show the commit, at once or after the deletion, with the cursor still before it.
        const std::u32string word   = ngosen::utf8::decode(oldPreBuffer_);
        const size_t         length = unreportedCommitLength_;
        if (s.cursor() != at || length == 0 || length > word.size() || now.compare(at, std::u32string::npos, word.substr(word.size() - length) + rest) != 0)
            return std::nullopt;
        return at;
    }

    // Firefox's reports trail the keys, so a field holding only the start of the word has not caught up.
    // Only the field's first word can be told apart this way, and text shrinking from its last report
    // is an edit or another field.
    bool TypingState::reportTrailsFirstWord(const Surrounding& s) const {
        if (!ngosen::reportsTrailKeys(host_->field()) || s.cursor() != s.anchor() || !isStartsWith(s.text(), lastSurroundingText_))
            return false;
        const std::u32string word = ngosen::utf8::decode(oldPreBuffer_);
        const std::u32string text = ngosen::utf8::decode(s.text());
        return s.cursor() == text.size() && text.size() < word.size() && word.compare(0, text.size(), text) == 0;
    }

    // Whether a report can show the place of our last replacement, at any step of it: all of them keep the text
    // up to where the deletion went back to. Compared from the cursor back, since an app may report only a
    // window of a long text. A copy that lagged at the deletion tells nothing, so any report can.
    bool TypingState::showsPlaceOfLastEdit(const Surrounding& s) const {
        if (!hasLastSurrounding_ || !unreportedOnFreshCopy_)
            return true;
        const auto textBefore = [](const std::string& text, size_t cursor) {
            std::u32string before = ngosen::utf8::decode(text).substr(0, cursor);
            std::replace(before.begin(), before.end(), U'\u00a0', U' ');
            return before;
        };
        constexpr size_t     TailChars = 8;
        const std::u32string now       = textBefore(s.text(), s.cursor());
        std::u32string       kept      = textBefore(lastSurroundingText_, lastSurroundingCursor_);
        kept.resize(kept.size() - std::min<size_t>(kept.size(), unreportedDeleteLength_));
        const size_t tail = std::min(kept.size(), TailChars);
        // After the kept text come the commit, a cursor left past it by the deletion, or a copy still at the word.
        const size_t reach = ngosen::utf8::decode(oldPreBuffer_).size() + unreportedCommitLength_ + unreportedDeleteLength_;
        for (size_t cut = 0; cut <= std::min(now.size(), reach); ++cut) {
            const size_t left = now.size() - cut;
            // A short kept text is all there is before the edit, so the report has no more either.
            if ((tail < TailChars ? left == tail : left >= tail) && now.compare(left - tail, tail, kept, kept.size() - tail, tail) == 0)
                return true;
        }
        return false;
    }

    // A copy that showed the whole word cannot lag later. Text before the cursor that is neither that text
    // nor grown or cut from it is another place.
    bool TypingState::leftShownWord(const Surrounding& s) const {
        if (unreportedCommitLength_ > 0 || s.cursor() == 0)
            return false;
        const std::string before = textBeforeCursor({lastSurroundingText_, lastSurroundingCursor_, lastSurroundingCursor_});
        const std::string now    = textBeforeCursor(s);
        return isEndsWith(before, oldPreBuffer_) && !isEndsWith(now, oldPreBuffer_) && !isStartsWith(now, before) && !isStartsWith(before, now);
    }

    // A page that redraws its editor after each key reports its text from a key or two earlier. Another field
    // would rarely hold the text of the last report.
    bool TypingState::reportShortOfWord(const Surrounding& s) const {
        if (!hasLastSurrounding_ || s.cursor() != s.anchor())
            return false;
        const std::u32string now    = ngosen::utf8::decode(s.text());
        const std::u32string last   = ngosen::utf8::decode(lastSurroundingText_);
        const std::u32string before = now.substr(0, s.cursor());
        const size_t         lastAt = std::min<size_t>(lastSurroundingCursor_, last.size());
        if (before.compare(0, lastAt, last, 0, lastAt) != 0 || now.substr(before.size()) != last.substr(lastAt))
            return false;
        const std::u32string word = ngosen::utf8::decode(oldPreBuffer_);
        for (size_t shown = std::min(word.size(), before.size() + 1) - 1; shown > before.size() - lastAt; --shown) {
            const size_t start = before.size() - shown;
            // "ngang" ends as the word "nga" starts.
            const bool insideWord = start > 0 && isWordChar(before[start - 1]);
            if (!insideWord && before.compare(start, shown, word, 0, shown) == 0)
                return true;
        }
        return false;
    }

    // A quick switch to another field on the same context comes back like a bounce. The first settled
    // report after it tells which: the same field still has the word before the cursor.
    bool TypingState::lostWordAfterBounce(const Surrounding& s, bool settling) {
        if (!checkWordAfterBounce_ || is_deleting_.load(std::memory_order_acquire) || deferred_commit_.pending || unreportedCommitLength_ > 0)
            return false;
        // A page can take a letter while focus is away; the next key joins it to the word.
        noteStrayReport();
        if (reportTrailsFirstWord(s))
            return false;
        if (strayStillShown()) {
            wordAwaitsStray_ = true;
            return false;
        }
        const bool judges = mode() == ngosen::Mode::Sen && !oldPreBuffer_.empty() && s.cursor() == s.anchor() && !isEndsWith(textBeforeCursor(s), oldPreBuffer_);
        if (judges && !settling && reportShortOfWord(s))
            return false;
        checkWordAfterBounce_ = wordAwaitsStray_ = false;
        return judges && !settling;
    }

    // Univer's input box hands each key to its sheet and empties itself, so an empty report from such a
    // field is neither a cursor move nor a new cell.
    bool TypingState::fieldEmptiedItself(const Surrounding& s) {
        // It empties within tens of ms of the key or our commit; a click to an empty cell comes later.
        constexpr uint64_t SelfEmptyUs = 100000;
        const bool         emptied     = hasLastSurrounding_ && s.text().empty() && keyCount_ == keysAtLastSurrounding_ && ngosen::utf8::length(lastSurroundingText_) == 1 &&
            !is_deleting_.load(std::memory_order_acquire) && ngosen::monotonicUs() - lastInputAtUs_ < SelfEmptyUs;
        keysAtLastSurrounding_ = keyCount_;
        if (emptied)
            ++sinceFocus_.emptiedItself;
        return emptied && sinceFocus_.emptiedItself >= 2;
    }

    bool TypingState::caretStepBackDue() const {
        return caretStepBackDue_ && ngosen::monotonicUs() - textShownAtUs_ < SuggestionStepUs;
    }

    // Wayland apps report a click only as a cursor move; the IM gets no reset or mouse event.
    void TypingState::checkCursorJump() {
        const auto s = host_->surrounding();
        if (!s.isValid()) {
            hasLastSurrounding_ = false;
            return;
        }
        const bool keySinceReport = keyCount_ != keysAtLastSurrounding_;
        // After clearing its last blank line a page can ignore surrounding deletions again without losing focus.
        const bool clearedLine =
            !keySinceReport && hasLastSurrounding_ && s.text().empty() && lastSurroundingText_ == "\n" && lastSurroundingCursor_ == 0 && lastSurroundingAnchor_ == 0;
        if (clearedLine && ngosen::surroundingTextLags(host_->field()) && ngosen::pageMayKeepOwnText(host_->field()))
            sinceFocus_.showedBackspace = false;
        if (fieldEmptiedItself(s)) {
            lastSurroundingText_.clear();
            lastSurroundingCursor_ = lastSurroundingAnchor_ = 0;
            unreportedCommitLength_ = unreportedDeleteLength_ = 0;
            return;
        }
        const bool         sameText       = hasLastSurrounding_ && s.text() == lastSurroundingText_;
        const unsigned int previousCursor = lastSurroundingCursor_;
        // VS Code's editor adds to the line while it shows the cursor at the line start, so what stood before
        // the cursor is still there.
        const auto     previous              = ngosen::utf8::decode(lastSurroundingText_);
        const auto     current               = ngosen::utf8::decode(s.text());
        const auto     textBeforeCursor      = previous.substr(0, previousCursor);
        const bool     keepsTextBeforeCursor = hasLastSurrounding_ && current.compare(0, textBeforeCursor.size(), textBeforeCursor) == 0;
        bool           jumped                = sameText && (s.cursor() != lastSurroundingCursor_ || s.anchor() != lastSurroundingAnchor_);
        const uint64_t now                   = ngosen::monotonicUs();
        // An echo inside the word explains only an immediate return on the same text.
        const bool backAfterEcho = jumped && !jumpedFrom_ && s.cursor() == s.anchor() && echoedFrom_ && s.cursor() == echoedFrom_->cursor &&
            (!echoedFrom_->repeatsWordEnd || (keyCount_ == echoedFrom_->key && now - textShownAtUs_ < SuggestionStepUs));
        if (!sameText) {
            echoedFrom_.reset();
            if (keepsTextBeforeCursor && s.cursor() < previousCursor)
                echoedFrom_ = CursorEcho{previousCursor, false, keyCount_};
            else if (hasLastSurrounding_ && !keepsTextBeforeCursor && !keySinceReport && s.cursor() <= previousCursor && s.cursor() == s.anchor() &&
                     previousCursor == lastSurroundingAnchor_ && ngosen::surroundingTextLags(host_->field()) && echoesWordEnd(previous, current, previousCursor, oldPreBuffer_))
                echoedFrom_ = CursorEcho{previousCursor, true, keyCount_};
        }
        // Some editors (Lark and Slate in Firefox) report the cursor past our commit, or back over our deletion,
        // before the edited text.
        const bool echo = jumped && s.cursor() == s.anchor() &&
            ((unreportedCommitLength_ > 0 && s.cursor() == lastSurroundingCursor_ + unreportedCommitLength_) ||
             (unreportedCommitLength_ > 0 && unreportedDeleteLength_ > 0 && s.cursor() + unreportedDeleteLength_ == lastSurroundingCursor_));
        // Typing the next letter of an inline suggestion keeps the text and steps over that letter.
        // Edge reports the suggestion selected; Firefox does not, so a click one letter on looks the same
        // and only the timing tells them apart.
        const uint64_t sinceInputUs   = now - lastInputAtUs_;
        const bool     intoSuggestion = jumped && !jumpedFrom_ && passed_key_ && s.cursor() == lastSurroundingCursor_ + 1 && current[lastSurroundingCursor_] == passed_key_->sym &&
            ((s.anchor() == s.cursor() && sinceInputUs < SuggestionStepUs) || (s.anchor() == lastSurroundingAnchor_ && s.anchor() > s.cursor()));
        const bool settling = sinceInputUs < CaretSettleUs;
        // Antigravity's editor moves the caret one step back after each change to the text (#362), and may
        // repeat that until the next key. A busy app shows the letter itself late, so the step back can
        // come well after the key but still right after the letter.
        if (hasLastSurrounding_ && !sameText) {
            if (!sinceFocus_.steppedBack && now - textShownAtUs_ > CaretStaysUs) {
                sinceFocus_.caretStays  = true;
                sinceFocus_.mayStepBack = false;
            }
            // Only a caret right behind new text can show that it stays: a letter gone is half of an edit, and a
            // busy app can report the letter and the step together.
            sinceFocus_.steppedBack = !endsNewText(previous, current, s.cursor());
            textShownAtUs_          = now;
            caretSteppedBack_       = false;
            caretStepBackDue_       = sinceFocus_.stepsCaretBack || sinceFocus_.mayStepBack;
        }
        const bool caretSettling = jumped && s.cursor() == s.anchor() && s.cursor() + 1 == lastSurroundingCursor_ &&
            (sinceInputUs < SuggestionStepUs || now - textShownAtUs_ < SuggestionStepUs || caretSteppedBack_);
        caretSteppedBack_ = caretSettling;
        if (caretSettling) {
            // A busy app reports a Left key late, so only a step back long after one is the app's own,
            // and so is none that our own deletion explains.
            const bool own = !echo && now - caretKeyAtUs_ > CaretKeyReportUs;
            // Facebook shows our Backspace as a step back first, but leaves the caret alone after typed letters.
            const bool maybeBackspace  = surr_wait_.pending && !surr_wait_.deletionShown;
            sinceFocus_.stepsCaretBack = sinceFocus_.stepsCaretBack || (own && !maybeBackspace);
            sinceFocus_.mayStepBack    = sinceFocus_.mayStepBack || (own && maybeBackspace && !sinceFocus_.caretStays);
            sinceFocus_.steppedBack    = true;
            caretStepBackDue_          = false;
        }
        // A spreadsheet reports a click on another cell only as that cell's text with the cursor at its start.
        const bool lostWord = lostWordAfterBounce(s, settling);
        // Calc reports the new cell empty just before the key we let through lands in it.
        // Our unreported commits do not matter here: in the same cell the key would follow them.
        // A sheet can report the new cell empty only after the first letter typed there, and before it shows.
        const bool firstLetterPending = passed_key_ && sinceInputUs < SuggestionStepUs && oldPreBuffer_ == host_->keyText(passed_key_->sym);
        // An editor replacing a selection can show an empty line after the empty field, before the letter (voz.vn).
        const bool letterNotShown = firstLetterPending && cellStartedAtKey_ == keyCount_ && s.text().find_first_not_of('\n') == std::string::npos;
        const bool newField       = (hasLastSurrounding_ && !sameText && s.cursor() == 0 && s.anchor() == 0 && !oldPreBuffer_.empty() && !letterNotShown && !completesLetter(s) &&
                                     (unreportedCommitLength_ == 0 || textAfterCursorChanged(s)) && !reportTrailsFirstWord(s)) ||
            (lostWord && !letterNotShown);
        // With no key since our replacement only that replacement changes the field, so a report of another
        // place is a click the app tells in no other way. In any app, a page that swaps the shown word for
        // other text with no key (a mention picked from a list) leaves no word to edit.
        const bool lineOnly    = ngosen::reportsCursorLineOnly(host_->field());
        const bool ownEditOnly = unreportedCommitLength_ > 0 && keyCount_ == unreportedDeleteKey_;
        const bool leftWord    = hasLastSurrounding_ && !sameText && !oldPreBuffer_.empty() && s.cursor() == s.anchor() &&
            ((lineOnly && ownEditOnly && !showsPlaceOfLastEdit(s)) || (!keySinceReport && leftShownWord(s)));
        // The text showed our commit before the cursor passed it, so this is the whole edit.
        const auto word         = ngosen::utf8::decode(oldPreBuffer_);
        const bool passedCommit = echo && unreportedDeleteLength_ == 0 && s.cursor() > lastSurroundingCursor_ && unreportedCommitLength_ <= word.size() &&
            current.compare(lastSurroundingCursor_, unreportedCommitLength_, word, word.size() - unreportedCommitLength_) == 0;
        // Firefox repeats the old state before the echo, so only a change ends the wait.
        const std::optional<size_t> deletedTo = !jumped && !sameText ? ownDeletionCursor(s) : std::nullopt;
        if (deletedTo)
            unreportedDeleteLength_ = 0;
        else if ((jumped && !echo) || passedCommit || !sameText)
            unreportedCommitLength_ = unreportedDeleteLength_ = 0;
        const bool keyStartedCell =
            passed_key_ && !sameText && s.text().empty() && !oldPreBuffer_.empty() && ((settling && ngosen::reportsFieldOnlyOnKey(host_->field())) || firstLetterPending);
        const auto keysInNewCell = hasLastSurrounding_ && !sameText ? keysTakenOverCell(s, textBeforeCursor) : std::nullopt;
        // Our own Right presses carrying the cursor to the end of a word being retoned.
        const bool ownMove   = retoneMove_.has_value();
        jumped               = ((jumped && !echo && !intoSuggestion && !caretSettling && !ownMove && !backAfterEcho) || newField || leftWord) && !settling;
        lastSurroundingText_ = s.text();
        // Keep the real caret, so the app reporting it again, or the rest of our edit, is not a move either.
        if (deletedTo) {
            lastSurroundingCursor_ = lastSurroundingAnchor_ = static_cast<unsigned int>(*deletedTo);
        } else if (!caretSettling && (!echo || passedCommit)) {
            lastSurroundingCursor_ = s.cursor();
            lastSurroundingAnchor_ = s.anchor();
        }
        hasLastSurrounding_ = true;
        if (keyStartedCell && !is_deleting_.load(std::memory_order_acquire)) {
            startWordWithKey(*passed_key_);
            return;
        }
        if (keysInNewCell && !is_deleting_.load(std::memory_order_acquire)) {
            NGOSEN_INFO("Keys went to another cell, starting a new word");
            clearAllBuffers();
            if (bian())
                return;
            EngineRebuildFromText(bambooEngine_.handle(), keysInNewCell->c_str());
            oldPreBuffer_ = *keysInNewCell;
            return;
        }
        // VS Code reports the cursor at the line start and then back at the word end, with no edit.
        if (jumped && jumpedFrom_ && needEngineReset.load() && s.text() == jumpedFrom_->first && s.cursor() == s.anchor() && s.cursor() == jumpedFrom_->second) {
            jumpedFrom_.reset();
            NGOSEN_INFO("Cursor came back to the word");
            needEngineReset.store(false, std::memory_order_release);
            g_mouse_clicked.store(false, std::memory_order_release);
            return;
        }
        // Our own selection for overtyping moves the anchor too.
        if (!jumped || is_deleting_.load(std::memory_order_acquire))
            return;
        NGOSEN_INFO("Cursor moved without an edit");
        // Only a move on text that stood at the old cursor can come back.
        if ((sameText || keepsTextBeforeCursor) && !needEngineReset.load())
            jumpedFrom_ = std::make_pair(s.text(), previousCursor);
        needEngineReset.store(true, std::memory_order_release);
        g_mouse_clicked.store(true, std::memory_order_release);
    }

    // Luckysheet's one editor still shows the last cell after a click on another, until the first key typed
    // replaces it. Returns the keys typed since, which the field now holds; a box that empties itself after
    // each key (Univer) never showed the whole word.
    std::optional<std::string> TypingState::keysTakenOverCell(const Surrounding& s, const std::u32string& shownBefore) const {
        const std::string& now = s.text();
        if (wordAtBounce_.empty() || now.empty() || s.cursor() != s.anchor() || textBeforeCursor(s) != now || !isStartsWith(oldPreBuffer_, wordAtBounce_))
            return std::nullopt;
        std::string          typed = oldPreBuffer_.substr(wordAtBounce_.size());
        const std::u32string word  = ngosen::utf8::decode(wordAtBounce_);
        if (!isStartsWith(typed, now) || word.size() < 2 || shownBefore.size() < word.size() || shownBefore.compare(shownBefore.size() - word.size(), word.size(), word) != 0)
            return std::nullopt;
        return typed;
    }

    // The key is already in the app; only the engine has to forget the word before it.
    void TypingState::startWordWithKey(const KeyEntry& key) {
        NGOSEN_INFO("Key went to another cell, starting a new word");
        clearAllBuffers();
        cellStartedAtKey_ = keyCount_;
        if (EngineProcessKeyEvent(bambooEngine_.handle(), key.sym, key.state) == 0U)
            return;
        ngosen::UniqueCPtr<char> preeditC(EnginePullPreedit(bambooEngine_.handle()));
        // The field holds the key as typed, where BiAn may show more.
        if (bian())
            oldPreBuffer_ = host_->keyText(key.sym);
        else
            oldPreBuffer_ = (preeditC && (*preeditC.get() != 0)) ? preeditC.get() : "";
        hasHistory_ = true;
    }

    void TypingState::noteCommit(const std::string& text) {
        // Told apart by count: a commit filter of fcitx5 can rewrite the text it reports.
        if (ownCommitsUnreported_ > 0) {
            --ownCommitsUnreported_;
            return;
        }
        // Another addon wrote to the field, which no key of the symbol run shows.
        forgetTypedBreak();
        countCommit(text);
    }

    void TypingState::countCommit(const std::string& text) {
        unreportedCommitLength_ += ngosen::utf8::length(text);
        lastInputAtUs_   = ngosen::monotonicUs();
        lastKeyLeftText_ = false;
    }

    // fcitx5 reports our own commits too, on some frontends only once the key is handled.
    void TypingState::sendOwnCommit(const std::string& text) {
        ++ownCommitsUnreported_;
        // A late commit would clear the preedit of the next word, but one that erases is lost during a key.
        if (mode() == ngosen::Mode::Preedit && text.find('\x7f') == std::string::npos)
            host_->commitText(text);
        else
            host_->commitAfterKey(text);
    }

    void TypingState::commit(const std::string& text) {
        if (longCommitWait_) {
            commitRest_ += text;
            return;
        }
        flushComposedCommit();
        if (!sentSteps_.empty() && !text.empty())
            sentSteps_.push_back(sentSteps_.back() + text);
        ++commitCount_;
        bianCommitAtUs_ = ngosen::monotonicUs();
        countCommit(text);
        // A field that rewrites what we commit never shows it; keep only the latest commits.
        if (mode() == ngosen::Mode::Sen && ngosen::appliesEarlyKeysFirst(host_->field()))
            commitNotSeen_ = commitNotSeen_.size() + text.size() > 64 ? text : commitNotSeen_ + text;
        // mutter keeps one commit per turn, so a request's empty commit could replace this one.
        report_requests_left_ = 0;
        noteBackspaceCommit(text);
        noteStrayCommit(text);
        // The field shows a long text part by part, so its reports in between prove nothing.
        if (needsParts(text))
            dropBackspaceCheck();
        sendCommitPart(startLongCommit(text));
    }

    void TypingState::sendCommitPart(const std::string& text) {
        if (keepsOnlyCommits() && !text.empty()) {
            // The preedit starts the composition and the commit ends it, a turn later: WebKitGTK and GNOME
            // Shell take both together otherwise.
            host_->showPreedit(text, false);
            host_->refreshPreedit();
            composedCommit_ = text;
            // Keys typed meanwhile wait, as during a replacement, so that nothing sent for them shares
            // the preedit's turn.
            is_deleting_.store(true, std::memory_order_release);
            composedWait_ = true;
            // Replaying held keys can commit again from inside the callback, which must not destroy it.
            if (composedCommitTimer_)
                composedCommitTimer_->rearm(monotonicUs() + ComposedCommitTurnUs);
            else
                composedCommitTimer_ = host_->startTimer(monotonicUs() + ComposedCommitTurnUs, 0, [this](Timer&) { return composedCommitStep(); });
            return;
        }
        noteCommitForCheck(text);
        sendOwnCommit(text);
    }

    // Sends the commit, then a turn later the keys held meanwhile, whose own preedit would otherwise
    // share the commit's turn.
    bool TypingState::composedCommitStep() {
        // Focus left meanwhile and settled it.
        if (!composedWait_)
            return false;
        if (!composedCommit_.empty()) {
            flushComposedCommit();
            if (buffered_keys_.empty()) {
                composedWait_ = false;
                return false;
            }
            is_deleting_.store(true, std::memory_order_release);
            composedCommitTimer_->rearm(monotonicUs() + ComposedCommitTurnUs);
            return true;
        }
        composedWait_ = false;
        is_deleting_.store(false, std::memory_order_release);
        if (!buffered_keys_.empty())
            replayBufferedKeys(std::string());
        return !composedCommit_.empty();
    }

    // The app committed the preedit itself, as IBus does on reset and focus out.
    void TypingState::dropComposedCommit() {
        if (composedCommit_.empty())
            return;
        noteCommitForCheck(composedCommit_);
        composedCommit_.clear();
        host_->clearPreedit();
        // Keys held for the commit still wait for their turn.
        if (!buffered_keys_.empty())
            return;
        composedWait_ = false;
        is_deleting_.store(false, std::memory_order_release);
    }

    void TypingState::flushComposedCommit() {
        if (composedCommit_.empty())
            return;
        const std::string text = std::exchange(composedCommit_, std::string());
        composedEndedByUs_     = false;
        noteCommitForCheck(text);
        sendOwnCommit(text);
        host_->clearPreedit();
        host_->refreshPreedit();
        is_deleting_.store(false, std::memory_order_release);
    }

    bool TypingState::needsParts(const std::string& text) const {
        return text.size() > MaxCommitBytes && ngosen::limitsCommitSize(host_->field());
    }

    // The part to send now; the rest follows from the timer.
    std::string TypingState::startLongCommit(const std::string& text) {
        if (!needsParts(text))
            return text;
        commitRest_  = text;
        convertLeft_ = 0;
        convertPart_.clear();
        longCommitWait_      = true;
        longCommitRefocused_ = false;
        std::string part     = takeLongCommitPart();
        // Replaying held keys can start the next long commit from inside the callback, which must not destroy it.
        const uint64_t until = monotonicUs() + LongCommitTurnUs;
        if (longCommitTimer_)
            longCommitTimer_->rearm(until);
        else
            longCommitTimer_ = host_->startTimer(until, 0, [this](Timer&) { return longCommitStep(); });
        return part;
    }

    // Ends after a space if it can, so no emoji or stacked mark is cut in two.
    std::string TypingState::takeLongCommitPart() {
        size_t end = commitRest_.size();
        if (end > MaxCommitBytes) {
            const size_t space = commitRest_.rfind(' ', MaxCommitBytes - 1);
            end                = space != std::string::npos ? space + 1 : MaxCommitBytes;
            // The field could not tell a part that ends in a line break from the one before it.
            while (space == std::string::npos && end > 1 && commitRest_[end - 1] == '\n')
                --end;
            while (end > 1 && end < commitRest_.size() && (static_cast<unsigned char>(commitRest_[end]) & 0xC0) == 0x80)
                --end;
        }
        std::string part = commitRest_.substr(0, end);
        commitRest_.erase(0, end);
        // Keys typed meanwhile follow the converted text.
        convertPart_ = part.substr(0, convertLeft_);
        convertLeft_ -= convertPart_.size();
        // Some apps report only the line the cursor is on.
        constexpr size_t EndBytes = 32;
        size_t           from     = part.size() > EndBytes ? part.size() - EndBytes : 0;
        while (from < part.size() && (static_cast<unsigned char>(part[from]) & 0xC0) == 0x80)
            ++from;
        const size_t line = part.rfind('\n');
        commitPartEnd_    = part.substr(line == std::string::npos ? from : std::max(from, line + 1));
        commitPartAtUs_   = monotonicUs();
        reportSincePart_  = false;
        return part;
    }

    bool TypingState::commitPartShown() const {
        const Surrounding s = host_->surrounding();
        return reportSincePart_ && !commitPartEnd_.empty() && s.isValid() && endsBeforeCursor(s, commitPartEnd_, false);
    }

    bool TypingState::longCommitStep() {
        if (!longCommitWait_)
            return false;
        if (!host_->hasFocus() && !focusMayReturn()) {
            dropLongCommit();
            return false;
        }
        // mutter replaces a part still waiting for its turn with the next one.
        const bool shown = commitPartShown() || (!longCommitRefocused_ && !ngosen::keepsLastEditPerTurn(host_->field()));
        if (!host_->hasFocus() || !composedCommit_.empty() || (!shown && monotonicUs() < commitPartAtUs_ + PartShownWaitUs)) {
            longCommitTimer_->rearm(monotonicUs() + LongCommitTurnUs);
            return true;
        }
        // A few letters could end another field's text too.
        constexpr size_t SameFieldBytes = 8;
        if (longCommitRefocused_ && (!shown || commitPartEnd_.size() < SameFieldBytes)) {
            dropLongCommit();
            return false;
        }
        longCommitRefocused_ = false;
        // A held Enter goes out before the keys typed after it.
        if (commitRest_.empty() && mode() != ngosen::Mode::Sen && !held_enter_pending_ && !buffered_keys_.empty())
            queueKeysAsTyped();
        else if (commitRest_.empty()) {
            longCommitWait_ = false;
            convertPart_.clear();
            releaseKeysAfterLongCommit();
            return longCommitWait_;
        }
        if (!commitRest_.empty())
            sendCommitPart(takeLongCommitPart());
        longCommitTimer_->rearm(monotonicUs() + LongCommitTurnUs);
        return true;
    }

    void TypingState::releaseKeysAfterLongCommit() {
        // Each of these replays the keys itself once it ends.
        if (is_deleting_.load(std::memory_order_acquire) || edit_hold_ || held_enter_pending_ || keys_wait_for_enter_)
            return;
        if (!buffered_keys_.empty() || enter_after_replacement_)
            replayBufferedKeys();
    }

    // Letters become the next part, and a key that types nothing goes out alone.
    void TypingState::queueKeysAsTyped() {
        const auto typesNothing = [this](const KeyEntry& key) {
            const bool shortcut = (key.state & (ngosen::modifier::Ctrl | ngosen::modifier::Alt | ngosen::modifier::Super)) != 0U;
            return shortcut || static_cast<unsigned char>(host_->keyText(key.sym).c_str()[0]) < 0x20 || host_->keyText(key.sym) == "\x7f";
        };
        const auto end = std::find_if(buffered_keys_.begin(), buffered_keys_.end(), typesNothing);
        for (auto key = buffered_keys_.begin(); key != end; ++key)
            commitRest_ += host_->keyText(key->sym);
        if (end != buffered_keys_.begin()) {
            buffered_keys_.erase(buffered_keys_.begin(), end);
            return;
        }
        const KeyEntry key = buffered_keys_.front();
        buffered_keys_.erase(buffered_keys_.begin());
        if (const auto edit = replayedEditKey(key.sym, key.state))
            forwardTap(*edit);
        else
            forwardKeyTap(key);
        // The key changes the text before the cursor, so the next one has no part to look for.
        commitPartAtUs_ = 0;
    }

    void TypingState::dropLongCommit() {
        if (!longCommitWait_)
            return;
        NGOSEN_WARN("Focus left before the end of a long commit, " + std::to_string(commitRest_.size()) + " bytes dropped");
        std::string rest = commitRest_.substr(0, std::exchange(convertLeft_, 0));
        commitRest_.clear();
        buffered_keys_.clear();
        enter_after_replacement_ = false;
        longCommitWait_          = false;
        longCommitRefocused_     = false;
        if (!rest.empty())
            engine_->keepConversionRest({host_->field().frontend, convertApp_, std::move(convertPart_), std::move(rest)});
        convertPart_.clear();
    }

    // Outside Gõ Sen no replay can handle a key, and a passed one was handled already: both go out as typed.
    void TypingState::holdKeyForLongCommit(ngosen::KeyPress& keyEvent, uint32_t currentSym, bool passed) {
        const bool asTyped = passed || mode() != ngosen::Mode::Sen;
        keyEvent.accept();
        if (asTyped && buffered_keys_.empty() && !held_enter_pending_ && typesText(keyEvent, currentSym))
            commitRest_ += host_->keyText(currentSym);
        else if (buffered_keys_.size() < MAX_BUFFERED_KEYS)
            buffered_keys_.push_back({.sym         = currentSym,
                                      .state       = keyEvent.states(),
                                      .code        = keyEvent.code(),
                                      .actsOnField = (passed && !typesText(keyEvent, currentSym)) || actsOnField(keyEvent, currentSym)});
    }

} // namespace ngosen
