#!/usr/bin/env bash
# Brings the newest screens of voffice-linux here. The screens are the same code in both programs; the places that differ
# (files on other computers, printing, the look) stay as they are here, and a conflict is for a person to solve.
#   tools/sync.sh [PATH OF voffice-linux]
set -euo pipefail
cd "$(dirname "$0")/.."
linux=${1:-../voffice-linux}
was=$(cat tools/linux-commit)
git -C "$linux" fetch -q --no-recurse-submodules origin main
now=$(git -C "$linux" rev-parse origin/main)
[ "$was" = "$now" ] && { echo "nothing new"; exit; }
# The pieces of the files must be here for a merge of three sides.
git fetch -q --no-recurse-submodules "$linux" "refs/remotes/origin/main"
git diff --binary "$was" "$now" -- crates/app crates/draw crates/files po data/fonts \
  ':!*__pycache__*' ':!crates/app/Cargo.toml' ':!crates/app/build.rs' ':!crates/app/data/style.css' ':!crates/app/data/resources.gresource.xml' > /tmp/voffice-sync.patch
git apply --3way --whitespace=nowarn /tmp/voffice-sync.patch || true
echo "$now" > tools/linux-commit
git log --oneline "$was..$now"
git status --short | grep -E '^(UU|AA|DU|UD)' || echo "no conflicts"
