/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "bamboo-core.h"
#include "ngosen-app-quirks.h"
#include "ngosen-log.h"
#include "ngosen-state.h"
#include "ngosen-strings.h"
#include "ngosen-utf8.h"

#include <algorithm>
#include <sstream>
#include <string>
#include <string_view>
#include <utility>

namespace ngosen {

    namespace {

        size_t byteOffset(const std::string& text, unsigned int chars) {
            size_t at = 0;
            for (unsigned int i = 0; i < chars && at < text.size(); ++i)
                at += std::max<size_t>(utf8::charBytes(std::string_view(text).substr(at)), 1);
            return at;
        }

        // The selection as the app reports it, empty when it reports none.
        std::string reportedSelection(const Surrounding& s) {
            if (!s.isValid() || s.cursor() == s.anchor() || !utf8::validate(s.text()))
                return {};
            const unsigned int from = std::min(s.cursor(), s.anchor());
            const unsigned int to   = std::max(s.cursor(), s.anchor());
            if (to > utf8::length(s.text()))
                return {};
            const size_t begin = byteOffset(s.text(), from);
            return s.text().substr(begin, byteOffset(s.text(), to) - begin);
        }

        // Apps that report no selection put their cursor at its start, so a primary selection
        // anywhere else is one the app has let go of. Without surrounding text it may be another app's.
        bool primaryAtCursor(const Surrounding& s, const std::string& primary) {
            if (!s.isValid())
                return false;
            if (!utf8::validate(s.text()) || s.cursor() > utf8::length(s.text()))
                return true;
            const std::string after = s.text().substr(byteOffset(s.text(), s.cursor()));
            // A long selection can run past the part of the text the app sends.
            return !after.empty() && (isStartsWith(after, primary) || isStartsWith(primary, after));
        }

        bool hasThreeWords(const std::string& text) {
            std::istringstream words(text);
            std::string        word;
            return words >> word && words >> word && words >> word;
        }

        // GTK 4 does not report what Ctrl+A selects, nor on Wayland any selection over 4000 bytes, so its last
        // report has the cursor where it was before. It shows the line of the cursor and three words to each side,
        // which are all inside the selection, or inside it up to the cursor when it was made backwards.
        bool mayPredate(const Surrounding& s, const std::string& primary) {
            constexpr size_t ReportBytes = 4000;
            if (!s.isValid() || !utf8::validate(s.text()))
                return false;
            if (s.text() == primary)
                return true;
            const std::string before = s.text().substr(0, byteOffset(s.text(), s.cursor()));
            return (hasThreeWords(s.text()) && primary.find(s.text()) != std::string::npos) ||
                (primary.size() > ReportBytes && hasThreeWords(before) && isEndsWith(primary, before));
        }

        // An editor on a web page can put other white space in the primary selection than it reports.
        std::string withoutSpaces(std::string text) {
            for (const std::string_view space : {"\u00a0", "\u200b", "\u2028", "\u2029", "\ufffc"})
                for (size_t at = 0; (at = text.find(space, at)) != std::string::npos;)
                    text.erase(at, space.size());
            text.erase(std::remove_if(text.begin(), text.end(), [](unsigned char c) { return c == ' ' || (c >= '\t' && c <= '\r'); }), text.end());
            return text;
        }

        // Empty when the name may be shared by apps or left over from the one before.
        std::string namedApp(const Field& field) {
            return field.appNameCurrent && !namesNoApp(field) ? field.program : std::string();
        }

    } // namespace

    ConvertResult TypingState::convertSelection() {
        if (host_->field().hidesText())
            return ConvertResult::Refused;
        if (longCommitWait_)
            return ConvertResult::Busy;
        if (mode() == Mode::Preedit && bambooEngine_) {
            const UniqueCPtr<char> word(EnginePullPreedit(bambooEngine_.handle()));
            if (word && *word.get() != '\0')
                return ConvertResult::Busy;
        }

        const Surrounding s        = host_->surrounding();
        std::string       selected = reportedSelection(s);
        const bool        reported = !selected.empty();
        // Firefox and LibreOffice report no selection, but put it in the primary selection.
        if (!reported) {
            selected = host_->primarySelection();
            if (!selected.empty() && !primaryAtCursor(s, selected)) {
                NGOSEN_INFO("Convert: the primary selection is not at the cursor");
                const ConvertResult rest = sendConversionRest();
                if (rest != ConvertResult::NoSelection || !mayPredate(s, selected))
                    return rest;
                // The app may have let go of it since, so only a second press converts it.
                if (!pressedAgain(s, selected))
                    return ConvertResult::ConfirmUnreported;
            }
        }
        if (selected.empty())
            return sendConversionRest();

        const Options&   o = engine_->options();
        UniqueCPtr<char> converted(ConvertText(selected.c_str(), o.convertFrom.c_str(), o.convertTo.c_str(), o.convertCase, o.convertStripDiacritics));
        if (!converted) {
            NGOSEN_WARN("Cannot convert from " + o.convertFrom + " to " + o.convertTo);
            return ConvertResult::Refused;
        }
        if (selected == converted.get())
            return ConvertResult::Unchanged;
        if (reported && !confirmedSelection(s, selected))
            return ConvertResult::ConfirmLong;

        reset();
        // GTK 4 on Wayland types a commit next to the selection rather than over it.
        if (reported) {
            const unsigned int from = std::min(s.cursor(), s.anchor());
            host_->deleteSurrounding(static_cast<int>(from) - static_cast<int>(s.cursor()), std::max(s.cursor(), s.anchor()) - from);
            sinceFocus_.erasedSinceReport = -1;
        }
        commitConverted(converted.get());
        return ConvertResult::Converted;
    }

    // Chromium on Wayland reports nothing more once 4000 bytes are selected, so its last report is of a shorter
    // selection, and a commit would replace the whole one. It drops the old primary selection before it offers
    // the new one, which is too long for fcitx5, so fcitx5 then holds none. On GNOME fcitx5 reads it over X11
    // and holds at most 1024 bytes. A user can also turn it off, so the key pressed again goes ahead.
    bool TypingState::confirmedSelection(const Surrounding& s, const std::string& selected) {
        // Elsewhere fcitx5 may hold the primary selection of another app.
        const Field field = host_->field();
        if (!(limitsCommitSize(field) || field.unnamedClient) || withoutSpaces(host_->primarySelection()) == withoutSpaces(selected))
            return true;
        return pressedAgain(s, selected);
    }

    // Whether the last press asked about this very selection, and nothing was typed or clicked since.
    bool TypingState::pressedAgain(const Surrounding& s, const std::string& selected) {
        const unsigned int from  = std::min(s.cursor(), s.anchor());
        const unsigned int to    = std::max(s.cursor(), s.anchor());
        const auto         asked = std::exchange(askedSelection_, AskedSelection{selected, from, to, keyCount_});
        if (!asked || asked->text != selected || asked->from != from || asked->to != to || asked->key != keyCount_)
            return false;
        askedSelection_.reset();
        return true;
    }

    void TypingState::commitConverted(const std::string& text) {
        const std::string part = startLongCommit(text);
        if (longCommitWait_) {
            convertLeft_ = commitRest_.size();
            convertPart_ = part;
            convertApp_  = namedApp(host_->field());
        }
        host_->commitText(part);
        countCommit(text);
    }

    ConvertResult TypingState::sendConversionRest() {
        const Surrounding s     = host_->surrounding();
        const auto        shows = [&s](const std::string& part) { return s.isValid() && s.cursor() == s.anchor() && showsEndOf(s, part); };
        const auto*       kept  = engine_->conversionRest(host_->field().frontend, namedApp(host_->field()), shows);
        if (kept == nullptr)
            return ConvertResult::NoSelection;
        // It may be another tab or chat of the same app.
        const bool shown = shows(kept->sent);
        if (!shown && !std::exchange(askedForRest_, true))
            return ConvertResult::ConfirmRest;
        // Sending a part twice beats losing it.
        const std::string text = shown ? kept->rest : kept->sent + kept->rest;
        engine_->forgetConversionRest(kept);
        askedForRest_ = false;
        reset();
        commitConverted(text);
        return ConvertResult::Converted;
    }

    bool TypingState::showsEndOf(const Surrounding& s, const std::string& sent) {
        // endsBeforeCursor reads a non-breaking space in the field as a plain one.
        std::string part = sent;
        for (size_t at = 0; (at = part.find("\u00a0", at)) != std::string::npos;)
            part.replace(at, 2, " ");
        constexpr size_t EndBytes = 64;
        size_t           from     = part.size() > EndBytes ? part.size() - EndBytes : 0;
        while (from < part.size() && (static_cast<unsigned char>(part[from]) & 0xC0) == 0x80)
            ++from;
        if (endsBeforeCursor(s, part.substr(from), false))
            return true;
        // Some apps report only the line the cursor is on.
        constexpr size_t  LineBytes = 8;
        const std::string line      = part.substr(part.rfind('\n') + 1);
        return line.size() >= LineBytes && utf8::length(textBeforeCursor(s)) == utf8::length(line) && endsBeforeCursor(s, line, false);
    }

} // namespace ngosen
