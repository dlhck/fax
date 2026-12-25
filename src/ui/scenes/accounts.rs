//! Several accounts: the switcher of the sidebar and the sign-in of one more account.

use super::confirm::Ask;
use super::*;
use crate::accounts::{Account, Directory, Entry, Live};
use crate::ui::confirm::Question;

/// The account of demo mode and three more: one with unread mail, one that Google signed
/// out and one without a name.
struct Several;

impl Act for Several {
    fn play(&self, _: &mut Fax, _: &mut Window, cx: &mut Context<Fax>) {
        let entry = |number, address: &str, live| Entry { live, ..Entry::new(Account::numbered(number), address) };
        let live = |name: &str, unread| Live { name: name.into(), signed_in: true, unread, ..Live::default() };
        cx.set_global(Directory::with(vec![
            entry(1, demo::ME, Live { photo: Some(Arc::new(demo::photo())), ..live(demo::NAME, 4) }),
            entry(2, "alex@studio.example.com", live("Studio Morgan", 12)),
            entry(3, "alexandra.montgomery-fitzgerald@sales.example.com", Live::default()),
            entry(4, "club@example.com", live("", 0)),
        ]));
        cx.notify();
    }
}

/// Show the sign-in of an account: of a new one, or of the one that shows.
struct SignIn {
    new: bool,
}

impl Act for SignIn {
    fn play(&self, fax: &mut Fax, _: &mut Window, cx: &mut Context<Fax>) {
        if self.new {
            fax.account = Account::numbered(5);
            cx.global_mut::<Directory>().show(fax.account);
        }
        fax.gmail = None;
        fax.status = "".into();
        fax.config = Ok(crate::config::Config {
            google_client_id: "scene".into(),
            google_client_secret: "scene".into(),
            client_from: crate::config::KeySource::Keychain,
            typesafe_api_key: None,
            jev_key_from: None,
        });
        cx.notify();
    }
}

/// Click the profile at the top left of the sidebar.
struct Switcher;

impl Act for Switcher {
    fn play(&self, fax: &mut Fax, window: &mut Window, cx: &mut Context<Fax>) {
        fax.open_switcher(window, cx);
    }
}

pub const SCENES: &[Scene] = &[
    Scene {
        name: "accounts",
        about: "The account switcher over an open thread, with the second row highlighted: unread counts, an account to sign in again and \"Add account\"",
        steps: &[Do(&Several), Open("contract"), Do(&Switcher), Press("down")],
    },
    Scene {
        name: "accounts-one",
        about: "The account switcher with one account",
        steps: &[Do(&Switcher)],
    },
    Scene {
        name: "accounts-add",
        about: "The sign-in of a new account, with the way back",
        steps: &[Do(&Several), Do(&SignIn { new: true })],
    },
    Scene {
        name: "accounts-sign-in-again",
        about: "An account that Google signed out: sign in, go back or remove it",
        steps: &[Do(&Several), Do(&SignIn { new: false })],
    },
    Scene {
        name: "accounts-remove",
        about: "Sign out on the settings page with several accounts: the question names the account",
        steps: &[Do(&Several), Press("cmd-,"), Do(&Ask(Question::SignOut))],
    },
];
