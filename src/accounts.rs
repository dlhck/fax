//! The Gmail accounts on this Mac: where the data of each one is, and the list of them.
//!
//! The first account has the files and the keychain items that Fax had before it knew
//! more than one account. So an update moves no data, and an older version of Fax still
//! finds that account. Each other account has a folder below `accounts` and a number
//! in the names of its keychain items.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{Global, Image};
use serde::{Deserialize, Serialize};

/// A Gmail account on this Mac. It is not the address: Fax opens the files of an
/// account before Gmail gives the address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Account(u32);

impl Account {
    pub const FIRST: Self = Self(1);
    /// A session whose account the user removed. It is never in the list.
    pub const GONE: Self = Self(0);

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

    /// Delete all files of the account and its Google client, also those that a sign-out
    /// keeps for the next sign-in. No store of the account can be open.
    fn delete_files(self) {
        if cfg!(test) {
            return;
        }
        if let Err(error) = crate::config::remove_own_client(self) {
            eprintln!("fax: client of a removed account not deleted: {error}");
        }
        let report = |result: std::io::Result<()>| {
            if let Err(error) = result
                && error.kind() != std::io::ErrorKind::NotFound
            {
                eprintln!("fax: files of a removed account not deleted: {error}");
            }
        };
        if self != Self::FIRST {
            report(std::fs::remove_dir_all(self.dir()));
            return report(std::fs::remove_dir_all(self.cache_dir()));
        }
        // The folder of the first account also has the files of the app.
        report(crate::mail_store::delete_file(self));
        crate::contacts::Contacts::delete(self);
        crate::logos::delete(self);
        for file in FILES {
            report(std::fs::remove_file(self.dir().join(file)));
        }
    }

    /// The account with this number, for the scenes and the tests.
    pub const fn numbered(number: u32) -> Self {
        Self(number)
    }

    /// The identifier of a notification of the account about `id`.
    pub fn notification(self, id: &str) -> String {
        format!("{}/{id}", self.0)
    }

    /// The account and the id of the identifier of a notification.
    pub fn of_notification(identifier: &str) -> Option<(Self, &str)> {
        let (number, id) = identifier.split_once('/')?;
        Some((Self(number.parse().ok()?), id))
    }
}

/// The files of an account in its folder, without the local mail.
const FILES: [&str; 7] = [
    "triage.json",
    "smart_filters.json",
    "smart_log.json",
    "smart_sync.json",
    "held.json",
    "scheduled.json",
    "signatures.json",
];

/// What the session of an account tells the others. It is not on disk.
#[derive(Clone, Default)]
pub struct Live {
    pub name: String,
    pub photo: Option<Arc<Image>>,
    pub signed_in: bool,
    /// The unread threads of the inbox, for the switcher and the Dock badge.
    pub unread: usize,
    /// The changes and the messages that a sign-out drops.
    pub waiting: (usize, usize),
    /// A scheduled message waits for an answer of the user.
    pub asks: bool,
    /// The account has a Google client that no other account uses.
    pub own_client: bool,
}

impl PartialEq for Live {
    fn eq(&self, other: &Self) -> bool {
        let photo = |live: &Self| live.photo.as_ref().map(Arc::as_ptr);
        photo(self) == photo(other)
            && (&self.name, self.signed_in, self.unread, self.waiting, self.asks, self.own_client)
                == (&other.name, other.signed_in, other.unread, other.waiting, other.asks, other.own_client)
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub account: Account,
    /// Empty until Gmail gives it.
    #[serde(default)]
    pub address: String,
    #[serde(skip)]
    pub live: Live,
}

impl Entry {
    pub fn new(account: Account, address: &str) -> Self {
        Self { account, address: address.into(), live: Live::default() }
    }

    /// The name of the account in a text.
    pub fn title(&self) -> &str {
        if self.address.is_empty() { "the other account" } else { &self.address }
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    active: Account,
    accounts: Vec<Entry>,
}

/// The accounts that signed in, in the order of the switcher, and the one that shows.
/// Without a path, as in demo mode and in tests, nothing goes to disk.
pub struct Directory {
    pub entries: Vec<Entry>,
    /// It is not in `entries` while the user adds it.
    pub active: Account,
    /// The count that the Dock shows.
    pub badge: Option<usize>,
    path: Option<PathBuf>,
    /// The file did not parse. Fax does not write over it.
    broken: bool,
}

impl Global for Directory {}

impl Directory {
    pub fn load() -> Self {
        if cfg!(test) || crate::focus_guard::in_capture() {
            return Self::with(Vec::new());
        }
        Self::load_from(crate::config::dir().join("accounts.json"))
    }

    fn load_from(path: PathBuf) -> Self {
        let mut directory = Self::with(Vec::new());
        match std::fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice::<Saved>(&bytes) {
                Ok(saved) => {
                    for entry in saved.accounts {
                        if entry.account != Account::GONE && directory.get(entry.account).is_none() {
                            directory.entries.push(entry);
                        }
                    }
                    directory.active = saved.active;
                    directory.fix_active();
                }
                Err(_) => {
                    eprintln!("fax: accounts.json does not parse. Fax does not change it.");
                    directory.broken = true;
                }
            },
            Err(error) => directory.broken = error.kind() != std::io::ErrorKind::NotFound,
        }
        directory.path = Some(path);
        directory
    }

    /// A list in memory. The first entry shows.
    pub fn with(entries: Vec<Entry>) -> Self {
        let mut directory = Self { entries, active: Account::FIRST, badge: None, path: None, broken: false };
        directory.fix_active();
        directory
    }

    fn fix_active(&mut self) {
        if self.get(self.active).is_none() {
            self.active = self.entries.first().map_or(Account::FIRST, |entry| entry.account);
        }
    }

    pub fn get(&self, account: Account) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.account == account)
    }

    pub fn others(&self, account: Account) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |entry| entry.account != account)
    }

    /// The reason why the account cannot sign in with `address`: another account has it,
    /// or the files of the account are of another address.
    pub fn refuses(&self, account: Account, address: &str) -> Option<String> {
        if self.others(account).any(|entry| entry.address.eq_ignore_ascii_case(address)) {
            return Some(format!("{address} is already in Fax"));
        }
        let own = &self.get(account)?.address;
        (!own.is_empty() && !own.eq_ignore_ascii_case(address))
            .then(|| format!("This is {address}. Sign in with {own}, or add {address} as an account"))
    }

    /// The smallest number that no account has.
    pub fn free(&self) -> Account {
        (1..).map(Account).find(|&account| self.get(account).is_none()).expect("a free number")
    }

    /// The account signed in, or Gmail gave its address.
    pub fn put(&mut self, account: Account, address: &str) {
        match self.entries.iter_mut().find(|entry| entry.account == account) {
            Some(entry) if address.is_empty() || entry.address == address => return,
            Some(entry) => entry.address = address.into(),
            None => self.entries.push(Entry::new(account, address)),
        }
        self.save();
    }

    pub fn set_live(&mut self, account: Account, live: Live) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.account == account) {
            entry.live = live;
        }
    }

    pub fn show(&mut self, account: Account) {
        self.active = account;
        if self.get(account).is_some() {
            self.save();
        }
    }

    /// Take the account out of the list and delete its files.
    pub fn remove(&mut self, account: Account) {
        self.entries.retain(|entry| entry.account != account);
        self.fix_active();
        self.save();
        account.delete_files();
    }

    /// Write to a new file with mode 0600, then rename it.
    fn save(&self) {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;

        let Some(path) = self.path.as_ref().filter(|_| !self.broken) else {
            return;
        };
        let write = || -> anyhow::Result<()> {
            let saved = Saved { active: self.active, accounts: self.entries.clone() };
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let temporary = path.with_extension("json.new");
            let _ = std::fs::remove_file(&temporary);
            let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&temporary)?;
            file.write_all(&serde_json::to_vec_pretty(&saved)?)?;
            file.sync_all()?;
            Ok(std::fs::rename(&temporary, path)?)
        };
        if let Err(error) = write() {
            eprintln!("fax: accounts not saved: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Account, Directory, Entry};

    const SECOND: Account = Account(2);

    #[test]
    fn the_first_account_keeps_the_places_of_older_versions() {
        let config = dirs::config_dir().unwrap().join("fax");
        assert_eq!(Account::FIRST.dir(), config);
        assert_eq!(Account::FIRST.cache_dir(), dirs::cache_dir().unwrap().join("fax"));
        assert_eq!(Account::FIRST.keychain_name("google-refresh-token"), "google-refresh-token");
    }

    #[test]
    fn two_accounts_share_no_place() {
        assert_eq!(SECOND.below(Path::new("/fax")), Path::new("/fax/accounts/2"));
        assert_eq!(SECOND.keychain_name("google-refresh-token"), "google-refresh-token-2");
        for (a, b) in [(Account::FIRST, SECOND), (SECOND, Account(3))] {
            assert_ne!(a.dir(), b.dir());
            assert_ne!(a.cache_dir(), b.cache_dir());
            assert_ne!(a.keychain_name("x"), b.keychain_name("x"));
        }
    }

    #[test]
    fn a_notification_names_its_account() {
        assert_eq!(Account::of_notification(&SECOND.notification("18f/a")), Some((SECOND, "18f/a")));
        assert_eq!(Account::of_notification("18fa"), None);
    }

    fn two() -> Vec<Entry> {
        vec![Entry::new(Account::FIRST, "a@example.com"), Entry::new(SECOND, "b@example.com")]
    }

    #[test]
    fn the_list_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("fax-accounts-{}", rand::random::<u64>()));
        let path = dir.join("accounts.json");
        let mut directory = Directory::load_from(path.clone());
        assert!(directory.entries.is_empty() && directory.active == Account::FIRST);
        directory.put(Account::FIRST, "a@example.com");
        assert_eq!(directory.free(), SECOND);
        directory.put(SECOND, "b@example.com");
        directory.show(SECOND);

        let mut loaded = Directory::load_from(path.clone());
        assert!(loaded.entries == two() && loaded.active == SECOND);
        // An account that the user only began to add is not in the file.
        loaded.show(Account(3));
        assert_eq!(Directory::load_from(path.clone()).active, SECOND);
        loaded.show(SECOND);
        loaded.remove(SECOND);
        let loaded = Directory::load_from(path.clone());
        assert!(loaded.entries == two()[..1] && loaded.active == Account::FIRST);

        std::fs::write(&path, "not json").unwrap();
        Directory::load_from(path.clone()).put(SECOND, "b@example.com");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not json");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn one_address_signs_in_once() {
        let directory = Directory::with(two());
        assert!(directory.refuses(Account(3), "B@example.com").unwrap().contains("already"));
        assert!(directory.refuses(SECOND, "c@example.com").unwrap().contains("Sign in with b@example.com"));
        assert_eq!(directory.refuses(SECOND, "B@example.com"), None);
        assert_eq!(directory.refuses(Account(3), "c@example.com"), None);
    }
}
