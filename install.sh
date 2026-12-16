#!/bin/sh
# Install Upto from the latest GitHub release (Linux and macOS).
#
#   curl -fsSL https://raw.githubusercontent.com/bete7512/upto/main/install.sh | sh
#   wget -qO- https://raw.githubusercontent.com/bete7512/upto/main/install.sh | sh
#
# Or download it, read it, then run it:  sh install.sh
#
# Picks the right package: .deb (apt), .rpm (dnf/zypper/yum) or .dmg (macOS, to
# /Applications). Upto doesn't start recording until you tell it to.
# Set UPTO_VERSION=0.1.0 to install a specific version.
set -eu

REPO="bete7512/upto"
say() { printf '\033[1mupto:\033[0m %s\n' "$*"; }
die() { printf '\033[1;31mupto:\033[0m %s\n' "$*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || die "this installer needs '$1'"; }
need uname

# fetch URL [FILE]: print to stdout, or save to FILE. Uses curl or wget.
if command -v curl >/dev/null 2>&1; then
  fetch() { if [ $# -gt 1 ]; then curl -fL --progress-bar -o "$2" "$1"; else curl -fsSL "$1"; fi; }
elif command -v wget >/dev/null 2>&1; then
  fetch() { if [ $# -gt 1 ]; then wget -q -O "$2" "$1"; else wget -qO- "$1"; fi; }
else
  die "this installer needs curl or wget"
fi

if [ -n "${UPTO_VERSION:-}" ]; then
  version="${UPTO_VERSION#v}"
else
  version=$(fetch "https://api.github.com/repos/$REPO/releases/latest" |
    sed -n 's/.*"tag_name": *"v\{0,1\}\([^"]*\)".*/\1/p' | head -n1)
  [ -n "$version" ] || die "could not find a release; see https://github.com/$REPO/releases"
fi
base="https://github.com/$REPO/releases/download/v$version"

sudo_cmd() {
  if [ "$(id -u)" -eq 0 ]; then "$@"; else need sudo; sudo "$@"; fi
}

os=$(uname -s)
arch=$(uname -m)
case "$os" in
  Linux)
    case "$arch" in
      x86_64 | amd64) deb_arch=amd64; rpm_arch=x86_64 ;;
      aarch64 | arm64) deb_arch=arm64; rpm_arch=aarch64 ;;
      *) die "unsupported CPU: $arch" ;;
    esac
    if command -v apt-get >/dev/null 2>&1; then
      file="upto_${version}_${deb_arch}.deb"; kind=deb
    elif command -v dnf >/dev/null 2>&1 || command -v zypper >/dev/null 2>&1 || command -v yum >/dev/null 2>&1; then
      file="upto-${version}-1.${rpm_arch}.rpm"; kind=rpm
    else
      die "no package for this distribution yet; BUILDING.md explains how to build it"
    fi
    ;;
  Darwin)
    case "$arch" in
      arm64) file="Upto_${version}_aarch64.dmg" ;;
      x86_64) file="Upto_${version}_x64.dmg" ;;
      *) die "unsupported CPU: $arch" ;;
    esac
    kind=dmg
    ;;
  *) die "unsupported OS: $os (on Windows, use install.ps1)" ;;
esac

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
say "downloading Upto $version ($file)"
fetch "$base/$file" "$tmp/$file" || die "could not download $file"

fetch "$base/SHA256SUMS.txt" > "$tmp/SHA256SUMS.txt" || die "could not download the checksums"
expected=$(grep " $file\$" "$tmp/SHA256SUMS.txt" | cut -d' ' -f1)
if command -v sha256sum >/dev/null 2>&1; then actual=$(sha256sum "$tmp/$file" | cut -d' ' -f1)
else actual=$(shasum -a 256 "$tmp/$file" | cut -d' ' -f1); fi
[ -n "$expected" ] && [ "$expected" = "$actual" ] || die "checksum mismatch for $file"
say "checksum verified"

# stop_old PROGRAM: an older recorder would otherwise keep running.
stop_old() { if [ -x "$1" ]; then "$1" stop >/dev/null 2>&1 || true; fi; }

case "$kind" in
  deb)
    stop_old /usr/bin/upto
    say "installing with apt (needs sudo)"
    sudo_cmd apt-get install -y "$tmp/$file"
    ;;
  rpm)
    stop_old /usr/bin/upto
    say "installing the rpm (needs sudo)"
    if command -v dnf >/dev/null 2>&1; then sudo_cmd dnf install -y "$tmp/$file"
    elif command -v zypper >/dev/null 2>&1; then sudo_cmd zypper --non-interactive install --allow-unsigned-rpm "$tmp/$file"
    else sudo_cmd yum install -y "$tmp/$file"; fi
    ;;
  dmg)
    mnt="$tmp/mnt"
    mkdir -p "$mnt"
    hdiutil attach -nobrowse -quiet -mountpoint "$mnt" "$tmp/$file"
    apps=/Applications
    [ -w "$apps" ] || { apps="$HOME/Applications"; mkdir -p "$apps"; }
    stop_old "$apps/Upto.app/Contents/MacOS/upto"
    rm -rf "$apps/Upto.app"
    cp -R "$mnt/Upto.app" "$apps/"
    hdiutil detach -quiet "$mnt"
    # The app is not notarized yet; files fetched by curl are not quarantined,
    # but clear the flag in case.
    xattr -dr com.apple.quarantine "$apps/Upto.app" 2>/dev/null || true
    say "installed to $apps/Upto.app"
    ;;
esac
if [ "$os" = Linux ] && [ "${XDG_SESSION_TYPE:-}" = wayland ]; then
  say "note: Upto can't see windows on Wayland yet. Choose \"Ubuntu on Xorg\" when you log in."
fi
say "done. Open Upto from your applications menu and choose Start recording."
