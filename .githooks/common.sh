# What each hook reads first, with the hook's folder in $hooks. It isn't a hook itself.
# PATH keeps only its absolute folders, because the shell finds a program for an empty or a
# relative one, such as `.`, in the worktree, where a branch can put its own.
absolute=
rest="$PATH:"
while [ -n "$rest" ]; do
    case "$rest" in /*) absolute="${absolute:+$absolute:}${rest%%:*}" ;; esac
    rest="${rest#*:}"
done
PATH="$absolute"
export PATH
[ -f "$hooks/leaks.mjs" ] || { echo "${0##*/}: run \`just install-hooks\`, because git runs this hook from a worktree and not from the installed copy" >&2; exit 1; }
command -v node >/dev/null || { echo "${0##*/}: node isn't on PATH, so the leak check can't run" >&2; exit 1; }
