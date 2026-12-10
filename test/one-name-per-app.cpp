// SPDX-License-Identifier: GPL-3.0-or-later
/**
 * @file one-name-per-app.cpp
 * @brief Headless test: an app reaching fcitx5 through IBus ("gtk3-im:org.mozilla.firefox") and by D-Bus
 *        ("org.mozilla.firefox") keeps one set of per-app rules, including rules saved under the IBus name.
 */

#include "ngosen-engine.h"
#include "test-input-context.h"

#include <filesystem>
#include <fstream>
#include <iostream>
#include <memory>
#include <string>

namespace {

    int  failures = 0;

    void check(const std::string& step, bool ok, const std::string& actual) {
        if (!ok) {
            std::cerr << "FAIL: " << step << "\n  got: " << actual << '\n';
            ++failures;
        }
    }

} // namespace

int main() {
    const char* testName = "fcitx5-ngosen-one-name-per-app";
    configureTestPaths(testName);
    // Saved by an earlier version, under the name IBus gives the client; read when the engine starts.
    const auto rulesFile = std::filesystem::temp_directory_path() / testName / "config/fcitx5/conf/ngosen-app-rules.conf";
    std::ofstream(rulesFile, std::ios::trunc) << "gtk3-im:org.mozilla.firefox=0\ngtk3-im:editor.desktop=0\neditor=5\n";

    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    fcitx::RawConfig    config;
    config.setValueByPath("Mode", "Sen");
    config.setValueByPath("VietnameseOn", "True");
    config.setValueByPath("InputMethod", "Telex");
    engine.setConfig(config);

    TestInputContext  viaIbus(&testInstance.instance, "gtk3-im:org.mozilla.firefox", "ibus");
    TestInputContext  viaDbus(&testInstance.instance, "org.mozilla.firefox", "dbus");
    const std::string ibusName = engine.getProgramName(&viaIbus);
    check("an IBus client is named by its program", ibusName == "org.mozilla.firefox", ibusName);
    const std::string dbusName = engine.getProgramName(&viaDbus);
    check("a D-Bus client keeps its name", dbusName == "org.mozilla.firefox", dbusName);
    const bool off = engine.modeFor("org.mozilla.firefox") == fcitx::NgoSenMode::Off;
    check("a rule saved under the IBus name still applies", off, off ? "Off" : "not Off");
    const bool desktopOff = engine.modeFor("editor.desktop") == fcitx::NgoSenMode::Off;
    check("a .desktop rule saved under the IBus name beats the bare name", desktopOff, desktopOff ? "Off" : "not Off");

    if (failures == 0)
        std::cout << "PASS\n";
    return failures == 0 ? 0 : 1;
}
