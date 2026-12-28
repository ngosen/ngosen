# Releasing

What to update when a pull request is merged and when a version is released. The website
([ngosen/ngosen.github.io](https://github.com/ngosen/ngosen.github.io)) copies its claims from this
repository, so it comes last in both lists; its own rules are in that repository's `AGENTS.md`.

## After a pull request is merged

- `CHANGELOG.md`: one line under `## [Chưa phát hành]` saying what changed for the user, with the PR number.
  Part of every PR, not a follow-up.
- `README.md`: when a feature or the list of highlights changes.
- Website: only when users can see the change. Unreleased changes are not announced as
  a new version.

## Branches and pace

- `next` holds features. A feature release (`X.Y.0`) carries one main feature, so a finished feature
  whose turn has not come is turned off on the release branch. Few people run the `next-build`
  pre-release, so instead of waiting on it, the packages from the release PR are typed on an X11 and a
  Wayland test machine before the release.
- `patch` holds fixes for the current release. A bug-fix release (`X.Y.Z+1`) is cut from `patch` when a
  serious bug (lost text, hangs, no typing) is fixed; minor fixes wait for the next release.
- After a bug-fix release, merge `main` into `next` and into `patch` through PRs, so both carry the
  release commit and its CHANGELOG section. Git merges CHANGELOG.md without a conflict but can put
  the target branch's unreleased lines under the released heading; compare each released section
  with `main` before merging. After a feature release, fast-forward
  `patch` to `main`:
  `gh api -X PATCH repos/ngosen/ngosen/git/refs/heads/patch -f sha=<merge commit on main>`.

## Releasing a version

The release is `X.Y.Z-N` (`N` is the packaging revision) with epoch 1, tagged `ngosen-X.Y.Z-N`.

1. On a `release/X.Y.Z` branch made from `next` (feature release) or `patch` (bug-fix release), set the
   version everywhere:
   - `CMakeLists.txt` (`project(... VERSION X.Y.Z)`)
   - `packaging/arch/PKGBUILD`, `packaging/aur/PKGBUILD` and `packaging/aur/bin/PKGBUILD` (`pkgver`,
     `pkgrel`, and `license` in the two AUR ones as in the Arch one)
   - `packaging/rpm/fedora/fcitx5-ngosen.spec` and `packaging/rpm/opensuse/fcitx5-ngosen.spec` (`Version`,
     `Release`, a new `%changelog` entry)
   - `packaging/debian/changelog` (new entry `fcitx5-ngosen (1:X.Y.Z-N)`)
   - `io.github.ngosen.NgoSen.metainfo.xml.in.in` (release `date`)
   - `.github/ISSUE_TEMPLATE/bug_report.yml` (example version)

   `packaging/check-version.sh X.Y.Z-N` must print no `MISMATCH`.

   A feature release (`Z` = 0) is announced once by a desktop notification that opens the "Có gì mới &
   mẹo" page, so also update `settings-gui/core/whats_new_content.py` (a card per new feature, newest
   release first) and the notification text in `src/ngosen-engine.cpp` with its `po/` entries. A bug-fix
   release shows nothing.

2. `CHANGELOG.md`: turn `## [Chưa phát hành]` into `## [X.Y.Z-N] — DD/MM/YYYY` with a one-line summary and a
   link to the release, and start a new empty `## [Chưa phát hành]`.
3. `packaging/release-notes.md` becomes the release page and covers this version only: replace the
   previous version's text, do not add above it. Older versions stay in the CHANGELOG and on their own
   release pages. The first paragraph says in one sentence what this version fixes or adds (the CHANGELOG
   summary), followed by at most six list items, one change each. "Đã test những gì" lists only what was
   typed on this version, one list item per system, then what is still wrong and what was not tested.
   Systems not tested this time stay under "đã được gõ thử ở các version trước" or "chỉ được build".
   Keep each paragraph on one line: GitHub breaks lines on the release page where the file does.
   `misc/check-release-notes.py` fails CI when the file holds a second version or grows past its limits.
4. Merge the PR once CI passes, then tag the merge commit on `main` through the API, not from a local
   checkout, where a stale local tag can point at the wrong commit:

   ```
   gh api repos/ngosen/ngosen/git/refs -f ref=refs/tags/ngosen-X.Y.Z-N -f sha=<merge commit>
   ```

   The release workflow refuses a tag that is not on `main` or that disagrees with the packaging files.

5. Check the draft release before publishing:
   - all packages and `SHA256SUMS` are attached, and the sums match;
   - every numbered Fedora row in `.github/package-matrix.json` has its package, since the release
     publishes whatever was built;
   - every package reports `1:X.Y.Z-N`;
   - each pattern `install.sh` looks for matches exactly one line of `SHA256SUMS`.
6. The maintainer publishes it:
   `gh release edit ngosen-X.Y.Z-N --repo ngosen/ngosen --draft=false --latest`.
   Publishing starts three workflows; check that all pass. If one fails, rerun it from the Actions tab,
   or with `gh workflow run <file> --ref <tag>`:
   - `Fedora COPR` (`copr.yml`) builds the tag in `nguyenphi/ngosen`;
   - `AUR` (`aur.yml`) pushes `packaging/aur/PKGBUILD` to the AUR package `fcitx5-ngosen`, with the
     checksum of the tag's tarball, and `packaging/aur/bin/PKGBUILD` to `fcitx5-ngosen-bin`, which
     installs the Arch package attached to the release, and `packaging/aur/git/PKGBUILD` to
     `fcitx5-ngosen-git`, which builds `next`, using the `AUR_SSH_KEY` secret of the `release` environment.
     When `next` gains a dependency or moves an installed file, run `packaging/aur/publish.sh` from `next`
     instead of waiting for a release;
   - `Package repositories` (`package-repos.yml`) rebuilds the APT repository
     (`https://ngosen.github.io/ngosen/apt`, two newest releases), the pacman repository
     (`https://ngosen.github.io/ngosen/arch`, newest release) and the openSUSE repository
     (`https://ngosen.github.io/ngosen/opensuse`, two newest releases) on GitHub Pages, with the
     packages of ibus-ngosen and wl-ngosen next to these. A wl-ngosen without a release yet is
     skipped; a wl-ngosen release missing one kind of package stops the run.
   The merge into `main` already started `Nix binary cache` (`nix-cache.yml`), which uploads the NixOS
   builds to `ngosen.cachix.org`; check that it passed too. If its push step is refused, renew the
   `CACHIX_AUTH_TOKEN` secret.
7. Website, after the release is public: add the release entry, update the version and download links,
   and mirror any README changes to the intro and highlights. Publishing the site needs the
   maintainer's approval.
