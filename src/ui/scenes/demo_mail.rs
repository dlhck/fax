//! Demo mail: the app after "Try with demo mail" on the setup screen. The scene `setup`
//! shows the button.

use super::*;
use crate::accounts::Account;

/// Make the session the demo mail of the setup screen.
struct DemoMail;

impl Act for DemoMail {
    fn play(&self, fax: &mut Fax, _: &mut Window, cx: &mut Context<Fax>) {
        fax.account = Account::GONE;
        cx.notify();
    }
}

pub const SCENES: &[Scene] = &[Scene {
    name: "demo-mail",
    about: "The demo mail of the setup screen: the note and Connect Gmail in the sidebar",
    steps: &[Do(&DemoMail), Open("contract")],
}];
