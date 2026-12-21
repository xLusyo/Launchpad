#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

fail() { printf '%s\n' "$1" >&2; exit 1; }
[[ $# == 1 ]] || fail "Usage: ./scripts/release.sh 1.1.0"
version=$1
node --input-type=module -e 'if (typeof import.meta.main !== "boolean") process.exit(1)' || fail "Use Node.js 24.2 or later."
[[ $(uname -s) == Darwin ]] || fail "Use a Mac to package Launchpad."
[[ -z $(git status --porcelain) ]] || fail "Commit and push your changes before preparing a release."
if command -v rustup >/dev/null; then
  compiler=$(rustup which rustc) || fail "Select a Rust toolchain with rustup first."
  export PATH="$(dirname "$compiler"):$PATH"
fi
for arch in aarch64 x86_64; do
  [[ -d "$(rustc --print target-libdir --target "$arch-apple-darwin")" ]] || fail "Install the $arch Mac Rust target. See docs/releases.md."
done
commit=$(git rev-parse HEAD)
[[ -f release.pub ]] || fail "Set up the public signing key first. See docs/releases.md."
key=${TAURI_SIGNING_PRIVATE_KEY:-"$HOME/.tauri/launchpad.key"}
[[ -f "$key" && "$key" == /* ]] || fail "Provide an absolute path to the private updater key outside the repository."
key=$(realpath "$key")
[[ "$key" != "$PWD/"* ]] || fail "Keep your private signing key outside the repository."
password=${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}
unset TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD GOOGLE_CLIENT_ID GOOGLE_CLIENT_SECRET DATABASE_URL
node scripts/github-release.mjs check "$version" "$commit"
if [[ -z "$password" ]]; then
  read -rs -p "Updater key password: " password
  echo
fi
[[ -n "$password" ]] || fail "Use a password-protected updater key."
notes=$(git log -1 --format=%s "$commit")

# Build only the pushed files. In particular, local .env files must never reach Vite.
workspace=$(mktemp -d)
trap 'rm -rf "$workspace"' EXIT
git archive "$commit" | tar -x -C "$workspace"
export CARGO_TARGET_DIR="$PWD/target/production"
mkdir -p "$CARGO_TARGET_DIR/releases"
stage=$(mktemp -d "$CARGO_TARGET_DIR/releases/$version.XXXXXXXX")
echo "Staging release files in $stage"
(
  cd "$workspace"
  unset GITHUB_TOKEN GH_TOKEN
  npm ci --prefix frontend
  npm --prefix frontend test
  node --test scripts/*.test.mjs
  cargo fmt --check
  cargo clippy --locked --all-targets
  cargo test --locked
  cargo clippy --locked --all-targets --no-default-features --features production
  cargo test --locked --no-default-features --features production
  TAURI_SIGNING_PRIVATE_KEY="$key" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$password" \
    ./scripts/package-macos.sh "$stage" "$notes"
)
unset password
[[ "$(git rev-parse HEAD)" == "$commit" && -z $(git status --porcelain) ]] || fail "The checkout changed during the build. Run the release again."
node scripts/github-release.mjs draft "$version" "$commit" "$stage"
