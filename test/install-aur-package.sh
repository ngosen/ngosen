#!/bin/bash
# Checks how install.sh treats an AUR package that only provides fcitx5-ngosen: pacman finds it by
# that name but removes it only by its own.
#
#   test/install-aur-package.sh <source dir>
# The functions under test read the variables set here.
# shellcheck disable=SC2034
set -euo pipefail

top=${1:?usage: install-aur-package.sh <source dir>}
failures=0

# install.sh runs main on its last line, so only the functions under test are loaded.
# shellcheck source=/dev/null
source <(for f in is_package_installed set_remove_command check_aur_package check_other_edition; do
    sed -n "/^$f() {/,/^}/p" "$top/install.sh"
done)

die() {
    echo "$*"
    exit 1
}
say() { printf '%s\n' "$*"; }
is_ostree() { return 1; }
# An Arch machine, wherever the test runs.
command() { [ "$1" = -v ] && [ "$2" = pacman ]; }
# What "pacman -Q <name>" finds: the package itself, or the one that provides it.
pacman() {
    [ "$2" = "$provided" ] || return 1
    echo "$installed"
}
manager=pacman
latest=https://github.com/ngosen/ngosen/releases/latest/download
RELEASE_URL=$latest

check() {
    if [ "$2" != "$3" ]; then
        echo "FAIL: $1: got '$2', want '$3'"
        failures=$((failures + 1))
    fi
}

removal() {
    local -a remove
    set_remove_command "$1"
    echo "${remove[*]}"
}

kept_package() {
    aur_package=
    check_aur_package
    echo "$aur_package"
}

package_name=fcitx5-ngosen
edition=fcitx5
provided=fcitx5-ngosen
installed=fcitx5-ngosen-bin
check "uninstall names the prebuilt package" "$(removal fcitx5-ngosen)" "pacman -R --noconfirm fcitx5-ngosen-bin"
check "the prebuilt package is kept" "$(kept_package)" fcitx5-ngosen-bin

RELEASE_URL=https://github.com/ngosen/ngosen/releases/download/next-build
check "a chosen release asks to remove the prebuilt package" "$(kept_package || true)" \
    "máy đang có gói fcitx5-ngosen-bin từ AUR; gỡ gói đó trước rồi chạy lại:  sudo pacman -R fcitx5-ngosen-bin"
RELEASE_URL=$latest

installed=fcitx5-ngosen
check "uninstall names the package itself" "$(removal fcitx5-ngosen)" "pacman -R --noconfirm fcitx5-ngosen"
check "the package itself is replaced" "$(kept_package)" ""

provided=none
check "uninstall without a package keeps the name" "$(removal fcitx5-ngosen)" "pacman -R --noconfirm fcitx5-ngosen"
check "nothing is kept on a new machine" "$(kept_package)" ""

package_name=ibus-ngosen
edition=ibus
provided=fcitx5-ngosen
installed=fcitx5-ngosen-bin
check "switching editions names the prebuilt package" "$(check_other_edition | tail -n 1)" \
    "Gỡ gói đó trước rồi chạy lại lệnh này:  sudo pacman -R --noconfirm fcitx5-ngosen-bin"

[ "$failures" -eq 0 ] && echo "all checks passed"
exit "$((failures > 0))"
