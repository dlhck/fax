//! Several Gmail accounts. Each account has a session of its own: a `Fax`. All sessions
//! run, so each account syncs, notifies and sends its scheduled mail, and one of them
//! shows. `Accounts` is the root view of the window: it has the sessions. A session asks
//! it for a change with a `Request`.
//!
//! The switcher opens from the profile in the sidebar. It shows the accounts of the
//! global `Directory`, where each session reports its name, its unread count and what
//! waits (`Fax::report`). `⌘1` to `⌘9` show an account at once. `⌘0` shows the inboxes
//! of all accounts in one list: see `unified`.
//!
//! The settings, the templates, the Jev key, the Google client and the updates belong to
//! the app. The updates are in one session (`Fax::updates_in`), and the others show them.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::confirm::Question;
use super::unified::Sessions;
use super::{Fax, View, avatar, icon, profile, setup_file};
use crate::accounts::{Account, Directory, Entry, Live};
use crate::config::{self, Config};
use crate::control::Control as _;
use crate::oauth;
use crate::theme::{self, Palette};

const WIDTH: Pixels = px(300.);

/// What a session asks of `Accounts`.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Show(Account),
    /// The session opened "All inboxes": the others give their inbox to the list.
    Unify,
    /// A thread of the session opened in "All inboxes": show the session.
    Forward,
    /// Show the sign-in of a new account.
    Add,
    /// The user signed out of the account of the session: it leaves the list.
    Remove,
    /// A setting of the app changed.
    Settings,
    /// The Jev key changed, or `config.json` got its Google client.
    Config,
    /// The Google client changed. The other accounts signed in with the old one.
    Client,
    /// A status of the updates, for the session that shows.
    Status(SharedString),
    /// Restart when no session blocks it.
    Restart,
    /// Show demo mail in place of the setup screen. See `demo_mail`.
    Demo,
    /// Go back from the demo mail to the setup screen.
    EndDemo,
}

impl EventEmitter<Request> for Fax {}

/// The list has an account that is not `account`.
pub(super) fn has_others(account: Account, cx: &App) -> bool {
    cx.try_global::<Directory>()
        .is_some_and(|directory| directory.others(account).next().is_some())
}

struct Session {
    fax: Entity<Fax>,
    _requests: Subscription,
    /// The unified list of the session that shows has the rows of this one.
    _changes: Subscription,
}

pub struct Accounts {
    sessions: Vec<Session>,
    /// The session with the updates. It stays when the user removes its account.
    pub(super) updates: Entity<Fax>,
    /// The requests of `updates` after its account went.
    _updates_requests: Option<Subscription>,
    /// The demo mail, while it shows. It is not an account. See `demo_mail`.
    pub(super) demo: Option<super::demo_mail::Demo>,
    _subscriptions: [Subscription; 2],
}

impl Accounts {
    /// Start a session for each account of the list.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut directory = Directory::load();
        let token = |account| config::load(account).ok().and_then(|_| oauth::stored_refresh_token(account));
        // A version of Fax with one account had no list.
        if directory.entries.is_empty() && token(Account::FIRST).is_some() {
            directory.put(Account::FIRST, "");
        }
        Self::with(directory, config::load, token, window, cx)
    }

    fn with(
        directory: Directory,
        config: impl Fn(Account) -> Result<Config, String>,
        token: impl Fn(Account) -> Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let active = directory.active;
        let mut accounts: Vec<Account> = directory.entries.iter().map(|entry| entry.account).collect();
        if accounts.is_empty() {
            accounts.push(active);
        }
        cx.set_global(directory);
        let faxes: Vec<Entity<Fax>> = accounts
            .into_iter()
            .map(|account| cx.new(|cx| Fax::open(account, config(account), token(account), window, cx)))
            .collect();
        let updates = faxes[0].clone();
        let mut this = Self {
            sessions: Vec::new(),
            _subscriptions: [
                cx.observe_global::<Directory>(|_, cx| cx.notify()),
                cx.observe(&updates, |_, _, cx| cx.notify()),
            ],
            updates,
            _updates_requests: None,
            demo: None,
        };
        for fax in faxes {
            this.add(fax, window, cx);
        }
        this.active(cx).update(cx, |fax, cx| fax.front(window, cx));
        this
    }

    fn add(&mut self, fax: Entity<Fax>, window: &mut Window, cx: &mut Context<Self>) {
        let updates = (fax != self.updates).then(|| self.updates.downgrade());
        fax.update(cx, |fax, cx| {
            fax.updates_in = updates;
            fax.back(cx);
        });
        let _requests = cx.subscribe_in(&fax, window, |this, fax, request: &Request, window, cx| {
            this.request(fax, request.clone(), window, cx);
        });
        let _changes = cx.observe(&fax, |this, fax, cx| {
            let shown = this.active(cx);
            if shown != fax && shown.read(cx).view == View::Unified {
                shown.update(cx, |_, cx| cx.notify());
            }
        });
        let account = fax.read(cx).account;
        cx.default_global::<Sessions>().0.push((account, fax.downgrade()));
        self.sessions.push(Session { fax, _requests, _changes });
    }

    fn session(&self, account: Account, cx: &App) -> Option<Entity<Fax>> {
        self.faxes().find(|fax| fax.read(cx).account == account).cloned()
    }

    fn faxes(&self) -> impl Iterator<Item = &Entity<Fax>> {
        self.sessions.iter().map(|session| &session.fax)
    }

    /// The session of the account that shows, also while the demo mail is over it.
    pub fn active(&self, cx: &App) -> Entity<Fax> {
        self.session(cx.global::<Directory>().active, cx)
            .unwrap_or_else(|| self.sessions[0].fax.clone())
    }

    /// The first start: the active session has the updates and the setup screen.
    pub fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.updates.update(cx, |fax, cx| fax.start_updates(cx));
        self.active(cx).update(cx, |fax, cx| {
            if fax.config.is_err() {
                fax.open_setup(window, cx);
            }
        });
    }

    fn show(&mut self, account: Account, window: &mut Window, cx: &mut Context<Self>) {
        let old = self.active(cx);
        let Some(new) = self.session(account, cx).filter(|new| *new != old) else {
            return;
        };
        self.separate(cx);
        old.update(cx, |fax, cx| fax.back(cx));
        cx.global_mut::<Directory>().show(account);
        // The user went away from the sign-in of a new account.
        let account = old.read(cx).account;
        if cx.global::<Directory>().get(account).is_none() {
            if let Err(error) = config::remove_own_client(account) {
                eprintln!("fax: client of a new account not deleted: {error}");
            }
            self.drop_session(&old, cx);
        }
        new.update(cx, |fax, cx| fax.front(window, cx));
        cx.notify();
    }

    /// Each session in "All inboxes" shows its own inbox again.
    fn separate(&self, cx: &mut Context<Self>) {
        for fax in self.faxes() {
            if fax.read(cx).view == View::Unified {
                fax.update(cx, |fax, cx| fax.set_view(View::Inbox, cx));
            }
        }
    }

    fn drop_session(&mut self, fax: &Entity<Fax>, cx: &mut Context<Self>) {
        if let Some(at) = self.sessions.iter().position(|session| session.fax == *fax) {
            let session = self.sessions.remove(at);
            if session.fax == self.updates {
                self._updates_requests = Some(session._requests);
            }
        }
        let account = fax.read(cx).account;
        cx.default_global::<Sessions>().0.retain(|(of, _)| *of != account);
        // The session of the updates stays, and another session can get its number.
        fax.update(cx, |fax, _| fax.account = Account::GONE);
    }

    /// Take the account of `fax` out of the list. Its session has signed out.
    fn remove(&mut self, fax: &Entity<Fax>, cx: &mut Context<Self>) {
        let account = fax.read(cx).account;
        self.drop_session(fax, cx);
        cx.global_mut::<Directory>().remove(account);
        if self.sessions.len() == 1 {
            self.separate(cx);
        }
    }

    fn request(&mut self, from: &Entity<Fax>, request: Request, window: &mut Window, cx: &mut Context<Self>) {
        let others: Vec<Entity<Fax>> = self.faxes().filter(|fax| *fax != from).cloned().collect();
        match request {
            Request::Show(account) => self.show(account, window, cx),
            Request::Unify => {
                // The other sessions ask too when they open the view.
                if self.active(cx) != *from {
                    return;
                }
                for fax in others {
                    fax.update(cx, |fax, cx| {
                        fax.leave_thread(cx);
                        if fax.view != View::Unified {
                            fax.set_view(View::Unified, cx);
                        }
                    });
                }
            }
            Request::Forward => {
                let old = self.active(cx);
                if old == *from {
                    return;
                }
                let place = old.update(cx, |fax, cx| {
                    fax.leave_thread(cx);
                    fax.back(cx);
                    fax.give_place()
                });
                let account = from.read(cx).account;
                cx.global_mut::<Directory>().show(account);
                from.update(cx, |fax, cx| {
                    fax.take_place(place);
                    fax.front(window, cx);
                });
                cx.notify();
            }
            Request::Add => {
                let account = cx.global::<Directory>().free();
                // An account that the user did not finish to add can have left a client.
                if let Err(error) = config::remove_own_client(account) {
                    eprintln!("fax: old client of a new account not deleted: {error}");
                }
                let config = config::load(account);
                let fax = cx.new(|cx| Fax::open(account, config, None, window, cx));
                if fax.read(cx).config.is_err() {
                    fax.update(cx, |fax, cx| fax.open_setup(window, cx));
                }
                self.add(fax, window, cx);
                self.show(account, window, cx);
            }
            Request::Remove => {
                if others.is_empty() {
                    return;
                }
                self.remove(from, cx);
                self.active(cx).update(cx, |fax, cx| fax.front(window, cx));
                cx.notify();
            }
            Request::Settings => {
                for fax in others {
                    fax.update(cx, |fax, cx| {
                        fax.load_settings();
                        cx.notify();
                    });
                }
            }
            Request::Config => {
                for fax in others {
                    fax.update(cx, |fax, cx| {
                        fax.config = config::load(fax.account);
                        if fax.gmail.is_some() && fax.jev_key().is_some() {
                            fax.triage_unsorted(cx);
                        }
                        cx.notify();
                    });
                }
            }
            Request::Client => {
                let account = from.read(cx).account;
                for fax in others {
                    // An account with its own client stays.
                    if fax.read(cx).has_own_client() {
                        continue;
                    }
                    fax.update(cx, |fax, cx| fax.sign_out(cx));
                    self.remove(&fax, cx);
                }
                // The session that asked has no token of the new client, but it shows.
                cx.global_mut::<Directory>().show(account);
                cx.notify();
            }
            Request::Status(text) => {
                let shown = self.shown(cx);
                if shown != *from {
                    shown.update(cx, |fax, cx| fax.set_status(text, cx));
                }
            }
            Request::Demo => self.start_demo(window, cx),
            Request::EndDemo => self.end_demo(window, cx),
            Request::Restart => {
                let blocked = self.faxes().find_map(|fax| {
                    let fax = fax.read(cx);
                    let text = fax.restart_block(cx)?;
                    let address = cx.global::<Directory>().get(fax.account).map_or("", Entry::title);
                    Some(format!("{address}: {text}"))
                });
                match blocked {
                    Some(text) => self.active(cx).update(cx, |fax, cx| fax.set_status(text.clone(), cx)),
                    None => self.updates.update(cx, |fax, cx| fax.relaunch(cx)),
                }
            }
        }
    }

    /// A click on the notification `identifier`: show its account, and open its thread.
    pub fn open_notified(&mut self, identifier: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((account, id)) = Account::of_notification(identifier) else {
            return;
        };
        let Some(fax) = self.session(account, cx) else {
            return;
        };
        self.end_demo(window, cx);
        self.show(account, window, cx);
        fax.update(cx, |fax, cx| fax.open_notified(id, window, cx));
    }
}

impl Render for Accounts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.shown(cx))
    }
}

impl Fax {
    /// The session shows now, or it is the only one.
    pub(super) fn in_front(&self, cx: &App) -> bool {
        cx.try_global::<Directory>().is_none_or(|directory| directory.active == self.account)
    }

    /// The session comes to the front.
    pub(super) fn front(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.load_signatures(cx);
        match &self.compose {
            Some(compose) => {
                let editor = compose.view.read(cx).editor().clone();
                editor.update(cx, |editor, cx| editor.focus(window, cx));
            }
            None => self.focus.focus(window, cx),
        }
        cx.notify();
    }

    /// Another session shows. The native web views draw above it, so they hide. The next
    /// render of this session shows them again.
    pub(super) fn back(&mut self, cx: &mut Context<Self>) {
        self.switcher = None;
        if let Some(still) = &self.still {
            still.update(cx, |still, cx| still.hide(cx));
        }
        self.reply.update(cx, |reply, cx| reply.set_visible(false, cx));
        if let Some(compose) = &self.compose {
            let editor = compose.view.read(cx).editor().clone();
            editor.update(cx, |editor, cx| editor.set_visible(false, cx));
        }
    }

    /// The signatures of the account that shows are the global ones: only it has editors
    /// that the user can reach.
    pub(super) fn load_signatures(&self, cx: &mut Context<Self>) {
        if self.gmail.is_some() && self.fixture.is_none() && self.in_front(cx) {
            cx.set_global(crate::signatures::Signatures::load(self.account));
        }
    }

    /// The settings of the app that a session keeps in memory.
    pub(super) fn load_settings(&mut self) {
        self.drafts.undo_send = config::undo_send_seconds();
        self.show_images = config::shows_images();
        self.notify.load_settings();
    }

    /// Keep the token of a sign-in, unless its address is of another account. `address` is
    /// empty when there is no other account.
    pub(super) fn accept_login(&self, token: &str, address: &str, cx: &mut Context<Self>) -> anyhow::Result<()> {
        if !address.is_empty()
            && let Some(reason) = cx
                .try_global::<Directory>()
                .and_then(|directory| directory.refuses(self.account, address))
        {
            anyhow::bail!(reason);
        }
        oauth::store_refresh_token(self.account, token)?;
        if cx.has_global::<Directory>() {
            cx.global_mut::<Directory>().put(self.account, address);
        }
        Ok(())
    }

    /// Tell the directory what the other sessions show of this one.
    pub(super) fn report(&self, cx: &mut Context<Self>) {
        // Demo mode has the directory of its scene.
        if self.fixture.is_some() {
            return;
        }
        let Some(entry) = cx.try_global::<Directory>().and_then(|directory| directory.get(self.account)) else {
            return;
        };
        let signed_in = self.gmail.is_some();
        let live = Live {
            name: self.me_name.clone(),
            photo: self.photo.clone(),
            signed_in,
            unread: if signed_in { self.inbox_unread() } else { 0 },
            // Signed out, the files have them. `waiting_everywhere` reads the files.
            waiting: if signed_in { self.waiting() } else { (0, 0) },
            asks: self.scheduled.schedule.asked().is_some(),
            own_client: self.has_own_client(),
        };
        let known = self.me.is_empty() || entry.address == self.me;
        if entry.live == live && known {
            return;
        }
        let directory = cx.global_mut::<Directory>();
        directory.set_live(self.account, live);
        directory.put(self.account, &self.me);
    }

    /// The Google client of the session is of its account only.
    pub(super) fn has_own_client(&self) -> bool {
        self.config.as_ref().is_ok_and(|config| config.own)
    }

    /// The account that the Google client `id` is for: this one when it has its own client
    /// or when another account uses the client of the app. Else `None`, the app. A new
    /// secret of the client that the account has goes to the place of the old one.
    pub(super) fn client_target(&self, id: &str, cx: &App) -> Option<Account> {
        if self.config.as_ref().is_ok_and(|config| !config.own && config.google_client_id == id) {
            return None;
        }
        let shared = || {
            let directory = cx.try_global::<Directory>();
            directory.is_some_and(|directory| directory.others(self.account).any(|entry| !entry.live.own_client))
        };
        (self.has_own_client() || shared()).then_some(self.account)
    }

    /// Save the Google client for its target and load the configuration again.
    pub(super) fn store_client(&mut self, id: &str, secret: &str, cx: &App) -> anyhow::Result<()> {
        let target = self.client_target(id, cx);
        config::save_client(target, id, secret)?;
        if target.is_none() {
            // A client of the account without its secret must not hide the new one.
            config::remove_own_client(self.account)?;
        }
        self.config = config::load(self.account);
        Ok(())
    }

    /// What the removal of the Google client drops: it signs out each account that uses it.
    pub(super) fn waiting_everywhere(&self, cx: &App) -> (usize, usize) {
        let others = cx.try_global::<Directory>().into_iter().flat_map(|directory| directory.others(self.account));
        let others = others.filter(|entry| !self.has_own_client() && !entry.live.own_client);
        others.fold(self.waiting(), |sum, entry| {
            let more = if entry.live.signed_in { entry.live.waiting } else { super::offline::in_files(entry.account) };
            (sum.0 + more.0, sum.1 + more.1)
        })
    }

    /// Do `f` in the session that has the updates of the app.
    pub(super) fn in_updates<R>(&self, cx: &mut Context<Self>, f: impl FnOnce(&Fax, &mut Context<Fax>) -> R) -> R {
        match self.updates_in.as_ref().and_then(WeakEntity::upgrade) {
            Some(fax) => fax.update(cx, |fax, cx| f(fax, cx)),
            None => f(self, cx),
        }
    }

    // ---- the switcher ----

    /// The accounts of the switcher. Without a list, as in most scenes, only this one.
    fn accounts(&self, cx: &App) -> Vec<Entry> {
        match cx.try_global::<Directory>() {
            Some(directory) if !directory.entries.is_empty() && !self.is_demo_mail() => directory.entries.clone(),
            _ => vec![Entry {
                live: Live {
                    name: self.me_name.clone(),
                    photo: self.photo.clone(),
                    signed_in: true,
                    ..Live::default()
                },
                ..Entry::new(self.account, &self.me)
            }],
        }
    }

    pub(super) fn open_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let accounts = self.accounts(cx);
        self.switcher = Some(accounts.iter().position(|entry| entry.account == self.account).unwrap_or(0));
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Close the switcher. False when it is not open.
    pub(super) fn close_switcher(&mut self, cx: &mut Context<Self>) -> bool {
        if self.switcher.take().is_none() {
            return false;
        }
        cx.notify();
        true
    }

    /// The row `at` of the switcher: an account, or "Add account" after the last one.
    fn choose_account(&mut self, at: usize, cx: &mut Context<Self>) {
        self.close_switcher(cx);
        match self.accounts(cx).get(at) {
            Some(entry) if entry.account == self.account => {
                if self.view == View::Unified {
                    self.set_view(View::Inbox, cx);
                }
            }
            Some(entry) => cx.emit(Request::Show(entry.account)),
            None => cx.emit(Request::Add),
        }
    }

    /// The keys of the open switcher, and `⌘1` to `⌘9`. True when the key did something.
    pub(super) fn switcher_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        let count = self.accounts(cx).len();
        if modifiers.platform && !modifiers.shift && !modifiers.alt && !modifiers.control {
            if key == "0" && self.has_unified(cx) && self.compose.is_none() && !self.dialog_open() {
                self.close_switcher(cx);
                self.set_view(View::Unified, cx);
                return true;
            }
            let Some(at) = key.parse::<usize>().ok().filter(|at| (1..=count.min(9)).contains(at)) else {
                self.close_switcher(cx);
                return false;
            };
            if self.compose.is_some() || self.dialog_open() {
                return false;
            }
            self.choose_account(at - 1, cx);
            return true;
        }
        let Some(highlight) = self.switcher else {
            return false;
        };
        let rows = count + 1;
        match key {
            "down" | "j" => self.switcher = Some((highlight + 1) % rows),
            "up" | "k" => self.switcher = Some((highlight + rows - 1) % rows),
            "enter" => self.choose_account(highlight, cx),
            "escape" => {
                self.close_switcher(cx);
            }
            // `Tab` moves the focus out of the menu.
            "tab" => {
                self.close_switcher(cx);
                window.focus_next(cx);
            }
            _ => {}
        }
        cx.notify();
        true
    }

    /// The account at the top of the sidebar. A click opens the switcher. A dot says that
    /// another account needs the user.
    pub(super) fn render_profile(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let calls = cx.try_global::<Directory>().is_some_and(|directory| {
            directory.others(self.account).any(|entry| need(&entry.live).is_some())
        });
        div()
            .id("accounts")
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_1()
            .h(px(40.))
            // The avatar keeps its place, and the hover has space around it.
            .ml(px(-6.))
            .pl(px(6.))
            .pr(px(4.))
            .rounded(theme::RADIUS_8)
            .cursor_pointer()
            .hover(|style| style.bg(p.hover))
            .control(p)
            .aria_label("Accounts")
            .on_click(cx.listener(|this, _, window, cx| this.open_switcher(window, cx)))
            .child(profile::profile(&self.me_name, &self.me, self.photo.clone(), p))
            .when(calls, |row| row.child(div().flex_none().size(px(6.)).rounded_full().bg(p.destructive_text)))
            .child(icon("chevrons-up-down", p.text_tertiary).size(px(12.)))
            .test_support()
    }

    pub(super) fn render_switcher(&self, p: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let highlight = self.switcher?;
        let accounts = self.accounts(cx);
        let add = accounts.len();
        let row = |at: usize, cx: &mut Context<Self>| {
            div()
                .id(("account", at))
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .rounded(theme::RADIUS_6)
                .cursor_pointer()
                .when(highlight == at, |row| row.bg(p.hover))
                .pressable(p)
                .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                    if this.switcher.is_some_and(|highlight| highlight != at) {
                        this.switcher = Some(at);
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.choose_account(at, cx)))
        };
        let rows: Vec<_> = accounts
            .iter()
            .enumerate()
            .map(|(at, entry)| {
                let live = &entry.live;
                let own = entry.account == self.account;
                let need = need(live).filter(|_| !own);
                let (first, second) = profile::lines(&live.name, entry.title());
                row(at, cx)
                    .h(px(44.))
                    .aria_label(entry.title().to_string())
                    .aria_selected(own)
                    .map(|row| match live.photo.clone() {
                        Some(photo) => row.child(img(photo).flex_none().size(px(28.)).rounded_full()),
                        None => row.child(avatar(first, px(28.), p).text_size(theme::TEXT_MINI)),
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().font_weight(theme::WEIGHT_MEDIUM).child(first.to_string()))
                            .children(need.or(second).map(|line| {
                                div()
                                    .truncate()
                                    .text_size(theme::TEXT_MINI)
                                    .text_color(if need.is_some() { p.destructive_text } else { p.text_tertiary })
                                    .child(line.to_string())
                            })),
                    )
                    .when(live.unread > 0, |row| {
                        row.child(
                            div()
                                .flex_none()
                                .text_size(theme::TEXT_MINI)
                                .text_color(p.text_tertiary)
                                .child(live.unread.to_string()),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .justify_end()
                            .w(px(22.))
                            .map(|end| match own {
                                true => end.child(icon("check", p.primary).size(px(14.))),
                                false if at < 9 => end.child(div().text_size(theme::TEXT_MINI).text_color(p.text_tertiary).child(format!("⌘{}", at + 1))),
                                false => end,
                            }),
                    )
                    .test_support()
            })
            .collect();
        let list = div()
            .id("switcher")
            .role(Role::Menu)
            .aria_label("Accounts")
            .absolute()
            .left(px(8.))
            .top(px(84.))
            .w(WIDTH)
            .flex()
            .flex_col()
            .p(px(4.))
            .rounded(theme::RADIUS_12)
            .border_1()
            .border_color(p.border)
            .bg(p.menu)
            .shadow(p.overlay_shadow())
            .occlude()
            .children(rows)
            .child(div().h(px(9.)).flex().items_center().child(div().w_full().h_px().bg(p.border)))
            .child(
                row(add, cx)
                    .h(px(32.))
                    .child(div().flex().flex_none().justify_center().w(px(28.)).child(icon("plus", p.text_secondary).size(px(14.))))
                    .child("Add account")
                    .test_support(),
            );
        let close = |this: &mut Fax, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Fax>| {
            this.close_switcher(cx);
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(MouseButton::Left, cx.listener(close))
                .on_mouse_down(MouseButton::Right, cx.listener(close))
                .child(list),
        )
    }

    pub(super) fn welcome_title(&self, cx: &App) -> &'static str {
        let new = cx.try_global::<Directory>().is_some_and(|directory| directory.get(self.account).is_none());
        if new && has_others(self.account, cx) { "Add a Gmail account" } else { "Sign in to Fax" }
    }

    /// Below the sign-in, when other accounts are signed in: the way back to one of them,
    /// and the way to remove an account that is signed out.
    pub(super) fn render_other_accounts(&self, p: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let directory = cx.try_global::<Directory>()?;
        let other = directory.others(self.account).next()?;
        let (account, text) = (other.account, format!("Back to {}", other.title()));
        let own = directory.get(self.account).map(|entry| entry.title().to_string());
        Some(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .when_some(own.clone(), |column, own| {
                    column.child(div().text_color(p.text_secondary).child(format!("{own} is signed out.")))
                })
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            setup_file::button("accounts-back", text, None, p.text, p)
                                .bg(p.panel)
                                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Request::Show(account))))
                                .test_support(),
                        )
                        .when(own.is_some(), |row| {
                            row.child(
                                setup_file::button("accounts-remove", "Remove account", None, p.destructive_text, p)
                                    .bg(p.panel)
                                    .on_click(cx.listener(|this, _, window, cx| this.ask(Question::SignOut, window, cx))),
                            )
                        }),
                ),
        )
    }
}

/// Why an account needs the user.
fn need(live: &Live) -> Option<&'static str> {
    if !live.signed_in {
        Some("Sign in again")
    } else if live.asks {
        Some("A scheduled message waits for you")
    } else {
        None
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::sync::Arc;

    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext, WindowAppearance, WindowOptions};

    use super::{Accounts, Request};
    use crate::accounts::{Account, Directory, Entry};
    use crate::gmail::Gmail;
    use crate::theme;
    use crate::ui::Fax;
    use crate::ui::confirm::Question;
    use crate::ui::test_support::{fetched, listed, opened, press};

    const ONE: Account = Account::numbered(1);
    const TWO: Account = Account::numbered(2);
    const THREE: Account = Account::numbered(3);

    /// The window with `count` accounts that are signed in without network. Account n has
    /// n unread threads.
    pub(in crate::ui) fn start(cx: &mut TestAppContext, count: u32) -> (AnyWindowHandle, Entity<Accounts>) {
        let entries = (1..=count).map(|n| Entry::new(Account::numbered(n), &address(n))).collect();
        let opening = cx.update(|cx| {
            gpui_kit::init(cx);
            theme::load_fonts(cx);
            theme::apply(Default::default(), WindowAppearance::Dark, cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                cx.new(|cx| Accounts::with(Directory::with(entries), |_| Err("Test".into()), |_| None, window, cx))
            })
        });
        let (window, accounts) = opened(cx, opening);
        for n in 1..=count {
            let fax = session(cx, &accounts, Account::numbered(n));
            cx.update(|cx| fax.update(cx, |fax, cx| sign_in(fax, n, cx)));
        }
        draw(cx, window);
        (window, accounts)
    }

    fn address(n: u32) -> String {
        format!("user{n}@example.com")
    }

    fn sign_in(fax: &mut Fax, n: u32, cx: &mut gpui_kit::Context<Fax>) {
        fax.gmail = Some(Arc::new(Gmail::offline()));
        fax.me = address(n);
        let ids: Vec<String> = (0..n).map(|at| format!("t{n}{at}")).collect();
        let mail = ids.iter().map(|id| {
            let mut mail = fetched(id, "1", true);
            mail.thread.messages[0].unread = true;
            mail.thread.messages[0].label_ids.push("UNREAD".into());
            mail
        });
        fax.set_listed(ids.iter().map(|id| listed(id, "1")).collect(), mail.collect(), cx);
        cx.notify();
    }

    pub(in crate::ui) fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.render_frame(cx)).unwrap();
    }

    pub(in crate::ui) fn session(cx: &mut TestAppContext, accounts: &Entity<Accounts>, account: Account) -> Entity<Fax> {
        cx.update(|cx| accounts.read(cx).session(account, cx).expect("a session"))
    }

    pub(in crate::ui) fn active(cx: &mut TestAppContext, accounts: &Entity<Accounts>) -> Account {
        cx.update(|cx| accounts.read(cx).active(cx).read(cx).account)
    }

    fn listed_accounts(cx: &mut TestAppContext) -> Vec<Account> {
        cx.update(|cx| cx.global::<Directory>().entries.iter().map(|entry| entry.account).collect())
    }

    #[gpui_kit::test]
    fn the_keys_and_the_switcher_change_the_account(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 3);
        assert_eq!(active(cx, &accounts), ONE);
        press(cx, window, "cmd-2");
        draw(cx, window);
        assert_eq!(active(cx, &accounts), TWO);
        // No account has this number.
        press(cx, window, "cmd-4");
        draw(cx, window);
        assert_eq!(active(cx, &accounts), TWO);
        // The highlight starts at the account that shows.
        cx.update_window(window, |_, window, cx| window.click("accounts", cx)).unwrap();
        draw(cx, window);
        press(cx, window, "down");
        press(cx, window, "enter");
        draw(cx, window);
        assert_eq!(active(cx, &accounts), THREE);
        // The new session has the focus: its keys work.
        press(cx, window, "cmd-1");
        draw(cx, window);
        assert_eq!(active(cx, &accounts), ONE);
    }

    #[gpui_kit::test]
    fn a_click_outside_or_escape_closes_the_switcher(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 2);
        let fax = session(cx, &accounts, ONE);
        for _ in 0..2 {
            cx.update_window(window, |_, window, cx| window.click("accounts", cx)).unwrap();
            draw(cx, window);
            cx.update(|cx| assert_eq!(fax.read(cx).switcher, Some(0)));
            press(cx, window, "escape");
            draw(cx, window);
            cx.update(|cx| assert_eq!(fax.read(cx).switcher, None));
        }
        assert_eq!(active(cx, &accounts), ONE);
    }

    #[gpui_kit::test]
    fn an_open_composer_keeps_the_account(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 2);
        press(cx, window, "c");
        draw(cx, window);
        press(cx, window, "cmd-2");
        draw(cx, window);
        assert_eq!(active(cx, &accounts), ONE);
    }

    #[gpui_kit::test]
    fn the_way_back_from_a_new_account_leaves_nothing(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 2);
        let first = session(cx, &accounts, ONE);
        cx.update(|cx| first.update(cx, |_, cx| cx.emit(Request::Add)));
        draw(cx, window);
        assert_eq!(active(cx, &accounts), THREE);
        assert_eq!(listed_accounts(cx), [ONE, TWO]);
        press(cx, window, "cmd-1");
        draw(cx, window);
        assert_eq!(active(cx, &accounts), ONE);
        cx.update(|cx| assert_eq!(accounts.read(cx).sessions.len(), 2));
    }

    #[gpui_kit::test]
    fn one_address_signs_in_one_time(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 2);
        let first = session(cx, &accounts, ONE);
        cx.update(|cx| first.update(cx, |_, cx| cx.emit(Request::Add)));
        draw(cx, window);
        let new = session(cx, &accounts, THREE);
        let refused = cx.update(|cx| new.update(cx, |fax, cx| fax.accept_login("token", "User2@example.com", cx)));
        assert_eq!(refused.unwrap_err().to_string(), "User2@example.com is already in Fax");
        assert_eq!(listed_accounts(cx), [ONE, TWO]);
    }

    #[gpui_kit::test]
    fn a_sign_out_removes_only_its_account(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 3);
        // The first session also has the updates.
        let first = session(cx, &accounts, ONE);
        press(cx, window, "cmd-,");
        cx.update_window(window, |_, window, cx| {
            first.update(cx, |fax, cx| fax.ask(Question::SignOut, window, cx));
        })
        .unwrap();
        draw(cx, window);
        press(cx, window, "enter");
        draw(cx, window);
        assert_eq!(listed_accounts(cx), [TWO, THREE]);
        assert_eq!(active(cx, &accounts), TWO);
        let second = session(cx, &accounts, TWO);
        cx.update(|cx| {
            assert!(first.read(cx).gmail.is_none());
            assert!(second.read(cx).gmail.is_some());
            assert_eq!(cx.global::<Directory>().badge, Some(5));
            // Its updates still reach the session that shows.
            first.update(cx, |_, cx| cx.emit(Request::Status("Fax is up to date".into())));
        });
        draw(cx, window);
        cx.update(|cx| assert_eq!(second.read(cx).status, "Fax is up to date"));
    }

    #[gpui_kit::test]
    fn the_last_account_stays_in_the_list_after_its_sign_out(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 1);
        let first = session(cx, &accounts, ONE);
        cx.update_window(window, |_, window, cx| first.update(cx, |fax, cx| fax.settings_sign_out(window, cx)))
            .unwrap();
        draw(cx, window);
        assert_eq!(listed_accounts(cx), [ONE]);
        assert_eq!(active(cx, &accounts), ONE);
    }

    #[gpui_kit::test]
    fn a_new_client_signs_out_the_other_accounts(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 3);
        let second = session(cx, &accounts, TWO);
        cx.update(|cx| second.update(cx, |_, cx| cx.emit(Request::Client)));
        draw(cx, window);
        assert_eq!(listed_accounts(cx), [TWO]);
        assert_eq!(active(cx, &accounts), TWO);
    }

    fn config(id: &str, own: bool) -> crate::config::Config {
        crate::config::Config {
            google_client_id: id.into(),
            own,
            ..crate::ui::test_support::config()
        }
    }

    #[gpui_kit::test]
    fn an_account_with_its_own_client_stays_when_the_client_of_the_app_goes(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 3);
        let (first, second) = (session(cx, &accounts, ONE), session(cx, &accounts, TWO));
        cx.update(|cx| {
            second.update(cx, |fax, cx| {
                fax.config = Ok(config("own", true));
                cx.notify();
            })
        });
        draw(cx, window);
        cx.update(|cx| first.update(cx, |_, cx| cx.emit(Request::Client)));
        draw(cx, window);
        assert_eq!(listed_accounts(cx), [ONE, TWO]);
        assert_eq!(active(cx, &accounts), ONE);
        cx.update(|cx| assert!(second.read(cx).gmail.is_some()));
    }

    #[gpui_kit::test]
    fn a_new_client_is_for_one_account_while_another_uses_the_client_of_the_app(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 2);
        let (first, second) = (session(cx, &accounts, ONE), session(cx, &accounts, TWO));
        let set = |cx: &mut TestAppContext, fax: &Entity<Fax>, own| {
            cx.update(|cx| {
                fax.update(cx, |fax, cx| {
                    fax.config = Ok(config("old", own));
                    cx.notify();
                })
            });
            draw(cx, window);
        };
        let target = |cx: &mut TestAppContext, fax: &Entity<Fax>, id: &str| cx.update(|cx| fax.read(cx).client_target(id, cx));
        set(cx, &first, false);
        set(cx, &second, false);
        assert_eq!(target(cx, &first, "new"), Some(ONE));
        assert_eq!(target(cx, &second, "new"), Some(TWO));
        // A new secret of the same client is for all accounts that use it.
        assert_eq!(target(cx, &second, "old"), None);
        set(cx, &second, true);
        assert_eq!(target(cx, &second, "new"), Some(TWO));
        assert_eq!(target(cx, &second, "old"), Some(TWO));
        // No other account uses the client of the app.
        assert_eq!(target(cx, &first, "new"), None);
    }

    #[gpui_kit::test]
    fn the_setup_of_another_client_goes_back_to_the_sign_in(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 1);
        let first = session(cx, &accounts, ONE);
        cx.update(|cx| first.update(cx, |_, cx| cx.emit(Request::Add)));
        draw(cx, window);
        let new = session(cx, &accounts, TWO);
        cx.update(|cx| new.update(cx, |fax, _| fax.config = Ok(config("old", false))));
        draw(cx, window);
        cx.update_window(window, |_, window, cx| window.click("other-client", cx)).unwrap();
        draw(cx, window);
        cx.update(|cx| assert!(new.read(cx).setup.other_client));
        press(cx, window, "escape");
        draw(cx, window);
        cx.update(|cx| assert!(!new.read(cx).setup.other_client));
        assert_eq!(active(cx, &accounts), TWO);
    }

    #[gpui_kit::test]
    fn the_badge_counts_all_accounts(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 3);
        cx.update(|cx| assert_eq!(cx.global::<Directory>().badge, Some(6)));
        let third = session(cx, &accounts, THREE);
        cx.update(|cx| {
            third.update(cx, |fax, cx| {
                fax.set_listed(Vec::new(), Vec::new(), cx);
                cx.notify();
            })
        });
        draw(cx, window);
        cx.update(|cx| assert_eq!(cx.global::<Directory>().badge, Some(3)));
    }

    #[gpui_kit::test]
    fn a_click_on_a_notification_shows_its_account(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 2);
        cx.update_window(window, |_, window, cx| {
            accounts.update(cx, |accounts, cx| accounts.open_notified(&TWO.notification("t21"), window, cx));
        })
        .unwrap();
        draw(cx, window);
        assert_eq!(active(cx, &accounts), TWO);
        let second = session(cx, &accounts, TWO);
        cx.update(|cx| assert_eq!(second.read(cx).selected.as_deref(), Some("t21")));
    }

    #[gpui_kit::test]
    fn a_message_in_a_hidden_session_blocks_the_restart(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 2);
        press(cx, window, "c");
        draw(cx, window);
        let (first, second) = (session(cx, &accounts, ONE), session(cx, &accounts, TWO));
        cx.update_window(window, |_, window, cx| {
            accounts.update(cx, |accounts, cx| accounts.show(TWO, window, cx));
        })
        .unwrap();
        cx.update(|cx| first.update(cx, |_, cx| cx.emit(Request::Restart)));
        draw(cx, window);
        cx.update(|cx| {
            assert_eq!(
                second.read(cx).status,
                "user1@example.com: Send or close the message first, then restart"
            );
        });
    }
}
