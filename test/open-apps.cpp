// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: GPL-3.0-or-later
//
// What the settings window needs to set an app up without leaving the window: the apps it can offer, named as
// the per-app rules name them, and the apps Vim mode and LaTeX symbols are on in, which it reads and writes.
#include "ngosen-dbus-object.h"
#include "ngosen-engine.h"
#include "test-input-context.h"

#include <filesystem>
#include <fstream>
#include <iostream>
#include <sstream>
#include <string>
#include <vector>

namespace {

    int  failures = 0;

    void check(const std::string& what, const std::string& expected, const std::string& actual) {
        if (expected != actual) {
            std::cerr << "FAIL: " << what << "\n  expected: " << expected << "\n  got: " << actual << '\n';
            ++failures;
        }
    }

    std::string joined(const std::vector<std::string>& names) {
        std::string all;
        for (const auto& name : names)
            all += (all.empty() ? "" : " ") + name;
        return all;
    }

    fcitx::RawConfig table(const std::vector<std::string>& apps) {
        fcitx::RawConfig config;
        config.get("Apps", true);
        for (size_t i = 0; i < apps.size(); ++i)
            config.setValueByPath("Apps/" + std::to_string(i) + "/App", apps[i]);
        return config;
    }

    std::string listed(const fcitx::NgoSenEngine& engine, const std::string& path) {
        const auto* found = engine.getSubConfig(path);
        if (found == nullptr)
            return "no such table";
        fcitx::RawConfig config;
        found->save(config);
        std::vector<std::string> apps;
        for (size_t i = 0;; ++i) {
            const auto* app = config.valueByPath("Apps/" + std::to_string(i) + "/App");
            if (app == nullptr)
                return joined(apps);
            apps.push_back(*app);
        }
    }

    std::string content(const std::filesystem::path& path) {
        std::ifstream      file(path);
        std::ostringstream text;
        text << file.rdbuf();
        return text.str();
    }

} // namespace

int main() {
    const char* testName = "fcitx5-ngosen-open-apps";
    configureTestPaths(testName);
    const auto conf = std::filesystem::temp_directory_path() / testName / "config/fcitx5/conf";
    std::ofstream(conf / "ngosen-vim-apps.conf", std::ios::trunc) << "# header\nkitty\ncaf\xe9\n";

    TestInstance            testInstance;
    fcitx::NgoSenEngine     engine(&testInstance.instance);
    fcitx::NgoSenDBusObject object(&engine);
    fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");
    const auto              focus = [&](TestInputContext& context) {
        context.focusIn();
        fcitx::InputContextEvent in(&context, fcitx::EventType::InputContextFocusIn);
        engine.activate(entry, in);
        fcitx::InputContextEvent out(&context, fcitx::EventType::InputContextFocusOut);
        engine.deactivate(entry, out);
        context.focusOut();
    };

    check("no app before one is open", "", joined(object.openApps()));
    TestInputContext idle(&testInstance.instance, "zalo");
    TestInputContext kate(&testInstance.instance, "kate");
    TestInputContext firefox(&testInstance.instance, "gtk3-im:org.mozilla.firefox", "ibus");
    TestInputContext unnamed(&testInstance.instance, "");
    TestInputContext shell(&testInstance.instance, "gnome-shell", "ibus");
    TestInputContext window(&testInstance.instance, "window:87");
    TestInputContext garbled(&testInstance.instance, "caf\xe9");
    for (auto* context : {&kate, &unnamed, &shell, &window, &garbled, &firefox})
        focus(*context);
    check("apps focused, latest first, then open ones", "org.mozilla.firefox kate zalo", joined(object.openApps()));
    focus(kate);
    check("an app focused again moves up", "kate org.mozilla.firefox zalo", joined(object.openApps()));
    {
        TestInputContext gone(&testInstance.instance, "gedit");
        focus(gone);
    }
    check("a closed app stays", "gedit kate org.mozilla.firefox zalo", joined(object.openApps()));

    // The field in use follows the window at once, without a focus change.
    fcitx::RawConfig config;
    config.setValueByPath("Mode", "Preedit");
    config.setValueByPath("VietnameseOn", "True");
    engine.setConfig(config);
    TestInputContext editor(&testInstance.instance, "editor");
    editor.setCapabilityFlags(fcitx::CapabilityFlag::Preedit);
    editor.focusIn();
    fcitx::InputContextEvent in(&editor, fcitx::EventType::InputContextFocusIn);
    engine.activate(entry, in);
    const auto typesAfterEscape = [&] {
        fcitx::KeyEvent escape(&editor, fcitx::Key("Escape"), false);
        engine.keyEvent(entry, escape);
        fcitx::KeyEvent letter(&editor, fcitx::Key("a"), false);
        engine.keyEvent(entry, letter);
        return std::string(letter.accepted() ? "typed" : "left to Vim");
    };
    check("no Vim mode yet", "typed", typesAfterEscape());
    engine.setSubConfig("vim_apps", table({"kitty", "editor"}));
    check("Vim mode turned on reaches the open field", "left to Vim", typesAfterEscape());
    engine.setSubConfig("vim_apps", table({"kitty"}));
    check("Vim mode turned off reaches the open field", "typed", typesAfterEscape());

    const auto type = [&](const char* key) {
        fcitx::KeyEvent press(&editor, fcitx::Key(key), false);
        engine.keyEvent(entry, press);
    };
    type("space");
    editor.inputPanel().reset();
    type("a");
    engine.setSubConfig("vim_apps", table({"kitty", "konsole"}));
    type("s");
    check("a word being typed survives a change for another app", "á", editor.inputPanel().clientPreedit().toString());

    engine.setSubConfig("vim_apps", table({"kitty", "", "two\nlines", "ctx_0x1"}));
    check("Vim apps are read", "kitty", listed(engine, "vim_apps"));
    engine.setSubConfig("vim_apps", table({"kitty", "konsole"}));
    engine.setSubConfig("latex_apps", table({"obsidian"}));
    engine.setSubConfig("teencode_apps", table({"zalo"}));
    check("Vim apps are set", "kitty konsole", listed(engine, "vim_apps"));
    check("LaTeX apps are set", "obsidian", listed(engine, "latex_apps"));
    check("Teencode apps are apart", "zalo", listed(engine, "teencode_apps"));
    const auto vim = content(conf / "ngosen-vim-apps.conf"), latex = content(conf / "ngosen-latex-apps.conf");
    check("Vim apps are saved", "both", vim.find("\nkitty\n") != std::string::npos && vim.find("\nkonsole\n") != std::string::npos ? "both" : vim);
    check("a name the window cannot be sent stays in the file", "kept", vim.find("\ncaf\xe9\n") != std::string::npos ? "kept" : "lost");
    check("LaTeX apps are saved", "obsidian", latex.find("\nobsidian\n") != std::string::npos ? "obsidian" : latex);
    engine.setSubConfig("vim_apps", table({}));
    check("an empty table turns Vim mode off everywhere", "", listed(engine, "vim_apps"));
    check("an unknown table stays unknown", "no such table", listed(engine, "nano_apps"));

    if (failures == 0)
        std::cout << "PASS\n";
    return failures == 0 ? 0 : 1;
}
