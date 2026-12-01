/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "ngosen-surrounding-check.h"

#include "ngosen-strings.h"
#include "ngosen-utf8.h"

namespace ngosen {

    std::string deletionLeftOver(const std::string& beforeCursor, const std::string& prefix, const std::string& deleted, const std::string& added) {
        for (auto end = deleted.end(); end != deleted.begin();) {
            const std::string part(deleted.begin(), end);
            if (isEndsWith(beforeCursor, prefix + part + added))
                return part;
            do
                --end;
            while (end != deleted.begin() && (static_cast<unsigned char>(*end) & 0xC0) == 0x80);
        }
        return "";
    }

    SurroundingVerdict judgeSurroundingReport(const std::string& beforeCursor, const std::string& prefix, const std::string& deleted, const std::string& added,
                                              unsigned int keysAfter) {
        // The report may show any of the keys typed since, so drop up to that many characters from its end.
        size_t end = beforeCursor.size();
        for (unsigned int dropped = 0; dropped <= keysAfter; ++dropped) {
            const std::string shown = beforeCursor.substr(0, end);
            // Checked first: with no prefix, the correct shape prefix + added matches a dropped deletion too.
            const std::string left = deletionLeftOver(shown, prefix, deleted, added);
            if (!left.empty() && left == deleted)
                return SurroundingVerdict::DroppedDeletion;
            // With no prefix, the letters before the word may only look like a left-over part.
            if (!left.empty() && !prefix.empty())
                return SurroundingVerdict::ShortDeletion;
            if (isEndsWith(shown, prefix + added))
                return SurroundingVerdict::Correct;
            if (!added.empty() && isEndsWith(shown, added))
                return SurroundingVerdict::WrongEarlierPart;
            if (end == 0)
                break;
            do
                --end;
            while (end > 0 && (static_cast<unsigned char>(beforeCursor[end]) & 0xC0) == 0x80);
        }
        return SurroundingVerdict::NoAnswer;
    }

    bool showsBackspacesAfterCommit(const std::string& beforeCursor, const std::string& prefix, const std::string& deleted, const std::string& added, unsigned int keysAfter) {
        const size_t addedLength = utf8::length(added);
        std::string  oldPart     = deleted;
        for (size_t late = utf8::length(deleted); late > 0; --late) {
            std::string shape = prefix + oldPart + added;
            for (size_t i = 0; i < late; ++i)
                utf8::eraseLastCodepoint(shape);
            // With the whole commit erased, only a key typed after it tells this from a report from before.
            const unsigned int keysShown = late < addedLength ? 0 : 1;
            std::string        shown     = beforeCursor;
            for (unsigned int dropped = 0; dropped <= keysAfter && !shown.empty(); ++dropped) {
                if (dropped >= keysShown && isEndsWith(shown, shape))
                    return true;
                utf8::eraseLastCodepoint(shown);
            }
            utf8::eraseLastCodepoint(oldPart);
        }
        return false;
    }

    const char* verdictName(SurroundingVerdict verdict) {
        switch (verdict) {
            case SurroundingVerdict::DroppedDeletion: return "app dropped the deletion";
            case SurroundingVerdict::ShortDeletion: return "app deleted too little";
            case SurroundingVerdict::Correct: return "correct";
            case SurroundingVerdict::WrongEarlierPart: return "commit seen, text before it wrong";
            case SurroundingVerdict::NoAnswer: return "not answered";
        }
        return "";
    }

} // namespace ngosen
