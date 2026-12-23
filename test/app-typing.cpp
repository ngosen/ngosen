// SPDX-License-Identifier: GPL-3.0-or-later
//
// An app's own input method and charset are read at start, reach open windows as soon as the settings
// window saves them, and are named in the tray menu.
#include "ngosen-engine.h"
#include "test-input-context.h"

#include <fcitx/action.h>
#include <fcitx/userinterfacemanager.h>

#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>
#include <utility>
#include <vector>

namespace {

    int  failures = 0;

    void expect(const std::string& what, const std::string& actual, const std::string& expected) {
        if (actual != expected) {
            std::cerr << "FAIL: " << what << ": expected " << expected << ", got " << actual << '\n';
            ++failures;
        }
    }

    const fcitx::InputMethodEntry& entry() {
        static const fcitx::InputMethodEntry ngosen("ngosen", "Ngó Sen", "vi", "ngosen");
        return ngosen;
    }

    void focus(fcitx::NgoSenEngine& engine, TestInputContext& context) {
        context.focusIn();
        fcitx::InputContextEvent event(&context, fcitx::EventType::InputContextFocusIn);
        engine.activate(entry(), event);
    }

    fcitx::RawConfig table(const std::vector<std::pair<std::string, std::string>>& rows) {
        fcitx::RawConfig config;
        config.get("Apps", true);
        for (size_t i = 0; i < rows.size(); ++i) {
            config.setValueByPath("Apps/" + std::to_string(i) + "/App", rows[i].first);
            config.setValueByPath("Apps/" + std::to_string(i) + "/Value", rows[i].second);
        }
        return config;
    }

    std::string saved(const std::filesystem::path& file) {
        std::ifstream in(file);
        return {std::istreambuf_iterator<char>(in), {}};
    }

} // namespace

int main() {
    const char* testName = "fcitx5-ngosen-app-typing";
    configureTestPaths(testName);
    const auto confDir = std::filesystem::temp_directory_path() / testName / "config/fcitx5/conf";
    std::filesystem::create_directories(confDir);
    std::ofstream(confDir / "ngosen.conf", std::ios::trunc) << "Mode=Sen\nVietnameseOn=True\nInputMethod=Telex\n";
    std::ofstream(confDir / "ngosen-input-method-apps.conf", std::ios::trunc) << "[Apps]\n[Apps/0]\nApp=kate\nValue=VNI\n";
    std::filesystem::remove(confDir / "ngosen-charset-apps.conf");

    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    auto&               ui      = testInstance.instance.userInterfaceManager();
    auto*               method  = ui.lookupAction("ngosen-input-method");
    auto*               charset = ui.lookupAction("ngosen-charset");

    TestInputContext    kate(&testInstance.instance, "org.kde.kate.desktop");
    TestInputContext    plainKate(&testInstance.instance, "kate");
    TestInputContext    gedit(&testInstance.instance, "gedit");

    focus(engine, plainKate);
    expect("kate has its own input method from the file", engine.subMode(entry(), plainKate), "VNI");
    expect("the menu names it", method->shortText(&plainKate), "Input Method (Telex, VNI in this app)");
    focus(engine, gedit);
    expect("gedit follows the settings", engine.subMode(entry(), gedit), "Telex");
    expect("the menu names the settings alone", method->shortText(&gedit), "Input Method (Telex)");

    engine.setSubConfig("input_method_apps", table({{"gedit", "VNI"}, {"org.kde.kate", "no such method"}}));
    expect("a saved change reaches the focused app", method->shortText(&gedit), "Input Method (Telex, VNI in this app)");
    expect("an app taken off the table follows the settings", engine.subMode(entry(), plainKate), "Telex");
    expect("an unknown input method follows the settings", engine.subMode(entry(), kate), "Telex");
    engine.setSubConfig("charset_apps", table({{"gedit", "TCVN3 (ABC)"}}));
    expect("the menu names the app's charset", charset->shortText(&gedit), "Charset (Unicode, TCVN3 (ABC) in this app)");
    engine.setConfig(fcitx::RawConfig());
    expect("a changed setting leaves the app's own in the menu", method->shortText(&gedit), "Input Method (Telex, VNI in this app)");
    engine.setSubConfig("input_method_apps", table({{"gedit", "Telex"}}));
    expect("an app's own that is also the common one is named once", method->shortText(&gedit), "Input Method (Telex)");
    engine.setSubConfig("input_method_apps", table({{"gedit", "VNI"}}));
    expect("a legacy charset marks the tray icon", std::to_string(engine.subModeIcon(entry(), gedit).find("legacy") != std::string::npos), "1");
    expect("only for that app", std::to_string(engine.subModeIcon(entry(), plainKate).find("legacy") != std::string::npos), "0");

    expect("the input methods are saved", std::to_string(saved(confDir / "ngosen-input-method-apps.conf").find("gedit") != std::string::npos), "1");
    expect("the charsets are saved", std::to_string(saved(confDir / "ngosen-charset-apps.conf").find("TCVN3") != std::string::npos), "1");
    expect("the window can read a table back", std::to_string(engine.getSubConfig("charset_apps") != nullptr), "1");

    return failures == 0 ? 0 : 1;
}
