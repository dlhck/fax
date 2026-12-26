//! The logo of a sender: the site icon of the domain, from the icon service of Google
//! (`www.google.com/s2/favicons`). Fax asks Google and no other host, because Google has the
//! mail already. A request has only the domain, without a token or an address. The image is
//! hostile input, as the photo of the account is (`gmail/photo.rs`).
//!
//! The files are in the cache folder of the account, one for each domain. An empty file is a
//! domain without a logo. Sign-out deletes them.

use std::io::Read;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Result, bail, ensure};
use gpui_kit::Image;

use crate::accounts::Account;
use crate::gmail::photo;
use crate::{focus_guard, net};

const SERVICE: &str = "https://www.google.com/s2/favicons";
/// A smaller icon is not sharp in the list.
const MIN_SIDE: u32 = 32;
/// After this time, Fax asks again.
const FRESH: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Mailbox providers. Their domain tells nothing about the sender.
const PROVIDERS: [&str; 24] = [
    "aol.com", "fastmail.com", "gmail.com", "gmx.at", "gmx.ch", "gmx.de", "gmx.net", "googlemail.com", "hey.com",
    "hotmail.com", "icloud.com", "live.com", "mac.com", "mail.com", "me.com", "msn.com", "outlook.com", "pm.me",
    "proton.me", "protonmail.com", "web.de", "yahoo.com", "yandex.ru", "ymail.com",
];
/// The second level of a suffix such as `co.uk`.
const SECOND_LEVELS: [&str; 9] = ["ac", "co", "com", "edu", "gov", "gv", "net", "or", "org"];

/// The domain that has the logo of the address: `mail.example.com` gives `example.com`.
/// `None` for a mailbox provider and for a domain that is not a plain host name.
pub fn domain(email: &str) -> Option<String> {
    let host = email.rsplit_once('@')?.1.trim_end_matches('>').to_ascii_lowercase();
    let labels: Vec<&str> = host.split('.').collect();
    let plain = |label: &&str| {
        !label.is_empty() && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    if labels.len() < 2 || !labels.iter().all(plain) {
        return None;
    }
    let [.., second, top] = labels[..] else { return None };
    let keep = if top.len() == 2 && SECOND_LEVELS.contains(&second) { 3 } else { 2 };
    let domain = labels[labels.len().checked_sub(keep)?..].join(".");
    (!PROVIDERS.contains(&domain.as_str())).then_some(domain)
}

/// The image of the bytes, or `None` when they are no logo that Fax shows.
pub fn image(bytes: Vec<u8>) -> Option<Image> {
    let format = photo::check(&bytes).ok()?;
    let (_, width, height) = photo::size(&bytes)?;
    (width.min(height) >= MIN_SIDE).then(|| Image::from_bytes(format, bytes))
}

/// The folder of the logos. A test build and a capture have none.
fn folder(account: Account) -> Option<PathBuf> {
    (!cfg!(test) && !focus_guard::in_capture()).then(|| account.cache_dir().join("logos"))
}

/// The saved bytes for the domain, if they are not old. They are empty without a logo.
pub fn saved(account: Account, domain: &str) -> Option<Vec<u8>> {
    let path = folder(account)?.join(domain);
    let age = path.metadata().ok()?.modified().ok()?.elapsed().unwrap_or_default();
    (age < FRESH).then(|| std::fs::read(path).ok())?
}

pub fn save(account: Account, domain: &str, bytes: &[u8]) {
    let Some(folder) = folder(account) else { return };
    // The names of the files are the domains that write to the user.
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&folder);
    let _ = std::fs::write(folder.join(domain), bytes);
}

pub fn delete(account: Account) {
    if let Some(folder) = folder(account) {
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// Ask for the logo of the domain. The bytes are empty when it has none.
pub fn fetch(domain: &str) -> Result<Vec<u8>> {
    if cfg!(test) || focus_guard::in_capture() {
        bail!("A test build and a capture send no request");
    }
    let response = net::agent().get(SERVICE).query("domain", domain).query("sz", "64").call()?;
    if response.status().as_u16() == 404 {
        return Ok(Vec::new());
    }
    ensure!(response.status().is_success(), "HTTP {}", response.status());
    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(photo::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(if photo::check(&bytes).is_ok() { bytes } else { Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::{domain, fetch};

    #[test]
    fn the_domain_is_that_of_the_organization() {
        for (email, want) in [
            ("news@example.com", Some("example.com")),
            ("a@Mail.Notify.Example.com", Some("example.com")),
            ("a@news.example.co.uk", Some("example.co.uk")),
            ("a@example.de", Some("example.de")),
            ("ann@gmail.com", None),
            ("ann@co.uk", None),
            ("ann@localhost", None),
            ("ann@../../etc.com", None),
            ("ann@exa mple.com", None),
            ("ann@bücher.example", None),
            ("ann", None),
            ("", None),
        ] {
            assert_eq!(domain(email).as_deref(), want, "{email}");
        }
    }

    #[test]
    fn a_test_build_sends_no_request() {
        assert!(fetch("example.com").unwrap_err().to_string().contains("send no request"));
    }
}
