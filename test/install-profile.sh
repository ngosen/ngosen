#!/bin/bash
# Checks how install.sh adds Ngó Sen to the fcitx5 profile.
#
#   test/install-profile.sh <source dir>
set -euo pipefail

top=${1:?usage: install-profile.sh <source dir>}
failures=0
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
profile=$home/fcitx5/profile

# install.sh runs main on its last line, so only the functions under test are loaded.
# shellcheck source=/dev/null
source <(for f in has_ngosen_in_profile has_keyboard_in_profile write_ngosen_profile first_group_lone_keyboard \
    replace_first_group_keyboard add_ngosen_to_profile; do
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

# The lines of one section, without its header.
section() { awk -v want="[$1]" '/^\[/ { on = $0 == want; next } on && NF' "$profile"; }
has() { grep -qFx -- "$2" <<<"$(section "$1")"; }
lacks() { ! has "$@"; }
no_section() { ! grep -qFx -- "[$1]" "$profile"; }

two_groups() {
    mkdir -p "$(dirname "$profile")"
    printf '[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM=keyboard-us\n\n[Groups/0/Items/0]\nName=keyboard-us\nLayout=\n\n' >"$profile"
    printf '[Groups/1]\nName=French\nDefault Layout=fr\nDefaultIM=keyboard-fr\n\n[Groups/1/Items/0]\nName=keyboard-fr\nLayout=\n\n' >>"$profile"
    printf '[GroupOrder]\n0=Default\n1=French\n' >>"$profile"
}

rm -f "$profile"
add_ngosen_to_profile
check "a new profile holds Ngó Sen" has Groups/0/Items/0 Name=ngosen
check "a new profile uses the desktop layout" has Groups/0 "Default Layout=us"

mkdir -p "$(dirname "$profile")"
printf '[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM=keyboard-de\n\n[Groups/0/Items/0]\nName=keyboard-de\nLayout=\n\n[GroupOrder]\n0=Default\n' >"$profile"
add_ngosen_to_profile
check "Ngó Sen takes the place of the only keyboard" has Groups/0/Items/0 Name=ngosen
check "the only group keeps the keyboard's layout" has Groups/0 "Default Layout=de"
check "the only group lists no keyboard" no_section Groups/0/Items/1

# Ngó Sen left next to the keyboard would make the next fcitx5 start take a new user for an old one.
two_groups
add_ngosen_to_profile
check "with two groups Ngó Sen takes the first keyboard's place" has Groups/0/Items/0 Name=ngosen
check "with two groups the first group lists Ngó Sen alone" no_section Groups/0/Items/1
check "with two groups the first group starts on Ngó Sen" has Groups/0 DefaultIM=ngosen
check "with two groups the first group keeps the keyboard's layout" has Groups/0 "Default Layout=us"
check "the second group stays" has Groups/1/Items/0 Name=keyboard-fr
check "the second group keeps its default" has Groups/1 DefaultIM=keyboard-fr
check "the group order stays" has GroupOrder 1=French

mkdir -p "$(dirname "$profile")"
printf '[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM=keyboard-us\n\n[Groups/0/Items/0]\nName=keyboard-us\nLayout=\n\n[Groups/0/Items/1]\nName=keyboard-fr\nLayout=\n\n[GroupOrder]\n0=Default\n' >"$profile"
add_ngosen_to_profile
check "two keyboards stay" has Groups/0/Items/1 Name=keyboard-fr
check "Ngó Sen comes after two keyboards" has Groups/0/Items/2 Name=ngosen

cp "$profile" "$home/before"
add_ngosen_to_profile
check "a profile with Ngó Sen is left alone" cmp -s "$profile" "$home/before"

if [ "$failures" -gt 0 ]; then
    exit 1
fi
echo "install-profile: all checks passed"
