//! Setup. The setup screen shows when no Google OAuth client is configured: the
//! new client in Google Cloud, the import of its file and two fields for the client.
//! Then Fax knows the project of the client, and the second screen has the links to
//! its APIs and the sign-in. The row "Jev key" of the
//! settings page (`settings.rs`) adds the TypeSafe API key to the keychain, or
//! removes it.

use std::sync::{Arc, LazyLock};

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

/// The prompt for an AI agent that guides the user through the setup. The agent gives the
/// client file to Fax with `open`, so Fax still asks before it imports the file.
const AGENT_PROMPT: &str = include_str!("setup_prompt.md");

/// The logos of the agents on the setup screen, and the size of each one on its tile. The
/// file of Codex has a margin, so its image is as large as the tile.
static AGENTS: LazyLock<[(Arc<Image>, Pixels); 3]> = LazyLock::new(|| {
    let logo = |svg: &[u8]| Arc::new(Image::from_bytes(ImageFormat::Svg, svg.to_vec()));
    [
        (logo(include_bytes!("../../assets/agents/claude.svg")), px(26.)),
        (logo(include_bytes!("../../assets/agents/codex.svg")), px(40.)),
        (logo(include_bytes!("../../assets/agents/antigravity.svg")), px(26.)),
    ]
});

/// The page for a new client in Personal mode. Only the Google account that made it can
/// sign in. It has no consent screen to set up and no weekly sign-in. The guide has the
/// steps for an organization.
const NEW_CLIENT: &str = "https://console.cloud.google.com/auth/overview/personal";
const GMAIL_API: &str = "gmail.googleapis.com";
pub(super) const CALENDAR_API: &str = "calendar-json.googleapis.com";

/// The number of the Google Cloud project of a client: the digits before the first `-`
/// of the client ID.
fn project_of(client_id: &str) -> Option<&str> {
    let (number, _) = client_id.split_once('-')?;
    (!number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())).then_some(number)
}

/// The page that turns `api` on. With a project, it is the page that Google names in the
/// error of an API that is off. Without one, Google asks for the project.
pub(super) fn api_url(api: &str, project: Option<&str>) -> String {
    match project {
        Some(project) => format!("https://console.developers.google.com/apis/api/{api}/overview?project={project}"),
        None => format!("https://console.cloud.google.com/apis/enableflow;apiid={api}"),
    }
}

/// A step of the setup with its number.
fn step(number: usize, text: &'static str, p: Palette) -> (Div, Div) {
    let row = div().flex().gap_3().child(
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
            .child(number.to_string()),
    );
    let body = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_2()
        .text_color(p.text_secondary)
        .child(text);
    (row, body)
}

/// The title of a setup screen and the line below it.
fn heading(title: &'static str, text: String, p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(theme::TEXT_TITLE)
                .font_weight(theme::WEIGHT_SEMIBOLD)
                .child(title),
        )
        .child(div().text_color(p.text_tertiary).child(text))
}

/// The title of one of the two ways on the setup screen.
fn way(title: &'static str) -> Div {
    div().font_weight(theme::WEIGHT_SEMIBOLD).child(title)
}

/// A link that opens `url` in the browser.
pub(super) fn link(id: &'static str, label: &'static str, url: impl Into<String>, p: Palette) -> Stateful<Div> {
    let url = url.into();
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
                cx.open_url(&url);
            }
        })
}

#[derive(Default)]
pub(super) struct Setup {
    form: Option<Form>,
    /// The setup screen shows the fields of the form.
    paste: bool,
    /// The last file of an import is a client file of Google Cloud.
    pub(super) google_file: bool,
    /// The user added a client of their own in this session and did not sign in yet. The
    /// sign-in then shows the last steps of the setup.
    pub(super) own_client: bool,
    /// The setup screen shows while the account has a client: the user adds a client for
    /// this account only.
    pub(super) other_client: bool,
    /// The last sync failed because the Gmail API is off for the client.
    pub(super) gmail_off: bool,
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
        self.paste = false;
        self.other_client = false;
        self._events.clear();
    }

    /// A session starts.
    pub(super) fn connected(&mut self) {
        self.own_client = false;
        self.other_client = false;
        self.gmail_off = false;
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

    /// Show the setup screen for a client that only this account uses.
    pub(super) fn open_other_client(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_setup(window, cx);
        self.setup.other_client = true;
        self.set_status("", cx);
    }

    /// Go back to the sign-in with the client that the account has. False when the setup
    /// screen of `open_other_client` does not show.
    pub(super) fn close_other_client(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.setup.other_client {
            return false;
        }
        self.setup.close_form();
        self.focus.focus(window, cx);
        self.set_status("", cx);
        true
    }

    /// The project of the Google client.
    pub(super) fn project(&self) -> Option<String> {
        let config = self.config.as_ref().ok()?;
        project_of(&config.google_client_id).map(Into::into)
    }

    /// Show the fields and put the focus into the field of the client ID.
    pub(super) fn focus_client_id(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.setup.paste = true;
        cx.notify();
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
        if let Err(error) = self.store_client(&id, &secret, cx) {
            return self.set_status(format!("Not saved: {error}"), cx);
        }
        cx.emit(super::accounts::Request::Config);
        if self.config.is_ok() {
            self.setup.close_form();
            self.setup.own_client = true;
            self.focus.focus(window, cx);
            self.set_status("", cx);
        }
        cx.notify();
    }

    /// The setup screen: the new client in Google Cloud, its file and the fields.
    pub(super) fn render_setup(&self, problem: &str, p: Palette, cx: &mut Context<Self>) -> Div {
        // A start without a client is not a problem.
        let problem = match problem {
            config::NO_CLIENT => String::new(),
            problem => format!("{problem}. "),
        };
        let (create, create_body) = step(
            1,
            "Open Google Cloud with the account that you want to use in Fax. Choose Desktop \
             app, create the client, and click Download JSON.",
            p,
        );
        let (give, give_body) = step(2, "Give the JSON file to Fax.", p);
        let classic = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap_5()
            .py_5()
            .child(way("Do it yourself"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(create.child(create_body.child(
                        div().flex().child(link("new-client", "Open Google Cloud", NEW_CLIENT, p)),
                    )))
                    .child(give.child(give_body.child(self.render_setup_import(p, cx)))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .text_color(p.text_tertiary)
                    .child("Setting up an organization? Use the")
                    .child(link("setup-guide", "setup guide", GUIDE, p)),
            )
            .when(self.setup.form.is_some() && !self.setup.paste, |column| {
                column.child(
                    div().flex().child(
                        div()
                            .id("setup-paste")
                            .control_on(gpui_kit::transparent_black(), p)
                            .cursor_pointer()
                            .text_color(p.text_tertiary)
                            .hover(|style| style.text_color(p.text))
                            .on_click(cx.listener(|this, _, window, cx| this.focus_client_id(window, cx)))
                            .child("Paste the client ID and the secret instead"),
                    ),
                )
            })
            .when_some(self.setup.form.as_ref().filter(|_| self.setup.paste), |column, form| {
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
                                .child("Paste the client ID and the client secret."),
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
            });
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w(px(840.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_8()
                    .child(
                        heading(
                            if self.setup.other_client { "Add a Google client for this account" } else { "Connect Gmail" },
                            if self.setup.other_client {
                                "Only this account uses the new client. The other accounts keep theirs.".into()
                            } else {
                                format!(
                                    "{problem}Fax has no server. It connects to Gmail with a free Google \
                                     client that belongs to you. You do this once."
                                )
                            },
                            p,
                        )
                        .flex_1()
                        .min_w_0(),
                    )
                    .child(if self.setup.other_client {
                        super::setup_file::button("setup-back", "Back", Some("Esc"), p.text, p)
                            .flex_none()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_other_client(window, cx);
                            }))
                            .test_support()
                            .into_any_element()
                    } else {
                        self.render_try_demo(p, cx).into_any_element()
                    }),
            )
            .child(div().flex().gap_8().child(self.render_setup_agent(p, cx)).child(classic))
    }

    /// The card for the setup with an AI agent: the logos, the prompt and its button.
    fn render_setup_agent(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let logos = AGENTS.iter().map(|(logo, size)| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(40.))
                .rounded(theme::RADIUS_8)
                .overflow_hidden()
                .bg(gpui_kit::white())
                .shadow(p.control_shadow())
                .child(img(logo.clone()).flex_none().size(*size))
        });
        // The prompt takes the height that the other way leaves. It scrolls, so the user can
        // read all of it before an agent gets it.
        let preview = div()
            .relative()
            .flex_1()
            .min_h(px(168.))
            .rounded(theme::RADIUS_8)
            .border_1()
            .border_color(p.border)
            .bg(p.bg)
            .overflow_hidden()
            .child(
                div()
                    .id("setup-prompt")
                    .absolute()
                    .inset_0()
                    .overflow_y_scroll()
                    .px_3()
                    .pt_3()
                    .pb_8()
                    .font_family(theme::MONO)
                    .text_size(theme::TEXT_MICRO)
                    .line_height(px(17.))
                    .text_color(p.text_secondary)
                    .child(AGENT_PROMPT.trim_end()),
            )
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .h(px(40.))
                    .bg(linear_gradient(
                        0.,
                        linear_color_stop(p.bg, 0.),
                        linear_color_stop(p.bg.opacity(0.), 1.),
                    )),
            );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap_4()
            .p_5()
            .rounded(theme::RADIUS_12)
            .border_1()
            .border_color(p.border)
            .bg(p.panel)
            .child(div().flex().gap_2().children(logos))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(way("Let your agent guide you"))
                    .child(div().text_color(p.text_secondary).child(
                        "Paste this prompt into Claude Code, Codex, Antigravity or another agent \
                         on this Mac.",
                    )),
            )
            .child(preview)
            .child(
                super::setup_file::button("setup-agent", "Copy agent prompt", None, p.text, p)
                    .justify_center()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(AGENT_PROMPT.into()));
                        this.set_status("Prompt copied. Paste it into your agent.", cx);
                    }))
                    .test_support(),
            )
    }

    /// The sign-in after the user added a client of their own: the APIs of its project,
    /// then Google.
    pub(super) fn render_setup_finish(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let project = self.project();
        let (apis, apis_body) = step(3, "Open both pages and click Enable on each one.", p);
        let (sign_in, sign_in_body) = step(
            4,
            "Sign in with the account that made the client. When Google shows boxes for the \
             permissions, select all of them.",
            p,
        );
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w(px(480.))
            .child(heading("Turn on Gmail and sign in", "Fax has your Google client. Two steps are left.".into(), p))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(apis.child(apis_body.child(
                        div()
                            .flex()
                            .gap_4()
                            .child(link("gmail-api", "Gmail API", api_url(GMAIL_API, project.as_deref()), p))
                            .child(link(
                                "calendar-api",
                                "Google Calendar API",
                                api_url(CALENDAR_API, project.as_deref()),
                                p,
                            )),
                    )))
                    .child(sign_in.child(sign_in_body.child(
                        div().flex().child(
                            primary_button("sign-in", "Continue with Google", p)
                                .on_click(cx.listener(|this, _, _, cx| this.sign_in(cx))),
                        ),
                    ))),
            )
            .child(
                div().flex().child(
                    super::setup_file::button("setup-other", "Use another client file…", Some("⌘O"), p.text, p)
                        .on_click(cx.listener(|this, _, window, cx| this.import_setup_file(window, cx))),
                ),
            )
    }

    /// The empty list while the Gmail API is off for the client. Fax tries again when the
    /// window becomes active.
    pub(super) fn render_gmail_off(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .justify_center()
            .gap_3()
            .px_6()
            .child(div().font_weight(theme::WEIGHT_SEMIBOLD).child("The Gmail API is off"))
            .child(div().text_color(p.text_secondary).child(
                "Click Enable on the page of Google, then come back to Fax. Google can need a few \
                 minutes until the change applies.",
            ))
            .child(div().flex().child(link(
                "gmail-api-on",
                "Turn on the Gmail API",
                api_url(GMAIL_API, self.project().as_deref()),
                p,
            )))
            .child(
                div().flex().child(
                    super::setup_file::button("gmail-api-retry", "Try again", None, p.text, p)
                        .on_click(cx.listener(|this, _, _, cx| this.sync(cx)))
                        .test_support(),
                ),
            )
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
    use super::{CALENDAR_API, GMAIL_API, api_url, project_of};
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext as _, TestAppContext, WindowAppearance, WindowOptions};
    use crate::ui::Fax;
    use crate::theme;
    use crate::ui::test_support::{inbox, opened, press};

    #[test]
    fn the_api_pages_open_the_project_of_the_client() {
        assert_eq!(project_of("123456-abc.apps.example.com"), Some("123456"));
        for id in ["scene", "-abc", "12a-abc", "1&x=2-abc", ""] {
            assert_eq!(project_of(id), None, "{id}");
        }
        assert_eq!(
            api_url(GMAIL_API, Some("123456")),
            "https://console.developers.google.com/apis/api/gmail.googleapis.com/overview?project=123456"
        );
        assert_eq!(
            api_url(CALENDAR_API, None),
            "https://console.cloud.google.com/apis/enableflow;apiid=calendar-json.googleapis.com"
        );
    }

    #[gpui_kit::test]
    fn the_setup_screen_copies_the_prompt_for_an_agent(cx: &mut TestAppContext) {
        let (window, fax) = inbox(cx, true);
        cx.update_window(window, |_, window, cx| {
            fax.update(cx, |fax, cx| {
                fax.gmail = None;
                fax.config = Err(crate::config::NO_CLIENT.into());
                fax.open_setup(window, cx);
            });
            window.render_frame(cx);
            window.click("setup-agent", cx);
        })
        .unwrap();
        let text = cx.update(|cx| cx.read_from_clipboard()).and_then(|item| item.text()).unwrap();
        for part in [super::NEW_CLIENT, GMAIL_API, CALENDAR_API, super::GUIDE, "open -a Fax", "Never print the file"] {
            assert!(text.contains(part), "{part}");
        }
        cx.update(|cx| assert!(fax.read(cx).status.starts_with("Prompt copied")));
    }

    /// Without a Jev key, the sidebar has no status line. So the list must show the error.
    #[gpui_kit::test]
    fn the_list_says_that_the_gmail_api_is_off_until_a_sync_works(cx: &mut TestAppContext) {
        let (window, fax) = inbox(cx, false);
        let retry = |cx: &mut TestAppContext| {
            cx.update_window(window, |_, window, cx| {
                fax.update(cx, |fax, cx| {
                    fax.threads.clear();
                    fax.listed.clear();
                    fax.run = None;
                    cx.notify();
                });
                window.render_frame(cx);
                window.try_find("gmail-api-retry").is_some()
            })
            .unwrap()
        };
        assert!(!retry(cx));
        cx.update(|cx| fax.update(cx, |fax, cx| fax.run_failed(anyhow::anyhow!(crate::net::GMAIL_OFF), cx)));
        assert!(retry(cx));
        cx.update(|cx| fax.update(cx, |fax, _| fax.setup.connected()));
        assert!(!retry(cx));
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
            fax.update(cx, |fax, cx| fax.focus_client_id(window, cx));
            window.render_frame(cx);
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
