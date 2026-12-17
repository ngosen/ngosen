// SPDX-License-Identifier: GPL-3.0-or-later
//
// On Wayland the IM sees no mouse click; the app only reports the cursor somewhere else in the same text.
#include "ngosen-engine.h"
#include "test-input-context.h"

#include <fcitx-utils/utf8.h>

#include <cstdlib>
#include <iostream>
#include <memory>
#include <string>

namespace {
    const std::string zeroWidthTail = "\u200b\u200b\u200b\u200b";

    void              reportFailure(const std::string& step, const std::string& expected, const std::string& actual) {
        std::cerr << "Step: " << step << "\nExpected: " << expected << "\nActual: " << actual << '\n';
    }

    // Plays the app: applies keys, forwarded backspaces, deletions and commits to its text and reports it back.
    class FakeApp {
      public:
        FakeApp(TestInstance& testInstance, fcitx::NgoSenEngine& engine, const fcitx::InputMethodEntry& entry, const std::string& program = "gtk4app") :
            testInstance_(testInstance), engine_(engine), entry_(entry), context_(std::make_unique<TestInputContext>(&testInstance.instance, program, "wayland")) {
            context_->setCapabilityFlags(fcitx::CapabilityFlag::SurroundingText);
            context_->focusIn();
            fcitx::InputContextEvent focus(context_.get(), fcitx::EventType::InputContextFocusIn);
            engine_.activate(entry_, focus);
            report();
        }

        void type(const std::string& keys) {
            for (char c : keys) {
                const size_t    forwarded = context_->forwarded().size();
                const size_t    commits   = context_->commits().size();
                fcitx::KeyEvent event(context_.get(), fcitx::Key(static_cast<fcitx::KeySym>(c)), false);
                engine_.keyEvent(entry_, event);
                if (!event.accepted()) {
                    if (slowStepBack_)
                        pumpEventLoop(testInstance_.instance, 110);
                    insert(std::string(1, c));
                    if (resetAfterPassedKeys_) {
                        report();
                        fcitx::InputContextEvent reset(context_.get(), fcitx::EventType::InputContextReset);
                        engine_.reset(entry_, reset);
                    }
                }
                for (size_t i = forwarded; i < context_->forwarded().size(); ++i) {
                    const auto& key = context_->forwarded()[i];
                    if (key.key().sym() == FcitxKey_BackSpace && !key.isRelease()) {
                        eraseBeforeCursor();
                        ++backspaces_;
                    }
                }
                report();
                if (caretBounce_)
                    bounceCaret();
                if (lateStepBack_)
                    stepBackLate();
                if (slowStepBack_ || stayingStepBack_)
                    stepBackAndStay();
                pumpEventLoop(testInstance_.instance, 60);
                // Applies only deletions that end at the cursor, so any other shape shows in the text.
                for (; deletes_ < context_->deletes().size(); ++deletes_) {
                    const auto [offset, size] = context_->deletes()[deletes_];
                    for (unsigned int i = 0; offset == -static_cast<int>(size) && i < size && cursor_ > 0; ++i)
                        eraseBeforeCursor();
                }
                if (context_->commits().size() > commits) {
                    for (size_t i = commits; i < context_->commits().size(); ++i) {
                        if (cursorBeforeText_) {
                            report();
                            report();
                            report(fcitx::utf8::length(context_->commits()[i]));
                        }
                        insert(context_->commits()[i]);
                    }
                    if (!holdCommitReport_)
                        report();
                }
            }
        }

        void click(size_t cursor) {
            cursor_ = cursor;
            report();
        }

        // A spreadsheet click on another cell reports only that cell's editor text with the cursor at its start.
        void switchField(const std::string& text) {
            text_   = text;
            cursor_ = 0;
            report();
        }

        // Firefox may not report our last commit before the user clicks another cell.
        void typeWithoutCommitReport(const std::string& keys) {
            holdCommitReport_ = true;
            type(keys);
            holdCommitReport_ = false;
        }

        void repeatReport() {
            report();
        }

        // Firefox resets the input context after each key that reaches it unchanged.
        void resetAfterPassedKeys() {
            resetAfterPassedKeys_ = true;
        }

        // VS Code's EditContext on Wayland reports the typed char twice with the caret one step back,
        // then the caret back in place, a few ms after each key.
        void bounceCaretAfterKeys() {
            caretBounce_ = true;
        }

        // Antigravity's editor on GNOME reports the caret one step back well after each key, while the
        // next key still lands at the end (#362).
        void stepBackLateAfterKeys() {
            lateStepBack_ = true;
        }

        // On a busy machine Antigravity shows each letter over 100 ms after its key, then reports the caret
        // one step back and repeats that until the next key, which still lands at the end.
        void stepBackAfterSlowLetters() {
            slowStepBack_ = true;
        }

        // It can also show the letter at once and still leave the caret report one step back.
        void stepBackAndStayAfterKeys() {
            stayingStepBack_ = true;
        }

        // Firefox in some web editors repeats the old state, then reports the cursor after a commit
        // before the committed text.
        // Those editors keep zero-width spaces after the caret, so the early cursor is still in range.
        void reportCursorBeforeText() {
            cursorBeforeText_ = true;
            text_             = zeroWidthTail;
            report();
        }

        const std::string& text() const {
            return text_;
        }
        size_t surroundingDeletes() const {
            return deletes_;
        }
        int backspaces() const {
            return backspaces_;
        }

      private:
        void eraseBeforeCursor() {
            size_t start = cursor_;
            while (start > 0 && (static_cast<unsigned char>(text_[--start]) & 0xC0) == 0x80) {}
            text_.erase(start, cursor_ - start);
            cursor_ = start;
        }
        void insert(const std::string& s) {
            text_.insert(cursor_, s);
            cursor_ += s.size();
        }
        void bounceCaret() {
            if (cursor_ == 0)
                return;
            size_t start = cursor_;
            while (start > 0 && (static_cast<unsigned char>(text_[--start]) & 0xC0) == 0x80) {}
            const std::string doubled = text_.substr(0, cursor_) + text_.substr(start);
            const auto        back    = fcitx::utf8::length(text_.substr(0, start));
            context_->surroundingText().setText(doubled, back, back);
            context_->updateSurroundingText();
            pumpEventLoop(testInstance_.instance, 1);
            context_->surroundingText().setText(doubled, back + 1, back + 1);
            context_->updateSurroundingText();
            pumpEventLoop(testInstance_.instance, 1);
        }
        void stepBackLate() {
            pumpEventLoop(testInstance_.instance, 50);
            const auto cursor = fcitx::utf8::length(text_.substr(0, cursor_));
            if (cursor == 0)
                return;
            context_->surroundingText().setText(text_, cursor - 1, cursor - 1);
            context_->updateSurroundingText();
            // The app may report the real caret again well after the key.
            pumpEventLoop(testInstance_.instance, 120);
            report();
        }
        void stepBackAndStay() {
            const auto cursor = fcitx::utf8::length(text_.substr(0, cursor_));
            if (cursor == 0)
                return;
            pumpEventLoop(testInstance_.instance, 20);
            for (int i = 0; i < 2; ++i) {
                context_->surroundingText().setText(text_, cursor - 1, cursor - 1);
                context_->updateSurroundingText();
                pumpEventLoop(testInstance_.instance, 100);
            }
        }
        // advance moves the reported cursor ahead of the text the app has applied so far.
        void report(size_t advance = 0) {
            const auto cursor = fcitx::utf8::length(text_.substr(0, cursor_)) + advance;
            context_->surroundingText().setText(text_, cursor, cursor);
            context_->updateSurroundingText();
            pumpEventLoop(testInstance_.instance, 5);
        }

        TestInstance&                     testInstance_;
        fcitx::NgoSenEngine&              engine_;
        const fcitx::InputMethodEntry&    entry_;
        std::unique_ptr<TestInputContext> context_;
        std::string                       text_;
        size_t                            cursor_               = 0;
        bool                              cursorBeforeText_     = false;
        bool                              caretBounce_          = false;
        bool                              lateStepBack_         = false;
        bool                              slowStepBack_         = false;
        bool                              stayingStepBack_      = false;
        bool                              holdCommitReport_     = false;
        bool                              resetAfterPassedKeys_ = false;
        size_t                            deletes_              = 0;
        int                               backspaces_           = 0;
    };

    bool expectText(const std::string& step, const FakeApp& app, const std::string& expected) {
        if (app.text() == expected)
            return true;
        reportFailure(step, "\"" + expected + "\"", "\"" + app.text() + "\"");
        return false;
    }
} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-cursor-jump-reset");
    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    fcitx::RawConfig    config;
    config.setValueByPath("Mode", "Sen");
    config.setValueByPath("VietnameseOn", "True");
    config.setValueByPath("InputMethod", "Telex");
    // Typed text starts each field, which a new install would capitalize.
    config.setValueByPath("AutoCapitalizeAfterPunctuation", "False");
    config.setValueByPath("WaitSurroundingEvent", "True");
    engine.setConfig(config);
    fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");

    // Apps repeat an unchanged report; that is not a click and must keep the word.
    {
        FakeApp app(testInstance, engine, entry);
        app.type("tie");
        app.repeatReport();
        app.type("e");
        if (!expectText("type \"tiee\" with a repeated report in between", app, "tiê"))
            return 1;
    }
    // The same on a field that deletes through its surrounding text, under LibreOffice's name.
    {
        FakeApp app(testInstance, engine, entry, "soffice");
        app.type("tie");
        app.repeatReport();
        app.type("e");
        app.click(0);
        app.type("as");
        if (!expectText("soffice: type \"tiee\" with a repeated report, click at the start, type \"as\"", app, "átiê"))
            return 1;
        if (app.surroundingDeletes() != 2 || app.backspaces() != 0) {
            reportFailure("soffice: deletes through the surrounding text", "2 deletions, 0 backspaces",
                          std::to_string(app.surroundingDeletes()) + " deletions, " + std::to_string(app.backspaces()) + " backspaces");
            return 1;
        }
    }
    // A click at the start of the field must start a new word there.
    {
        FakeApp app(testInstance, engine, entry);
        app.type("tieng");
        app.click(0);
        app.type("as");
        if (!expectText("type \"tieng\", click at the start, type \"as\"", app, "átieng"))
            return 1;
    }
    // Clicking another spreadsheet cell must start a new word there.
    {
        FakeApp app(testInstance, engine, entry);
        app.type("chaof");
        app.switchField("\n\n");
        app.type("chafo");
        if (!expectText("type \"chaof\", click another cell, type \"chafo\"", app, "chào\n\n"))
            return 1;
    }
    // The click may come before the app reports the last word's tone mark.
    {
        FakeApp app(testInstance, engine, entry);
        app.typeWithoutCommitReport("dduwowcj");
        app.switchField("\n\n");
        app.type("tieengs");
        if (!expectText("type \"dduwowcj\" with no report of its commit, click another cell, type \"tieengs\"", app, "tiếng\n\n"))
            return 1;
    }
    // The early cursor report is the echo of our own commit, not a click.
    {
        FakeApp app(testInstance, engine, entry);
        app.reportCursorBeforeText();
        app.type("veef naaus");
        if (!expectText("type \"veef naaus\" with the cursor reported before the text", app, "về nấu" + zeroWidthTail))
            return 1;
    }
    // A caret that bounces right after a key is the app settling, not a click.
    {
        FakeApp app(testInstance, engine, entry);
        app.bounceCaretAfterKeys();
        app.type("veef naaus");
        if (!expectText("type \"veef naaus\" with the caret bouncing after each key", app, "về nấu"))
            return 1;
    }
    // A caret report one step back, late after a key, is still the app settling.
    {
        FakeApp app(testInstance, engine, entry);
        app.stepBackLateAfterKeys();
        app.type("vieetj nhieeuf");
        if (!expectText("type \"vieetj nhieeuf\" with a late caret step back after each key", app, "việt nhiều"))
            return 1;
    }
    // The same when the letter itself shows late, and the step back stays until the next key.
    {
        FakeApp app(testInstance, engine, entry);
        app.stepBackAfterSlowLetters();
        app.type("vieetj nhieeuf");
        if (!expectText("type \"vieetj nhieeuf\" with slow letters and a caret step back that stays", app, "việt nhiều"))
            return 1;
    }
    // A step back that stays is not a click before a word of one letter.
    {
        FakeApp app(testInstance, engine, entry, "staleCaretApp");
        app.stepBackAndStayAfterKeys();
        app.type("a ddi tee");
        if (!expectText("type \"a ddi tee\" with a caret step back that stays", app, "a đi tê"))
            return 1;
    }
    // Those resets must not end a word typed as is after a '/'.
    {
        FakeApp app(testInstance, engine, entry);
        app.resetAfterPassedKeys();
        app.type("/cost cd /usr/share ");
        if (!expectText("type \"/cost cd /usr/share \" with a reset after each key the app gets", app, "/cost cd /usr/share "))
            return 1;
    }
    return 0;
}
