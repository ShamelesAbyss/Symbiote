#!/usr/bin/env bash
# Linux integration test through the real terminal entry point. Never use a real save directory.
set -euo pipefail
export SYMBIOTE_SMOKE_BIN
SYMBIOTE_SMOKE_BIN=$(realpath "${1:?usage: bash scripts/terminal-smoke.sh PATH_TO_BINARY}")
test -x "$SYMBIOTE_SMOKE_BIN"
tmp=$(mktemp -d)
trap 'if [[ -n "${tmp:-}" ]]; then rm -rf -- "$tmp"; fi' EXIT
cd -- "$tmp"
export TERM=xterm-256color
launch() {
  (sleep 0.7; printf q) | timeout 15s script --quiet --return --flush \
    --command 'stty rows 34 cols 118; exec "$SYMBIOTE_SMOKE_BIN"' "$1" >/dev/null
  grep -aqF $'\033[?1049h' "$1"
  grep -aqF $'\033[?1049l' "$1"
  grep -aqF $'\033[?1000l' "$1"
  grep -aqF $'\033[?25h' "$1"
}
launch clean.log
shopt -s nullglob
generations=(memory/chronicle/ecosystem.json.gen-*.save)
test "${#generations[@]}" -eq 2
test ! -e memory/ecosystem_state.json
test ! -e memory/ecosystem_schema.txt
launch resume.log
if grep -aqF 'save protected' resume.log; then
  echo "A generated Chronicle generation could not be resumed" >&2
  exit 1
fi
generations=(memory/chronicle/ecosystem.json.gen-*.save)
test "${#generations[@]}" -eq 2
printf '%s' '{intentionally corrupt test fixture' | tee "${generations[1]}" > expected-corrupt.json
cp "${generations[0]}" expected-previous.json
launch rejected.log
after=(memory/chronicle/ecosystem.json.gen-*.save)
test "${after[*]}" = "${generations[*]}"
cmp expected-corrupt.json "${generations[1]}"
cmp expected-previous.json "${generations[0]}"
echo "Terminal launch, clean exit, Chronicle resume, and corrupt-generation preservation passed."
