/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

// The slip search Space makes runs while no key comes.

#include "fake-app.h"
#include "fake-engine.h"
#include "fake-host.h"

#include "bamboo-core.h"
#include "ngosen-globals.h"
#include "ngosen-state.h"

#include <iostream>
#include <memory>
#include <string>

namespace ngosen::test {
    struct StateProbe {
        static uintptr_t engine(const TypingState& state) {
            return state.bambooEngine_.handle();
        }
    };
}

using ngosen::Field;
using ngosen::test::FakeHost;
using ngosen::test::FakeKey;
using ngosen::test::FakeLoop;
using ngosen::test::FakeResources;
using ngosen::test::StateProbe;

namespace {

    int  failures = 0;

    void check(bool ok, const std::string& what) {
        if (!ok) {
            std::cerr << "FAIL: " << what << '\n';
            ++failures;
        }
    }

    void press(ngosen::TypingState& state, char c) {
        FakeKey down(static_cast<uint32_t>(c));
        state.keyEvent(down);
        FakeKey up(static_cast<uint32_t>(c), true);
        state.keyEvent(up);
    }

    struct Typed {
        bool        searched;
        std::string text;
    };

    enum class Then {
        Space,
        ProbeThenSpace,
        LeaveThenProbe,
        HideThenProbe
    };

    Typed typeWithPause(const std::string& word, int pauseMs, Then then = Then::ProbeThenSpace) {
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().guessDiacritics = true;
        resources.mutableOptions().fixTypos        = true;
        resources.useShippedDiacritics();
        Field field;
        field.frontend            = "wayland";
        field.preedit             = true;
        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        for (char c : word)
            press(state, c);
        loop.pump(pauseMs);
        if (then == Then::LeaveThenProbe) {
            state.deactivate(true);
            loop.pump(500);
        }
        if (then == Then::HideThenProbe) {
            Field hidden    = field;
            hidden.password = true;
            host->setField(hidden);
            loop.pump(500);
        }
        // With no time to spend, the search types one slip more unless none is left.
        const bool searched = then != Then::Space && EnginePrepareSlips(StateProbe::engine(state), 0) != 0U;
        if (then == Then::Space || then == Then::ProbeThenSpace)
            press(state, ' ');
        std::string text;
        for (const auto& commit : host->commits())
            text += commit;
        return {searched, text};
    }

}

int main() {
    // The preedit commits whole words, so the commits read as the text typed.
    realMode           = ngosen::Mode::Preedit;
    const Typed paused = typeWithPause("em localport", 500);
    check(paused.searched, "a pause after the word searches its slips");
    const Typed quick = typeWithPause("em localport", 10);
    check(!quick.searched, "no search before the pause ends");
    const Typed cold = typeWithPause("em localport", 0, Then::Space);
    check(paused.text == cold.text, "the search changes nothing typed: '" + paused.text + "' vs '" + cold.text + "'");
    check(quick.text == cold.text, "a search cut short changes nothing typed: '" + quick.text + "' vs '" + cold.text + "'");
    check(!typeWithPause("em localport", 10, Then::LeaveThenProbe).searched, "leaving the field stops the search");
    check(!typeWithPause("em localport", 10, Then::HideThenProbe).searched, "a field that turns private stops the search");
    const Typed known = typeWithPause("em ddang", 500);
    check(known.text == "em đang ", "a known word types as before: '" + known.text + "'");
    if (failures != 0) {
        std::cerr << failures << " failed\n";
        return 1;
    }
    std::cout << "all passed\n";
    return 0;
}
