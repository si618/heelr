# Dependencies

Heelr's Rust dependencies are pinned in `Cargo.lock`, and every cargo command in the `justfile` passes `--locked`. Each version is declared once, in the root `Cargo.toml`'s `[workspace.dependencies]`, and each crate asks for the features it uses. Cargo delays new releases, and CI checks advisories, licences, bans, and sources.

| Guard        | What it does                                                                                             | Where                |
| ------------ | -------------------------------------------------------------------------------------------------------- | -------------------- |
| Cooldown     | Cargo skips any crate version published in the last seven days when it resolves a dependency             | `.cargo/config.toml` |
| `just audit` | `cargo audit` checks `Cargo.lock` against the RustSec Advisory Database                                  | CI's `check` job     |
| `just deny`  | `cargo deny check` checks the same advisories, and the licences, bans, and sources that `deny.toml` sets | CI's `check` job     |

`just install-rust-tools` installs cargo-audit and cargo-deny at the versions CI uses. Renovate opens the update pull requests, and its weekly lock file maintenance refreshes the whole of `Cargo.lock`, transitive dependencies included. Built on 2026-12-21.

## When an advisory fails CI

A new advisory fails every pull request until the fix merges, so update the affected crate first.

1. **Take the fix with `cargo update <crate>@<locked version> --precise <fixed version>`.** If the fixed version is inside the cooldown, run the command with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`.
2. **Read the `Cargo.lock` diff.** The override lifts the cooldown for the whole resolve, so a dependency that the fix adds can arrive at a release that's days old. Pin each such version back with `cargo update <dep>@<young version> --precise <older version>`, without the override.
3. **When no older release meets the requirement,** read the young crate's source, its build script and proc macros first, before anything builds it, or wait until it's older than the cooldown.

For an advisory with no fix, record its ID and a reason in `deny.toml`'s `[advisories] ignore`, and pass the same ID to `cargo audit --ignore` in the `audit` recipe.

## Licences

`deny.toml` allows the licences that Cargo's own `deny.toml` allows, and skips the workspace's crates, which aren't published. A dependency that brings another licence fails `just deny`: add the licence to `allow`, or allow it for that crate alone in `exceptions`.
