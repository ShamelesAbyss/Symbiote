#!/usr/bin/env bash
# Independent, read-only-source Linux/native CLI verification; no release or upload.
set -euo pipefail
binary=${1:?usage: bash scripts/release-soak.sh BINARY NEW_OUTPUT_DIR [quick|full]}
out=${2:?usage: bash scripts/release-soak.sh BINARY NEW_OUTPUT_DIR [quick|full]}
mode=${3:-full}
case "$mode" in
  quick) pairs=1; benchmark_steps=24; default_ticks=384; enabled_ticks=512 ;;
  full) pairs=3; benchmark_steps=100; default_ticks=6144; enabled_ticks=8192 ;;
  *) echo 'mode must be quick or full' >&2; exit 2 ;;
esac
[[ $# -le 3 && -x "$binary" ]] || { echo 'expected an executable and only the documented arguments' >&2; exit 2; }
command -v python3 >/dev/null
command -v ps >/dev/null
binary="$(cd "$(dirname "$binary")" && pwd)/$(basename "$binary")"
mkdir -- "$out"
cd -- "$out"
mkdir bench
{
  printf 'UTC started: '; date -u '+%Y-%m-%dT%H:%M:%SZ'
  printf 'Operating system: '; uname -srm
  printf 'Logical CPUs visible: '; nproc 2>/dev/null || getconf _NPROCESSORS_ONLN 2>/dev/null || true
  if [[ -r /sys/fs/cgroup/cpu.max ]]; then printf 'cgroup CPU quota: '; cat /sys/fs/cgroup/cpu.max; fi
  if [[ -r /proc/cpuinfo ]]; then awk -F': ' '/^model name/{print "CPU model: "$2; exit}' /proc/cpuinfo; fi
  printf 'Execution: sequential CPU trials, no terminal render or default world save\n'
} > environment.txt

for ((pair=1; pair<=pairs; pair++)); do
  # Alternate order but never execute one variant alongside the other.
  if ((pair % 2)); then order=(reference optimized); else order=(optimized reference); fi
  for variant in "${order[@]}"; do
    flag=--benchmark
    [[ "$variant" == reference ]] && flag=--benchmark-reference
    "$binary" "$flag" 5701 1760 "$benchmark_steps" > "bench/$pair-$variant.csv"
  done
done

trial() {
  local name=$1 ticks=$2 population=$3 width=$4 height=$5 every=$6
  shift 6
  mkdir -- "$name"
  (
    cd "$name"
    local start now rss pid
    start=$(date +%s)
    printf 'elapsed_s,rss_kib\n' > rss.csv
    "$binary" experiment run --seed 5089 --steps "$ticks" --population "$population"       --width "$width" --height "$height" --every "$every" --output trial "$@" > run.log 2>&1 &
    pid=$!
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    while kill -0 "$pid" 2>/dev/null; do
      now=$(date +%s)
      if ((now - start >= 1800)); then
        echo "$name exceeded the 30 minute bounded wall-clock budget" >&2
        exit 1
      fi
      rss=$(ps -o rss= -p "$pid" 2>/dev/null | awk 'NR==1 && $1 ~ /^[0-9]+$/ {print $1}' || true)
      if [[ -n "$rss" && "$rss" -gt 0 ]]; then printf '%s,%s\n' "$((now-start))" "$rss" >> rss.csv; fi
      sleep 1
    done
    local status=0
    wait "$pid" || status=$?
    trap - EXIT
    if ((status != 0)); then cat run.log >&2; return "$status"; fi
    printf '%s\n' "$(($(date +%s)-start))" > wall_seconds.txt
    local snapshot
    snapshot=$(python3 -I -c 'import json; print(json.load(open("trial/report.json"))["runs"][0]["snapshot"])')
    [[ "$snapshot" == world-*.json && "$snapshot" != */* ]]
    "$binary" archive import verified "trial/$snapshot" >> run.log
    "$binary" archive export verified reopened.json >> run.log
    cmp "trial/$snapshot" reopened.json
    "$binary" archive inspect verified --output inspected.json >> run.log
    [[ -z "$(find memory/chronicle -maxdepth 1 -name 'ecosystem*' -print -quit)" ]]
  )
}
trial baseline "$default_ticks" 96 64 36 64 --scenario off
trial all-enabled "$enabled_ticks" 96 72 42 64 --scenario estuary --morphology --symbiosis --cathedral
python3 -I - "$mode" "$pairs" "$default_ticks" "$enabled_ticks" "$binary" > verification-summary.json <<'PY'
import csv
import hashlib
import json
import pathlib
import statistics
import sys

mode, pairs, default_ticks, enabled_ticks, binary = sys.argv[1:]
pairs = int(pairs)
variants = {"optimized": [], "reference": []}
fingerprints = set()
for pair in range(1, pairs + 1):
    for variant in variants:
        with open(f"bench/{pair}-{variant}.csv", newline="") as f:
            rows = list(csv.DictReader(f))
        assert len(rows) == 1
        row = rows[0]
        assert row["seed"] == "5701" and row["population"] == "1760" and row["warmup"] == "8"
        assert int(row["steps"]) == (24 if mode == "quick" else 100)
        variants[variant].append(float(row["ticks_per_s"]))
        fingerprints.add(row["state_fingerprint"])
assert len(fingerprints) == 1, f"reference/optimized state diverged: {fingerprints}"
fingerprint = fingerprints.pop()
assert len(fingerprint) == 16 and all(c in "0123456789abcdef" for c in fingerprint)
medians = {mode: statistics.median(series) for mode, series in variants.items()}

trials = {}
for name, expected in (("baseline", default_ticks), ("all-enabled", enabled_ticks)):
    r = pathlib.Path(name)
    run = json.loads((r / "trial/report.json").read_text())["runs"][0]
    result = run["metrics"]
    ticks = int(expected)
    assert result["final_tick"] == ticks
    sample = result["samples"][-1]
    inspect = json.loads((r / "inspected.json").read_text())
    assert sample["tick"] == inspect["tick"] == ticks
    assert sample["population"] == inspect["samples"][0]["population"]
    snapshot_bytes = (r / "trial" / run["snapshot"]).read_bytes()
    reopened_bytes = (r / "reopened.json").read_bytes()
    assert snapshot_bytes == reopened_bytes
    envelope = json.loads(snapshot_bytes)
    state = envelope["state"]
    assert state["age"] == ticks
    assert state["substrate"]["width"] == result["spec"]["width"]
    assert state["substrate"]["height"] == result["spec"]["height"]
    if name == "all-enabled":
        assert envelope["version"] == 6
        assert all(state[k]["enabled"] for k in ("gaia", "morphology", "symbiosis", "cathedral"))
    else:
        assert envelope["version"] == 2
    with (r / "rss.csv").open(newline="") as f:
        samples = [int(row["rss_kib"]) for row in csv.DictReader(f)]
    quartile = max(1, len(samples) // 4)
    first_window = statistics.median(samples[:quartile]) if samples else None
    last_window = statistics.median(samples[-quartile:]) if samples else None
    trials[name] = {
        "ticks": ticks,
        "wall_seconds_including_completion_poll": int((r / "wall_seconds.txt").read_text()),
        "initial_population": result["spec"]["population"],
        "final_population": sample["population"],
        "minimum_population": result["min_population"],
        "sampled_species_richness": sample["species_richness"],
        "native_census": sample["native"],
        "archive_bytes": len(snapshot_bytes),
        "archive_sha256": hashlib.sha256(snapshot_bytes).hexdigest(),
        "archive_version": envelope["version"],
        "byte_identical_after_native_import_export": True,
        "rss_sample_count": len(samples),
        "first_rss_kib": samples[0] if samples else None,
        "last_rss_kib": samples[-1] if samples else None,
        "peak_observed_rss_kib": max(samples) if samples else None,
        "last_minus_first_rss_kib": samples[-1] - samples[0] if samples else None,
        "first_quartile_median_rss_kib": first_window,
        "last_quartile_median_rss_kib": last_window,
        "rss_quartile_median_delta_kib": last_window - first_window if samples else None,
    }
print(json.dumps({
    "mode": mode,
    "binary_sha256": hashlib.sha256(pathlib.Path(binary).read_bytes()).hexdigest(),
    "cpu_benchmark": {
        "population": 1760, "seed": 5701, "state_fingerprint": fingerprint,
        "ticks_per_second": variants, "median_ticks_per_second": medians,
        "median_optimized_over_reference": medians["optimized"] / medians["reference"],
    },
    "trials": trials,
    "scope": "CPU headless, seeded fixtures; RSS is 1 Hz sampled resident memory, not allocation or leak proof",
}, indent=2))
PY
printf 'Verification complete: %s/verification-summary.json\n' "$(pwd)"
