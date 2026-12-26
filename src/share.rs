//! What another app shared with Fax. The share extension
//! (`share-extension/ShareExtension.swift`) copies the files and the links to
//! `Shares/<id>` in the App Group container and opens `fax://share?id=<id>`.
//!
//! An id works once: `take` reads the share into memory and deletes it. So no
//! copy stays on the disk, and the link gives access to no other file. The
//! path of a file goes into no mail, message or log.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use objc2_foundation::{NSBundle, NSFileManager, NSString};

use crate::attach::{self, Attached};

/// Fax takes a share at once. An older one waits for nothing.
const EXPIRES: Duration = Duration::from_secs(60 * 60);
const LINKS_LIMIT: u64 = 8 * 1024;

#[derive(Debug, Default, PartialEq)]
pub struct Share {
    /// `http` and `https` links, one on each line.
    pub links: String,
    pub files: Vec<Attached>,
    /// Why a file is not attached.
    pub error: Option<String>,
}

/// The folder of the shares. `None` in a build without the share extension.
fn root() -> Option<PathBuf> {
    if cfg!(test) || crate::focus_guard::in_capture() {
        return None;
    }
    let group = NSBundle::mainBundle()
        .objectForInfoDictionaryKey(&NSString::from_str("FaxShareGroup"))?
        .downcast::<NSString>()
        .ok()?;
    let container = NSFileManager::defaultManager()
        .containerURLForSecurityApplicationGroupIdentifier(&group)?;
    Some(PathBuf::from(container.path()?.to_string()).join("Shares"))
}

/// Whether `id` has the form of a UUID. So it is one folder name, not a path.
pub fn is_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(n, b)| match n {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

/// The share with this id. It is gone from the disk after this.
pub fn take(id: &str) -> Option<Share> {
    take_in(&root()?, id)
}

fn take_in(root: &Path, id: &str) -> Option<Share> {
    let dir = Some(root.join(id)).filter(|dir| is_id(id) && dir.is_dir())?;
    let share = read(&dir);
    if fs::remove_dir_all(&dir).is_err() {
        eprintln!("fax: a shared copy was not removed");
    }
    Some(share)
}

fn read(dir: &Path) -> Share {
    let mut share = Share::default();
    let links = dir.join("links");
    if fs::metadata(&links).is_ok_and(|meta| meta.len() <= LINKS_LIMIT) {
        let text = fs::read_to_string(&links).unwrap_or_default();
        share.links = text.lines().filter(|link| is_web(link)).collect::<Vec<_>>().join("\n");
    }
    // `files/<n>/<name>`: two shared files can have the same name.
    let mut places = entries(&dir.join("files"));
    places.sort_by_key(|place| {
        place.file_name().and_then(|name| name.to_str()?.parse::<u32>().ok())
    });
    for path in places.iter().flat_map(|place| entries(place)) {
        // The bytes above the limit of Gmail do not go into memory.
        let left = attach::MAX_FILES.saturating_sub(attach::total(&share.files));
        match attach::file_in_memory(&path, left) {
            Ok(file) => share.files.push(file),
            Err(error) => {
                share.error.get_or_insert(error.to_string());
            }
        }
    }
    share
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default()
}

fn is_web(link: &str) -> bool {
    let web = link
        .split_once("://")
        .is_some_and(|(scheme, _)| ["http", "https"].iter().any(|s| scheme.eq_ignore_ascii_case(s)));
    web && !link.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// Remove the shares that Fax did not take, for example after a crash.
pub fn remove_expired() {
    if let Some(root) = root() {
        remove_older(&root, EXPIRES);
    }
}

fn remove_older(root: &Path, age: Duration) {
    for dir in entries(root) {
        let old = fs::metadata(&dir)
            .and_then(|meta| meta.modified())
            .is_ok_and(|time| time.elapsed().is_ok_and(|elapsed| elapsed >= age));
        if old {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attach::Source;

    const ID: &str = "0B7C6C4E-63D5-4F0B-9A55-2C6B9E1D0F3A";

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fax-share-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(ID)).unwrap();
        dir
    }

    fn put(root: &Path, path: &str, bytes: &[u8]) {
        let path = root.join(ID).join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn takes_a_share_once_and_leaves_no_copy() {
        let root = folder("once");
        put(&root, "files/10/a.txt", b"last");
        put(&root, "files/2/a.txt", b"second");
        put(&root, "files/0/a.txt", b"first");
        put(&root, "links", b"https://example.com/a?b=c");
        let share = take_in(&root, ID).unwrap();
        assert_eq!(share.links, "https://example.com/a?b=c");
        assert_eq!(share.error, None);
        let bytes: Vec<_> = share
            .files
            .iter()
            .map(|file| match &file.source {
                Source::Bytes(bytes) => (file.name.as_str(), bytes.as_slice()),
                other => panic!("not in memory: {other:?}"),
            })
            .collect();
        assert_eq!(bytes, [("a.txt", &b"first"[..]), ("a.txt", b"second"), ("a.txt", b"last")]);
        assert!(entries(&root).is_empty());
        assert_eq!(take_in(&root, ID), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_id_is_no_path() {
        assert!(is_id(ID));
        assert!(is_id(&ID.to_lowercase()));
        for id in ["", ".", "..", "/", "0B7C6C4E", &ID.replace('-', "/"), &format!("{ID}/"), &ID.replace("0B", "..")] {
            assert!(!is_id(id), "{id}");
        }
        let root = folder("path");
        assert_eq!(take_in(&root.join(ID), ".."), None);
        assert!(root.join(ID).is_dir());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn keeps_only_web_links() {
        let root = folder("links");
        put(&root, "links", b"file:///etc/hosts\nHTTPS://example.com\njavascript:x\nhttps://a b\nhttp://example.com/2");
        assert_eq!(take_in(&root, ID).unwrap().links, "HTTPS://example.com\nhttp://example.com/2");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn refuses_links_folders_and_files_above_the_limit_without_a_path() {
        let root = folder("refuse");
        fs::create_dir_all(root.join(ID).join("files/0/Photos")).unwrap();
        fs::create_dir_all(root.join(ID).join("files/1")).unwrap();
        std::os::unix::fs::symlink("/etc/hosts", root.join(ID).join("files/1/hosts")).unwrap();
        put(&root, "files/2/big.bin", b"");
        fs::File::options()
            .write(true)
            .open(root.join(ID).join("files/2/big.bin"))
            .unwrap()
            .set_len(attach::MAX_FILES + 1)
            .unwrap();
        put(&root, "files/3/ok.txt", b"ok");
        let share = take_in(&root, ID).unwrap();
        assert_eq!(share.files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["ok.txt"]);
        assert_eq!(share.error.as_deref(), Some("Photos is a folder. Fax attaches files only"));
        assert!(entries(&root).is_empty());
        assert!(Path::new("/etc/hosts").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_files_together_stay_below_the_limit() {
        let root = folder("total");
        put(&root, "files/0/a.txt", b"12345");
        let file = root.join(ID).join("files/0/a.txt");
        assert!(attach::file_in_memory(&file, 5).is_ok());
        let error = attach::file_in_memory(&file, 4).unwrap_err().to_string();
        assert!(error.starts_with("a.txt is not attached: "), "{error}");
        assert!(!error.contains('/'), "{error}");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn removes_expired_shares_only() {
        let root = folder("expired");
        remove_older(&root, EXPIRES);
        assert!(root.join(ID).is_dir());
        remove_older(&root, Duration::ZERO);
        assert!(!root.join(ID).exists());
        fs::remove_dir_all(root).unwrap();
    }
}
