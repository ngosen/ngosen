// SPDX-License-Identifier: GPL-3.0-or-later
//
// The tray menu has seven entries, one of them only for an app with a name of its own. A choice
// entry names the current choice, since GNOME's kimpanel shows no check marks.
#include "ngosen-engine.h"
#include <fstream>
#include "ngosen-utils.h"
#include "test-input-context.h"

#include <fcitx/action.h>
#include <fcitx/menu.h>
#include <fcitx/statusarea.h>

#include <iostream>
#include <string>
#include <vector>

namespace {

    int  failures = 0;

    void check(const std::string& step, bool ok) {
        if (!ok) {
            std::cerr << "FAIL: " << step << '\n';
            ++failures;
        }
    }

    std::vector<std::string> menu(TestInputContext& context) {
        std::vector<std::string> names;
        for (auto* action : context.statusArea().actions(fcitx::StatusGroup::InputMethod))
            names.push_back(action->name());
        return names;
    }

    fcitx::Action* entryNamed(TestInputContext& context, const std::string& name) {
        for (auto* action : context.statusArea().actions(fcitx::StatusGroup::InputMethod))
            if (action->name() == name)
                return action;
        return nullptr;
    }

    std::vector<std::string> choices(TestInputContext& context, fcitx::Action& entry) {
        std::vector<std::string> labels;
        for (auto* action : entry.menu()->actions())
            labels.push_back(action->shortText(&context));
        return labels;
    }

} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-tray-menu-items");
    std::ofstream(std::string(getenv("XDG_CONFIG_HOME")) + "/fcitx5/conf/ngosen.conf") << R"(SettingsVersion=2
ShowMenuCharset=False
AutoCapitalizeAfterPunctuation=True
CapitalizeMacro=False
AutoNonVnRestore=False
EnableDictionary=True
)";
    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);

    TestInputContext    context(&testInstance.instance);
    context.focusIn();
    fcitx::InputMethodEntry  entry("ngosen", "Ngó Sen", "vi", "ngosen");
    fcitx::InputContextEvent in(&context, fcitx::EventType::InputContextFocusIn);
    engine.activate(entry, in);

    // The way into Vietnamese without the toggle key: the first entry, marked like the switches.
    check("the Vietnamese entry comes first", !menu(context).empty() && menu(context).front() == "ngosen-vietnamese");
    auto* vietnamese = entryNamed(context, "ngosen-vietnamese");
    check("the Vietnamese entry starts off", vietnamese && vietnamese->shortText(&context) == "✖ Vietnamese");
    if (vietnamese) {
        vietnamese->activate(&context);
        check("a click turns Vietnamese on", ::realMode.load() != fcitx::NgoSenMode::Off);
        check("a click marks the entry", vietnamese->shortText(&context) == "✔ Vietnamese");
        // Clicked with no field focused, it switches the mode new apps start in.
        vietnamese->activate(nullptr);
        check("a click with no field turns Vietnamese off", ::realMode.load() == fcitx::NgoSenMode::Off);
        check("a click with no field marks the entry", vietnamese->shortText(&context) == "✖ Vietnamese");
        vietnamese->activate(&context);
        // Turning Vietnamese off another way unmarks the entry too.
        for (auto sym : {FcitxKey_grave, FcitxKey_e}) {
            fcitx::KeyEvent down(&context, fcitx::Key(sym), false);
            engine.keyEvent(entry, down);
            fcitx::KeyEvent up(&context, fcitx::Key(sym), true);
            engine.keyEvent(entry, up);
        }
        check("picking Off in the mode menu turns Vietnamese off", ::realMode.load() == fcitx::NgoSenMode::Off);
        check("picking Off in the mode menu unmarks the entry", vietnamese->shortText(&context) == "✖ Vietnamese");
        vietnamese->activate(&context);
    }

    auto* inputMethod = entryNamed(context, "ngosen-input-method");
    check("the entry names the input method", inputMethod && inputMethod->shortText(&context) == "Input Method (Telex)");
    check("the current input method is marked", inputMethod && choices(context, *inputMethod) == std::vector<std::string>{"✔ Telex", "VNI", "BiAn"});
    if (inputMethod) {
        inputMethod->menu()->actions().at(1)->activate(&context);
        check("picking VNI renames the entry", inputMethod->shortText(&context) == "Input Method (VNI)");
        check("picking VNI moves the mark", choices(context, *inputMethod) == std::vector<std::string>{"Telex", "✔ VNI", "BiAn"});
    }
    auto* charset = entryNamed(context, "ngosen-charset");
    check("the entry names the charset", charset && charset->shortText(&context) == "Charset (Unicode)");

    // A switch entry keeps its name and carries its state, before and after a click.
    auto* macro = entryNamed(context, "ngosen-macro");
    check("the macro entry starts on", macro && macro->menu() == nullptr && macro->shortText(&context) == "✔ Macro");
    if (macro) {
        macro->activate(&context);
        check("a click turns macros off", !engine.config().enableMacro.value());
        check("a click marks the new state", macro->shortText(&context) == "✖ Macro");
        macro->activate(&context);
    }

    // Kimpanel sends an entry as "key:text:icon:..." and splits it on every colon.
    bool colonFree = true;
    for (auto* action : context.statusArea().actions(fcitx::StatusGroup::InputMethod)) {
        colonFree = colonFree && action->shortText(&context).find(':') == std::string::npos;
        if (action->menu())
            for (const auto& label : choices(context, *action))
                colonFree = colonFree && label.find(':') == std::string::npos;
    }
    check("no menu text has a colon", colonFree);

    const std::vector<std::string> all{"ngosen-vietnamese", "ngosen-input-method", "ngosen-charset", "ngosen-macro", "ngosen-save-log", "ngosen-app-settings", "ngosen-settings"};
    // The settings file hides the charset, as an older version allowed.
    check("the menu has its seven entries in order", menu(context) == all);

    engine.activate(entry, in);
    check("filling the menu again repeats no entry", menu(context) == all);

    std::vector<std::string> unnamed = all;
    unnamed.erase(unnamed.end() - 2);
    for (const char* name : {"", "python3.12", "main.py", "fcitx5-ngosen-settings", "io.github.ngosen.NgoSen.Settings", "window:7"}) {
        TestInputContext other(&testInstance.instance, name);
        other.focusIn();
        fcitx::InputContextEvent focus(&other, fcitx::EventType::InputContextFocusIn);
        engine.activate(entry, focus);
        check(std::string("no entry for the app in '") + name + "'", menu(other) == unnamed);
    }

    // GNOME may name the app only after its field got the menu.
    TestInputContext late(&testInstance.instance, "gnome-shell", "ibus");
    late.focusIn();
    fcitx::InputContextEvent lateFocus(&late, fcitx::EventType::InputContextFocusIn);
    engine.activate(entry, lateFocus);
    check("no entry before GNOME names the app", menu(late) == unnamed);
    engine.shellFocusedAppChanged("org.gnome.TextEditor.desktop");
    check("the entry comes with the app's name", menu(late) == all);
    engine.shellFocusedAppChanged("");
    check("the entry goes with the app's name", menu(late) == unnamed);

    const auto& config = engine.config();
    check("settings that had an entry keep their values",
          *config.autoCapitalizeAfterPunctuation && !*config.capitalizeMacro && !*config.autoNonVnRestore && *config.enableDictionary);

    return failures == 0 ? 0 : 1;
}
