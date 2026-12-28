// SPDX-License-Identifier: GPL-3.0-or-later
//
// A field that reports no text cannot tell that the cursor moved, so a word erased back to there (#1628) is
// changed only while nothing hints at that.
#include "ngosen-engine.h"
#include "ngosen-monitor.h"
#include "test-input-context.h"

#include "core/ngosen-clock.h"

#include <cstdlib>
#include <functional>
#include <iostream>
#include <memory>
#include <string>

namespace {

    // Types "ban b", erases back to "ban", lets something happen, then types "f". Returns whether the word was changed.
    bool changesWord(fcitx::Instance& instance, fcitx::NgoSenEngine& engine, const std::function<void(fcitx::InputContext*, uint64_t beforeLastKey)>& happens) {
        TestInputContext              context(&instance, "code", "dbus");
        const fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");
        context.setCapabilityFlags(fcitx::CapabilityFlag::KeyEventOrderFix);
        context.focusIn();
        fcitx::InputContextEvent focus(&context, fcitx::EventType::InputContextFocusIn);
        engine.activate(entry, focus);
        uint64_t   beforeLastKey = 0;
        const auto press         = [&](fcitx::KeySym sym) {
            beforeLastKey = ngosen::monotonicUs();
            fcitx::KeyEvent key(&context, fcitx::Key(sym), false);
            engine.keyEvent(entry, key);
            return key.accepted();
        };
        for (const auto sym : {FcitxKey_b, FcitxKey_a, FcitxKey_n, FcitxKey_space, FcitxKey_b, FcitxKey_BackSpace, FcitxKey_BackSpace})
            press(sym);
        happens(&context, beforeLastKey);
        const bool               changed = press(FcitxKey_f);
        fcitx::InputContextEvent left(&context, fcitx::EventType::InputContextFocusOut);
        engine.deactivate(entry, left);
        return changed;
    }

} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-recent-text-forgotten");
    unsetenv("WAYLAND_DISPLAY");
    unsetenv("XDG_SESSION_TYPE");
    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    fcitx::RawConfig    config;
    config.setValueByPath("Mode", "Sen");
    config.setValueByPath("VietnameseOn", "True");
    config.setValueByPath("InputMethod", "Telex");
    engine.setConfig(config);

    int        failures = 0;
    const auto check    = [&failures](bool ok, const char* what) {
        if (!ok) {
            std::cerr << "FAIL: " << what << '\n';
            ++failures;
        }
    };
    const auto nothing = [](fcitx::InputContext*, uint64_t) {};
    x11_clicks_watched.store(true);
    check(changesWord(testInstance.instance, engine, nothing), "the word erased back to is changed");
    const auto appResets = [&engine](fcitx::InputContext* context, uint64_t) {
        fcitx::InputContextEvent reset(context, fcitx::EventType::InputContextReset);
        engine.reset(fcitx::InputMethodEntry("ngosen", "Ngó Sen", "vi", "ngosen"), reset);
    };
    check(!changesWord(testInstance.instance, engine, appResets), "an app's reset forgets the word");
    const auto lateClick = [&engine](fcitx::InputContext*, uint64_t beforeLastKey) { engine.shellPointerPressed(beforeLastKey); };
    check(!changesWord(testInstance.instance, engine, lateClick), "a click told after a later key forgets the word");
    x11_clicks_watched.store(false);
    check(!changesWord(testInstance.instance, engine, nothing), "the word is not remembered where clicks go unseen");
    return failures == 0 ? 0 : 1;
}
