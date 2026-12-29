// SPDX-License-Identifier: GPL-3.0-or-later
//
// A field that reports no text cannot tell that the cursor moved, so a word erased back to there (#1628) is
// changed only while nothing hints at that.
#include "ngosen-engine.h"
#include "ngosen-monitor.h"
#include "test-input-context.h"

#include <cstdlib>
#include <functional>
#include <fcitx/focusgroup.h>

#include <iostream>
#include <memory>
#include <string>

namespace {

    struct App {
        std::string        program  = "code";
        std::string        frontend = "dbus";
        fcitx::FocusGroup* group    = nullptr;
        // Whether something happens before the "b" is erased, rather than after.
        bool midWord = false;
    };

    // Types "ban b", erases back to "ban", lets something happen, then types "f". Returns whether the word was changed.
    bool changesWord(fcitx::Instance& instance, fcitx::NgoSenEngine& engine, const std::function<void(fcitx::InputContext*)>& happens, const App& app) {
        TestInputContext              context(&instance, app.program, app.frontend);
        const fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");
        context.setFocusGroup(app.group);
        context.setCapabilityFlags(fcitx::CapabilityFlag::KeyEventOrderFix);
        context.focusIn();
        fcitx::InputContextEvent focus(&context, fcitx::EventType::InputContextFocusIn);
        engine.activate(entry, focus);
        const auto press = [&](fcitx::KeySym sym) {
            fcitx::KeyEvent key(&context, fcitx::Key(sym), false);
            engine.keyEvent(entry, key);
            return key.accepted();
        };
        for (const auto sym : {FcitxKey_b, FcitxKey_a, FcitxKey_n, FcitxKey_space, FcitxKey_b})
            press(sym);
        if (app.midWord)
            happens(&context);
        press(FcitxKey_BackSpace);
        press(FcitxKey_BackSpace);
        if (!app.midWord)
            happens(&context);
        const bool               changed = press(FcitxKey_f);
        fcitx::InputContextEvent left(&context, fcitx::EventType::InputContextFocusOut);
        engine.deactivate(entry, left);
        return changed;
    }

} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-recent-text-forgotten");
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
    const auto nothing = [](fcitx::InputContext*) {};
    x11_clicks_watched.store(true);
    auto&             contexts = testInstance.instance.inputContextManager();
    fcitx::FocusGroup x11("x11:", contexts);
    fcitx::FocusGroup otherX11("x11::1", contexts);
    fcitx::FocusGroup wayland("wayland:", contexts);
    check(changesWord(testInstance.instance, engine, nothing, {.group = &x11}), "the word erased back to is changed");
    const auto appResets = [&engine](fcitx::InputContext* context) {
        fcitx::InputContextEvent reset(context, fcitx::EventType::InputContextReset);
        engine.reset(fcitx::InputMethodEntry("ngosen", "Ngó Sen", "vi", "ngosen"), reset);
    };
    check(!changesWord(testInstance.instance, engine, appResets, {.group = &x11}), "an app's reset forgets the word");
    check(!changesWord(testInstance.instance, engine, nothing, {.group = &wayland}), "the word is not remembered in a Wayland window, where clicks go unseen");
    check(!changesWord(testInstance.instance, engine, nothing, {.group = &otherX11}), "the word is not remembered on an X server nobody watches");
    // GNOME Shell resets a field when its window is clicked or touched, before the next key.
    for (const std::string program : {"gnome-shell", "code"}) {
        const bool relayed = program == "gnome-shell";
        check(changesWord(testInstance.instance, engine, nothing, {.program = program, .frontend = "ibus", .group = &wayland}) == relayed,
              "only an app GNOME Shell relays has its word remembered without the extension");
        for (const bool midWord : {false, true})
            check(!changesWord(testInstance.instance, engine, appResets, {.program = program, .frontend = "ibus", .group = &wayland, .midWord = midWord}),
                  "a reset GNOME Shell passes on forgets the word");
    }
    x11_clicks_watched.store(false);
    check(!changesWord(testInstance.instance, engine, nothing, {.group = &x11}), "the word is not remembered when the watcher does not run");
    return failures == 0 ? 0 : 1;
}
