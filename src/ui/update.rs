//! Updates in the UI: the automatic check, the check on demand (`⌘⇧U`), the
//! notice in the sidebar with the install and the restart, and the rows of the
//! settings page (`⌘,`). The install runs only after an action of the
//! user.

use std::path::PathBuf;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::accounts::{self, Request};
use super::actions::key_hint;
use super::{Fax, icon, icon_button, with_tip};
use crate::config;
use crate::control::Control as _;
use crate::theme::{self, Palette};
use crate::update::{self, Channel, Update, VERSION, Version};

pub(super) struct Updates {
    pub(super) state: State,
    /// The automatic check is on. Demo mode keeps it in memory only.
    pub(super) auto: bool,
    /// Demo mode keeps it in memory only.
    pub(super) channel: Channel,
    /// The user closed the notice of this version.
    dismissed: Option<Version>,
    _checks: Option<Task<()>>,
}

impl Default for Updates {
    fn default() -> Self {
        Self {
            state: State::Idle,
            auto: true,
            channel: Channel::Stable,
            dismissed: None,
            _checks: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum State {
    Idle,
    Checking,
    /// A newer version. `install` is `Err` with the reason when Fax cannot
    /// install it. Then the notice offers the release page only.
    Available {
        update: Update,
        install: Result<(), &'static str>,
    },
    Installing(Update),
    /// The new version is in place at `app`. It runs after a restart.
    Installed { update: Update, app: PathBuf },
}

impl State {
    fn update(&self) -> Option<&Update> {
        match self {
            State::Idle | State::Checking => None,
            State::Available { update, .. }
            | State::Installing(update)
            | State::Installed { update, .. } => Some(update),
        }
    }
}

impl Fax {
    /// Check at the start and then once in `update::EVERY`, while the setting is
    /// on. `main.rs` calls it for the real app only, not in demo mode.
    pub fn start_updates(&mut self, cx: &mut Context<Self>) {
        self.updates.auto = config::checks_updates();
        self.updates.channel = config::update_channel();
        self.updates._checks = Some(cx.spawn(async move |this, cx| {
            loop {
                let on = this.update(cx, |this, _| this.updates.auto);
                match on {
                    Ok(true) => {
                        this.update(cx, |this, cx| this.check_updates(false, cx)).ok();
                    }
                    Ok(false) => {}
                    Err(_) => return,
                }
                cx.background_executor().timer(update::EVERY).await;
            }
        }));
    }

    /// Ask GitHub for a newer release. `shown` is a check that the user asked
    /// for: the status line tells the result. A private repository gives no
    /// message, and an automatic check never shows an error. A check does not
    /// interrupt an install.
    pub(super) fn check_updates(&mut self, shown: bool, cx: &mut Context<Self>) {
        if !matches!(self.updates.state, State::Idle | State::Available { .. }) {
            return;
        }
        let channel = self.updates.channel;
        // Demo mode sends no request. It offers the next minor version, or its
        // first preview.
        if self.fixture.is_some() {
            let version = match channel {
                Channel::Stable => Version::running().next_minor(),
                Channel::Preview => Version::running().next_minor().first_preview(),
            };
            self.offer_update(
                Update {
                    version,
                    signed_version: version.to_string(),
                    page: format!("https://github.com/dlhck/fax/releases/tag/v{version}"),
                    files: None,
                },
                shown,
            );
            return cx.notify();
        }
        if !update::allowed() {
            return;
        }
        let before = std::mem::replace(&mut self.updates.state, State::Checking);
        if shown {
            self.update_status("Checking for updates…", cx);
        }
        cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async move { update::check(channel) }).await;
            this.update(cx, |this, cx| {
                // The user chose another channel, so this answer is of no use.
                if this.updates.channel != channel {
                    this.updates.state = State::Idle;
                    return this.check_updates(shown, cx);
                }
                this.updates.state = before;
                let status = match result {
                    Ok(Some(update)) => {
                        this.offer_update(update, shown);
                        String::new()
                    }
                    Ok(None) => format!("Fax {VERSION} is the newest version"),
                    Err(error) if error.is::<update::Quiet>() => String::new(),
                    Err(_) => "Fax could not reach GitHub to check for updates".into(),
                };
                if shown {
                    this.update_status(status, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn offer_update(&mut self, update: Update, shown: bool) {
        // A check on demand shows a version again that the user closed.
        if shown {
            self.updates.dismissed = None;
        }
        let install = if self.fixture.is_some() {
            Ok(())
        } else if update.files.is_none() {
            Err("The release has no signed archive.")
        } else {
            update::target().map(|_| ())
        };
        self.updates.state = State::Available { update, install };
    }

    /// `⌘⇧U` and "Check for Updates…" in the app menu. Not on the setup screen.
    pub(super) fn check_for_updates(&mut self, cx: &mut Context<Self>) -> bool {
        if self.gmail.is_none() {
            return false;
        }
        match self.updates_in.as_ref().and_then(WeakEntity::upgrade) {
            Some(fax) => fax.update(cx, |fax, cx| fax.update_key(cx)),
            None => self.update_key(cx),
        }
        true
    }

    /// `⌘⇧U`: install the update on offer, or open its release page when Fax
    /// cannot install it. After the install, restart. Else check now.
    pub(super) fn update_key(&mut self, cx: &mut Context<Self>) {
        match &self.updates.state {
            State::Available { install: Ok(()), .. } => self.install_update(cx),
            State::Available { .. } => self.open_release(cx),
            State::Installed { .. } => self.restart(cx),
            State::Checking | State::Installing(_) => {}
            State::Idle => self.check_updates(true, cx),
        }
    }

    /// The status of an update, for the session that shows.
    fn update_status(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        cx.emit(Request::Status(text.clone()));
        self.set_status(text, cx);
    }

    fn open_release(&mut self, cx: &mut Context<Self>) {
        let Some(update) = self.updates.state.update() else {
            return;
        };
        // In a capture, the browser would take the focus.
        if !crate::focus_guard::in_capture() {
            cx.open_url(&update.page);
        }
    }

    fn install_update(&mut self, cx: &mut Context<Self>) {
        let State::Available { update, install: Ok(()) } = &self.updates.state else {
            return;
        };
        let update = update.clone();
        self.updates.state = State::Installing(update.clone());
        self.update_status(format!("Installing Fax {}…", update.version), cx);
        // Demo mode writes no file. A scene shows the next states with `Update`.
        if self.fixture.is_some() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let job = update.clone();
            let result = cx.background_executor().spawn(async move { update::install(&job) }).await;
            this.update(cx, |this, cx| match result {
                Ok(app) => {
                    this.updates.state = State::Installed { update, app };
                    this.update_status("", cx);
                }
                Err(error) => {
                    this.updates.state = State::Available {
                        update,
                        install: Ok(()),
                    };
                    this.update_status(format!("Update not installed: {error}"), cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Quit and start the new version. A message that the user writes blocks it.
    fn restart(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.updates.state, State::Installed { .. }) {
            return;
        }
        // Each session can block it.
        if accounts::has_others(self.account, cx) {
            return cx.emit(Request::Restart);
        }
        match self.restart_block(cx) {
            Some(text) => self.update_status(text, cx),
            None => self.relaunch(cx),
        }
    }

    /// Why the app cannot restart now.
    pub(super) fn restart_block(&self, cx: &App) -> Option<&'static str> {
        let reply = !self.reply.read(cx).is_empty(cx) || !self.reply_files.is_empty();
        if self.compose.is_some() || reply {
            return Some("Send or close the message first, then restart");
        }
        // A held send, or a scheduled send whose request runs, would not finish. A
        // scheduled message that waits for its time is in `scheduled.json`, and the
        // next start sends it.
        let schedule = &self.scheduled.schedule;
        if self.send_held() || schedule.entries().iter().any(|entry| entry.sending) {
            return Some("Wait until the message is sent, then restart");
        }
        if schedule.asked().is_some() {
            return Some("Answer the question about the late message first");
        }
        self.smart_blocks_restart()
    }

    pub(super) fn relaunch(&mut self, cx: &mut Context<Self>) {
        let State::Installed { app, .. } = &self.updates.state else {
            return;
        };
        if self.fixture.is_some() {
            return self.update_status("Demo mode does not restart", cx);
        }
        match update::relaunch(app) {
            Ok(()) => cx.quit(),
            Err(error) => self.update_status(format!("No restart: {error}. Quit and open Fax."), cx),
        }
    }

    fn dismiss_update(&mut self, cx: &mut Context<Self>) {
        if let Some(update) = self.updates.state.update() {
            self.updates.dismissed = Some(update.version);
            cx.notify();
        }
    }

    fn toggle_auto_check(&mut self, cx: &mut Context<Self>) {
        let on = !self.updates.auto;
        // Demo mode writes no file.
        if self.fixture.is_none()
            && let Err(error) = config::save_update_check(on)
        {
            return self.update_status(format!("Setting not saved: {error}"), cx);
        }
        self.updates.auto = on;
        cx.notify();
    }

    /// Choose the channel and check it at once. An update of the other channel is
    /// no longer on offer. An install that runs goes on.
    pub(super) fn set_channel(&mut self, channel: Channel, cx: &mut Context<Self>) {
        if self.updates.channel == channel {
            return;
        }
        // Demo mode writes no file.
        if self.fixture.is_none()
            && let Err(error) = config::save_update_channel(channel)
        {
            return self.update_status(format!("Setting not saved: {error}"), cx);
        }
        self.updates.channel = channel;
        if matches!(self.updates.state, State::Available { .. }) {
            self.updates.state = State::Idle;
        }
        self.check_updates(true, cx);
        cx.notify();
    }

    /// Scenes only: show a state of the notice in demo mode.
    pub(super) fn demo_update(&mut self, state: &str, cx: &mut Context<Self>) {
        self.check_updates(false, cx);
        let Some(update) = self.updates.state.update().cloned() else {
            return;
        };
        self.updates.state = match state {
            "link" => State::Available {
                update,
                install: Err("Fax runs from a read-only place. Move it to Applications."),
            },
            "installing" => State::Installing(update),
            _ => State::Installed {
                update,
                app: "/Applications/Fax.app".into(),
            },
        };
        cx.notify();
    }

    /// The notice at the bottom of the sidebar while a newer version is on offer,
    /// loads or waits for the restart.
    pub(super) fn render_update(&self, p: Palette, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let update = self.updates.state.update()?;
        if self.updates.dismissed == Some(update.version) {
            return None;
        }
        let button = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(26.))
                .px(px(8.))
                .rounded(theme::RADIUS_6)
                .font_weight(theme::WEIGHT_MEDIUM)
                .cursor_pointer()
                .child(label)
        };
        let ghost = |id, label| button(id, label).hover(|style| style.bg(p.hover)).control(p);
        let primary = |id, label| {
            button(id, label)
                .bg(p.primary)
                .shadow(p.control_shadow())
                .text_color(p.primary_text)
                .hover(|style| style.bg(p.primary_hover))
                .control_on(p.primary_active, p)
        };
        let notes = || {
            ghost("update-notes", "Release notes")
                .on_click(cx.listener(|this, _, _, cx| this.open_release(cx)))
        };
        let (title, line, actions): (String, String, Option<Div>) = match &self.updates.state {
            State::Available { install: Ok(()), .. } => (
                format!("Fax {} is available", update.version),
                format!("You have {VERSION}."),
                Some(div().flex().items_center().gap_1().ml(px(-8.)).child(notes()).child(
                    primary("update-install", "Install")
                        .on_click(cx.listener(|this, _, _, cx| this.install_update(cx)))
                        .child(key_hint("⌘⇧U", p.primary_text.opacity(0.7))),
                )),
            ),
            State::Available { install: Err(reason), .. } => (
                format!("Fax {} is available", update.version),
                reason.to_string(),
                Some(div().flex().items_center().ml(px(-8.)).child(notes().child(key_hint("⌘⇧U", p.text_tertiary)))),
            ),
            State::Installing(_) => (
                format!("Installing Fax {}…", update.version),
                "Fax checks the signature of the download first.".into(),
                None,
            ),
            _ => (
                format!("Fax {} is installed", update.version),
                "Restart Fax to use it.".into(),
                Some(div().flex().items_center().child(
                    primary("update-restart", "Restart")
                        .on_click(cx.listener(|this, _, _, cx| this.restart(cx)))
                        .child(key_hint("⌘⇧U", p.primary_text.opacity(0.7))),
                )),
            ),
        };
        let installing = matches!(self.updates.state, State::Installing(_));
        Some(
            div()
                .id("update")
                .flex()
                .flex_col()
                .gap(px(6.))
                .mx_2()
                .mb_2()
                .pt(px(10.))
                .pb(px(if actions.is_some() { 6. } else { 10. }))
                .pl(px(12.))
                .pr(px(6.))
                .rounded(theme::RADIUS_12)
                .border_1()
                .border_color(p.border)
                .bg(p.panel)
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .h_6()
                                .child(icon("circle-arrow-down", p.text_secondary)),
                        )
                        // The version of a preview is long, so the title can have
                        // two lines.
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .font_weight(theme::WEIGHT_SEMIBOLD)
                                .child(title),
                        )
                        .when(!installing, |row| {
                            row.child(with_tip(
                                icon_button("update-close", "x", p)
                                    .size_6()
                                    .on_click(cx.listener(|this, _, _, cx| this.dismiss_update(cx))),
                                "Hide",
                                "",
                            ))
                        }),
                )
                .child(
                    div()
                        .pr(px(6.))
                        .text_size(theme::TEXT_MINI)
                        .text_color(p.text_tertiary)
                        .child(line),
                )
                // A ghost button at the start of the row moves left by its
                // padding, so that its text lines up with the text above.
                .children(actions),
        )
    }

    /// The row of the version and the check on demand on the settings page.
    pub(super) fn render_update_settings(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let state = match &self.updates.state {
            State::Available { update, .. } => format!("Fax {} is available.", update.version),
            State::Installing(update) => format!("Installing Fax {}…", update.version),
            State::Installed { update, .. } => {
                format!("Fax {} is installed. Restart Fax to use it.", update.version)
            }
            State::Checking => "Checking…".into(),
            State::Idle => String::new(),
        };
        let row = super::settings::row("circle-arrow-down", format!("Version {VERSION}")).control(
            div()
                .id("update-check")
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .h_7()
                .px_3()
                .rounded(theme::RADIUS_6)
                .border_1()
                .border_color(p.control_border)
                .shadow(p.control_shadow())
                .font_weight(theme::WEIGHT_MEDIUM)
                .cursor_pointer()
                .hover(|style| style.bg(p.hover))
                .control(p)
                .on_click(cx.listener(|this, _, _, cx| this.check_updates(true, cx)))
                .child("Check now")
                .child(key_hint("⌘⇧U", p.text_tertiary)),
        );
        let row = if state.is_empty() { row } else { row.help(state) };
        row.render(p)
    }

    /// The row of the update channel on the settings page.
    pub(super) fn render_channel_settings(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let chosen = self.updates.channel;
        let help = if chosen == Channel::Stable && Version::running().is_preview() {
            "You have a preview. Fax updates it when the full release is out."
        } else {
            "Preview gives you new versions before the full release. They can have more bugs."
        };
        let segments = [
            (Channel::Stable, "channel-stable", "Stable"),
            (Channel::Preview, "channel-preview", "Preview"),
        ];
        super::settings::row("git-branch", "Update channel")
            .help(help)
            .control(
                div()
                    .flex()
                    .flex_none()
                    .h_7()
                    .rounded(theme::RADIUS_6)
                    .border_1()
                    .border_color(p.control_border)
                    .children(segments.into_iter().enumerate().map(|(index, (channel, id, text))| {
                        let on = chosen == channel;
                        div()
                            .id(id)
                            .flex()
                            .items_center()
                            .h_full()
                            .px_3()
                            .map(|segment| {
                                if index == 0 {
                                    segment.rounded_l(theme::RADIUS_6)
                                } else {
                                    segment
                                        .rounded_r(theme::RADIUS_6)
                                        .border_l_1()
                                        .border_color(p.control_border)
                                }
                            })
                            .when(on, |segment| segment.bg(p.selected))
                            .text_color(if on { p.text } else { p.text_secondary })
                            .font_weight(if on { theme::WEIGHT_SEMIBOLD } else { theme::WEIGHT_MEDIUM })
                            .cursor_pointer()
                            .when(!on, |segment| segment.hover(|style| style.bg(p.hover).text_color(p.text)))
                            .control(p)
                            .role(Role::RadioButton)
                            .aria_toggled(if on { Toggled::True } else { Toggled::False })
                            .child(text)
                            .on_click(cx.listener(move |this, _, _, cx| this.set_channel(channel, cx)))
                            .test_support()
                    })),
            )
            .render(p)
    }

    /// The row of the automatic check on the settings page.
    pub(super) fn render_auto_check_settings(&self, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let auto = self.updates.auto;
        let checkbox = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(14.))
            .rounded(px(4.))
            .border_1()
            .map(|check| {
                if auto {
                    check
                        .border_color(p.primary)
                        .bg(p.primary)
                        .child(icon("check", p.primary_text).size(px(10.)))
                } else {
                    check.border_color(p.control_border).bg(p.panel)
                }
            });
        super::settings::row("clock", "Check for updates at the start and once a day")
            .help(
                "The check asks api.github.com for the newest release. GitHub sees \
                 your IP address and the version of Fax.",
            )
            .control(checkbox)
            .render(p)
            .id("update-auto")
            .checkbox("Check for updates at the start and once a day", auto, p)
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| this.toggle_auto_check(cx)))
    }
}

#[cfg(test)]
mod tests {
    // No `use super::*`: it would bring in GPUI's `test` macro.
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, Entity, TestAppContext, WindowAppearance, WindowOptions};

    use super::State;
    use crate::ui::Fax;
    use crate::ui::scenes::find;
    use crate::update::{Channel, Version};

    fn demo(cx: &mut TestAppContext) -> Entity<Fax> {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::apply(Default::default(), WindowAppearance::Dark, cx);
        });
        let scene = find("inbox").unwrap();
        let (_, fax) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| Fax::demo(scene, None, window, cx))
            })
            .unwrap()
        });
        fax
    }

    #[gpui_kit::test]
    fn demo_mode_offers_a_demo_update_and_sends_no_request(cx: &mut TestAppContext) {
        let fax = demo(cx);
        fax.update(cx, |fax, cx| {
            assert_eq!(fax.updates.state, State::Idle);
            fax.update_key(cx);
            let State::Available { update, install } = &fax.updates.state else {
                panic!("no demo update");
            };
            assert!(update.version > Version::running());
            assert_eq!(*install, Ok(()));
            fax.dismiss_update(cx);
            assert!(fax.updates.dismissed.is_some());
            // A check on demand shows a dismissed version again.
            fax.check_updates(true, cx);
            assert!(fax.updates.dismissed.is_none());
            fax.toggle_auto_check(cx);
            assert!(!fax.updates.auto);
        });
    }

    #[gpui_kit::test]
    fn the_channel_changes_the_update_on_offer_and_not_a_running_install(cx: &mut TestAppContext) {
        let fax = demo(cx);
        let window = cx.update(|cx| cx.windows()[0]);
        let offered = |fax: &Fax| fax.updates.state.update().unwrap().version;
        fax.update(cx, |fax, cx| fax.check_updates(false, cx));
        cx.update_window(window, |_, window, cx| {
            fax.update(cx, |fax, cx| {
                assert!(!offered(fax).is_preview());
                fax.open_settings(window, cx);
                fax.scroll_settings_to_end();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            window.click("channel-preview", cx);
        })
        .unwrap();
        fax.update(cx, |fax, cx| {
            assert_eq!(fax.updates.channel, Channel::Preview);
            assert!(offered(fax).is_preview());
            fax.update_key(cx);
            fax.set_channel(Channel::Stable, cx);
            assert_eq!(fax.updates.channel, Channel::Stable);
            assert!(matches!(fax.updates.state, State::Installing(_)));
            assert!(offered(fax).is_preview());
        });
    }

    #[gpui_kit::test]
    fn the_install_waits_for_the_user_and_a_check_does_not_interrupt_it(cx: &mut TestAppContext) {
        let fax = demo(cx);
        fax.update(cx, |fax, cx| {
            fax.check_updates(false, cx);
            assert!(matches!(fax.updates.state, State::Available { .. }));
            fax.update_key(cx);
            assert!(matches!(fax.updates.state, State::Installing(_)));
            fax.check_updates(false, cx);
            assert!(matches!(fax.updates.state, State::Installing(_)));
            fax.update_key(cx);
            assert!(matches!(fax.updates.state, State::Installing(_)));
        });
    }

    #[gpui_kit::test]
    fn a_message_with_content_blocks_the_restart(cx: &mut TestAppContext) {
        let fax = demo(cx);
        let window = cx.update(|cx| cx.windows()[0]);
        cx.update_window(window, |_, window, cx| {
            fax.update(cx, |fax, cx| {
                fax.demo_update("installed", cx);
                fax.open_compose(window, cx);
                fax.update_key(cx);
                assert_eq!(fax.status.as_ref(), "Send or close the message first, then restart");
                fax.compose = None;
                fax.update_key(cx);
                assert_eq!(fax.status.as_ref(), "Demo mode does not restart");
                assert!(matches!(fax.updates.state, State::Installed { .. }));
            });
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn a_send_in_the_undo_send_hold_blocks_the_restart(cx: &mut TestAppContext) {
        use crate::ui::test_support::{inbox, press};
        use gpui_kit::SharedString;
        use gpui_kit::test::TestWindowExt;

        let (window, fax) = inbox(cx, true);
        cx.update(|cx| {
            fax.update(cx, |fax, cx| {
                fax.fixture = Some(Vec::new());
                fax.demo_drafts(false, cx);
                fax.drafts.undo_send = 10;
                fax.demo_update("installed", cx);
            })
        });
        press(cx, window, "c");
        cx.update_window(window, |_, window, cx| {
            window.input("ann@example.com,", cx);
            window.render_frame(cx);
            window.click(SharedString::from("compose-send"), cx);
        })
        .unwrap();
        cx.run_until_parked();
        let restart = |cx: &mut TestAppContext| {
            cx.update(|cx| {
                fax.update(cx, |fax, cx| {
                    fax.update_key(cx);
                    fax.status.to_string()
                })
            })
        };
        // The composer is closed, but the message waits in the hold.
        assert!(cx.read(|cx| fax.read(cx).compose.is_none()));
        assert_eq!(restart(cx), "Wait until the message is sent, then restart");
        // After the hold, the send of demo mode fails. The message is a draft in
        // Gmail, so the restart can go.
        cx.executor().advance_clock(std::time::Duration::from_secs(11));
        cx.run_until_parked();
        assert_eq!(restart(cx), "Demo mode does not restart");
    }

    #[gpui_kit::test]
    fn a_scheduled_send_that_runs_or_the_late_question_blocks_the_restart(cx: &mut TestAppContext) {
        let fax = demo(cx);
        let entry = |draft: &str| crate::schedule::Entry {
            draft: draft.into(),
            message: "m1".into(),
            at: 1_000,
            from: None,
            sending: false,
        };
        fax.update(cx, |fax, cx| {
            fax.demo_update("installed", cx);
            let schedule = &mut fax.scheduled.schedule;
            // A message that waits for its time does not block: the next start
            // reads the schedule.
            schedule.add(entry("d1"), 0).unwrap();
            fax.update_key(cx);
            assert_eq!(fax.status.as_ref(), "Demo mode does not restart");

            fax.scheduled.schedule.sending("d1");
            fax.update_key(cx);
            assert_eq!(fax.status.as_ref(), "Wait until the message is sent, then restart");

            let schedule = &mut fax.scheduled.schedule;
            schedule.sent("d1");
            schedule.add(entry("d2"), 0).unwrap();
            assert!(schedule.due(1_000 + 16 * 60).is_empty());
            assert!(schedule.asked().is_some());
            fax.update_key(cx);
            assert_eq!(fax.status.as_ref(), "Answer the question about the late message first");
        });
    }

    fn act(cx: &mut TestAppContext, action: impl gpui_kit::Action) {
        let window = cx.update(|cx| cx.windows()[0]);
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.dispatch_action(Box::new(action), cx);
        })
        .unwrap();
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn the_menu_items_do_what_their_keys_do(cx: &mut TestAppContext) {
        let fax = demo(cx);
        cx.update(crate::menu::set);
        act(cx, crate::menu::CheckForUpdates);
        cx.read(|cx| assert!(matches!(fax.read(cx).updates.state, State::Available { .. })));
        act(cx, crate::menu::OpenSettings);
        cx.read(|cx| assert!(fax.read(cx).settings.is_some()));
    }

    #[gpui_kit::test]
    fn cmd_shift_u_runs_one_time_with_the_menu_keys(cx: &mut TestAppContext) {
        let fax = demo(cx);
        cx.update(crate::menu::set);
        let window = cx.update(|cx| cx.windows()[0]);
        cx.update_window(window, |_, window, cx| window.press("cmd-shift-u", cx))
            .unwrap();
        cx.run_until_parked();
        // A second run would start the install of the demo update.
        cx.read(|cx| assert!(matches!(fax.read(cx).updates.state, State::Available { .. })));
    }

    #[gpui_kit::test]
    fn the_menu_items_do_nothing_on_the_setup_screen(cx: &mut TestAppContext) {
        let fax = demo(cx);
        fax.update(cx, |fax, _| {
            fax.gmail = None;
            fax.config = Err("No setup".into());
        });
        act(cx, crate::menu::CheckForUpdates);
        act(cx, crate::menu::OpenSettings);
        cx.read(|cx| {
            let fax = fax.read(cx);
            assert_eq!(fax.updates.state, State::Idle);
            assert!(fax.settings.is_none());
        });
    }

    #[gpui_kit::test]
    fn a_place_that_fax_cannot_write_offers_the_release_page(cx: &mut TestAppContext) {
        let fax = demo(cx);
        fax.update(cx, |fax, cx| {
            fax.demo_update("link", cx);
            fax.update_key(cx);
            assert!(matches!(fax.updates.state, State::Available { install: Err(_), .. }));
        });
    }
}
