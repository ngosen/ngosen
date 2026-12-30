// SPDX-License-Identifier: GPL-3.0-or-later
//
// Keys typed in English, in Ngó Sen or in another input method, are offered for retyping when
// Vietnamese comes on, unless focus left the field or a click moved the cursor in between.
#include "ngosen-engine.h"
#include "ngosen-utils.h"
#include "test-input-context.h"

#include <algorithm>
#include <fcitx/candidatelist.h>

#include <iostream>
#include <memory>
#include <string>

namespace {

    int  failures = 0;

    void check(bool ok, const std::string& what, const std::string& actual) {
        if (!ok) {
            std::cerr << "FAIL: " << what << "\n  got: " << actual << '\n';
            ++failures;
        }
    }

    // Through the instance, as the app sends it, so the engine sees it only from its watcher.
    void typeWhileOff(TestInputContext& context, const std::string& text) {
        for (const char c : text) {
            fcitx::KeyEvent down(&context, fcitx::Key(static_cast<fcitx::KeySym>(c)), false);
            context.keyEvent(down);
            fcitx::KeyEvent up(&context, fcitx::Key(static_cast<fcitx::KeySym>(c)), true);
            context.keyEvent(up);
        }
    }

    // The key watcher sees the switch key like any other key.
    void pressSwitchKey(TestInputContext& context, const char* key = "Control+space") {
        fcitx::KeyEvent down(&context, fcitx::Key(key), false);
        context.keyEvent(down);
        fcitx::KeyEvent up(&context, fcitx::Key(key), true);
        context.keyEvent(up);
    }

    std::string switchToNgosen(fcitx::NgoSenEngine& engine, const fcitx::InputMethodEntry& entry, TestInputContext& context) {
        fcitx::InputContextEvent event(&context, fcitx::EventType::InputContextSwitchInputMethod);
        engine.activate(entry, event);
        auto list = context.inputPanel().candidateList();
        if (!list || list->size() == 0)
            return "(no offer)";
        return list->candidate(0).text().toString();
    }

    // Straight to the engine, as fcitx5 sends keys to Ngó Sen while it types English.
    void typeInEnglish(fcitx::NgoSenEngine& engine, const fcitx::InputMethodEntry& entry, TestInputContext& context, const std::string& text) {
        for (const char c : text) {
            fcitx::KeyEvent down(&context, fcitx::Key(static_cast<fcitx::KeySym>(c)), false);
            engine.keyEvent(entry, down);
            fcitx::KeyEvent up(&context, fcitx::Key(static_cast<fcitx::KeySym>(c)), true);
            engine.keyEvent(entry, up);
        }
    }

    std::string offerShown(TestInputContext& context) {
        auto list = context.inputPanel().candidateList();
        if (!list || list->size() == 0)
            return "(no offer)";
        return list->candidate(0).text().toString();
    }

    std::string pressCtrlShift(fcitx::NgoSenEngine& engine, const fcitx::InputMethodEntry& entry, TestInputContext& context) {
        const fcitx::KeyStates ctrl{fcitx::KeyState::Ctrl};
        const fcitx::KeyStates both{fcitx::KeyState::Ctrl, fcitx::KeyState::Shift};
        for (const auto& [key, release] : {std::pair{fcitx::Key(FcitxKey_Control_L), false},
                                           {fcitx::Key(FcitxKey_Shift_L, ctrl), false},
                                           {fcitx::Key(FcitxKey_Shift_L, both), true},
                                           {fcitx::Key(FcitxKey_Control_L, ctrl), true}}) {
            fcitx::KeyEvent event(&context, key, release);
            engine.keyEvent(entry, event);
        }
        auto list = context.inputPanel().candidateList();
        if (!list || list->size() == 0)
            return "(no offer)";
        return list->candidate(0).text().toString();
    }

} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-retype-after-switch");
    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    fcitx::RawConfig    config;
    config.setValueByPath("Mode", "Sen");
    config.setValueByPath("VietnameseOn", "True");
    config.setValueByPath("InputMethod", "Telex");
    engine.setConfig(config);
    fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");

    auto                    context = std::make_unique<TestInputContext>(&testInstance.instance, "gedit");
    // Like a GTK field: Ngó Sen can delete through the surrounding text.
    context->setCapabilityFlags(fcitx::CapabilityFlag::SurroundingText);
    context->focusIn();
    typeWhileOff(*context, "abc tieengs vieetj");
    std::string offer = switchToNgosen(engine, entry, *context);
    check(offer == "abc tieengs vieetj → abc tiếng việt", "switching on offers the text typed before", offer);

    fcitx::InputContextEvent away(context.get(), fcitx::EventType::InputContextSwitchInputMethod);
    engine.deactivate(entry, away);
    typeWhileOff(*context, "abc tieengs vieetj");
    pressSwitchKey(*context);
    offer = switchToNgosen(engine, entry, *context);
    check(offer == "abc tieengs vieetj → abc tiếng việt", "the switch key keeps the text typed before", offer);

    fcitx::RawConfig hotkeys;
    hotkeys.setValueByPath("Hotkey/TriggerKeys/0", "Super+space");
    testInstance.instance.globalConfig().load(hotkeys, true);
    engine.deactivate(entry, away);
    typeWhileOff(*context, "abc tieengs vieetj");
    pressSwitchKey(*context, "Super+space");
    offer = switchToNgosen(engine, entry, *context);
    check(offer == "abc tieengs vieetj → abc tiếng việt", "a switch key set in fcitx5 keeps the text typed before", offer);

    engine.deactivate(entry, away);
    typeWhileOff(*context, "vieetj");
    context->focusOut();
    context->focusIn();
    offer = switchToNgosen(engine, entry, *context);
    check(offer == "(no offer)", "focus leaving the field drops the text", offer);

    // Ngó Sen alone in the group: English is its own, and its toggle key offers the retype.
    fcitx::RawConfig english;
    english.setValueByPath("VietnameseOn", "False");
    engine.setConfig(english);
    auto field = std::make_unique<TestInputContext>(&testInstance.instance, "kate");
    field->setCapabilityFlags(fcitx::CapabilityFlag::SurroundingText);
    field->focusIn();
    fcitx::InputContextEvent focus(field.get(), fcitx::EventType::InputContextFocusIn);
    engine.activate(entry, focus);
    typeInEnglish(engine, entry, *field, "abc tieengs vieetj");
    offer = pressCtrlShift(engine, entry, *field);
    check(offer == "abc tieengs vieetj → abc tiếng việt", "the toggle key offers the text typed in English", offer);

    pressCtrlShift(engine, entry, *field);
    typeInEnglish(engine, entry, *field, "tieengs ");
    g_mouse_clicked.store(true);
    typeInEnglish(engine, entry, *field, "a");
    offer = pressCtrlShift(engine, entry, *field);
    check(offer == "(no offer)", "a click in English drops the text typed before it", offer);

    // Upgrades keep Ctrl+Space, which switches while Ctrl is still down.
    fcitx::RawConfig ctrlSpace;
    ctrlSpace.setValueByPath("ToggleKey/0", "Control+space");
    ctrlSpace.setValueByPath("VietnameseOn", "False");
    engine.setConfig(ctrlSpace);
    auto writer = std::make_unique<TestInputContext>(&testInstance.instance, "kwrite");
    writer->setCapabilityFlags(fcitx::CapabilityFlag::SurroundingText);
    writer->focusIn();
    fcitx::InputContextEvent writerFocus(writer.get(), fcitx::EventType::InputContextFocusIn);
    engine.activate(entry, writerFocus);
    typeInEnglish(engine, entry, *writer, "abc tieengs vieetj");
    const fcitx::KeyStates ctrl{fcitx::KeyState::Ctrl};
    fcitx::KeyEvent        ctrlDown(writer.get(), fcitx::Key(FcitxKey_Control_L), false);
    engine.keyEvent(entry, ctrlDown);
    fcitx::KeyEvent spaceDown(writer.get(), fcitx::Key(FcitxKey_space, ctrl), false);
    engine.keyEvent(entry, spaceDown);
    fcitx::KeyEvent spaceUp(writer.get(), fcitx::Key(FcitxKey_space, ctrl), true);
    engine.keyEvent(entry, spaceUp);
    check(offerShown(*writer) == "(no offer)", "Ctrl+Space waits for Ctrl to come up before offering", offerShown(*writer));
    fcitx::KeyEvent ctrlUp(writer.get(), fcitx::Key(FcitxKey_Control_L, ctrl), true);
    engine.keyEvent(entry, ctrlUp);
    check(offerShown(*writer) == "abc tieengs vieetj → abc tiếng việt", "Ctrl+Space offers once Ctrl is up", offerShown(*writer));

    auto notes = std::make_unique<TestInputContext>(&testInstance.instance, "kwrite");
    notes->setCapabilityFlags(fcitx::CapabilityFlag::SurroundingText);
    notes->focusIn();
    fcitx::InputContextEvent notesFocus(notes.get(), fcitx::EventType::InputContextFocusIn);
    engine.activate(entry, notesFocus);
    const auto switchWithCtrlSpace = [&](fcitx::KeySym between = FcitxKey_None) {
        fcitx::KeyEvent down(notes.get(), fcitx::Key(FcitxKey_Control_L), false);
        engine.keyEvent(entry, down);
        fcitx::KeyEvent space(notes.get(), fcitx::Key(FcitxKey_space, ctrl), false);
        engine.keyEvent(entry, space);
        if (between != FcitxKey_None) {
            fcitx::KeyEvent other(notes.get(), fcitx::Key(between, ctrl), false);
            engine.keyEvent(entry, other);
        }
        fcitx::KeyEvent up(notes.get(), fcitx::Key(FcitxKey_Control_L, ctrl), true);
        engine.keyEvent(entry, up);
        return offerShown(*notes);
    };
    switchWithCtrlSpace();
    typeInEnglish(engine, entry, *notes, "abc tieengs");
    offer = switchWithCtrlSpace(FcitxKey_a);
    check(offer == "(no offer)", "a key before Ctrl comes up drops the offer", offer);
    switchWithCtrlSpace();
    typeInEnglish(engine, entry, *notes, "abc vieetj");
    offer = switchWithCtrlSpace();
    check(offer == "abc vieetj → abc việt", "a dropped offer is not offered with later English", offer);

    // Ctrl+Shift switches as Shift comes up, with Ctrl still down.
    fcitx::RawConfig ctrlShift;
    ctrlShift.setValueByPath("ToggleKey/0", "Control+Shift_L");
    ctrlShift.setValueByPath("VietnameseOn", "False");
    engine.setConfig(ctrlShift);
    auto draft = std::make_unique<TestInputContext>(&testInstance.instance, "kwrite");
    draft->setCapabilityFlags(fcitx::CapabilityFlag::SurroundingText);
    draft->focusIn();
    fcitx::InputContextEvent draftFocus(draft.get(), fcitx::EventType::InputContextFocusIn);
    engine.activate(entry, draftFocus);
    if (realMode.load() != ngosen::Mode::Off)
        pressCtrlShift(engine, entry, *draft);
    check(realMode.load() == ngosen::Mode::Off, "the field starts in English", "Vietnamese");
    typeInEnglish(engine, entry, *draft, "abc tieengs");
    const fcitx::KeyStates both{fcitx::KeyState::Ctrl, fcitx::KeyState::Shift};
    const auto             press = [&](fcitx::Key key, bool release) {
        fcitx::KeyEvent event(draft.get(), key, release);
        engine.keyEvent(entry, event);
    };
    const auto tapShift = [&] {
        press(fcitx::Key(FcitxKey_Shift_L, ctrl), false);
        press(fcitx::Key(FcitxKey_Shift_L, both), true);
    };
    press(fcitx::Key(FcitxKey_Control_L), false);
    tapShift();
    check(realMode.load() != ngosen::Mode::Off, "Shift coming up switches to Vietnamese", "English");
    check(offerShown(*draft) == "(no offer)", "Ctrl+Shift waits for Ctrl to come up before offering", offerShown(*draft));
    tapShift();
    press(fcitx::Key(FcitxKey_Control_L, ctrl), true);
    check(offerShown(*draft) == "(no offer)", "a second Shift tap back to English offers nothing", offerShown(*draft));
    press(fcitx::Key(FcitxKey_Control_L), false);
    tapShift();
    press(fcitx::Key(FcitxKey_Shift_L, ctrl), false);
    press(fcitx::Key(FcitxKey_Control_L, both), true);
    press(fcitx::Key(FcitxKey_Shift_L, fcitx::KeyState::Shift), true);
    check(offerShown(*draft) == "(no offer)", "switching back with Ctrl up first offers nothing", offerShown(*draft));
    press(fcitx::Key(FcitxKey_Control_L), false);
    tapShift();
    press(fcitx::Key(FcitxKey_Control_L, ctrl), true);
    check(offerShown(*draft) == "abc tieengs → abc tiếng", "Ctrl+Shift offers once Ctrl is up", offerShown(*draft));

    // GNOME relays every app through one field and reports which app has focus.
    engine.setConfig(config);
    auto                     shared = std::make_unique<TestInputContext>(&testInstance.instance, "gnome-shell", "ibus");
    fcitx::InputContextEvent leaveShared(shared.get(), fcitx::EventType::InputContextSwitchInputMethod);
    engine.shellFocusedAppChanged("org.gnome.TextEditor.desktop");
    shared->focusIn();
    typeWhileOff(*shared, "abc tieengs");
    engine.shellFocusedAppChanged("org.gnome.TextEditor.desktop");
    offer = switchToNgosen(engine, entry, *shared);
    check(offer == "abc tieengs → abc tiếng", "the same app reported again keeps the text typed in it", offer);
    engine.shellFocusedAppChanged("org.gnome.Ptyxis.desktop");
    check(offerShown(*shared) == "(no offer)", "another app reported late takes back the offer", offerShown(*shared));
    fcitx::KeyEvent enter(shared.get(), fcitx::Key(FcitxKey_Return), false);
    engine.keyEvent(entry, enter);
    const bool retyped = std::any_of(shared->commits().begin(), shared->commits().end(), [](const std::string& text) { return text.find("tiếng") != std::string::npos; });
    check(!retyped, "Enter after that report retypes nothing", "retyped");
    engine.deactivate(entry, leaveShared);
    engine.shellFocusedAppChanged("org.gnome.TextEditor.desktop");
    typeWhileOff(*shared, "abc tieengs");
    engine.shellFocusedAppChanged("org.gnome.Ptyxis.desktop");
    offer = switchToNgosen(engine, entry, *shared);
    check(offer == "(no offer)", "another app takes none of the text typed in the one before", offer);

    // In Preedit too, another input method's candidates stay when the app changes after the switch away.
    fcitx::RawConfig preedit = config;
    preedit.setValueByPath("Mode", "Preedit");
    engine.setConfig(preedit);
    engine.deactivate(entry, leaveShared);
    engine.shellFocusedAppChanged("org.gnome.TextEditor.desktop");
    typeWhileOff(*shared, "abc tieengs");
    offer = switchToNgosen(engine, entry, *shared);
    check(offer == "abc tieengs → abc tiếng", "Preedit offers the text typed before", offer);
    engine.deactivate(entry, leaveShared);
    auto others = std::make_unique<fcitx::CommonCandidateList>();
    others->append<fcitx::DisplayOnlyCandidateWord>(fcitx::Text("你好"));
    shared->inputPanel().setCandidateList(std::move(others));
    engine.shellFocusedAppChanged("org.gnome.Ptyxis.desktop");
    check(offerShown(*shared) == "你好", "an app change leaves another input method's candidates alone", offerShown(*shared));

    if (failures == 0)
        std::cout << "all retype-after-switch checks passed\n";
    return failures == 0 ? 0 : 1;
}
