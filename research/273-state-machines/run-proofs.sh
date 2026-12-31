#!/usr/bin/env bash
# Reruns the Rust proofs. Each patch adds a test that fails on c223404 because of the bug it names.
# Usage: run-proofs.sh <heelr clone> [proof ...]     such as: run-proofs.sh ~/src/heelr review-1 life-5
# With no proof named, it runs all 38, which takes some minutes. It works in a temporary worktree at
# c223404, removes it after, and changes nothing in your checkout. A proof "fails as claimed"
# until its bug is fixed. To try one on a branch with a fix: COMMIT=<ref> run-proofs.sh ...
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); clone=$(cd "$1" && pwd); shift
top=$(mktemp -d); tree=$top/heelr
trap 'git -C "$clone" worktree remove --force "$tree" 2>/dev/null || true; rm -rf "$top"' EXIT
git -C "$clone" worktree add -q --detach "$tree" "${COMMIT:-c223404}"
if [ $# = 0 ]; then set -- $(cd "$here/areas" && ls */*-[0-9].patch | xargs -n1 basename | sed 's/.patch$//'); fi
for proof in "$@"; do
  patch=$here/areas/${proof%-*}/$proof.patch
  if ! git -C "$tree" apply "$patch"; then echo "$proof: the patch doesn't apply"; continue; fi
  for test in $(grep -A6 -E '^\+\s*#\[test\]' "$patch" | grep -oE 'fn [a-z0-9_]+' | cut -c4-); do
    if out=$(cd "$tree" && CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$clone/target}" cargo test --locked -p heelr --lib -- "$test" 2>&1); then
      grep -q ' 0 passed' <<<"$out" && echo "$proof: no such test ran" || echo "$proof: passes, so the bug is gone"
    elif grep -q 'test result: FAILED' <<<"$out"; then echo "$proof: fails as claimed"
    else echo "$proof: didn't build"; tail -5 <<<"$out"; fi
  done
  git -C "$tree" checkout -q -- . && git -C "$tree" clean -fdq crates
done
