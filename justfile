# Every local and CI entry point. CI calls these recipes, never npm or uv directly, so a
# step runs the same way on every machine. Run `just` to list them.

set shell := ["bash", "-euo", "pipefail", "-c"]

# Recipes read their arguments as "$1" and "$@", never as {{ }}, which would paste a
# caller's input into the script as code.
set positional-arguments

# A comment inside a recipe is a note for the reader, so don't echo it or pass it to the shell.
set ignore-comments

# The Node tools that package-lock.json pins, so a recipe never reaches for npx.
export PATH := justfile_directory() / "node_modules/.bin:" + env("PATH")

# The site's Python environment, website/.venv, which also holds the Python-packaged tools.
export UV_PROJECT := justfile_directory() / "website"

# What Prettier formats.
prettier_files := '"**/*.{md,json,jsonc,yml,yaml,css,js,mjs}"'

# List the recipes
default:
    @just --list

# Install the Node and Python tools at the versions package-lock.json and uv.lock pin
install: install-node install-python

# Install the Node tools at the versions package-lock.json pins
install-node:
    npm ci

# Install the site's Python environment and its Python tools at the versions uv.lock pins
install-python:
    uv sync --locked

# Format every file
format:
    prettier --prose-wrap preserve --write {{ prettier_files }}
    uv run taplo fmt
    # Placeholder: turn on with the first Python file, and add ruff to website/pyproject.toml.
    # uv run ruff format

# Run every check CI runs on a pull request, except the link check and the site build
check: format-check lint typecheck spell

# Check that the formatters leave every file unchanged
format-check:
    prettier --prose-wrap preserve --check {{ prettier_files }}
    uv run taplo fmt --check
    # Placeholder: turn on with the first Python file, and add ruff to website/pyproject.toml.
    # uv run ruff format --check

# Lint Markdown and the workflows
lint:
    markdownlint-cli2
    uv run actionlint
    uv run zizmor .github/workflows
    # Placeholder: turn on with the site's first stylesheet. Add stylelint and
    # stylelint-config-recommended to package.json, and a .stylelintrc.json that extends it.
    # stylelint "website/pages/**/*.css"
    # Placeholder: turn on with the site's first script. Add eslint, @eslint/js, and globals
    # to package.json, and an eslint.config.mjs for website/pages/javascripts/.
    # eslint
    # Placeholder: turn on with the first Python file, and add ruff to website/pyproject.toml.
    # uv run ruff check

# Check types. A placeholder until there's Python to check
typecheck:
    # Placeholder: turn on with the first Python file. Add pyright to package.json, and a
    # [tool.pyright] table to website/pyproject.toml.
    # uv sync --quiet && pyright
    @echo "typecheck: nothing to check yet"

# Check spelling with cspell
spell:
    cspell lint --no-progress --dot "**/*.{md,txt,yml,yaml,json,jsonc,toml,css,js,mjs,html}" justfile

# CI installs lychee 0.24.2: install the same with `cargo install lychee@0.24.2 --locked`.
# Check links with lychee, a Rust binary that neither npm nor uv installs
links:
    lychee --config lychee.toml --no-progress --cache --max-cache-age 1d .

# Build website/build/public/, failing on any broken link or anchor
site-build:
    uv run zensical build --strict -f website/zensical.toml

# Serve the site locally, rebuilding on each change
site-serve:
    uv run zensical serve -f website/zensical.toml

# Delete the built site and Zensical's page cache
site-clean:
    rm -rf website/build website/.cache
