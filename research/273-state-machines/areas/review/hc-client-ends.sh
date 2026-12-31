#!/usr/bin/env bash
# Shows, with the real `hc`, what is left when the program that runs `hc run <template> <task>`
# ends while `hc` still waits for the agent to be ready: a live agent that never gets its task.
# That is what a killed watcher (heelr down, reboot of the terminal, a crash) leaves behind.
# Uses a core, a session, and folders of its own, and stops the core at the end.
set -euo pipefail
export PATH="$HOME/.local/bin:$PATH"
lab=$(mktemp -d); export HC_SESSION="rv-$$"
export XDG_CONFIG_HOME="$lab/config" XDG_STATE_HOME="$lab/state"
trap 'hc server stop >/dev/null 2>&1 || true; rm -rf "$lab"' EXIT
mkdir -p "$XDG_CONFIG_HOME/herdr-core/templates"
cat > "$lab/agent.sh" <<'AGENT'
#!/usr/bin/env bash
# An agent that takes 5 seconds to be ready, then reports idle and logs what is typed into it.
sleep 5
printf '\e[?2004h\e]7501;state=idle:app=fake-agent\e\\'
stty raw -echo
exec cat > "$1"
AGENT
chmod +x "$lab/agent.sh"
for n in whole killed; do
  printf -- '---\ndescription: slow agent\ncommand: %s %s\n---\n\nInstructions.\n' "$lab/agent.sh" "$lab/$n.log" \
    > "$XDG_CONFIG_HOME/herdr-core/templates/$n.md"
done
hc server start >/dev/null
run() { hc run --bg --json --no-parent --name "$1" "$1" "TASK-TEXT"; }
run whole > "$lab/whole.json" 2>&1 &
whole=$!
setsid bash -c "exec hc run --bg --json --no-parent --name killed killed TASK-TEXT" > "$lab/killed.json" 2>&1 &
sleep 2; pkill -KILL -g "$!" || kill -KILL "$!"
wait "$whole" || true
sleep 25
echo "client left alone, what the agent got:  $(tr -d '\0' < "$lab/whole.log" | grep -c TASK-TEXT) task(s)"
echo "client killed at 2 s, what the agent got: $(tr -d '\0' < "$lab/killed.log" | grep -c TASK-TEXT || true) task(s)"
echo "the killed client's agent, as hc has it:"
hc get killed --json | tr -d '\n '; echo
