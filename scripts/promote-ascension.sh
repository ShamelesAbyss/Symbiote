#!/usr/bin/env bash
# Certify asset bytes from this exact main revision before promoting the public release.
set -euo pipefail
readonly repo=ShamelesAbyss/Symbiote tag=v0.22.0
readonly notes=docs/releases/v0.22.0.md retry=docs/releases/v0.22.0.retry
fail() { printf '%s\n' "$*" >&2; exit 1; }
[[ "${GITHUB_REPOSITORY:-}" == "$repo" && "${GITHUB_REF:-}" == refs/heads/main ]] || fail "release may only promote from the owning repository's main branch"
[[ "${GITHUB_EVENT_NAME:-}" == push && "$(git rev-parse HEAD)" == "${GITHUB_SHA:-missing}" ]] || fail "checked-out source does not match the main push"

# The release note or a one-time explicit recovery marker must be newly added.
added=$(git diff-tree -r --no-commit-id --diff-filter=A --name-only HEAD^1 HEAD -- "$notes" "$retry")
if grep -Fxq "$retry" <<<"$added"; then
  grep -Fxq 'retry-v0.22.0: native checksum binary marker' "$retry" || fail "invalid release recovery marker"
elif ! grep -Fxq "$notes" <<<"$added"; then
  printf 'No new %s release marker in this main revision; skipping promotion.\n' "$tag"
  exit 0
fi
test -s "$notes" || fail "release notes missing"
grep -Fxq 'version = "0.22.0"' Cargo.toml || fail "Cargo version does not match release"
existing_tag=$(git ls-remote --tags "https://github.com/$repo.git" "refs/tags/$tag") || fail "could not verify existing tags"
[[ -z "$existing_tag" ]] || fail "$tag already exists; no replacement attempted"
if gh release view "$tag" --repo "$repo" >/dev/null 2>&1; then
  echo "$tag already exists; no replacement attempted" >&2
  exit 1
fi

windows=release-work/ascension-windows-x64
linux=release-work/ascension-linux-x86_64
verify_input() {
  local dir=$1 platform=$2 target=$3
  shift 3
  local manifest="$dir/BUILD-INFO-$platform.txt"
  local checksums="$dir/SHA256SUMS-$platform.txt"
  grep -Fxq "source_commit=$GITHUB_SHA" "$manifest" || fail "$platform source manifest mismatch"
  grep -Fxq "target=$target" "$manifest" || fail "$platform target manifest mismatch"
  local candidates expected
  # sha256sum may use a space (text) or * (binary) before the filename.
  candidates=$(awk '{ name=$2; sub(/^\*/, "", name); sub(/\r$/, "", name); print name }' "$checksums" | LC_ALL=C sort)
  expected=$(printf '%s\n' "$@" | LC_ALL=C sort)
  [[ "$candidates" == "$expected" ]] || fail "$platform checksum filenames do not match the expected package set"
  (cd "$dir"; sha256sum --check --strict "SHA256SUMS-$platform.txt")
}
verify_input "$windows" windows-x64 x86_64-pc-windows-msvc \
  symbiote-windows-x64.exe symbiote-windows-x64-portable.zip
verify_input "$linux" linux-x86_64 x86_64-unknown-linux-gnu symbiote-linux-x86_64.tar.gz

verification="$linux/VERIFICATION-linux-x86_64.json"
binary_digest=$(tar -xOzf "$linux/symbiote-linux-x86_64.tar.gz" symbiote | sha256sum | awk '{print $1}')
jq -e --arg sha "$binary_digest" '
  .mode == "full" and .binary_sha256 == $sha
  and .trials.baseline.ticks == 6144 and .trials["all-enabled"].ticks == 8192
  and .trials.baseline.byte_identical_after_native_import_export
  and .trials["all-enabled"].byte_identical_after_native_import_export
' "$verification" >/dev/null

mkdir public-assets
cp "$windows"/symbiote-windows-x64.exe "$windows"/symbiote-windows-x64-portable.zip \
   "$windows"/BUILD-INFO-windows-x64.txt "$linux"/symbiote-linux-x86_64.tar.gz \
   "$linux"/BUILD-INFO-linux-x86_64.txt "$verification" public-assets/
(
  cd public-assets
  sha256sum symbiote-linux-x86_64.tar.gz symbiote-windows-x64-portable.zip symbiote-windows-x64.exe \
    BUILD-INFO-linux-x86_64.txt BUILD-INFO-windows-x64.txt VERIFICATION-linux-x86_64.json > SHA256SUMS.txt
  sha256sum --check --strict SHA256SUMS.txt
)

# Re-fetch the private draft assets and prove GitHub stored the exact bytes.
gh release create "$tag" public-assets/* --repo "$repo" --target "$GITHUB_SHA" \
  --title "Symbiote v0.22.0 · Cambrian Ascension" --notes-file "$notes" --draft --latest=false
gh release view "$tag" --repo "$repo" --json isDraft,isPrerelease,targetCommitish,assets \
  | jq -e --arg sha "$GITHUB_SHA" \
      '.isDraft and (.isPrerelease | not) and .targetCommitish == $sha and (.assets | length) == 7'
mkdir roundtrip
gh release download "$tag" --repo "$repo" --pattern '*' --dir roundtrip
cmp public-assets/SHA256SUMS.txt roundtrip/SHA256SUMS.txt
(cd roundtrip; sha256sum --check --strict SHA256SUMS.txt)
gh release edit "$tag" --repo "$repo" --draft=false --latest
status=$(gh api "repos/$repo/releases/latest" --jq '.tag_name')
[[ "$status" == "$tag" ]]
gh release view "$tag" --repo "$repo" --json url,tagName,isDraft,isPrerelease
