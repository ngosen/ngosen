// SPDX-License-Identifier: GPL-3.0-or-later
#include "ngosen-surrounding-check.h"
#include "ngosen-surrounding-count.h"

#include <iostream>
#include <string>

namespace {
    int failures = 0;

    using Match = ngosen::SurroundingDeletion::Match;

    void expect(const std::string& name, const ngosen::SurroundingDeletion& got, Match match, unsigned int chars, const std::string& retype = {}) {
        if (got.match == match && got.chars == chars && got.retype == retype)
            return;
        std::cerr << "FAIL: " << name << ": chars=" << got.chars << " retype='" << got.retype << "' match=" << static_cast<int>(got.match) << '\n';
        ++failures;
    }

    void expectVerdict(const std::string& name, ngosen::SurroundingVerdict got, ngosen::SurroundingVerdict want) {
        if (got == want)
            return;
        std::cerr << "FAIL: " << name << ": " << ngosen::verdictName(got) << '\n';
        ++failures;
    }

    void expectOvertaken(const std::string& name, bool got, bool want) {
        if (got == want)
            return;
        std::cerr << "FAIL: " << name << ": " << (got ? "taken" : "not taken") << " for backspaces after the commit\n";
        ++failures;
    }
} // namespace

int main() {
    expect("a fresh copy asks for the deleted characters", ngosen::countSurroundingDeletion("abc tie", "ti", "e", {}), Match::Fresh, 1);
    expect("a fresh copy with a multibyte part", ngosen::countSurroundingDeletion("tiê", "ti", "ê", {"tie"}), Match::Fresh, 1);
    // Qt on GNOME keeps reporting "tie" while the app holds "tiê": two copy characters are ê's bytes.
    expect("a copy showing an earlier state asks for the same bytes", ngosen::countSurroundingDeletion("tie", "ti", "ê", {"tie"}), Match::OldTail, 2);
    // On s the word "tiê" becomes "tíê" with the prefix "t"; the copy still shows "tie" after text.
    expect("an earlier state with a shorter prefix", ngosen::countSurroundingDeletion("nam tie", "t", "íê", {"tie", "tiê"}), Match::OldTail, 4);
    expect("an earlier state matches through a longer list", ngosen::countSurroundingDeletion("nguo", "ng", "ươ", {"nguo", "nguơ"}), Match::OldTail, 4);
    // The copy's ê is two bytes but the app holds a one-byte e: delete "ie" and type the i again.
    expect("no boundary at the deleted part deletes further back and retypes", ngosen::countSurroundingDeletion("tiê", "ti", "e", {"tiê"}), Match::OldTail, 1, "i");
    expect("a copy that says nothing about the word", ngosen::countSurroundingDeletion("xyz", "ti", "e", {"ta"}), Match::None, 1);
    expect("no old tails and a stale copy", ngosen::countSurroundingDeletion("tie", "ti", "ê", {}), Match::None, 1);
    expect("the word would have to be crossed", ngosen::countSurroundingDeletion("ê", "", "e", {"ê"}), Match::None, 1);

    // mutter turns the count into bytes on its copy; a copy behind the app gives the wrong number.
    auto wrongBytes = [](const std::string& name, const ngosen::SurroundingDeletion& got, bool want) {
        if (got.wrongBytes == want)
            return;
        std::cerr << "FAIL: " << name << ": wrongBytes=" << got.wrongBytes << '\n';
        ++failures;
    };
    auto behind = [](const std::string& name, const ngosen::SurroundingDeletion& got, bool want) {
        if (got.behind == want)
            return;
        std::cerr << "FAIL: " << name << ": behind=" << got.behind << '\n';
        ++failures;
    };
    const auto pastBreak = ngosen::countSurroundingDeletion("ngư\n", "ng", "ư", {});
    expect("a line break past the word is deleted with it", pastBreak, Match::Fresh, 2);
    if (!pastBreak.pastLineBreak) {
        std::cerr << "FAIL: a line break past the word is noted\n";
        ++failures;
    }
    behind("the copy lacks the last key", ngosen::countSurroundingDeletion("viê", "vi", "êt", {}), true);
    behind("the copy lacks the only deleted letter", ngosen::countSurroundingDeletion("vi", "vi", "e", {}), true);
    behind("the copy lacks letters before the deleted part", ngosen::countSurroundingDeletion("t", "ti", "e", {}), true);
    behind("a fresh copy is not behind", ngosen::countSurroundingDeletion("viêt", "vi", "êt", {}), false);
    behind("another word is not behind", ngosen::countSurroundingDeletion("nam", "vi", "êt", {}), false);
    behind("an empty copy with no prefix says nothing", ngosen::countSurroundingDeletion("", "", "e", {}), false);
    wrongBytes("an empty copy cannot hold the deleted letter", ngosen::countSurroundingDeletion("", "vi", "e", {}), true);
    wrongBytes("a one-byte letter for a one-byte part", ngosen::countSurroundingDeletion("v", "vi", "e", {}), false);
    wrongBytes("one-byte letters for a part with ê", ngosen::countSurroundingDeletion("vi", "vi", "êt", {}), true);
    wrongBytes("a fresh copy", ngosen::countSurroundingDeletion("tiê", "ti", "ê", {"tie"}), false);

    using Verdict = ngosen::SurroundingVerdict;
    expectVerdict("the replaced word", ngosen::judgeSurroundingReport("nam tiê", "ti", "e", "ê", 0), Verdict::Correct);
    expectVerdict("the replaced word with keys typed after it", ngosen::judgeSurroundingReport("nam tiên", "ti", "e", "ê", 1), Verdict::Correct);
    expectVerdict("a report that shows only the first key typed after", ngosen::judgeSurroundingReport("nam tiên", "ti", "e", "ê", 2), Verdict::Correct);
    expectVerdict("a Space after the word ended it", ngosen::judgeSurroundingReport("nam việt ", "vi", "êt", "ệt", 1), Verdict::Correct);
    expectVerdict("more text than keys typed since", ngosen::judgeSurroundingReport("nam tiênx", "ti", "e", "ê", 1), Verdict::NoAnswer);
    expectVerdict("the old part left before the new one", ngosen::judgeSurroundingReport("nam tieê", "ti", "e", "ê", 0), Verdict::DroppedDeletion);
    // With no prefix, "dđ" also ends with the correct shape "đ".
    expectVerdict("a dropped deletion at the start of a word", ngosen::judgeSurroundingReport("dđ", "", "d", "đ", 0), Verdict::DroppedDeletion);
    expectVerdict("the first letter of the old part left", ngosen::judgeSurroundingReport("hwa Viĩn", "V", "in", "ĩn", 0), Verdict::ShortDeletion);
    expectVerdict("a left-over letter with a mark", ngosen::judgeSurroundingReport("nam tiêếngx", "ti", "êng", "ếng", 1), Verdict::ShortDeletion);
    // With no prefix, an i before the word is not a left-over part.
    expectVerdict("a letter before a word replaced from its start", ngosen::judgeSurroundingReport("iĩn", "", "in", "ĩn", 0), Verdict::Correct);
    expectVerdict("too many bytes deleted before the new part", ngosen::judgeSurroundingReport("tiííiếng", "ti", "ê", "ế", 2), Verdict::WrongEarlierPart);
    expectVerdict("the report from before the replacement", ngosen::judgeSurroundingReport("nam tie", "ti", "e", "ê", 0), Verdict::NoAnswer);
    expectVerdict("the deletion applied, the commit not yet", ngosen::judgeSurroundingReport("nam ti", "ti", "e", "ê", 0), Verdict::NoAnswer);
    // The commit landed after one of three backspaces in Firefox's snap; the other two erased its end.
    expectOvertaken("one backspace before the commit", ngosen::showsBackspacesAfterCommit("tiênế", "ti", "êng", "ếng", 0), true);
    expectOvertaken("two backspaces before the commit, keys typed since", ngosen::showsBackspacesAfterCommit("nam tiêến v", "nam ti", "êng", "ếng", 2), true);
    expectOvertaken("a two-letter replacement", ngosen::showsBackspacesAfterCommit("có dâấ", "có d", "âu", "ấu", 0), true);
    expectOvertaken("the replaced word", ngosen::showsBackspacesAfterCommit("tiếng", "ti", "êng", "ếng", 0), false);
    expectOvertaken("the report from before the replacement", ngosen::showsBackspacesAfterCommit("tiêng", "ti", "êng", "ếng", 0), false);
    expectOvertaken("the deletion applied, the commit not yet", ngosen::showsBackspacesAfterCommit("ti", "ti", "êng", "ếng", 0), false);
    expectOvertaken("a one-letter commit erased, a key typed after it", ngosen::showsBackspacesAfterCommit("nam ga ", "nam g", "a", "á", 1), true);
    expectOvertaken("a one-letter commit erased, or a report from before it", ngosen::showsBackspacesAfterCommit("nam ga", "nam g", "a", "á", 1), false);
    if (failures == 0)
        std::cout << "all surrounding count checks passed\n";
    return failures == 0 ? 0 : 1;
}
