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

#include <algorithm>
#include <string>
#include <string_view>
#include <utility>

// Lexical, the editor of Messenger, takes only the first line of a commit of several lines into a line that
// already has text, and leaves the cursor in front of it. Once the field reports exactly that, the cursor
// moves behind the line, two line breaks open a new one, and the rest follows on it.
//
// Tiptap and Quill make a paragraph of each line, which Chrome reports with more line breaks than the commit
// had. It counts the cursor from the commit, so the cursor stays short of the end by as many characters.
namespace ngosen {

    namespace {
        constexpr uint64_t FirstReportWaitUs = 150000;
        constexpr uint64_t OtherReportWaitUs = 30000; ///< the editor may still undo what it just reported
        constexpr uint64_t CursorWaitUs      = 100000;
        constexpr uint64_t LineBreakWaitUs   = 100000;
        constexpr uint64_t AfterReportUs     = 2000; ///< wlroots drops an edit sent while a report arrives

        // One Right steps over a whole cluster, so counting presses needs a line without them.
        bool joinsCharacters(char32_t c) {
            return (c >= 0x0300 && c <= 0x036F) || c == 0x200D || (c >= 0xFE00 && c <= 0xFE0F) || (c >= 0x1F1E6 && c <= 0x1F1FF) || (c >= 0x1F3FB && c <= 0x1F3FF);
        }

        // Firefox keeps a U+200B at the cursor until a commit.
        std::string withoutPlaceholder(std::string after) {
            if (isStartsWith(after, "\u200b"))
                after.erase(0, std::string_view("\u200b").size());
            return after;
        }

        std::string withoutLineBreaksAtEnd(std::string text) {
            text.erase(text.find_last_not_of('\n') + 1);
            return text;
        }

        std::string withSingleLineBreaks(std::string text) {
            text.erase(std::unique(text.begin(), text.end(), [](char a, char b) { return a == '\n' && b == '\n'; }), text.end());
            return text;
        }
    } // namespace

    bool TypingState::endsInPlainCharacter(const std::string& text) {
        const std::u32string all = ngosen::utf8::decode(text);
        // Latin letters, digits and signs, and the Vietnamese ones; combining marks start at U+0300.
        return !all.empty() && (all.back() < 0x0300 || (all.back() >= 0x1E00 && all.back() <= 0x1EFF));
    }

    // The part of the committed text the cursor has not passed, if the field has every line of it.
    std::string TypingState::LineRepair::textBehind(const std::string& nowBefore, const std::string& nowAfter) const {
        const std::string shownAfter = withoutLineBreaksAtEnd(nowAfter);
        const std::string ownAfter   = withoutLineBreaksAtEnd(after);
        if (!isStartsWith(nowBefore, before) || !isEndsWith(shownAfter, ownAfter))
            return "";
        const std::string behind = shownAfter.substr(0, shownAfter.size() - ownAfter.size());
        return withSingleLineBreaks(nowBefore.substr(before.size()) + behind) == withSingleLineBreaks(text) ? behind : "";
    }

    // Whether the cursor is short by exactly the line breaks the editor added.
    bool TypingState::LineRepair::cursorCountedFromCommit(const std::string& nowBefore, const std::string& nowAfter) const {
        const std::string behind = textBehind(nowBefore, nowAfter);
        if (behind.empty())
            return false;
        const std::u32string line = ngosen::utf8::decode(behind);
        if (std::any_of(line.begin(), line.end(), joinsCharacters))
            return false;
        const std::string shown = nowBefore.substr(before.size()) + behind;
        return std::count(shown.begin(), shown.end(), '\n') - std::count(text.begin(), text.end(), '\n') == static_cast<std::ptrdiff_t>(line.size());
    }

    std::optional<TypingState::LineRepair> TypingState::lineRepairFor(const std::string& text, unsigned int unreportedDeletion) const {
        const size_t lineEnd = text.find('\n');
        const Field  field   = host_->field();
        if (lineEnd == std::string::npos || lineEnd == 0 || composedWait_ || needsParts(text) || keepsOnlyCommits() || !ngosen::forwardsBackspaces(field) || field.terminal)
            return std::nullopt;
        const Surrounding s = host_->surrounding();
        if (!s.isValid() || s.cursor() != s.anchor())
            return std::nullopt;
        LineRepair repair;
        repair.before = plainSpaces(textBeforeCursor(s));
        for (; unreportedDeletion > 0; --unreportedDeletion)
            ngosen::utf8::eraseLastCodepoint(repair.before);
        repair.after              = withoutPlaceholder(plainSpaces(textAfterCursor(s)));
        repair.text               = withoutLineBreaksAtEnd(plainSpaces(text));
        repair.firstLine          = plainSpaces(text.substr(0, lineEnd));
        repair.rest               = text.substr(lineEnd + 1);
        const std::u32string line = ngosen::utf8::decode(repair.firstLine);
        if (std::any_of(line.begin(), line.end(), joinsCharacters))
            return std::nullopt;
        return repair;
    }

    // Keys typed meanwhile wait, as they would land in front of the line.
    void TypingState::startLineRepair(LineRepair repair) {
        lineRepair_             = std::move(repair);
        lineRepair_->afterClick = g_mouse_clicked.load(std::memory_order_acquire);
        composedWait_           = true;
        is_deleting_.store(true, std::memory_order_release);
        waitForLines(FirstReportWaitUs);
    }

    void TypingState::waitForLines(uint64_t us) {
        const uint64_t until = monotonicUs() + us;
        // Replaying held keys can start the next repair from inside the callback, which must not destroy it.
        if (lineRepairTimer_)
            lineRepairTimer_->rearm(until);
        else
            lineRepairTimer_ = host_->startTimer(until, 0, [this](Timer&) { return lineRepairStep(); });
    }

    void TypingState::noteLinesReport() {
        if (!lineRepair_ || lineRepair_->reported)
            return;
        LineRepair&       repair = *lineRepair_;
        const Surrounding s      = host_->surrounding();
        if (!s.isValid())
            return;
        repair.newer = true;
        if (s.cursor() != s.anchor())
            return;
        const std::string before = plainSpaces(textBeforeCursor(s));
        const std::string after  = withoutPlaceholder(plainSpaces(textAfterCursor(s)));
        switch (repair.stage) {
            case LineRepair::Stage::Commit: {
                // Lexical keeps every line of a commit into an empty one.
                const bool behindText = !repair.before.empty() && repair.before.back() != '\n';
                repair.reported       = behindText && before == repair.before && after == repair.firstLine + repair.after;
                if (!repair.reported && repair.cursorCountedFromCommit(before, after)) {
                    repair.stage    = LineRepair::Stage::Behind;
                    repair.reported = true;
                } else if (!behindText && withoutLineBreaksAtEnd(before) == repair.before + repair.text) {
                    waitForLines(AfterReportUs);
                    break;
                }
                if (!repair.reported && (before != repair.before || after != repair.after))
                    waitForLines(OtherReportWaitUs);
                break;
            }
            case LineRepair::Stage::Cursor: repair.reported = before == repair.before + repair.firstLine && after == repair.after; break;
            case LineRepair::Stage::LineBreak: repair.reported = before != repair.before + repair.firstLine && isStartsWith(before, repair.before + repair.firstLine); break;
            case LineRepair::Stage::Behind: repair.reported = repair.textBehind(before, after).size() <= repair.passes; break;
        }
        if (repair.reported)
            waitForLines(AfterReportUs);
    }

    bool TypingState::lineRepairStep() {
        if (!lineRepair_)
            return false;
        const bool reported = std::exchange(lineRepair_->reported, false);
        const bool newer    = std::exchange(lineRepair_->newer, false);
        if (reported && lineRepair_->stage == LineRepair::Stage::Commit) {
            NGOSEN_INFO("The field kept only the first line: send the rest again");
            dropBackspaceCheck();
            surrCheck_.reset();
            lineRepair_->stage = LineRepair::Stage::Cursor;
            for (size_t i = ngosen::utf8::length(lineRepair_->firstLine); i > 0; --i)
                forwardTap(ngosen::EditKey::Right);
            waitForLines(CursorWaitUs);
            return true;
        }
        if (reported && lineRepair_->stage == LineRepair::Stage::Behind && moveBehindLines())
            return true;
        // Firefox reports a moved cursor only on the next key, which can also come while the cursor is on its way
        // through the line. The text follows the keys either way, so only a report of the cursor somewhere else stops it.
        const Surrounding s       = host_->surrounding();
        const std::string before  = plainSpaces(textBeforeCursor(s));
        const std::string line    = lineRepair_->before + lineRepair_->firstLine;
        const bool        clicked = g_mouse_clicked.load(std::memory_order_acquire) && !lineRepair_->afterClick;
        const bool        inLine  = !clicked && s.cursor() == s.anchor() && isStartsWith(before, lineRepair_->before) && isStartsWith(line, before);
        const bool        moved   = reported || before == lineRepair_->before || before == line || inLine;
        if (moved && lineRepair_->stage == LineRepair::Stage::Cursor) {
            lineRepair_->stage = LineRepair::Stage::LineBreak;
            // Chrome on Wayland drops a lone line break, and GNOME Shell turns a forwarded Shift+Enter into Enter,
            // which sends a chat message. Lexical makes one new paragraph of two.
            commit("\n\n");
            waitForLines(LineBreakWaitUs);
            return true;
        }
        finishLineRepair(newer);
        return lineRepair_.has_value();
    }

    // One Right steps over the line breaks between two paragraphs, however many the field reports there, so the
    // keys stop at each and the next report tells where the cursor is.
    bool TypingState::moveBehindLines() {
        const Surrounding s      = host_->surrounding();
        const std::string behind = lineRepair_->textBehind(plainSpaces(textBeforeCursor(s)), withoutPlaceholder(plainSpaces(textAfterCursor(s))));
        if (behind.empty())
            return false;
        const std::string line = behind.substr(0, std::max<size_t>(1, std::min(behind.find('\n'), behind.size())));
        NGOSEN_INFO("The cursor is short of the end of the macro: move it there");
        dropBackspaceCheck();
        surrCheck_.reset();
        lineRepair_->passes = behind.size() - line.size();
        for (size_t i = ngosen::utf8::length(line); i > 0; --i)
            forwardTap(ngosen::EditKey::Right);
        waitForLines(CursorWaitUs);
        return true;
    }

    // A field may leave a line break at its end out of the report, or report nothing, but a cursor somewhere else
    // means the user moved it.
    void TypingState::finishLineRepair(bool newer) {
        const Surrounding s         = host_->surrounding();
        const std::string before    = plainSpaces(textBeforeCursor(s));
        const std::string line      = lineRepair_->before + lineRepair_->firstLine;
        const bool        lineBreak = lineRepair_->stage == LineRepair::Stage::LineBreak;
        const bool        newLine   = lineBreak && before.empty() && ngosen::reportsCursorLineOnly(host_->field());
        const bool        follows   = s.cursor() == s.anchor() && (newLine || isStartsWith(before, lineBreak ? line : lineRepair_->before));
        const bool        moved     = newer && s.isValid() && !follows && (lineBreak || lineRepair_->stage == LineRepair::Stage::Cursor);
        // An Enter meant for the old place could send the message from the new one.
        if (moved)
            buffered_keys_.erase(
                std::find_if(buffered_keys_.begin(), buffered_keys_.end(), [this](const KeyEntry& key) { return key.actsOnField || replayedEditKey(key.sym, key.state); }),
                buffered_keys_.end());
        endLineRepair(lineBreak && !moved ? lineRepair_->rest : std::string());
    }

    void TypingState::endLineRepair(std::string rest) {
        lineRepair_.reset();
        composedWait_ = false;
        is_deleting_.store(false, std::memory_order_release);
        replayOpensPreedit_ = wordInPreedit() && !buffered_keys_.empty();
        // In one commit with the keys held meanwhile, as mutter keeps only the last of a turn.
        if (!rest.empty() || !buffered_keys_.empty() || enter_after_replacement_)
            replayBufferedKeys(std::move(rest));
    }

    void TypingState::leaveLineRepair(bool isFocusOut) {
        if (!isFocusOut) {
            finishLineRepair(lineRepair_->newer);
            return;
        }
        // Nothing tells the same field from another one with the same text, so the rest is dropped even when focus
        // comes straight back.
        NGOSEN_INFO("Focus left while the lines of a macro were sent again: drop what is left");
        lineRepairTimer_.reset();
        lineRepair_.reset();
        buffered_keys_.clear();
        enter_after_replacement_ = false;
        composedWait_            = false;
        is_deleting_.store(false, std::memory_order_release);
    }

} // namespace ngosen
