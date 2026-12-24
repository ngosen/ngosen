// SPDX-License-Identifier: GPL-3.0-or-later
//
// A macro's scope is saved with it and read back by the next Ngó Sen; a macro saved without one expands in both.
#include "ngosen-engine.h"
#include "test-input-context.h"

#include <iostream>
#include <string>

namespace {

    std::string scopeOf(const fcitx::NgoSenEngine& engine, const std::string& row) {
        fcitx::RawConfig raw;
        engine.getSubConfig("ngosen-macro")->save(raw);
        const auto* scope = raw.valueByPath("Macro/" + row + "/Scope");
        return scope ? *scope : "";
    }

} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-macro-scope-saved");
    TestInstance testInstance;
    int          failures = 0;
    const auto   check    = [&failures](bool ok, const std::string& what, const std::string& got) {
        if (!ok) {
            std::cerr << "FAIL: " << what << "\n  got: " << got << "\n";
            ++failures;
        }
    };
    {
        fcitx::NgoSenEngine engine(&testInstance.instance);
        fcitx::RawConfig    macros;
        macros.setValueByPath("Macro/0/Key", "who");
        macros.setValueByPath("Macro/0/Value", "World Health Organization");
        macros.setValueByPath("Macro/0/Scope", "English");
        macros.setValueByPath("Macro/1/Key", "hn");
        macros.setValueByPath("Macro/1/Value", "Hà Nội");
        macros.setValueByPath("Macro/2/Key", "kg");
        macros.setValueByPath("Macro/2/Value", "kính gửi");
        macros.setValueByPath("Macro/2/Scope", "Vietnamese");
        engine.setSubConfig("ngosen-macro", macros);
        check(scopeOf(engine, "0") == "English", "a scope set with a macro is kept", scopeOf(engine, "0"));
        check(scopeOf(engine, "1") == "Both", "a macro set without a scope expands in both", scopeOf(engine, "1"));
    }
    fcitx::NgoSenEngine later(&testInstance.instance);
    check(scopeOf(later, "0") == "English", "the next Ngó Sen reads the scope from the file", scopeOf(later, "0"));
    check(scopeOf(later, "1") == "Both", "the next Ngó Sen reads a macro without a scope as both", scopeOf(later, "1"));
    check(scopeOf(later, "2") == "Vietnamese", "the next Ngó Sen reads each macro's own scope", scopeOf(later, "2"));
    return failures;
}
