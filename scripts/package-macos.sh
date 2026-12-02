#!/bin/sh
# Package the desktop app and a root-owned copy used only for network maintenance.
set -eu
cd "$(dirname "$0")/.."
app=target/release/bundle/macos/Rela.app
version=$(node -p 'require("./package.json").version')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root="$work/root"
helper="$root/Library/PrivilegedHelperTools/com.starxy.rela.network"
mkdir -p "$root/Applications" "$helper" "$work/scripts" artifacts
ditto "$app" "$root/Applications/Rela.app"
binary=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Contents/Info.plist")
install -m 0755 "$app/Contents/MacOS/$binary" "$helper/rela"
install -m 0755 "$app/Contents/Resources/engine/easytier-core" "$helper/easytier-core"
install -m 0755 "$app/Contents/Resources/engine/easytier-cli" "$helper/easytier-cli"
install -m 0755 src-tauri/installer/macos/postinstall "$work/scripts/postinstall"
pkgbuild --analyze --root "$root" "$work/components.plist"
/usr/libexec/PlistBuddy -c 'Set :0:BundleIsRelocatable false' "$work/components.plist"
pkgbuild --root "$root" --component-plist "$work/components.plist" --scripts "$work/scripts" \
    --ownership recommended --install-location / --identifier com.starxy.rela.installer \
    --version "$version" "artifacts/Rela-$version-macos-$(uname -m).pkg"
