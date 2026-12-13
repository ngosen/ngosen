// SPDX-License-Identifier: GPL-3.0-or-later
//
// docs/ngosen.conf.example lists every key of ngosen.conf with the value a new install starts with. It
// is written from the code's defaults, so this test fails when an option or a default changes without
// the file.
#include "bamboo-core.h"
#include "ngosen-config.h"
#include "ngosen-migration.h"
#include "ngosen-strings.h"

#include <fcitx-config/rawconfig.h>

#include <cstdlib>
#include <fstream>
#include <iostream>
#include <sstream>
#include <string>
#include <vector>

namespace {

    std::vector<std::string> takeList(char** list) {
        std::vector<std::string> result;
        for (size_t i = 0; list != nullptr && list[i] != nullptr; ++i) {
            result.emplace_back(list[i]);
            std::free(list[i]);
        }
        std::free(list);
        return result;
    }

    // fcitx5's own writer differs between versions (5.1.25 comments out values equal to the default),
    // so the file is written here, quoting as fcitx5 reads it back.
    std::string quoted(const std::string& value) {
        if (value.find_first_of(" \t\"\\\n") == std::string::npos)
            return value;
        std::string out = "\"";
        for (char c : value) {
            if (c == '"' || c == '\\')
                out += '\\';
            out += c == '\n' ? std::string("\\n") : std::string(1, c);
        }
        return out + '"';
    }

    std::string commentFor(const fcitx::RawConfig& description, const std::string& key) {
        const auto option = description.get("ngosenConfig/" + key);
        if (!option)
            return {};
        std::string comment;
        if (const auto* text = option->valueByPath("Description"))
            comment = "# " + *text + '\n';
        if (const auto choices = option->get("Enum"); choices && choices->hasSubItems()) {
            // Unquoted: the settings window reads these keys itself and keeps quotation marks.
            std::string list;
            for (const auto& index : choices->subItems()) {
                const auto& value = choices->get(index)->value();
                list += (list.empty() ? "" : " | ") + (value.empty() ? std::string("(empty)") : value);
            }
            comment += "# Values: " + list + '\n';
        }
        return comment;
    }

    void writeSection(std::ostream& out, const fcitx::RawConfig& section, const std::string& path) {
        for (const auto& key : section.subItems()) {
            const auto item = section.get(key);
            if (!item->hasSubItems())
                out << key << '=' << quoted(item->value()) << '\n';
        }
        for (const auto& key : section.subItems()) {
            const auto item = section.get(key);
            if (item->hasSubItems()) {
                out << "\n[" << path + key << "]\n";
                writeSection(out, *item, path + key + "/");
            }
        }
    }

    std::string example() {
        Init();
        fcitx::ngosenConfig config;
        auto                inputMethods = takeList(GetInputMethodNames());
        inputMethods.push_back("Custom");
        config.inputMethod.annotation().setList(inputMethods);
        const auto charsets = takeList(GetCharsetNames());
        config.outputCharset.annotation().setList(charsets);
        config.convertFrom.annotation().setList(charsets);
        config.convertTo.annotation().setList(charsets);

        // The path NgoSenEngine::reloadConfig takes when there is no ngosen.conf yet, so a copy of this
        // file is read as already upgraded.
        fcitx::RawConfig fresh;
        ngosen::upgradeSettings(fresh, false);
        config.load(fresh);

        fcitx::RawConfig values;
        config.save(values);
        fcitx::RawConfig description;
        config.dumpDescription(description);

        std::ostringstream out;
        out << "# Every key of ~/.config/fcitx5/conf/ngosen.conf with the value a new install starts with.\n"
               "# Written by test/default-config-example.cpp from the code's defaults; run that test with\n"
               "# NGOSEN_RECORD_UPDATE=1 after changing an option.\n"
               "# Some keys are state Ngó Sen keeps for itself, such as SettingsVersion. AnnouncedVersion is\n"
               "# left out: without it, Ngó Sen shows what is new in this release once.\n";
        // fcitx5 reads a key list only as numbered entries in its own section, empty or not.
        const auto isList = [&description](const std::string& key) {
            const auto* type = description.valueByPath("ngosenConfig/" + key + "/Type");
            return type != nullptr && isStartsWith(*type, "List|");
        };
        for (const auto& key : values.subItems()) {
            const auto item = values.get(key);
            if (!item->hasSubItems() && !isList(key) && key != "AnnouncedVersion")
                out << '\n' << commentFor(description, key) << key << '=' << quoted(item->value()) << '\n';
        }
        for (const auto& key : values.subItems()) {
            const auto item = values.get(key);
            if (item->hasSubItems() || isList(key)) {
                out << '\n' << commentFor(description, key) << '[' << key << "]\n";
                if (!item->hasSubItems())
                    out << "# 0=Control+grave\n";
                writeSection(out, *item, key + "/");
            }
        }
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
        std::ofstream file(path);
        file << want;
        file.close();
        if (!file) {
            std::cerr << "FAIL: could not write " << path << '\n';
            return 1;
        }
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
