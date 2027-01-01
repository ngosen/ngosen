/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// The BiAn typing method: the Space it shows after a word, words opened again, commands at a shell prompt, and the
// box for learners.
#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-keysym.h"
#include "ngosen-log.h"
#include "ngosen-state.h"
#include "ngosen-strings.h"
#include "ngosen-utf8.h"

#include <algorithm>
#include <cctype>
#include <sstream>
#include <string>
#include <string_view>
#include <tuple>
#include <utility>
#include <vector>

namespace ngosen {

    namespace {
        constexpr uint64_t       TapShownUs = 30000;

        std::vector<std::string> split(std::string_view text, char by) {
            std::vector<std::string> parts;
            for (size_t at = 0; at <= text.size();) {
                const size_t end = std::min(text.find(by, at), text.size());
                parts.emplace_back(text.substr(at, end - at));
                at = end + 1;
            }
            return parts;
        }

        // The panel draws what is between STX and ETX bold.
        std::string bold(const std::string& text) {
            return "\x02" + text + "\x03";
        }

        std::string filled(std::string text, const std::string& with) {
            const size_t at = text.find("{}");
            return at == std::string::npos ? text : text.replace(at, 2, with);
        }

        // A line of the panel holds a few items before it grows wider than the window it is over.
        void addLines(std::string& text, const std::vector<std::string>& items) {
            constexpr size_t PerLine = 6;
            for (size_t i = 0; i < items.size(); ++i)
                text += (i % PerLine == 0 ? "\n" : "    ") + items[i];
        }

        struct HintItems {
            std::string              shown;
            std::vector<std::string> next;
            std::vector<std::string> ends;
            std::vector<std::string> phrases;
        };
    } // namespace

    bool TypingState::bian() const {
        return inputMethod() == "BiAn";
    }

    std::string TypingState::shownAfterCommit() const {
        const UniqueCPtr<char> open(bian() ? EnginePullPreedit(bambooEngine_.handle()) : nullptr);
        return open ? open.get() : "";
    }

    // The report may not have caught up with keys typed right after each other.
    bool TypingState::bianWordsInField(const std::string& words) const {
        constexpr uint64_t ReportLateUs = 300000;
        // With a deletion still running, nothing but our own text has gone out since.
        if (is_deleting_.load(std::memory_order_acquire))
            return true;
        if (mode() != Mode::Sen || !canSendBackspaces() || g_mouse_clicked.load(std::memory_order_acquire))
            return false;
        return typedBeforeCursor(words) || monotonicUs() - bianKeyAtUs_ < ReportLateUs;
    }

    // Backspace once the Space after a word is gone opens the word at its keys, less the last one. Returns
    // the word the field showed, empty when there is none to open.
    std::string TypingState::openBianWordAgain(std::string& deletedPart, std::string& addedPart) {
        if (!bian() || !oldPreBuffer_.empty() || bianBackspaceHeld_)
            return {};
        const uintptr_t        engine = bambooEngine_.handle();
        const UniqueCPtr<char> last(EnginePullBianLastEnded(engine));
        const std::string      word = last ? last.get() : "";
        if (word.empty() || !bianWordsInField(word))
            return {};
        EngineReopenCommitted(engine, word.c_str());
        EngineProcessKeyEvent(engine, key::BackSpace, 0);
        const UniqueCPtr<char> open(EnginePullPreedit(engine));
        const std::string      shown = open ? open.get() : "";
        utf8::compareAndSplitStrings(word, shown, deletedPart, addedPart);
        hasHistory_   = true;
        oldPreBuffer_ = shown;
        lastWord_.clear();
        droppedWord_.clear();
        return word;
    }

    // A letter after a word Backspace cut short, or took the Space of, may go on with its keys.
    void TypingState::openCutBianWord(uint32_t sym) {
        if (!bian() || !oldPreBuffer_.empty() || sym > 0x7f || std::isalpha(static_cast<int>(sym)) == 0)
            return;
        const uintptr_t        engine = bambooEngine_.handle();
        const UniqueCPtr<char> cut(EnginePullBianCutWord(engine));
        const std::string      word = cut ? cut.get() : "";
        if (word.empty() || !bianWordsInField(word))
            return;
        EngineReopenCommitted(engine, word.c_str());
        const UniqueCPtr<char> open(EnginePullPreedit(engine));
        if (open && *open.get() != 0)
            oldPreBuffer_ = word;
    }

    // A quick switch to another field looks like a bounce, but the words before are not in that one.
    void TypingState::forgetBianWordsOfOtherField() {
        if (!std::exchange(bianFieldUnsure_, false) || !oldPreBuffer_.empty() || is_deleting_.load(std::memory_order_acquire))
            return;
        const Surrounding s = host_->surrounding();
        if (!reportsTextInTime() || !s.isValid())
            return;
        const UniqueCPtr<char> pulled(EnginePullBianTail(bambooEngine_.handle()));
        std::string            tail = pulled ? pulled.get() : "";
        if (endsBeforeCursor(s, tail, false))
            return;
        // Some fields do not tell of a Space at the end.
        tail.erase(tail.find_last_not_of(' ') + 1);
        if (!endsBeforeCursor(s, tail, false))
            ResetEngine(bambooEngine_.handle());
    }

    bool TypingState::reopenBianWord(KeyPress& keyEvent) {
        std::string       deletedPart;
        std::string       addedPart;
        const std::string word = openBianWordAgain(deletedPart, addedPart);
        if (word.empty())
            return false;
        if (addedPart.empty() && utf8::length(deletedPart) == 1) {
            keyEvent.passToApp();
            return true;
        }
        is_deleting_.store(false, std::memory_order_release);
        keyEvent.accept();
        performReplacement(word, deletedPart, addedPart);
        return true;
    }

    // Any other method waits for the next key, but this tap shows its change at once.
    void TypingState::swapBianWordsOnceTyped() {
        revert_timer_ = host_->startTimer(monotonicUs() + TapShownUs, 0, [this](Timer& timer) {
            if (!lock_word_pending_)
                return false;
            if (is_deleting_.load(std::memory_order_acquire)) {
                timer.rearm(monotonicUs() + TapShownUs);
                return true;
            }
            flushDeferredCommit();
            lockWord();
            return false;
        });
    }

    // The word just kept as English and the Vietnamese its keys type. Only an app that deletes can swap them.
    std::optional<TypingState::LockedWord> TypingState::keptEnglish() const {
        const UniqueCPtr<char> pulled(EnginePullBianKeptEnglish(bambooEngine_.handle()));
        const std::string      words = pulled ? pulled.get() : "";
        const size_t           tab   = words.find('\t');
        if (tab == std::string::npos || mode() != Mode::Sen || !canSendBackspaces())
            return std::nullopt;
        return LockedWord{.keys = spelledAtWordEnd(words.substr(0, tab)), .composed = spelledAtWordEnd(words.substr(tab + 1)), .showsComposed = false};
    }

    // Letters right after a word given back belong to it.
    void TypingState::goOnAsTyped(const std::string& keys) {
        const size_t start = keys.find_first_not_of(' ');
        if (start != std::string::npos && keys.back() != ' ')
            EngineBianGoOnAsTyped(bambooEngine_.handle(), keys.c_str() + start);
        showBianTapSoon();
    }

    void TypingState::noteBianSwap(LockedWord& word) {
        ResetEngine(bambooEngine_.handle());
        if (!word.showsComposed) {
            goOnAsTyped(word.keys);
            return;
        }
        EngineBianWentBack(bambooEngine_.handle(), word.keys.c_str());
        showBianTapSoon();
        if (word.others.empty())
            return;
        word.others.emplace_back(std::move(word.keys), std::move(word.composed));
        std::tie(word.keys, word.composed) = word.others.front();
        word.others.erase(word.others.begin());
    }

    // The last word changes to the keys typed, and an English word back to Vietnamese. With neither, or after
    // a word that is surely Vietnamese, the next word is typed in Telex; one more tap then changes that word.
    void TypingState::swapBianWords() {
        const uintptr_t        engine = bambooEngine_.handle();
        const UniqueCPtr<char> pulled(EnginePullBianWords(engine));
        std::istringstream     lines(pulled ? pulled.get() : "");
        LockedWord             word;
        for (std::string line; std::getline(lines, line);)
            if (const size_t tab = line.find('\t'); tab != std::string::npos)
                word.others.emplace_back(line.substr(0, tab), spelledAtWordEnd(line.substr(tab + 1)));
        if (!word.others.empty()) {
            std::tie(word.keys, word.composed) = word.others.front();
            word.others.erase(word.others.begin());
            word.showsComposed = true;
            if (EngineBianKeepsLastWord(engine) != 0) {
                if (!tapWasQuick_)
                    return;
                bianWordPassed_    = word;
                bianWordPassedKey_ = keyCount_;
                typeTelexWord();
                return;
            }
        } else if (const auto passed = std::exchange(bianWordPassed_, {}); passed && bianWordPassedKey_ == keyCount_ && mode() == Mode::Sen && canSendBackspaces())
            word = *passed;
        else if (const auto english = keptEnglish(); english && tapWasQuick_)
            word = *english;
        else {
            if (tapWasQuick_)
                typeTelexWord();
            return;
        }
        if (mode() == Mode::Preedit) {
            // Words a tone key ended are in the field already, so only an open one alone can change here.
            const UniqueCPtr<char> open(EnginePullPreedit(engine));
            word.others.emplace_back(word.keys, word.composed);
            const auto alone = std::find_if(word.others.begin(), word.others.end(), [&](const auto& other) { return open && other.second == open.get(); });
            if (alone != word.others.end()) {
                commitComposedPreedit(alone->first);
                goOnAsTyped(alone->first);
            }
            return;
        }
        if (!canSendBackspaces())
            return;
        ResetEngine(engine);
        oldPreBuffer_.clear();
        lastWord_.clear();
        hasHistory_     = false;
        word.editedAtUs = monotonicUs();
        lockedWord_     = word;
        swapLockedWordSoon();
    }

    void TypingState::typeTelexWord() {
        if (const std::string space = shownAfterCommit(); mode() == Mode::Preedit && !space.empty())
            commitComposedPreedit(space);
        oldPreBuffer_.clear();
        EngineBianTelexWord(bambooEngine_.handle());
        // Direct typing has put the open Space in the field already.
        const UniqueCPtr<char> space(EnginePullCommit(bambooEngine_.handle()));
        hideBianBox();
        showBianTap();
        NGOSEN_INFO("Next word in Telex");
    }

    // BiAn spells most commands as words (`ls` is lấy), so a prompt gets the keys as they are.
    void TypingState::followShellPrompt(const KeyPress& keyEvent, bool mayBeAnotherTerminal) {
        if (!bian())
            return;
        constexpr uint64_t LookUs = 3000;
        constexpr uint64_t ReadUs = 50000; ///< a busy terminal still reads a key this soon
        const uint32_t     sym    = keyEvent.sym();
        const uint64_t     now    = monotonicUs();
        engine_->followTypedTerminal(mayBeAnotherTerminal);
        const bool types = typesText(keyEvent, sym) || key::isBackspace(sym);
        // Cursor keys start no program, and looking again after each would hold up the next.
        if (!types && (sym < key::Home || sym > key::End))
            engine_->forgetTypedTerminalUse();
        if (!types || mayBeAnotherTerminal)
            shellLine_ = false;
        const bool interrupts = (keyEvent.states() & modifier::Ctrl) != 0U && (sym == 'c' || sym == 'C');
        if (key::isEnter(sym) || interrupts || g_mouse_clicked.load(std::memory_order_acquire))
            vietnameseLine_ = false;
        // Between keys; after Enter a command has started by then, or already ended.
        bool look         = !engine_->knowsTypedTerminalUse();
        shellPromptTimer_ = host_->startTimer(now + (look && types ? LookUs : ReadUs), 0, [this, look, closeAtUs = now + ReadUs](Timer& timer) mutable {
            if (std::exchange(look, false))
                engine_->lookAtTerminalPrograms();
            if (monotonicUs() >= closeAtUs) {
                engine_->closeReadsAfterKey();
                return false;
            }
            timer.rearm(closeAtUs);
            return true;
        });
    }

    // The first key of a line may come before the prompt is known, and BiAn shows some as other letters.
    bool TypingState::keepShellKey(KeyPress& keyEvent, uint32_t sym) {
        shellReplay_ = false;
        if (!bian() || !inOwnTerminal() || !typesText(keyEvent, sym))
            return false;
        // Keys now go to another tab or pane, which a click we do not see can bring about too.
        if (engine_->lastKeyReadElsewhere(lineTerminal_))
            vietnameseLine_ = false;
        shellLine_ = shellLine_ && engine_->maybeStillIn(lineTerminal_);
        if (vietnameseLine_)
            return false;
        const bool        goesOn = shellLine_;
        const TerminalUse use    = engine_->typedTerminalUse();
        shellLine_               = use == TerminalUse::Shell || (goesOn && use != TerminalUse::Agent);
        if (!shellLine_)
            return false;
        if (use == TerminalUse::Shell)
            lineTerminal_ = engine_->typedTerminal().value_or("");
        const uintptr_t        engine = bambooEngine_.handle();
        const UniqueCPtr<char> pulled(EnginePullRawText(engine));
        const std::string      keys  = pulled ? pulled.get() : "";
        const std::string      shown = oldPreBuffer_;
        if (!shown.empty() && shown != keys) {
            if (keys.empty() || !canSendBackspaces()) {
                shellLine_ = false;
                return false;
            }
            std::string deletedPart;
            std::string addedPart;
            utf8::compareAndSplitStrings(shown, keys + host_->keyText(sym), deletedPart, addedPart);
            shellReplay_ = true;
            // The wait for the deletion compares the field with the text it had, this key included.
            realtextLen.fetch_add(1, std::memory_order_acq_rel);
            performReplacement(shown, deletedPart, addedPart);
            keyEvent.accept();
        } else
            keyEvent.passToApp();
        if (!goesOn)
            NGOSEN_INFO("Shell prompt, keep the keys as typed");
        ResetEngine(engine);
        oldPreBuffer_.clear();
        lastWord_.clear();
        hasHistory_ = false;
        hideBianBox();
        return true;
    }

    // Keys typed while the first one was put back as typed, up to one that may lead elsewhere.
    bool TypingState::replaysShellKey(const KeyEntry& key) {
        const std::string text   = host_->keyText(key.sym);
        const bool        types  = !key.actsOnField && !text.empty() && static_cast<unsigned char>(text[0]) >= 0x20;
        const bool        erases = key::isBackspace(key.sym);
        shellReplay_             = shellReplay_ && (types || erases);
        return shellReplay_ && !erases;
    }

    // Words BiAn has changed come back as typed first.
    bool TypingState::startVietnameseAtPrompt() {
        if (vietnameseLine_ || !tapWasQuick_ || mode() != Mode::Sen || !inOwnTerminal())
            return false;
        const UniqueCPtr<char> words(EnginePullBianWords(bambooEngine_.handle()));
        if ((words && *words.get() != 0) || keptEnglish())
            return false;
        engine_->closeReadsAfterKey();
        // They may have led to another tab, and no key has been read there.
        if (afterShortcut_ || g_mouse_clicked.load(std::memory_order_acquire))
            return false;
        if (!engine_->knowsTypedTerminalUse())
            engine_->lookAtTerminalPrograms();
        if (!shellLine_ && engine_->typedTerminalUse() != TerminalUse::Shell)
            return false;
        if (const auto terminal = engine_->typedTerminal())
            lineTerminal_ = *terminal;
        vietnameseLine_ = true;
        shellLine_      = false;
        NGOSEN_INFO("Vietnamese at the prompt until Enter");
        // Longer, it would cover the command.
        constexpr uint64_t ShownUs  = 2000000;
        vietnameseLineShownUntilUs_ = monotonicUs() + ShownUs;
        showBianTap();
        vietnameseLineTimer_ = host_->startTimer(vietnameseLineShownUntilUs_, 0, [this](Timer&) {
            showBianTap();
            return false;
        });
        return true;
    }

    void TypingState::hideBianBox() {
        bianHintTimer_.reset();
        bianReminder_.clear();
        bianKeysOpen_ = false;
        if (std::exchange(bianBoxShown_, false)) {
            host_->hideCandidates();
            host_->setStatus({});
            host_->refreshPanel();
        }
    }

    void TypingState::beforeBianKey(const KeyPress& keyEvent) {
        if (bian()) {
            forgetBianWordsOfOtherField();
            EngineSetBianShowsEarly(bambooEngine_.handle(), canReplaceInApp() && !opensInPreedit() ? 1 : 0);
        }
        if (key::isBackspace(keyEvent.sym())) {
            // A held Backspace takes the text away a character at a time, in step with what the app shows.
            constexpr uint64_t RepeatUs = 50000;
            bianBackspaceHeld_          = monotonicUs() - bianBackspaceAtUs_ < RepeatUs;
            bianBackspaceAtUs_          = monotonicUs();
        }
        // Before the key, which may put a list of its own on the panel.
        if (bianBoxShown_ && bianTapShown_)
            return;
        if (!bianBoxGoesWith(keyEvent)) {
            hideBianBox();
            return;
        }
        // The key takes away the hints of the one before, but not the shorter way of the last word.
        bianHintTimer_.reset();
        if (bianBoxShown_ && engine_->options().bianHints != BianHints::Always)
            showBianBox({});
    }

    std::string TypingState::bianTapText() const {
        if (!bian() || !bambooEngine_ || (mode() != Mode::Sen && mode() != Mode::Preedit) || !latexRun_.empty() || host_->field().hidesText() || terminalHidesInput())
            return {};
        if (const UniqueCPtr<char> tap(EnginePullBianTap(bambooEngine_.handle())); tap) {
            if (*tap.get() != 0)
                return filled(host_->translate("As typed: {}"), bold(tap.get()));
            return wordOpen() ? host_->translate("Telex: this word") : host_->translate("Telex: next word");
        }
        return vietnameseLine_ && monotonicUs() < vietnameseLineShownUntilUs_ ? host_->translate("Vietnamese until Enter") : "";
    }

    void TypingState::showBianTap() {
        if (!bianTapText().empty())
            showBianBox({});
        else if (bianBoxShown_ && bianTapShown_)
            hideBianBox();
    }

    void TypingState::showBianTapSoon() {
        bianHintTimer_ = host_->startTimer(monotonicUs() + TapShownUs, 0, [this](Timer& timer) {
            if (!host_->hasFocus() || g_mouse_clicked.load(std::memory_order_acquire))
                return false;
            if (is_deleting_.load(std::memory_order_acquire)) {
                timer.rearm(monotonicUs() + TapShownUs);
                return true;
            }
            showBianTap();
            return false;
        });
    }

    void TypingState::showBianBox(const std::string& hints) {
        const std::string tap  = bianTapText();
        bianTapShown_          = !tap.empty();
        const std::string text = bianTapShown_ ? tap : bianReminder_.empty() || hints.empty() ? bianReminder_ + hints : bianReminder_ + "\n" + hints;
        if (text.empty()) {
            hideBianBox();
            return;
        }
        host_->hideCandidates();
        host_->setStatus(text);
        host_->refreshPanel();
        bianBoxShown_ = true;
        bianBoxText_  = text;
    }

    // Puts the box back on a panel just cleared, by a key or by Firefox after a commit.
    void TypingState::keepBianBox() {
        bianBoxShown_ = bianBoxShown_ && !g_mouse_clicked.load(std::memory_order_acquire) && !host_->field().hidesText();
        if (bianBoxShown_)
            host_->setStatus(bianBoxText_);
    }

    // Before the first Space, while the engine still has the key of the word.
    bool TypingState::secondSpaceTypesWord() const {
        if (!bian() || !bambooEngine_ || mode() != Mode::Sen)
            return false;
        const UniqueCPtr<char> hints(EnginePullBianHints(bambooEngine_.handle()));
        return hints && std::string_view(hints.get()).find("\ntwice\t") != std::string_view::npos;
    }

    // Punctuation and keys that leave the text end the typing the hints would help with, and a LaTeX
    // command has a list of its own.
    bool TypingState::bianBoxGoesWith(const KeyPress& keyEvent) const {
        if (!bian() || !bambooEngine_ || (mode() != Mode::Sen && mode() != Mode::Preedit) || engine_->options().bianHints == BianHints::Off)
            return false;
        const auto text   = host_->keyText(keyEvent.sym());
        const bool letter = text == " " || (text.size() == 1 && std::isalpha(static_cast<unsigned char>(text[0])) != 0);
        return !keyEvent.hasModifier() && (letter || key::isBackspace(keyEvent.sym())) && latexRun_.empty() && !host_->field().hidesText() && !terminalHidesInput();
    }

    void TypingState::noteBianKey(const KeyPress& keyEvent) {
        if (bian())
            bianKeyAtUs_ = monotonicUs();
        showBianTap();
        if (bianBoxShown_ && bianTapShown_) {
            bianHintTimer_.reset();
            return;
        }
        if (!bianBoxGoesWith(keyEvent))
            return;
        const auto& o = engine_->options();
        remindShorterWay();
        constexpr uint64_t PauseUs = 600000;
        constexpr uint64_t SoonUs  = 1000;
        bianHintTimer_             = host_->startTimer(monotonicUs() + (o.bianHints == BianHints::Always ? SoonUs : PauseUs), 0, [this](Timer& timer) {
            if (!host_->hasFocus() || g_mouse_clicked.load(std::memory_order_acquire))
                return false;
            // The panel is refreshed once the old letters are gone.
            if (is_deleting_.load(std::memory_order_acquire)) {
                timer.rearm(monotonicUs() + TapShownUs);
                return true;
            }
            showBianBox(bianHintText());
            return false;
        });
    }

    void TypingState::remindShorterWay() {
        const UniqueCPtr<char> keys(EnginePullRawText(bambooEngine_.handle()));
        const bool             open = keys && *keys.get() != 0;
        if (!std::exchange(bianKeysOpen_, open) || open)
            return;
        const bool had = !std::exchange(bianReminder_, {}).empty();
        if (engine_->options().bianHintShorter) {
            // Shown at each of these words, the box would never leave.
            constexpr int          TimesPerWord = 3;
            const UniqueCPtr<char> way(EnginePullBianShorterWay(bambooEngine_.handle()));
            const auto             parts = split(way ? way.get() : "", '\t');
            if (parts.size() == 2 && bianReminded_[parts[1]]++ < TimesPerWord)
                bianReminder_ = parts[0] + ": " + bianKeysToPress(parts[1]);
        }
        if (had || !bianReminder_.empty())
            showBianBox({});
    }

    // `k ` as `k cách`: a Space at the end of a line cannot be seen.
    std::string TypingState::bianKeysToPress(const std::string& keys) const {
        const size_t      end    = keys.find_last_not_of(' ') + 1;
        const size_t      spaces = keys.size() - end;
        const std::string space  = spaces == 0 ? "" : spaces == 1 ? host_->translate("Space") : host_->translate("Space twice");
        return bold(keys.substr(0, end) + (space.empty() ? "" : " " + space));
    }

    std::string TypingState::bianHintText() const {
        const UniqueCPtr<char> pulled(EnginePullBianHints(bambooEngine_.handle()));
        if (!pulled || *pulled.get() == 0)
            return {};
        const UniqueCPtr<char> keys(EnginePullRawText(bambooEngine_.handle()));
        HintItems              items;
        for (const auto& line : split(pulled.get(), '\n')) {
            const auto f = split(line, '\t');
            if (f[0] == "shown")
                items.shown = f[1];
            else if (f[0] == "next")
                items.next.push_back(bold(f[1]) + " " + f[2] + " (" + f[3] + ")");
            else if (f[0] == "end" && !items.shown.empty())
                items.ends.push_back((f[1] == " " ? bianKeysToPress(f[1]) : bold(f[1])) + " " + f[2]);
            else if (f[0] == "twice")
                items.ends.push_back(bianKeysToPress("  ") + " " + f[1]);
            else if (constexpr size_t MostPhrases = 6; f[0] == "phrase" && items.phrases.size() < MostPhrases)
                items.phrases.push_back(bold(f[1]) + " " + f[2]);
        }
        std::string text;
        const auto  add = [&text](const std::string& head, const std::vector<std::string>& of) {
            if (of.empty())
                return;
            text += (text.empty() ? "" : "\n") + head;
            addLines(text, of);
        };
        if (items.shown.empty())
            add(host_->translate("First consonants on other keys (the rest keep their letter)"), items.next);
        else if (keys && std::string_view(keys.get()).size() == 1)
            add(filled(host_->translate("After {}, vowels"), items.shown), items.next);
        else
            add(filled(host_->translate("After {}, last consonants"), items.shown), items.next);
        add(items.next.empty() ? host_->translate("End the word") : host_->translate("Or end the word now"), items.ends);
        add(host_->translate("Phrases"), items.phrases);
        if (text.empty())
            text = filled(host_->translate("{} is no word: Backspace to fix it, or type on to keep the keys"), items.shown);
        return text;
    }

} // namespace ngosen
