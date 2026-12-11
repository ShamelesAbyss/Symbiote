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
  (sleep 0.7; printf q) | SYMBIOTE_SMOKE_ARCHIVE="${2:-}" timeout 15s script --quiet --return --flush \
    --command 'stty rows 34 cols 118; if test -n "$SYMBIOTE_SMOKE_ARCHIVE"; then exec "$SYMBIOTE_SMOKE_BIN" archive open "$SYMBIOTE_SMOKE_ARCHIVE"; fi; exec "$SYMBIOTE_SMOKE_BIN"' "$1" >/dev/null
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
"$SYMBIOTE_SMOKE_BIN" archive save first-world
"$SYMBIOTE_SMOKE_BIN" archive export first-world exported.json
cp exported.json expected-export.json
if "$SYMBIOTE_SMOKE_BIN" archive export first-world exported.json; then
  echo "Archive exported over an existing file" >&2
  exit 1
fi
cmp exported.json expected-export.json
"$SYMBIOTE_SMOKE_BIN" archive import second-world exported.json
"$SYMBIOTE_SMOKE_BIN" archive list | grep -qx second-world
"$SYMBIOTE_SMOKE_BIN" archive history second-world > lineage.json
grep -q '"retained_entity_events"' lineage.json
grep -q '"retained_colony_events"' lineage.json
launch named.log second-world
after_named=(memory/chronicle/ecosystem.json.gen-*.save)
test "${after_named[*]}" = "${generations[*]}"
printf '%s' '{intentionally corrupt test fixture' | tee "${generations[1]}" > expected-corrupt.json
cp "${generations[0]}" expected-previous.json
launch rejected.log
after=(memory/chronicle/ecosystem.json.gen-*.save)
test "${after[*]}" = "${generations[*]}"
cmp expected-corrupt.json "${generations[1]}"
cmp expected-previous.json "${generations[0]}"
echo "Terminal launch, clean exit, Chronicle resume, and corrupt-generation preservation passed."

# A distinct disposable world: morphology must opt in and survive a real quit/reopen.
mkdir morphology-world
cd morphology-world
(
  sleep 1
  printf m
  sleep 1
  printf q
) | timeout 15s script --quiet --return --flush \
  --command 'stty rows 34 cols 118; exec "$SYMBIOTE_SMOKE_BIN"' enabled.log >/dev/null
grep -aqF 'm morphology OFF' enabled.log
grep -aqF $'\033[?1049l' enabled.log
launch morph-resume.log
grep -aqF 'm ON | ' morph-resume.log
if grep -aqF 'save protected' morph-resume.log; then
  echo "An opt-in morphology world failed to resume" >&2
  exit 1
fi
"$SYMBIOTE_SMOKE_BIN" archive save morphology-world
"$SYMBIOTE_SMOKE_BIN" archive export morphology-world morphology.json
grep -q '"version":3' morphology.json
echo "Morphology opt-in, save, reopen, and archive export passed."

# Enable both independent experiments through the real input path and preserve both.
mkdir ../symbiosis-world
cd ../symbiosis-world
(
  sleep 1
  printf ms
  sleep 1
  printf q
) | timeout 15s script --quiet --return --flush \
  --command 'stty rows 34 cols 118; exec "$SYMBIOTE_SMOKE_BIN"' sym-enabled.log >/dev/null
grep -aqF $'\033[?1049l' sym-enabled.log
launch sym-resume.log
grep -aqF 'm ON | ' sym-resume.log
grep -aqF 's ON' sym-resume.log
if grep -aqF 'save protected' sym-resume.log; then
  echo "An opt-in Symbiosis world failed to resume" >&2
  exit 1
fi
"$SYMBIOTE_SMOKE_BIN" archive save symbiosis-world
"$SYMBIOTE_SMOKE_BIN" archive export symbiosis-world symbiosis.json
grep -q '"version":4' symbiosis.json
"$SYMBIOTE_SMOKE_BIN" archive history symbiosis-world > symbiosis-history.json
grep -q '"symbiosis"' symbiosis-history.json
echo "Symbiosis and Morphogenesis co-enable, save, reopen, and report passed."

# Cathedral uses real morphology but does not require the Symbiosis experiment.
mkdir ../cathedral-world
cd ../cathedral-world
(
  sleep 1
  printf mc
  sleep 2
  printf q
) | timeout 15s script --quiet --return --flush \
  --command 'stty rows 34 cols 118; exec "$SYMBIOTE_SMOKE_BIN"' cathedral-enabled.log >/dev/null
grep -aqF $'\033[?1049l' cathedral-enabled.log
launch cathedral-resume.log
grep -aqF 'c ON' cathedral-resume.log
if grep -aqF 'save protected' cathedral-resume.log; then
  echo "An opt-in Cathedral world failed to resume" >&2
  exit 1
fi
"$SYMBIOTE_SMOKE_BIN" archive save cathedral-world
"$SYMBIOTE_SMOKE_BIN" archive export cathedral-world cathedral.json
grep -q '"version":5' cathedral.json
"$SYMBIOTE_SMOKE_BIN" archive history cathedral-world > cathedral-history.json
grep -q '"cathedral"' cathedral-history.json
echo "Cathedral opt-in, save, reopen, and archive report passed."

# Persist a nondefault habitat preset using the ordinary terminal controls.
mkdir ../gaia-world
cd ../gaia-world
(
  sleep 1
  printf gG
  sleep 1
  printf q
) | timeout 15s script --quiet --return --flush \
  --command 'stty rows 34 cols 118; exec "$SYMBIOTE_SMOKE_BIN"' gaia-enabled.log >/dev/null
grep -aqF $'\033[?1049l' gaia-enabled.log
launch gaia-resume.log
grep -aqF 'g ON' gaia-resume.log
if grep -aqF 'save protected' gaia-resume.log; then
  echo "An opt-in Gaia world failed to resume" >&2
  exit 1
fi
"$SYMBIOTE_SMOKE_BIN" archive save gaia-world
"$SYMBIOTE_SMOKE_BIN" archive export gaia-world gaia.json
grep -q '"version":6' gaia.json
"$SYMBIOTE_SMOKE_BIN" archive history gaia-world > gaia-history.json
grep -q '"gaia"' gaia-history.json
grep -qi '"arid"' gaia-history.json
echo "Gaia opt-in, preset selection, save, reopen, and archive report passed."

# Exercise live viewport resize and restoration in an isolated disposable terminal.
mkdir ../observatory-world
cd ../observatory-world
(
  for _ in $(seq 1 60); do
    [[ -s pty-device ]] && break
    sleep 0.05
  done
  pty=$(cat pty-device)
  [[ "$pty" =~ ^/dev/pts/[0-9]+$ ]]
  sleep 0.3
  stty -F "$pty" rows 8 cols 24
  sleep 0.4
  stty -F "$pty" rows 16 cols 44
  sleep 0.4
  stty -F "$pty" rows 40 cols 118
  sleep 0.4
  printf h
  sleep 0.25
  printf 'fvi	'
  sleep 0.25
  printf b
  sleep 0.55
  printf q
) | timeout 18s script --quiet --return --flush \
  --command 'tty > pty-device; stty rows 34 cols 118; exec "$SYMBIOTE_SMOKE_BIN"' resized.log >/dev/null
# Ratatui may render spaces as cursor movement rather than literal bytes.
# Strip CSI controls before testing the visible markers.
esc=$(printf '\033')
sed -E "s/${esc}\\[[0-9;:?]*[A-Za-z]//g" resized.log > resized-ui.log
grep -aqE 'Terminal[[:space:]]*too[[:space:]]*small[.]' resized-ui.log
grep -aqF 'CONTRAST' resized-ui.log
grep -aqF 'FULLS' resized-ui.log
grep -aqF 'HABITAT' resized-ui.log
grep -aqF 'BRAILLE' resized-ui.log
grep -aqF 'OBSERVER' resized-ui.log
grep -aqF 'MAP' resized-ui.log
LC_ALL=C.UTF-8 grep -aqP '[\x{2801}-\x{28ff}]' resized-ui.log
grep -aqF $'\033[?1049l' resized.log
grep -aqF $'\033[?25h' resized.log
echo "Observatory small-terminal resize and terminal mode restoration passed."

# The CLI inspector reads actual state and must never clobber an existing report.
"$SYMBIOTE_SMOKE_BIN" archive inspect --output viewport.json --entity 1
grep -q '"schema_version"' viewport.json
grep -q '"samples"' viewport.json
grep -q '"selected"' viewport.json
cp viewport.json expected-viewport.json
if "$SYMBIOTE_SMOKE_BIN" archive inspect --output viewport.json --entity 1; then
  echo "Observatory inspection overwrote an existing report" >&2
  exit 1
fi
cmp viewport.json expected-viewport.json
echo "Observatory scientific export and overwrite refusal passed."
