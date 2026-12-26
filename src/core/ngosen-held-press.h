/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include "ngosen-key.h"

#include <cstdint>
#include <string>

namespace ngosen {

    // A press kept back to be handled later, as it was when it came.
    class HeldPress final : public KeyPress {
      public:
        // passed: handled already, and only owed to the app.
        HeldPress(const KeyPress& key, bool passed) :
            sym_(key.sym()), appSym_(key.sym()), states_(key.states()), code_(key.code()), hasModifier_(key.hasModifier()), cursorMove_(key.isCursorMove()), passed_(passed),
            name_(key.name()) {}

        uint32_t sym() const override {
            return sym_;
        }
        uint32_t states() const override {
            return states_;
        }
        bool isRelease() const override {
            return false;
        }
        bool isModifier() const override {
            return false;
        }
        bool isBareShift() const override {
            return false;
        }
        uint32_t code() const override {
            return code_;
        }
        uint32_t time() const override {
            return 0;
        }
        bool hasModifier() const override {
            return hasModifier_;
        }
        bool isCursorMove() const override {
            return cursorMove_;
        }
        std::string name() const override {
            return name_;
        }
        void replaceSym(uint32_t sym) override {
            appSym_ = sym;
        }
        void accept() override {
            accepted_ = true;
        }
        bool accepted() const override {
            return accepted_;
        }
        uint32_t appSym() const {
            return appSym_;
        }
        bool passed() const {
            return passed_;
        }

      private:
        uint32_t    sym_;
        uint32_t    appSym_;
        uint32_t    states_;
        uint32_t    code_;
        bool        hasModifier_;
        bool        cursorMove_;
        bool        passed_;
        bool        accepted_ = false;
        std::string name_;
    };

} // namespace ngosen
