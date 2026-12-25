//! Where the data of a Gmail account is: its folder and the names of its keychain items.
//!
//! The first account has the files and the keychain items that Fax had before it knew
//! more than one account. So an update moves no data, and an older version of Fax still
//! finds that account. Each other account has a folder below `accounts` and a number
//! in the names of its keychain items.

use std::path::{Path, PathBuf};

/// A Gmail account on this Mac. It is not the address: Fax opens the files of an
/// account before Gmail gives the address.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Account(u32);

impl Account {
    pub const FIRST: Self = Self(1);

    /// The folder of the account below `base`.
    fn below(self, base: &Path) -> PathBuf {
        match self {
            Self::FIRST => base.to_path_buf(),
            Self(number) => base.join("accounts").join(number.to_string()),
        }
    }

    /// The folder of the data that must stay.
    pub fn dir(self) -> PathBuf {
        self.below(&crate::config::dir())
    }

    /// The folder of the data that Fax can load again. macOS can delete it.
    pub fn cache_dir(self) -> PathBuf {
        self.below(&dirs::cache_dir().unwrap_or_default().join("fax"))
    }

    /// The name of the keychain item `name` of the account.
    pub fn keychain_name(self, name: &str) -> String {
        match self {
            Self::FIRST => name.to_string(),
            Self(number) => format!("{name}-{number}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::Account;

    #[test]
    fn the_first_account_keeps_the_places_of_older_versions() {
        let config = dirs::config_dir().unwrap().join("fax");
        assert_eq!(Account::FIRST.dir(), config);
        assert_eq!(Account::FIRST.cache_dir(), dirs::cache_dir().unwrap().join("fax"));
        assert_eq!(Account::FIRST.keychain_name("google-refresh-token"), "google-refresh-token");
    }

    #[test]
    fn two_accounts_share_no_place() {
        let (second, third) = (Account(2), Account(3));
        assert_eq!(second.below(Path::new("/fax")), Path::new("/fax/accounts/2"));
        assert_eq!(second.keychain_name("google-refresh-token"), "google-refresh-token-2");
        for (a, b) in [(Account::FIRST, second), (second, third)] {
            assert_ne!(a.dir(), b.dir());
            assert_ne!(a.cache_dir(), b.cache_dir());
            assert_ne!(a.keychain_name("x"), b.keychain_name("x"));
        }
    }
}
