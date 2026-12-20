// SPDX-License-Identifier: GPL-3.0-or-later
/**
 * @file messenger-defaults.cpp
 * @brief Headless test: a fresh install enables the Messenger fixes without editing ngosen.conf.
 */

#include "ngosen-engine.h"
#include "test-input-context.h"

#include <functional>
#include <iostream>
#include <string>

namespace {

    int  failures = 0;

    void check(const std::string& step, bool ok) {
        if (!ok) {
            std::cerr << "FAIL: " << step << '\n';
            ++failures;
        }
    }

} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-messenger-defaults");

    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    const auto&         config = engine.config();

    check("waiting for the app's report is on", engine.options().waitSurroundingEvent);
    check("typing over the selection in Messenger is on", engine.options().messengerSelectOvertype);

    // The config window lists what the description holds.
    fcitx::RawConfig description;
    config.dumpDescription(description);
    std::string                                  names;
    std::function<void(const fcitx::RawConfig&)> collect = [&](const fcitx::RawConfig& node) {
        for (const auto& name : node.subItems()) {
            names += name + '\n';
            collect(*node.get(name));
        }
    };
    collect(description);
    check("AutoNonVnRestore shows in the config window", names.find("AutoNonVnRestore\n") != std::string::npos);
    check("Spell Check and its tray entry are gone from the config window", names.find("SpellCheck\n") == std::string::npos);

    return failures == 0 ? 0 : 1;
}
