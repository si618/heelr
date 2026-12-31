#!/usr/bin/env bash
# `heelr route done` ends between its two writes: the step is done, and the journal never says so.
# Usage: base-9.sh <heelr binary>. No hc core. Writes only to a folder of its own under /tmp.
set -euo pipefail
heelr="$1"; lab="$(mktemp -d)"; trap 'rm -rf "$lab"' EXIT
export HOME="$lab" HEELR_STATE="$lab/state" HEELR_CONFIG="$lab/config"; unset HC_TERMINAL_ID || true
r() { "$heelr" route "$@" --space s1; }
"$heelr" settings set --space s1 review.rounds 3 >/dev/null # makes the space's folder
r set --title Site --about 'Fix the site.' --base main >/dev/null; r add one First >/dev/null; r add two Second >/dev/null
# Another program that reads the journal holds it for a moment, which only makes the gap long
# enough to hit. The command waits there with route.md already written.
flock "$HEELR_STATE/spaces/s1/journal.jsonl" sleep 3 & holder=$!
sleep 0.5; "$heelr" route done one --space s1 >/dev/null & command=$!
sleep 1; kill -9 "$command"; wait "$command" 2>/dev/null || true; wait "$holder"
echo "== the route"; r show | sed -n 1p; r show | grep '^- '
echo "== a later command repairs nothing"; r next two >/dev/null
echo "== the journal of step one"; r journal --step one
r journal --step one | grep -q 'marked done' || { echo "no line says that step one was marked done"; exit 1; }
