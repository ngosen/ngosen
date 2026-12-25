// SPDX-License-Identifier: GPL-3.0-or-later
//
// ToggleVietnamese is what a desktop shortcut runs: it switches like the toggle key, also when no field
// is focused, and neither the shortcut's own modifiers coming up nor its key repeating while held may
// switch a second time.
#include "ngosen-clock.h"
#include "ngosen-dbus-object.h"
#include "ngosen-engine.h"
#include "ngosen-utils.h"
#include "test-input-context.h"

#include <fcitx/candidatelist.h>

#include <iostream>
#include <memory>
#include <string>

namespace {

    int  failures = 0;

    void check(bool ok, const std::string& what, const std::string& actual) {
        if (!ok) {
            std::cerr << "FAIL: " << what << "\n  got: " << actual << '\n';
            ++failures;
        }
    }

    std::string modeName(ngosen::Mode mode) {
        switch (mode) {
            case ngosen::Mode::Off: return "Off";
            case ngosen::Mode::Sen: return "Sen";
            case ngosen::Mode::Preedit: return "Preedit";
        }
        return "?";
    }

    struct Keys {
        fcitx::NgoSenEngine&           engine;
        const fcitx::InputMethodEntry& entry;

        void                           send(TestInputContext& context, fcitx::Key key, bool release) {
            fcitx::KeyEvent event(&context, key, release);
            engine.keyEvent(entry, event);
        }

        void tap(TestInputContext& context, const char* key) {
            send(context, fcitx::Key(key), false);
            send(context, fcitx::Key(key), true);
        }

        // One field has focus at a time, as on a desktop.
        TestInputContext* focused = nullptr;

        void              focus(TestInputContext& context) {
            if (focused != nullptr && focused != &context)
                leave(*focused);
            focused = &context;
            context.focusIn();
            fcitx::InputContextEvent event(&context, fcitx::EventType::InputContextFocusIn);
            engine.activate(entry, event);
        }

        void leave(TestInputContext& context) {
            fcitx::InputContextEvent event(&context, fcitx::EventType::InputContextFocusOut);
            engine.deactivate(entry, event);
            context.focusOut();
            focused = nullptr;
        }
    };

    bool menuOpen(TestInputContext& context) {
        auto list = context.inputPanel().candidateList();
        return list && list->size() > 1;
    }

    std::string onOff(bool on) {
        return on ? "Vietnamese" : "English";
    }

} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-dbus-toggle-vietnamese");
    TestInstance            testInstance;
    fcitx::NgoSenEngine     engine(&testInstance.instance);
    fcitx::NgoSenDBusObject object(&engine);
    fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");
    Keys                    keys{engine, entry};
    // A press of its own, not the shortcut repeating while held.
    ngosen::fakeClockUs = ngosen::monotonicUs();
    auto press          = [&object] {
        ngosen::sleepUs(1000000);
        return object.toggleVietnamese();
    };
    // GNOME and Xfce run the command again and again while the shortcut is held.
    auto hold = [&object, &press] {
        std::string answers = onOff(press());
        ngosen::sleepUs(500000);
        for (int i = 0; i < 31; ++i) {
            const std::string answer = onOff(object.toggleVietnamese());
            if (answer != answers)
                answers += ", " + answer;
            ngosen::sleepUs(33000);
        }
        return answers;
    };

    auto gedit = std::make_unique<TestInputContext>(&testInstance.instance, "gedit");
    auto kate  = std::make_unique<TestInputContext>(&testInstance.instance, "kate");
    keys.focus(*gedit);
    check(realMode.load() == ngosen::Mode::Sen, "a new install starts in Vietnamese", modeName(realMode.load()));

    bool on = press();
    check(!on && realMode.load() == ngosen::Mode::Off, "the shortcut switches the focused app to English", onOff(on) + ", " + modeName(realMode.load()));
    // Keys typed after this go out raw, and the typing log has to tell that from a field Ngó Sen gave up on.
    check(engine.recorder().dump().find("\ttoggle\tEnglish in gedit") != std::string::npos, "the typing log notes the switch", engine.recorder().dump());
    keys.focus(*kate);
    check(realMode.load() == ngosen::Mode::Off, "another app follows the shortcut", modeName(realMode.load()));

    // A shortcut sharing the toggle key's modifiers, such as Ctrl+Shift+V: their release is not a second switch.
    const fcitx::KeyStates ctrl{fcitx::KeyState::Ctrl};
    const fcitx::KeyStates both{fcitx::KeyState::Ctrl, fcitx::KeyState::Shift};
    keys.send(*kate, fcitx::Key(FcitxKey_Control_L), false);
    keys.send(*kate, fcitx::Key(FcitxKey_Shift_L, ctrl), false);
    on = press();
    keys.send(*kate, fcitx::Key(FcitxKey_Shift_L, both), true);
    keys.send(*kate, fcitx::Key(FcitxKey_Control_L, ctrl), true);
    check(on && realMode.load() == ngosen::Mode::Sen, "the shortcut's modifiers coming up do not switch back", onOff(on) + ", " + modeName(realMode.load()));

    // Nor after a call that counted as the shortcut repeating.
    keys.send(*kate, fcitx::Key(FcitxKey_Control_L), false);
    keys.send(*kate, fcitx::Key(FcitxKey_Shift_L, ctrl), false);
    object.toggleVietnamese();
    keys.send(*kate, fcitx::Key(FcitxKey_Shift_L, both), true);
    keys.send(*kate, fcitx::Key(FcitxKey_Control_L, ctrl), true);
    check(realMode.load() == ngosen::Mode::Sen, "modifiers coming up after a repeat do not switch", modeName(realMode.load()));

    // With no field focused, as on the desktop, the shortcut switches what apps start in.
    keys.leave(*kate);
    on = press();
    check(!on, "with no field the shortcut switches to English", onOff(on));
    check(engine.recorder().dump().find("\ttoggle\tEnglish with no field focused") != std::string::npos, "the typing log notes a switch with no field", engine.recorder().dump());
    keys.focus(*gedit);
    check(realMode.load() == ngosen::Mode::Off, "an app focused later is in English", modeName(realMode.load()));
    keys.leave(*gedit);
    on = press();
    check(on, "with no field the shortcut switches back", onOff(on));
    keys.focus(*gedit);
    check(realMode.load() == ngosen::Mode::Sen, "an app focused later is in Vietnamese", modeName(realMode.load()));

    // A field gone without a focus out leaves no focused field behind.
    auto popup = std::make_unique<TestInputContext>(&testInstance.instance, "popup");
    keys.focus(*popup);
    popup.reset();
    keys.focused     = nullptr;
    int  trayUpdates = 0;
    auto watcher     = testInstance.instance.watchEvent(fcitx::EventType::InputContextUpdateUI, fcitx::EventWatcherPhase::PreInputMethod, [&trayUpdates](fcitx::Event& event) {
        if (static_cast<fcitx::InputContextUpdateUIEvent&>(event).component() == fcitx::UserInterfaceComponent::StatusArea)
            ++trayUpdates;
    });
    on               = press();
    watcher.reset();
    check(!on, "the shortcut works after the focused field is destroyed", onOff(on));
    // The tray draws from a field; the one it last drew from is gone, but other fields are open.
    check(trayUpdates > 0, "the tray icon follows the shortcut with no recent field", std::to_string(trayUpdates) + " updates");
    on = press();

    // An app the menu keeps in English opens the menu, as the toggle key does there.
    keys.focus(*gedit);
    keys.tap(*gedit, "grave");
    keys.tap(*gedit, "e");
    on = press();
    check(!on && menuOpen(*gedit), "the shortcut opens the menu in an app set to OFF", onOff(on));
    keys.tap(*gedit, "Escape");
    keys.focus(*kate);
    check(realMode.load() == ngosen::Mode::Sen, "the other apps stay in Vietnamese", modeName(realMode.load()));

    // Each app keeping its switch: the shortcut switches the focused app only.
    fcitx::RawConfig eachApp;
    eachApp.setValueByPath("ToggleScope", "Each app");
    engine.setConfig(eachApp);
    on = press();
    check(!on, "with each app, the shortcut switches kate", onOff(on));
    auto mail = std::make_unique<TestInputContext>(&testInstance.instance, "mail");
    keys.focus(*mail);
    keys.focus(*kate);
    check(realMode.load() == ngosen::Mode::Off, "kate keeps English", modeName(realMode.load()));

    std::string held = hold();
    check(held == "Vietnamese" && realMode.load() == ngosen::Mode::Sen, "a held shortcut switches once", held + ", " + modeName(realMode.load()));
    keys.leave(*kate);
    const std::string wanted = onOff(!*engine.config().vietnameseOn);
    held                     = hold();
    check(held == wanted, "a held shortcut switches once with no field", held);
    on = press();
    check(onOff(on) != wanted, "a new press after holding switches again", onOff(on));

    if (failures > 0) {
        std::cerr << failures << " check(s) failed\n";
        return 1;
    }
    std::cout << "dbus_toggle_vietnamese: all checks passed\n";
    return 0;
}
