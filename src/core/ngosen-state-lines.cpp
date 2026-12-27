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
    } // namespace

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
        if (repair.before.empty() || repair.before.back() == '\n')
            return std::nullopt;
        repair.after              = withoutPlaceholder(plainSpaces(textAfterCursor(s)));
        repair.firstLine          = plainSpaces(text.substr(0, lineEnd));
        repair.rest               = text.substr(lineEnd + 1);
        const std::u32string line = ngosen::utf8::decode(repair.firstLine);
        if (std::any_of(line.begin(), line.end(), joinsCharacters))
            return std::nullopt;
        return repair;
    }

    // Keys typed meanwhile wait, as they would land in front of the line.
    void TypingState::startLineRepair(LineRepair repair) {
        lineRepair_   = std::move(repair);
        composedWait_ = true;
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
        if (!s.isValid() || s.cursor() != s.anchor())
            return;
        const std::string before = plainSpaces(textBeforeCursor(s));
        const std::string after  = withoutPlaceholder(plainSpaces(textAfterCursor(s)));
        switch (repair.stage) {
            case LineRepair::Stage::Commit:
                repair.reported = before == repair.before && after == repair.firstLine + repair.after;
                if (!repair.reported && (before != repair.before || after != repair.after))
                    waitForLines(OtherReportWaitUs);
                break;
            case LineRepair::Stage::Cursor: repair.reported = before == repair.before + repair.firstLine && after == repair.after; break;
            case LineRepair::Stage::LineBreak: repair.reported = before != repair.before + repair.firstLine && isStartsWith(before, repair.before + repair.firstLine); break;
        }
        if (repair.reported)
            waitForLines(AfterReportUs);
    }

    bool TypingState::lineRepairStep() {
        if (!lineRepair_)
            return false;
        const bool reported = std::exchange(lineRepair_->reported, false);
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
        // Firefox reports a moved cursor only on the next key. The text follows the keys either way, so only a
        // report of the cursor somewhere else stops it.
        const std::string before = plainSpaces(textBeforeCursor(host_->surrounding()));
        const bool        moved  = reported || before == lineRepair_->before || before == lineRepair_->before + lineRepair_->firstLine;
        if (moved && lineRepair_->stage == LineRepair::Stage::Cursor) {
            lineRepair_->stage = LineRepair::Stage::LineBreak;
            // Chrome on Wayland drops a lone line break, and GNOME Shell turns a forwarded Shift+Enter into Enter,
            // which sends a chat message. Lexical makes one new paragraph of two.
            commit("\n\n");
            waitForLines(LineBreakWaitUs);
            return true;
        }
        // A field may leave a line break at its end out of the report, so the rest goes out either way.
        endLineRepair(lineRepair_->stage == LineRepair::Stage::LineBreak ? lineRepair_->rest : std::string());
        return lineRepair_.has_value();
    }

    void TypingState::endLineRepair(std::string rest) {
        lineRepair_.reset();
        composedWait_ = false;
        is_deleting_.store(false, std::memory_order_release);
        // In one commit with the keys held meanwhile, as mutter keeps only the last of a turn.
        if (!rest.empty() || !buffered_keys_.empty() || enter_after_replacement_)
            replayBufferedKeys(std::move(rest));
    }

} // namespace ngosen
