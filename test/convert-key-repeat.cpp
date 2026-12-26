// SPDX-License-Identifier: GPL-3.0-or-later
#include "ngosen-engine.h"
#include "test-input-context.h"

#include <iostream>
#include <memory>
#include <string>

// The convert key asks before it converts a selection that may be longer than reported. Holding the key
// down must not answer that; pressing it again does.
int main() {
    configureTestPaths("fcitx5-ngosen-convert-key-repeat");
    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    fcitx::RawConfig    config;
    config.setValueByPath("VietnameseOn", "True");
    config.setValueByPath("ConvertFrom", "TCVN3 (ABC)");
    config.setValueByPath("ConvertTo", "Unicode");
    config.setValueByPath("ConvertKey/0", "Control+Alt+J");
    engine.setConfig(config);

    // No clipboard addon runs here, so fcitx5 holds no primary selection, as after a long one.
    auto context = std::make_unique<TestInputContext>(&testInstance.instance, "chromium", "wayland");
    context->setCapabilityFlags(fcitx::CapabilityFlag::SurroundingText);
    context->focusIn();
    fcitx::InputMethodEntry  entry("ngosen", "Ngó Sen", "vi", "ngosen");
    fcitx::InputContextEvent focus(context.get(), fcitx::EventType::InputContextFocusIn);
    engine.activate(entry, focus);
    context->surroundingText().setText("a TiÕng b", 7, 2);
    context->updateSurroundingText();

    int        failures = 0;
    const auto release  = [&]() {
        fcitx::KeyEvent event(context.get(), fcitx::Key(FcitxKey_j, fcitx::KeyStates{fcitx::KeyState::Ctrl, fcitx::KeyState::Alt}), true);
        engine.keyEvent(entry, event);
    };
    const auto press = [&](bool repeat, size_t commits, const std::string& what) {
        fcitx::KeyStates states{fcitx::KeyState::Ctrl, fcitx::KeyState::Alt};
        if (repeat)
            states |= fcitx::KeyState::Repeat;
        fcitx::KeyEvent event(context.get(), fcitx::Key(FcitxKey_j, states), false);
        engine.keyEvent(entry, event);
        if (event.accepted() && context->commits().size() == commits && context->deletes().size() == commits)
            return;
        std::cerr << "FAIL: " << what << ": accepted " << event.accepted() << ", commits " << context->commits().size() << ", deletes " << context->deletes().size() << '\n';
        ++failures;
    };
    press(false, 0, "the first press only asks");
    for (int i = 0; i < 3; ++i)
        press(true, 0, "a repeat does not confirm");
    // GNOME Shell does not mark repeats; they come without a release in between.
    press(false, 0, "an unmarked repeat does not confirm");
    release();
    press(false, 1, "the second press converts");
    press(true, 1, "a repeat after it does nothing");
    return failures == 0 ? 0 : 1;
}
