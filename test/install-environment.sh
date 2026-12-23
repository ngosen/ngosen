#!/bin/sh
# install-environment.sh <build dir>: the install sets the session variables kitty needs on X11.
set -eu
dest=$(mktemp -d)
trap 'rm -rf "$dest"' EXIT
DESTDIR="$dest" cmake --install "$1" --prefix /usr >/dev/null
fail() {
    echo "FAIL: $1" >&2
    exit 1
}
file="$dest/usr/lib/environment.d/60-ngosen.conf"
grep -qxF 'GLFW_IM_MODULE=${GLFW_IM_MODULE:-ibus}' "$file" 2>/dev/null || fail "$file does not default GLFW_IM_MODULE to ibus"
# Sessions that do not take the systemd user environment (LightDM: Cinnamon, Xfce, MATE) read profile.d.
# Under /etc for a /usr prefix, /etc/opt for an /opt one, under the prefix otherwise.
profile=$(find "$dest" -path '*/etc/*profile.d/ngosen.sh')
[ -n "$profile" ] || fail "profile.d/ngosen.sh is not installed"
[ "$(env -i sh -c ". '$profile'; sh -c 'echo \$GLFW_IM_MODULE'")" = ibus ] || fail "$profile does not export GLFW_IM_MODULE=ibus"
[ "$(env -i GLFW_IM_MODULE=other sh -c ". '$profile'; echo \$GLFW_IM_MODULE")" = other ] || fail "$profile overrides a value the user set"
[ -z "$(env -i GLFW_IM_MODULE= sh -c ". '$profile'; echo \$GLFW_IM_MODULE")" ] || fail "$profile overrides an empty value the user set"
