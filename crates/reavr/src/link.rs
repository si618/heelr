//! A GitHub pull request as it's linked to or typed, and the repository a remote's address names.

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
    /// Reads what a person types: a link, `owner/repository#271`, or, in `here`, the repository
    /// they're in, `repository#271` of the same owner, `#271`, or `271`.
    ///
    /// # Errors
    ///
    /// The error's [`kind`](Error::kind) is `Repository` for a form that needs `here` when it's
    /// `None`, and `Link` for text that's none of the forms.
    pub fn read(text: &str, here: Option<&str>) -> Result<Self, Error> {
        let text = text.trim();
        if text.starts_with("https://") {
            return text.parse();
        }
        let (named, digits) = text.split_once('#').unwrap_or(("", text));
        // With no `here`, a stand-in lets the rest be checked first.
        let here_or_any = here.unwrap_or("owner/repository");
        let repository = match here_or_any.split_once('/') {
            _ if named.contains('/') => named.to_string(),
            Some((owner, _)) if !named.is_empty() => format!("{owner}/{named}"),
            _ => here_or_any.to_string(),
        };
        let is_number = digits.bytes().all(|byte| byte.is_ascii_digit());
        if !is_number || repository.matches('/').count() != 1 {
            return Err(Repr::Link.into());
        }
        let link: Self = format!("https://github.com/{repository}/pull/{digits}").parse()?;
        if here.is_none() && !named.contains('/') {
            let name = if named.is_empty() {
                "<repository>"
            } else {
                named
            };
            return Err(Repr::Repository(format!("<owner>/{name}#{}", link.number)).into());
        }
        Ok(link)
    }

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

    /// The repository that `remote`, a git remote's address, names on GitHub. It's its owner and
    /// its name alone, because an address can hold a password.
    #[must_use]
    pub fn repository_at(remote: &str) -> Option<String> {
        let (scheme, rest) = remote.split_once("://").unwrap_or(("", remote));
        let rest = rest.split_once('@').map_or(rest, |(_user, rest)| rest);
        let web = format!("github.com:{}/", if scheme == "https" { 443 } else { 22 });
        // The last is GitHub's own address for SSH over the HTTPS port, and takes that port alone.
        let hosts = ["github.com/", &web, "github.com:", "ssh.github.com:443/"];
        let path = hosts.iter().find_map(|host| rest.strip_prefix(host))?;
        let path = path.trim_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let link: Self = format!("https://github.com/{path}/pull/1").parse().ok()?;
        Some(link.repository()).filter(|it| it == path)
    }

    /// Whether `remote`, a git remote's address, is this repository on GitHub, whose names
    /// ignore case.
    #[must_use]
    pub fn is_at(&self, remote: &str) -> bool {
        Self::repository_at(remote).is_some_and(|it| it.eq_ignore_ascii_case(&self.repository()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorKind;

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
    }

    #[test]
    fn is_at_finds_the_repository_in_each_form_of_a_remotes_address() {
        let link: Link = "https://github.com/contoso/site/pull/1".parse().unwrap();

        for remote in [
            "https://github.com/Contoso/Site.git",
            "https://ada@github.com/contoso/site",
            "git@github.com:contoso/site.git",
            "ssh://git@github.com/contoso/site.git",
            "ssh://git@github.com:22/contoso/site.git",
            "ssh://git@ssh.github.com:443/contoso/site.git",
            "https://github.com:443/contoso/site.git",
        ] {
            assert!(link.is_at(remote), "{remote}");
        }
        for remote in [
            "https://github.com/fabrikam/site.git",
            "https://example.com/contoso/site.git",
            "ssh://git@github.com:443/contoso/site.git",
            "ssh://git@ssh.github.com/contoso/site.git",
            "ssh://git@ssh.github.com:22/contoso/site.git",
            "git@ssh.github.com:contoso/site.git",
            "https://example.com/github.com/contoso/site.git",
        ] {
            assert!(!link.is_at(remote), "{remote}");
        }
    }

    #[test]
    fn repository_at_reads_no_user_name_or_password() {
        for remote in [
            "https://ada:s3cret!@github.com/contoso/site.git",
            "https://s3cret@github.com/contoso/site",
        ] {
            let repository = Link::repository_at(remote);

            assert_eq!(repository.as_deref(), Some("contoso/site"));
        }
        for remote in [
            "https://ada:s3@cret!@github.com/contoso/site.git",
            "https://github.com/contoso",
            "https://github.com/contoso/site/more",
            "https://github.com/contoso/site/pull/2",
            "git@example.com:contoso/site.git",
            "../site",
        ] {
            assert_eq!(Link::repository_at(remote), None, "{remote}");
        }
    }

    #[test]
    fn read_takes_each_form_a_person_types() {
        for (text, url) in [
            ("271", "contoso/site/pull/271"),
            (" #271\n", "contoso/site/pull/271"),
            (" docs#271 ", "contoso/docs/pull/271"),
            ("fabrikam/.github#271", "fabrikam/.github/pull/271"),
            (
                "https://github.com/fabrikam/app/pull/2/files#diff-1",
                "fabrikam/app/pull/2",
            ),
        ] {
            let link = Link::read(text, Some("contoso/site")).unwrap();

            assert_eq!(link.url(), format!("https://github.com/{url}"), "{text}");
        }
    }

    #[test]
    fn read_needs_no_repository_for_a_form_that_names_its_owner() {
        for text in ["contoso/site#1", "https://github.com/contoso/site/pull/1"] {
            let link = Link::read(text, None).unwrap();

            assert_eq!(link.url(), "https://github.com/contoso/site/pull/1");
        }
    }

    #[test]
    fn read_without_a_repository_says_what_to_type_instead() {
        for (text, instead) in [
            ("271", "`<owner>/<repository>#271`"),
            ("#271", "`<owner>/<repository>#271`"),
            ("site#271", "`<owner>/site#271`"),
        ] {
            let error = Link::read(text, None).unwrap_err();

            assert_eq!(error.kind(), ErrorKind::Repository, "{text}");
            assert!(error.to_string().contains(instead), "{error}");
        }
    }

    #[test]
    fn read_refuses_what_is_none_of_the_forms() {
        for text in [
            "",
            "#",
            "0",
            "-5",
            "# 271",
            "##271",
            "a password",
            "4294967296",
            "site#",
            "-site#1",
            "my site#1",
            "/site#1",
            "contoso/#1",
            "contoso/../site#1",
            "contoso/site/pull/9#1",
            "271/files",
            "github.com/contoso/site/pull/1",
            "https://github.com/contoso/site/issues/1",
        ] {
            let error = Link::read(text, Some("contoso/site")).unwrap_err();

            assert_eq!(error.kind(), ErrorKind::Link, "{text}");
        }
    }
}
