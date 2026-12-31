// SPDX-License-Identifier: GPL-3.0-or-later
//
// The typing logic reads ngosen::Options, a copy of ngosen.conf. Every way the configuration changes
// (settings window, a menu toggle, the charset menu) must update that copy.
#include "ngosen-engine.h"
#include "test-input-context.h"

#include <fcitx/action.h>
#include <fcitx/menu.h>
#include <fcitx/userinterfacemanager.h>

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

    // Every option set away from its default, so a field left uncopied keeps its old value.
    fcitx::RawConfig changedConfig() {
        fcitx::RawConfig c;
        c.setValueByPath("InputMethod", "VNI");
        c.setValueByPath("ConvertFrom", "VNI Windows");
        c.setValueByPath("ConvertTo", "VIQR");
        c.setValueByPath("ConvertCase", "Title Case");
        c.setValueByPath("ConvertStripDiacritics", "True");
        c.setValueByPath("ModernStyle", "False");
        c.setValueByPath("FreeMarking", "False");
        c.setValueByPath("W2U", "Everywhere");
        c.setValueByPath("BracketTransform", "Non-Start");
        c.setValueByPath("TimeFormat", "%H:%M:%S");
        c.setValueByPath("DateFormat", "%Y-%m-%d");
        c.setValueByPath("AutoNonVnRestore", "False");
        c.setValueByPath("PreferEnglish", "True");
        c.setValueByPath("DropExtraKeys", "False");
        c.setValueByPath("EnableMacro", "False");
        c.setValueByPath("EnableMacroInOffMode", "True");
        c.setValueByPath("CapitalizeMacro", "False");
        c.setValueByPath("ChatShorthand", "True");
        c.setValueByPath("LockWordModifier", "Alt");
        c.setValueByPath("AutoCapitalizeAfterPunctuation", "True");
        c.setValueByPath("CapitalizeStartOfText", "False");
        c.setValueByPath("DoubleSpaceToPeriod", "True");
        c.setValueByPath("DoubleHyphenToEmDash", "True");
        c.setValueByPath("ShortFinals", "True");
        c.setValueByPath("ShortOnsets", "True");
        c.setValueByPath("RawWordAfterSlash", "False");
        c.setValueByPath("FixMisspellings", "False");
        c.setValueByPath("GuessDiacritics", "True");
        c.setValueByPath("GuessInTerminals", "True");
        c.setValueByPath("ChatShorthandInTerminals", "True");
        c.setValueByPath("LearnDiacritics", "False");
        return c;
    }

    void checkMatches(const std::string& step, const fcitx::NgoSenEngine& engine) {
        const auto& c = engine.config();
        const auto& o = engine.options();
        check(step + ": InputMethod", o.inputMethod == c.inputMethod.value());
        check(step + ": OutputCharset", o.outputCharset == c.outputCharset.value());
        check(step + ": ConvertFrom", o.convertFrom == c.convertFrom.value());
        check(step + ": ConvertTo", o.convertTo == c.convertTo.value());
        check(step + ": ConvertCase", o.convertCase == static_cast<int>(c.convertCase.value()));
        check(step + ": ConvertStripDiacritics", o.convertStripDiacritics == c.convertStripDiacritics.value());
        check(step + ": ModernStyle", o.modernStyle == c.modernStyle.value());
        check(step + ": FreeMarking", o.freeMarking == c.freeMarking.value());
        check(step + ": W2U", o.w2u == static_cast<int>(c.w2u.value()));
        check(step + ": BracketTransform", o.bracketTransform == static_cast<int>(c.bracketTransform.value()));
        check(step + ": TimeFormat", o.timeFormat == c.timeFormat.value());
        check(step + ": DateFormat", o.dateFormat == c.dateFormat.value());
        check(step + ": AutoNonVnRestore", o.autoNonVnRestore == c.autoNonVnRestore.value());
        check(step + ": DropExtraKeys", o.dropExtraKeys == c.dropExtraKeys.value());
        check(step + ": PreferEnglish", o.preferEnglish == c.preferEnglish.value());
        check(step + ": EnableMacro", o.enableMacro == c.enableMacro.value());
        check(step + ": EnableMacroInOffMode", o.enableMacroInOffMode == c.enableMacroInOffMode.value());
        check(step + ": CapitalizeMacro", o.capitalizeMacro == c.capitalizeMacro.value());
        check(step + ": ChatShorthand", o.chatShorthand == c.chatShorthand.value());
        check(step + ": ChatShorthandInTerminals", o.chatShorthandInTerminals == c.chatShorthandInTerminals.value());
        check(step + ": AutoCapitalizeAfterPunctuation", o.autoCapitalizeAfterPunctuation == c.autoCapitalizeAfterPunctuation.value());
        check(step + ": CapitalizeStartOfText", o.capitalizeStartOfText == c.capitalizeStartOfText.value());
        check(step + ": DoubleSpaceToPeriod", o.doubleSpaceToPeriod == c.doubleSpaceToPeriod.value());
        check(step + ": DoubleHyphenToEmDash", o.doubleHyphenToEmDash == c.doubleHyphenToEmDash.value());
        check(step + ": ShortFinals", o.shortFinals == c.shortFinals.value());
        check(step + ": ShortOnsets", o.shortOnsets == c.shortOnsets.value());
        check(step + ": BiAnLevel", o.bianLevel == c.bianLevel.value());
        check(step + ": BiAnHints", static_cast<int>(o.bianHints) == static_cast<int>(c.bianHints.value()));
        check(step + ": BiAnHintShorter", o.bianHintShorter == c.bianHintShorter.value());
        check(step + ": BiAnMendTone", o.bianMendTone == c.bianMendTone.value());
        check(step + ": BiAnWriteY", o.bianWriteY == c.bianWriteY.value());
        check(step + ": RawWordAfterSlash", o.rawWordAfterSlash == c.rawWordAfterSlash.value());
        check(step + ": FixMisspellings", o.fixMisspellings == c.fixMisspellings.value());
        check(step + ": GuessDiacritics", o.guessDiacritics == c.guessDiacritics.value());
        check(step + ": GuessInTerminals", o.guessInTerminals == c.guessInTerminals.value());
        check(step + ": LearnDiacritics", o.learnDiacritics == c.learnDiacritics.value());
        const auto lock = c.lockWordModifier.value();
        const auto want = lock == fcitx::LockWordModifier::Shift ? ngosen::LockWordKey::Shift :
            lock == fcitx::LockWordModifier::Ctrl                ? ngosen::LockWordKey::Ctrl :
            lock == fcitx::LockWordModifier::Alt                 ? ngosen::LockWordKey::Alt :
                                                                   ngosen::LockWordKey::None;
        check(step + ": LockWordModifier", o.lockWordKey == want);
    }

    // Fixing is one switch: a config saved with the old level and wide fixing off still fixes at full strength.
    void checkFixingHasOneSwitch(fcitx::NgoSenEngine& engine) {
        fcitx::RawConfig description;
        engine.config().dumpDescription(description);
        check("no fixing level is described", description.get("ngosenConfig/GuessFixStrength") == nullptr);
        check("no wide fixing switch is described", description.get("ngosenConfig/WideFixing") == nullptr);
        fcitx::RawConfig saved;
        saved.setValueByPath("GuessFixStrength", "Cautious");
        saved.setValueByPath("WideFixing", "False");
        engine.setConfig(saved);
        check("an old saved level fixes strongly", engine.options().guessFixStrength == 2);
        check("old saved wide fixing off fixes widely", engine.options().wideFixing);
    }

    void checkDdHasNoSwitch(fcitx::NgoSenEngine& engine) {
        fcitx::RawConfig description;
        engine.config().dumpDescription(description);
        check("no dd switch is described", description.get("ngosenConfig/DdFreeStyle") == nullptr);
        fcitx::RawConfig saved;
        saved.setValueByPath("DdFreeStyle", "False");
        engine.setConfig(saved);
        check("an old saved dd switch off still types đ", engine.options().ddFreeStyle);
    }

    void checkLearningHasNoLevels(fcitx::NgoSenEngine& engine) {
        fcitx::RawConfig description;
        engine.config().dumpDescription(description);
        check("no keep-as-typed count is described", description.get("ngosenConfig/KeepAfter") == nullptr);
        fcitx::RawConfig saved;
        saved.setValueByPath("KeepAfter", "Three times");
        engine.setConfig(saved);
        check("a word is kept as typed after two put-backs", fcitx::timesToKeep(engine.options().keepAfter) == 2);
    }

    // Settings files and backups from older versions still hold these.
    void checkRetiredTimingOptionsAreIgnored(fcitx::NgoSenEngine& engine) {
        fcitx::RawConfig old;
        for (const char* key : {"WaitSurroundingEvent", "MessengerSelectOvertype", "CopyWaitRecovery", "FoldReplayReplacement"})
            old.setValueByPath(key, "False");
        for (const char* key : {"WaitSurroundingTimeoutMs", "WaitSurroundingShortMs", "WaitSurroundingProbeEvery", "WaitSurroundingMinPerKeyMs"})
            old.setValueByPath(key, "7");
        engine.setConfig(old);
        const auto&           o = engine.options();
        const ngosen::Options d;
        check("old switches for deleting through the app are ignored",
              o.waitSurroundingEvent == d.waitSurroundingEvent && o.messengerSelectOvertype == d.messengerSelectOvertype && o.copyWaitRecovery == d.copyWaitRecovery &&
                  o.foldReplayReplacement == d.foldReplayReplacement);
        check("old waits are ignored",
              o.waitSurroundingTimeoutMs == d.waitSurroundingTimeoutMs && o.waitSurroundingShortMs == d.waitSurroundingShortMs &&
                  o.waitSurroundingProbeEvery == d.waitSurroundingProbeEvery && o.waitSurroundingMinPerKeyMs == d.waitSurroundingMinPerKeyMs);
    }

    // A fresh engine must start from the core's defaults, which other frontends use as they are.
    void checkCoreDefaults(const ngosen::Options& o) {
        const ngosen::Options d;
        check("default InputMethod", o.inputMethod == d.inputMethod);
        check("default OutputCharset", o.outputCharset == d.outputCharset);
        check("default ConvertFrom", o.convertFrom == d.convertFrom);
        check("default ConvertTo", o.convertTo == d.convertTo);
        check("default ConvertCase", o.convertCase == d.convertCase);
        check("default ConvertStripDiacritics", o.convertStripDiacritics == d.convertStripDiacritics);
        check("default ModernStyle", o.modernStyle == d.modernStyle);
        check("default FreeMarking", o.freeMarking == d.freeMarking);
        check("default W2U", o.w2u == d.w2u);
        check("default BracketTransform", o.bracketTransform == d.bracketTransform);
        check("default TimeFormat", o.timeFormat == d.timeFormat);
        check("default DateFormat", o.dateFormat == d.dateFormat);
        check("default AutoNonVnRestore", o.autoNonVnRestore == d.autoNonVnRestore);
        check("default DropExtraKeys", o.dropExtraKeys == d.dropExtraKeys);
        check("default PreferEnglish", o.preferEnglish == d.preferEnglish);
        check("default DdFreeStyle", o.ddFreeStyle == d.ddFreeStyle);
        check("default BackspaceRemovesTone", o.backspaceRemovesTone == d.backspaceRemovesTone);
        check("default EnableMacro", o.enableMacro == d.enableMacro);
        check("default EnableMacroInOffMode", o.enableMacroInOffMode == d.enableMacroInOffMode);
        check("default CapitalizeMacro", o.capitalizeMacro == d.capitalizeMacro);
        check("default ChatShorthand", o.chatShorthand == d.chatShorthand);
        check("default ChatShorthandInTerminals", o.chatShorthandInTerminals == d.chatShorthandInTerminals);
        check("default LockWordModifier", o.lockWordKey == d.lockWordKey);
        check("default AutoCapitalizeAfterPunctuation", o.autoCapitalizeAfterPunctuation == d.autoCapitalizeAfterPunctuation);
        check("default CapitalizeStartOfText", o.capitalizeStartOfText == d.capitalizeStartOfText);
        check("default DoubleSpaceToPeriod", o.doubleSpaceToPeriod == d.doubleSpaceToPeriod);
        check("default DoubleHyphenToEmDash", o.doubleHyphenToEmDash == d.doubleHyphenToEmDash);
        check("default ShortFinals", o.shortFinals == d.shortFinals);
        check("default ShortOnsets", o.shortOnsets == d.shortOnsets);
        check("default BiAnLevel", o.bianLevel == d.bianLevel);
        check("default BiAnHints", o.bianHints == d.bianHints);
        check("default BiAnHintShorter", o.bianHintShorter == d.bianHintShorter);
        check("default BiAnMendTone", o.bianMendTone == d.bianMendTone);
        check("default BiAnWriteY", o.bianWriteY == d.bianWriteY);
        check("default RawWordAfterSlash", o.rawWordAfterSlash == d.rawWordAfterSlash);
        check("default FixMisspellings", o.fixMisspellings == d.fixMisspellings);
        check("default GuessDiacritics", o.guessDiacritics == d.guessDiacritics);
        check("default GuessFixStrength", o.guessFixStrength == d.guessFixStrength);
        check("default GuessInTerminals", o.guessInTerminals == d.guessInTerminals);
        check("default LearnDiacritics", o.learnDiacritics == d.learnDiacritics);
        check("default KeepAfter", o.keepAfter == d.keepAfter);
        check("default RetypeAfterSwitch", o.retypeAfterSwitch == d.retypeAfterSwitch);
        check("default WideFixing", o.wideFixing == d.wideFixing);
        check("default RetoneSelection", o.retoneSelection == d.retoneSelection);
    }

} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-options-sync");
    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    checkMatches("defaults", engine);
    checkCoreDefaults(engine.options());
    checkLearningHasNoLevels(engine);
    checkFixingHasOneSwitch(engine);
    checkDdHasNoSwitch(engine);
    checkRetiredTimingOptionsAreIgnored(engine);
    check("the chat abbreviations load", engine.chatShorthand() != 0);

    engine.setConfig(changedConfig());
    check("the changed values took effect", engine.config().inputMethod.value() == "VNI" && engine.config().lockWordModifier.value() == fcitx::LockWordModifier::Alt);
    checkMatches("settings window", engine);

    // A backup or a settings window from before the update writes values it knew then.
    fcitx::RawConfig older;
    older.setValueByPath("SettingsVersion", "3");
    engine.setConfig(older);
    fcitx::RawConfig startOnly;
    startOnly.setValueByPath("AutoCapitalizeAfterPunctuation", "False");
    startOnly.setValueByPath("CapitalizeStartOfText", "True");
    engine.setConfig(startOnly);
    check("line capitals work without sentence capitals", engine.options().capitalizeStartOfText && !engine.options().autoCapitalizeAfterPunctuation);
    for (const char* version : {"", "5", "15"}) {
        fcitx::RawConfig sentencesOnly;
        if (*version != 0)
            sentencesOnly.setValueByPath("SettingsVersion", version);
        sentencesOnly.setValueByPath("CapitalizeStartOfText", "False");
        engine.setConfig(sentencesOnly);
        sentencesOnly.remove("CapitalizeStartOfText");
        sentencesOnly.setValueByPath("AutoCapitalizeAfterPunctuation", "True");
        engine.setConfig(sentencesOnly);
        check(std::string("sentence capitals from version ") + version + " leave line capitals alone", !engine.options().capitalizeStartOfText);
    }
    for (const char* both : {"False", "True"}) {
        fcitx::RawConfig oneSwitch;
        oneSwitch.setValueByPath("SettingsVersion", "14");
        oneSwitch.setValueByPath("AutoCapitalizeAfterPunctuation", both);
        engine.setConfig(oneSwitch);
        check(std::string("a backup from when one switch covered both restores both as ") + both, engine.options().capitalizeStartOfText == (std::string(both) == "True"));
    }
    check("a restore keeps the engine settings version, got " + std::to_string(*engine.config().settingsVersion), *engine.config().settingsVersion == 15);

    TestInputContext context(&testInstance.instance);
    auto&            ui    = testInstance.instance.userInterfaceManager();
    auto*            macro = ui.lookupAction("ngosen-macro");
    check("macro toggle exists", macro != nullptr);
    if (macro != nullptr) {
        const bool before = engine.options().enableMacro;
        macro->activate(&context);
        check("menu toggle flips the copy", engine.options().enableMacro != before);
        checkMatches("menu toggle", engine);
    }

    auto* charsetMenu = ui.lookupAction("ngosen-charset");
    check("charset menu exists", charsetMenu != nullptr && charsetMenu->menu() != nullptr);
    if (charsetMenu != nullptr && charsetMenu->menu() != nullptr) {
        const std::string before = engine.options().outputCharset;
        for (auto* action : charsetMenu->menu()->actions()) {
            if (action->name() != "ngosen-charset-" + before) {
                action->activate(&context);
                break;
            }
        }
        check("charset menu changes the copy", engine.options().outputCharset != before);
        checkMatches("charset menu", engine);
    }

    auto* methodMenu = ui.lookupAction("ngosen-input-method");
    check("input method menu exists", methodMenu != nullptr && methodMenu->menu() != nullptr && methodMenu->menu()->actions().size() == 3);
    auto* telex = dynamic_cast<fcitx::SimpleAction*>(ui.lookupAction("ngosen-input-method-Telex"));
    auto* vni   = dynamic_cast<fcitx::SimpleAction*>(ui.lookupAction("ngosen-input-method-VNI"));
    check("input method menu lists Telex and VNI", telex != nullptr && vni != nullptr);
    if (telex != nullptr && vni != nullptr) {
        check("the current method is marked", vni->shortText(&context) == "✔ VNI" && telex->shortText(&context) == "Telex");
        telex->activate(&context);
        check("input method menu changes the copy", engine.options().inputMethod == "Telex");
        check("the picked method is marked", telex->shortText(&context) == "✔ Telex" && vni->shortText(&context) == "VNI");
        checkMatches("input method menu", engine);
    }

    return failures == 0 ? 0 : 1;
}
