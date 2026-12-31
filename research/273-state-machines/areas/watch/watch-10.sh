#!/usr/bin/env bash
# What a computer that slept for 95 seconds does to a healthy watcher. Every process of the
# space's core is frozen with SIGSTOP and thawed, as a suspend does. Then `heelr status` runs, as
# the panel does at each refresh. The real suspend differs in one way: a timer that doesn't count
# the sleep, as Rust's on Linux, still has up to 15 seconds to run before `hc` sends its next
# heartbeat, so this gives the watcher less time to lose, not more.
# Usage: watch-10.sh <path to a heelr built from c223404>
set -eu
heelr=$(realpath "$1")
dir=$(mktemp -d)
export HC_SESSION="watchs-$$" XDG_CONFIG_HOME="$dir/config" XDG_STATE_HOME="$dir/state" \
  HOME="$dir/home" HEELR_STATE="$dir/state/heelr" HEELR_CONFIG="$dir/heelr-config"
unset HC_TERMINAL_ID || true
mkdir -p "$HOME"
trap 'kill -CONT $all 2>/dev/null || true; hc server stop >/dev/null 2>&1 || true; rm -rf "$dir"' EXIT
all=
tree() { echo "$1"; for child in $(pgrep -P "$1"); do tree "$child"; done; }
hc run --bg --label herdr.space=sp1 --label heelr.role=drover sleep 600 >/dev/null
"$heelr" status --space sp1 | grep watcher
sleep 17
echo "-- before: heelr status says nothing of the watcher:"; "$heelr" status --space sp1 | grep watcher || true
core=$(hc server status --json | sed -E 's/.*"pid":([0-9]+).*/\1/')
all=$(tree "$core")
kill -STOP $all; sleep "${SLEEP:-95}"; kill -CONT $all
echo "-- after:"; said=$("$heelr" status --space sp1 | grep watcher || true); echo "${said:-nothing}"
[ -z "$said" ] || { echo "FAILED: a healthy watcher was ended and replaced"; exit 1; }
