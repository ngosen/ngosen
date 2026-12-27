// SPDX-License-Identifier: GPL-3.0-or-later
//
// A macro set for English expands with Vietnamese off even where the other macros are kept to Vietnamese, and
// one set for Vietnamese never expands there.
#include "ngosen-engine.h"
#include "test-input-context.h"

#include <algorithm>
#include <iostream>
#include <memory>
#include <string>

int main() {
    configureTestPaths("fcitx5-ngosen-macro-scope-typing");
    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    const auto          configure = [&engine](const char* macrosWhileOff, const char* vietnamese = "False") {
        fcitx::RawConfig config;
        config.setValueByPath("Mode", "Preedit");
        config.setValueByPath("VietnameseOn", vietnamese);
        config.setValueByPath("InputMethod", "Telex");
        config.setValueByPath("EnableMacro", "True");
        config.setValueByPath("EnableMacroInOffMode", macrosWhileOff);
        engine.setConfig(config);
    };
    configure("False");
    fcitx::RawConfig macros;
    macros.setValueByPath("Macro/0/Key", "ok");
    macros.setValueByPath("Macro/0/Value", "okay");
    macros.setValueByPath("Macro/0/Scope", "English");
    macros.setValueByPath("Macro/1/Key", "hn");
    macros.setValueByPath("Macro/1/Value", "Hanoi");
    macros.setValueByPath("Macro/2/Key", "kg");
    macros.setValueByPath("Macro/2/Value", "kilogram");
    macros.setValueByPath("Macro/2/Scope", "Vietnamese");
    macros.setValueByPath("Macro/3/Key", "st");
    macros.setValueByPath("Macro/3/Value", "one\ntwo");
    engine.setSubConfig("ngosen-macro", macros);

    auto context = std::make_unique<TestInputContext>(&testInstance.instance, "gnome-shell", "ibus");
    context->focusIn();
    fcitx::InputMethodEntry  entry("ngosen", "Ngó Sen", "vi", "ngosen");
    fcitx::InputContextEvent focus(context.get(), fcitx::EventType::InputContextFocusIn);
    engine.activate(entry, focus);
    engine.shellFocusedAppChanged("org.kde.kwrite.desktop");
    const auto expands = [&](fcitx::KeySym first, fcitx::KeySym second, const std::string& text) {
        const auto before = context->commits().size();
        // The expansion reaches the field with the next key, so the last Space sends it.
        for (const auto sym : {FcitxKey_space, first, second, FcitxKey_space, FcitxKey_space}) {
            fcitx::KeyEvent down(context.get(), fcitx::Key(sym), false);
            engine.keyEvent(entry, down);
            fcitx::KeyEvent up(context.get(), fcitx::Key(sym), true);
            engine.keyEvent(entry, up);
        }
        const auto& commits = context->commits();
        return std::any_of(commits.begin() + before, commits.end(), [&text](const std::string& commit) { return commit.find(text) != std::string::npos; });
    };

    int        failures = 0;
    const auto check    = [&failures](bool ok, const char* what) {
        if (!ok) {
            std::cerr << "FAIL: " << what << "\n";
            ++failures;
        }
    };
    check(expands(FcitxKey_o, FcitxKey_k, "okay"), "a macro for English expands while the others are kept to Vietnamese");
    check(!expands(FcitxKey_h, FcitxKey_n, "Hanoi"), "a macro for both stays as typed while macros are kept to Vietnamese");
    check(!expands(FcitxKey_k, FcitxKey_g, "kilogram"), "a macro for Vietnamese stays as typed in English");
    configure("True");
    check(expands(FcitxKey_o, FcitxKey_k, "okay"), "a macro for English expands in English");
    check(expands(FcitxKey_h, FcitxKey_n, "Hanoi"), "a macro for both expands in English");
    check(!expands(FcitxKey_k, FcitxKey_g, "kilogram"), "a macro for Vietnamese stays as typed in English, with macros allowed there");
    configure("True", "True");
    check(!expands(FcitxKey_o, FcitxKey_k, "okay"), "a macro for English stays as typed in Vietnamese");
    check(expands(FcitxKey_h, FcitxKey_n, "Hanoi"), "a macro for both expands in Vietnamese");
    check(expands(FcitxKey_k, FcitxKey_g, "kilogram"), "a macro for Vietnamese expands in Vietnamese");
    check(expands(FcitxKey_s, FcitxKey_t, "one\ntwo"), "a macro of several lines expands in a text field");
    engine.shellFocusedAppChanged("org.kde.konsole.desktop");
    check(!expands(FcitxKey_s, FcitxKey_t, "one"), "a macro of several lines stays as typed in a terminal");
    check(expands(FcitxKey_h, FcitxKey_n, "Hanoi"), "a macro of one line expands in a terminal");
    return failures;
}
