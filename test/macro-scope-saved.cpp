// SPDX-License-Identifier: GPL-3.0-or-later
//
// A macro's scope is saved with it and read back by the next Ngó Sen; a macro saved without one expands in both.
#include "ngosen-engine.h"
#include "test-input-context.h"

#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>

namespace {

    // Key, text and scope of a row, as "who|World Health Organization|English".
    std::string rowOf(const fcitx::NgoSenEngine& engine, const std::string& row) {
        fcitx::RawConfig raw;
        engine.getSubConfig("ngosen-macro")->save(raw);
        std::string shown;
        for (const char* field : {"Key", "Value", "Scope"}) {
            const auto* value = raw.valueByPath("Macro/" + row + "/" + field);
            shown += (shown.empty() ? "" : "|") + (value ? *value : std::string("(none)"));
        }
        return shown;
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
    // A table saved before macros had a scope.
    const auto file = std::filesystem::path(getenv("XDG_CONFIG_HOME")) / "fcitx5/conf/ngosen-macro-table.conf";
    std::ofstream(file) << "[Macro/0]\nKey=vn\nValue=\"Việt Nam\"\n";
    {
        fcitx::NgoSenEngine engine(&testInstance.instance);
        check(rowOf(engine, "0") == "vn|Việt Nam|Both", "a macro saved without a scope expands in both", rowOf(engine, "0"));
        fcitx::RawConfig macros;
        macros.setValueByPath("Macro/0/Key", "who");
        macros.setValueByPath("Macro/0/Value", "World Health Organization");
        macros.setValueByPath("Macro/0/Scope", "English");
        macros.setValueByPath("Macro/1/Key", "hn");
        macros.setValueByPath("Macro/1/Value", "Hà Nội");
        macros.setValueByPath("Macro/2/Key", "kg");
        macros.setValueByPath("Macro/2/Value", "kính gửi");
        macros.setValueByPath("Macro/2/Scope", "Vietnamese");
        engine.setSubConfig("ngosen-macro", macros);
        check(rowOf(engine, "0") == "who|World Health Organization|English", "a scope set with a macro is kept", rowOf(engine, "0"));
        check(rowOf(engine, "1") == "hn|Hà Nội|Both", "a macro set without a scope expands in both", rowOf(engine, "1"));
    }
    fcitx::NgoSenEngine later(&testInstance.instance);
    check(rowOf(later, "0") == "who|World Health Organization|English", "the next Ngó Sen reads the first macro as saved", rowOf(later, "0"));
    check(rowOf(later, "1") == "hn|Hà Nội|Both", "the next Ngó Sen reads a macro without a scope as both", rowOf(later, "1"));
    check(rowOf(later, "2") == "kg|kính gửi|Vietnamese", "the next Ngó Sen reads each macro's own scope", rowOf(later, "2"));
    return failures;
}
