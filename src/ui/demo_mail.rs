//! Demo mail: "Try with demo mail" on the setup screen shows the app with the fixture
//! data of `demo.rs`, before the user has a Google client. "Connect Gmail" in the
//! sidebar goes back to the setup screen.
//!
//! The demo mail is a session over the one with the setup screen. It has the number
//! `Account::GONE`, so it is never in the list of the accounts. As each session with a
//! fixture, it sends no request and writes no setting.

use gpui_kit::*;

use super::accounts::{Accounts, Request};
use super::{Fax, primary_button};
use crate::accounts::Account;
use crate::signatures::Signatures;
use crate::templates::Templates;
use crate::theme::{self, Palette, Scheme, palette};

pub(super) struct Demo {
    fax: Entity<Fax>,
    /// The theme before the demo mail. A change of the theme there does not stay.
    scheme: Scheme,
    _requests: Subscription,
}

/// The templates and the signatures are global. The demo mail must not change those of
/// the user, and its own must not stay. A sign-in loads them from the files again.
fn clear_globals(cx: &mut App) {
    cx.set_global(Templates::default());
    cx.set_global(Signatures::default());
}

impl Accounts {
    /// The session in the window: the demo mail, or else the active account.
    pub(super) fn shown(&self, cx: &App) -> Entity<Fax> {
        match &self.demo {
            Some(demo) => demo.fax.clone(),
            None => self.active(cx),
        }
    }

    pub(super) fn start_demo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Only the setup screen has the button. A signed-in session needs its globals.
        if self.demo.is_some() || self.active(cx).read(cx).gmail.is_some() {
            return;
        }
        clear_globals(cx);
        let updates = self.updates.downgrade();
        let fax = cx.new(|cx| {
            let mut fax = Fax::with_fixture(window, cx);
            fax.account = Account::GONE;
            // The update of the app is real, also here.
            fax.updates_in = Some(updates);
            fax
        });
        let _requests = cx.subscribe_in(&fax, window, |this, _, request: &Request, window, cx| {
            // "Add account" and "Sign out" lead to the setup screen too. The other
            // requests are about settings, and those of the demo mail do not stay.
            if matches!(request, Request::EndDemo | Request::Add | Request::Remove) {
                this.end_demo(window, cx);
            }
        });
        self.demo = Some(Demo { fax: fax.clone(), scheme: palette(cx).scheme(), _requests });
        fax.update(cx, |fax, cx| fax.front(window, cx));
        cx.notify();
    }

    pub(super) fn end_demo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(demo) = self.demo.take() else {
            return;
        };
        demo.fax.update(cx, |fax, cx| fax.back(cx));
        clear_globals(cx);
        theme::apply(demo.scheme, window.appearance(), cx);
        self.active(cx).update(cx, |fax, cx| fax.front(window, cx));
        cx.notify();
    }

    /// Open a Fax link or a setup file from macOS. It is for the real app.
    pub fn open_urls(&mut self, urls: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.end_demo(window, cx);
        self.active(cx).update(cx, |fax, cx| fax.open_urls(urls, window, cx));
    }
}

impl Fax {
    /// This session is the demo mail of the setup screen.
    pub(super) fn is_demo_mail(&self) -> bool {
        self.fixture.is_some() && self.account == Account::GONE
    }

    /// The button of the setup screen.
    pub(super) fn render_try_demo(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        super::setup_file::button("try-demo", "Try with demo mail", None, p.text, p)
            .flex_none()
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Request::Demo)))
            .test_support()
    }

    /// The way back to the setup screen, in the sidebar of the demo mail.
    pub(super) fn render_demo_mail(&self, p: Palette, cx: &mut Context<Self>) -> Option<Div> {
        self.is_demo_mail().then(|| {
            div()
                .flex()
                .flex_col()
                .flex_none()
                .gap_2()
                .mx_2()
                .mt_2()
                .p_3()
                .rounded(theme::RADIUS_8)
                .border_1()
                .border_color(p.border)
                .child(
                    div()
                        .text_size(theme::TEXT_MINI)
                        .text_color(p.text_secondary)
                        .child("This is demo mail. Fax sends and saves nothing."),
                )
                .child(
                    primary_button("end-demo", "Connect Gmail", p)
                        .justify_center()
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(Request::EndDemo)))
                        .test_support(),
                )
        })
    }
}

#[cfg(test)]
mod tests {
    // No `use super::*`: it would bring in GPUI's `test` macro.
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext, WindowAppearance, WindowOptions};

    use crate::accounts::Directory;
    use crate::templates::Templates;
    use crate::theme::{self, Scheme, palette};
    use crate::ui::accounts::{Accounts, Request};
    use crate::ui::test_support::{opened, press};

    /// The first start: the setup screen, without a Google client.
    fn setup(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Accounts>) {
        let opening = cx.update(|cx| {
            gpui_kit::init(cx);
            theme::load_fonts(cx);
            theme::apply(Scheme::Paper, WindowAppearance::Dark, cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| {
                    let accounts = Accounts::new(Err("No Google OAuth client".into()), window, cx);
                    let fax = accounts.active(cx);
                    fax.update(cx, |fax, cx| fax.open_setup(window, cx));
                    accounts
                })
            })
        });
        let (window, accounts) = opened(cx, opening);
        draw(cx, window);
        (window, accounts)
    }

    fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.render_frame(cx)).unwrap();
    }

    fn click(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) {
        cx.update_window(window, |_, window, cx| window.click(id, cx)).unwrap();
        draw(cx, window);
    }

    #[gpui_kit::test]
    fn the_button_shows_demo_mail_and_connect_gmail_goes_back(cx: &mut TestAppContext) {
        let (window, accounts) = setup(cx);
        click(cx, window, "try-demo");
        let demo = cx.update(|cx| accounts.read(cx).shown(cx));
        let count = cx.update(|cx| {
            let fax = demo.read(cx);
            assert!(fax.is_demo_mail());
            // The demo mail is not an account.
            assert!(cx.global::<Directory>().entries.is_empty());
            fax.threads.len()
        });
        // The demo mail has the keys.
        press(cx, window, "j");
        press(cx, window, "e");
        draw(cx, window);
        cx.update(|cx| assert_eq!(demo.read(cx).threads.len(), count - 1));

        click(cx, window, "end-demo");
        cx.update(|cx| {
            let fax = accounts.read(cx).shown(cx);
            assert!(fax.read(cx).config.is_err() && fax.read(cx).gmail.is_none());
        });
        // The next demo starts with all mail again.
        click(cx, window, "try-demo");
        cx.update(|cx| assert_eq!(accounts.read(cx).shown(cx).read(cx).threads.len(), count));
    }

    #[gpui_kit::test]
    fn the_demo_mail_leaves_no_template_and_no_theme(cx: &mut TestAppContext) {
        let (window, _) = setup(cx);
        click(cx, window, "try-demo");
        cx.update(|cx| {
            cx.global_mut::<Templates>().add("Demo", "", "Text").unwrap();
            theme::apply(Scheme::Orchid, WindowAppearance::Dark, cx);
        });
        click(cx, window, "end-demo");
        cx.update(|cx| {
            assert!(cx.global::<Templates>().get(0).is_none());
            assert_eq!(palette(cx).scheme(), Scheme::Paper);
        });
    }

    #[gpui_kit::test]
    fn sign_out_add_account_and_a_link_end_the_demo_mail(cx: &mut TestAppContext) {
        let (window, accounts) = setup(cx);
        for request in [Some(Request::Remove), Some(Request::Add), None] {
            click(cx, window, "try-demo");
            let demo = cx.update(|cx| accounts.read(cx).shown(cx));
            match request {
                Some(request) => cx.update(|cx| demo.update(cx, |_, cx| cx.emit(request))),
                None => cx
                    .update_window(window, |_, window, cx| {
                        accounts.update(cx, |accounts, cx| accounts.open_urls(Vec::new(), window, cx))
                    })
                    .unwrap(),
            }
            draw(cx, window);
            cx.update(|cx| {
                assert!(accounts.read(cx).demo.is_none());
                assert!(!accounts.read(cx).shown(cx).read(cx).is_demo_mail());
            });
        }
    }
}
