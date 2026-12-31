#!/usr/bin/env bash
# The drover records its artifact's URL while the engineer turns publishing off: one of the two
# is lost. Usage: base-7.sh <heelr binary> [tries]. It starts no hc core, and writes only to a
# folder of its own under /tmp. Exits 1 when a change was lost.
set -euo pipefail
heelr="$1"; tries="${2:-300}"
lab="$(mktemp -d)"; trap 'rm -rf "$lab"' EXIT
export HEELR_STATE="$lab/state" HEELR_CONFIG="$lab/config" HOME="$lab"
unset HC_TERMINAL_ID || true
url=https://claude.ai/artifact/abc
off_lost=0; url_lost=0
for n in $(seq "$tries"); do
    "$heelr" report artifact --space "s$n" >/dev/null
    "$heelr" report artifact --space "s$n" --url "$url" >/dev/null & a=$!
    "$heelr" report artifact --space "s$n" --off >/dev/null & b=$!
    wait "$a"; wait "$b"
    last="$(tail -n 1 "$HEELR_STATE/spaces/s$n/report-artifact.jsonl")"
    # Both commands succeeded, so in either order publishing is off and the URL is kept.
    case "$last" in *'"on":true'*) off_lost=$((off_lost + 1)); shown="$HEELR_STATE/spaces/s$n/report-artifact.jsonl" ;; esac
    case "$last" in *'"url":null'*) url_lost=$((url_lost + 1)) ;; esac
done
echo "of $tries tries: 'off' lost in $off_lost, the URL lost in $url_lost"
if [ "$off_lost" -gt 0 ]; then echo "one that lost 'off':"; cat "$shown"; fi
[ $((off_lost + url_lost)) -eq 0 ]
