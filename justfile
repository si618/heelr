# Every local and CI entry point. CI, agents, and people call these
# recipes, never npm, uv, or cargo directly, so a step runs the same way on every machine.
# Run `just` to list them.

set shell := ["bash", "-euo", "pipefail", "-c"]

# On Windows, run the recipes with the bash that Git for Windows installs.
set windows-shell := ["bash.exe", "-euo", "pipefail", "-c"]

# Recipes read their arguments as "$1" and "$@", never as {{ }}, which would paste a
# caller's input into the script as code.
set positional-arguments

# A comment inside a recipe is a note for the reviewer, so don't echo it or pass it to the shell.
set ignore-comments

# The Node tools that package-lock.json pins, so a recipe never reaches for npx.
export PATH := justfile_directory() / "node_modules/.bin" + PATH_VAR_SEP + env("PATH")

# The site's Python environment, website/.venv, which also holds the Python-packaged tools.
export UV_PROJECT := justfile_directory() / "website"

# What Windows adds to a program's file name.
exe := if os_family() == "windows" { ".exe" } else { "" }

# The herdr-app commit whose released mod typings `just app-types-released` fetches. Move it
# on when a mod uses something newer.
herdr_app_ref := "c915328fe85228197e6d1b1378db738784785f9e"

# The nightly toolchain `just careful` runs cargo-careful with, which needs nightly to build
# `std` with debug assertions. The code itself stays on the stable release rust-toolchain.toml pins.
careful_nightly := "nightly-2026-12-14"

# The `hc` version `just install-hc` installs, which is the one the integration tests are
# run against. Move it on with herdr-core's releases.
hc_version := "0.1.23"

# What picks the first half's tests in `just test-half`: these modules start half the git processes.
# docs/testing.md, "The two halves on Windows", says how to choose them again.
first_half := "reviewing:: review:: reviewer::"

# What Prettier formats.
prettier_files := '"**/*.{md,json,jsonc,yml,yaml,css,js,mjs}"'

# List the recipes
default:
    @just --list

# Install the Node and Python tools at the versions package-lock.json and uv.lock pin, and the git hooks in a clone that has none
install: install-node install-python
    node scripts/install-hooks.mjs --if-missing

# Install the Node tools at the versions package-lock.json pins
install-node:
    npm ci

# Install the site's Python environment and its Python tools at the versions uv.lock pins
install-python:
    uv sync --locked

# Copy the hooks in .githooks/ and the script they run into the clone's git folder, and have git run them in every worktree
install-hooks:
    # Git never runs a hook from a worktree, so a branch you check out can't bring one.
    node scripts/install-hooks.mjs

# Format every file
format:
    prettier --prose-wrap preserve --write {{ prettier_files }}
    uv run taplo fmt
    cargo fmt --all
    # Placeholder: turn on with the first Python file, and add ruff to website/pyproject.toml.
    # uv run ruff format

# Run every check CI's check job runs on a pull request: formatting, lint, types, spelling, work data, and the roadmap
check: format-check lint typecheck spell leaks roadmap

# Check that the formatters leave every file unchanged
format-check:
    prettier --prose-wrap preserve --check {{ prettier_files }}
    uv run taplo fmt --check
    cargo fmt --all --check
    # Placeholder: turn on with the first Python file, and add ruff to website/pyproject.toml.
    # uv run ruff format --check

# Lint Markdown, the workflows, the JavaScript, and the length of the comments the branch adds
lint: comments
    markdownlint-cli2
    uv run actionlint
    uv run zizmor .github/workflows
    eslint
    # Placeholder: turn on with the site's first stylesheet. Add stylelint and
    # stylelint-config-recommended to package.json, and a .stylelintrc.json that extends it.
    # stylelint "website/pages/**/*.css"
    # Placeholder: with the site's first script, add website/pages/javascripts/ to
    # eslint.config.mjs with the browser's globals.
    # Placeholder: turn on with the first Python file, and add ruff to website/pyproject.toml.
    # uv run ruff check

# Check that no comment the branch adds or rewrites has over two lines of prose, or list every one that does with --all
comments *args:
    node scripts/comment-length.mjs "$@"

# Count the lines the branch adds, as code, tests, and lines moved unchanged, or what a commit adds with `just size <base> <commit>`
size *args:
    node scripts/size.mjs "$@"

# Check each mod's JavaScript against the Herdr app's typings and the types of the CLI's JSON
typecheck: app-types
    tsc -p mods/jsconfig.json
    # Placeholder: turn on with the first Python file. Add pyright to package.json, and a
    # [tool.pyright] table to website/pyproject.toml.
    # uv sync --quiet && pyright

# Copy the Herdr app's typings from an app home into mods/types/herdr, where `just typecheck` reads them
app-types app_home="":
    #!/usr/bin/env bash
    set -euo pipefail
    # The app writes both files to its home when it starts, for the version that runs. Git
    # ignores the copies, so each machine checks against the app it has.
    kept=mods/types/herdr
    home="${1:-}"
    if [ -z "$home" ]; then
        candidates=("${HERDR_APP_HOME:-}" "$HOME/.config/herdr-app")
        # From WSL, the app is the Windows one, and its home is in the Windows profile.
        # A shell that WSL didn't start with the Windows PATH has no `cmd.exe` on it.
        cmd="$(command -v cmd.exe || echo /mnt/c/Windows/System32/cmd.exe)"
        if command -v wslpath >/dev/null && [ -x "$cmd" ]; then
            profile="$(cd /mnt/c && "$cmd" /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r' || true)"
            if [ -n "$profile" ]; then candidates+=("$(wslpath "$profile")/.config/herdr-app"); fi
        fi
        for candidate in "${candidates[@]}"; do
            if [ -n "$candidate" ] && [ -f "$candidate/gpui-kit.d.ts" ] && [ -f "$candidate/herdr.d.ts" ]; then home="$candidate"; break; fi
        done
    fi
    if [ -n "$home" ]; then
        mkdir -p "$kept"
        for file in gpui-kit.d.ts herdr.d.ts; do
            if ! cmp -s "$home/$file" "$kept/$file"; then cp "$home/$file" "$kept/$file"; echo "app-types: copied $file from $home"; fi
        done
    elif [ -f "$kept/gpui-kit.d.ts" ] && [ -f "$kept/herdr.d.ts" ]; then
        echo "app-types: no Herdr app home found, so the typings in $kept stay as they are" >&2
    else
        echo "app-types: no Herdr app home found. Start the Herdr app once, or run: just app-types <your Herdr app home>" >&2
        exit 1
    fi

# Check spelling with cspell
spell:
    cspell lint --no-progress --dot "**/*.{md,txt,yml,yaml,json,jsonc,toml,css,js,mjs,html,rs}" justfile

# Check every tracked file and the branch's commit messages for work data, or what --staged or --range <old>..<new> names
leaks *args:
    # It reads Reavr's deny lists and the file HEELR_DENY_LIST names, and says which it read.
    # Step 2 of Phase 3 adds the check of deny/dismissed.jsonl and of Reavr's settings.
    node scripts/leaks.mjs "$@"

# Check a text for work data, such as a commit message or a pull request's title, from a file or from stdin as -
leaks-text file label="":
    node scripts/leaks.mjs --text "$1" ${2:+--label "$2"}

# Check a pull request's title and description for work data, from the event file GitHub gives a job
leaks-event file:
    node scripts/leaks.mjs --event "$1"

# Check that roadmap.yaml has the fields each item needs, and ids that differ
roadmap:
    node scripts/roadmap.mjs

# Check that each `Roadmap: <id>` line of a pull request's description names an item, from the event file GitHub gives a job
roadmap-event file:
    node scripts/roadmap.mjs --event "$1"

# Check links with lychee, which `just install-lychee` installs
links max_cache_age="1d":
    lychee --config lychee.toml --no-progress --cache --max-cache-age "$1" .

# Build website/build/public/, failing on any broken link or anchor
site-build:
    uv run zensical build --strict -f website/zensical.toml

# Serve the site locally, rebuilding on each change
site-serve:
    uv run zensical serve -f website/zensical.toml

# Delete the built site and Zensical's page cache
site-clean:
    rm -rf website/build website/.cache

# Print which CI jobs the changes since a base commit can affect, as GitHub Actions outputs
changes base:
    #!/usr/bin/env bash
    set -euo pipefail
    # rust: the Rust lint, the tests, and CodeQL's Rust analysis. site: the site's build.
    # The check and links jobs read every file, so they always run.
    rust=false
    site=false
    while IFS= read -r path; do
        case "$path" in
            # Each of these can change how any job runs.
            justfile | package.json | package-lock.json | .node-version | Cargo.toml | Cargo.lock | rust-toolchain.toml | .github/*)
                rust=true
                site=true
                ;;
            website/*) site=true ;;
            # Prose, and settings that only the check and links jobs read.
            docs/* | cspell.jsonc | cspell.words.txt | lychee.toml) ;;
            # Everything else in a folder, including assets/, mods/, and templates/, which the tests read.
            */*) rust=true ;;
            # The prose at the root, such as PLAN.md and README.md, which no test reads.
            *.md) ;;
            *) rust=true ;;
        esac
    done < <(git diff --name-only --no-renames "$1" HEAD)
    echo "rust=$rust"
    echo "site=$site"

# Fetch the mod typings herdr-app has released into mods/types/herdr, for a machine without the app, such as a CI runner
app-types-released:
    mkdir -p mods/types/herdr
    for file in gpui-kit.d.ts herdr.d.ts; do curl -fsSL "https://raw.githubusercontent.com/herdrdev/herdr-app/{{ herdr_app_ref }}/api/released/$file" -o "mods/types/herdr/$file"; done

# Install `hc` into ~/.local/bin at the version the integration tests are run against, for a machine without it, such as a CI runner
install-hc:
    curl -fsSL https://releases.herdr.dev/core/install.sh | HC_VERSION={{ hc_version }} sh

# Check Cargo.lock against the RustSec Advisory Database, with cargo-audit, which `just install-rust-tools` installs
audit:
    cargo audit

# Check Cargo.lock's advisories, licences, bans, and sources against deny.toml, with cargo-deny, which `just install-rust-tools` installs
deny:
    cargo deny check

# Install cargo-audit, cargo-deny, and cargo-careful into ~/.cargo/bin at the versions CI uses. Renovate bumps them.
install-rust-tools:
    cargo install --locked cargo-audit@0.23.0 cargo-deny@0.22.3 cargo-careful@0.4.10

# Install lychee into ~/.cargo/bin at the version CI's links job uses, since neither npm nor uv installs it. Renovate bumps both.
install-lychee:
    cargo install lychee@0.24.2 --locked

# Install hyperfine, which the benchmark-performance skill times commands with, into ~/.cargo/bin. Renovate bumps it.
install-hyperfine:
    cargo install hyperfine@2.0.0 --locked

# Measure what two checkouts' builds of Heelr cost to leave running, on Linux, with fake agents and a lab of its own. It takes several minutes, so leave the machine alone while it runs.
benchmark old new:
    node scripts/benchmark.mjs "$1" "$2" {{ quote(invocation_directory()) }}

# Write mods/types/heelr.d.ts again from the CLI's Rust types, after a change to what the CLI prints
types:
    HEELR_WRITE_TYPES=1 cargo test --locked -p heelr --lib mod_types

# Write mods/heelr-review/prism.js again from the Prism that package.json pins, after a change to its version or its grammars
vendor-prism:
    node mods/vendor-prism.mjs

# Render each SVG under assets/ in light and dark, to PNGs in target/diagrams/, to look at before you commit a diagram
diagrams:
    node assets/render-diagrams.mjs target/diagrams

# Lint the Rust workspace, denying every warning
clippy:
    # --keep-going reports every crate's warnings, not only the first crate's.
    CARGO_BUILD_WARNINGS=deny cargo clippy --workspace --all-targets --all-features --locked --keep-going

# Run the Rust tests, doc tests included, and each mod's logic tests
test: && _test-js
    # The integration tests start `heelr-fake-agent`, and `cargo test` builds only the
    # programs of the crate whose tests it runs.
    cargo build --workspace --locked
    cargo test --workspace --locked

# Run the `first` or the `second` half of what test runs, as CI does on two Windows machines at once
test-half half:
    #!/usr/bin/env bash
    set -euo pipefail
    # The second half skips the names the first one runs, so each test is in one half alone.
    case "$1" in
        first)
            cargo test --workspace --locked --lib --bins -- {{ first_half }}
            just _test-js
            ;;
        second)
            cargo test --workspace --locked --lib --bins -- {{ prepend("--skip=", first_half) }}
            # The rest of the Rust tests that test runs.
            cargo build --workspace --locked
            cargo test --workspace --locked --test "*"
            cargo test --workspace --locked --doc
            ;;
        *) echo "test-half: name a half, first or second, and not $1" >&2; exit 1 ;;
    esac

# Run the tests that need no `hc`: test without the integration tests, for a machine without `hc`
test-unit: && _test-js
    # cargo refuses --doc beside another target option, so the doc tests run on their own.
    cargo test --workspace --locked --lib --bins
    cargo test --workspace --locked --doc

# The mods' and the scripts' tests, which test and test-unit both run
_test-js:
    # A mod's decisions are all in its logic.js, so a line or a function of one that no test
    # runs fails here.
    node --test --experimental-test-coverage --test-coverage-include="mods/*/logic.js" \
        --test-coverage-lines=100 --test-coverage-functions=100 --test-coverage-branches=95 \
        "mods/*/*.test.js"
    # The scripts' tests: the leak and comment checks and the size count, which make git
    # repositories of their own, the roadmap check, what the benchmark works out, and the panel's mark against the favicon's.
    node --test "scripts/*.test.mjs"

# Build the CLI and the fake agent, and copy them into the folder `hc` is in, where a mod and herdr-core find them, or into ~/.local/bin when you can't write there
install-cli dir="":
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -z "$1" ]; then
        hc="$(command -v hc)" || { echo "install-cli: hc isn't on PATH, so name the folder: just install-cli <folder>" >&2; exit 1; }
        dir="$(dirname "$hc")"
        # A package puts hc in a folder such as /usr/bin, which only root writes to. A mod
        # tries ~/.local/bin second, and install-templates puts it on each agent's PATH.
        if [ ! -w "$dir" ]; then
            echo "install-cli: you can't write to $dir, where hc is, so heelr goes in $HOME/.local/bin"
            dir="$HOME/.local/bin"
            mkdir -p "$dir"
        fi
        set -- "$dir"
    fi
    # The commit goes into the CLI, where `heelr --version` prints it and `heelr doctor`
    # compares it. It's `-dirty` when the tree has changes no commit holds.
    commit="$(git rev-parse HEAD 2>/dev/null)" || commit=""
    if [ -n "$commit" ] && [ -n "$(git status --porcelain --untracked-files=all)" ]; then commit="$commit-dirty"; fi
    HEELR_COMMIT="$commit" cargo build --release --locked
    install -m 755 "target/release/heelr{{ exe }}" "$1/heelr{{ exe }}"
    install -m 755 "target/release/heelr-fake-agent{{ exe }}" "$1/heelr-fake-agent{{ exe }}"
    # `heelr doctor` reads the checkout from heelr.checkout, and compares its main with the commit.
    if [ -n "$commit" ]; then
        checkout="$(pwd)"
        case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) checkout="$(cygpath -w "$checkout")" ;; esac
        echo "$checkout" > "$1/heelr.checkout"
    else
        rm -f "$1/heelr.checkout"
    fi
    # A mod and an agent find heelr without it, and your own shell doesn't.
    folder="$(cd "$1" && pwd)"
    case ":$PATH:" in
        *":$folder:"* | *":$folder/:"*) ;;
        *) echo "install-cli: $folder isn't on your PATH, so add it to run heelr from your shell" ;;
    esac
    # A live watcher keeps the heelr it started with, and this restarts none, because a
    # review can be under way. The new heelr names each one on another build, and how to
    # restart it. With no hc core running, it says nothing.
    if report="$("$1/heelr{{ exe }}" doctor --watchers 2>/dev/null)" && grep -q '^warn  the watcher of space' <<<"$report"; then
        echo "install-cli: a live watcher runs another heelr. Run \`heelr down\`, then \`heelr up\`, in each space it names:"
        echo "$report"
    fi

# Teach your shells to complete `heelr` subcommands and options, by asking the installed CLI
install-completions:
    #!/usr/bin/env bash
    set -euo pipefail
    command -v heelr >/dev/null || { echo "install-completions: heelr isn't on PATH, run just install-cli first" >&2; exit 1; }
    # A heelr from before completions answers with its usage, and a shell would show that at every start.
    script="$(HEELR_COMPLETE=fish heelr 2>/dev/null || true)"
    if [[ "$script" != *HEELR_COMPLETE* ]]; then
        echo "install-completions: the heelr on PATH doesn't complete, run just install-cli first" >&2
        exit 1
    fi
    # Each line asks heelr for its completions when the shell loads it, so it never goes stale.
    write() {
        if [ -e "$1" ] && [ "$(cat "$1")" != "$2" ]; then
            echo "left $1 as it is, because this recipe didn't write it"
            return
        fi
        mkdir -p "$(dirname "$1")"
        echo "$2" > "$1"
        echo "installed $1"
    }
    if command -v fish >/dev/null; then
        write "${XDG_CONFIG_HOME:-$HOME/.config}/fish/completions/heelr.fish" 'HEELR_COMPLETE=fish heelr | source'
    fi
    bash_line='eval "$(HEELR_COMPLETE=bash heelr)"'
    # bash-completion 2 loads a command's file from its user folder at the first Tab. Without
    # it, as on macOS's own bash and Git for Windows, nothing reads that folder.
    loader=""
    for prefix in /usr/share /usr/local/share /opt/homebrew/share; do
        if [ -f "$prefix/bash-completion/bash_completion" ]; then loader="$prefix"; fi
    done
    if [ -n "$loader" ]; then
        write "${BASH_COMPLETION_USER_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/bash-completion}/completions/heelr" "$bash_line"
    else
        echo "bash: add this line to ~/.bashrc: $bash_line"
    fi
    if command -v zsh >/dev/null; then
        echo 'zsh: add this line to ~/.zshrc, after compinit: source <(HEELR_COMPLETE=zsh heelr)'
    fi

# Copy the `hc` templates to where herdr-core reads them, with the folders of `heelr` and `hc` on each one's PATH
install-templates dir="":
    #!/usr/bin/env bash
    set -euo pipefail
    # herdr-core runs a template's command with the PATH the core started with, which can
    # leave out the folder heelr is in.
    hc="$(command -v hc)" || { echo "install-templates: hc isn't on PATH" >&2; exit 1; }
    bin="$(dirname "$hc")"
    path="'$bin'"
    heelr="$bin/heelr{{ exe }}"
    # heelr isn't always beside hc: `just install-cli ~/.local/bin` puts it elsewhere. Only
    # then does its folder go first, so an older heelr earlier on PATH never replaces the
    # one beside hc. The folder hc is in stays, because heelr runs hc.
    if [ ! -x "$heelr" ]; then
        heelr="$(command -v heelr)" || { echo "install-templates: heelr isn't on PATH, run just install-cli first" >&2; exit 1; }
        path="'$(dirname "$heelr")':$path"
    fi
    # A heelr without `heelr start` would end each terminal these templates start.
    "$heelr" start --help >/dev/null 2>&1 || { echo "install-templates: $heelr has no \`heelr start\`, run just install-cli first" >&2; exit 1; }
    dir="$1"
    if [ -z "$dir" ]; then
        # The folder herdr-core reads them from on this platform. On Windows that's in
        # %APPDATA%, though `hc templates --help` names ~/.config.
        if [ -n "${XDG_CONFIG_HOME:-}" ]; then config="$XDG_CONFIG_HOME"
        else
            case "$(uname -s)" in
                MINGW*|MSYS*|CYGWIN*) config="$(cygpath -u "$APPDATA")" ;;
                *) config="$HOME/.config" ;;
            esac
        fi
        dir="$config/herdr-core/templates"
    fi
    mkdir -p "$dir"
    # Each template names the commit it came from, which `heelr doctor` compares with the CLI's.
    commit="$(git rev-parse HEAD 2>/dev/null)" || commit=""
    if [ -n "$commit" ] && [ -n "$(git status --porcelain --untracked-files=all)" ]; then commit="$commit-dirty"; fi
    for template in templates/*.md; do
        command="$(sed -n 's/^command: *//p' "$template" | head -n 1)"
        line="command: export PATH=$path:\"\$PATH\"; exec $command"
        awk -v line="$line" -v commit="$commit" '!done && /^command:/ { print line; if (commit != "") print "heelr-commit: " commit; done = 1; next } { print }' "$template" > "$dir/$(basename "$template")"
        echo "installed $(basename "$template" .md): $line"
    done
    # `heelr start` finds the agent on the PATH a terminal gets, which `heelr doctor` asks the core about.
    "$heelr" doctor 2>/dev/null | grep -A 1 "a terminal doesn't find" >&2 || true

# Copy the playbooks Heelr ships, and the reviewers they name, into Heelr's config folder, beside your own
install-playbooks dir="":
    #!/usr/bin/env bash
    set -euo pipefail
    dir="$1"
    if [ -z "$dir" ]; then
        # The config folder heelr reads on this platform, as `settings::file` finds it.
        if [ -n "${HEELR_CONFIG:-}" ]; then config="$HEELR_CONFIG"
        else
            case "$(uname -s)" in
                Darwin) config="$HOME/Library/Application Support/heelr" ;;
                MINGW*|MSYS*|CYGWIN*) config="$(cygpath -u "$APPDATA")/heelr" ;;
                *) config="${XDG_CONFIG_HOME:-$HOME/.config}/heelr" ;;
            esac
        fi
        dir="$config/playbooks"
    fi
    mkdir -p "$dir"
    # A playbook of yours with another name is left as it is. One with a shipped name is
    # replaced, so an edit to it is kept under another name.
    # The default is yours to change under its own name, so one that's there is kept.
    for playbook in playbooks/*.md; do
        if [ "$(basename "$playbook")" = default.md ] && [ -e "$dir/default.md" ]; then
            echo "kept default"
            continue
        fi
        cp "$playbook" "$dir/"
        echo "installed $(basename "$playbook" .md)"
    done
    # The reviewers the playbooks name go in the folder beside it, by the same rule.
    reviewers="$(dirname "$dir")/reviewers"
    mkdir -p "$reviewers"
    for reviewer in reviewers/*.md; do
        cp "$reviewer" "$reviewers/"
        echo "installed the reviewer $(basename "$reviewer" .md)"
    done

# Copy the mods into a Herdr app home, such as /mnt/c/Users/<you>/.config/herdr-app
install-mods app_home:
    #!/usr/bin/env bash
    set -euo pipefail
    app_home="$1"
    for mod in mods/*/; do
        # A folder without a mod.json is no mod: mods/types holds the typings.
        if [ ! -f "$mod/mod.json" ]; then continue; fi
        name="$(basename "$mod")"
        mkdir -p "$app_home/mods/$name"
        # Tests stay out of the app home: the app reloads a mod when any file in it changes.
        find "$mod" -maxdepth 1 -type f ! -name '*.test.js' -exec cp {} "$app_home/mods/$name/" \;
    done
    # The panel's label draws the brand's panel mark, and the app draws an image only from a
    # mod's own folder in the app home. The repository keeps the one copy with the brand.
    cp website/pages/assets/brand/panel-mark.svg "$app_home/mods/heelr/panel-mark.svg"

# Load each mod in the Herdr app and check its first frame, which needs the app on this machine
check-mods app="":
    #!/usr/bin/env bash
    set -euo pipefail
    # `herdr-app check` runs a mod's main.js in the app's own engine, which no other check
    # here does. It isn't in `just verify`, because a machine without the app can't run it.
    app="${1:-}"
    if [ -z "$app" ]; then
        app="$(command -v herdr-app || command -v herdr-app.exe || true)"
        # From WSL, the app is the Windows one, under the Windows profile.
        cmd="$(command -v cmd.exe || echo /mnt/c/Windows/System32/cmd.exe)"
        if [ -z "$app" ] && command -v wslpath >/dev/null && [ -x "$cmd" ]; then
            local_data="$(cd /mnt/c && "$cmd" /c 'echo %LOCALAPPDATA%' 2>/dev/null | tr -d '\r' || true)"
            found="$(wslpath "$local_data")/Programs/herdr-app/herdr-app.exe"
            if [ -n "$local_data" ] && [ -x "$found" ]; then app="$found"; fi
        fi
    fi
    if [ -z "$app" ]; then echo "check-mods: no herdr-app found, run: just check-mods <the herdr-app program>" >&2; exit 1; fi
    failed=""
    for mod in mods/*/; do
        if [ ! -f "$mod/mod.json" ]; then continue; fi
        # A Windows program takes a Windows path, also for a folder in WSL.
        case "$app" in *.exe) folder="$(wslpath -w "$mod" 2>/dev/null || echo "$mod")" ;; *) folder="$mod" ;; esac
        if ! "$app" check "$folder"; then failed="$failed $(basename "$mod")"; fi
        # The app writes its typings and an editor's settings beside a mod it checks.
        rm -f "$mod/gpui-kit.d.ts" "$mod/jsconfig.json"
    done
    if [ -n "$failed" ]; then echo "check-mods: failed:$failed" >&2; exit 1; fi

# On Linux, start the Herdr app headless with this branch's mods, and an app home, `hc` session, and state of its own in a folder. `just sample-window <folder> stop` ends it
sample-window folder action="start":
    #!/usr/bin/env bash
    set -euo pipefail
    # Any of these, as a git hook sets, would point the sample's git at the caller's repository.
    git_variables="$(git rev-parse --local-env-vars | tr '\n' ' ')"
    unset $git_variables
    fail() { echo "sample-window: $1" >&2; exit 1; }
    [ "$(uname -s)" = Linux ] || fail "it runs on Linux only, because it needs Weston's headless display"
    [ -n "$1" ] || fail "name a folder"
    folder="$(realpath -m -- "$1")"
    # Each of these breaks a template's command, PATH, or the file ENV names.
    case "$folder" in
        *[\'\\:\$\`$'\n']*) fail "$folder has a ', \\, :, \$, \`, or line break in its path, which breaks the commands of the sample's agents or shells" ;;
    esac
    # The recipe runs what the folder holds, so nobody else may write there.
    private() {
        [ -d "$folder" ] || fail "$folder isn't a folder"
        [ -O "$folder" ] || fail "$folder belongs to another user"
        [ -z "$(find "$folder" -maxdepth 0 -perm /022)" ] || fail "other users can write to $folder, so run chmod go-w on it first"
    }
    new=true
    if [ -e "$folder" ]; then new=false; private; fi
    usual="$(umask)"
    umask 077
    # The name comes from the folder, so no environment file can name the engineer's session.
    session="heelr-sample-$(printf %s "$folder" | sha256sum | cut -c1-12)"
    mark="$folder/.heelr-sample-window"
    made() { [ -f "$mark" ] && [ "$(cat "$mark")" = "$session" ]; }
    # A process number is used again after its process ends, so check whose it is.
    live() {
        local pid environment
        pid="$(cat "$folder/$1.pid" 2>/dev/null)" && kill -0 "$pid" 2>/dev/null || return 1
        if ! environment="$(tr '\0' '\n' 2>/dev/null < "/proc/$pid/environ")"; then
            if kill -0 "$pid" 2>/dev/null; then fail "can't tell whether process $pid is the sample's $1: end it if it is, then delete $folder/$1.pid"; fi
            return 1
        fi
        grep -qx "HC_SESSION=$session" <<< "$environment"
    }
    stop() {
        # setsid made each lead a process group. Weston goes last, and ends its X server.
        for program in herdr-app weston; do
            if live "$program"; then
                group="$(cat "$folder/$program.pid")"
                kill "$group"
                for _ in {1..50}; do kill -0 -- "-$group" 2>/dev/null || break; sleep 0.1; done
                kill -KILL -- "-$group" 2>/dev/null || true
            fi
            rm -f "$folder/$program.pid"
        done
        ( . "$folder/env"; hc server stop )
    }
    case "$2" in
        stop) made || fail "$folder holds no sample window"; stop; exit ;;
        start) ;;
        *) fail "unknown action $2: use start or stop" ;;
    esac
    # A shell that sourced a sample's env has its variables, and its bin first on PATH.
    if [[ "${HC_SESSION:-}" == heelr-sample-* ]]; then
        unset HC_SESSION HERDR_APP_HOME XDG_CONFIG_HOME XDG_STATE_HOME HEELR_CONFIG HEELR_STATE SHELL ENV DISPLAY
    fi
    path=""
    while IFS= read -r -d : dir; do
        if [ -n "$dir" ] && [ ! -e "$dir/../.heelr-sample-window" ]; then path="$path:$dir"; fi
    done <<< "$PATH:"
    PATH="${path#:}"
    for program in weston herdr-app hc; do
        command -v "$program" >/dev/null || fail "$program isn't on PATH, so install it first"
    done
    if [ -e "$folder" ] && ! made && [ -n "$(ls -A "$folder")" ]; then fail "$folder holds something this recipe didn't make"; fi
    for home in "$HOME/.config/herdr-app" "${HERDR_APP_HOME:-}"; do
        if [ -n "$home" ] && [ "$(realpath -m -- "$home")" = "$(realpath -m -- "$folder/app")" ]; then fail "$folder/app is your own app home"; fi
    done
    if live herdr-app || live weston; then fail "it's running already: run just sample-window $1 stop"; fi
    # The path of a socket has at most 107 bytes.
    socket="$folder/app/herdr-app.sock"
    [ "$(printf %s "$socket" | wc -c)" -le 107 ] || fail "$folder is too long a path for the app's socket"
    # What's made outside the folder keeps your usual modes.
    ( umask "$usual"; mkdir -p "$(dirname "$folder")" )
    if "$new"; then
        mkdir "$folder" || fail "$folder was made by something else since this started"
        private
    fi
    ( umask "$usual"; cargo build --workspace --locked )
    mkdir -p "$folder"/{app,bin,config,state}
    echo "$session" > "$mark"
    printf '#!/bin/sh\necho "claude is a stub in a sample window" >&2\nexit 1\n' > "$folder/bin/claude"
    # Replaces your own git settings, which can sign commits with a key the sample doesn't have.
    printf '[user]\n\tname = Ada Example\n\temail = ada@example.com\n[commit]\n\tgpgSign = false\n[tag]\n\tgpgSign = false\n' > "$folder/gitconfig"
    # The app opens a link with xdg-open, which would show it on your desktop.
    printf '#!/bin/sh\nprintf "%%s\\n" "$1" >> %q\n' "$folder/opened" > "$folder/bin/xdg-open"
    chmod +x "$folder/bin/claude" "$folder/bin/xdg-open"
    # install-templates puts hc's folder first on a terminal's PATH, so hc sits beside the stub.
    ln -sf "$(command -v hc)" "$folder/bin/hc"
    [ -e "$folder/app/settings.json" ] || echo '{ "telemetry": false, "sounds": { "enabled": false } }' > "$folder/app/settings.json"
    [ -e "$folder/app/shared.json" ] || echo '{ "frame.welcomed": "finished" }' > "$folder/app/shared.json"
    # Your own shell's start files put ~/.local/bin first on PATH, so a terminal gets /bin/sh.
    # herdr-core drops HEELR_STATE and HEELR_CONFIG, so both are where the XDG folders put them.
    {
        echo "unset $git_variables"
        echo "unset HC_TERMINAL_ID HC_SCOPE HC_TERMINAL_SOCKET HC_SOCKET HEELR_HC REAVR_STATE WAYLAND_DISPLAY DISPLAY"
        printf 'export %s=%q\n' HC_SESSION "$session" HERDR_APP_HOME "$folder/app" \
            XDG_CONFIG_HOME "$folder/config" XDG_STATE_HOME "$folder/state" \
            HEELR_CONFIG "$folder/config/heelr" HEELR_STATE "$folder/state/heelr" \
            GIT_CONFIG_GLOBAL "$folder/gitconfig" \
            POWERLEVEL9K_DISABLE_CONFIGURATION_WIZARD true SHELL /bin/sh ENV "$folder/shell"
        # `heelr pr` then reads a pull request from this folder, and never from GitHub.
        printf 'export REAVR_FAKE=%q\n' "$folder/github"
        printf 'export PATH=%q:%q:"$PATH"\n' "$(pwd)/target/debug" "$folder/bin"
    } > "$folder/env"
    just install-mods "$folder/app"
    . "$folder/env"
    trap 'stop; echo "sample-window: it did not start, and $folder/log and weston.log say why" >&2' EXIT
    # The app would start a core with a cut-down environment, so start it from this one first.
    hc server start
    just install-templates
    rm -f "$folder/weston.log"
    setsid weston --backend=headless --xwayland --socket="$session" --idle-time=0 --width=1600 --height=1000 \
        --log="$folder/weston.log" > "$folder/log" 2>&1 < /dev/null &
    echo $! > "$folder/weston.pid"
    # Weston picks the X display's number, and names it in its log.
    for _ in {1..50}; do
        display="$(sed -n 's/.*xserver listening on display \(:[0-9]*\).*/\1/p' "$folder/weston.log" 2>/dev/null || true)"
        if [ -n "$display" ]; then break; fi
        sleep 0.1
    done
    [ -n "$display" ] || exit 1
    printf 'export DISPLAY=%s\nunset WAYLAND_DISPLAY\n' "$display" | tee "$folder/shell" >> "$folder/env"
    . "$folder/env"
    setsid herdr-app >> "$folder/log" 2>&1 < /dev/null &
    echo $! > "$folder/herdr-app.pid"
    for _ in {1..100}; do
        if herdr-app status >/dev/null 2>&1; then
            trap - EXIT
            echo "sample-window: started. In bash or zsh, run: . $(printf %q "$folder/env")"
            exit
        fi
        sleep 0.2
    done
    exit 1

# Run every check: `just check`, the dependency checks, the Rust lint, and the tests
verify: check audit deny clippy test

# Run heelr-fake-agent's tests, whose crate holds the one `unsafe` block, against a `std` with debug assertions, with cargo-careful, which `just install-rust-tools` installs
careful:
    rustup toolchain install {{ careful_nightly }} --profile minimal --component rust-src
    cargo +{{ careful_nightly }} careful test -p heelr-fake-agent --locked

# From WSL, lint the CLI for Windows and run its tests on the `hc` machine `machine`
verify-windows machine="windows":
    #!/usr/bin/env bash
    set -euo pipefail
    machine="$1"
    CARGO_BUILD_WARNINGS=deny cargo clippy --workspace --all-targets --locked --target x86_64-pc-windows-msvc
    # The tests build with mingw-w64 here, then run as Windows processes on the machine.
    tests="$(cargo test --workspace --locked --no-run --target x86_64-pc-windows-gnu \
        --message-format=json-render-diagnostics |
        node -e 'for (const line of require("fs").readFileSync(0, "utf8").split("\n")) {
            const m = line && JSON.parse(line);
            if (m && m.reason === "compiler-artifact" && m.profile.test && m.executable) {
                console.log(m.executable + "\t" + require("path").dirname(m.manifest_path));
            }
        }')"
    if [ -z "$tests" ]; then echo "verify-windows: cargo built no test programs" >&2; exit 1; fi
    temp="$(hc exec --on "$machine" "echo %TEMP%" | tr -d '\r')"
    if [[ ! "$temp" =~ ^[A-Za-z]:\\ ]]; then echo "verify-windows: $machine gave no TEMP folder: $temp" >&2; exit 1; fi
    win_dir="$temp\heelr-verify-windows"
    wsl_dir="$(wslpath -u "$win_dir")"
    rm -rf "$wsl_dir" && mkdir -p "$wsl_dir"
    trap 'rm -rf "$wsl_dir"' EXIT
    while IFS=$'\t' read -r test crate_dir; do
        cp "$test" "$wsl_dir/"
        echo "Running $(basename "$test") on $machine"
        # Cargo tells a test program its crate's folder, where the tests find the folders
        # Heelr ships. The folder here is in WSL, so give it as Windows sees it.
        # `hc exec` ends a program after 60 seconds unless it's told otherwise, and the
        # tests that make a git repository take longer than that on Windows.
        hc exec --on "$machine" --timeout 600 --env "CARGO_MANIFEST_DIR=$(wslpath -w "$crate_dir")" \
            "\"$win_dir\\$(basename "$test")\"" < /dev/null
    done <<< "$tests"
