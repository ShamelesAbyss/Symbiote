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
test -s memory/ecosystem_state.json
test "$(cat memory/ecosystem_schema.txt)" = trunk-root-v1
launch resume.log
if grep -aqF 'save protected' resume.log; then
  echo "A generated legacy save could not be resumed" >&2
  exit 1
fi
printf '%s' '{intentionally corrupt test fixture' | tee memory/ecosystem_state.json > expected-corrupt.json
cp memory/ecosystem_schema.txt expected-schema.txt
launch rejected.log
cmp expected-corrupt.json memory/ecosystem_state.json
cmp expected-schema.txt memory/ecosystem_schema.txt
echo "Terminal launch, clean exit modes, valid save/resume, and corrupt-save preservation passed."
