// SPDX-License-Identifier: GPL-3.0-or-later
//
// A field can ask for no automatic capitals, as the abbreviation box in the settings window does.
#include "ngosen-engine.h"
#include "test-input-context.h"

#include <iostream>
#include <memory>
#include <string>

namespace {

    std::string typedAtStart(fcitx::Instance& instance, fcitx::NgoSenEngine& engine, const char* frontend, fcitx::CapabilityFlags hint) {
        auto context = std::make_unique<TestInputContext>(&instance, "gedit", frontend);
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
    config.setValueByPath("CapitalizeStartOfText", "True");
    engine.setConfig(config);

    struct Case {
        const char*            name;
        const char*            frontend;
        fcitx::CapabilityFlags hint;
        const char*            want;
    };
    int                          failures  = 0;
    const fcitx::CapabilityFlags lowercase = fcitx::CapabilityFlag::Lowercase;
    const Case                   cases[]   = {
        {"no hint", "dbus", fcitx::CapabilityFlags{}, "Kg"},
        {"no automatic capitals", "dbus", fcitx::CapabilityFlag::NoAutoUpperCase, "kg"},
        {"an email address", "wayland_v2", fcitx::CapabilityFlag::Email, "kg"},
        {"lower case without spell checking", "dbus", lowercase | fcitx::CapabilityFlag::NoSpellCheck, "kg"},
        {"a Qt WebEngine text box", "dbus", lowercase, "Kg"},
        {"lower case over Wayland", "wayland_v2", lowercase, "kg"},
        {"lower case through GNOME Shell", "ibus", lowercase, "kg"},
        {"a Qt WebEngine text box over Wayland", "wayland_v2", lowercase | fcitx::CapabilityFlag::UppercaseWords, "Kg"},
        {"a Qt WebEngine text box through GNOME Shell", "ibus", lowercase | fcitx::CapabilityFlag::UppwercaseSentences, "Kg"},
    };
    for (const Case& c : cases) {
        const std::string got = typedAtStart(testInstance.instance, engine, c.frontend, c.hint);
        if (got != c.want) {
            std::cerr << "FAIL: " << c.name << "\n  got: " << got << '\n';
            ++failures;
        }
    }
    if (failures == 0)
        std::cout << "no_auto_capital: all passed\n";
    return failures == 0 ? 0 : 1;
}
