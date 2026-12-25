#!/usr/bin/env bash
# Gets the downloads of a GitHub release ready. Runs in the repository's root, after `cargo xtask bundle`.
#   package-release.sh check-tag <tag>        the tag must be the version in both Cargo.toml files
#   package-release.sh universal              macOS: adds the Intel build to the bundles (Apple silicon + Intel)
#   package-release.sh pack <version> <system> <out>
#
# The CLAP plugin and the standalone app are MIT OR Apache-2.0, the VST3 plugin is GPL-3.0: two zips, each with
# its own licence.
set -euo pipefail

NAME="OpenStomp Emulator"
CLAP=target/bundled
VST3=crates/openstomp-vst3/target/bundled
APP=openstomp-standalone
INTEL=x86_64-apple-darwin

die() { echo "::error::$*"; exit 1; }

check_tag() {
  local file version
  for file in Cargo.toml crates/openstomp-vst3/Cargo.toml; do
    version="$(sed -nE 's/^version = "([^"]+)".*/\1/p' "$file" | head -n 1)"
    [ "$1" = "v$version" ] || die "the tag is $1, but $file says $version: change it, then tag again"
  done
  echo "version $version"
}

# join <file> <intel file>: one file for both processors
join() {
  lipo -create "$1" "$2" -output "$1.both"
  chmod 755 "$1.both"
  mv "$1.both" "$1"
  case "$(lipo -archs "$1")" in *arm64*x86_64*|*x86_64*arm64*) ;; *) die "$1 is not for both processors" ;; esac
}

universal() {
  local version bundle
  version="$(sed -nE 's/^version = "([^"]+)".*/\1/p' Cargo.toml | head -n 1)"
  join "$CLAP/$NAME.clap/Contents/MacOS/$NAME" "target/$INTEL/release/libopenstomp_clap.dylib"
  join "$VST3/$NAME.vst3/Contents/MacOS/$NAME" "crates/openstomp-vst3/target/$INTEL/release/libopenstomp_vst3.dylib"
  join "target/release/$APP" "target/$INTEL/release/$APP"
  for bundle in "$CLAP/$NAME.clap" "$VST3/$NAME.vst3"; do
    # nih-plug's bundler always writes 1.0.0
    /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $version" -c "Set :CFBundleVersion $version" "$bundle/Contents/Info.plist"
  done
  # Ad-hoc signature (free, not notarised), over the finished files: joining them broke the first one
  for bundle in "$CLAP/$NAME.clap" "$VST3/$NAME.vst3" "target/release/$APP"; do
    codesign --force --sign - "$bundle"
    codesign --verify --strict "$bundle"
  done
}

# text <format> <file> <windows folder> <macOS folder> <linux folder>
text() {
  cat <<EOF
OpenStomp Emulator $version ($1), by mtyas
https://github.com/mtyas/openstomp

The OpenStomp pedal as a plugin. It is a software emulator: the pedal itself has not been built.

Copy "$2" to your plugin folder, then scan for plugins in your DAW:
  Windows  $3
  macOS    $4
  Linux    $5

macOS: the files are not notarised. Run this on the unzipped folder before copying:
  xattr -dr com.apple.quarantine <the folder>
EOF
}

zipped() {
  # Windows has no zip command, and no executable permission to keep
  if command -v zip > /dev/null; then (cd "$out" && zip -qry "$1.zip" "$1")
  else (cd "$out" && cmake -E tar cf "$1.zip" --format=zip "$1"); fi
  rm -rf "${out:?}/$1"
  echo "$1.zip"
}

pack() {
  version="${1#v}"
  local system=$2 clap vst3 app=$APP
  mkdir -p "$3"
  out="$(cd "$3" && pwd)"
  [ -e "target/release/$APP.exe" ] && app=$APP.exe
  for file in "$CLAP/$NAME.clap" "$VST3/$NAME.vst3" "target/release/$app"; do [ -e "$file" ] || die "missing: $file"; done

  clap="OpenStomp-v$version-$system-CLAP"
  mkdir -p "$out/$clap"
  cp -R "$CLAP/$NAME.clap" "target/release/$app" LICENSE-MIT LICENSE-APACHE "$out/$clap/"
  { text CLAP "$NAME.clap" 'C:\Program Files\Common Files\CLAP' '~/Library/Audio/Plug-Ins/CLAP' '~/.clap'
    printf '\n%s is the same pedal in its own window, without a DAW.\nLicence: MIT or Apache-2.0, as you prefer.\n' "$app"; } > "$out/$clap/README.txt"
  zipped "$clap"

  vst3="OpenStomp-v$version-$system-VST3"
  mkdir -p "$out/$vst3"
  cp -R "$VST3/$NAME.vst3" crates/openstomp-vst3/LICENSE-GPL "$out/$vst3/"
  { text VST3 "$NAME.vst3" 'C:\Program Files\Common Files\VST3' '~/Library/Audio/Plug-Ins/VST3' '~/.vst3'
    printf '\nLicence: GPL-3.0-or-later. Source code: https://github.com/mtyas/openstomp/tree/v%s\n' "$version"; } > "$out/$vst3/README.txt"
  zipped "$vst3"
}

case "${1:-}" in
  check-tag) check_tag "$2" ;;
  universal) universal ;;
  pack) pack "$2" "$3" "$4" ;;
  *) die "usage: package-release.sh check-tag <tag> | universal | pack <version> <system> <out>" ;;
esac
