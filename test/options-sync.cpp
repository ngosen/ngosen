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
        c.setValueByPath("BackspaceRemovesTone", "True");
        c.setValueByPath("EnableMacro", "False");
        c.setValueByPath("EnableMacroInOffMode", "True");
        c.setValueByPath("CapitalizeMacro", "False");
        c.setValueByPath("ChatShorthand", "True");
        c.setValueByPath("LockWordModifier", "Alt");
        c.setValueByPath("AutoCapitalizeAfterPunctuation", "True");
        c.setValueByPath("DoubleSpaceToPeriod", "True");
        c.setValueByPath("DoubleHyphenToEmDash", "True");
        c.setValueByPath("ShortTelexFinals", "True");
        c.setValueByPath("ShortTelexOnsets", "True");
        c.setValueByPath("ShortTelexToneEnds", "True");
        c.setValueByPath("RawWordAfterSlash", "False");
        c.setValueByPath("GuessDiacritics", "True");
        c.setValueByPath("GuessInTerminals", "True");
        c.setValueByPath("GuessSayings", "True");
        c.setValueByPath("ChatShorthandInTerminals", "True");
        c.setValueByPath("LearnDiacritics", "False");
        c.setValueByPath("PhraseSuggestions", "False");
        c.setValueByPath("MessengerSelectOvertype", "False");
        c.setValueByPath("CopyWaitRecovery", "False");
        c.setValueByPath("FoldReplayReplacement", "False");
        c.setValueByPath("WaitSurroundingEvent", "False");
        c.setValueByPath("WaitSurroundingMinPerKeyMs", "11");
        c.setValueByPath("WaitSurroundingTimeoutMs", "222");
        c.setValueByPath("WaitSurroundingShortMs", "33");
        c.setValueByPath("WaitSurroundingProbeEvery", "6");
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
        check(step + ": BackspaceRemovesTone", o.backspaceRemovesTone == c.backspaceRemovesTone.value());
        check(step + ": EnableMacro", o.enableMacro == c.enableMacro.value());
        check(step + ": EnableMacroInOffMode", o.enableMacroInOffMode == c.enableMacroInOffMode.value());
        check(step + ": CapitalizeMacro", o.capitalizeMacro == c.capitalizeMacro.value());
        check(step + ": ChatShorthand", o.chatShorthand == c.chatShorthand.value());
        check(step + ": ChatShorthandInTerminals", o.chatShorthandInTerminals == c.chatShorthandInTerminals.value());
        check(step + ": AutoCapitalizeAfterPunctuation", o.autoCapitalizeAfterPunctuation == c.autoCapitalizeAfterPunctuation.value());
        check(step + ": CapitalizeStartOfText", o.capitalizeStartOfText == c.autoCapitalizeAfterPunctuation.value());
        check(step + ": DoubleSpaceToPeriod", o.doubleSpaceToPeriod == c.doubleSpaceToPeriod.value());
        check(step + ": DoubleHyphenToEmDash", o.doubleHyphenToEmDash == c.doubleHyphenToEmDash.value());
        check(step + ": ShortTelexFinals", o.shortTelexFinals == c.shortTelexFinals.value());
        check(step + ": ShortTelexOnsets", o.shortTelexOnsets == c.shortTelexOnsets.value());
        check(step + ": ShortTelexToneEnds", o.shortTelexToneEnds == c.shortTelexToneEnds.value());
        check(step + ": RawWordAfterSlash", o.rawWordAfterSlash == c.rawWordAfterSlash.value());
        check(step + ": GuessDiacritics", o.guessDiacritics == c.guessDiacritics.value());
        check(step + ": GuessInTerminals", o.guessInTerminals == c.guessInTerminals.value());
        check(step + ": GuessSayings", o.guessSayings == c.guessSayings.value());
        check(step + ": LearnDiacritics", o.learnDiacritics == c.learnDiacritics.value());
        check(step + ": PhraseSuggestions", o.phraseWords == (c.phraseSuggestions.value() ? 2 : 0));
        check(step + ": MessengerSelectOvertype", o.messengerSelectOvertype == c.messengerSelectOvertype.value());
        check(step + ": CopyWaitRecovery", o.copyWaitRecovery == c.copyWaitRecovery.value());
        check(step + ": FoldReplayReplacement", o.foldReplayReplacement == c.foldReplayReplacement.value());
        check(step + ": WaitSurroundingEvent", o.waitSurroundingEvent == c.waitSurroundingEvent.value());
        check(step + ": WaitSurroundingMinPerKeyMs", o.waitSurroundingMinPerKeyMs == c.waitSurroundingMinPerKeyMs.value());
        check(step + ": WaitSurroundingTimeoutMs", o.waitSurroundingTimeoutMs == c.waitSurroundingTimeoutMs.value());
        check(step + ": WaitSurroundingShortMs", o.waitSurroundingShortMs == c.waitSurroundingShortMs.value());
        check(step + ": WaitSurroundingProbeEvery", o.waitSurroundingProbeEvery == c.waitSurroundingProbeEvery.value());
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

    void checkMergedPairsHaveOneSwitch(fcitx::NgoSenEngine& engine) {
        fcitx::RawConfig description;
        engine.config().dumpDescription(description);
        check("no separate start-of-text switch is described", description.get("ngosenConfig/CapitalizeStartOfText") == nullptr);
        check("no dd switch is described", description.get("ngosenConfig/DdFreeStyle") == nullptr);
        fcitx::RawConfig saved;
        saved.setValueByPath("AutoCapitalizeAfterPunctuation", "True");
        saved.setValueByPath("CapitalizeStartOfText", "False");
        saved.setValueByPath("DdFreeStyle", "False");
        engine.setConfig(saved);
        check("Auto capitalize covers the start of the text", engine.options().capitalizeStartOfText);
        check("an old saved dd switch off still types đ", engine.options().ddFreeStyle);
    }

    void checkEmojiKeysAreFixed(fcitx::NgoSenEngine& engine) {
        fcitx::RawConfig description;
        engine.config().dumpDescription(description);
        check("no emoji key choice is described", description.get("ngosenConfig/EmojiPickKeys") == nullptr);
        check("no emoji count is described", description.get("ngosenConfig/EmojiShown") == nullptr);
        fcitx::RawConfig saved;
        saved.setValueByPath("EmojiPickKeys", "Tab numbers them, then a digit");
        saved.setValueByPath("EmojiShown", "2");
        engine.setConfig(saved);
        check("an old saved key choice picks with ; and Tab", engine.options().emojiPickKeys == ngosen::EmojiPickKeys::SemicolonThenTab);
        check("an old saved count shows five emoji", engine.options().emojiShown == 5);
    }

    void checkLearningAndPhrasesHaveNoLevels(fcitx::NgoSenEngine& engine) {
        fcitx::RawConfig description;
        engine.config().dumpDescription(description);
        check("no keep-as-typed count is described", description.get("ngosenConfig/KeepAfter") == nullptr);
        check("no phrase length is described", description.get("ngosenConfig/WordPhrases") == nullptr);
        check("phrase suggestions are one switch", description.get("ngosenConfig/PhraseSuggestions") != nullptr);
        fcitx::RawConfig saved;
        saved.setValueByPath("KeepAfter", "Three times");
        saved.setValueByPath("WordPhrases", "3 words (experimental)");
        engine.setConfig(saved);
        check("a word is kept as typed after two put-backs", fcitx::timesToKeep(engine.options().keepAfter) == 2);
        check("an old saved phrase length offers two words", engine.options().phraseWords == 2);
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
        check("default DdFreeStyle", o.ddFreeStyle == d.ddFreeStyle);
        check("default BackspaceRemovesTone", o.backspaceRemovesTone == d.backspaceRemovesTone);
        check("default EnableMacro", o.enableMacro == d.enableMacro);
        check("default EnableMacroInOffMode", o.enableMacroInOffMode == d.enableMacroInOffMode);
        check("default CapitalizeMacro", o.capitalizeMacro == d.capitalizeMacro);
        check("default ChatShorthand", o.chatShorthand == d.chatShorthand);
        check("default ChatShorthandInTerminals", o.chatShorthandInTerminals == d.chatShorthandInTerminals);
        check("default LockWordModifier", o.lockWordKey == d.lockWordKey);
        // A new install capitalizes, though the core's own default does not.
        check("default AutoCapitalizeAfterPunctuation", o.autoCapitalizeAfterPunctuation);
        check("default CapitalizeStartOfText", o.capitalizeStartOfText);
        check("default DoubleSpaceToPeriod", o.doubleSpaceToPeriod == d.doubleSpaceToPeriod);
        check("default DoubleHyphenToEmDash", o.doubleHyphenToEmDash == d.doubleHyphenToEmDash);
        check("default ShortTelexFinals", o.shortTelexFinals == d.shortTelexFinals);
        check("default ShortTelexOnsets", o.shortTelexOnsets == d.shortTelexOnsets);
        check("default ShortTelexToneEnds", o.shortTelexToneEnds == d.shortTelexToneEnds);
        check("default RawWordAfterSlash", o.rawWordAfterSlash == d.rawWordAfterSlash);
        check("default GuessDiacritics", o.guessDiacritics == d.guessDiacritics);
        check("default GuessFixStrength", o.guessFixStrength == d.guessFixStrength);
        check("default GuessInTerminals", o.guessInTerminals == d.guessInTerminals);
        check("default GuessSayings", o.guessSayings == d.guessSayings);
        check("default LearnDiacritics", o.learnDiacritics == d.learnDiacritics);
        check("default KeepAfter", o.keepAfter == d.keepAfter);
        check("default WordPhrases", o.phraseWords == d.phraseWords);
        check("default RetypeAfterSwitch", o.retypeAfterSwitch == d.retypeAfterSwitch);
        check("default WideFixing", o.wideFixing == d.wideFixing);
        check("default RetoneSelection", o.retoneSelection == d.retoneSelection);
        check("default MessengerSelectOvertype", o.messengerSelectOvertype == d.messengerSelectOvertype);
        check("default CopyWaitRecovery", o.copyWaitRecovery == d.copyWaitRecovery);
        check("default FoldReplayReplacement", o.foldReplayReplacement == d.foldReplayReplacement);
        check("default WaitSurroundingEvent", o.waitSurroundingEvent == d.waitSurroundingEvent);
        check("default WaitSurroundingMinPerKeyMs", o.waitSurroundingMinPerKeyMs == d.waitSurroundingMinPerKeyMs);
        check("default WaitSurroundingTimeoutMs", o.waitSurroundingTimeoutMs == d.waitSurroundingTimeoutMs);
        check("default WaitSurroundingShortMs", o.waitSurroundingShortMs == d.waitSurroundingShortMs);
        check("default WaitSurroundingProbeEvery", o.waitSurroundingProbeEvery == d.waitSurroundingProbeEvery);
    }

} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-options-sync");
    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    checkMatches("defaults", engine);
    checkCoreDefaults(engine.options());
    checkLearningAndPhrasesHaveNoLevels(engine);
    checkFixingHasOneSwitch(engine);
    checkMergedPairsHaveOneSwitch(engine);
    checkEmojiKeysAreFixed(engine);
    check("the chat abbreviations load", engine.chatShorthand() != 0);

    engine.setConfig(changedConfig());
    check("the changed values took effect",
          engine.config().inputMethod.value() == "VNI" && engine.config().waitSurroundingTimeoutMs.value() == 222 &&
              engine.config().lockWordModifier.value() == fcitx::LockWordModifier::Alt && engine.options().phraseWords == 0);
    checkMatches("settings window", engine);

    // A backup or a settings window from before the update writes values it knew then.
    fcitx::RawConfig older;
    older.setValueByPath("WordPhrases", "Off");
    older.setValueByPath("SettingsVersion", "3");
    engine.setConfig(older);
    check("phrases turned off in an old window stay off", !engine.config().phraseSuggestions.value());
    fcitx::RawConfig olderOn;
    olderOn.setValueByPath("WordPhrases", "2 words");
    engine.setConfig(olderOn);
    check("phrases turned on in an old window come back", engine.config().phraseSuggestions.value());
    fcitx::RawConfig startOnly;
    startOnly.setValueByPath("AutoCapitalizeAfterPunctuation", "False");
    startOnly.setValueByPath("CapitalizeStartOfText", "True");
    engine.setConfig(startOnly);
    check("a restored start-of-text switch turns Auto capitalize on", engine.config().autoCapitalizeAfterPunctuation.value());
    check("a restore keeps the engine settings version, got " + std::to_string(*engine.config().settingsVersion), *engine.config().settingsVersion == 9);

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
    check("input method menu exists", methodMenu != nullptr && methodMenu->menu() != nullptr && methodMenu->menu()->actions().size() == 2);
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
