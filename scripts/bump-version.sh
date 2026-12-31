#!/usr/bin/env bash
# Bump the workspace version in every place it is recorded.
#
# Usage: scripts/bump-version.sh 0.2.0
#
# Updates:
#   - Cargo.toml ([workspace.package] version)
#   - crates/sotto-app/src-tauri/tauri.conf.json ("version")
#   - Cargo.lock (via `cargo metadata`, when cargo is available)
#
# After running, commit, tag, and push:
#   git commit -am "release: v0.2.0"
#   git tag v0.2.0 && git push --follow-tags
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "usage: $(basename "$0") <semver>" >&2
  exit 2
fi

version="$1"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$ ]]; then
  echo "error: '$version' is not a valid semver version (expected e.g. 0.2.0 or 0.2.0-beta.1)" >&2
  exit 2
fi

root="$(cd "$(dirname "$0")/.." && pwd)"
cargo_toml="$root/Cargo.toml"
tauri_conf="$root/crates/sotto-app/src-tauri/tauri.conf.json"

if [[ ! -f "$cargo_toml" || ! -f "$tauri_conf" ]]; then
  echo "error: expected $cargo_toml and $tauri_conf" >&2
  exit 1
fi

if ! command -v perl >/dev/null 2>&1; then
  echo "error: perl is required" >&2
  exit 1
fi

# Replace the version line inside [workspace.package] only; [workspace.dependencies]
# also has `version = "..."` lines that must stay untouched.
perl -0pi -e '
  s{(\[workspace\.package\]\n(?:.*\n)*?version\s*=\s*")[^"]*(")}{${1}'"$version"'${2}} or die "workspace.package version not found\n";
' "$cargo_toml"

perl -0pi -e '
  s{("version"\s*:\s*")[^"]*(")}{${1}'"$version"'${2}} or die "tauri.conf.json version not found\n";
' "$tauri_conf"

if command -v cargo >/dev/null 2>&1; then
  (cd "$root" && cargo metadata --offline --format-version 1 >/dev/null) \
    || echo "warning: cargo metadata failed; update Cargo.lock manually" >&2
else
  echo "warning: cargo not found; update Cargo.lock manually" >&2
fi

echo "Bumped to $version"
echo "Next: git commit -am \"release: v$version\" && git tag v$version && git push --follow-tags"
