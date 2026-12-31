#!/usr/bin/env bash
# `heelr pr review` is stopped while git moves the checkout to a later base, and the pull request
# can't be opened again. Usage: base-8.sh <heelr binary> [INT|KILL]. It uses Reavr's own `fake`
# provider, no network and no hc core, and writes only to a folder of its own under /tmp.
set -euo pipefail
heelr="$1"; signal="${2:-INT}"
lab="$(mktemp -d)"; trap 'rm -rf "$lab"' EXIT
export HOME="$lab" GIT_CONFIG_NOSYSTEM=1 REAVR_STATE="$lab/reavr" REAVR_FAKE="$lab/fake" HEELR_STATE="$lab/state"
export HEELR_HC=/bin/false # it only looks for a clone to borrow from
unset HC_TERMINAL_ID || true
git config --global user.name "Ada Example"; git config --global user.email ada@example.com
git config --global init.defaultBranch main; git config --global advice.detachedHead false
bare="$lab/fake/contoso/site.git"; mkdir -p "$lab/fake/contoso/site"
files() { mkdir -p "$lab/author/src"; for n in $(seq 4000); do echo "$1 $n" > "$lab/author/src/$n.txt"; done; }
says() {
    git -C "$lab/author" push --quiet --force "$bare" main:refs/heads/main fix:refs/pull/1/head
    cat > "$lab/fake/contoso/site/1.json" <<J
{"title":"Fix the header","user":{"login":"ada"},
 "base":{"ref":"main","sha":"$(git -C "$bare" rev-parse main)","repo":{"full_name":"contoso/site","private":false,"visibility":"public"}},
 "head":{"ref":"fix","sha":"$(git -C "$bare" rev-parse refs/pull/1/head)","repo":{"full_name":"contoso/site","private":false,"visibility":"public"}}}
J
}
git init --quiet "$lab/author"; git init --quiet --bare "$bare"
files one; git -C "$lab/author" add .; git -C "$lab/author" commit --quiet -m one
git -C "$lab/author" checkout --quiet -b fix; echo new > "$lab/author/new"; git -C "$lab/author" add .; git -C "$lab/author" commit --quiet -m fix
says
open=("$heelr" pr review https://github.com/contoso/site/pull/1)
cd "$lab"
echo "== the first open"; "${open[@]}" | sed "s#$lab#<lab>#g"
git -C "$lab/author" checkout --quiet main; files two; git -C "$lab/author" commit --quiet -am two; says
folder="$(echo "$lab"/reavr/prs/pr-*/pr-*)"
echo "== main moved on; open again, and stop it with SIG$signal while git writes the checkout"
# Python gives the command a process group of its own with the default signals, as a terminal does.
python3 - "$signal" "$folder" "${open[@]}" <<'P'
import os, signal, subprocess, sys, time
sig, folder, command = sys.argv[1], sys.argv[2], sys.argv[3:]
started = time.time()
p = subprocess.Popen(command, start_new_session=True, stdout=subprocess.DEVNULL,
                     preexec_fn=lambda: signal.signal(signal.SIGINT, signal.SIG_DFL))
def moved():
    names = os.listdir(folder + "/src")
    return any(open(f"{folder}/src/{n}").read().startswith("two") for n in names[:40])
while p.poll() is None:
    try:
        if moved(): break
    except OSError:
        pass  # git replaces a file by removing it first
os.killpg(p.pid, getattr(signal, "SIG" + sig))
print("stopped with", p.wait())
P
sleep 1
echo "== nothing of it runs now; open it again"
if "${open[@]}" 2>&1 | sed "s#$lab#<lab>#g" | cut -c1-600 | head -n 12; then echo "opened"; else echo "refused"; bad=1; fi
echo "== and again"
"${open[@]}" >/dev/null 2>&1 || { echo "refused"; bad=1; }
echo "== a forced checkout is enough unless a lock is left (tried on a copy)"
cp -r "$lab/reavr" "$lab/copy"; sed -i "s#$lab/reavr#$lab/copy#" "$lab"/copy/prs/*/pr-*/.git
key="$(basename "$folder")"; clone="$(echo "$lab"/copy/repos/*/clone)"
(cd "$lab/copy/prs/$key/$key" && git checkout --quiet --force --detach "refs/heelr/reavr/$key/base" 2>&1 | head -n 1 | sed "s#$lab#<lab>#g") || true
echo "forced checkout left $(cat "$lab/copy/prs/$key/$key"/src/*.txt | grep -c one || true) old files of 4000"
echo "== delete the checkout, as docs/pull-requests.md allows, and open it again"
rm -rf "$folder"
if "${open[@]}" >/dev/null 2>"$lab/why"; then echo "opened"; else head -c 300 "$lab/why" | sed "s#$lab#<lab>#g"; echo; fi
exit "${bad:-0}"
