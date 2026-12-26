//! The icons of the app: those of gpui-kit (Lucide), and the filled icons of the sidebar,
//! which Lucide does not have.

use std::borrow::Cow;

use gpui_kit::assets::AllAssets;
use gpui_kit::{AssetSource, Result, SharedString};

macro_rules! nav {
    ($($name:literal),*) => {
        [$((concat!("icons/nav-", $name, ".svg"), include_bytes!(concat!("../assets/icons/nav-", $name, ".svg")).as_slice())),*]
    };
}

const NAV: [(&str, &[u8]); 11] = nav![
    "action", "all", "drafts", "inbox", "rest", "scheduled", "sent", "spam", "star", "trash", "unified"
];

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match NAV.iter().find(|(name, _)| *name == path) {
            Some((_, bytes)) => Ok(Some(Cow::Borrowed(bytes))),
            None => AllAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        AllAssets.list(path)
    }
}
