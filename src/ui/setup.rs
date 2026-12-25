//! Setup. The setup screen shows when no Google OAuth client is configured: the
//! steps in Google Cloud with their links, the import of the client file and two
//! fields for the client. The row "Jev key" of the
//! settings page (`settings.rs`) adds the TypeSafe API key to the keychain, or
//! removes it.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::confirm::Question;

use super::{Fax, icon, primary_button};
use crate::config::{self, KeySource};
use crate::control::{Control as _, input};
use crate::theme::{self, Palette};

/// A path with `~` for the home folder.
fn shown(path: &std::path::Path) -> String {
    let home = dirs::home_dir().unwrap_or_default();
    match path.strip_prefix(&home) {
        Ok(rest) if home.components().count() > 1 => format!("~/{}", rest.display()),
        _ => path.display().to_string(),
    }
}

/// The section of `docs/setup.md` with the steps in Google Cloud.
const GUIDE: &str = "https://github.com/dlhck/fax/blob/main/docs/setup.md#google-setup";

/// A step in Google Cloud, with the pages that it needs.
struct Step {
    text: &'static str,
    links: &'static [(&'static str, &'static str)],
}

/// The steps for one person: a client in Personal mode. Only the Google account that
/// made it can sign in. It has no consent screen to set up and no weekly sign-in. The
/// guide has the steps for an organization.
const STEPS: [Step; 3] = [
    Step {
        text: "Open Google Cloud with the account that you want to use in Fax. Choose Desktop \
               app, create the client, and click Download JSON.",
        links: &[("Open Google Cloud", "https://console.cloud.google.com/auth/overview/personal")],
    },
    Step {
        text: "Enable these two APIs in the same project.",
        links: &[
            ("Gmail API", "https://console.cloud.google.com/apis/enableflow;apiid=gmail.googleapis.com"),
            (
                "Google Calendar API",
                "https://console.cloud.google.com/apis/enableflow;apiid=calendar-json.googleapis.com",
            ),
        ],
    },
    Step { text: "Give the JSON file to Fax.", links: &[] },
];

/// A link that opens `url` in the browser.
fn link(id: &'static str, label: &'static str, url: &'static str, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_1()
        .text_color(p.brand_text)
        .cursor_pointer()
        .hover(|style| style.underline())
        .control_on(gpui_kit::transparent_black(), p)
        .role(Role::Link)
        .child(label)
        .child(icon("external-link", p.brand_text).size(px(12.)))
        .on_click(move |_, _, cx| {
            // In a capture, the browser would take the focus.
            if !crate::focus_guard::in_capture() {
                cx.open_url(url);
            }
        })
}

#[derive(Default)]
pub(super) struct Setup {
    form: Option<Form>,
    /// Demo mode has no configuration. This is its Jev key.
    pub(super) demo_key: Option<KeySource>,
    /// The dialog of the setup file. See `setup_file.rs`.
    pub(super) file: Option<super::setup_file::Dialog>,
    _events: Vec<Subscription>,
}

struct Form {
    id: Entity<InputState>,
    secret: Entity<InputState>,
}

impl Setup {
    /// Close the fields of the setup screen.
    pub(super) fn close_form(&mut self) {
        self.form = None;
        self._events.clear();
    }
}

impl Fax {
    /// Show the fields for a Google client. The setup screen shows them while the
    /// configuration has no client.
    pub fn open_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = cx.new(|cx| InputState::new(window, cx).placeholder("Client ID"));
        let secret = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Client secret")
                .masked(true)
        });
        for input in [&id, &secret] {
            let events =
                cx.subscribe_in(input, window, |this, _, event: &InputEvent, window, cx| {
                    if let InputEvent::PressEnter { .. } = event {
                        this.save_client(window, cx);
                    }
                });
            self.setup._events.push(events);
        }
        self.setup.form = Some(Form { id, secret });
        cx.notify();
    }

    /// Put the focus into the field of the client ID.
    pub(super) fn focus_client_id(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = &self.setup.form {
            form.id.update(cx, |input, cx| input.focus(window, cx));
        }
    }

    fn save_client(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.setup.form else {
            return;
        };
        let id = form.id.read(cx).value().trim().to_string();
        let secret = form.secret.read(cx).value().trim().to_string();
        if id.is_empty() || secret.is_empty() {
            return self.set_status("Paste the client ID and the client secret", cx);
        }
        // Demo mode writes no file.
        if self.fixture.is_some() {
            return self.set_status("Demo mode saves nothing", cx);
        }
        if let Err(error) = config::save_client(&id, &secret) {
            return self.set_status(format!("Not saved: {error}"), cx);
        }
        self.config = config::load();
        cx.emit(super::accounts::Request::Config);
        if self.config.is_ok() {
            self.setup.close_form();
            self.focus.focus(window, cx);
            self.set_status("", cx);
        }
        cx.notify();
    }

    /// The setup screen: what is missing, the steps in Google Cloud and the fields.
    pub(super) fn render_setup(&self, problem: &str, p: Palette, cx: &mut Context<Self>) -> Div {
        let last = STEPS.len() - 1;
        let mut import = Some(self.render_setup_import(p, cx));
        let steps = STEPS.iter().enumerate().map(|(index, step)| {
            div()
                .flex()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(20.))
                        .rounded_full()
                        .bg(p.selected)
                        .text_size(theme::TEXT_MINI)
                        .text_color(p.text_secondary)
                        .child((index + 1).to_string()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .text_color(p.text_secondary)
                        .child(step.text)
                        .when(!step.links.is_empty(), |body| {
                            body.child(div().flex().gap_4().children(
                                step.links.iter().map(|(label, url)| link(label, label, url, p)),
                            ))
                        })
                        .children(import.take_if(|_| index == last)),
                )
        });
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w(px(480.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(theme::TEXT_TITLE)
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .child("Set up a Google client"),
                    )
                    .child(div().text_color(p.text_tertiary).child(format!(
                        "{problem}. Fax needs an OAuth client of your own to read Gmail."
                    ))),
            )
            .child(div().flex().flex_col().gap_4().children(steps))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .text_color(p.text_tertiary)
                    .child("For a Google Workspace organization, use the")
                    .child(link("setup-guide", "setup guide", GUIDE, p)),
            )
            .when_some(self.setup.form.as_ref(), |column, form| {
                column.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .pt_5()
                        .border_t_1()
                        .border_color(p.border)
                        .child(
                            div()
                                .text_color(p.text_secondary)
                                .child("Or paste the client ID and the client secret."),
                        )
                        .child(input(&form.id, p))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().flex_1().min_w_0().child(input(&form.secret, p)))
                                .child(
                                    super::setup_file::button(
                                        "setup-save",
                                        "Save",
                                        None,
                                        p.text,
                                        p,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, window, cx| this.save_client(window, cx),
                                    )),
                                ),
                        )
                        .child(
                            div()
                                .text_size(theme::TEXT_MINI)
                                .text_color(p.text_tertiary)
                                .child(format!(
                                    "Fax saves the client secret in the macOS keychain and the \
                                     client ID in {}.",
                                    shown(&config::path())
                                )),
                        ),
                )
            })
    }

    /// The source of the Jev key, or `None` without a key.
    pub(super) fn jev_key(&self) -> Option<KeySource> {
        match &self.config {
            Ok(config) => config.jev_key_from,
            Err(_) => self.setup.demo_key,
        }
    }

    /// The field of the Jev key on the settings page. Enter saves the key.
    pub(super) fn jev_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> (Entity<InputState>, Subscription) {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("TypeSafe API key")
                .masked(true)
        });
        let events = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.save_jev(window, cx);
            }
        });
        (input, events)
    }

    fn save_jev(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = self.settings.as_ref().map(|page| &page.jev) else {
            return;
        };
        let key = input.read(cx).value().trim().to_string();
        if key.is_empty() || self.jev_key().is_some() {
            return;
        }
        match &mut self.config {
            Ok(config) => {
                if let Err(error) = config::store_jev_key(&key) {
                    return self.set_status(format!("Key not saved: {error}"), cx);
                }
                config.typesafe_api_key = Some(key);
                config.jev_key_from = Some(KeySource::Keychain);
            }
            // Demo mode has no keychain.
            Err(_) => self.setup.demo_key = Some(KeySource::Keychain),
        }
        // The page stays. The old field forgets the key.
        self.reset_jev(window, cx);
        self.focus.focus(window, cx);
        self.set_status("Jev key saved", cx);
        cx.emit(super::accounts::Request::Config);
        self.triage_unsorted(cx);
    }

    pub(super) fn remove_jev(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.jev_key() != Some(KeySource::Keychain) {
            return;
        }
        match &mut self.config {
            Ok(config) => {
                if let Err(error) = config::delete_jev_key() {
                    return self.set_status(format!("Key not removed: {error}"), cx);
                }
                config.typesafe_api_key = None;
                config.jev_key_from = None;
            }
            Err(_) => self.setup.demo_key = None,
        }
        self.reset_jev(window, cx);
        self.set_status("Jev key removed", cx);
        cx.emit(super::accounts::Request::Config);
    }

    /// The line at the bottom of the sidebar while Jev has no key.
    pub(super) fn render_jev_off(&self, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("jev-off")
            .control_on(gpui_kit::transparent_black(), p)
            .flex()
            .gap_1()
            .min_w_0()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, window, cx| this.open_jev(window, cx)))
            .child(div().flex_none().child("Jev is off."))
            .child(
                div()
                    .truncate()
                    .text_color(p.text_secondary)
                    .hover(|style| style.text_color(p.text))
                    .child("Add key"),
            )
    }

    /// The row "Jev key" of the settings page.
    pub(super) fn render_jev_settings(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let row = super::settings::row("key-round", "Jev key");
        let row = match (self.jev_key(), &self.settings) {
            (None, Some(page)) => row
                .help(
                    "Jev sorts the inbox into Action required and Everything else. For each \
                     new inbox thread, Fax sends the newest message to api.typesafe.ai.",
                )
                .below(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(input(&page.jev, p)))
                        .child(primary_button("jev-save", "Save to keychain", p).on_click(
                            cx.listener(|this, _, window, cx| this.save_jev(window, cx)),
                        )),
                ),
            (None, None) => row,
            (Some(KeySource::Keychain), _) => row
                .help("The Jev key is in the macOS keychain.")
                .control(
                    super::setup_file::button("jev-remove", "Remove key", None, p.destructive_text, p)
                        .on_click(cx.listener(|this, _, window, cx| this.ask(Question::RemoveJevKey, window, cx)))
                        .test_support(),
                ),
            (Some(source), _) => row.help(format!(
                "The Jev key comes from {}. Change it there.",
                match source {
                    KeySource::Env => "the variable TYPESAFE_API_KEY".to_string(),
                    _ => shown(&config::path()),
                }
            )),
        };
        row.render(p)
    }
}

#[cfg(test)]
mod tests {
    use super::STEPS;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext as _, TestAppContext, WindowAppearance, WindowOptions};
    use crate::ui::Fax;
    use crate::theme;
    use crate::ui::test_support::{inbox, opened, press};

    #[test]
    fn the_steps_name_the_client_type_and_open_the_pages_of_google_cloud() {
        let text = STEPS.map(|step| step.text).join(" ");
        for part in ["account that you want to use", "Desktop app", "Download JSON", "same project"] {
            assert!(text.contains(part), "{part}");
        }
        let links: Vec<_> = STEPS.iter().flat_map(|step| step.links).collect();
        for part in ["/auth/overview/personal", "=gmail.googleapis.com", "=calendar-json.googleapis.com"] {
            assert!(links.iter().any(|(_, url)| url.ends_with(part)), "{part}");
        }
        assert!(links.iter().all(|(_, url)| url.starts_with("https://console.cloud.google.com/")));
    }

    fn jev_key(cx: &mut TestAppContext, fax: &gpui_kit::Entity<Fax>) -> Option<crate::config::KeySource> {
        cx.update(|cx| fax.read(cx).jev_key())
    }

    #[gpui_kit::test]
    fn cmd_comma_adds_and_removes_the_jev_key_in_demo_mode(cx: &mut TestAppContext) {
        use crate::config::KeySource;
        let (window, fax) = inbox(cx, true);
        assert_eq!(jev_key(cx, &fax), None);
        press(cx, window, "cmd-,");
        cx.update_window(window, |_, window, cx| window.input("ts_demo_0000", cx))
            .unwrap();
        press(cx, window, "enter");
        assert_eq!(jev_key(cx, &fax), Some(KeySource::Keychain));
        cx.update(|cx| {
            let fax = fax.read(cx);
            // The page stays, and its new field is empty.
            let page = fax.settings.as_ref().unwrap();
            assert!(page.jev.read(cx).value().is_empty());
            assert_eq!(fax.status, "Jev key saved");
        });
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click("jev-remove", cx)
        })
            .unwrap();
        assert_eq!(jev_key(cx, &fax), Some(KeySource::Keychain), "the click only asks");
        press(cx, window, "enter");
        assert_eq!(jev_key(cx, &fax), None);
        cx.update(|cx| assert!(fax.read(cx).settings.is_some()));
        press(cx, window, "escape");
        cx.update(|cx| assert!(fax.read(cx).settings.is_none()));
    }

    #[gpui_kit::test]
    fn a_test_build_keeps_the_jev_key_out_of_the_keychain(cx: &mut TestAppContext) {
        let (window, fax) = inbox(cx, false);
        press(cx, window, "cmd-,");
        cx.update_window(window, |_, window, cx| window.input("ts_demo_0000", cx))
            .unwrap();
        press(cx, window, "enter");
        assert_eq!(jev_key(cx, &fax), None);
        cx.update(|cx| {
            let fax = fax.read(cx);
            assert!(fax.status.starts_with("Key not saved"), "{}", fax.status);
            assert!(fax.settings.is_some());
        });
    }

    #[gpui_kit::test]
    fn the_setup_screen_saves_no_file_in_a_test_build(cx: &mut TestAppContext) {
        let opening = cx.update(|cx| {
            gpui_kit::init(cx);
            theme::load_fonts(cx);
            theme::apply(Default::default(), WindowAppearance::Dark, cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| {
                    let mut fax = Fax::new(Err("No Google OAuth client".into()), None, window, cx);
                    fax.open_setup(window, cx);
                    fax
                })
            })
        });
        let (window, fax) = opened(cx, opening);
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            fax.update(cx, |fax, cx| fax.focus_client_id(window, cx));
            window.input("123-abc.apps.googleusercontent.com", cx);
        })
        .unwrap();
        press(cx, window, "tab");
        cx.update_window(window, |_, window, cx| window.input("demo-secret", cx))
            .unwrap();
        press(cx, window, "enter");
        cx.update(|cx| {
            let fax = fax.read(cx);
            assert!(fax.config.is_err());
            assert!(fax.status.starts_with("Not saved: A test build"), "{}", fax.status);
        });
    }
}
