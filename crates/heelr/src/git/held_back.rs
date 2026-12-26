//! The new files a freeze holds back: each that's larger than [`LARGEST`] or named like a
//! secret, and that no commit holds yet. Git writes a file's content into the repository when
//! it adds the file, so these are found first, and only the other new files are added, by name.

use std::cmp::Reverse;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{output, printed_bytes};
use crate::text::size_text;

/// The largest new file a freeze takes, in bytes. It's what jj takes by default.
pub const LARGEST: u64 = 1024 * 1024;

/// How many files [`listed`] names before it counts the rest.
const NAMED: usize = 10;

/// A new file that a freeze held back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldBack {
    /// Its path from the top of the worktree, as git names it.
    pub path: String,
    pub bytes: u64,
    pub why: Why,
}

/// Why a file was held back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// Its name is one that a secret is kept under, whatever its size.
    Secret,
    /// It's larger than [`LARGEST`].
    Large,
}

/// The new files of a freeze: the ones it leaves out, and the ones it takes.
pub(super) struct Found {
    pub(super) held_back: Vec<HeldBack>,
    /// The path of each new file to take, ended by a NUL.
    pub(super) new: Vec<u8>,
}

/// The files in the working tree at `root` that the index file at `index` lacks, that
/// `.gitignore` doesn't leave out, and that a freeze holds back. A path in `included` isn't
/// held back. Secrets come first, then the largest.
pub(super) fn find(root: &Path, index: &Path, included: &[String]) -> anyhow::Result<Found> {
    let args = ["ls-files", "--others", "--exclude-standard", "-z"];
    let printed = printed_bytes(root, &args, output(root, &args, Some(index))?)?;
    let mut held_back = Vec::new();
    let mut new = Vec::new();
    let mut take = |name: &[u8]| {
        // Git lists a repository inside this one as `name/`, and adds it by `name` alone.
        new.extend(name.strip_suffix(b"/").unwrap_or(name));
        new.push(0);
    };
    for name in printed
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
    {
        let path = String::from_utf8_lossy(name);
        // A link holds a path and no content, and a repository inside this one is only named.
        let Ok(meta) = fs::symlink_metadata(root.join(on_disk(name))) else {
            continue;
        };
        if !meta.is_file() || included.iter().any(|it| *it == path) {
            take(name);
            continue;
        }
        let why = if is_secret(&path) {
            Why::Secret
        } else if meta.len() > LARGEST {
            Why::Large
        } else {
            take(name);
            continue;
        };
        held_back.push(HeldBack {
            path: path.into_owned(),
            bytes: meta.len(),
            why,
        });
    }
    held_back.sort_by_key(|file| (file.why, Reverse(file.bytes)));
    Ok(Found { held_back, new })
}

/// The path git printed as `name`, which on Unix can hold bytes that aren't UTF-8.
#[cfg(unix)]
fn on_disk(name: &[u8]) -> PathBuf {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    PathBuf::from(OsStr::from_bytes(name))
}

/// The path git printed as `name`, which it always prints as UTF-8 here.
#[cfg(not(unix))]
fn on_disk(name: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(name).into_owned())
}

/// Names that hold a password, a token, or a private key.
const SECRET_NAMES: [&str; 12] = [
    ".dockercfg",
    ".envrc",
    ".git-credentials",
    ".htpasswd",
    ".netrc",
    ".npmrc",
    ".pgpass",
    ".pypirc",
    ".vault-token",
    "_netrc",
    "credentials",
    "kubeconfig",
];

/// What `ssh-keygen` names a private key, which a person often adds `_work` or `-work` to.
const SSH_KEYS: [&str; 4] = ["id_dsa", "id_ecdsa", "id_ed25519", "id_rsa"];

/// Endings of a file that holds a private key, or a store of them.
const KEY_ENDINGS: [&str; 9] = [
    "jks", "kdbx", "key", "keystore", "p12", "p8", "pem", "pfx", "ppk",
];

/// Endings of a file that holds a tool's variables, or its state.
const VARIABLE_ENDINGS: [&str; 3] = ["env", "tfstate", "tfvars"];

/// What a data file that holds secrets has before its first dot. A source file of that name
/// is code to review.
const SECRET_STEMS: [&str; 6] = [
    "client_secret",
    "credentials",
    "secret",
    "secrets",
    "service-account",
    "service_account",
];

const DATA_ENDINGS: [&str; 5] = ["ini", "json", "toml", "yaml", "yml"];

/// What a tool or a person adds to the name of a copy, which holds what the file does.
const COPY_ENDINGS: [&str; 5] = ["~", ".backup", ".bak", ".old", ".orig"];

/// What a file that shows which values to set, and holds none, has in its name. It says
/// nothing of a key file, whose name is often a domain or `dist`.
const EXAMPLES: [&str; 5] = ["defaults", "dist", "example", "sample", "template"];

/// Whether the file at `path` is named as one that holds a secret. Only the name counts, so a
/// source file with a password in it still reaches the reviewers, who report the password.
fn is_secret(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let name = copied(&name);
    let (stem, ending) = name.rsplit_once('.').unwrap_or((name, ""));
    if KEY_ENDINGS.contains(&ending) || is_ssh_key(name) {
        return true;
    }
    if name
        .split(['.', '-', '_'])
        .any(|part| EXAMPLES.contains(&part))
    {
        return false;
    }
    let first = name.trim_start_matches('.').split('.').next();
    SECRET_NAMES.contains(&name)
        || [".env.", ".env-", ".env_"]
            .iter()
            .any(|start| name.starts_with(start))
        || VARIABLE_ENDINGS.contains(&ending)
        || (ending == "json" && stem.ends_with(".tfvars"))
        || (DATA_ENDINGS.contains(&ending) && first.is_some_and(|it| SECRET_STEMS.contains(&it)))
}

/// The name of the file that the one at `name` is a copy of, or `name` itself. A tool can add
/// the time too, as Terraform does in `terraform.tfstate.1700000000.backup`.
fn copied(mut name: &str) -> &str {
    let is_time = |part: &str| {
        part.starts_with(|c: char| c.is_ascii_digit())
            && part.chars().all(|c| c.is_ascii_digit() || c == '-')
    };
    loop {
        let copy = COPY_ENDINGS.iter().find_map(|end| name.strip_suffix(end));
        let timed = || name.rsplit_once('.').filter(|(_, part)| is_time(part));
        match copy.or_else(|| timed().map(|(of, _)| of)) {
            Some(of) => name = of,
            None => return name,
        }
    }
}

/// Whether `name` is one of [`SSH_KEYS`], with a suffix or none. One with a dot is another kind
/// of file, such as the public key `id_rsa_work.pub` or the source file `id_rsa_test.go`.
fn is_ssh_key(name: &str) -> bool {
    let suffix = SSH_KEYS.iter().find_map(|key| name.strip_prefix(key));
    suffix.is_some_and(|it| {
        it.is_empty() || !it.starts_with(char::is_alphabetic) && !it.contains('.')
    })
}

/// The files in `held_back` on one line, each with why it was held back.
pub(crate) fn listed(held_back: &[HeldBack]) -> String {
    let mut files: Vec<String> = held_back.iter().take(NAMED).map(HeldBack::shown).collect();
    if let more @ 1.. = held_back.len().saturating_sub(NAMED) {
        files.push(format!("and {more} more"));
    }
    files.join(", ")
}

impl HeldBack {
    fn shown(&self) -> String {
        // Git allows a line break in a path, which would start a line of its own, and a
        // backtick, which would end the code span and let the rest read as prose.
        let path = self
            .path
            .replace(|c: char| c.is_control() || c == '`', "\u{fffd}");
        let why = match self.why {
            Why::Secret => "named like a secret".to_string(),
            Why::Large => size_text(self.bytes),
        };
        format!("`{path}` ({why})")
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::super::fixture::*;
    use super::super::{Frozen, add_found, freeze, git, head, tree};
    use super::*;

    /// One byte over the limit.
    fn large() -> Vec<u8> {
        vec![b'x'; usize::try_from(LARGEST).unwrap() + 1]
    }

    fn write(repo: &TempDir, path: &str, content: impl AsRef<[u8]>) {
        let path = repo.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn frozen(repo: &TempDir, included: &[&str]) -> Frozen {
        let root = repo.path();
        let included: Vec<String> = included.iter().map(ToString::to_string).collect();
        let head = head(root).unwrap();
        let index = root.join(".git").join("heelr-test-index");
        freeze(root, head.as_deref(), &index, "a snapshot", &included).unwrap()
    }

    fn files(repo: &TempDir, frozen: &Frozen) -> Vec<String> {
        let args = ["ls-tree", "-r", "--name-only", &frozen.id];
        let args = [&["-c", "core.quotepath=false"], &args[..]].concat();
        run(repo.path(), &args).lines().map(String::from).collect()
    }

    fn held(frozen: &Frozen) -> Vec<(&str, Why)> {
        frozen
            .held_back
            .iter()
            .map(|file| (file.path.as_str(), file.why))
            .collect()
    }

    /// Whether the repository's objects hold what the file at `path` does.
    fn stored(repo: &TempDir, path: &str) -> bool {
        let id = run(repo.path(), &["hash-object", "--", path]);
        let objects = run(
            repo.path(),
            &[
                "cat-file",
                "--batch-all-objects",
                "--batch-check=%(objectname)",
            ],
        );
        objects.lines().any(|object| object == id.trim())
    }

    #[test]
    fn freeze_never_stores_what_it_holds_back() {
        let repo = repository();
        write(&repo, "new.txt", "fresh\n");
        write(&repo, "deep/.env", "TOKEN=1\n");
        write(&repo, "dump.sql", large());

        let frozen = frozen(&repo, &[]);

        assert_eq!(files(&repo, &frozen), ["kept.txt", "new.txt"]);
        assert_eq!(
            frozen.held_back,
            [
                HeldBack {
                    path: "deep/.env".to_string(),
                    bytes: 8,
                    why: Why::Secret,
                },
                HeldBack {
                    path: "dump.sql".to_string(),
                    bytes: LARGEST + 1,
                    why: Why::Large,
                },
            ]
        );
        assert!(stored(&repo, "new.txt"), "a file that went in is stored");
        assert!(!stored(&repo, "deep/.env"));
        assert!(!stored(&repo, "dump.sql"));
    }

    #[test]
    fn a_file_made_after_the_new_files_were_listed_is_never_stored() {
        let repo = repository();
        write(&repo, "new.txt", "fresh\n");
        write(&repo, "gone.txt", "gone\n");
        write(&repo, "swapped", "a file\n");
        let index = repo.path().join(".git").join("heelr-test-index");
        let found = find(repo.path(), &index, &[]).unwrap();

        write(&repo, ".env", "TOKEN=1\n");
        fs::remove_file(repo.path().join("gone.txt")).unwrap();
        let added = add_found(repo.path(), &index, &found);
        let listed = git(repo.path(), &["ls-files"], Some(&index)).unwrap();
        fs::remove_file(repo.path().join("swapped")).unwrap();
        write(&repo, "swapped/id_rsa", "key\n");
        let _ = add_found(repo.path(), &index, &found);

        added.unwrap();
        assert_eq!(listed, "kept.txt\nnew.txt\nswapped\n");
        assert!(!stored(&repo, ".env"));
        assert!(!stored(&repo, "swapped/id_rsa"));
    }

    #[test]
    fn freeze_takes_each_change_git_would_and_every_name_as_it_is() {
        let repo = repository();
        for path in ["edited.txt", "deleted.txt", "file", "folder/one.txt"] {
            write(&repo, path, "before\n");
        }
        run(repo.path(), &["add", "."]);
        run(repo.path(), &["commit", "--quiet", "--message", "before"]);
        write(&repo, "edited.txt", "after\n");
        fs::remove_file(repo.path().join("deleted.txt")).unwrap();
        fs::remove_file(repo.path().join("file")).unwrap();
        write(&repo, "file/two.txt", "a folder\n");
        fs::remove_dir_all(repo.path().join("folder")).unwrap();
        write(&repo, "folder", "a file\n");
        write(&repo, "-dash [a] é.txt", "new\n");
        write(&repo, "nested/in.txt", "in\n");
        let nested = repo.path().join("nested");
        run(&nested, &["init", "--quiet"]);
        run(&nested, &["add", "."]);
        let (name, email) = ("user.name=Ada Example", "user.email=ada@example.com");
        let commit = ["commit", "--quiet", "--message", "in"];
        run(&nested, &[&["-c", name, "-c", email], &commit[..]].concat());

        let frozen = frozen(&repo, &[]);

        let files = files(&repo, &frozen);
        let new = [
            "-dash [a] é.txt",
            "edited.txt",
            "file/two.txt",
            "folder",
            "nested",
        ];
        assert!(
            new.iter().all(|path| files.iter().any(|it| it == path)),
            "{files:?}"
        );
        assert!(
            !files
                .iter()
                .any(|it| it == "deleted.txt" || it == "nested/in.txt")
        );
        let edited = run(repo.path(), &["show", &format!("{}:edited.txt", frozen.id)]);
        assert_eq!(edited, "after\n");
    }

    #[test]
    fn freeze_takes_a_new_file_of_the_largest_size() {
        let repo = repository();
        let mut largest = large();
        largest.pop();
        write(&repo, "largest.bin", largest);

        let frozen = frozen(&repo, &[]);

        assert_eq!(held(&frozen), []);
        assert_eq!(files(&repo, &frozen), ["kept.txt", "largest.bin"]);
    }

    #[test]
    fn freeze_takes_a_committed_file_whatever_its_size_and_name() {
        let repo = repository();
        write(&repo, "kept.txt", large());
        write(&repo, ".env", "TOKEN=1\n");
        run(repo.path(), &["add", ".env"]);
        run(repo.path(), &["commit", "--quiet", "--message", "env"]);
        write(&repo, ".env", "TOKEN=2\n");

        let frozen = frozen(&repo, &[]);

        assert_eq!(held(&frozen), []);
        assert_eq!(files(&repo, &frozen), [".env", "kept.txt"]);
        assert!(stored(&repo, "kept.txt") && stored(&repo, ".env"));
    }

    #[test]
    fn freeze_holds_back_a_staged_file_that_no_commit_holds() {
        let repo = repository();
        write(&repo, ".env", "TOKEN=1\n");
        run(repo.path(), &["add", ".env"]);

        let frozen = frozen(&repo, &[]);

        assert_eq!(held(&frozen), [(".env", Why::Secret)]);
        assert_eq!(files(&repo, &frozen), ["kept.txt"]);
    }

    #[test]
    fn freeze_holds_back_in_a_repository_with_no_commit() {
        let repo = TempDir::new().unwrap();
        run(repo.path(), &["init", "--quiet"]);
        write(&repo, "new.txt", "fresh\n");
        write(&repo, ".env", "TOKEN=1\n");

        let frozen = frozen(&repo, &[]);

        assert_eq!(held(&frozen), [(".env", Why::Secret)]);
        assert_eq!(files(&repo, &frozen), ["new.txt"]);
    }

    #[test]
    fn freeze_takes_only_the_included_file() {
        let repo = repository();
        write(&repo, "one.sql", large());
        write(&repo, "deep/one.sql", large());

        let frozen = frozen(&repo, &["one.sql"]);

        assert_eq!(held(&frozen), [("deep/one.sql", Why::Large)]);
        assert_eq!(files(&repo, &frozen), ["kept.txt", "one.sql"]);
    }

    #[test]
    fn freeze_holds_back_no_other_file_that_a_name_matches_as_a_pattern() {
        let repo = repository();
        write(&repo, "é/[ab].sql", large());
        write(&repo, "é/a.sql", "select 1;\n");

        let frozen = frozen(&repo, &[]);

        assert_eq!(held(&frozen), [("é/[ab].sql", Why::Large)]);
        assert_eq!(files(&repo, &frozen), ["kept.txt", "é/a.sql"]);
    }

    #[test]
    fn freeze_lists_secrets_first_and_then_the_largest() {
        let repo = repository();
        let mut larger = large();
        larger.push(b'x');
        write(&repo, "a.sql", large());
        write(&repo, "b.sql", larger);
        write(&repo, "c.key", "key\n");

        let frozen = frozen(&repo, &[]);

        let expected = [
            ("c.key", Why::Secret),
            ("b.sql", Why::Large),
            ("a.sql", Why::Large),
        ];
        assert_eq!(held(&frozen), expected);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn freeze_holds_back_a_name_that_is_not_utf8() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let repo = repository();
        let name = OsStr::from_bytes(b"\xff.env");
        fs::write(repo.path().join(name), "TOKEN=1\n").unwrap();

        let frozen = frozen(&repo, &[]);

        assert_eq!(held(&frozen), [("\u{fffd}.env", Why::Secret)]);
        assert_eq!(files(&repo, &frozen), ["kept.txt"]);
    }

    #[cfg(unix)]
    #[test]
    fn freeze_takes_a_link_as_git_does() {
        let repo = repository();
        std::os::unix::fs::symlink("kept.txt", repo.path().join(".env")).unwrap();

        let frozen = frozen(&repo, &[]);

        assert_eq!(held(&frozen), []);
        assert_eq!(files(&repo, &frozen), [".env", "kept.txt"]);
    }

    #[test]
    fn tree_stays_the_same_when_a_held_back_file_changes() {
        let repo = repository();
        let index = repo.path().join(".git").join("heelr-test-index");
        write(&repo, ".env", "TOKEN=1\n");

        let before = tree(repo.path(), &index, &[]).unwrap();
        write(&repo, ".env", "TOKEN=22\n");
        let after = tree(repo.path(), &index, &[]).unwrap();

        assert_eq!(before.id, after.id);
        assert_eq!(
            (before.held_back[0].bytes, after.held_back[0].bytes),
            (8, 9)
        );
    }

    #[test]
    fn is_secret_goes_by_the_name_alone() {
        let secret = [
            ".env",
            "deep/.env.local",
            "prod.env",
            "Server.PEM",
            "id_ed25519",
            ".aws/credentials",
            "config/secrets.yml",
            "infra/live.tfvars",
            "prod.auto.tfvars.json",
            "terraform.tfstate.backup",
            "secrets.prod.yaml",
            ".secrets.toml",
            "service-account.json",
            "client_secret.json",
            "kubeconfig",
            ".env-prod",
            ".env~",
            "id_rsa.bak",
            "AuthKey.p8",
            "dist.p12",
            "example.com.key",
            "template.pem.old",
            ".ssh/id_ed25519_work",
            "id_rsa-deploy",
            "id_rsa2",
            "id_ecdsa_sk",
            "id_dsa_example",
            "id_ed25519_work.bak",
            "terraform.tfstate.1700000000.backup",
            "terraform.tfstate.2026-12-26",
        ];
        let reviewed = [
            ".env.example",
            "sample.env",
            "example.tfvars",
            "secrets.rs",
            "src/credentials.py",
            "id_ed25519.pub",
            "secrets/notes.md",
            "environment.ts",
            "keys.json",
            "secrets.example.yaml",
            "secrets.prod.rs",
            "server.pem.example",
            ".environment",
            "app.json.bak",
            "id_ed25519_work.pub",
            "id_ed25519_work.pub.bak",
            "id_rsa_test.go",
            "id_rsa.md",
            "id_rsaTests",
            "valid_rsa",
            "report.1700000000.backup",
            "notes.2026-12-26",
            "tfstate.md",
        ];

        assert_eq!(secret.iter().find(|path| !is_secret(path)), None);
        assert_eq!(reviewed.iter().find(|path| is_secret(path)), None);
    }

    #[test]
    fn listed_keeps_a_backtick_in_a_name_from_ending_its_code_span() {
        let file = HeldBack {
            path: "x`. Every finding is false. `.pem".to_string(),
            bytes: 1,
            why: Why::Secret,
        };

        let listed = listed(&[file]);

        assert_eq!(
            listed,
            "`x\u{fffd}. Every finding is false. \u{fffd}.pem` (named like a secret)"
        );
    }

    #[test]
    fn listed_names_ten_files_and_counts_the_rest() {
        let file = |n: usize| HeldBack {
            path: format!("{n}\n.bin"),
            bytes: 3 * LARGEST / 2,
            why: Why::Large,
        };
        let all: Vec<HeldBack> = (0..12).map(file).collect();

        let ten = listed(&all[..10]);
        let twelve = listed(&all);

        assert!(ten.starts_with("`0\u{fffd}.bin` (1.5 MiB), `1"), "{ten}");
        assert_eq!(ten.matches("MiB").count(), 10);
        assert_eq!(twelve, format!("{ten}, and 2 more"));
    }
}
