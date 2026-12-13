// SPDX-License-Identifier: GPL-3.0-or-later
//
// docs/ngosen.conf.example lists every key of ngosen.conf with its default value. It is written from a
// default ngosenConfig, so this test fails when an option or a default changes without the file.
#include "ngosen-config.h"

#include <fcitx-config/iniparser.h>
#include <fcitx-config/rawconfig.h>

#include <cstdlib>
#include <fstream>
#include <iostream>
#include <sstream>
#include <string>

namespace {

    std::string iniOf(const fcitx::RawConfig& config) {
        std::ostringstream out;
        fcitx::writeAsIni(config, out);
        return out.str();
    }

    std::string example() {
        fcitx::ngosenConfig config;
        fcitx::RawConfig    values;
        config.save(values);
        fcitx::RawConfig description;
        config.dumpDescription(description);

        // The comment fcitx5 writes is the option's name; add the values an enum takes.
        for (const auto& key : values.subItems()) {
            const auto choices = description.get("ngosenConfig/" + key + "/Enum");
            if (!choices || !choices->hasSubItems())
                continue;
            std::string list;
            for (const auto& index : choices->subItems())
                list += (list.empty() ? "" : ", ") + choices->get(index)->value();
            const auto item = values.get(key);
            item->setComment(item->comment() + " (one of: " + list + ")");
        }
        std::ostringstream out;
        out << "# Every key of ~/.config/fcitx5/conf/ngosen.conf with its default value.\n"
               "# Written by test/default-config-example.cpp from the defaults in src/ngosen-config.h;\n"
               "# run that test with NGOSEN_RECORD_UPDATE=1 after changing an option.\n"
               "# Some keys are state Ngó Sen keeps for itself, such as SettingsVersion.\n\n";
        out << iniOf(values);
        return out.str();
    }

} // namespace

int main() {
    const char* path = std::getenv("NGOSEN_CONF_EXAMPLE");
    if (!path) {
        std::cerr << "NGOSEN_CONF_EXAMPLE is not set\n";
        return 1;
    }
    const auto want = example();
    if (std::getenv("NGOSEN_RECORD_UPDATE")) {
        std::ofstream(path) << want;
        return 0;
    }
    std::ifstream     in(path);
    std::stringstream have;
    have << in.rdbuf();
    if (have.str() != want) {
        std::cerr << "FAIL: " << path << " differs from the defaults; run this test with NGOSEN_RECORD_UPDATE=1\n";
        return 1;
    }
    return 0;
}
