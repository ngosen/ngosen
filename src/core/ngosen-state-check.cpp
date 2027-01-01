/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// TypingState: reading back what the app did with a deletion through its surrounding text.
#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-log.h"
#include "ngosen-state.h"
#include "ngosen-strings.h"
#include "ngosen-utf8.h"

#include <algorithm>
#include <string>

namespace ngosen {

    namespace {
        // Apps that lag report within LaggingReportWaitMs; twice that leaves room for a slow one.
        constexpr int SurroundingCheckWaitMs = 200;
        // Covers the gap to the next key at most typing speeds.
        constexpr int LaterKeyCheckWaitMs = 1000;
        // Unanswered checks in a row, with none correct, that would make the field untrusted.
        constexpr int UnansweredLimit = 3;
        // How late a starved app can apply backspaces whose wait ran out.
        constexpr uint64_t LateBackspacesUs = 1000000;
    } // namespace

    bool TypingState::deletesOnlyThroughSurrounding() const {
        // LibreOffice runs Backspace as an async shortcut, so committed text overtakes it. Its
        // deleteSurroundingText applies at once, relative to the cursor, so use it there (#162).
        // A Backspace on a Calc cell that is not being edited opens the Delete Contents dialog.
        const Field field         = host_->field();
        const bool  isLibreOffice = ngosen::appliesBackspacesLate(field) || ngosen::reportsFieldOnlyOnKey(field);
        return field.surroundingText && (isLibreOffice || dropsForwardedKeys() || field.sendsNoKeys);
    }

    // Under one shared name a mark would spread to every app. Firefox's snap goes wrong only while it is
    // busy after opening, GNOME Shell drops an app's edits only while the machine is busy, and LibreOffice
    // only while a document is busy, so a mark for the app would outlast that.
    bool TypingState::marksFieldOnly() const {
        const Field field = host_->field();
        return ngosen::namesNoApp(field) || field.relayedByShell || ngosen::appliesDeletionsEarly(field) || ngosen::appliesBackspacesLate(field);
    }

    // Right after login GNOME Shell can relay every app under its own name and drop every deletion (#816).
    // Backspaces work for all of them, so remembering the drop for the shared name costs nothing.
    bool TypingState::keepsDropForSharedName() const {
        const Field field = host_->field();
        return ngosen::namesNoApp(field) && !ngosen::appliesDeletionsEarly(field) && !deletesOnlyThroughSurrounding();
    }

    bool TypingState::appMarkedUntrusted() const {
        return untrustedScope() != nullptr;
    }

    // How far the mark reaches: "field" ends when focus leaves the field, "app" lasts until fcitx5 restarts.
    const char* TypingState::untrustedScope() const {
        const Field field     = host_->field();
        const bool  appMarked = engine_->surroundingUntrusted(field.frontend, field.program);
        // A quick switch keeps the field history, so the mark from late answers counts only where they come late.
        if (!marksFieldOnly())
            return appMarked ? "app" : sinceFocus_.untrusted && ngosen::reportsDeletionsWithNextKey(field) ? "field" : nullptr;
        if (appMarked && keepsDropForSharedName())
            return "app";
        return sinceFocus_.untrusted ? "field" : nullptr;
    }

    bool TypingState::surroundingUntrusted() const {
        return sinceFocus_.autofillMarked || appMarkedUntrusted();
    }

    bool TypingState::stopsReplacing() const {
        return !host_->field().preeditFallback && deletesOnlyThroughSurrounding() && appMarkedUntrusted();
    }

    bool TypingState::canReplaceInApp() const {
        return (canSendBackspaces() || host_->field().surroundingText) && !stopsReplacing() && !rawWord_;
    }

    void TypingState::markSurroundingUntrusted(const std::string& why, bool dropped, bool unanswered) {
        const Field field = host_->field();
        const char* scope = untrustedScope();
        // A dropped deletion turns a field mark from late answers into a mark for the app.
        const bool upgrades = dropped && scope != nullptr && std::string(scope) == "field" && !marksFieldOnly();
        if (scope != nullptr && !upgrades)
            return;
        // Checks that only went unanswered in a field that answers late say nothing about its next field.
        const bool fieldOnly = marksFieldOnly() || (unanswered && ngosen::reportsDeletionsWithNextKey(field));
        if (fieldOnly)
            sinceFocus_.untrusted = true;
        if (!fieldOnly || (dropped && keepsDropForSharedName()))
            engine_->markSurroundingUntrusted(field.frontend, field.program);
        const char*       next  = !deletesOnlyThroughSurrounding() ? "delete with backspaces" : field.preeditFallback ? "type words in the preedit" : "type keys as they are";
        const std::string until = std::string(untrustedScope()) == "app" ? " in this app until fcitx5 restarts" : " until another field takes focus";
        NGOSEN_INFO("Surrounding text untrusted" + loggedField(field) + ": " + why + "; from now " + next);
        // A user's typing log has no fcitx5 log beside it, and keys typed raw show no reason of their own.
        engine_->recorder().add("untrusted", why + "; from now " + next + until);
    }

    // A field with another way to delete can afford to wait: a word that finds the copy stale uses it.
    bool TypingState::checkWaitsForLaterKey() const {
        return !deletesOnlyThroughSurrounding() && ngosen::reportsReplacementsWithLaterKey(host_->field());
    }

    void TypingState::openSurroundingCheck(const Surrounding& sent, const std::string& retype) {
        if (surrCheck_) {
            surr_check_timer_.reset();
            closeSurroundingCheck(SurroundingVerdict::NoAnswer, nullptr, true);
        }
        const std::string& text = sent.text();
        surrCheck_              = SurroundingCheck{.prefix        = surr_wait_.prefix,
                                                   .deleted       = surr_wait_.deleted,
                                                   .added         = pending_commit_string_,
                                                   .retype        = retype,
                                                   .sentReport    = reportKey(sent),
                                                   .sentText      = text,
                                                   .sentAfter     = sent.isValid() ? text.substr(textBeforeCursor(sent).size()) : std::string(),
                                                   .program       = host_->field().program,
                                                   .hidden        = host_->field().hidesText(),
                                                   .waitsForKey   = checkWaitsForLaterKey(),
                                                   .keysAtSend    = keyCount_,
                                                   .commitsAtSend = commitCount_,
                                                   .sentAtUs      = monotonicUs(),
                                                   .onlyWay       = onlyWayAtDelete_};
        const bool waitsForKey  = surrCheck_->waitsForKey;
        const int  waitMs       = std::max(engine_->options().waitSurroundingTimeoutMs, waitsForKey ? LaterKeyCheckWaitMs : SurroundingCheckWaitMs);
        surr_check_timer_       = host_->startTimer(monotonicUs() + static_cast<uint64_t>(waitMs) * 1000ULL, waitsForKey ? 1000 : 0, [this](Timer&) {
            // The timer is still running here, so closing must not reset it.
            if (surrCheck_)
                closeSurroundingCheck(SurroundingVerdict::NoAnswer, nullptr);
            return false;
        });
    }

    void TypingState::closeCheckBeforeOtherEdit() {
        // The user's Backspace or a replacement through backspaces also changes what stands before the
        // commit, so later reports prove nothing.
        if (!surrCheck_ || !surrCheck_->waitsForKey)
            return;
        surr_check_timer_.reset();
        closeSurroundingCheck(SurroundingVerdict::NoAnswer, nullptr);
    }

    SurroundingVerdict TypingState::judgeOpenCheck(const Surrounding& report) const {
        if (!report.isValid() || reportKey(report) == surrCheck_->sentReport)
            return SurroundingVerdict::NoAnswer;
        // Firefox can move its cursor over the commit before its text changes; that looks like a dropped deletion.
        if (report.text() == surrCheck_->sentText)
            return SurroundingVerdict::NoAnswer;
        // With the cursor moved first, a letter after the word can look like the commit still on its way.
        if (editShowsHalf_)
            return SurroundingVerdict::NoAnswer;
        // noteCursorPast() found the whole text as the edit should leave it; the cursor there misleads.
        if (cursorStaysPast())
            return SurroundingVerdict::Correct;
        // A dropped deletion leaves the old part with the retyped text and the new part after it.
        return judgeSurroundingReport(textBeforeCursor(report), surrCheck_->prefix, surrCheck_->deleted + surrCheck_->retype, surrCheck_->added,
                                      static_cast<unsigned int>(keyCount_ - surrCheck_->keysAtSend));
    }

    void TypingState::checkSurroundingReport() {
        if (!surrCheck_)
            return;
        // Backspaces fixing a dropped deletion would land but their commit would not.
        if (surrCheck_->waitsForKey && !host_->hasFocus())
            return;
        const Surrounding report  = host_->surrounding();
        const auto        verdict = judgeOpenCheck(report);
        // A deletion and its commit can reach the app as two changes; wait for the commit.
        if (verdict == SurroundingVerdict::NoAnswer)
            return;
        surr_check_timer_.reset();
        closeSurroundingCheck(verdict, &report);
    }

    void TypingState::closeSurroundingCheck(SurroundingVerdict verdict, const Surrounding* report, bool beforeNext) {
        const auto check = *surrCheck_;
        surrCheck_.reset();
        std::string line = std::string("Surrounding check: ") + verdictName(verdict) + (beforeNext ? " before the next replacement" : "") + " after " +
            std::to_string((monotonicUs() - check.sentAtUs) / 1000) + " ms, " + std::to_string(keyCount_ - check.keysAtSend) + " keys later" + loggedField(host_->field());
        if (!check.hidden)
            line += ", replaced " + check.deleted + " -> " + check.added;
        NGOSEN_INFO(line);
        if (verdict == SurroundingVerdict::Correct)
            sinceFocus_.checkAnswered = true;
        if (verdict == SurroundingVerdict::Correct && keyCount_ == check.keysAtSend)
            ++sinceFocus_.answeredUnasked;
        else if (verdict == SurroundingVerdict::NoAnswer)
            ++sinceFocus_.checksMissed;
        // An answer after later keys still shows the field keeps up; only the copy wait counts it.
        if (verdict == SurroundingVerdict::Correct || verdict == SurroundingVerdict::NoAnswer) {
            sinceFocus_.recentAnswers <<= 1;
            sinceFocus_.recentAnswers[0] = verdict == SurroundingVerdict::Correct;
            sinceFocus_.recentChecks     = std::min(sinceFocus_.recentChecks + 1, RecentChecks);
        }
        // GNOME Shell can name the app after its field got focus, and the mark is kept per app name.
        if (check.program != host_->field().program) {
            surrUnanswered_ = 0;
            NGOSEN_INFO("Surrounding check spans an app name change: no mark");
            return;
        }
        surrUnanswered_ = verdict == SurroundingVerdict::NoAnswer ? surrUnanswered_ + 1 : 0;
        // Our own backspaces landing late change the text the same way, so they prove nothing about the app.
        const bool dropped   = verdict == SurroundingVerdict::DroppedDeletion || verdict == SurroundingVerdict::ShortDeletion;
        const bool wrongText = dropped || verdict == SurroundingVerdict::WrongEarlierPart;
        if (wrongText && unconfirmedBackspacesUs_ != 0 && monotonicUs() - unconfirmedBackspacesUs_ < LateBackspacesUs) {
            NGOSEN_INFO("Backspaces sent before may still land: no mark");
            return;
        }
        // Calc reports an empty field and GTK 4 an old copy as a matter of course, so with no other way
        // to delete only a dropped deletion is worth giving up on the field for.
        const bool onlyWay = deletesOnlyThroughSurrounding() && !host_->field().preeditFallback;
        // Firefox stops declaring its text for a moment after a deletion, which hides that the field has no
        // other way to delete (#1467); the check remembers how it was when the deletion was chosen.
        const bool onlyWayAtDelete = check.onlyWay || onlyWay;
        // Firefox's snap answers late while it is busy, and backspaces there can land after the next commit.
        const bool answersLate = ngosen::appliesDeletionsEarly(host_->field());
        if (dropped) {
            markSurroundingUntrusted(verdict == SurroundingVerdict::DroppedDeletion ? "the app dropped a deletion" : "the app deleted too little", true);
            if (report != nullptr && !deletesOnlyThroughSurrounding())
                fixDroppedDeletion(check, *report);
        } else if (verdict == SurroundingVerdict::WrongEarlierPart && !onlyWay) {
            markSurroundingUntrusted("the text before a commit changed");
        } else if (!sinceFocus_.checkAnswered && surrUnanswered_ >= UnansweredLimit && !onlyWayAtDelete && !checkWaitsForLaterKey() && !answersLate) {
            markSurroundingUntrusted(std::to_string(surrUnanswered_) + " deletions in a row went unanswered", false, true);
        }
    }

    void TypingState::fixDroppedDeletion(const SurroundingCheck& check, const Surrounding& report) {
        // Backspaces would land on whatever came after, so fix only text that is exactly what we left.
        const std::string before    = textBeforeCursor(report);
        const std::string leftOver  = deletionLeftOver(before, check.prefix, check.deleted, check.added);
        const bool        exact     = report.cursor() == report.anchor() && !leftOver.empty() && report.text().substr(before.size()) == check.sentAfter;
        const bool        untouched = keyCount_ == check.keysAtSend && commitCount_ == check.commitsAtSend;
        // With no prefix the text before the word may only look like the dropped part. Unmarked, the
        // fix would go through the surrounding text again and be dropped again.
        if (!surroundingUntrusted() || !exact || !untouched || check.prefix.empty() || !check.retype.empty() || is_deleting_.load(std::memory_order_acquire)) {
            NGOSEN_INFO("Leave the dropped deletion as it is");
            return;
        }
        const std::string extra = leftOver + check.added;
        NGOSEN_INFO("Fix the dropped deletion with " + std::to_string(utf8::length(extra)) + " backspaces");
        beginReplacement(extra, check.added);
        surr_wait_.prefix            = check.prefix;
        surr_wait_.deleted           = extra;
        surr_wait_.sentSnapshot      = reportKey(report);
        surr_wait_.sentSnapshotFresh = true;
        surr_wait_.leavesText        = showsTextAfterDeleting(report, static_cast<unsigned int>(utf8::length(extra)));
        surr_wait_.textAfterCursor   = utf8::length(report.text()) > report.cursor();
        startReplaceLog("none");
        deleteAndCommit(extra, check.added);
    }

    void TypingState::openBackspaceCheck(const ReplaceRequest& request) {
        const Field       field  = host_->field();
        const std::string before = textBeforeCursor(request.copy);
        // A later report proves something only against a copy that showed the word being replaced.
        if (mode() != ngosen::Mode::Sen || !field.surroundingText || field.hidesText() || !request.copy.isValid() || keepsOnlyCommits() || deferred_commit_.pending ||
            request.deleted.empty() || !isEndsWith(before, request.deleted))
            return;
        backspaceCheck_ = BackspaceCheck{.before = before.substr(0, before.size() - request.deleted.size()), .deleted = request.deleted, .keysAtStart = keyCount_};
    }

    void TypingState::noteBackspaceCommit(const std::string& text) {
        if (!backspaceCheck_ || backspaceCheck_->stage != BackspaceCheck::Stage::Finished || text.empty())
            return;
        backspaceCheck_->added         = text;
        backspaceCheck_->stage         = BackspaceCheck::Stage::Committed;
        backspaceCheck_->committedAtUs = monotonicUs();
        backspace_check_timer_         = host_->startTimer(monotonicUs() + static_cast<uint64_t>(SurroundingCheckWaitMs) * 1000ULL, 0, [this](Timer& t) {
            if (!backspaceCheck_)
                return false;
            // A commit that shows after the usual wait is late, not lost; the log should tell the two apart.
            const uint64_t lastUs = backspaceCheck_->committedAtUs + static_cast<uint64_t>(LaterKeyCheckWaitMs) * 1000ULL;
            if (monotonicUs() + 1000 < lastUs) {
                t.rearm(lastUs);
                return true;
            }
            // The timer is still running here, so closing must not reset it.
            closeBackspaceCheck(false);
            return false;
        });
        // A lost commit changes nothing, so no report may follow it; start from the one that showed the deletion.
        checkBackspaceReport();
    }

    void TypingState::checkBackspaceReport() {
        if (!backspaceCheck_ || backspaceCheck_->stage != BackspaceCheck::Stage::Committed || !host_->hasFocus())
            return;
        auto&             check  = *backspaceCheck_;
        const Surrounding report = host_->surrounding();
        const std::string now    = textBeforeCursor(report);
        // A field that refocuses after edits reports itself empty for a moment (voz.vn in Brave).
        if (!report.isValid() || (now.empty() && !check.before.empty()))
            return;
        const auto keysAfter = static_cast<unsigned int>(keyCount_ - check.keysAtStart);
        check.shown          = judgeSurroundingReport(now, check.before, check.deleted, check.added, keysAfter);
        check.overtaken      = check.shown == SurroundingVerdict::NoAnswer && showsBackspacesAfterCommit(now, check.before, check.deleted, check.added, keysAfter);
        if (check.overtaken)
            sinceFocus_.backspacesLate = true;
        if (check.shown == SurroundingVerdict::Correct || check.overtaken) {
            backspace_check_timer_.reset();
            closeBackspaceCheck(false);
            return;
        }
        // Keys typed since the backspaces may already show after the text.
        check.commitMissing = false;
        std::string shown   = now;
        for (unsigned int dropped = 0; check.shown == SurroundingVerdict::NoAnswer && dropped <= keysAfter; ++dropped) {
            if (check.before.empty() ? shown.empty() : isEndsWith(shown, check.before)) {
                check.commitMissing = true;
                break;
            }
            if (shown.empty())
                break;
            utf8::eraseLastCodepoint(shown);
        }
    }

    void TypingState::closeBackspaceCheck(bool beforeNext) {
        const BackspaceCheck check = *backspaceCheck_;
        backspaceCheck_.reset();
        if (check.stage != BackspaceCheck::Stage::Committed)
            return;
        std::string verdict = "no answer";
        if (check.shown == SurroundingVerdict::Correct)
            verdict = "correct";
        else if (check.overtaken)
            verdict = "overtaken";
        else if (check.commitMissing && !beforeNext)
            // Without text before the word, the deleted state looks like a field that is still redrawing.
            verdict = check.before.empty() ? "unclear" : "missing commit";
        else if (check.shown == SurroundingVerdict::DroppedDeletion || check.shown == SurroundingVerdict::ShortDeletion)
            verdict = "deletion not shown";
        const std::string when = std::to_string((monotonicUs() - check.committedAtUs) / 1000) + " ms";
        engine_->recorder().add("check", verdict + " after " + when);
        NGOSEN_INFO("Backspace check: " + verdict + (beforeNext ? " before the next replacement" : "") + " after " + when + loggedField(host_->field()) + ", replaced " +
                    check.deleted + " -> " + check.added);
    }

    void TypingState::dropBackspaceCheck() {
        backspace_check_timer_.reset();
        backspaceCheck_.reset();
    }

    namespace {
        constexpr int64_t  StrayAfterBounceMs = 300;
        constexpr uint64_t StrayLifetimeUs    = 1000000;
    } // namespace

    void TypingState::watchForStrayKey(const ReplaceRequest& request) {
        const Field field = host_->field();
        strayWatch_.reset();
        strayLetter_.reset();
        // The word before this replacement, or the one it makes when a replay has moved on already.
        const bool old = isEndsWith(oldPreBuffer_, request.deleted);
        if (mode() != ngosen::Mode::Sen || !field.surroundingText || field.hidesText() || request.deleted.empty() || (!old && !isEndsWith(oldPreBuffer_, request.added)))
            return;
        const size_t kept = oldPreBuffer_.size() - (old ? request.deleted.size() : request.added.size());
        strayWatch_       = StrayWatch{.head = oldPreBuffer_.substr(0, kept), .deleted = request.deleted, .keys = keyCount_};
        // The copy may show the word already; a bouncing field shows it again after the bounce anyway.
        noteStrayReport();
    }

    // Reads the order from the reports: a letter shown once our deletion has shown, before any key reached us.
    void TypingState::noteStrayReport() {
        if (!strayWatch_)
            return;
        StrayWatch&       watch = *strayWatch_;
        const Surrounding s     = host_->surrounding();
        // Mid bounce the field may report while out of focus; a real focus change drops the watch.
        if (!s.isValid())
            return;
        if (keyCount_ != watch.keys || s.cursor() != s.anchor()) {
            strayWatch_.reset();
            return;
        }
        std::string before = textBeforeCursor(s);
        // An editor can mark the field our deletion empties with a U+200B (voz.vn); nobody typed it.
        if (isStartsWith(before, "\u200b"))
            before.erase(0, std::string("\u200b").size());
        const std::u32string text  = utf8::decode(s.text());
        const std::u32string after = text.substr(std::min<size_t>(s.cursor(), text.size()));
        // The whole word before our deletion anchors the text before it, without guessing where it starts.
        if (watch.sent.empty() && isEndsWith(before, watch.head + watch.deleted)) {
            watch.base    = before.substr(0, before.size() - watch.deleted.size());
            watch.hasBase = true;
            watch.after   = after;
            return;
        }
        if (!watch.sent.empty() && !watch.hasBase && isEndsWith(before, watch.head + watch.sent)) {
            watch.base    = before.substr(0, before.size() - watch.sent.size());
            watch.hasBase = true;
            watch.after   = after;
        }
        if (!watch.hasBase || after != watch.after)
            return;
        if (before == watch.base) {
            watch.baseSeen = true;
            return;
        }
        if (!watch.sent.empty() && before == watch.base + watch.sent) {
            watch.commitSeen = true;
            return;
        }
        const int64_t sinceBounce = static_cast<int64_t>(monotonicUs() / 1000) - lastBounceAt_;
        if (strayLetter_ || before.size() != watch.base.size() + watch.sent.size() + 1 || !isStartsWith(before, watch.base) || sinceBounce > StrayAfterBounceMs)
            return;
        const std::string rest = before.substr(watch.base.size());
        // Before our commit, or after it with a late report, the letter follows the deletion; else our commit.
        char letter = 0;
        if (watch.baseSeen && isEndsWith(rest, watch.sent))
            letter = rest[0];
        else if (watch.commitSeen && isStartsWith(rest, watch.sent))
            letter = rest.back();
        if (letter < 'a' || letter > 'z' || oldPreBuffer_.empty())
            return;
        strayLetter_ = StrayLetter{.sym          = static_cast<uint32_t>(letter),
                                   .shown        = watch.head + rest,
                                   .word         = oldPreBuffer_,
                                   .beforeCommit = watch.sent.empty(),
                                   .keys         = keyCount_,
                                   .seenAtUs     = monotonicUs()};
        engine_->recorder().add("stray", "seen " + logged(strayLetter_->shown));
        NGOSEN_INFO("Stray key seen" + loggedField(host_->field()) + ": " + logged(strayLetter_->shown));
    }

    void TypingState::noteStrayCommit(const std::string& text) {
        if (strayWatch_ && strayWatch_->sent.empty() && !is_deleting_.load(std::memory_order_acquire) && !text.empty())
            strayWatch_->sent = text;
        // A stray letter shown before a commit that went out anyway now stands before that commit.
        if (strayLetter_ && strayLetter_->beforeCommit && !strayLetter_->fixed) {
            strayLetter_->shown += text;
            strayLetter_->beforeCommit = false;
        }
    }

    bool TypingState::strayStillShown() const {
        const Surrounding s = host_->surrounding();
        return strayLetter_ && !strayLetter_->fixed && host_->hasFocus() && s.isValid() && s.cursor() == s.anchor() && monotonicUs() - strayLetter_->seenAtUs < StrayLifetimeUs &&
            isEndsWith(textBeforeCursor(s), strayLetter_->shown);
    }

    // Runs before the commit of a replacement goes out, so the stray letter joins the word ahead of any key
    // typed during the wait.
    bool TypingState::fixStrayBeforeCommit() {
        if (!strayLetter_ || !strayLetter_->beforeCommit || strayLetter_->fixed)
            return false;
        if (!strayStillShown()) {
            strayLetter_.reset();
            return false;
        }
        if (!retypeStrayKey())
            return false;
        // Our commit is replaced, so its check would compare the field with text never sent.
        dropBackspaceCheck();
        return true;
    }

    void TypingState::fixStrayBeforeKey() {
        if (!strayLetter_ || strayLetter_->beforeCommit || strayLetter_->fixed || keyCount_ != strayLetter_->keys + 1 || editInFlight())
            return;
        if (strayStillShown())
            retypeStrayKey();
        else
            strayLetter_.reset();
    }

    bool TypingState::takesStrayKey(uint32_t sym) {
        if (!strayLetter_ || strayLetter_->sym != sym)
            return false;
        // A second release, or one this late, belongs to another key.
        if (strayLetter_->released || monotonicUs() - strayLetter_->seenAtUs >= StrayLifetimeUs) {
            strayLetter_.reset();
            return false;
        }
        engine_->recorder().add("stray", std::string("released ") + static_cast<char>(sym));
        strayLetter_->released = true;
        if (strayLetter_->fixed)
            return true;
        // Still waiting for the commit it will join.
        if (strayLetter_->beforeCommit || editInFlight())
            return true;
        retypeAtRelease_ = strayStillShown();
        return true;
    }

    void TypingState::dropStrayKey() {
        strayWatch_.reset();
        strayLetter_.reset();
        retypeAtRelease_ = false;
    }

    bool TypingState::retypeStrayKey() {
        StrayLetter& stray = *strayLetter_;
        strayWatch_.reset();
        const ngosen::UniqueCPtr<char> heldC(EnginePullPreedit(bambooEngine_.handle()));
        // The engine let go of the word, as after a macro or a reset, so the letter cannot join it.
        if (oldPreBuffer_ != stray.word || !heldC || stray.word != heldC.get()) {
            engine_->recorder().add("stray", "not retyped: word changed");
            strayLetter_.reset();
            return false;
        }
        stray.fixed      = true;
        wordAwaitsStray_ = false;
        // The field changes as after a typed key, so its reports are not a cursor moved by a click.
        lastInputAtUs_ = monotonicUs();
        EngineProcessKeyEvent(bambooEngine_.handle(), stray.sym, 0);
        const ngosen::UniqueCPtr<char> preeditC(EnginePullPreedit(bambooEngine_.handle()));
        const std::string              target = preeditC ? preeditC.get() : "";
        std::string                    deletedPart;
        std::string                    addedPart;
        engine_->recorder().add("stray", stray.shown + " -> " + target);
        NGOSEN_INFO("Retype stray key" + loggedField(host_->field()) + ": " + logged(stray.shown) + " -> " + logged(target));
        oldPreBuffer_ = target;
        if (utf8::compareAndSplitStrings(stray.shown, target, deletedPart, addedPart) == 0)
            return true;
        if (deletedPart.empty())
            commit(addedPart);
        else
            performReplacement(stray.shown, deletedPart, addedPart);
        return true;
    }

} // namespace ngosen
