//! A link to a GitHub pull request, and the repository a git remote's address names.

use std::str::FromStr;

use crate::Error;
use crate::error::Repr;

/// The pull request a link names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    owner: String,
    repository: String,
    number: u32,
}

/// Whether GitHub allows `name` for a repository, such as `.github`. It can't be an option, a
/// path of more than one part, a folder, or its parent.
fn is_name(name: &str) -> bool {
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    !matches!(name, "" | "." | "..") && !name.starts_with('-') && name.chars().all(allowed)
}

impl FromStr for Link {
    type Err = Error;

    /// Reads a pull request's page, or a page under it such as `/files`.
    fn from_str(text: &str) -> Result<Self, Error> {
        let path = text.trim().strip_prefix("https://github.com/");
        let path = path.ok_or(Repr::Link)?;
        let mut parts = path.split(['?', '#']).next().unwrap_or_default().split('/');
        let (Some(owner), Some(repository), Some("pull"), Some(number)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(Repr::Link.into());
        };
        let digits = number.bytes().all(|byte| byte.is_ascii_digit());
        let is_owner = is_name(owner) && !owner.starts_with('.');
        match number.parse() {
            Ok(number) if digits && number > 0 && is_owner && is_name(repository) => Ok(Self {
                owner: owner.to_string(),
                repository: repository.to_string(),
                number,
            }),
            _ => Err(Repr::Link.into()),
        }
    }
}

impl Link {
    /// The pull request's number.
    #[must_use]
    pub const fn number(&self) -> u32 {
        self.number
    }

    /// The repository, as `owner/repository`.
    #[must_use]
    pub fn repository(&self) -> String {
        format!("{}/{}", self.owner, self.repository)
    }

    /// The owner and the repository, for a path to join each of.
    pub(crate) fn parts(&self) -> (&str, &str) {
        (&self.owner, &self.repository)
    }

    /// The pull request's page.
    #[must_use]
    pub fn url(&self) -> String {
        format!(
            "https://github.com/{}/pull/{}",
            self.repository(),
            self.number
        )
    }

    /// Whether `url` is this pull request's page, in any letter case, as GitHub reads one.
    #[must_use]
    pub fn is_page(&self, url: &str) -> bool {
        self.url().eq_ignore_ascii_case(url)
    }

    /// This link with `repository` as GitHub writes it, when it differs in letter case alone.
    pub(crate) fn written_as(&self, repository: &str) -> Self {
        let written = format!("https://github.com/{repository}/pull/{}", self.number);
        let written = written.parse().ok().filter(|_| self.is_page(&written));
        written.unwrap_or_else(|| self.clone())
    }

    /// Whether `remote`, a git remote's address, is this repository on GitHub, whose names
    /// ignore case.
    #[must_use]
    pub fn is_at(&self, remote: &str) -> bool {
        let rest = remote
            .split_once("://")
            .map_or(remote, |(_scheme, rest)| rest);
        let rest = rest.split_once('@').map_or(rest, |(_user, rest)| rest);
        let path = ["github.com/", "github.com:22/", "github.com:"]
            .iter()
            .find_map(|host| rest.strip_prefix(host));
        path.is_some_and(|path| {
            let path = path.trim_matches('/');
            let path = path.strip_suffix(".git").unwrap_or(path);
            path.eq_ignore_ascii_case(&self.repository())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_reads_a_pull_requests_page_and_the_pages_under_it() {
        for text in [
            "https://github.com/contoso/site/pull/12",
            " https://github.com/contoso/site/pull/12/files?w=1#diff-1\n",
        ] {
            let link: Link = text.parse().unwrap();

            assert_eq!(link.repository(), "contoso/site");
            assert_eq!(link.url(), "https://github.com/contoso/site/pull/12");
        }
    }

    #[test]
    fn link_refuses_what_names_no_pull_request() {
        for text in [
            "",
            "contoso/site#12",
            "http://github.com/contoso/site/pull/12",
            "https://github.com.example.com/contoso/site/pull/12",
            "https://github.com/contoso/site/issues/12",
            "https://github.com/contoso/site/pull/",
            "https://github.com/contoso/site/pull/0",
            "https://github.com/contoso/site/pull/+1",
            "https://github.com/../site/pull/1",
            "https://github.com/.contoso/site/pull/1",
            "https://github.com/contoso/./pull/1",
            "https://github.com/contoso/../pull/1",
            "https://github.com/contoso/-site/pull/1",
            "https://github.com/--upload-pack=x/site/pull/1",
            "https://github.com/contoso/si;te/pull/1",
        ] {
            assert!(text.parse::<Link>().is_err(), "{text}");
        }
    }

    #[test]
    fn link_reads_a_repository_whose_name_starts_with_a_dot() {
        let link: Link = "https://github.com/contoso/.github/pull/1".parse().unwrap();

        assert_eq!(link.repository(), "contoso/.github");
        assert!(link.is_at("git@github.com:contoso/.github.git"));
    }

    #[test]
    fn is_at_finds_the_repository_in_each_form_of_a_remotes_address() {
        let link: Link = "https://github.com/contoso/site/pull/1".parse().unwrap();

        for remote in [
            "https://github.com/Contoso/Site.git",
            "https://ada@github.com/contoso/site",
            "git@github.com:contoso/site.git",
            "ssh://git@github.com/contoso/site.git",
        ] {
            assert!(link.is_at(remote), "{remote}");
        }
        for remote in [
            "https://github.com/fabrikam/site.git",
            "https://example.com/contoso/site.git",
            "https://example.com/github.com/contoso/site.git",
        ] {
            assert!(!link.is_at(remote), "{remote}");
        }
    }
}
