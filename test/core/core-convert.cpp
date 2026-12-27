/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// The convert hotkey changes selected text from one charset to another (#655).
#include "fake-engine.h"
#include "fake-host.h"

#include "ngosen-globals.h"
#include "ngosen-state.h"

#include <algorithm>
#include <iostream>
#include <memory>
#include <string>
#include <utility>
#include <vector>

using ngosen::ConvertResult;
using ngosen::Field;
using ngosen::test::FakeHost;
using ngosen::test::FakeKey;
using ngosen::test::FakeLoop;
using ngosen::test::FakeResources;

namespace {

    int  failures = 0;

    void check(bool ok, const std::string& what) {
        if (!ok) {
            std::cerr << "FAIL: " << what << '\n';
            ++failures;
        }
    }

    std::string describe(const FakeHost& host) {
        std::string out = "commits:";
        for (const auto& c : host.commits())
            out += " [" + c + "]";
        out += " deletes:";
        for (const auto& [offset, size] : host.deletes())
            out += " (" + std::to_string(offset) + "," + std::to_string(size) + ")";
        return out;
    }

    Field makeField(bool preedit = false) {
        Field field;
        field.frontend        = "wayland";
        field.surroundingText = true;
        field.preedit         = preedit;
        return field;
    }

    class Setup {
      public:
        explicit Setup(Field field = makeField(), ngosen::Mode mode = ngosen::Mode::Sen) {
            realMode   = mode;
            auto owned = std::make_unique<FakeHost>(loop_, std::move(field));
            host_      = owned.get();
            state_     = std::make_unique<ngosen::TypingState>(&resources_, std::move(owned));
        }
        FakeHost& host() {
            return *host_;
        }
        ngosen::Options& options() {
            return resources_.mutableOptions();
        }
        ngosen::TypingState& state() {
            return *state_;
        }
        void type(const std::string& keys) {
            for (const char c : keys) {
                FakeKey down(static_cast<uint32_t>(c));
                state_->keyEvent(down);
                FakeKey up(static_cast<uint32_t>(c), true);
                state_->keyEvent(up);
                loop_.pump(20);
            }
        }

      private:
        FakeLoop                             loop_;
        FakeResources                        resources_;
        FakeHost*                            host_ = nullptr;
        std::unique_ptr<ngosen::TypingState> state_;
    };

    using Deletes = std::vector<std::pair<int, unsigned int>>;
    using Commits = std::vector<std::string>;

    void expect(Setup& s, const std::string& what, ConvertResult want, const Commits& commits, const Deletes& deletes) {
        const ConvertResult got = s.state().convertSelection();
        check(got == want, what + ": result " + std::to_string(static_cast<int>(got)) + ", " + describe(s.host()));
        check(s.host().commits() == commits && s.host().deletes() == deletes, what + ": " + describe(s.host()));
    }

    // The app reports the selection: it is deleted first, since GTK 4 on Wayland commits beside it.
    void reportedSelection() {
        {
            Setup s;
            s.host().setSurrounding("a TiÕng b", 7, 2);
            s.host().setPrimary("TiÕng");
            expect(s, "selected left to right", ConvertResult::Converted, {"Tiếng"}, {{-5, 5}});
        }
        {
            Setup s;
            s.host().setSurrounding("a TiÕng b", 2, 7);
            s.host().setPrimary("TiÕng");
            expect(s, "selected right to left", ConvertResult::Converted, {"Tiếng"}, {{0, 5}});
        }
        {
            Setup s;
            s.options().convertCase            = 1;
            s.options().convertStripDiacritics = true;
            s.host().setSurrounding("Hµ Néi", 6, 0);
            s.host().setPrimary("Hµ Néi");
            expect(s, "letter case and diacritics", ConvertResult::Converted, {"HA NOI"}, {{-6, 6}});
        }
    }

    // Firefox and LibreOffice report no selection, only a cursor at its start; their primary selection holds it.
    void primarySelection() {
        {
            Setup s;
            s.host().setSurrounding("a ViÖt b", 2);
            s.host().setPrimary("ViÖt");
            expect(s, "primary selection", ConvertResult::Converted, {"Việt"}, {});
        }
        {
            Setup s;
            s.host().setSurrounding("a ViÖt\nhay", 2);
            s.host().setPrimary("ViÖt\nhay\nnữa");
            expect(s, "primary selection longer than the surrounding text", ConvertResult::Converted, {"Việt\nhay\nnữa"}, {});
        }
        {
            Setup s;
            s.host().setSurrounding("abc", 9, 0);
            s.host().setPrimary("ViÖt");
            expect(s, "a selection past the text is not trusted", ConvertResult::Converted, {"Việt"}, {});
        }
    }

    // Chromium on Wayland reports nothing more once 4000 bytes are selected, so its last report is of a shorter
    // selection. fcitx5 then holds no primary selection, as that is too long for it too.
    void selectionTooLong() {
        const Deletes whole = {{-5, 5}};
        {
            Setup s;
            s.host().setSurrounding("a TiÕng b", 7, 2);
            s.host().setPrimary("");
            expect(s, "a reported selection fcitx5 does not hold", ConvertResult::ConfirmLong, {}, {});
            expect(s, "and confirmed", ConvertResult::Converted, {"Tiếng"}, whole);
        }
        {
            Setup s;
            s.host().setSurrounding("a TiÕng b", 7, 2);
            s.host().setPrimary("something else");
            expect(s, "a reported selection unlike the primary one", ConvertResult::ConfirmLong, {}, {});
        }
        {
            Setup s;
            s.host().setSurrounding("a TiÕng b", 7, 2);
            s.host().setPrimary("");
            s.state().convertSelection();
            s.host().setSurrounding("a TiÕng b", 9, 2);
            expect(s, "each selection is asked about anew", ConvertResult::ConfirmLong, {}, {});
        }
        {
            Setup s;
            s.host().setSurrounding("a TiÕng b", 7, 2);
            s.host().setPrimary("");
            s.state().convertSelection();
            s.type("x");
            s.host().setSurrounding("a TiÕng b", 7, 2);
            expect(s, "a key typed in between asks anew", ConvertResult::ConfirmLong, s.host().commits(), s.host().deletes());
        }
        {
            Setup s;
            s.host().setSurrounding("TiÕng TiÕng", 5, 0);
            s.host().setPrimary("");
            s.state().convertSelection();
            s.host().setSurrounding("TiÕng TiÕng", 11, 6);
            expect(s, "the same text selected elsewhere", ConvertResult::ConfirmLong, {}, {});
        }
        {
            Setup s;
            s.host().setSurrounding("a TiÕng b", 7, 2);
            s.host().setPrimary("");
            s.state().convertSelection();
            s.host().setSurrounding("a TiÕng b", 9);
            s.state().surroundingUpdated();
            s.host().setSurrounding("a TiÕng b", 7, 2);
            s.state().surroundingUpdated();
            expect(s, "a click in between asks anew", ConvertResult::ConfirmLong, {}, {});
        }
        {
            // An editor on a web page puts a blank line between paragraphs in the primary selection only.
            Setup s;
            s.host().setSurrounding("TiÕng\nViÖt\u00a0", 11, 0);
            s.host().setPrimary("TiÕng\n\nViÖt ");
            expect(s, "other white space in the primary selection", ConvertResult::Converted, {"Tiếng\nViệt\u00a0"}, {{-11, 11}});
        }
        {
            // Chrome on GNOME: the shell passes its reports on, so the same ones go missing.
            Field field          = makeField();
            field.frontend       = "ibus";
            field.program        = "google-chrome";
            field.relayedByShell = true;
            Setup s(field);
            s.host().setSurrounding("a TiÕng b", 7, 2);
            s.host().setPrimary("");
            expect(s, "relayed by GNOME Shell", ConvertResult::ConfirmLong, {}, {});
            s.host().setPrimary("TiÕng");
            expect(s, "relayed, and fcitx5 holds the same text", ConvertResult::Converted, {"Tiếng"}, whole);
        }
        {
            // fcitx5 may hold the primary selection of another app there.
            Field field    = makeField();
            field.frontend = "dbus";
            Setup s(field);
            s.host().setSurrounding("a TiÕng b", 7, 2);
            s.host().setPrimary("something older");
            expect(s, "not on Wayland", ConvertResult::Converted, {"Tiếng"}, whole);
        }
    }

    // Lines `first` to `last`, each with a number of its own: 13 characters for ViÖt, 14 bytes.
    std::string numbered(const std::string& word, int first, int last) {
        std::string text;
        for (int i = first; i <= last; ++i)
            text += word + " so " + std::to_string(i) + "\n";
        return text;
    }

    // GTK 4 does not report what Ctrl+A selects, nor on Wayland any selection over 4000 bytes, so its last report
    // has the cursor where it was before.
    void selectionNotReported() {
        const std::string all  = numbered("ViÖt", 1001, 1400);
        const std::string done = numbered("Việt", 1001, 1400);
        const auto        asks = [&](const std::string& what, const std::string& text, unsigned int cursor, const std::string& primary, const std::string& converted) {
            Setup s;
            s.host().setSurrounding(text, cursor);
            s.host().setPrimary(primary);
            expect(s, what, ConvertResult::ConfirmUnreported, {}, {});
            // A text this long goes out in parts.
            check(s.state().convertSelection() == ConvertResult::Converted, what + ", confirmed: converted");
            const Commits& sent = s.host().commits();
            check(sent.size() == 1 && sent[0].size() >= std::min<size_t>(converted.size(), 2000) && converted.compare(0, sent[0].size(), sent[0]) == 0 &&
                      s.host().deletes().empty(),
                  what + ", confirmed: text");
        };
        asks("one line, all selected", "ViÖt nam", 8, "ViÖt nam", "Việt nam");
        asks("all selected with the cursor in the last line", "ViÖt so 1400\n", 13, all, done);
        asks("two lines, all selected with the cursor in the last", "ViÖt so 1002", 12, "ViÖt so 1001\nViÖt so 1002", "Việt so 1001\nViệt so 1002");
        asks("selected back from the middle of a line", "ViÖt so 1400\nkh¸c", 13, all, done);
        const auto refuses = [&](const std::string& what, const std::string& text, unsigned int cursor, const std::string& primary) {
            Setup s;
            s.host().setSurrounding(text, cursor);
            s.host().setPrimary(primary);
            expect(s, what, ConvertResult::NoSelection, {}, {});
        };
        refuses("an empty field", "", 0, all);
        refuses("a few words another app's selection has too", "ViÖt so", 7, all);
        refuses("a selection up to the cursor short enough to be reported", "a ViÖt so 1001 b", 14, "a a ViÖt so 1001");
        {
            Setup s;
            s.host().setSurrounding("ViÖt so 1400\n", 13);
            s.host().setPrimary(all);
            s.state().convertSelection();
            s.host().setSurrounding("ViÖt so 1400\n", 4);
            s.state().surroundingUpdated();
            s.host().setSurrounding("ViÖt so 1400\n", 13);
            expect(s, "a click in between asks anew", ConvertResult::ConfirmUnreported, {}, {});
        }
    }

    void nothingToDo() {
        {
            Setup s;
            s.host().setSurrounding("a TiÕng b", 7);
            expect(s, "no selection", ConvertResult::NoSelection, {}, {});
        }
        {
            // Firefox keeps the primary selection after Right moves the cursor past it, and fcitx5 keeps
            // its copy of an X11 one after the app drops it. GTK 4 looks the same after Ctrl+A, so it is asked about.
            Setup s;
            s.host().setSurrounding("TiÕng ViÖt hay", 14);
            s.host().setPrimary("TiÕng ViÖt hay");
            expect(s, "primary selection left behind", ConvertResult::ConfirmUnreported, {}, {});
        }
        {
            Setup s;
            s.host().setSurrounding("abc", 0);
            s.host().setPrimary("ViÖt");
            expect(s, "primary selection from another field", ConvertResult::NoSelection, {}, {});
        }
        {
            // The primary selection may belong to another app, and nothing tells where it is.
            Setup s;
            s.host().forgetSurrounding();
            s.host().setPrimary("ViÖt");
            expect(s, "primary selection in a field without surrounding text", ConvertResult::NoSelection, {}, {});
        }
        {
            Setup s;
            s.options().convertFrom = "Unicode";
            s.host().setSurrounding("abc", 3, 0);
            expect(s, "same text", ConvertResult::Unchanged, {}, {});
        }
        {
            Setup s;
            s.options().convertTo = "EBCDIC";
            s.host().setSurrounding("a TiÕng b", 7, 2);
            expect(s, "unknown charset", ConvertResult::Refused, {}, {});
        }
        {
            Field field    = makeField();
            field.password = true;
            Setup s(field);
            s.host().setSurrounding("TiÕng", 5, 0);
            s.host().setPrimary("TiÕng");
            expect(s, "password field", ConvertResult::Refused, {}, {});
        }
        {
            Setup s(makeField(true), ngosen::Mode::Preedit);
            s.type("vie");
            s.host().setPrimary("TiÕng");
            const size_t commits = s.host().commits().size();
            check(s.state().convertSelection() == ConvertResult::Busy, "word being typed: " + describe(s.host()));
            check(s.host().commits().size() == commits && s.host().preedit() == "vie", "word being typed is kept: " + describe(s.host()) + " preedit " + s.host().preedit());
        }
    }

} // namespace

int main() {
    reportedSelection();
    primarySelection();
    selectionTooLong();
    selectionNotReported();
    nothingToDo();
    if (failures != 0) {
        std::cerr << failures << " failed\n";
        return 1;
    }
    std::cout << "core_convert: all passed\n";
    return 0;
}
