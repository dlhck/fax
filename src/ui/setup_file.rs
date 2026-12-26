//! The setup file in the app. Settings (`⌘,`) exports it and imports it, and has
//! the Google client with Sign out and Remove. The setup screen imports it with a
//! button, a drop and `⌘O`. A double-click in Finder opens it too. An import
//! shows what the file holds and what it replaces, and changes nothing before
//! the user confirms. It never starts a sign-in and never sends a request.

use std::path::PathBuf;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::accounts::Request;
use super::actions::kbd;
use super::confirm::Question;
use super::{Fax, cancel_button, icon, primary_button, settings};
use crate::config::{self, KeySource};
use crate::control::{self, Control as _, Look, check_box};
use crate::setup_file::{self, Client, SetupFile};
use crate::theme::{self, Palette};

pub(super) enum Dialog {
    /// What goes into an export.
    Export { client: bool, jev: bool },
    /// A file to import, before the user confirms.
    Confirm(SetupFile),
    Error(String),
}

/// The Google client of demo mode. Not the form of a real client: the release
/// workflow stops when the binary contains the suffix of a Google client ID.
const DEMO_ID: &str = "123456789012-demo.apps.example.com";

/// The setup file of demo mode. Demo mode reads no file and saves nothing.
fn demo_file() -> SetupFile {
    SetupFile {
        client: Some(Client {
            id: DEMO_ID.into(),
            secret: "demo-secret-0000".into(),
        }),
        jev_key: Some("ts_demo_0000000000".into()),
    }
}

/// Whether the app may open a file panel. A test build and a capture never do.
fn may_open_panel() -> bool {
    !cfg!(test) && !crate::focus_guard::in_capture()
}

/// What an import does on this Mac, one line for each part of the file.
/// `client` is the Google client of this Mac and its source, `jev` the source of
/// the Jev key. With `own`, the new client is for the account that shows only.
fn effects(
    file: &SetupFile,
    client: Option<(&str, KeySource)>,
    own: bool,
    jev: Option<KeySource>,
    signed_in: bool,
) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(new) = &file.client {
        lines.push(match client {
            None => "Adds the Google client. You can then sign in.".into(),
            Some((_, KeySource::Env)) => {
                "Not imported: the Google client comes from FAX_GOOGLE_CLIENT_ID.".into()
            }
            Some((id, _)) if id == new.id => "Replaces the secret of the same Google client.".into(),
            Some(_) if own && signed_in => {
                "Only this account uses the new Google client. Fax signs it out. The other accounts stay \
                 signed in."
                    .into()
            }
            Some(_) if own => "Only this account uses the new Google client. The other accounts keep theirs.".into(),
            Some((id, _)) if signed_in => {
                format!("Replaces the Google client {id}. Fax signs you out.")
            }
            Some((id, _)) => format!("Replaces the Google client {id}."),
        });
    }
    if file.jev_key.is_some() {
        lines.push(match jev {
            None => "Adds the Jev key to the keychain.".into(),
            Some(KeySource::Keychain) => "Replaces the Jev key in the keychain.".into(),
            Some(KeySource::Env) => "Not imported: the Jev key comes from TYPESAFE_API_KEY.".into(),
            Some(_) => "Not imported: the Jev key comes from config.json.".into(),
        });
    }
    lines
}

impl Fax {
    pub(super) fn setup_file_is_open(&self) -> bool {
        self.setup.file.is_some()
    }

    /// The Google client of this Mac and its source. Demo mode has the client of
    /// its setup file while it shows the inbox.
    fn current_client(&self) -> Option<(String, KeySource)> {
        match &self.config {
            Ok(config) => Some((config.google_client_id.clone(), config.client_from)),
            Err(_) if self.fixture.is_some() && self.gmail.is_some() => {
                Some((DEMO_ID.into(), KeySource::Keychain))
            }
            Err(_) => None,
        }
    }

    /// All that an export can hold.
    fn exportable(&self) -> SetupFile {
        match &self.config {
            Ok(config) => SetupFile {
                client: Some(Client {
                    id: config.google_client_id.clone(),
                    secret: config.google_client_secret.clone(),
                }),
                jev_key: config.typesafe_api_key.clone(),
            },
            Err(_) => {
                let demo = demo_file();
                SetupFile {
                    client: self.current_client().and(demo.client),
                    jev_key: self.jev_key().and(demo.jev_key),
                }
            }
        }
    }

    fn show_setup_file(&mut self, dialog: Dialog, window: &mut Window, cx: &mut Context<Self>) {
        self.setup.file = Some(dialog);
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn close_setup_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.setup.file = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// The keys of the setup file. `true` when the key did something.
    pub(super) fn setup_file_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if let Some(dialog) = &mut self.setup.file {
            match (dialog, key) {
                (_, "escape") => self.close_setup_file(window, cx),
                (Dialog::Export { client, .. }, "c") => *client = !*client,
                (Dialog::Export { jev, .. }, "j") => *jev = !*jev,
                (Dialog::Export { .. }, "enter") => self.save_export(window, cx),
                (Dialog::Confirm(_), "enter") => self.confirm_import(window, cx),
                (Dialog::Error(_), "enter") => self.close_setup_file(window, cx),
                // The dialog is modal: the keys of the list do nothing.
                _ => return !modifiers.platform,
            }
            cx.notify();
            return true;
        }
        let setup_screen = self.gmail.is_none() && (self.config.is_err() || self.setup.own_client || self.setup.other_client);
        let settings = self.settings.is_some();
        if !modifiers.platform || !(setup_screen || settings) {
            return false;
        }
        match (key, modifiers.shift) {
            ("o", false) => self.import_setup_file(window, cx),
            ("s", false) if settings => self.open_export(window, cx),
            _ => return false,
        }
        true
    }

    // ---- export ----

    pub(super) fn open_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let all = self.exportable();
        if all.client.is_none() && all.jev_key.is_none() {
            return self.set_status("Fax has no Google client and no Jev key to export", cx);
        }
        let dialog = Dialog::Export {
            client: all.client.is_some(),
            jev: all.jev_key.is_some(),
        };
        self.show_setup_file(dialog, window, cx);
    }

    fn save_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Export { client, jev }) = self.setup.file else {
            return;
        };
        let all = self.exportable();
        let file = SetupFile {
            client: all.client.filter(|_| client),
            jev_key: all.jev_key.filter(|_| jev),
        };
        if file.client.is_none() && file.jev_key.is_none() {
            return;
        }
        self.close_setup_file(window, cx);
        if self.fixture.is_some() {
            return self.set_status("Demo mode saves nothing", cx);
        }
        if !may_open_panel() {
            return;
        }
        let folder = dirs::document_dir().or_else(dirs::home_dir).unwrap_or_default();
        let name = format!("Fax.{}", setup_file::EXTENSION);
        let chosen = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = chosen.await else {
                return;
            };
            let written = setup_file::write(&path, &file);
            this.update_in(cx, |this, window, cx| match written {
                Ok(()) => this.set_status("Setup file saved. Share it with a password manager", cx),
                Err(error) => this.show_setup_file(Dialog::Error(error), window, cx),
            })
            .ok();
        })
        .detach();
    }

    // ---- import ----

    /// Import with the open panel. Demo mode opens no panel and shows its setup file.
    pub(super) fn import_setup_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.fixture.is_some() {
            return self.show_setup_file(Dialog::Confirm(demo_file()), window, cx);
        }
        if !may_open_panel() {
            return;
        }
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            this.update_in(cx, |this, window, cx| this.import_paths(paths, window, cx))
                .ok();
        })
        .detach();
    }

    /// Import the first of these files: from the open panel, a drop or Finder. The
    /// path does not go into the state of the app.
    pub(super) fn import_paths(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        // Demo mode reads no file of this Mac.
        if self.fixture.is_some() {
            return self.show_setup_file(Dialog::Confirm(demo_file()), window, cx);
        }
        let Some(path) = paths.first() else {
            return;
        };
        self.setup.google_file = setup_file::is_google(path);
        let dialog = match setup_file::read(path) {
            Ok(file) => Dialog::Confirm(file),
            Err(error) => Dialog::Error(error),
        };
        self.show_setup_file(dialog, window, cx);
    }

    /// Open a Fax link or import a setup file from macOS.
    pub fn open_urls(&mut self, urls: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let (actions, files): (Vec<_>, Vec<_>) = urls.iter().partition(|url| super::external::handles(url));
        let paths: Vec<PathBuf> = files.into_iter().filter_map(|url| setup_file::file_path(url)).collect();
        if !paths.is_empty() {
            self.import_paths(paths, window, cx);
        }
        for url in actions {
            self.open_external(url, window, cx);
        }
    }

    /// Show the text of a setup file as an import. Only scenes use it.
    pub(super) fn import_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = match setup_file::parse(text.as_bytes()) {
            Ok(file) => Dialog::Confirm(file),
            Err(error) => Dialog::Error(error),
        };
        self.show_setup_file(dialog, window, cx);
    }

    /// Show the text of a client file of Google Cloud as an import. Only scenes use it.
    pub(super) fn import_google_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = match setup_file::parse_google(text.as_bytes()) {
            Ok(file) => Dialog::Confirm(file),
            Err(error) => Dialog::Error(error),
        };
        self.show_setup_file(dialog, window, cx);
    }

    fn confirm_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Confirm(file)) = &self.setup.file else {
            return;
        };
        let file = file.clone();
        let old = self.current_client();
        // A new client signs out and drops the queued changes. When changes wait, the
        // first import only says so.
        let new_client = file.client.as_ref().is_some_and(|client| {
            !matches!(old, Some((_, KeySource::Env))) && old.as_ref().is_none_or(|(id, _)| *id != client.id)
        });
        if new_client && !self.confirm_drop(cx) {
            return;
        }
        if self.fixture.is_some() {
            self.close_setup_file(window, cx);
            return self.set_status("Demo mode saves nothing", cx);
        }
        if let Some(client) = &file.client
            && !matches!(old, Some((_, KeySource::Env)))
            && let Err(error) = self.store_client(&client.id, &client.secret, cx)
        {
            let error = format!("Fax did not import the Google client: {error}");
            return self.show_setup_file(Dialog::Error(error), window, cx);
        }
        let jev_added = file.jev_key.is_some() && matches!(self.jev_key(), None | Some(KeySource::Keychain));
        if let Some(key) = file.jev_key.as_deref().filter(|_| jev_added)
            && let Err(error) = config::store_jev_key(key)
        {
            let error = format!("Fax did not import the Jev key: {error}");
            return self.show_setup_file(Dialog::Error(error), window, cx);
        }
        self.config = config::load(self.account);
        let new = self.current_client().map(|(id, _)| id);
        // A new client signs out, also before Gmail loads: the scheduled and held
        // messages of the old account must not go out through the new client.
        if old.map(|(id, _)| id) != new {
            self.sign_out(cx);
        }
        cx.emit(Request::Config);
        self.close_setup_file(window, cx);
        if self.config.is_ok() {
            self.setup.close_form();
        }
        if file.client.is_some() && self.gmail.is_none() {
            self.setup.own_client = self.setup.google_file && self.config.is_ok();
        }
        self.set_status("File imported", cx);
        if jev_added && self.gmail.is_some() {
            self.triage_unsorted(cx);
        }
    }

    // ---- the Google client ----

    pub(super) fn settings_sign_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_settings(window, cx);
        self.sign_out(cx);
        cx.emit(Request::Remove);
    }

    /// Remove the Google client of the account, or the one of `config.json`, and its
    /// secret, and sign out the accounts that use it.
    pub(super) fn remove_client(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.current_client(), Some((_, KeySource::Keychain | KeySource::File))) {
            return;
        }
        if self.fixture.is_some() {
            return self.set_status("Demo mode saves nothing", cx);
        }
        let own = self.has_own_client();
        let removed = if own { config::remove_own_client(self.account) } else { config::remove_client() };
        if let Err(error) = removed {
            return self.set_status(format!("Client not removed: {error}"), cx);
        }
        self.close_settings(window, cx);
        self.sign_out(cx);
        if !own {
            cx.emit(Request::Client);
        }
        self.config = config::load(self.account);
        if self.config.is_err() {
            self.open_setup(window, cx);
        }
        self.set_status("Google client removed", cx);
    }

    // ---- render ----

    /// The row "Google client" of the settings page.
    pub(super) fn render_client_settings(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let client = self.current_client();
        let source = match &client {
            Some((_, KeySource::Env)) => Some("It comes from FAX_GOOGLE_CLIENT_ID. Change it there."),
            Some((_, KeySource::Build)) => Some("It is part of this build of Fax."),
            _ => None,
        };
        let removable = matches!(client, Some((_, KeySource::Keychain | KeySource::File)));
        let row = settings::row("user-round-key", "Google client").control(
            div()
                .flex()
                .gap_2()
                .when(self.gmail.is_some(), |row| {
                    row.child(
                        button("settings-sign-out", "Sign out", None, p.text, p).on_click(
                            cx.listener(|this, _, window, cx| this.ask(Question::SignOut, window, cx)),
                        ),
                    )
                })
                .when(removable, |row| {
                    row.child(
                        button("settings-remove-client", "Remove", None, p.destructive_text, p)
                            .on_click(cx.listener(|this, _, window, cx| this.ask(Question::RemoveClient, window, cx))),
                    )
                }),
        );
        let source = source.or_else(|| {
            let several = client.is_some() && super::accounts::has_others(self.account, cx);
            several.then_some(if self.has_own_client() {
                "Only this account uses it."
            } else {
                "The accounts without their own client use it. An import adds a client for this account only."
            })
        });
        let row = match client {
            Some((id, _)) => row.help(id),
            None => row,
        };
        let row = match source {
            Some(source) => row.below(div().text_color(p.text_secondary).child(source)),
            None => row,
        };
        row.render(p)
    }

    /// The row "Setup file" of the settings page.
    pub(super) fn render_setup_file_settings(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        settings::row("file-key", "Setup file")
            .help("A setup file gives the Google client and the Jev key of this Mac to another Mac.")
            .control(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        button("settings-import", "Import…", Some("⌘O"), p.text, p).on_click(
                            cx.listener(|this, _, window, cx| this.import_setup_file(window, cx)),
                        ),
                    )
                    .child(
                        button("settings-export", "Export…", Some("⌘S"), p.text, p)
                            .on_click(cx.listener(|this, _, window, cx| this.open_export(window, cx))),
                    ),
            )
            .render(p)
    }

    /// The button of the setup screen and the hint of the drop.
    pub(super) fn render_setup_import(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                primary_button("setup-import", "Choose file…", p)
                    .key("Choose file…", "⌘O")
                    .on_click(cx.listener(|this, _, window, cx| this.import_setup_file(window, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(theme::TEXT_MINI)
                    .text_color(p.text_tertiary)
                    .child("Or drop it on this window. A .faxsetup file of your organization works too."),
            )
    }

    /// The dialog of the setup file. The web views are hidden while it shows.
    pub(super) fn render_setup_file(&self, p: Palette, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let dialog = self.setup.file.as_ref()?;
        let row = |label: &'static str, value: String| {
            div()
                .flex()
                .gap_3()
                .child(div().flex_none().w(px(112.)).text_color(p.text_tertiary).child(label))
                .child(div().flex_1().min_w_0().text_color(p.text).child(value))
        };
        let (title, body, action): (&str, Div, Option<&'static str>) = match dialog {
            Dialog::Export { client, jev } => {
                let all = self.exportable();
                let choice = |id: &'static str, on: bool, label: &'static str, detail: Option<String>, key: &'static str| {
                    let available = detail.is_some();
                    div()
                        .id(id)
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(available, |row| row.cursor_pointer())
                        .child(check_box(on && available, p))
                        .child(
                            div()
                                .flex_none()
                                .text_color(if available { p.text } else { p.text_quaternary })
                                .child(label),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(p.text_tertiary)
                                .child(detail.unwrap_or_else(|| "None on this Mac".into())),
                        )
                        .child(kbd(key, p))
                };
                let body = div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        choice(
                            "export-client",
                            *client,
                            "Google client",
                            all.client.as_ref().map(|client| client.id.clone()),
                            "C",
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(Dialog::Export { client, .. }) = &mut this.setup.file {
                                *client = !*client;
                            }
                            cx.notify();
                        })),
                    )
                    .child(
                        choice(
                            "export-jev",
                            *jev,
                            "Jev key",
                            all.jev_key.as_deref().map(setup_file::mask),
                            "J",
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(Dialog::Export { jev, .. }) = &mut this.setup.file {
                                *jev = !*jev;
                            }
                            cx.notify();
                        })),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .p(px(10.))
                            .rounded(theme::RADIUS_8)
                            .bg(p.selected)
                            .child(icon("triangle-alert", p.destructive_text))
                            .child(div().flex_1().min_w_0().text_color(p.text_secondary).child(
                                "The file contains the client secret and the Jev key as plain \
                                 text. Anyone with the file can use them. Share it in a password \
                                 manager, not by mail or chat.",
                            )),
                    );
                ("Export setup file", body, Some("Save…"))
            }
            Dialog::Confirm(file) => {
                let client = self.current_client();
                let lines = effects(
                    file,
                    client.as_ref().map(|(id, from)| (id.as_str(), *from)),
                    file.client.as_ref().is_some_and(|client| self.client_target(&client.id, cx).is_some()),
                    self.jev_key(),
                    self.gmail.is_some(),
                );
                let body = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .when_some(file.client.as_ref(), |body, client| {
                        body.child(row("Client ID", client.id.clone()))
                            .child(row("Client secret", setup_file::mask(&client.secret)))
                    })
                    .when_some(file.jev_key.as_deref(), |body, key| {
                        body.child(row("Jev key", setup_file::mask(key)))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .mt_2()
                            .pt_3()
                            .border_t_1()
                            .border_color(p.border)
                            .child(div().text_color(p.text_tertiary).child("On this Mac"))
                            .children(lines.into_iter().map(|line| {
                                div().text_color(p.text_secondary).child(line)
                            })),
                    )
                    .when_some(self.drop_warning(), |body, warning| {
                        body.child(
                            div()
                                .flex()
                                .gap_2()
                                .p(px(10.))
                                .rounded(theme::RADIUS_8)
                                .bg(p.selected)
                                .child(icon("triangle-alert", p.destructive_text))
                                .child(div().flex_1().min_w_0().text_color(p.text_secondary).child(warning)),
                        )
                    })
                    .child(
                        div()
                            .text_size(theme::TEXT_MINI)
                            .text_color(p.text_tertiary)
                            .child("The import sends no request and does not sign in."),
                    );
                let title = match file.jev_key {
                    Some(_) => "Import setup file",
                    None => "Import Google client",
                };
                (title, body, Some("Import"))
            }
            Dialog::Error(error) => (
                "File not imported",
                div().text_color(p.destructive_text).child(error.clone()),
                None,
            ),
        };
        let confirm = match action {
            Some(label) => primary_button("setup-file-confirm", label, p)
                .key(label, "↵")
                .on_click(cx.listener(|this, _, window, cx| match this.setup.file {
                    Some(Dialog::Export { .. }) => this.save_export(window, cx),
                    _ => this.confirm_import(window, cx),
                })),
            None => primary_button("setup-file-confirm", "OK", p)
                .on_click(cx.listener(|this, _, window, cx| this.close_setup_file(window, cx))),
        };
        let footer = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(10.))
            .border_t_1()
            .border_color(p.border)
            .child(div().flex_1())
            .when(action.is_some(), |footer| {
                footer.child(
                    cancel_button("setup-file-cancel", p)
                        .on_click(cx.listener(|this, _, window, cx| this.close_setup_file(window, cx))),
                )
            })
            .child(confirm);
        let content = div()
            .id("setup-file")
            .flex()
            .flex_col()
            .w(px(480.))
            .rounded(theme::RADIUS_12)
            .bg(p.menu)
            .shadow(p.overlay_shadow())
            .overflow_hidden()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(44.))
                    .px(px(16.))
                    .border_b_1()
                    .border_color(p.border)
                    .child(icon("file-key", p.text_tertiary))
                    .child(div().font_weight(theme::WEIGHT_SEMIBOLD).child(title)),
            )
            .child(body.p(px(16.)))
            .child(footer);
        Some(
            div()
                .id("setup-file-overlay")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .justify_center()
                .items_start()
                .pt(px(96.))
                .bg(p.scrim)
                .on_click(cx.listener(|this, _, window, cx| this.close_setup_file(window, cx)))
                .child(content),
        )
    }
}

/// An outline button with a color for its text, and its key.
pub(super) fn button(
    id: &'static str,
    label: impl Into<SharedString>,
    key: Option<&'static str>,
    color: Hsla,
    p: Palette,
) -> Stateful<Div> {
    let label = label.into();
    control::button(id, label.clone(), Look::Outline, p)
        .text_color(color)
        .when_some(key, |button, key| button.key(label, key))
}

#[cfg(test)]
mod tests {
    // No `use super::*`: it would bring in GPUI's `test` macro.
    use super::{DEMO_ID, demo_file, effects, may_open_panel};
    use crate::config::KeySource;
    use crate::setup_file::{self, SetupFile};

    fn file(client: bool, jev: bool) -> SetupFile {
        let demo = demo_file();
        SetupFile {
            client: demo.client.filter(|_| client),
            jev_key: demo.jev_key.filter(|_| jev),
        }
    }

    #[test]
    fn the_confirmation_says_what_the_import_adds_and_replaces() {
        assert_eq!(
            effects(&file(true, true), None, false, None, false),
            [
                "Adds the Google client. You can then sign in.",
                "Adds the Jev key to the keychain."
            ]
        );
        let old = Some(("1-old.apps.example.com", KeySource::Keychain));
        assert_eq!(
            effects(&file(true, false), old, false, Some(KeySource::Keychain), true),
            ["Replaces the Google client 1-old.apps.example.com. Fax signs you out."]
        );
        assert_eq!(
            effects(&file(true, false), old, false, None, false),
            ["Replaces the Google client 1-old.apps.example.com."]
        );
        let same = Some((DEMO_ID, KeySource::Build));
        assert_eq!(
            effects(&file(true, true), same, false, Some(KeySource::Keychain), true),
            [
                "Replaces the secret of the same Google client.",
                "Replaces the Jev key in the keychain."
            ]
        );
    }

    #[test]
    fn the_confirmation_names_what_the_import_cannot_change() {
        let env = Some(("1-env.apps.example.com", KeySource::Env));
        assert_eq!(
            effects(&file(true, true), env, false, Some(KeySource::Env), true),
            [
                "Not imported: the Google client comes from FAX_GOOGLE_CLIENT_ID.",
                "Not imported: the Jev key comes from TYPESAFE_API_KEY."
            ]
        );
        assert_eq!(
            effects(&file(false, true), None, false, Some(KeySource::File), false),
            ["Not imported: the Jev key comes from config.json."]
        );
    }

    #[test]
    fn a_test_build_opens_no_panel() {
        assert!(!may_open_panel());
    }

    #[test]
    fn the_demo_file_has_no_real_client() {
        let file = demo_file();
        let client = file.client.unwrap();
        assert!(!setup_file::is_client_id(&client.id));
        assert!(!client.secret.starts_with("GOCSPX-"));
    }
}

#[cfg(test)]
mod app_tests {
    // No `use super::*`: it would bring in GPUI's `test` macro.
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext, WindowAppearance, WindowOptions};

    use super::Dialog;
    use crate::ui::test_support::opened;
    use crate::config::{Config, KeySource};
    use crate::setup_file::SetupFile;
    use crate::ui::Fax;
    use crate::ui::scenes::find;

    fn open(
        cx: &mut TestAppContext,
        build: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::Context<Fax>) -> Fax + 'static,
    ) -> (AnyWindowHandle, Entity<Fax>) {
        let opening = cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::apply(Default::default(), WindowAppearance::Dark, cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| build(window, cx))
            })
        });
        let (window, fax) = opened(cx, opening);
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            fax.update(cx, |fax, cx| fax.focus.focus(window, cx));
        })
        .unwrap();
        (window, fax)
    }

    fn keys(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &str) {
        for key in keys.split(' ') {
            cx.update_window(window, |_, window, cx| window.press(key, cx))
                .unwrap();
        }
    }

    fn with(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        fax: &Entity<Fax>,
        act: impl FnOnce(&mut Fax, &mut gpui_kit::Window, &mut gpui_kit::Context<Fax>),
    ) {
        cx.update_window(window, |_, window, cx| fax.update(cx, |fax, cx| act(fax, window, cx)))
            .unwrap();
    }

    fn demo(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Fax>) {
        let scene = find("inbox").unwrap();
        open(cx, move |window, cx| Fax::demo(scene, None, window, cx))
    }

    fn dialog(cx: &mut TestAppContext, fax: &Entity<Fax>) -> Option<String> {
        cx.update(|cx| {
            fax.read(cx).setup.file.as_ref().map(|dialog| match dialog {
                Dialog::Export { client, jev } => format!("export {client} {jev}"),
                Dialog::Confirm(file) => format!(
                    "confirm {} {}",
                    file.client.is_some(),
                    file.jev_key.is_some()
                ),
                Dialog::Error(error) => format!("error {error}"),
            })
        })
    }

    fn status(cx: &mut TestAppContext, fax: &Entity<Fax>) -> String {
        cx.update(|cx| fax.read(cx).status.to_string())
    }

    #[gpui_kit::test]
    fn demo_mode_shows_the_import_and_saves_nothing(cx: &mut TestAppContext) {
        let (window, fax) = demo(cx);
        keys(cx, window, "cmd-, cmd-o");
        assert_eq!(dialog(cx, &fax).as_deref(), Some("confirm true true"));
        // The dialog shows above the settings page.
        cx.update(|cx| assert!(fax.read(cx).settings.is_some()));
        keys(cx, window, "enter");
        assert_eq!(dialog(cx, &fax), None);
        assert_eq!(status(cx, &fax), "Demo mode saves nothing");
        cx.update(|cx| assert!(fax.read(cx).config.is_err()));
    }

    #[gpui_kit::test]
    fn the_export_choice_toggles_with_its_keys_and_escape_closes_it(cx: &mut TestAppContext) {
        let (window, fax) = demo(cx);
        keys(cx, window, "cmd-, cmd-s");
        assert_eq!(dialog(cx, &fax).as_deref(), Some("export true true"));
        keys(cx, window, "c");
        assert_eq!(dialog(cx, &fax).as_deref(), Some("export false true"));
        keys(cx, window, "j");
        assert_eq!(dialog(cx, &fax).as_deref(), Some("export false false"));
        // Nothing to save: the dialog stays.
        keys(cx, window, "enter");
        assert_eq!(dialog(cx, &fax).as_deref(), Some("export false false"));
        keys(cx, window, "j enter");
        assert_eq!(dialog(cx, &fax), None);
        assert_eq!(status(cx, &fax), "Demo mode saves nothing");
        keys(cx, window, "cmd-, cmd-s escape");
        assert_eq!(dialog(cx, &fax), None);
    }

    #[gpui_kit::test]
    fn a_hostile_file_shows_an_error_without_its_values(cx: &mut TestAppContext) {
        let (window, fax) = demo(cx);
        with(cx, window, &fax, |fax, window, cx| {
            fax.import_text(r#"{ "version": 1, "refresh_token": "hidden-value" }"#, window, cx)
        });
        let shown = dialog(cx, &fax).unwrap();
        assert!(shown.starts_with("error The file has a field"), "{shown}");
        assert!(!shown.contains("hidden-value"));
        keys(cx, window, "enter");
        assert_eq!(dialog(cx, &fax), None);
    }

    fn signed_out(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Fax>) {
        open(cx, |window, cx| {
            let config = Config {
                google_client_id: "1-old.apps.example.com".into(),
                google_client_secret: "old-secret".into(),
                client_from: KeySource::Keychain,
                own: false,
                typesafe_api_key: None,
                jev_key_from: None,
            };
            Fax::new(Ok(config), None, window, cx)
        })
    }

    #[gpui_kit::test]
    fn an_import_changes_nothing_before_the_user_confirms(cx: &mut TestAppContext) {
        let (window, fax) = signed_out(cx);
        let dir = std::env::temp_dir().join(format!("fax-import-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Team.faxsetup");
        std::fs::write(&path, r#"{ "version": 1, "jev_key": "ts_demo_0000000000" }"#).unwrap();
        let wrong = dir.join("Team.json");
        std::fs::write(&wrong, "{}").unwrap();

        with(cx, window, &fax, |fax, window, cx| fax.import_paths(vec![wrong], window, cx));
        assert_eq!(dialog(cx, &fax).as_deref(), Some("error The file is not the client file of Google Cloud."));

        let other = dir.join("Team.txt");
        with(cx, window, &fax, |fax, window, cx| fax.import_paths(vec![other], window, cx));
        assert_eq!(
            dialog(cx, &fax).as_deref(),
            Some("error Choose the JSON file of Google Cloud or a .faxsetup file.")
        );

        // The suffix is put together here, so that the binary has no client ID.
        let id = format!("1-abc.{}", ["apps", "googleusercontent", "com"].join("."));
        let google = dir.join("client_secret.json");
        std::fs::write(
            &google,
            format!(r#"{{ "installed": {{ "client_id": "{id}", "client_secret": "demo-secret" }} }}"#),
        )
        .unwrap();
        with(cx, window, &fax, |fax, window, cx| fax.import_paths(vec![google], window, cx));
        assert_eq!(dialog(cx, &fax).as_deref(), Some("confirm true false"));
        cx.update(|cx| {
            let config = fax.read(cx).config.as_ref().unwrap();
            assert_eq!(config.google_client_id, "1-old.apps.example.com");
        });

        let url = format!("file://{}", path.display());
        with(cx, window, &fax, |fax, window, cx| fax.open_urls(vec![url], window, cx));
        assert_eq!(dialog(cx, &fax).as_deref(), Some("confirm false true"));
        cx.update(|cx| assert_eq!(fax.read(cx).jev_key(), None));
        keys(cx, window, "escape");
        assert_eq!(dialog(cx, &fax), None);
        cx.update(|cx| assert_eq!(fax.read(cx).jev_key(), None));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[gpui_kit::test]
    fn a_test_build_imports_nothing_into_the_keychain(cx: &mut TestAppContext) {
        let (window, fax) = signed_out(cx);
        cx.update(|cx| {
            fax.update(cx, |fax, _| {
                fax.setup.file = Some(Dialog::Confirm(SetupFile {
                    client: None,
                    jev_key: Some("ts_demo_0000000000".into()),
                }))
            })
        });
        keys(cx, window, "enter");
        let shown = dialog(cx, &fax).unwrap();
        assert!(shown.starts_with("error Fax did not import the Jev key"), "{shown}");
        assert!(!shown.contains("ts_demo"));
        cx.update(|cx| assert_eq!(fax.read(cx).jev_key(), None));
    }
}
