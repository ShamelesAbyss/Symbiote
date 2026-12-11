#!/usr/bin/env bash
# Exercise the packaged command on the host without touching a real save directory.
set -euo pipefail
binary=$(realpath "${1:?usage: bash scripts/experiment-smoke.sh PATH_TO_BINARY}")
test -x "$binary"
temp=$(mktemp -d)
trap 'if [[ -n "${temp:-}" ]]; then rm -rf -- "$temp"; fi' EXIT
cd -- "$temp"
"$binary" experiment run --seed 7 --steps 8 --every 2 --population 64 --width 64 --height 36 \
  --scenario temperate --output run
test -s run/report.json && test -s run/metrics.csv
test -s run/world-0000-seed-7-temperate.json
for workers in 1 2; do
  "$binary" experiment sweep --seeds 7,8 --scenarios off,arid --steps 8 --every 2 \
    --population 64 --width 64 --height 36 --workers "$workers" --output "sweep-$workers"
done
cmp sweep-1/metrics.csv sweep-2/metrics.csv
shopt -s nullglob
worlds=(sweep-1/world-*.json)
test "${#worlds[@]}" -eq 4
for world in "${worlds[@]}"; do
  cmp "$world" "sweep-2/${world##*/}"
done
test ! -e memory
cp run/report.json expected-report.json
if "$binary" experiment run --seed 33 --steps 8 --output run; then
  echo "An experiment reused an existing output directory" >&2
  exit 1
fi
cmp run/report.json expected-report.json
"$binary" archive import experiment-fixture run/world-0000-seed-7-temperate.json
"$binary" archive history experiment-fixture > real-history.json
grep -q '"gaia"' real-history.json
test ! -e memory/ecosystem_state.json
current=(memory/chronicle/ecosystem.json.gen-*.save)
test "${#current[@]}" -eq 0
echo "Replicated seed sweeps, worker-order parity, isolation, and archive reopen passed."
