//! The confirmation of an action of the settings page that you cannot undo: sign out,
//! remove the Google client, remove the Jev key and clear the local mail.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::accounts::has_others;
use super::{Fax, cancel_button, destructive_button};
use crate::accounts::Directory;
use crate::theme::{self, Palette};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Question {
    SignOut,
    RemoveClient,
    RemoveJevKey,
    ClearLocalMail,
}

impl Question {
    fn title(self) -> &'static str {
        match self {
            Question::SignOut => "Sign out of Fax?",
            Question::RemoveClient => "Remove the Google client?",
            Question::RemoveJevKey => "Remove the Jev key?",
            Question::ClearLocalMail => "Clear the local mail?",
        }
    }

    fn text(self) -> &'static str {
        match self {
            Question::SignOut => "Fax deletes the mail that it keeps on this Mac. Your mail stays in Gmail.",
            Question::RemoveClient => {
                "Fax signs you out and deletes the mail that it keeps on this Mac. \
                 You need the client ID and its secret to sign in again."
            }
            Question::RemoveJevKey => {
                "Fax deletes the key from the keychain, and Jev sorts no more mail. \
                 You need the key to turn Jev on again."
            }
            Question::ClearLocalMail => {
                "Fax deletes the mail that it keeps on this Mac. Your mail stays in Gmail, \
                 and Fax loads it again when you need it."
            }
        }
    }

    fn action(self) -> &'static str {
        match self {
            Question::SignOut => "Sign out",
            Question::RemoveClient => "Remove client",
            Question::RemoveJevKey => "Remove key",
            Question::ClearLocalMail => "Clear",
        }
    }
}

/// The question that shows.
pub(super) struct Asked {
    question: Question,
    /// The changes and the messages that the action drops, such as "1 change not in
    /// Gmail yet".
    lost: Option<String>,
    /// With more than one account, the account of the session.
    account: Option<String>,
    /// The Google client is of the account only.
    own_client: bool,
}

impl Asked {
    fn title(&self) -> SharedString {
        match (self.question, &self.account) {
            (Question::SignOut, Some(account)) => format!("Remove {account} from Fax?").into(),
            (question, _) => question.title().into(),
        }
    }

    fn action(&self) -> &'static str {
        match (self.question, &self.account) {
            (Question::SignOut, Some(_)) => "Remove account",
            (question, _) => question.action(),
        }
    }

    fn text(&self) -> &'static str {
        match (self.question, &self.account) {
            (Question::SignOut, Some(_)) => {
                "Fax signs out the account and deletes its mail, its smart filters and its Fax \
                 signatures on this Mac. Your mail stays in Gmail. The other accounts stay in Fax."
            }
            (Question::RemoveClient, Some(_)) if self.own_client => {
                "Fax signs out this account and deletes its mail on this Mac. Your mail stays in \
                 Gmail. The other accounts stay in Fax."
            }
            (Question::RemoveClient, Some(_)) => {
                "Fax signs out all accounts without their own client and deletes their mail on this Mac. \
                 You need the client ID and its secret to sign in again."
            }
            (question, _) => question.text(),
        }
    }
}

impl Fax {
    /// Show the question. The action runs when the user confirms it.
    pub(super) fn ask(&mut self, question: Question, window: &mut Window, cx: &mut Context<Self>) {
        let drops = match question {
            Question::SignOut | Question::RemoveClient => true,
            // Signed in, the queue and the outbox go to the new file.
            Question::ClearLocalMail => self.gmail.is_none(),
            Question::RemoveJevKey => false,
        };
        let lost = match question {
            Question::RemoveClient => self.waiting_line_everywhere(cx),
            _ if drops => self.waiting_line(),
            _ => None,
        };
        let account = has_others(self.account, cx)
            .then(|| cx.global::<Directory>().get(self.account).map(|entry| entry.title().to_string()))
            .flatten();
        self.asked = Some(Asked { question, lost, account, own_client: self.has_own_client() });
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn close_question(&mut self, cx: &mut Context<Self>) {
        self.asked = None;
        cx.notify();
    }

    fn answer_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(asked) = self.asked.take() else {
            return;
        };
        match asked.question {
            Question::SignOut => self.settings_sign_out(window, cx),
            Question::RemoveClient => self.remove_client(window, cx),
            Question::RemoveJevKey => self.remove_jev(window, cx),
            Question::ClearLocalMail => self.clear_local_mail(cx),
        }
        cx.notify();
    }

    /// The keys of the question: `Enter` confirms, `Esc` cancels, and each other key does
    /// nothing. True when the question took the key.
    pub(super) fn question_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.asked.is_none() {
            return false;
        }
        match event.keystroke.key.as_str() {
            "enter" => self.answer_question(window, cx),
            "escape" => self.close_question(cx),
            // `Tab` goes to the buttons.
            "tab" => return true,
            _ => {}
        }
        cx.stop_propagation();
        true
    }

    pub(super) fn render_question(&self, p: Palette, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let asked = self.asked.as_ref()?;
        let content = div()
            .id("question")
            .role(Role::AlertDialog)
            .aria_label(asked.title())
            .flex()
            .flex_col()
            .w(px(440.))
            .rounded(theme::RADIUS_12)
            .bg(p.menu)
            .shadow(p.overlay_shadow())
            .overflow_hidden()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px(px(16.))
                    .pt(px(14.))
                    .font_weight(theme::WEIGHT_SEMIBOLD)
                    .child(asked.title()),
            )
            .child(
                div()
                    .px(px(16.))
                    .py(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .text_color(p.text_secondary)
                    .child(asked.text())
                    .when_some(asked.lost.clone(), |body, lost| {
                        body.child(div().text_color(p.destructive_text).child(format!("{lost}. Fax drops them.")))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(10.))
                    .border_t_1()
                    .border_color(p.border)
                    .child(
                        cancel_button("question-cancel", p)
                            .on_click(cx.listener(|this, _, _, cx| this.close_question(cx)))
                            .test_support(),
                    )
                    .child(
                        destructive_button("question-confirm", asked.action(), p)
                            .on_click(cx.listener(|this, _, window, cx| this.answer_question(window, cx)))
                            .test_support(),
                    ),
            );
        Some(
            div()
                .id("question-overlay")
                .absolute()
                .inset_0()
                .flex()
                .justify_center()
                .items_start()
                .pt(px(120.))
                .bg(p.scrim)
                .occlude()
                .on_click(cx.listener(|this, _, _, cx| this.close_question(cx)))
                .child(content),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AppContext as _, TestAppContext};
    use gpui_kit::test::TestWindowExt;

    use super::Question;
    use crate::ui::test_support::{inbox, press};

    #[gpui_kit::test]
    fn a_question_needs_an_answer_before_the_action_runs(cx: &mut TestAppContext) {
        let (window, fax) = inbox(cx, true);
        let ask = |cx: &mut TestAppContext| {
            cx.update_window(window, |_, window, cx| {
                fax.update(cx, |fax, cx| fax.ask(Question::SignOut, window, cx));
            })
            .unwrap();
            cx.update_window(window, |_, window, cx| window.render_frame(cx)).unwrap();
        };
        let signed_in = |cx: &mut TestAppContext| cx.update(|cx| fax.read(cx).gmail.is_some());
        press(cx, window, "cmd-,");
        ask(cx);
        // The keys of the page behind it do nothing.
        press(cx, window, "cmd-,");
        cx.update(|cx| assert!(fax.read(cx).asked.is_some() && fax.read(cx).settings.is_some()));
        press(cx, window, "escape");
        cx.update(|cx| assert!(fax.read(cx).asked.is_none() && fax.read(cx).settings.is_some()));
        assert!(signed_in(cx));
        ask(cx);
        cx.update_window(window, |_, window, cx| window.click("question-cancel", cx)).unwrap();
        assert!(signed_in(cx));
        ask(cx);
        press(cx, window, "enter");
        assert!(!signed_in(cx));
        cx.update(|cx| assert!(fax.read(cx).asked.is_none() && fax.read(cx).settings.is_none()));
    }
}
