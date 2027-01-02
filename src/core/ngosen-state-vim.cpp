/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// Vim's normal mode in a terminal: the app reports no text, so commands such as "ciw" would become
// the start of the next word and keep it from getting tone marks (#302).
#include "ngosen-state.h"

#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-log.h"
#include "ngosen-utf8.h"

#include <algorithm>
#include <cctype>
#include <string>

namespace ngosen {

    void TypingState::setVimKeys(bool on) {
        vimKeys_ = on;
        if (!vimOn())
            vimState_ = VimState::Insert;
    }

    void TypingState::enterVimNormalMode() {
        vimState_ = VimState::Normal;
        vimReader_.reset();
        vimTyped_.clear();
        vimLine_.clear();
    }

    // Vim exits and the shell takes text again.
    void TypingState::leaveVim() {
        vimAuto_   = false;
        vimState_  = VimState::Insert;
        vimReader_ = ngosen::VimKeyReader();
        vimTyped_.clear();
        vimLine_.clear();
    }

    void TypingState::keepVimInEnglish() {
        if (!vimOn())
            return leaveVim();
        const VimKeyReader reader = vimReader_;
        vimInEnglish_             = vimState_;
        vimLineInEnglish_         = vimLine_;
        leaveVim();
        vimReader_ = reader;
    }

    // Only so that it is known once Vim takes Vietnamese again; every key goes on as it is.
    void TypingState::followVimInEnglish(const KeyPress& keyEvent, uint32_t currentSym) {
        const bool ctrl    = (keyEvent.states() & modifier::Ctrl) != 0U;
        const bool cancels = currentSym == key::Escape || (ctrl && (currentSym == key::bracketleft || currentSym == key::c));
        const bool inLine  = vimInEnglish_ == VimState::CommandLine;
        if (cancels || (inLine && (key::isEnter(currentSym) || (key::isBackspace(currentSym) && vimLineInEnglish_.size() <= 1)))) {
            vimInEnglish_ = VimState::Normal;
            vimReader_.reset();
        } else if (typesText(keyEvent, currentSym))
            followVimTextInEnglish(host_->keyText(currentSym));
        else if (inLine && key::isBackspace(currentSym))
            utf8::eraseLastCodepoint(vimLineInEnglish_);
        else
            vimReader_.reset();
    }

    void TypingState::followVimTextInEnglish(const std::string& text) {
        if (vimInEnglish_ == VimState::CommandLine)
            vimLineInEnglish_ += text;
        if (vimInEnglish_ != VimState::Normal || text.size() != 1)
            return;
        switch (vimReader_.feed(text[0])) {
            case VimStep::Insert: vimInEnglish_ = VimState::Insert; break;
            case VimStep::CommandLine:
                vimInEnglish_     = VimState::CommandLine;
                vimLineInEnglish_ = text;
                break;
            case VimStep::Quit:    // the next one starts in normal mode
            case VimStep::Unknown: // this is Vim, so a command the reader does not know
            case VimStep::Pending: break;
        }
    }

    // Before any key there in English, which would do the same.
    void TypingState::keepInEnglish(const std::string& program) {
        if (!isVim(program))
            return;
        // Started where no one saw it, its mode is not known; text is the safer guess.
        if (!vimOn())
            vimInEnglish_ = VimState::Insert;
        keepVimInEnglish();
    }

    void TypingState::takeVietnameseAgain(const std::string& program) {
        if (!isVim(program))
            return;
        vimTyped_.clear();
        vimAuto_  = !vimKeys_;
        vimState_ = vimInEnglish_;
        vimLine_  = vimState_ == VimState::CommandLine ? vimLineInEnglish_ : std::string();
    }

    void TypingState::noteVimSpecialKey(const ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (!vimOn())
            return;
        const bool ctrl = (keyEvent.states() & ngosen::modifier::Ctrl) != 0U;
        // Ctrl+C at a shell is common, so it counts only once we know Vim runs, or to cancel the command line.
        const bool ctrlC = ctrl && (currentSym == ngosen::key::c || currentSym == ngosen::key::C) && (vimAuto_ || vimState_ == VimState::CommandLine);
        // Ctrl+Z suspends Vim and hands the terminal back to the shell until fg.
        if (ctrl && vimAuto_ && (currentSym == ngosen::key::z || currentSym == ngosen::key::Z)) {
            leaveVim();
            vimSuspended_ = true;
            return;
        }
        if (currentSym == ngosen::key::Escape || (ctrl && currentSym == ngosen::key::bracketleft) || ctrlC) {
            enterVimNormalMode();
        } else if (vimState_ == VimState::Normal && !keyEvent.isModifier()) {
            // Vim may take an arrow key as the motion of a pending command, or Ctrl+V for visual block.
            vimReader_.reset();
            vimTyped_.clear();
        }
    }

    // Vim refuses :q while a buffer has unsaved changes and stays open. A shell prompt rarely gets
    // ":" or Escape as its first key, so either one right after the quit means Vim still runs.
    bool TypingState::resumesVimAfterQuit(uint32_t currentSym) {
        const bool colon = host_->keyText(currentSym) == ":";
        if (!colon && currentSym != ngosen::key::Escape)
            return false;
        vimAuto_ = !vimKeys_;
        enterVimNormalMode();
        if (colon) {
            vimState_ = VimState::CommandLine;
            vimLine_  = ":";
        }
        return true;
    }

    void TypingState::noteShellKey(const ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        const bool tookKey = vimTookKey_;
        vimTookKey_        = false;
        if (tookKey || keyEvent.isModifier() || keyEvent.isRelease())
            return;
        const bool mayStay = vimMayStay_;
        vimMayStay_        = false;
        if (vimAuto_ || vimState_ != VimState::Insert || (mayStay && resumesVimAfterQuit(currentSym)))
            return;
        // A field that holds its text is no shell. kitty and Konsole declare surrounding text but send it empty.
        const Surrounding s = host_->surrounding();
        if (host_->field().surroundingText && s.isValid() && !s.text().empty()) {
            vimLine_.clear();
            return;
        }
        if (currentSym == ngosen::key::Return || currentSym == ngosen::key::KP_Enter) {
            const bool starts = startsVim(vimLine_) || (vimSuspended_ && vimLine_ == "fg");
            vimLine_.clear();
            if (starts) {
                vimAuto_      = true;
                vimSuspended_ = false;
                enterVimNormalMode();
                NGOSEN_DEBUG("Vim starts from the shell");
            }
            return;
        }
        if (ngosen::key::isBackspace(currentSym) && !keyEvent.hasModifier()) {
            ngosen::utf8::eraseLastCodepoint(vimLine_);
            return;
        }
        // Tab completion, history and cursor keys change the line in ways we cannot follow.
        if (typesText(keyEvent, currentSym))
            vimLine_ += host_->keyText(currentSym);
        else
            vimLine_.clear();
    }

    void TypingState::startWordAfterVimCommand() {
        vimTyped_.clear();
        vimLine_.clear();
        hasHistory_ = false;
        lastWord_.clear();
        ResetEngine(bambooEngine_.handle());
        oldPreBuffer_.clear();
    }

    // Not a Vim command after all: the letters let through since the last break are the start of a
    // word. The engine takes them as typed keys, and the app shows them raw.
    void TypingState::takeUpVimTyped() {
        const auto        breakAt = std::find_if(vimTyped_.rbegin(), vimTyped_.rend(), [](char c) { return std::isalpha(static_cast<unsigned char>(c)) == 0; });
        const std::string word(breakAt.base(), vimTyped_.end());
        vimTyped_.clear();
        for (const char c : word)
            EngineProcessKeyEvent(bambooEngine_.handle(), static_cast<unsigned char>(c), 0);
        oldPreBuffer_ = word;
        hasHistory_   = !word.empty();
    }

    // The line takes text until Enter runs it; Backspace on the bare ":" closes it.
    bool TypingState::readVimCommandLineKey(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (currentSym == ngosen::key::Return || currentSym == ngosen::key::KP_Enter) {
            if (quitsVim(vimLine_)) {
                leaveVim();
                vimMayStay_ = true;
                vimTookKey_ = true;
            } else {
                enterVimNormalMode();
            }
        } else if (ngosen::key::isBackspace(currentSym)) {
            if (vimLine_.size() <= 1)
                enterVimNormalMode();
            else
                ngosen::utf8::eraseLastCodepoint(vimLine_);
        } else if (typesText(keyEvent, currentSym)) {
            vimLine_ += host_->keyText(currentSym);
            // An ex command is no word: Telex would turn ":w" into ":ư". A search may be Vietnamese.
            if (vimLine_[0] == ':') {
                keyEvent.passToApp();
                return true;
            }
        }
        return false;
    }

    bool TypingState::readVimKey(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (vimState_ == VimState::CommandLine)
            return readVimCommandLineKey(keyEvent, currentSym);
        // These move the cursor in normal mode; Backspace must not take up the last word again.
        if (ngosen::key::isBackspace(currentSym) || currentSym == ngosen::key::Return) {
            lastWord_.clear();
            keyEvent.passToApp();
            return true;
        }
        const std::string text = host_->keyText(currentSym);
        if (text.size() != 1 || !typesText(keyEvent, currentSym))
            return false;
        switch (vimReader_.feed(text[0])) {
            case ngosen::VimStep::Unknown:
                vimState_ = VimState::Insert;
                // Preedit already let those letters through as they are; only Sen rewrites the word in place.
                if (realMode == ngosen::Mode::Sen)
                    takeUpVimTyped();
                else
                    vimTyped_.clear();
                return false;
            case ngosen::VimStep::Pending: vimTyped_ += text; break;
            case ngosen::VimStep::Quit:
                leaveVim();
                startWordAfterVimCommand();
                break;
            case ngosen::VimStep::CommandLine:
                vimState_ = VimState::CommandLine;
                startWordAfterVimCommand();
                vimLine_ = text;
                break;
            case ngosen::VimStep::Insert:
                vimState_ = VimState::Insert;
                startWordAfterVimCommand();
                NGOSEN_DEBUG(std::string("Vim goes into insert mode at ") + text);
                break;
        }
        vimTookKey_ = true;
        keyEvent.passToApp();
        return true;
    }

} // namespace ngosen
