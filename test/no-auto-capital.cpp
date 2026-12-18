// SPDX-License-Identifier: GPL-3.0-or-later
//
// A field can ask for no automatic capitals, as the abbreviation box in the settings window does.
#include "ngosen-engine.h"
#include "test-input-context.h"

#include <iostream>
#include <memory>
#include <string>

namespace {

    std::string typedAtStart(fcitx::Instance& instance, fcitx::NgoSenEngine& engine, fcitx::CapabilityFlags hint) {
        auto context = std::make_unique<TestInputContext>(&instance, "gedit");
        context->setCapabilityFlags(fcitx::CapabilityFlags{fcitx::CapabilityFlag::Preedit, fcitx::CapabilityFlag::SurroundingText} | hint);
        context->surroundingText().setText("", 0, 0);
        context->focusIn();
        fcitx::InputMethodEntry  entry("ngosen", "Ngó Sen", "vi", "ngosen");
        fcitx::InputContextEvent focus(context.get(), fcitx::EventType::InputContextFocusIn);
        engine.activate(entry, focus);
        for (const fcitx::KeySym sym : {FcitxKey_k, FcitxKey_g}) {
            fcitx::KeyEvent down(context.get(), fcitx::Key(sym), false);
            engine.keyEvent(entry, down);
        }
        const std::string        shown = context->inputPanel().clientPreedit().toString();
        fcitx::InputContextEvent left(context.get(), fcitx::EventType::InputContextFocusOut);
        engine.deactivate(entry, left);
        return shown;
    }

} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-no-auto-capital");
    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    fcitx::RawConfig    config;
    config.setValueByPath("Mode", "Preedit");
    config.setValueByPath("VietnameseOn", "True");
    config.setValueByPath("InputMethod", "Telex");
    config.setValueByPath("AutoCapitalizeAfterPunctuation", "True");
    engine.setConfig(config);

    struct Case {
        const char*            name;
        fcitx::CapabilityFlags hint;
        const char*            want;
    };
    int failures = 0;
    for (const Case& c :
         {Case{"no hint", {}, "Kg"}, Case{"no automatic capitals", fcitx::CapabilityFlag::NoAutoUpperCase, "kg"}, Case{"lower case", fcitx::CapabilityFlag::Lowercase, "kg"}}) {
        const std::string got = typedAtStart(testInstance.instance, engine, c.hint);
        if (got != c.want) {
            std::cerr << "FAIL: " << c.name << "\n  got: " << got << '\n';
            ++failures;
        }
    }
    if (failures == 0)
        std::cout << "no_auto_capital: all passed\n";
    return failures == 0 ? 0 : 1;
}
