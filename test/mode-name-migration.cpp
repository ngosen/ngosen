// SPDX-License-Identifier: GPL-3.0-or-later
/**
 * @file mode-name-migration.cpp
 * @brief Headless test: every former name of the direct typing mode (Uinput, and before that Smooth,
 *        Slow, Super Smooth, Minecraft) and the removed Surrounding Text mode load as Sen, with the
 *        menu visibility and shortcut of Uinput kept. The removed Emoji Picker mode loads as Sen too.
 *
 * The mode is persisted by name in ngosen.conf and by number in ngosen-app-rules.conf. An unknown
 * name makes fcitx keep the option default (Preedit), so without a migration the user would
 * silently switch to preedit typing after the upgrade.
 */

#include "ngosen-engine.h"
#include "ngosen-utils.h"
#include "test-input-context.h"

#include <filesystem>
#include <fstream>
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
    const char* testName = "fcitx5-ngosen-mode-name-migration";
    configureTestPaths(testName);

    // ngosen.conf on disk is read by the engine constructor: the upgrade path of an installed user.
    const auto confFile = std::filesystem::temp_directory_path() / testName / "config/fcitx5/conf/ngosen.conf";

    // A fresh install has no ngosen.conf yet.
    std::filesystem::remove(confFile);
    {
        TestInstance        freshInstance;
        fcitx::NgoSenEngine freshEngine(&freshInstance.instance);
        check("a fresh install starts in Sen", freshEngine.config().mode.value() == fcitx::NgoSenMode::Sen);
    }
    {
        std::ofstream file(confFile, std::ios::trunc);
        if (!file.is_open()) {
            std::cerr << "cannot write " << confFile << '\n';
            return 1;
        }
        file << "Mode=\"Uinput (Super Smooth)\"\n";
        file << "ModeOrder=Smooth,Uinput,Minecraft,SurroundingText,Preedit,Emoji,Off,SuperSmooth,Default\n";
        file << "ShowModeUinput=False\n";
        file << "ShortcutUinput=z\n";
    }

    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    check("ngosen.conf with \"Uinput (Super Smooth)\" loads as Sen", engine.config().mode.value() == fcitx::NgoSenMode::Sen);
    check("old ModeOrder lists Sen once, typing styles first", *engine.config().modeOrder == "Sen,Preedit,Off,Emoji,Suggest,Teencode,Vim,Latex");
    check("ShowModeUinput=False hides Sen", !*engine.config().showModeSen);
    check("ShortcutUinput=z becomes the Sen shortcut", *engine.config().shortcutSen == "z");

    {
        fcitx::RawConfig config;
        config.setValueByPath("ModeOrder", "Preedit,SuperSmooth,Off,Uinput,Smooth,SurroundingText");
        engine.setConfig(config);
        check("setConfig ModeOrder merges former names into Sen", *engine.config().modeOrder == "Preedit,Sen,Off,Emoji,Suggest,Teencode,Vim,Latex");
    }
    {
        // Typing styles come before the per-app switches, each group keeping the order the user dragged.
        fcitx::RawConfig config;
        config.setValueByPath("ModeOrder", "Emoji,Sen,Vim,Off,Preedit");
        engine.setConfig(config);
        check("setConfig ModeOrder puts typing styles first", *engine.config().modeOrder == "Sen,Off,Preedit,Emoji,Vim,Suggest,Teencode,Latex");
    }
    {
        // Older fcitx5 writes every default into the file, so the former default is still saved there.
        fcitx::RawConfig config;
        config.setValueByPath("ModeOrder", "Sen,Preedit,Emoji,Suggest,Teencode,Off,Vim,Latex");
        engine.setConfig(config);
        check("the former default order moves Off up", *engine.config().modeOrder == "Sen,Preedit,Off,Emoji,Suggest,Teencode,Vim,Latex");
    }
    {
        // fcitx5-lotus 3.6 listed Sen as UinputSurrText.
        fcitx::RawConfig config;
        config.setValueByPath("ModeOrder", "Preedit,UinputSurrText,Off");
        engine.setConfig(config);
        check("UinputSurrText becomes Sen in place", *engine.config().modeOrder == "Preedit,Sen,Off,Emoji,Suggest,Teencode,Vim,Latex");
    }

    // setConfig is the path the settings GUI and fcitx5-configtool use.
    for (const char* legacy : {"Uinput", "Uinput (Smooth)", "Uinput (Slow)", "Uinput (Super Smooth)", "Minecraft", "Surrounding Text", "Emoji Picker"}) {
        fcitx::RawConfig config;
        config.setValueByPath("Mode", legacy);
        engine.setConfig(config);
        check(std::string("setConfig Mode=\"") + legacy + "\" gives Sen", engine.config().mode.value() == fcitx::NgoSenMode::Sen);
    }

    {
        std::ofstream file(confFile, std::ios::trunc);
        file << "Mode=\"Emoji Picker\"\n";
    }
    {
        TestInstance        upgraded;
        fcitx::NgoSenEngine upgradedEngine(&upgraded.instance);
        check("ngosen.conf with \"Emoji Picker\" loads as Sen", upgradedEngine.config().mode.value() == fcitx::NgoSenMode::Sen);
    }

    {
        // Older fcitx5 saved the former default order into the file.
        std::ofstream file(confFile, std::ios::trunc);
        file << "ModeOrder=Sen,Preedit,Emoji,Suggest,Teencode,Off,Vim,Latex\n";
    }
    {
        TestInstance        upgraded;
        fcitx::NgoSenEngine upgradedEngine(&upgraded.instance);
        check("a saved former default loads with Off among the typing styles", *upgradedEngine.config().modeOrder == "Sen,Preedit,Off,Emoji,Suggest,Teencode,Vim,Latex");
    }
    {
        std::ofstream file(confFile, std::ios::trunc);
        file << "ModeOrder=Preedit,UinputSurrText,Off\n";
    }
    {
        TestInstance        upgraded;
        fcitx::NgoSenEngine upgradedEngine(&upgraded.instance);
        check("a saved UinputSurrText loads as Sen in place", *upgradedEngine.config().modeOrder == "Preedit,Sen,Off,Emoji,Suggest,Teencode,Vim,Latex");
    }

    // The macro skip key became the lock key; its old default, Disabled, becomes the new default.
    for (const auto& [skip, want] : {std::pair{"Disabled", fcitx::LockWordModifier::Ctrl}, {"Shift", fcitx::LockWordModifier::Shift}, {"Alt", fcitx::LockWordModifier::Alt}}) {
        {
            std::ofstream file(confFile, std::ios::trunc);
            file << "MacroSkipTriggerModifier=" << skip << "\n";
        }
        TestInstance        upgraded;
        fcitx::NgoSenEngine upgradedEngine(&upgraded.instance);
        check(std::string("MacroSkipTriggerModifier=") + skip + " sets the lock key", upgradedEngine.config().lockWordModifier.value() == want);
    }

    // Per-app rules store the mode as a number: 1 = Smooth, 2 = Uinput, 3 = Super Smooth, 4 = Surrounding
    // Text, 6 = Emoji Picker, 8 = Minecraft.
    for (int legacy : {1, 2, 3, 4, 6, 8}) {
        check("app rule mode " + std::to_string(legacy) + " gives Sen", fcitx::intToMode(legacy) == fcitx::NgoSenMode::Sen);
    }

    return failures == 0 ? 0 : 1;
}
