# AGENTS.md

Rules for anyone (human or coding agent) changing this repository. [CONTRIBUTING](CONTRIBUTING.en.md)
still applies; this file adds what it leaves out.

These rules exist because fcitx5-lotus reviewers, when we still sent patches there, said they were
hard to read: Vietnamese identifiers, too many core changes at once, long AI-sounding PR text, and
claims they could not check (LotusInputMethod/fcitx5-lotus#476 and
LotusInputMethod/fcitx5-lotus#492). Measured on 2026-09-26:

|                                                 | fcitx5-lotus           | Our patches        |
| ----------------------------------------------- | ---------------------- | ------------------ |
| Comment lines per code line (`src/`, `server/`) | 0.04                   | 0.29 (added lines) |
| Median comment block                            | 1 line                 | 3 lines            |
| Median issue/PR comment there                   | 140 chars (maintainer) | 2,174 chars        |

Most of this work is done with an AI coding agent. That is allowed, but the output has to read like
a careful human wrote it, and the person sending it must be able to explain every line.

## Code

- **English only** for identifiers, comments, log strings and commit messages. User-facing UI
  strings stay translatable (`_()`), with Vietnamese in `po/vi.po`.
- **Comments say why, not what or how.** If a comment describes what the code does, rename things
  instead. Most comments are one line; a block of more than 3 lines needs a real reason.
- **No measurements, dates or history in code.** "Measured 0/60 wrong at 70 ms", "the old path
  slept here", "since 20/09" belong in the commit message or PR. Refer to a real issue as `#123`.
  No internal labels (`v7`, `B33`, `AF-0012`, session names) anywhere in the repo.
- **Reuse what exists.** Log with `NGOSEN_DEBUG/INFO/WARN/ERROR` (`src/core/ngosen-log.h`); use fcitx5
  and libc facilities (event loop timers, `syslog()`) before writing a new mechanism.
- **Fix reported problems.** Do not add code for cases no user hits ("200 keys per second"). If only
  a test harness triggers it, file a low-priority issue instead of changing core code.
- **Match surrounding code.** clang-format (`.clang-format`), ruff for `settings-gui/`, existing
  naming (`camelCase` functions, `snake_case_` members). Functions under ~50 lines.
- **No "lotus" in names.** The project is Ngó Sen; a file, class, function, constant, macro or
  environment variable uses `ngosen`/`NgoSen`/`NGOSEN_` or a plain descriptive name. The lotus
  names left are the ones users' machines still have: the files `src/ngosen-migration.cpp` carries
  over.
  Runtime names users already have change only together with a migration step.
  `misc/check-new-names.sh` enforces this in CI.
- **Run clang-format before pushing.** CI fails on any formatting diff, including alignment of
  neighbouring declarations.
- **Build as C++17.** `CMakeLists.txt` sets C++17, so no `std::string::starts_with` and the like;
  use `isStartsWith` (`src/core/ngosen-strings.h`).
- **A bug fix comes with a test that fails without it.** Check this by undoing the fix (or breaking
  its guard) and watching that test, and only that test, fail.
- **Keep the evidence of every measured run.** Each run in a real app, right or wrong, saves what a
  fault could need: the full fcitx5 log, the typing log (`SaveTypingLog`), the text typed and
  expected, package and app versions, and a screenshot of a wrong run. A run with something missing
  says so. Repeating a long round because nothing was kept costs far more than storing it.
- **Handle apps by how they behave, not by name.** Check what the field reports (capability flags,
  surrounding text, frontend) before matching a program name; match a name only when nothing the app
  reports tells it apart, and say in a comment what behaviour the name stands for.
- **Keep fcitx5 out of the typing logic.** It lives in `src/core/`, built as `ngosen_core` with no
  fcitx5 include path, so an fcitx5 include there fails the build. Text, keys and deletions go to
  the app through `ngosen::Host` (`src/core/ngosen-host.h`), so tests can drive the same logic
  through a fake app field. Key presses arrive as `ngosen::KeyPress`
  (`src/core/ngosen-key.h`). New code in `src/core/ngosen-state.cpp` calls `host_` instead of the
  `InputContext`, and checks for how an app behaves go in `src/core/ngosen-app-quirks.cpp`, reading
  the field `host_` reports. Settings and what all fields share (dictionary, macro table, custom
  keymap) come from `engine_`, an `ngosen::EngineResources`
  (`src/core/ngosen-engine-resources.h`); a new setting is added to `ngosen::Options` and copied in
  `NgoSenEngine::syncOptions`. UTF-8, the clock and logging use `src/core/ngosen-utf8.h`,
  `src/core/ngosen-clock.h` and `src/core/ngosen-log.h`.
- **Never forward backspaces to SDL games.** SDL takes only commits and preedit, so forwarded
  backspaces never reach it; it needs real key presses, which only XTEST on an X11 session provides.
  When changing which frontends forward backspaces, keep the `sdlGetsNoDeletion` checks in
  `test/ibus-dbus-forward-backspaces.cpp` and the SDL case in `test/x11-xtest-replacement.cpp`
  passing.
- **XIM clients on an X11 session delete through XTEST.** A forwarded key that reaches a client
  during one of its own XIM requests can come back after the commit (WordCraft), while XTEST keys
  queue in order like typed ones. Under Xwayland, where XTEST asks the user first, Wine and
  WordCraft get key events sent to their window; other XIM clients forward, since Emacs and XInput2
  clients drop sent events. GPUI apps (Zed, rusty-teams) forward on X11 too, with the commit right behind
  the backspaces, so they draw the new letter in the same frame (#1406). Minecraft Java
  gets forwarded keys on both: its GLFW drops a key press not newer than the last one, and pressed
  backspaces share one time. xterm erases with a DEL
  in the commit, on X11 and Xwayland alike. Keep the XIM cases in `test/x11-xtest-replacement.cpp`
  passing.
- **Reuse one build directory.** A full Rust or C++ build writes over 1 GB, and a new directory
  per experiment wears out the SSD and fills it. Rebuild in one CMake build directory; make a second
  only when two builds must exist side by side, and delete it when done. Do not share one
  `CARGO_TARGET_DIR` between worktrees: Cargo locks it, so parallel builds wait for each other. To
  keep Cargo's intermediate files off the disk, set `build.build-dir` (Cargo 1.91+) in
  `~/.cargo/config.toml`, for example `"/tmp/cargo-build/{workspace-path-hash}"` on a tmpfs `/tmp`.

## Commits

- Conventional Commits, imperative subject of at most 72 characters: `fix(sen): select with
right Shift`.
- The body says what was wrong for the user and why this fixes it. Numbers go here, one line each,
  with how they were measured: `Tested: Writer, 60 words, 0 wrong (was 30).`
- One logical change per commit; every commit builds and passes `ctest`.
- No AI trailer in commits. AI assistance is disclosed in PR descriptions and comments, which end with
  the line `Assisted-by: AI`.

## Pull requests

In this repository, every change goes through a PR (branches are deleted on merge). Features and everything
else go into `next`; a fix for a bug in the current release goes into `patch`, which ships as the next
X.Y.Z+1 and is then merged into `next`. Never merge into `main` directly: `install.sh` is downloaded from
there, so whatever lands on `main` runs on users' machines. What to update
after a merge and for a release is listed in [RELEASING.md](RELEASING.md).
Once a PR is merged or closed, remove its worktree with `git worktree remove`: a forgotten one keeps
its build directory on the SSD and holds its branch, so no other worktree can check that branch out.
A PR that changes what `install.sh` sets up for a desktop also updates "Thiết lập sau khi cài package" in
the README: people who install from a repository or a package file only get those steps from there.
Each such PR adds a line under `## [Chưa phát hành]` in [CHANGELOG.md](CHANGELOG.md): what
changed for the user, with the PR number. The changelog is written in Vietnamese, since most of its
readers are Vietnamese users; keep English tech terms as in "Writing issues and PR text" below.
Users skim it to learn what is different for them, so each entry is short (see "Changelog entries").
A PR that adds, changes or removes an entry under "Khắc phục sự cố thường gặp" in the README updates
[docs/ai-help.md](docs/ai-help.md) too: users hand that page to an AI assistant.
Refer to issues in other repositories as `owner/repo#123`, since a bare `#123` links to this one.
Ngó Sen does not take patches from fcitx5-lotus; learn from other input methods and write the code here.

To other projects:

- **Open an issue first**, get the maintainer's agreement on the direction, then send code. PRs sent
  cold have been closed without comment (LotusInputMethod/fcitx5-lotus#452).
- **One concern per PR**, based on that project's current development branch. A bug fix, a refactor
  and a rename are three PRs. If the description needs headings, the PR is probably too big.
- **Keep core changes small.** The maintainer reviews alone in spare time; a PR worth sending costs
  less to review than it gives back. Prefer an off-by-default option over a behaviour change.
- **CI must pass** (clang-format, build, tests) before asking for review.
- **Say what was not tested** (other desktops, X11, other browsers). Never tick a checklist box that
  was not actually run.

## Changelog entries

Users said long entries were hard to read. An entry under `## [Chưa phát hành]`:

- Is one or two short sentences: what the user now sees or can do, not how it was found or built.
- Names a setting in **bold** as the settings window shows it, so it can be found.
- Has at most one example, in backticks, when it makes the change clear.
- Says in one clause that existing users keep their setting, when a default changes.
- Leaves out timings, code paths, test notes ("not tested in a real app") and lists of every
  sub-option; those belong in the PR.
- Ends with its PR reference: `(#1517)` or `(#1546, ngosen/ibus-ngosen#276)`.

Too long: "Với **Gõ ngắn** (có từ bản 1.19.0), gõ `fairb` (Telex) hoặc `fai39` (VNI) rồi bấm Backspace nay
ra lại `phải`, trước đây còn `fair` hoặc `fai3`. Số cân như `ca1kg` nay giữ nguyên…"
Short: "**Gõ ngắn**: gõ `fairb` rồi bấm Backspace nay ra lại `phải`. (#1517)"

`misc/check-changelog.py` fails CI when an entry is over 250 characters, not counting code spans
and the PR reference.

## Writing issues and PR text

These rules apply to text posted to other projects, written in that project's language.

- **Short.** Aim for under 800 characters, excluding code blocks and logs. Longer detail goes in a
  linked file in this repository, not in the comment.
- **Problem first:** what the user sees, how to reproduce, environment (version, desktop, app,
  `fcitx5-diagnose`). Then the proposed fix in one or two sentences, pointing at the function.
- **Keep English tech terms**: focus, commit, preedit, surrounding text, backspace, event, timeout,
  test, log, app, window. Do not invent Vietnamese for them ("tiêu điểm", "đối chứng dương",
  "gốc rễ" read as machine translation to this community).
- **Only checkable claims.** Every number says how it was measured. Separate facts from guesses and
  label guesses. Drop trade-offs and theories you cannot demonstrate.
- **No AI filler**: no bold-heavy structure, no "root cause analysis" headings, no restating the
  question, no summary of the summary. Write the way the maintainer writes: plain and direct.
- **The human sends it.** Draft with the agent if needed, then cut it down and make sure you can
  answer questions about every sentence without asking the agent.

## Checklist before posting to another project

1. Would the maintainer understand the problem from the first two sentences?
2. Is it under 800 characters (not counting code)?
3. Is every number reproducible from what the text says?
4. Is there exactly one concern?
5. Are all identifiers and comments in the diff English, short, and free of history?
6. Does CI pass on the branch?

## Sources

- Linux kernel [coding style: commenting](https://www.kernel.org/doc/html/latest/process/coding-style.html)
  and [submitting patches](https://www.kernel.org/doc/html/latest/process/submitting-patches.html)
- Google [C++ style: comments](https://google.github.io/styleguide/cppguide.html#Comments) and
  [small CLs](https://google.github.io/eng-practices/review/developer/small-cls.html)
- [LLVM AI tool policy](https://llvm.org/docs/AIToolPolicy.html),
  [Ghostty AI policy](https://github.com/ghostty-org/ghostty/blob/main/AI_POLICY.md),
  [curl contribution guide](https://curl.se/dev/contribute.html)
- Simon Tatham, [How to Report Bugs Effectively](https://www.chiark.greenend.org.uk/~sgtatham/bugs.html)
