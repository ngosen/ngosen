// SPDX-License-Identifier: GPL-3.0-or-later
//
// The mode menu keeps the program typed in a terminal in English, and the toggle key's menu gives it Vietnamese again.
#include "ngosen-engine.h"
#include "ngosen-globals.h"
#include "test-input-context.h"

#include <fcitx/candidatelist.h>

#include <pty.h>
#include <sys/wait.h>
#include <termios.h>
#include <unistd.h>

#include <csignal>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <string>

namespace {

    int  failures = 0;

    void check(bool ok, const std::string& what, const std::string& actual) {
        if (!ok) {
            std::cerr << "FAIL: " << what << "\n  got: " << actual << '\n';
            ++failures;
        }
    }

    constexpr const char* ShowKeys = "--show-keys";

    int                   showKeys() {
        for (char key = 0; read(STDIN_FILENO, &key, 1) == 1;)
            if (write(STDOUT_FILENO, &key, 1) != 1)
                return 1;
        return 0;
    }

    // A program that reads each key and shows it, in a terminal of its own.
    class Terminal {
      public:
        explicit Terminal(const char* program) {
            termios raw{};
            cfmakeraw(&raw);
            raw.c_cc[VMIN] = 1;
            process_       = forkpty(&master_, nullptr, &raw, nullptr);
            if (process_ == 0) {
                // A copy of this test, as cat and its like can all be one program named coreutils.
                const auto path = std::filesystem::temp_directory_path() / "fcitx5-ngosen-mode-menu-program" / program;
                execl(path.c_str(), path.c_str(), ShowKeys, nullptr);
                _exit(127);
            }
        }
        ~Terminal() {
            if (process_ <= 0)
                return;
            kill(process_, SIGKILL);
            waitpid(process_, nullptr, 0);
            close(master_);
        }
        Terminal(const Terminal&)            = delete;
        Terminal& operator=(const Terminal&) = delete;
        // As the terminal app does with a key the input method leaves to it. True once the program has read and shown it.
        bool take(char key) const {
            char shown = 0;
            return write(master_, &key, 1) == 1 && read(master_, &shown, 1) == 1 && shown == key;
        }

      private:
        int   master_  = -1;
        pid_t process_ = -1;
    };

    class Typist {
      public:
        Typist(TestInstance& instance, fcitx::NgoSenEngine& engine, TestInputContext& context) : instance_(instance), engine_(engine), context_(context) {}

        // False when the input method took the key.
        bool press(const fcitx::Key& key) {
            fcitx::KeyEvent down(&context_, key, false);
            engine_.keyEvent(entry_, down);
            fcitx::KeyEvent up(&context_, key, true);
            engine_.keyEvent(entry_, up);
            return !down.accepted();
        }
        // By a shortcut the terminal app keeps to itself.
        void moveToOther() {
            press(fcitx::Key(FcitxKey_t, fcitx::KeyState::Ctrl));
            pumpEventLoop(instance_.instance, 120);
            typedIn_ = typedIn_ == &editor_ ? &chat_ : &editor_;
        }
        void tapCtrlShift() {
            using fcitx::KeyState;
            const auto send = [&](const fcitx::Key& key, bool release) {
                fcitx::KeyEvent event(&context_, key, release);
                engine_.keyEvent(entry_, event);
                pumpEventLoop(instance_.instance, 10);
            };
            send(fcitx::Key(FcitxKey_Control_L), false);
            send(fcitx::Key(FcitxKey_Shift_L, KeyState::Ctrl), false);
            send(fcitx::Key(FcitxKey_Shift_L, fcitx::KeyStates{KeyState::Ctrl, KeyState::Shift}), true);
            send(fcitx::Key(FcitxKey_Control_L, KeyState::Ctrl), true);
        }
        // In the terminal; gives back the keys that reached it as typed.
        std::string type(const std::string& keys) {
            std::string raw;
            for (const char key : keys) {
                if (press(fcitx::Key(static_cast<fcitx::KeySym>(key)))) {
                    raw += key;
                }
                // What replaces a key the input method took reaches the terminal too.
                check(typedIn_->take(key), "the terminal takes the key", std::string(1, key));
                pumpEventLoop(instance_.instance, 120);
            }
            return raw;
        }
        // The menu's row for the program, or what is there instead.
        std::string programRow() {
            auto list = std::dynamic_pointer_cast<fcitx::CommonCandidateList>(context_.inputPanel().candidateList());
            if (!list || list->totalSize() < 2)
                return "no menu";
            for (int i = 0; i < list->totalSize(); ++i) {
                const auto label = list->candidateFromAll(i).text().toString();
                if (label.find("[p]") != std::string::npos)
                    return label;
            }
            return "no row";
        }

      private:
        TestInstance&           instance_;
        fcitx::NgoSenEngine&    engine_;
        TestInputContext&       context_;
        fcitx::InputMethodEntry entry_{"ngosen", "Ngó Sen", "vi", "ngosen"};
        Terminal                editor_{"editor"};
        Terminal                chat_{"chat"};
        const Terminal*         typedIn_ = &editor_;
    };

    std::string savedPrograms() {
        std::ifstream file(std::string(getenv("XDG_CONFIG_HOME")) + "/fcitx5/conf/ngosen-english-programs.conf");
        std::string   names;
        for (std::string line; std::getline(file, line);)
            if (!line.empty() && line[0] != '#')
                names += line + " ";
        return names;
    }
} // namespace

int main(int argc, char** argv) {
    if (argc > 1 && std::string(argv[1]) == ShowKeys)
        return showKeys();
    configureTestPaths("fcitx5-ngosen-mode-menu-program");
    for (const char* program : {"editor", "chat"})
        std::filesystem::copy_file("/proc/self/exe", std::filesystem::temp_directory_path() / "fcitx5-ngosen-mode-menu-program" / program);
    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    fcitx::RawConfig    config;
    config.setValueByPath("Mode", "Sen");
    config.setValueByPath("VietnameseOn", "True");
    config.setValueByPath("InputMethod", "Telex");
    config.setValueByPath("ToggleKey/0", "Control+space");
    config.setValueByPath("ToggleKey/1", "Control+Shift_L");
    engine.setConfig(config);

    auto context = std::make_unique<TestInputContext>(&testInstance.instance, "kitty");
    context->setCapabilityFlags(fcitx::CapabilityFlags{fcitx::CapabilityFlag::Preedit, fcitx::CapabilityFlag::Terminal});
    context->focusIn();
    fcitx::InputMethodEntry  entry("ngosen", "Ngó Sen", "vi", "ngosen");
    fcitx::InputContextEvent focus(context.get(), fcitx::EventType::InputContextFocusIn);
    engine.activate(entry, focus);
    Typist           typist(testInstance, engine, *context);
    const fcitx::Key menuKey(FcitxKey_grave);
    const fcitx::Key toggleKey(FcitxKey_space, fcitx::KeyState::Ctrl);

    typist.press(menuKey);
    check(typist.programRow() == "no row", "no program is named before a key shows which terminal it is", typist.programRow());
    typist.press(fcitx::Key(FcitxKey_Escape));

    typist.type("abc ");
    typist.press(menuKey);
    check(typist.programRow() == "   [p] Turn off Vietnamese in editor", "the menu names the program", typist.programRow());
    typist.press(fcitx::Key(FcitxKey_p));
    check(typist.programRow() == "no menu", "picking the row closes the menu", typist.programRow());
    check(savedPrograms() == "editor ", "the program is saved", savedPrograms());

    std::string raw = typist.type("dd aa`");
    check(raw == "dd aa`", "the program gets every key as typed, ` too", raw);

    typist.press(toggleKey);
    check(typist.programRow() == "   [p] Type Vietnamese in editor again", "the toggle key opens the menu there", typist.programRow());
    check(realMode.load() == ngosen::Mode::Sen, "and switches nothing", "switched");
    typist.press(toggleKey);
    check(typist.programRow() == "no menu", "the toggle key closes it again", typist.programRow());
    check(realMode.load() == ngosen::Mode::Sen, "and still switches nothing", "switched");

    typist.moveToOther();
    typist.press(menuKey);
    check(typist.programRow() == "no row", "the menu opens before the first key in another tab", typist.programRow());
    typist.press(fcitx::Key(FcitxKey_Escape));
    raw = typist.type("a dd");
    check(raw == "a d", "another program takes Vietnamese", raw);
    typist.moveToOther();
    typist.type("j");
    typist.tapCtrlShift();
    check(typist.programRow() == "   [p] Type Vietnamese in editor again", "Ctrl+Shift opens the menu there", typist.programRow());
    typist.press(fcitx::Key(FcitxKey_p));
    check(savedPrograms().empty(), "the program is saved no more", savedPrograms());
    raw = typist.type(" dd");
    check(raw == " d", "the program gets Vietnamese again", raw);
    typist.press(menuKey);
    check(typist.programRow() == "   [p] Turn off Vietnamese in editor", "the menu key opens the menu again", typist.programRow());
    typist.press(fcitx::Key(FcitxKey_Escape));

    typist.press(toggleKey);
    check(realMode.load() == ngosen::Mode::Off, "the toggle key switches as before", "not switched");

    context.reset();
    if (failures == 0)
        std::cout << "All mode menu program tests passed\n";
    return failures == 0 ? 0 : 1;
}
