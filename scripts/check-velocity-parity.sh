#!/usr/bin/env bash
# Compare archived state from the pre-Morphogenesis executable on this same host.
# The legacy world uses platform math, so a Linux hash is not a Windows oracle.
set -euo pipefail
candidate=${1:?usage: bash scripts/check-velocity-parity.sh PATH_TO_BINARY}
baseline=35fe44054177f7fb5e8961a3fb3b85c88d5cb644
worktree=$(mktemp -d)
trap 'git worktree remove --force "$worktree"' EXIT
git worktree add --detach "$worktree" "$baseline"
cargo build --locked --release --manifest-path "$worktree/Cargo.toml" --target-dir "$worktree/target"
suffix=
if [[ "$candidate" == *.exe ]]; then suffix=.exe; fi
fingerprint() {
  "$1" --benchmark 5701 576 80 | awk -F, 'NF == 9 && $1 == 5701 {gsub(/\r/, "", $NF); print $NF}'
}
before=$(fingerprint "$worktree/target/release/symbiote$suffix")
after=$(fingerprint "$candidate")
printf 'Default-world fingerprint, same host: Velocity %s; candidate %s\n' "$before" "$after"
[[ "$before" =~ ^[0-9a-f]{16}$ && "$before" == "$after" ]]
