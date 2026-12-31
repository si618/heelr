#!/usr/bin/env bash
# Runs the real `hc` and the real heelr, in a core and state folders of their own.
# Usage: watch-5-real.sh <path to a heelr built from c223404>
# A worker ends with code 3, which is `failed` news once. Then its finished terminal gets a
# label, and is removed. The run fails a second time.
set -eu
heelr=$(realpath "$1")
dir=$(mktemp -d)
export HC_SESSION="watch5-$$" XDG_CONFIG_HOME="$dir/config" XDG_STATE_HOME="$dir/state" \
  HOME="$dir/home" HEELR_STATE="$dir/state/heelr" HEELR_CONFIG="$dir/heelr-config"
unset HC_TERMINAL_ID || true
mkdir -p "$HOME"
trap 'hc server stop >/dev/null 2>&1 || true; rm -rf "$dir"' EXIT
address() { sed -E 's/.*"address":"([^"]+)".*/\1/'; }
news() { find "$dir/state/heelr" -name news.jsonl -exec cat {} +; }
hc run --bg --label herdr.space=sp1 --label heelr.role=drover sleep 600 >/dev/null
worker=$(hc run --bg --label herdr.space=sp1 --label heelr.role=worker --label heelr.run=alpha \
  bash -c 'sleep 4; exit 3' | address)
"$heelr" status --space sp1 | grep watcher # starts the space's watcher
sleep 6
echo "-- news once the worker ended with code 3:"; news
hc label "$worker" herdr.seen=1 >/dev/null; sleep 1
hc rm "$worker" >/dev/null; sleep 2
echo "-- news after a label on its finished terminal, and its removal:"; news
count=$(news | grep -c '"kind":"failed"')
[ "$count" = 1 ] || { echo "FAILED: $count pieces of failed news for one worker that ended once"; exit 1; }
echo ok
