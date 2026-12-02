#!/bin/sh
# Run only on disposable desktop CI machines. Use a local manager and a fresh test credential.
set -eu
case "$(uname -s)" in
  Linux)
    sudo apt-get install -y ./artifacts/*.deb
    helper=/usr/bin/rela
    state=/var/lib/rela-network
    resource=/usr/lib/Rela/engine
    ;;
  Darwin)
    sudo installer -pkg "$(find artifacts -name '*.pkg')" -target /
    helper=/Library/PrivilegedHelperTools/com.starxy.rela.network/rela
    state=/var/db/com.starxy.rela.network
    resource=/Applications/Rela.app/Contents/Resources/engine
    ;;
esac
test -x "$helper"
test -x "$resource/easytier-cli"
test -x "$resource/easytier-core"
test -f "$(dirname "$resource")/THIRD-PARTY-NOTICES.md"
test -f "$(dirname "$resource")/third-party-licenses/EasyTier-LGPL-3.0.txt"
test -f "$(dirname "$resource")/third-party-sources/easytier/private-management.patch"
if [ "$(uname -s)" = Linux ]; then
    xvfb-run -a dbus-run-session -- sh -ec '
        /usr/bin/rela &
        app=$!
        trap "kill $app 2>/dev/null || true" EXIT
        timeout 30 xdotool search --sync --onlyvisible --pid "$app" --name "^Rela$"
        cargo test --locked --test unix_desktop -- --ignored'
else
    open /Applications/Rela.app
    swift scripts/test-macos-window.swift
    cargo test --locked --test unix_desktop -- --ignored
fi
sudo "$helper" --network-install "$(id -u)"
trap 'sudo "$helper" --network-remove' EXIT
i=0
while [ ! -S "$state/control.sock" ] && [ "$i" -lt 50 ]; do i=$((i+1)); sleep 0.2; done
test -S "$state/control.sock"
RELA_TEST_INSTALLED_SERVICE=1 RELA_TEST_INSTALLED_RESOURCES="$(dirname "$resource")" cargo test --locked --test handshake -- --nocapture
test ! -r "$state/core.toml"
sudo "$helper" --network-remove
test ! -e "$state"
trap - EXIT
