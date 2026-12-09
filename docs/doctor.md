# Doctor

`heelr doctor` checks that an install is whole and says how to fix what isn't. Heelr is three programs on up to two machines, and a fault in the install shows up somewhere else. For example, a panel reports "No such file or directory" when herdr-core's `PATH` leaves out the folder the CLI is in.

| Check                                                           | What it catches                                          | Arrives in |
| --------------------------------------------------------------- | -------------------------------------------------------- | ---------- |
| `hc` is found, and where                                        | A `PATH` that leaves out the install folder              | Phase 1    |
| `hc` is a version Heelr was tested against                      | A change in `hc` after an update                         | Phase 1    |
| `hc` is the same version on every machine                       | One side updated without the other                       | Phase 1    |
| The core is running and answers                                 | A stopped core                                           | Phase 1    |
| The mods in the app home match the CLI's version                | A CLI updated without its mods, or the reverse           | Phase 1    |
| The layout the app shows has Heelr's panel and line             | Mods that are installed and that no layout shows         | Phase 1    |
| A mod can reach the CLI on each machine with a space            | A break anywhere on the path from the window to the code | Phase 1    |
| The space has a drover and a watcher, and both are alive        | A watcher that stopped without a message                 | Phase 1    |
| A demo's terminals are still there while its space points at it | A demo left behind after a restart                       | Phase 1    |
| The provider's tool is signed in                                | A review that fails when the engineer publishes it       | Phase 3    |

How the first check places `heelr`: a mod starts `heelr` with the core's `PATH`, and then tries `.local/bin/heelr` under the home folder. The check passes when `hc` is beside `heelr`, which is where `just install-cli` puts it when it can write there. In any other folder but one it warns, because a mod finds `heelr` there only while the core's `PATH` holds that folder.

The other folder is `~/.local/bin`. When this `heelr` is the file at `~/.local/bin/heelr`, or a link there points to it, doctor runs `hc exec hc --version`, which has the core start `hc` by name. A `heelr` that a mod starts finds `hc` the same way, so the check passes when that works and warns when it doesn't. Before 2026-12-05 it warned for `~/.local/bin` too. It's also where `just install-cli` puts `heelr` when it can't write to the folder `hc` is in.

How the checks that reach past the CLI's own machine work:

- **Other machines:** `hc machine ls` names each machine with its state and its `hc` version. A machine `hc` doesn't reach is a warning, and is asked nothing more. Every machine that needs something is named, each with its fix. When `hc machine ls` itself fails, the next two checks warn that the machines weren't listed: they never pass on machines nobody asked.
- **The CLI on each machine:** doctor runs `heelr --version` there with `hc exec --on <machine>`, which is how a mod starts the CLI. A machine where it doesn't start is a warning and not a failure, because a machine with no spaces, such as the one with the window, needs only `hc`. The warning carries what `hc` said, so a dropped link doesn't read as a missing install. Every build is version 0.0.0 today, so this check can't yet tell an old build from a new one.
- **The mods:** doctor reads each mod's `logic.js` from `.config/herdr-app/mods/<mod>/` in the home folder, on this machine and on each machine `hc` reaches, with `hc file read --on <machine>`. The `mods` check compares the status schema number the `heelr` mod sets with the one the CLI prints, and the `review-mod` check does the same for the `heelr-review` mod and the review schema. Every app home found is compared, because nothing tells doctor which one the window loads. A difference in any of them is a failure, because the mod then shows an error in place of the space or the review. An app home anywhere else isn't found.
- **The layout:** in each app home that has the `heelr` mod, doctor reads the layout's name from `shared.json`, and then `layouts/<name>.json`. The `layout` check warns when that layout lacks the node `heelr`, the node `heelr-line`, or both, and the fix is `heelr dock`. It also warns about a layout that names the tab bar `heelr-tabs`, which is the one `just install-layouts` made before 2026-12-07, and about a layout it can't read. When it can't read `shared.json`, it warns that the shown layout isn't known and reads no layout, because the app's default might not be the one shown. The fix names every app home with a fault, so docking one doesn't leave another undocked. Each is a warning, because the CLI works with no panel. The check reads the files and not the window, so it can't see a block the engineer hid. [Dock](dock.md) says what `heelr dock` changes.
- **Waiting on another machine:** a call to another machine is ended after 15 seconds, and `hc exec` ends the program there after 10. A link that gives no answer then reads as a machine where the call failed, and doctor still finishes.
- **The space:** in a terminal that belongs to a space, a drover with no watcher is a failure, and a watcher with no drover is a warning. A space with neither passes. Both are read from the space's live terminals, and `hc ls` leaves out a terminal whose program has ended, so a watcher that stopped counts as no watcher. Since 2026-12-10 `heelr status` starts a missing watcher beside a live drover, so the failure lasts until the panel's next refresh, or while `heelr down` holds the watcher down: [The drover](drover.md#the-drover). When the terminals can't be read, the check warns and says why. The check names the space as the Herdr app does, which it reads from the `where` label the app puts on each terminal it shows. A space whose live terminals carry no such label is named by its id, and the line says that's why.

Four rules keep it small:

- **It reads and reports.** It never repairs anything. Each check that doesn't pass names the command that fixes it, such as `just install-cli`. The one side effect is `hc`'s own: every `hc` command starts a stopped core, so doctor reports the stop from the core's uptime.
- **A check passes, warns, or fails.** A warning means Heelr works now and might not after the next change, such as an `hc` version Heelr wasn't tested against. Only a failure makes the command exit with an error.
- **It prints JSON with `--json`.** The panel shows one line when a check fails, in place of the error the fault would otherwise cause, and the drover can read the same output.
- **It runs where the CLI runs.** The checks that span machines ask `hc` about the other machine, so the engineer runs one command, not one on each side.
