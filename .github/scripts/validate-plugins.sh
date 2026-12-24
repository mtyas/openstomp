#!/usr/bin/env bash
# Checks built plugins the way hosts use them: clap-validator for CLAP, pluginval for VST3.
# Usage: validate-plugins.sh <folder>...      (runs on GitHub's macOS, Windows and Linux machines)
set -euo pipefail

PLUGINVAL=v1.0.4
CLAP_VALIDATOR=0.4.1
CLAP_BUILD=clap-validator-0.4.1-127-g152b982
STRICTNESS="${PLUGINVAL_STRICTNESS:-5}"

case "$(uname -s)" in
  Darwin) pv=pluginval_macOS;   cv=$CLAP_BUILD-macos-universal; display=() ;;
  Linux)  pv=pluginval_Linux;   cv=$CLAP_BUILD-ubuntu-22.04;    display=(xvfb-run -a) ;;
  *)      pv=pluginval_Windows; cv=$CLAP_BUILD-windows;         display=() ;;
esac
command -v xvfb-run > /dev/null || display=()

tools="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/plugin-validators"
mkdir -p "$tools"

# get <name> <url>: download and unpack, including an archive inside the archive
get() {
  [ -d "$tools/$1" ] && return
  mkdir -p "$tools/$1"
  curl -fsSL --retry 3 -o "$tools/$1.zip" "$2"
  (cd "$tools/$1" && cmake -E tar xf "../$1.zip" && for t in *.tar.gz; do if [ -f "$t" ]; then cmake -E tar xzf "$t"; fi; done)
}
# program <folder> <name>: the program's path, made executable
program() {
  local p
  p="$(find "$tools/$1" -type f \( -name "$2" -o -name "$2.exe" \) | head -n 1)"
  [ -n "$p" ] || { echo "no $2 in the download" >&2; return 1; }
  chmod +x "$p"
  echo "$p"
}

found=0
failed=()
while IFS= read -r plugin; do
  found=$((found + 1))
  echo "::group::$plugin"
  log="$tools/last.log"
  ok=1
  case "$plugin" in
    *.clap)
      get clap-validator "https://github.com/free-audio/clap-validator/releases/download/$CLAP_VALIDATOR/$cv.zip"
      tool="$(program clap-validator clap-validator)"
      ${display[@]+"${display[@]}"} "$tool" validate "$plugin" --only-failed 2>&1 | tee "$log" || ok=0
      ;;
    *.vst3)
      get pluginval "https://github.com/Tracktion/pluginval/releases/download/$PLUGINVAL/$pv.zip"
      tool="$(program pluginval pluginval)"
      ${display[@]+"${display[@]}"} "$tool" --strictness-level "$STRICTNESS" --skip-gui-tests --timeout-ms 120000 --validate "$plugin" 2>&1 | tee "$log" || ok=0
      ;;
  esac
  echo "::endgroup::"
  if [ $ok = 1 ]; then echo "passed: $plugin"; else echo "::error::failed: $plugin"; failed+=("$plugin"); fi
done < <(find "$@" \( -name '*.vst3' -o -name '*.clap' \) -prune -print)

[ $found -gt 0 ] || { echo "::error::no plugins found in: $*"; exit 1; }
echo "$found checked, ${#failed[@]} failed"
[ ${#failed[@]} -eq 0 ]
