#!/bin/bash
# Proves that while `hc` holds the line of one `heelr review send` for a draft in the worker's
# terminal, every other command that reads the review hangs: the worker's own reply, `heelr inbox`,
# and the space's watcher, which then makes no news of any other run.
# usage: engineer-5.sh <folder with the built heelr and heelr-fake-agent> <repo root>
set -u
BIN=$1 REPO=$2
T=$(mktemp -d)
for v in $(env | grep -o '^\(HC\|GIT\)_[A-Z_]*'); do unset "$v"; done
unset HEELR_HC
export PATH="$BIN:$HOME/.local/bin:$PATH" HC_SESSION="heelr-proof-$$"
export XDG_CONFIG_HOME=$T/config XDG_STATE_HOME=$T/state HEELR_STATE=$T/heelr HEELR_CONFIG=$T/heelr-config
export GIT_AUTHOR_NAME=Ada GIT_AUTHOR_EMAIL=ada@example.com GIT_COMMITTER_NAME=Ada GIT_COMMITTER_EMAIL=ada@example.com
mkdir -p "$T/config/herdr-core/templates"
# The value docs/drover.md and `heelr doctor` ask for.
echo 'draft_wait = 1800' > "$T/config/herdr-core/config.toml"
for r in drover worker reviewer verifier reflector; do cp "$REPO/templates/heelr-fake-worker.md" "$T/config/herdr-core/templates/heelr-$r.md"; done
trap 'hc server stop >/dev/null 2>&1; rm -rf "$T"' EXIT
hc server start >/dev/null || exit 2
W=$T/contoso; mkdir "$W"; cd "$W" || exit 2; git init -q
echo '{"review": false}' > .heelr.json; git add .; git commit -qm base
heelr up --space sp1 >/dev/null
echo '{"steps":[{"append":{"path":"change.txt","text":"one\n"}},{"run":["heelr","run","deliver"]},"wait_for_message",{"append":{"path":"got-a-message.txt","text":"yes\n"}}]}' > "$T/fix.json"
A=$(heelr run start fix --brief "$T/fix.json" --space sp1 --json | python3 -Ic 'import json,sys;print(json.load(sys.stdin)["address"])')
for i in $(seq 100); do heelr inbox --space sp1 | grep -q 'run fix' && break; sleep 0.3; done
heelr review start --space sp1 >/dev/null
heelr review comment --file change.txt --line 1 --body 'add two' --space sp1
S=$(heelr review finish --space sp1 --json | python3 -Ic 'import json,sys;print(json.load(sys.stdin)["stamp"])')
echo "--- a half-typed draft is in the worker's terminal $A, and the engineer sends the fix"
python3 -I - "$A" <<'P'
import os,pty,sys,time
# A person attaches to the terminal, types two letters, and detaches with ctrl+\.
pid,fd=pty.fork()
if pid==0: os.execvp("hc",["hc","attach",sys.argv[1]])
time.sleep(1.5); os.write(fd,b"h"); time.sleep(.2); os.write(fd,b"m"); time.sleep(.5); os.write(fd,b"\x1c"); time.sleep(.5)
P
setsid heelr review send --seen "$S" --space sp1 > "$T/send.out" 2>&1 &
sleep 4
echo "--- the send still waits for the draft: $(pgrep -fc "hc send --json $A") hc send"
tried() { # what, then the command
  local what=$1; shift; local from=$SECONDS
  if timeout 12 "$@" >"$T/out" 2>&1; then echo "$what: answered in $((SECONDS - from)) s: $(head -1 "$T/out")"
  else echo "$what: no answer in $((SECONDS - from)) s"; HUNG=1; fi
}
HUNG=0
tried "heelr review show, which only reads" heelr review show --space sp1
tried "heelr inbox" heelr inbox --space sp1
tried "heelr status" heelr status --space sp1
tried "the engineer's next comment" heelr review comment --file change.txt --line 1 --body 'and three' --space sp1
tried "the worker's reply" env HC_TERMINAL_ID="$A" heelr review reply C1 --wontfix --note 'not needed' --space sp1
news() { grep -c '"run":"other"' "$HEELR_STATE/spaces/sp1/news.jsonl"; }
echo '{"steps":[{"say":"done"}]}' > "$T/other.json"
heelr run start other --brief "$T/other.json" --space sp1 >/dev/null
sleep 35; BEFORE=$(news)
echo "another run ended its turn 35 seconds ago, and the watcher has made $BEFORE news of it"
echo "--- the draft is cleared"
hc keys "$A" ctrl+u >/dev/null; sleep 8
echo "8 seconds later the watcher has made $(news) news of that run"
echo "the send: $(head -1 "$T/send.out")"
tried "the engineer's next comment, now" heelr review comment --file change.txt --line 1 --body 'and three' --space sp1
[ $HUNG = 0 ] && echo ok || { echo "FAILED: commands of the review and the space, and the watcher, waited for the draft"; exit 1; }
