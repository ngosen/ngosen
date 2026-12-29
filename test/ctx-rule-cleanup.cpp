// SPDX-License-Identifier: GPL-3.0-or-later
/**
 * @file ctx-rule-cleanup.cpp
 * @brief Headless regression test: a mode rule keyed by an unnamed window's
 *        context address must be dropped when that context is destroyed.
 *
 * A window that reports no program name gets a "ctx_<address>" rule when the
 * user picks a mode for it. If the rule outlives the window, the rules grow for the
 * whole session and a later window allocated at the same address inherits a
 * mode the user never chose for it.
 *
 * GNOME Shell before fcitx5 5.1.22 reports every app as "gnome-shell", so a
 * saved rule for that name would override the default mode in every app.
 */

#include "ngosen-clock.h"
#include "ngosen-engine.h"
#include "ngosen-utils.h"
#include "test-input-context.h"

#include <algorithm>
#include <fcitx/candidatelist.h>

#include <filesystem>
#include <fstream>
#include <iostream>
#include <memory>
#include <new>
#include <string>
#include <utility>
#include <vector>

namespace {

    int countCtxRules(const fcitx::NgoSenEngine& engine) {
        fcitx::RawConfig raw;
        engine.getSubConfig("app_rules")->save(raw);
        int  count = 0;
        auto rules = raw.get("Rules");
        if (!rules)
            return 0;
        rules->visitSubItems([&count](fcitx::RawConfig& rule, const std::string&) {
            auto app = rule.get("App");
            if (app && isStartsWith(app->value(), "ctx_"))
                ++count;
            return true;
        });
        return count;
    }

    bool hasRule(const fcitx::NgoSenEngine& engine, const std::string& name) {
        fcitx::RawConfig raw;
        engine.getSubConfig("app_rules")->save(raw);
        bool found = false;
        if (auto rules = raw.get("Rules")) {
            rules->visitSubItems([&](fcitx::RawConfig& rule, const std::string&) {
                auto app = rule.get("App");
                found    = found || (app && app->value() == name);
                return true;
            });
        }
        return found;
    }

} // namespace

namespace {

    void pickSen(fcitx::NgoSenEngine& engine, const fcitx::InputMethodEntry& entry, TestInputContext& context) {
        for (auto sym : {FcitxKey_grave, FcitxKey_1}) {
            fcitx::KeyEvent press(&context, fcitx::Key(sym), false);
            engine.keyEvent(entry, press);
        }
    }

    int pickAndClose(const char* testName, const std::string& program) {
        configureTestPaths(testName);
        // A rule saved under this name before it became per-session must not apply.
        if (program == "gnome-shell") {
            std::ofstream file(std::filesystem::temp_directory_path() / testName / "config/fcitx5/conf/ngosen-app-rules.conf", std::ios::trunc);
            file << program << "=2\n";
        }
        TestInstance        testInstance;
        fcitx::NgoSenEngine engine(&testInstance.instance);
        if (program == "gnome-shell" && hasRule(engine, program)) {
            std::cerr << "[" << program << "] Expected the saved " << program << " rule to be dropped on load\n";
            return 1;
        }

        fcitx::RawConfig config;
        config.setValueByPath("Mode", "Preedit");
        config.setValueByPath("VietnameseOn", "True");
        config.setValueByPath("InputMethod", "Telex");
        engine.setConfig(config);

        auto context = std::make_unique<TestInputContext>(&testInstance.instance, program);
        context->focusIn();
        fcitx::InputMethodEntry  entry("ngosen", "Ngó Sen", "vi", "ngosen");
        fcitx::InputContextEvent focus(context.get(), fcitx::EventType::InputContextFocusIn);
        engine.activate(entry, focus);

        pickSen(engine, entry, *context);

        if (countCtxRules(engine) != 1) {
            std::cerr << "[" << program << "] Expected one ctx_ rule after picking a mode, got " << countCtxRules(engine) << '\n';
            return 1;
        }
        if (!program.empty() && hasRule(engine, program)) {
            std::cerr << "[" << program << "] Expected no saved " << program << " rule after picking a mode\n";
            return 1;
        }

        context.reset();

        if (countCtxRules(engine) != 0) {
            std::cerr << "[" << program << "] Expected no ctx_ rule after the window closed, got " << countCtxRules(engine) << '\n';
            return 1;
        }
        return 0;
    }

    // The rule follows the app GNOME Shell reports, not the one field all its apps share.
    int shellAppRules(const char* testName) {
        configureTestPaths(testName);
        TestInstance        testInstance;
        fcitx::NgoSenEngine engine(&testInstance.instance);

        fcitx::RawConfig    config;
        config.setValueByPath("Mode", "Preedit");
        config.setValueByPath("VietnameseOn", "True");
        config.setValueByPath("InputMethod", "Telex");
        engine.setConfig(config);

        auto context = std::make_unique<TestInputContext>(&testInstance.instance, "gnome-shell", "ibus");
        context->focusIn();
        fcitx::InputMethodEntry  entry("ngosen", "Ngó Sen", "vi", "ngosen");
        fcitx::InputContextEvent focus(context.get(), fcitx::EventType::InputContextFocusIn);
        engine.activate(entry, focus);

        int  failures = 0;
        auto check    = [&failures](bool ok, const char* what) {
            if (!ok) {
                std::cerr << "[shell app] " << what << '\n';
                ++failures;
            }
        };

        // Before the extension speaks the rule belongs to the context, and goes with it.
        pickSen(engine, entry, *context);
        check(countCtxRules(engine) == 1, "Expected one ctx_ rule before any app is reported");

        engine.shellFocusedAppChanged("kitty.desktop");
        check(engine.getProgramName(context.get()) == "kitty.desktop", "Expected the reported app's name");
        const auto kittyDefault = realMode.load();
        pickSen(engine, entry, *context);
        const auto kittyMode = realMode.load();
        check(kittyMode != kittyDefault, "Expected the key to change kitty's mode");
        check(hasRule(engine, "kitty.desktop"), "Expected a rule saved for kitty");
        check(!hasRule(engine, "gnome-shell"), "Expected no rule for gnome-shell");

        engine.shellFocusedAppChanged("firefox.desktop");
        check(realMode.load() == kittyDefault, "Expected another app to keep its own mode");
        engine.shellFocusedAppChanged("kitty.desktop");
        check(realMode.load() == kittyMode, "Expected kitty's mode back when it gets focus");

        // The signal can beat the focus-out, and the word belongs to the app being left.
        engine.shellFocusedAppChanged("firefox.desktop");
        for (const auto sym : {FcitxKey_v, FcitxKey_a, FcitxKey_n}) {
            fcitx::KeyEvent key(context.get(), fcitx::Key(sym), false);
            engine.keyEvent(entry, key);
        }
        engine.shellFocusedAppChanged("kitty.desktop");
        check(!context->commits().empty() && context->commits().back() == "van", "Expected the word in preedit to be committed when the app changes");

        // A name that comes late, after the first keys in the new app, belongs to the word being typed.
        engine.shellFocusedAppChanged("org.gnome.TextEditor.desktop");
        const auto commitsBefore = context->commits().size();
        for (const auto sym : {FcitxKey_v, FcitxKey_i, FcitxKey_e}) {
            fcitx::KeyEvent key(context.get(), fcitx::Key(sym), false);
            engine.keyEvent(entry, key);
        }
        engine.shellFocusedAppChanged("firefox.desktop");
        check(realMode.load() == kittyDefault, "Expected both apps to type in the default mode");
        check(context->commits().size() == commitsBefore, "Expected no commit when the late name keeps the mode");
        for (const auto sym : {FcitxKey_e, FcitxKey_t, FcitxKey_j, FcitxKey_space}) {
            fcitx::KeyEvent key(context.get(), fcitx::Key(sym), false);
            engine.keyEvent(entry, key);
        }
        check(!context->commits().empty() && context->commits().back() == "việt ", "Expected the word typed across a late name to stay whole");

        // A click the extension tells ends the word, as one seen through Xwayland does.
        for (const auto sym : {FcitxKey_v, FcitxKey_i, FcitxKey_e}) {
            fcitx::KeyEvent key(context.get(), fcitx::Key(sym), false);
            engine.keyEvent(entry, key);
        }
        engine.shellPointerPressed(ngosen::monotonicUs() + 1, "a test");
        fcitx::KeyEvent afterClick(context.get(), fcitx::Key(FcitxKey_e), false);
        engine.keyEvent(entry, afterClick);
        check(!context->commits().empty() && context->commits().back() == "vie", "Expected a click told by the extension to end the word");

        // The extension tells a press late; a key typed since the button was last seen up may have come after it.
        for (const auto sym : {FcitxKey_space, FcitxKey_v, FcitxKey_i}) {
            fcitx::KeyEvent key(context.get(), fcitx::Key(sym), false);
            engine.keyEvent(entry, key);
        }
        const uint64_t  upAt = ngosen::monotonicUs();
        fcitx::KeyEvent sinceUp(context.get(), fcitx::Key(FcitxKey_e), false);
        engine.keyEvent(entry, sinceUp);
        engine.shellPointerPressed(upAt, "a test");
        for (const auto sym : {FcitxKey_e, FcitxKey_t, FcitxKey_j, FcitxKey_space}) {
            fcitx::KeyEvent key(context.get(), fcitx::Key(sym), false);
            engine.keyEvent(entry, key);
        }
        check(!context->commits().empty() && context->commits().back() == "việt ", "Expected a press told after a later key to leave the word whole");
        engine.shellFocusedAppChanged("kitty.desktop");

        // Another input method owns the field, so its panel and menu stay untouched.
        fcitx::InputContextEvent left(context.get(), fcitx::EventType::InputContextFocusOut);
        engine.deactivate(entry, left);
        engine.shellFocusedAppChanged("firefox.desktop");
        check(realMode.load() == kittyMode, "Expected no mode change while Ngó Sen is not active");
        engine.shellFocusedAppChanged("kitty.desktop");
        engine.activate(entry, focus);

        engine.shellFocusedAppChanged("");
        check(engine.getProgramName(context.get()).rfind("ctx_", 0) == 0, "Expected a ctx_ name once no app is reported");
        engine.shellFocusedAppChanged("kitty.desktop");
        context.reset();
        check(countCtxRules(engine) == 0, "Expected the ctx_ rule gone with its context while an app is reported");
        return failures;
    }

    // Off for the game comes from its rule, not from the switch key, so English abbreviations stay out of it.
    int shellAppKeptOff(const char* testName) {
        configureTestPaths(testName);
        TestInstance        testInstance;
        fcitx::NgoSenEngine engine(&testInstance.instance);
        fcitx::RawConfig    config;
        config.setValueByPath("Mode", "Preedit");
        config.setValueByPath("VietnameseOn", "False");
        config.setValueByPath("InputMethod", "Telex");
        config.setValueByPath("EnableMacro", "True");
        config.setValueByPath("EnableMacroInOffMode", "True");
        engine.setConfig(config);
        fcitx::RawConfig macros;
        macros.setValueByPath("Macro/0/Key", "ko");
        macros.setValueByPath("Macro/0/Value", "không");
        engine.setSubConfig("ngosen-macro", macros);
        fcitx::RawConfig rules;
        rules.setValueByPath("Rules/0/App", "game.desktop");
        rules.setValueByPath("Rules/0/Mode", "0");
        engine.setSubConfig("app_rules", rules);

        auto context = std::make_unique<TestInputContext>(&testInstance.instance, "gnome-shell", "ibus");
        context->focusIn();
        fcitx::InputMethodEntry  entry("ngosen", "Ngó Sen", "vi", "ngosen");
        fcitx::InputContextEvent focus(context.get(), fcitx::EventType::InputContextFocusIn);
        engine.activate(entry, focus);
        const auto expands = [&](const char* app) {
            engine.shellFocusedAppChanged(app);
            const auto before = context->commits().size();
            // The expansion reaches the field with the next key, so the last Space sends it.
            for (const auto sym : {FcitxKey_space, FcitxKey_k, FcitxKey_o, FcitxKey_space, FcitxKey_space}) {
                fcitx::KeyEvent down(context.get(), fcitx::Key(sym), false);
                engine.keyEvent(entry, down);
                fcitx::KeyEvent up(context.get(), fcitx::Key(sym), true);
                engine.keyEvent(entry, up);
            }
            const auto& commits = context->commits();
            return std::any_of(commits.begin() + before, commits.end(), [](const std::string& text) { return text.find("không") != std::string::npos; });
        };

        int  failures = 0;
        auto press    = [&](fcitx::KeySym sym) {
            fcitx::KeyEvent down(context.get(), fcitx::Key(sym), false);
            engine.keyEvent(entry, down);
            fcitx::KeyEvent up(context.get(), fcitx::Key(sym), true);
            engine.keyEvent(entry, up);
        };
        // Keys left in one app are no abbreviation in the next.
        engine.shellFocusedAppChanged("org.gnome.TextEditor.desktop");
        press(FcitxKey_space);
        press(FcitxKey_k);
        press(FcitxKey_o);
        engine.shellFocusedAppChanged("org.gnome.Notes.desktop");
        const auto before = context->commits().size();
        press(FcitxKey_space);
        press(FcitxKey_space);
        if (std::any_of(context->commits().begin() + before, context->commits().end(), [](const std::string& text) { return text.find("không") != std::string::npos; })) {
            std::cerr << "[shell app kept off] keys typed in another app expanded\n";
            ++failures;
        }
        // A field that names its own app keeps what it is typing when the shell's report comes late.
        auto named = std::make_unique<TestInputContext>(&testInstance.instance, "org.gnome.TextEditor", "ibus");
        named->focusIn();
        fcitx::InputContextEvent namedFocus(named.get(), fcitx::EventType::InputContextFocusIn);
        engine.activate(entry, namedFocus);
        const auto namedPress = [&](fcitx::KeySym sym) {
            fcitx::KeyEvent down(named.get(), fcitx::Key(sym), false);
            engine.keyEvent(entry, down);
            fcitx::KeyEvent up(named.get(), fcitx::Key(sym), true);
            engine.keyEvent(entry, up);
        };
        namedPress(FcitxKey_space);
        namedPress(FcitxKey_k);
        namedPress(FcitxKey_o);
        engine.shellFocusedAppChanged("org.gnome.TextEditor.desktop");
        const auto namedBefore = named->commits().size();
        namedPress(FcitxKey_space);
        namedPress(FcitxKey_space);
        if (std::none_of(named->commits().begin() + namedBefore, named->commits().end(), [](const std::string& text) { return text.find("không") != std::string::npos; })) {
            std::cerr << "[shell app kept off] a late report dropped what a named field was typing\n";
            ++failures;
        }
        named.reset();
        context->focusIn();
        engine.activate(entry, focus);

        for (const auto& [app, wanted] :
             std::vector<std::pair<const char*, bool>>{{"org.gnome.TextEditor.desktop", true}, {"game.desktop", false}, {"org.gnome.TextEditor.desktop", true}}) {
            if (expands(app) != wanted) {
                std::cerr << "[shell app kept off] " << app << (wanted ? " should" : " should not") << " expand ko\n";
                ++failures;
            }
        }
        return failures;
    }

    std::string vimLabel(TestInputContext& context) {
        auto list = std::dynamic_pointer_cast<fcitx::CommonCandidateList>(context.inputPanel().candidateList());
        for (int i = 0; list && i < list->totalSize(); ++i) {
            const auto text = list->candidateFromAll(i).text().toString();
            if (text.find("Vim mode") != std::string::npos)
                return text;
        }
        return "no Vim mode item";
    }

    // Vim mode switched on in an unnamed window must not carry over to a later window at the same address.
    int vimModeClosed(const char* testName) {
        configureTestPaths(testName);
        TestInstance        testInstance;
        fcitx::NgoSenEngine engine(&testInstance.instance);
        fcitx::RawConfig    config;
        config.setValueByPath("Mode", "Preedit");
        config.setValueByPath("VietnameseOn", "True");
        config.setValueByPath("InputMethod", "Telex");
        config.setValueByPath("ShowModeVim", "True");
        engine.setConfig(config);
        fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");

        const auto              press = [&](TestInputContext& context, fcitx::KeySym sym) {
            fcitx::KeyEvent down(&context, fcitx::Key(sym), false);
            engine.keyEvent(entry, down);
            fcitx::KeyEvent up(&context, fcitx::Key(sym), true);
            engine.keyEvent(entry, up);
        };
        // Both windows are built in one buffer, so the second gets the first one's address.
        alignas(TestInputContext) unsigned char storage[sizeof(TestInputContext)];
        const auto                              open = [&]() {
            auto* context = new (storage) TestInputContext(&testInstance.instance, "");
            context->focusIn();
            fcitx::InputContextEvent focus(context, fcitx::EventType::InputContextFocusIn);
            engine.activate(entry, focus);
            return context;
        };

        auto* first = open();
        press(*first, FcitxKey_grave);
        press(*first, FcitxKey_v);
        press(*first, FcitxKey_grave);
        const auto shown = vimLabel(*first);
        press(*first, FcitxKey_Escape);
        first->~TestInputContext();
        if (shown.find("on") == std::string::npos) {
            std::cerr << "[vim] Expected Vim mode on in the first window, got " << shown << '\n';
            return 1;
        }

        auto* second = open();
        press(*second, FcitxKey_grave);
        const auto later = vimLabel(*second);
        press(*second, FcitxKey_Escape);
        second->~TestInputContext();
        if (later.find("off") == std::string::npos) {
            std::cerr << "[vim] Expected Vim mode off in a new window at the same address, got " << later << '\n';
            return 1;
        }
        return 0;
    }

} // namespace

int main() {
    return pickAndClose("fcitx5-ngosen-ctx-rule-cleanup", "") + pickAndClose("fcitx5-ngosen-ctx-rule-cleanup", "gnome-shell") +
        pickAndClose("fcitx5-ngosen-ctx-rule-cleanup", "gtk3-im:") + shellAppRules("fcitx5-ngosen-ctx-rule-cleanup-shell") + vimModeClosed("fcitx5-ngosen-ctx-rule-cleanup-vim") +
        shellAppKeptOff("fcitx5-ngosen-ctx-rule-cleanup-kept-off");
}
