//! "All inboxes": one list with the inbox of each account, in the same groups as an inbox,
//! by date. `⌘0` opens it.
//!
//! Each session keeps its own inbox, and the session that shows reads the others. A row
//! belongs to its session: that session draws it and handles its clicks. When the user
//! opens a thread of another account, its session comes to the front
//! (`Request::Forward`) with the same list at the same place. So a reply, an action and
//! an undo always use the account of the thread.

use std::cmp::Reverse;
use std::rc::Rc;

use gpui_kit::*;

use super::accounts::Request;
use super::{Fax, Group, LOADING_ROWS, Row, RowKey, View, empty_state, inbox_zero, loading_row, row_key};
use crate::accounts::{Account, Directory};
use crate::theme::Palette;

/// The sessions of the accounts, so that one of them can read the others.
#[derive(Default)]
pub(super) struct Sessions(pub(super) Vec<(Account, WeakEntity<Fax>)>);

impl Global for Sessions {}

/// What the session that comes to the front gets from the one before it.
pub(super) struct Place {
    top: ListOffset,
    keys: Vec<RowKey>,
    wide: bool,
}

const GROUPS: [Group; 4] = [Group::Action, Group::Rest, Group::Unsorted, Group::Older];

/// The rows of one inbox in the unified list: the group and the date of each one. A row
/// without data has the date of the row above it. No row is newer than the row above it,
/// so that the rows of an account keep their order.
fn dated(fax: &Fax) -> Vec<(Group, i64, Row)> {
    let (mut group, mut date) = (Group::Unsorted, i64::MAX);
    let mut dated = Vec::new();
    for row in fax.rows() {
        match row {
            Row::Header(next, _) => (group, date) = (next, i64::MAX),
            Row::Thread(_, index) => {
                if let Some(index) = index {
                    date = date.min(fax.threads[index].last().date);
                }
                dated.push((group, date, row));
            }
        }
    }
    dated
}

/// The part of `address` that tells it from the `others`: the domain, else the name
/// before it, else the full address.
fn short_name<'a>(address: &'a str, others: &[&str]) -> &'a str {
    let Some((name, domain)) = address.split_once('@') else {
        return address;
    };
    let parts = || others.iter().filter_map(|other| other.split_once('@'));
    if parts().all(|(_, other)| !other.eq_ignore_ascii_case(domain)) {
        domain
    } else if parts().all(|(other, _)| !other.eq_ignore_ascii_case(name)) {
        name
    } else {
        address
    }
}

impl Fax {
    /// The list can show the inboxes of several accounts.
    pub(super) fn has_unified(&self, cx: &App) -> bool {
        !self.is_demo_mail() && super::accounts::has_others(self.account, cx)
    }

    /// The other sessions that are part of the unified list.
    pub(super) fn unified_others(&self, cx: &App) -> Vec<(Account, Entity<Fax>)> {
        if self.view != View::Unified {
            return Vec::new();
        }
        let Some(sessions) = cx.try_global::<Sessions>() else {
            return Vec::new();
        };
        let others = sessions.0.iter().filter(|(account, _)| *account != self.account);
        others
            .filter_map(|(account, fax)| Some((*account, fax.upgrade()?)))
            .filter(|(_, fax)| {
                let fax = fax.read(cx);
                fax.view == View::Unified && fax.gmail.is_some()
            })
            .collect()
    }

    fn other(&self, account: Account, cx: &App) -> Option<Entity<Fax>> {
        self.unified_others(cx).into_iter().find(|(other, _)| *other == account).map(|(_, fax)| fax)
    }

    /// The rows of all inboxes. A header row has the account of this session.
    pub(super) fn unified_rows(&self, cx: &App) -> Vec<(Account, Row)> {
        let mut rows: Vec<(Group, i64, Account, Row)> = Vec::new();
        let mut add = |account, fax: &Fax| {
            rows.extend(dated(fax).into_iter().map(|(group, date, row)| (group, date, account, row)));
        };
        add(self.account, self);
        for (account, fax) in self.unified_others(cx) {
            add(account, fax.read(cx));
        }
        // The order of the accounts in the list does not depend on the one that shows.
        rows.sort_by_key(|(_, date, account, _)| (Reverse(*date), *account));
        let mut merged = Vec::new();
        for group in GROUPS {
            let (part, rest) = rows.into_iter().partition::<Vec<_>, _>(|(of, ..)| *of == group);
            rows = rest;
            if !part.is_empty() {
                merged.push((self.account, Row::Header(group, part.len())));
                merged.extend(part.into_iter().map(|(_, _, account, row)| (account, row)));
            }
        }
        merged
    }

    /// The count of all inboxes for the sidebar. `None` while an inbox is not loaded.
    pub(super) fn unified_count(&self, cx: &App) -> Option<usize> {
        let sessions = cx.try_global::<Sessions>()?;
        let count = |fax: &Fax| (fax.loaded == super::INBOX).then_some(fax.listed.len());
        let mut sum = count(self)?;
        for (_, fax) in sessions.0.iter().filter(|(account, _)| *account != self.account) {
            let Some(fax) = fax.upgrade() else { continue };
            let fax = fax.read(cx);
            if fax.gmail.is_some() {
                sum += count(fax)?;
            }
        }
        Some(sum)
    }

    /// The name of the account of this session in a row of the unified list.
    pub(super) fn unified_name(&self, cx: &App) -> Option<SharedString> {
        if self.view != View::Unified {
            return None;
        }
        let directory = cx.try_global::<Directory>()?;
        let own = &directory.get(self.account)?.address;
        let others: Vec<&str> = directory.others(self.account).map(|entry| entry.address.as_str()).collect();
        Some(short_name(own, &others).to_string().into())
    }

    /// `⌘R` and the sync button: the open view, or each inbox of the unified list.
    pub(super) fn sync_shown(&mut self, cx: &mut Context<Self>) {
        self.sync(cx);
        for (_, fax) in self.unified_others(cx) {
            fax.update(cx, |fax, cx| fax.sync(cx));
        }
    }

    pub(super) fn syncs(&self, cx: &App) -> bool {
        self.run.is_some() || self.unified_others(cx).iter().any(|(_, fax)| fax.read(cx).run.is_some())
    }

    // ---- the session that shows ----

    /// Before this session opens a thread or a message: come to the front of the unified
    /// list.
    pub(super) fn come_forward(&self, cx: &mut Context<Self>) {
        if self.view == View::Unified && !self.in_front(cx) {
            cx.emit(Request::Forward);
        }
    }

    /// Close the open thread, because another account shows in the unified list.
    pub(super) fn leave_thread(&mut self, cx: &mut Context<Self>) {
        self.closed = None;
        if self.selected.is_none() {
            return;
        }
        self.close_reply(cx);
        self.end_preview(cx);
        self.reply_open = false;
        self.selected = None;
        cx.notify();
    }

    /// Give the place in the list to the session that comes to the front.
    pub(super) fn give_place(&mut self) -> Place {
        let top = self.list.logical_scroll_top();
        self.list.reset(0);
        Place { top, keys: std::mem::take(&mut self.row_keys), wide: self.wide }
    }

    pub(super) fn take_place(&mut self, place: Place) {
        self.list.reset(place.keys.len());
        self.list.scroll_to(place.top);
        self.row_keys = place.keys;
        self.wide = place.wide;
    }

    /// `j` and `k` in the unified list.
    pub(super) fn step_unified(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.unified_rows(cx);
        let mut threads: Vec<(usize, Account, String)> = Vec::new();
        for (at, (account, row)) in rows.iter().enumerate() {
            let Row::Thread(_, Some(index)) = row else { continue };
            let id = if *account == self.account {
                self.threads[*index].id.clone()
            } else {
                let Some(fax) = self.other(*account, cx) else { continue };
                fax.read(cx).threads[*index].id.clone()
            };
            threads.push((at, *account, id));
        }
        let Some(last) = threads.len().checked_sub(1) else {
            return;
        };
        let current = threads
            .iter()
            .position(|(_, account, id)| *account == self.account && Some(id) == self.selected.as_ref().or(self.closed.as_ref()));
        let next = current.map_or(0, |at| at.saturating_add_signed(delta).min(last));
        let (row, account, id) = threads.swap_remove(next);
        self.list.scroll_to_reveal_item(row);
        if account == self.account {
            self.select(&id, window, cx);
        } else if let Some(fax) = self.other(account, cx) {
            self.leave_thread(cx);
            fax.update(cx, |fax, cx| fax.select(&id, window, cx));
        }
        self.scrolled(cx);
    }

    /// The unified list scrolled: each inbox loads what the place of the user needs.
    pub(super) fn scrolled_unified(&mut self, cx: &mut Context<Self>) {
        let top = self.list.logical_scroll_top().item_ix;
        let rows = self.unified_rows(cx);
        // An inbox with no row below the top row in view needs its next page.
        let place = |of: Account| {
            rows.iter().skip(top).find_map(|(account, row)| match row {
                Row::Thread(at, _) if *account == of => Some(*at),
                _ => None,
            })
        };
        self.seen = place(self.account).unwrap_or(self.listed.len());
        self.load_near(cx);
        for (account, fax) in self.unified_others(cx) {
            let seen = place(account);
            fax.update(cx, |fax, cx| {
                fax.seen = seen.unwrap_or(fax.listed.len());
                fax.load_near(cx);
            });
        }
    }

    // ---- notices ----

    /// The other session whose notice shows: the newest one, unless this session has a
    /// newer one.
    pub(super) fn unified_notice(&self, cx: &App) -> Option<Entity<Fax>> {
        let since = |fax: &Fax| fax.notice.as_ref().map(|notice| notice.since());
        let others = self.unified_others(cx).into_iter();
        let (newest, fax) = others
            .filter_map(|(_, fax)| Some((since(fax.read(cx))?, fax)))
            .max_by_key(|(since, _)| *since)?;
        since(self).is_none_or(|own| own < newest).then_some(fax)
    }

    /// `z` and `o` when the notice of another session shows. True when the key did
    /// something.
    pub(super) fn unified_notice_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !matches!(key, "z" | "o") {
            return false;
        }
        let Some(fax) = self.unified_notice(cx) else {
            return false;
        };
        fax.update(cx, |fax, cx| {
            if !fax.reopen_key(key, window, cx) && key == "z" {
                fax.undo(window, cx);
            }
        });
        true
    }

    // ---- render ----

    pub(super) fn render_unified(&mut self, column: Div, p: Palette, cx: &mut Context<Self>) -> Div {
        let rows = self.unified_rows(cx);
        let others = self.unified_others(cx);
        let lists = |fax: &Fax| {
            fax.run.as_ref().is_some_and(|run| run.wanted.is_none() && (rows.is_empty() || run.page.is_some()))
        };
        let loads = lists(self) || others.iter().any(|(_, fax)| lists(fax.read(cx)));
        let loading = if loads { LOADING_ROWS } else { 0 };
        if rows.is_empty() {
            if self.shows_inbox_zero() && others.iter().all(|(_, fax)| fax.read(cx).shows_inbox_zero()) {
                return column.child(inbox_zero::render(p));
            }
            if !loads {
                return column.child(empty_state("inbox", "No conversations", p));
            }
        }
        let keys = rows
            .iter()
            .map(|(account, row)| match row {
                Row::Header(group, _) => RowKey::Header(*group),
                Row::Thread(at, _) if *account == self.account => key(*account, &self.listed[*at].id),
                Row::Thread(at, _) => {
                    let fax = others.iter().find(|(other, _)| other == account);
                    key(*account, fax.map_or("", |(_, fax)| fax.read(cx).listed[*at].id.as_str()))
                }
            })
            .chain((0..loading).map(RowKey::Loading))
            .collect();
        self.show_keys(keys);
        let rows = Rc::new(rows);
        let wide = !self.pane_open();
        column.child(
            list(
                self.list.clone(),
                cx.processor(move |this, index: usize, _, cx| {
                    let p = p.no_tab_stops();
                    let row = match rows.get(index) {
                        Some((account, row)) if *account == this.account => this.render_row(row, wide, p, cx),
                        Some((account, row)) => match others.iter().find(|(other, _)| other == account) {
                            Some((_, fax)) => fax.update(cx, |fax, cx| fax.render_row(row, wide, p, cx)),
                            None => div().into_any_element(),
                        },
                        None => loading_row(index, wide, p).into_any_element(),
                    };
                    div().flex().flex_col().w_full().child(row).into_any_element()
                }),
            )
            .flex_1()
            .min_h_0()
            .pb_2(),
        )
    }

    /// The notice that shows: in the unified list, also one of another account.
    pub(super) fn render_shown_notice(&self, p: Palette, cx: &mut Context<Self>) -> Option<Div> {
        match self.unified_notice(cx) {
            Some(fax) => fax.update(cx, |fax, cx| fax.render_notice(p, cx)),
            None => self.render_notice(p, cx),
        }
    }
}

pub(super) fn key(account: Account, id: &str) -> RowKey {
    RowKey::Thread(row_key(&account.notification(id)))
}

#[cfg(test)]
mod tests {
    // No `use super::*`: GPUI's `test` macro would shadow `#[test]`.
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

    use super::short_name;
    use crate::accounts::Account;
    use crate::ui::accounts::Accounts;
    use crate::ui::accounts::tests::{active, draw, session, start};
    use crate::ui::test_support::{open, press};
    use crate::ui::{Fax, Row, View};

    const ONE: Account = Account::numbered(1);
    const TWO: Account = Account::numbered(2);

    #[test]
    fn a_short_name_tells_the_accounts_apart() {
        assert_eq!(short_name("ann@example.com", &["ann@studio.example.com"]), "example.com");
        assert_eq!(short_name("ann@example.com", &["bob@Example.com"]), "ann");
        assert_eq!(short_name("ann@example.com", &["bob@example.com", "ann@other.example"]), "ann@example.com");
        assert_eq!(short_name("", &["ann@example.com"]), "");
    }

    /// Two accounts in "All inboxes": the first has "t10", and the second has "t20", which
    /// is newer than "t10", and "t21", which is older.
    fn unified(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Accounts>, [Entity<Fax>; 2]) {
        let (window, accounts) = start(cx, 2);
        let faxes = [session(cx, &accounts, ONE), session(cx, &accounts, TWO)];
        for (fax, dates) in faxes.iter().zip([&[2_000][..], &[3_000, 1_000]]) {
            cx.update(|cx| {
                fax.update(cx, |fax, _| {
                    for (thread, date) in fax.threads.iter_mut().zip(dates) {
                        thread.messages[0].date = *date;
                    }
                    // The actions stay local.
                    fax.fixture = Some(fax.threads.clone());
                })
            });
        }
        press(cx, window, "cmd-0");
        draw(cx, window);
        (window, accounts, faxes)
    }

    /// The threads of the unified list, as `fax` shows it.
    fn shown(cx: &mut TestAppContext, fax: &Entity<Fax>) -> Vec<String> {
        cx.update(|cx| {
            let fax = fax.read(cx);
            let id = |account: Account, index: usize| match fax.other(account, cx) {
                Some(other) => other.read(cx).threads[index].id.clone(),
                None => fax.threads[index].id.clone(),
            };
            let rows = fax.unified_rows(cx).into_iter();
            rows.filter_map(|(account, row)| match row {
                Row::Thread(_, Some(index)) => Some(id(account, index)),
                _ => None,
            })
            .collect()
        })
    }

    fn selected(cx: &mut TestAppContext, fax: &Entity<Fax>) -> Option<String> {
        cx.update(|cx| fax.read(cx).selected.clone())
    }

    #[gpui_kit::test]
    fn the_list_has_the_mail_of_all_accounts_by_date(cx: &mut TestAppContext) {
        let (window, accounts, [one, two]) = unified(cx);
        assert_eq!(shown(cx, &one), ["t20", "t10", "t21"]);
        cx.update(|cx| assert_eq!(one.read(cx).unified_count(cx), Some(3)));
        // A thread of the other account opens in its session, and the list stays.
        open(cx, window, "t20");
        draw(cx, window);
        assert_eq!(active(cx, &accounts), TWO);
        assert_eq!(selected(cx, &two).as_deref(), Some("t20"));
        assert_eq!(shown(cx, &two), ["t20", "t10", "t21"]);
    }

    #[gpui_kit::test]
    fn the_keys_go_from_one_account_to_the_next(cx: &mut TestAppContext) {
        let (window, accounts, [one, two]) = unified(cx);
        for (key, account, id) in [("j", TWO, "t20"), ("j", ONE, "t10"), ("j", TWO, "t21"), ("j", TWO, "t21"), ("k", ONE, "t10")] {
            press(cx, window, key);
            draw(cx, window);
            assert_eq!(active(cx, &accounts), account);
            let (shows, hides) = if account == ONE { (&one, &two) } else { (&two, &one) };
            assert_eq!(selected(cx, shows).as_deref(), Some(id));
            assert_eq!(selected(cx, hides), None);
        }
    }

    #[gpui_kit::test]
    fn an_archive_goes_to_the_next_thread_and_z_undoes_it(cx: &mut TestAppContext) {
        let (window, accounts, [one, two]) = unified(cx);
        open(cx, window, "t20");
        draw(cx, window);
        press(cx, window, "e");
        draw(cx, window);
        // The next thread is of the first account. The notice is of the second one.
        assert_eq!(active(cx, &accounts), ONE);
        assert_eq!(selected(cx, &one).as_deref(), Some("t10"));
        assert_eq!(shown(cx, &one), ["t10", "t21"]);
        cx.update(|cx| assert!(one.read(cx).unified_notice(cx) == Some(two.clone())));
        press(cx, window, "z");
        draw(cx, window);
        assert_eq!(shown(cx, &one), ["t20", "t10", "t21"]);
        assert_eq!(active(cx, &accounts), TWO);
        assert_eq!(selected(cx, &two).as_deref(), Some("t20"));
    }

    #[gpui_kit::test]
    fn an_account_or_a_folder_ends_the_unified_list(cx: &mut TestAppContext) {
        let (window, accounts, [one, two]) = unified(cx);
        press(cx, window, "cmd-2");
        draw(cx, window);
        assert_eq!(active(cx, &accounts), TWO);
        cx.update(|cx| assert!(one.read(cx).view == View::Inbox && two.read(cx).view == View::Inbox));
        press(cx, window, "cmd-0");
        draw(cx, window);
        cx.update(|cx| assert!(one.read(cx).view == View::Unified && two.read(cx).view == View::Unified));
        // The number of the account that shows gives its own inbox.
        press(cx, window, "cmd-2");
        draw(cx, window);
        cx.update(|cx| assert!(two.read(cx).view == View::Inbox));
    }

    #[gpui_kit::test]
    fn the_unified_list_has_no_selection(cx: &mut TestAppContext) {
        let (window, _, [one, two]) = unified(cx);
        press(cx, window, "j");
        draw(cx, window);
        for key in ["x", "shift-j", "cmd-a"] {
            press(cx, window, key);
            draw(cx, window);
        }
        cx.update(|cx| assert!(one.read(cx).selection.is_empty() && two.read(cx).selection.is_empty()));
    }

    #[gpui_kit::test]
    fn one_account_has_no_unified_list(cx: &mut TestAppContext) {
        let (window, accounts) = start(cx, 1);
        let one = session(cx, &accounts, ONE);
        press(cx, window, "cmd-0");
        draw(cx, window);
        cx.update(|cx| assert!(one.read(cx).view == View::Inbox));
        cx.update_window(window, |_, window, _| assert!(window.try_find("nav-All inboxes").is_none())).unwrap();
    }

    #[gpui_kit::test]
    fn the_last_account_shows_its_own_inbox(cx: &mut TestAppContext) {
        let (window, accounts, [one, two]) = unified(cx);
        cx.update_window(window, |_, window, cx| one.update(cx, |fax, cx| fax.settings_sign_out(window, cx))).unwrap();
        draw(cx, window);
        assert_eq!(active(cx, &accounts), TWO);
        cx.update(|cx| assert!(two.read(cx).view == View::Inbox));
    }
}
