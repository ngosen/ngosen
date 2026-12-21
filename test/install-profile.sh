#!/bin/bash
# Checks that install.sh tells the migration addon when it adds Ngó Sen for a new account.
#
#   test/install-profile.sh <source dir>
set -euo pipefail

top=${1:?usage: install-profile.sh <source dir>}
failures=0
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
profile=$home/fcitx5/profile
conf=$home/fcitx5/conf
mark=$conf/ngosen-new-account

# install.sh runs main on its last line, so only the functions under test are loaded.
# shellcheck source=/dev/null
source <(for f in has_ngosen_in_profile has_keyboard_in_profile write_ngosen_profile mark_new_account \
    add_ngosen_to_profile; do
    sed -n "/^$f() {/,/^}/p" "$top/install.sh"
done)

config_home() { printf '%s' "$home"; }
default_layout() { printf 'us'; }
# add_ngosen_to_profile appends to it.
# shellcheck disable=SC2034
session_changes=()

check() {
    local name=$1
    shift
    if ! "$@"; then
        echo "FAIL: $name"
        failures=$((failures + 1))
    fi
}

# A profile with a second group, the case the addon took for an account from before settings.
start() {
    rm -rf "${home:?}/fcitx5"
    mkdir -p "$(dirname "$profile")"
    printf '[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM=keyboard-us\n\n[Groups/0/Items/0]\nName=keyboard-us\nLayout=\n\n' >"$profile"
    printf '[Groups/1]\nName=French\nDefault Layout=fr\nDefaultIM=keyboard-fr\n\n[Groups/1/Items/0]\nName=keyboard-fr\nLayout=\n\n' >>"$profile"
    printf '[GroupOrder]\n0=Default\n1=French\n' >>"$profile"
}

start
add_ngosen_to_profile
check "Ngó Sen is added next to the first keyboard" grep -qx 'Name=ngosen' "$profile"
check "the second group stays" grep -qx 'Name=keyboard-fr' "$profile"
check "the first group starts on Ngó Sen" grep -qx 'DefaultIM=ngosen' "$profile"
check "the second group keeps its default" grep -qx 'DefaultIM=keyboard-fr' "$profile"
check "a new account is marked for the addon" test -e "$mark"

rm -rf "${home:?}/fcitx5"
add_ngosen_to_profile
check "an account without a profile is marked too" test -e "$mark"

start
mkdir -p "$conf"
: >"$conf/ngosen.conf"
add_ngosen_to_profile
check "an account with settings is not marked" test ! -e "$mark"

start
mkdir -p "$conf"
: >"$conf/lotus.conf"
add_ngosen_to_profile
check "an account with fcitx5-lotus settings is not marked" test ! -e "$mark"

start
sed -i 's/^Name=keyboard-fr$/Name=lotus/' "$profile"
add_ngosen_to_profile
check "an account with fcitx5-lotus in its profile is not marked" test ! -e "$mark"

start
printf '\n[Groups/0/Items/1]\nName=ngosen\nLayout=\n' >>"$profile"
add_ngosen_to_profile
check "a profile that lists Ngó Sen already is not marked" test ! -e "$mark"

if [ "$failures" -gt 0 ]; then
    exit 1
fi
echo "install-profile: all checks passed"
