/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-globals.h"
#include "ngosen-log.h"
#include "ngosen-state.h"

namespace ngosen {

    namespace {
        // Focus that comes back sooner than this left only for a moment (Chromium on X11 bounces it).
        constexpr int64_t FocusBounceMs = 100;
        // A rich text editor in Chrome on GNOME leaves focus for a moment after each deletion.
        constexpr int64_t FocusReturnMs = 40;
        // It can also come back for a moment between two of those departures.
        constexpr int64_t FocusSettleMs = 15;
        // A field that bounces again and again redraws its editor (Draft.js in Chrome on GNOME) and
        // drops a commit that arrives before the redraw our backspaces cause (#175), so the commit
        // waits until those bounces have come and gone, but no longer than RedrawWaitMs.
        constexpr int64_t RedrawSettleMs = 8;
        constexpr int64_t RedrawWaitMs   = 100;

        int64_t           nowMs() {
            return static_cast<int64_t>(ngosen::monotonicUs() / 1000);
        }
    } // namespace

    void TypingState::activate(ngosen::Mode targetMode, bool isFocusIn) {
        dropHeldBackspaces();
        const int64_t     now    = nowMs();
        const Surrounding s      = host_->surrounding();
        const bool        bounce = targetMode == ngosen::Mode::Sen && lastDeactivateTime_ > 0 && now - lastDeactivateTime_ < FocusBounceMs;
        const bool        resume = bounce && deletionInterruptedAt_ > 0 && is_deleting_.load();
        // The Space that asked for the replacement is still in it, so the next key starts a word.
        if (std::exchange(wordBreakInEdit_, false) && resume && !pending_commit_string_.empty())
            typedWordBreak_ = true;
        deletionInterruptedAt_ = 0;
        echoKeyAtUs_           = 0; // a report of another field would end it
        askedForRest_          = false;
        askedSelection_.reset();
        if (isFocusIn)
            stillReport_ = {}; // a quick switch to another field looks like a bounce
        if (!resume)
            dropWaitsAfterFocusMove();
        // Preedit and Off fields get the rest of a long commit after a bounce too.
        if (lastDeactivateTime_ <= 0 || now - lastDeactivateTime_ >= FocusBounceMs)
            dropLongCommit();
        // Only a new report can tell whether this is the field the parts went to.
        if (longCommitWait_) {
            longCommitRefocused_ = true;
            reportSincePart_     = false;
            commitPartAtUs_      = monotonicUs();
        }
        // A page may move focus into its text field after the user selected text elsewhere on it.
        // A bounce keeps it: WPS opens a window on a double click and takes focus straight back.
        if (isFocusIn && !bounce)
            forgetSelection();
        if (!resume)
            is_deleting_.store(false);

        realMode = targetMode;
        if (bounce && std::exchange(keys_after_focus_back_, false) && !buffered_keys_.empty())
            waitForEnterShown(true);
        if (bounce) {
            NGOSEN_INFO("Focus bounce: keep word buffers");
            checkWordAfterBounce_ = !oldPreBuffer_.empty();
            wordAtBounce_         = oldPreBuffer_;
            // Tab can move to a field that never redraws after deletion.
            if (isFocusIn && lastKeyLeftText_ && !resume && ngosen::surroundingTextLags(host_->field()))
                redrawBounces_ = 0;
            // Only a bounce right after a key or our own edit tells that the field redraws.
            const bool inWait = now - static_cast<int64_t>(surr_wait_.startedAt / 1000) < RedrawWaitMs;
            if (inWait || now - static_cast<int64_t>(lastInputAtUs_ / 1000) < RedrawWaitMs) {
                ++fieldBounces_;
                if (!lastKeyLeftText_)
                    ++redrawBounces_;
            }
            if (inWait) {
                waitBounces_   = bouncedInWait_ == surr_wait_.startedAt ? waitBounces_ + 1 : 1;
                bouncedInWait_ = surr_wait_.startedAt;
            }
            lastBounceAt_ = now;
        } else {
            clearAllBuffers();
            fieldBounces_         = 0;
            redrawBounces_        = 0;
            lastKeyLeftText_      = false;
            checkWordAfterBounce_ = false;
            wordAtBounce_.clear();
            if (isFocusIn) {
                // A GNOME app's new context gets a copy of the previous window's text before focus-in, so
                // that copy is not text this field showed.
                sinceFocus_ = FieldHistory{};
                // xtermText_ stays: an xterm.js terminal still holds our earlier commits when focus comes back.
                // GTK sends its text again only when it changes, so the copy at focus-in counts as a report.
                sinceFocus_.reported    = s.isValid();
                sinceFocus_.keysAtFocus = keyCount_;
                // These also start over at other times, so they stay out of FieldHistory.
                surrCheck_.reset();
                surr_check_timer_.reset();
                dropBackspaceCheck();
                dropStrayKey();
                editLeft_.reset();
                editHalfText_.reset();
                editShowsHalf_   = false;
                surrUnanswered_  = 0;
                copyWaitsRunOut_ = 0;
                // A new field starts a word even without a focus-out reset, which a reopened browser never sends.
                afterWordEnd_    = true;
                typedSinceFocus_ = false;
                latexRun_.clear();
                latexAfterBreak_ = true;
                symbolRun_.clear();
                symbolRunMayStart_ = true;
                caretPlaced_       = true;
            }
        }

        // A click into another field of the same page looks like a bounce, and that field may keep its own text.
        if (isFocusIn) {
            sinceFocus_.showedBackspace = false;
            backspaceRun_.reset();
            terminalsBeforeKeys_.reset();
            onlyRepeatsAfter_ = false;
            sinceFocus_.lastPath.clear();
            keysAtFocusIn_ = keyCount_;
            // The release of a cell's first key comes after the cell editor gets focus.
            unseenPress_.reset();
            // Firefox on KDE focuses the next cell's editor before it shows the letter; a field that already
            // held it shows no change.
            if (cellMove_)
                cellMove_->second = s.isValid() ? s.text() : std::string();
        }

        if (isFocusIn && host_->field().frontend == "dbus" && !s.isValid()) {
            NGOSEN_INFO("Skip clearAllBuffers");
        } else if (s.isValid() && !oldPreBuffer_.empty() && now - lastDeactivateTime_ >= FocusBounceMs) {
            clearAllBuffers();
        }
        if (!resume)
            is_deleting_.store(false);
        needEngineReset.store(false);
        jumpedFrom_.reset();
        echoedFrom_.reset();
        retype_.reset();
        if (isFocusIn)
            forgetKeysWhileOff();
        takeLastWordAtFocusIn(bounce);
        // The words typed before Vietnamese was turned on are offered before any key.
        syncOwnTyping();
    }

    void TypingState::deactivate(bool isFocusOut) {
        dropHeldBackspaces();
        lockedWord_.reset();
        slip_search_timer_.reset();       // the word may be kept for a field that is now private
        enter_after_replacement_ = false; // an Enter would land in the next field
        echoKeyAtUs_             = 0;
        // The next input method would not swallow the presses still to come.
        if (pacing_.active && !isFocusOut)
            dropTextAfterFocusLoss();
        flushPendingReplacement(); // commit pending text into the field we are leaving
        // Keys typed with another input method, which may move the cursor, never reach us.
        forgetTypedBreak(isFocusOut);
        if (isFocusOut && keys_wait_for_enter_) {
            keys_wait_for_enter_   = false;
            keys_after_focus_back_ = true;
            enter_shown_timer_.reset();
        } else {
            finishEnterShownWait();
        }
        replayOpensPreedit_ = false;
        if (lineRepair_) {
            leaveLineRepair(isFocusOut);
        } else if (composedWait_) {
            // Its keys stay held, as a replacement's do.
            flushComposedCommit();
            composedWait_ = false;
        }
        // On focus out, activate() decides once it knows whether focus only bounced.
        if (!isFocusOut)
            dropLongCommit();
        if (isFocusOut) {
            keepLastWordAtFocusOut();
            rememberLeftField();
            keysAtFocusOut_ = keyCount_;
            commitNotSeen_.clear();
            overtype_.focusBounced          = overtype_.pending;
            field_keeps_focus_on_selection_ = false;
        }
        lastDeactivateTime_ = nowMs();
        if (mode() == ngosen::Mode::Preedit && !isFocusOut) {
            commitBuffer();
            // The next input method owns the panel, so a later drop must not clear it.
            retype_.reset();
            retype_timer_.reset();
            return;
        }
        // The word stays until activate() knows whether focus only bounced.
        noteReplacementAtFocusOut();
        needEngineReset.store(false);
        jumpedFrom_.reset();
        echoedFrom_.reset();
        retype_.reset();
        dropRetoneKey();
        // Keys typed while another input method is active never reach us to take the selection.
        // On focus out, activate() decides once it knows whether focus only bounced.
        if (!isFocusOut)
            forgetSelection();
        host_->resetPanel();
        host_->refreshPanel();
        if (mode() == ngosen::Mode::Preedit)
            host_->refreshPreedit();
    }

    void TypingState::dropWaitsAfterFocusMove() {
        if (key_report_.pending) {
            key_report_.timer.reset();
            dropReplacementAfterFocusLoss();
        }
        if (split_edit_.pending) {
            split_edit_.pending = false;
            split_edit_.timer.reset();
            dropReplacementAfterFocusLoss();
        }
        if (tail_clear_.pending) {
            tail_clear_.pending = false;
            tail_clear_.timer.reset();
            dropReplacementAfterFocusLoss();
        }
    }

    void TypingState::keepLastWordAtFocusOut() {
        editSentOnReport_ = {};
        // The reset that comes with focus out may run before or after deactivate().
        if (lastWord_.empty())
            return;
        lastWordAtFocusOut_    = lastWord_;
        droppedWordAtFocusOut_ = droppedWord_;
        textBeforeWord_.reset();
        lastWordAtFocusOutUs_ = lastWordAtUs_;
    }

    void TypingState::takeLastWordAtFocusIn(bool bounce) {
        if (bounce && lastWord_.empty() && !lastWordAtFocusOut_.empty()) {
            lastWord_     = lastWordAtFocusOut_;
            droppedWord_  = droppedWordAtFocusOut_;
            lastWordAtUs_ = lastWordAtFocusOutUs_;
        }
        lastWordAtFocusOut_.clear();
        droppedWordAtFocusOut_.clear();
        lastWordAtFocusOutUs_ = 0;
    }

    // A selection waiting to be typed over has no backspaces left, but is just as unfinished.
    void TypingState::noteReplacementAtFocusOut() {
        if (mode() == ngosen::Mode::Sen && is_deleting_.load() && (expected_backspaces_ > 0 || overtype_.pending)) {
            deletionInterruptedAt_ = nowMs();
            // The flag is shared with the next field, so a commit for this one waits for the usual end.
            xim_commit_with_forward_ = false;
            NGOSEN_INFO("Replacement interrupted by focus out");
            ++editFocusOuts_;
            engine_->recorder().add("edit", "interrupted (" + std::to_string(editFocusOuts_) + " for " + std::to_string(deletedChars_) + " deleted)");
        } else {
            is_deleting_.store(false);
        }
    }

    bool TypingState::waitsForRedraw() {
        if (redrawBounces_ < 2)
            return false;
        const int64_t now     = nowMs();
        const auto    started = static_cast<int64_t>(surr_wait_.startedAt / 1000);
        // Each deleted character brings its own redraw.
        const int bounces = bouncedInWait_ == surr_wait_.startedAt ? waitBounces_ : 0;
        if (now - started >= RedrawWaitMs) {
            // A whole wait without a bounce: the field does not redraw for our edits, and the bounces that
            // counted came after something else, as WPS's do after a copy or a deleted selection.
            if (bounces == 0) {
                NGOSEN_INFO("No redraw during the wait: stop waiting for one");
                redrawBounces_ = 0;
            }
            return false;
        }
        return bounces < deletedChars_ || now - lastBounceAt_ < RedrawSettleMs || !host_->hasFocus();
    }

    bool TypingState::focusMayReturn() const {
        return lastDeactivateTime_ > 0 && nowMs() - lastDeactivateTime_ < FocusReturnMs;
    }

    // Facebook's and Claude's boxes in Chrome on GNOME refocus once as typing starts and take edits well. A
    // field that refocuses at every change does it again at the next edit, so one edit whose
    // backspaces showed and settled tells them apart.
    bool TypingState::refocusesAfterEdits() const {
        const Field   field   = host_->field();
        const int64_t editAt  = static_cast<int64_t>(surr_wait_.startedAt / 1000);
        const bool    settled = sinceFocus_.showedBackspace && editAt > lastBounceAt_ && nowMs() - editAt > RedrawWaitMs;
        const bool    named   = field.relayedByShell && !ngosen::namesNoApp(field);
        const bool    once    = fieldBounces_ == 1 && redrawBounces_ == 1 && settled && named;
        return fieldBounces_ > 0 && !once;
    }

    bool TypingState::focusJustReturned() const {
        return fieldBounces_ > 0 && lastBounceAt_ > 0 && nowMs() - lastBounceAt_ < FocusSettleMs;
    }
} // namespace ngosen
