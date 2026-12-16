// SPDX-License-Identifier: GPL-3.0-or-later
//
// On the Wayland frontends ("wayland" is input-method-v1 as in KWin, "wayland_v2" is v2 as in Sway and
// Hyprland) a field that has reported its word has the replacement deleted through its surrounding text.
// Before it reports any text, the backspaces go through forwardKey instead of real key presses, and the
// commit still waits until the app reports the deletion done.
#include "ngosen-engine.h"
#include "ngosen-utils.h"
#include "key-sender-probe.h"
#include "test-input-context.h"

#include <cstddef>
#include <cstdlib>
#include <iostream>
#include <memory>
#include <string>
#include <vector>

namespace {

    void reportFailure(const std::string& step, const std::string& expected, const std::string& actual) {
        std::cerr << "Step: " << step << "\nExpected: " << expected << "\nActual: " << actual << '\n';
    }

    std::string joinCommits(const TestInputContext& context) {
        std::string out;
        for (const auto& commit : context.commits())
            out += "['" + commit + "']";
        return out.empty() ? "(none)" : out;
    }

    void setSnapshot(TestInputContext& context, const std::string& text, unsigned int cursor) {
        context.surroundingText().setText(text, cursor, cursor);
        context.updateSurroundingText();
    }

    bool type(fcitx::NgoSenEngine& engine, const fcitx::InputMethodEntry& entry, TestInputContext& context, fcitx::KeySym symbol, bool accepted) {
        fcitx::KeyEvent event(&context, fcitx::Key(symbol), false);
        engine.keyEvent(entry, event);
        if (event.accepted() != accepted) {
            reportFailure("process key " + std::to_string(symbol), "accepted=" + std::to_string(accepted), "accepted=" + std::to_string(event.accepted()));
            return false;
        }
        return true;
    }

    std::string describeForwarded(const TestInputContext& context) {
        std::string out;
        for (const auto& event : context.forwarded())
            out += "[" + event.key().toString() + (event.isRelease() ? " up" : " down") + "]";
        return out.empty() ? "(none)" : out;
    }

    // Types "tie" into a field; one that does not report its words keeps showing only line breaks.
    std::unique_ptr<TestInputContext> typeTie(fcitx::NgoSenEngine& engine, const fcitx::InputMethodEntry& entry, TestInstance& testInstance, const std::string& frontend,
                                              bool reportsWord) {
        auto context = std::make_unique<TestInputContext>(&testInstance.instance, "test", frontend);
        context->setCapabilityFlags(fcitx::CapabilityFlag::SurroundingText);
        context->focusIn();
        fcitx::InputContextEvent focus(context.get(), fcitx::EventType::InputContextFocusIn);
        engine.activate(entry, focus);

        setSnapshot(*context, "\n\n", 0);
        const std::string word = "tie";
        for (size_t i = 0; i < word.size(); ++i) {
            if (!type(engine, entry, *context, static_cast<fcitx::KeySym>(word[i]), false))
                return nullptr;
            if (reportsWord)
                setSnapshot(*context, word.substr(0, i + 1) + "\n\n", static_cast<unsigned int>(i + 1));
        }
        return context;
    }

    bool replacesThroughSurrounding(fcitx::NgoSenEngine& engine, const fcitx::InputMethodEntry& entry, TestInstance& testInstance, const std::string& frontend) {
        auto context = typeTie(engine, entry, testInstance, frontend, true);
        if (!context || !type(engine, entry, *context, FcitxKey_e, true))
            return false;
        // The field looks like a Messenger composer, whose first word is committed after a wait.
        pumpEventLoop(testInstance.instance, 100);
        const bool deleted = context->deletes() == std::vector<std::pair<int, unsigned int>>{{-1, 1}};
        if (!deleted || !context->forwarded().empty() || context->commits() != std::vector<std::string>{"ê"}) {
            reportFailure(frontend + ": e -> ê through the surrounding text", "deletes=1 forwarded=(none) commits=['ê']",
                          "deletes=" + std::to_string(context->deletes().size()) + " forwarded=" + describeForwarded(*context) + " commits=" + joinCommits(*context));
            return false;
        }
        return true;
    }

    bool replacesThroughForward(fcitx::NgoSenEngine& engine, const fcitx::InputMethodEntry& entry, TestInstance& testInstance, const std::string& frontend) {
        auto context = typeTie(engine, entry, testInstance, frontend, false);
        if (!context)
            return false;

        // Telex "e" again: e -> ê deletes one character.
        if (!type(engine, entry, *context, FcitxKey_e, true))
            return false;
        // wayland_v2 gets a release first, for an app that still has the key down.
        const size_t first     = frontend == "wayland_v2" ? 1 : 0;
        const auto&  forwarded = context->forwarded();
        const auto   isTap     = [&](size_t i, bool release) { return forwarded[i].key().sym() == FcitxKey_BackSpace && forwarded[i].isRelease() == release; };
        if (forwarded.size() != first + 2 || (first == 1 && !isTap(0, true)) || !isTap(first, false) || !isTap(first + 1, true)) {
            reportFailure(frontend + ": forward the backspace for e -> ê", first == 1 ? "[BackSpace up][BackSpace down][BackSpace up]" : "[BackSpace down][BackSpace up]",
                          describeForwarded(*context));
            return false;
        }

        // The app has not reported the deletion yet, so nothing may be committed.
        pumpEventLoop(testInstance.instance, 3);
        if (!context->commits().empty()) {
            reportFailure(frontend + ": no commit before the app reports the deletion", "commits=(none)", "commits=" + joinCommits(*context));
            return false;
        }

        setSnapshot(*context, "ti\n\n", 2);
        pumpEventLoop(testInstance.instance, 120);
        if (context->commits() != std::vector<std::string>{"ê"}) {
            reportFailure(frontend + ": commit once the app reports the deletion", "commits=['ê']", "commits=" + joinCommits(*context));
            return false;
        }
        return true;
    }

} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-wayland-forward-backspaces");
    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    fcitx::RawConfig    config;
    config.setValueByPath("Mode", "Sen");
    config.setValueByPath("VietnameseOn", "True");
    config.setValueByPath("InputMethod", "Telex");
    // Typed text starts each field, which a new install would capitalize.
    config.setValueByPath("AutoCapitalizeAfterPunctuation", "False");
    config.setValueByPath("WaitSurroundingEvent", "True");
    // Left at its default on purpose: the "\n\n" snapshot below looks like a Facebook composer, whose
    // Shift+Left overtype needs real key presses and must not run on these frontends.
    config.setValueByPath("MessengerSelectOvertype", "True");
    engine.setConfig(config);

    KeySenderProbe          keys;
    fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");
    for (const char* frontend : {"wayland", "wayland_v2"}) {
        if (!replacesThroughSurrounding(engine, entry, testInstance, frontend) || !replacesThroughForward(engine, entry, testInstance, frontend))
            return 1;
    }

    if (const int requests = keys.requests(); requests != 0) {
        reportFailure("no real key press", "0", std::to_string(requests));
        return 1;
    }
    return 0;
}
