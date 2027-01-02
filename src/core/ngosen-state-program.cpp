/*
 * SPDX-FileCopyrightText: 2027 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// Programs in a terminal that get English, such as an editor whose keys are commands (#1663).
#include "ngosen-state.h"

#include "ngosen-clock.h"
#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-log.h"

#include <string>
#include <utility>

namespace ngosen {

    void TypingState::followTerminalKey(const KeyPress& keyEvent, bool mayBeAnotherTerminal) {
        constexpr uint64_t LookUs = 3000;
        constexpr uint64_t ReadUs = 50000; ///< a busy terminal still reads a key this soon
        const uint32_t     sym    = keyEvent.sym();
        const uint64_t     now    = monotonicUs();
        const bool         types  = typesText(keyEvent, sym) || key::isBackspace(sym);
        // tmux may have started since; its terminals have to be watched before a key is read there.
        if (std::exchange(mayOpenTerminal_, !types) && types)
            engine_->watchNewTerminals();
        engine_->followTypedTerminal(mayBeAnotherTerminal);
        const bool english = engine_->hasEnglishPrograms();
        if (english)
            followTypedProgram(keyEvent, mayBeAnotherTerminal);
        if (bian())
            followShellPrompt(keyEvent, mayBeAnotherTerminal);
        // Cursor keys start no program, and an English one is checked on at every key anyway.
        if (!types && (sym < key::Home || sym > key::End) && typedProgram_ != TypedProgram::English)
            engine_->forgetTypedTerminalUse();
        // Between keys; after Enter a command has started by then, or already ended.
        bool look           = (english || bian()) && !engine_->knowsTypedTerminalUse();
        typedTerminalTimer_ = host_->startTimer(now + (look && types ? LookUs : ReadUs), 0, [this, look, closeAtUs = now + ReadUs](Timer& timer) mutable {
            constexpr uint64_t KeysUs = 1000; ///< for keys waiting meanwhile
            if (look && !engine_->lookAtTerminalPrograms()) {
                timer.rearm(monotonicUs() + KeysUs);
                return true;
            }
            look = false;
            if (monotonicUs() >= closeAtUs) {
                engine_->closeReadsAfterKey();
                return false;
            }
            timer.rearm(closeAtUs);
            return true;
        });
    }

    // Before any key in this field, or after a click, it may be another terminal than the last one.
    bool TypingState::keysShowTerminal() const {
        return terminalsBeforeKeys_ && !g_mouse_clicked.load(std::memory_order_acquire);
    }

    std::optional<EngineResources::ProgramTyped> TypingState::programTyped() {
        if (!inOwnTerminal() || mode() == Mode::Off || !keysShowTerminal())
            return std::nullopt;
        return engine_->programTyped();
    }

    bool TypingState::typesInEnglishProgram() const {
        if (!engine_->hasEnglishPrograms() || !inOwnTerminal() || mode() == Mode::Off)
            return false;
        switch (engine_->typedProgram()) {
            case TypedProgram::Other: return false;
            // It may have turned out only after the first key there.
            case TypedProgram::English: return inEnglishProgram_ || keysShowTerminal();
            case TypedProgram::Unknown: break;
        }
        // After a shortcut that no terminal read it may be another tab.
        return inEnglishProgram_ && !afterShortcut_;
    }

    // Before the key goes on. What is known comes from the keys before it.
    void TypingState::followTypedProgram(const KeyPress& keyEvent, bool mayBeAnotherTerminal) {
        // git opens the editor some time after the Enter that ran it, maybe a long one.
        constexpr uint64_t PauseUs     = 1000000;
        constexpr uint64_t StartUs     = 3000000;
        constexpr int      MaxKeysKept = 4; ///< of a terminal that never shows what runs in it
        const uint64_t     now         = monotonicUs();
        const bool         startsWord  = oldPreBuffer_.empty() && keysBeforeProgram_.empty() && typesText(keyEvent, keyEvent.sym());
        const bool         mayStart    = startsWord && (now - programKeyAtUs_ > PauseUs || now - programEnterAtUs_ < StartUs);
        programKeyAtUs_                = now;
        if (key::isEnter(keyEvent.sym()))
            programEnterAtUs_ = now;
        const auto wait = [this] {
            typedProgram_     = TypedProgram::Unknown;
            keysWhileUnknown_ = 0;
        };
        // Its program may have started since the last look.
        if (mayBeAnotherTerminal)
            engine_->forgetTypedTerminalUse();
        if (mayBeAnotherTerminal || (!programTerminal_.empty() && engine_->lastKeyReadElsewhere(programTerminal_))) {
            programTerminal_.clear();
            // After a switch we were not told of, the last key already went to the new program.
            if (mayBeAnotherTerminal || typedProgram_ != TypedProgram::English)
                keysBeforeProgram_.clear();
            wait();
        } else if (typedProgram_ == TypedProgram::English)
            keysBeforeProgram_.clear();
        if (engine_->lastKeyStayedInMultiplexer()) {
            keysBeforeProgram_.clear();
            // Its command may have opened a pane.
            if (engine_->watchNewTerminals())
                engine_->forgetTypedTerminalUse();
        }
        if (const auto terminal = engine_->typedTerminal()) {
            programTerminal_     = *terminal;
            TypedProgram program = engine_->typedProgram();
            if (program == TypedProgram::Other && mayStart) {
                engine_->expectProgramStarted();
                // A preedit cannot take the first letters back, so there the word does not wait for the answer.
                if (mode() != Mode::Preedit)
                    program = engine_->typedProgram();
            }
            if (program != TypedProgram::Unknown)
                typedProgram_ = program;
            else if (typedProgram_ == TypedProgram::English || (typedProgram_ == TypedProgram::Other && startsWord))
                wait();
        }
        if (typedProgram_ == TypedProgram::Unknown && !mayBeAnotherTerminal && engine_->typedProgram() == TypedProgram::Other)
            typedProgram_ = TypedProgram::Other;
        if (typedProgram_ == TypedProgram::Unknown && keysWhileUnknown_++ >= MaxKeysKept)
            typedProgram_ = TypedProgram::Other;
    }

    // An English program gets every key as it is. So does one not known yet, and the word goes on from those keys
    // once it turns out to take Vietnamese.
    bool TypingState::keepProgramKey(KeyPress& keyEvent, uint32_t sym) {
        if (!engine_->hasEnglishPrograms() || !inOwnTerminal())
            return false;
        if (mode() == Mode::Off) {
            keysBeforeProgram_.clear();
            return false;
        }
        if (typedProgram_ == TypedProgram::Other) {
            inEnglishProgram_ = false;
            return !keysBeforeProgram_.empty() && takeUpKeysBeforeProgram(keyEvent, sym);
        }
        const uintptr_t engine = bambooEngine_.handle();
        if (typedProgram_ == TypedProgram::English) {
            if (!std::exchange(inEnglishProgram_, true)) {
                NGOSEN_INFO("English program in the terminal, keep the keys as typed");
                commitBuffer();
                keepVimInEnglish();
            }
            // Keys from before it was known.
            if (engine_->typedInVim())
                for (const KeyEntry& key : keysBeforeProgram_)
                    followVimTextInEnglish(host_->keyText(key.sym));
            slashWord_ = false;
            ResetEngine(engine);
            oldPreBuffer_.clear();
            lastWord_.clear();
            keysBeforeProgram_.clear();
            if (typesText(keyEvent, sym))
                keysBeforeProgram_.push_back({.sym = keyEvent.sym(), .state = keyEvent.states()});
            hasHistory_   = false;
            isPrevSpace_  = false;
            isPrevHyphen_ = false;
            keyEvent.passToApp();
            // A shell kept in English still starts Vim; a program in it that reads "vim" does not.
            if (engine_->typedInShell())
                noteShellKey(keyEvent, sym);
            else if (engine_->typedInVim()) {
                // Started from a shell kept in English too.
                if (vimAuto_)
                    keepVimInEnglish();
                followVimInEnglish(keyEvent, sym);
            }
            return true;
        }
        // Vim's own keys go on as typed anyway, and tell when text follows.
        if (vimOn() && vimState_ != VimState::Insert) {
            keysBeforeProgram_.clear();
            return false;
        }
        if (handleRawWordKey(keyEvent, sym)) {
            keysBeforeProgram_.clear();
            noteShellKey(keyEvent, sym);
            return true;
        }
        if (belongsToRawWord(sym, keyEvent.states())) {
            if (!key::isBackspace(sym))
                keysBeforeProgram_.push_back({.sym = keyEvent.sym(), .state = keyEvent.states()});
            else if (!keysBeforeProgram_.empty())
                keysBeforeProgram_.pop_back();
        } else {
            keysBeforeProgram_.clear();
            EngineResetBetweenWords(engine);
        }
        // The next key may go elsewhere, where a pair would take a character of the user's.
        isPrevSpace_  = false;
        isPrevHyphen_ = false;
        keyEvent.passToApp();
        noteShellKey(keyEvent, sym);
        return true;
    }

    // The app shows these keys as typed. A preedit cannot take them back, so there the word stays that way.
    bool TypingState::takeUpKeysBeforeProgram(KeyPress& keyEvent, uint32_t sym) {
        const bool goesOn = belongsToRawWord(sym, keyEvent.states());
        if (key::isBackspace(sym) && goesOn)
            keysBeforeProgram_.pop_back();
        else if (mode() == Mode::Preedit && goesOn)
            keysBeforeProgram_.push_back({.sym = keyEvent.sym(), .state = keyEvent.states()});
        else if (mode() == Mode::Preedit) {
            keysBeforeProgram_.clear();
            return false;
        }
        if (key::isBackspace(sym) || mode() == Mode::Preedit) {
            keyEvent.passToApp();
            noteShellKey(keyEvent, sym);
            return true;
        }
        ResetEngine(bambooEngine_.handle());
        oldPreBuffer_.clear();
        for (const KeyEntry& key : std::exchange(keysBeforeProgram_, {})) {
            EngineProcessKeyEvent(bambooEngine_.handle(), key.sym, key.state);
            oldPreBuffer_ += host_->keyText(key.sym);
            // A bracket that opens no word ends there.
            const UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
            if (!preedit || *preedit.get() == 0) {
                ResetEngine(bambooEngine_.handle());
                oldPreBuffer_.clear();
            }
        }
        hasHistory_ = !oldPreBuffer_.empty();
        return false;
    }

} // namespace ngosen
