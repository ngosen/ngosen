// SPDX-License-Identifier: GPL-3.0-or-later
//
// Macros with a symbol in the key used to expand only in Vietnamese typing. A table saved then keeps them
// there, once; one added later expands in both like any other.
#include "ngosen-engine.h"
#include "test-input-context.h"

#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>

namespace {

    // Key and scope of a row, as ">=|Vietnamese".
    std::string rowOf(const fcitx::NgoSenEngine& engine, const std::string& row) {
        fcitx::RawConfig raw;
        engine.getSubConfig("ngosen-macro")->save(raw);
        const auto* key   = raw.valueByPath("Macro/" + row + "/Key");
        const auto* scope = raw.valueByPath("Macro/" + row + "/Scope");
        return (key ? *key : std::string("(none)")) + "|" + (scope ? *scope : std::string("(none)"));
    }

} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-macro-symbol-scope-upgrade");
    TestInstance testInstance;
    int          failures = 0;
    const auto   check    = [&failures](bool ok, const std::string& what, const std::string& got) {
        if (!ok) {
            std::cerr << "FAIL: " << what << "\n  got: " << got << "\n";
            ++failures;
        }
    };
    const auto file = std::filesystem::path(getenv("XDG_CONFIG_HOME")) / "fcitx5/conf/ngosen-macro-table.conf";
    std::ofstream(file) << "[Macro/0]\nKey=>=\nValue=≥\n"
                           "[Macro/1]\nKey=g.h\nValue=\"giờ học\"\nScope=Both\n"
                           "[Macro/2]\nKey=hn\nValue=\"Hà Nội\"\n"
                           "[Macro/3]\nKey=c/o\nValue=\"care of\"\nScope=English\n";
    {
        fcitx::NgoSenEngine engine(&testInstance.instance);
        check(rowOf(engine, "0") == ">=|Vietnamese", "a saved macro of symbols stays in Vietnamese typing", rowOf(engine, "0"));
        check(rowOf(engine, "1") == "g.h|Vietnamese", "a saved macro with a symbol in it stays in Vietnamese typing", rowOf(engine, "1"));
        check(rowOf(engine, "2") == "hn|Both", "a saved macro of letters expands in both", rowOf(engine, "2"));
        check(rowOf(engine, "3") == "c/o|English", "a scope someone chose is kept", rowOf(engine, "3"));
    }
    {
        fcitx::NgoSenEngine engine(&testInstance.instance);
        check(rowOf(engine, "0") == ">=|Vietnamese", "the next Ngó Sen reads the scope written for it", rowOf(engine, "0"));
        fcitx::RawConfig macros;
        macros.setValueByPath("Macro/0/Key", "->");
        macros.setValueByPath("Macro/0/Value", "→");
        engine.setSubConfig("ngosen-macro", macros);
        check(rowOf(engine, "0") == "->|Both", "a macro of symbols added later expands in both", rowOf(engine, "0"));
    }
    fcitx::NgoSenEngine later(&testInstance.instance);
    check(rowOf(later, "0") == "->|Both", "a macro of symbols added later still expands in both after a restart", rowOf(later, "0"));
    return failures;
}
