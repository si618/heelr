#!/usr/bin/env bash
# Real binaries, a real `hc` core, and Heelr's own `heelr demo --fake`, with one change: the
# verifier's program ends (`exits`), reports an error (`errors`), ends a turn before its task arrives and
# then works for 15 seconds and votes (`early`), or is left as it is (`control`).
# Usage: review-1-2-real.sh <folder with heelr and heelr-fake-agent> <heelr's templates folder> <mode>
# Prints the demo's news, its inbox, and its verifier 3 minutes later (12 heartbeats).
set -euo pipefail
bin=$1 templates=$2 mode=$3
for name in $(env | grep -oE '^(HC|HEELR)_[A-Z_]+' || true); do unset "$name"; done
lab=$(mktemp -d); export HC_SESSION="rv-$$" PATH="$bin:$HOME/.local/bin:$PATH"
export HOME="$lab" XDG_CONFIG_HOME="$lab/config" XDG_STATE_HOME="$lab/state" HEELR_STATE="$lab/heelr" HEELR_CONFIG="$lab/heelr-config"
export GIT_AUTHOR_NAME="Ada Example" GIT_AUTHOR_EMAIL=ada@example.com GIT_COMMITTER_NAME="Ada Example" GIT_COMMITTER_EMAIL=ada@example.com
hc() { command hc "$@"; }
trap 'cd /; hc server stop >/dev/null 2>&1 || true; rm -rf "$lab"' EXIT
mkdir -p "$XDG_CONFIG_HOME/herdr-core"; cp -r "$templates" "$XDG_CONFIG_HOME/herdr-core/templates"
cat > "$lab/verifier.sh" <<'AGENT'
#!/usr/bin/env bash
say() { printf '\e]7501;state=%s:app=fake-agent\e\\' "$1"; }
printf '\e[?2004h'
if [ "$1" = early ]; then
    # A turn that ends before the task arrives. Then the task, which it works on for 15 seconds.
    stty raw -echo; say working; sleep 1; say idle
    head -c 1 >/dev/null; say working; sleep 15
    for id in F1 F2 F3; do heelr review vote "$id" --real --reason 'traced it' >/dev/null; done
    say done; exec sleep 100000
fi
say idle; sleep 3; say working; sleep 3
[ "$1" = exits ] && exit 1
say error; exec sleep 100000
AGENT
chmod +x "$lab/verifier.sh"
if [ "$mode" != control ]; then
    sed -i "s|^command:.*|command: $lab/verifier.sh $mode|" "$XDG_CONFIG_HOME/herdr-core/templates/heelr-fake-verifier.md"
fi
cd "$lab"; hc server start >/dev/null 2>&1
heelr demo --fake >/dev/null
sleep 180
echo "== mode: $mode"
echo "== news"; cat "$lab/heelr/demo/state/news.jsonl" 2>/dev/null || find "$lab/heelr" -name news.jsonl -exec cat {} +
echo "== the watcher's log"; find "$lab/heelr" -name watch.jsonl -exec cat {} + | sed 's/.*"text"://'
echo "== heelr inbox"; heelr inbox --space heelr-demo-fake
echo "== verifier terminals"; hc ls --all --json --label heelr.role=verifier | tr -d '\n' | cut -c1-900; echo
