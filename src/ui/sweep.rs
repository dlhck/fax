//! Archive or delete each conversation of the open view, also those that did not load.
//! `⌘A` selects the loaded rows, and a second `⌘A` finds the messages of the whole view
//! in Gmail (`find_all`). The change then goes with `messages.batchModify`, 1,000
//! messages for one request, so it does not need the data of the threads. One Undo
//! reverses it.
//!
//! The change is for the messages that Gmail lists for the view, and for each inbox
//! message of the same conversations. Drafts stay, because Gmail refuses a label change
//! of a draft.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::*;

use super::actions::in_view;
use super::bulk::{LIMIT_WAIT, texts};
use super::select::Whole;
use super::{Fax, INBOX, Kind, View, search};
use crate::gmail::{self, BATCH_MESSAGES, BATCH_MODIFY, Gmail, MESSAGES_LIST, MessageRef, Op, SPAM, Source, TRASH, Thread};
use crate::net;

/// How long the notice shows. The action can change thousands of messages, so its Undo
/// stays longer than the Undo of one thread.
const NOTICE_TIME: Duration = Duration::from_secs(20);

/// The conversations of a whole view and their messages in Gmail.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Found {
    /// The conversations, by thread id.
    pub(super) threads: HashSet<String>,
    /// Their messages that the action changes.
    messages: Vec<String>,
    /// Those of `messages` that are in the inbox.
    inbox: HashSet<String>,
    /// The conversations that have a message in the inbox.
    pub(super) in_inbox: HashSet<String>,
}

/// The conversations of `view`, the messages that Gmail lists for the view. `inbox` has
/// each message of the inbox. `only_inbox` keeps the conversations of the inbox only.
fn found(view: Vec<MessageRef>, inbox: Vec<MessageRef>, drafts: &HashSet<String>, only_inbox: bool) -> Found {
    let mut wanted: HashSet<String> = view.iter().map(|m| m.thread.clone()).collect();
    if only_inbox {
        let listed: HashSet<&str> = inbox.iter().map(|m| m.thread.as_str()).collect();
        wanted.retain(|id| listed.contains(id.as_str()));
    }
    let mut out = Found::default();
    let mut seen = HashSet::new();
    let messages = inbox.into_iter().map(|m| (m, true)).chain(view.into_iter().map(|m| (m, false)));
    for (message, in_inbox) in messages {
        if !wanted.contains(&message.thread) || drafts.contains(&message.id) || !seen.insert(message.id.clone()) {
            continue;
        }
        if in_inbox {
            out.inbox.insert(message.id.clone());
            out.in_inbox.insert(message.thread.clone());
        }
        out.threads.insert(message.thread);
        out.messages.push(message.id);
    }
    out
}

/// One `messages.batchModify`.
#[derive(Clone, Debug, PartialEq)]
struct Step {
    add: Vec<String>,
    remove: Vec<String>,
    ids: Vec<String>,
}

fn steps(add: &[&str], remove: &[&str], ids: &[String]) -> Vec<Step> {
    let owned = |labels: &[&str]| labels.iter().map(|l| l.to_string()).collect::<Vec<_>>();
    ids.chunks(BATCH_MESSAGES)
        .map(|ids| Step { add: owned(add), remove: owned(remove), ids: ids.to_vec() })
        .collect()
}

/// An action on a whole view whose requests run, or the last one, which the notice can
/// undo.
pub(super) struct Sweep {
    kind: Kind,
    name: &'static str,
    /// The conversations that the action changes.
    threads: HashSet<String>,
    /// The messages that were in the inbox before the action.
    inbox: HashSet<String>,
    steps: Vec<Step>,
    /// The steps that went to Gmail. The last one can have failed without an answer. Its
    /// inverse is also correct when Gmail did not do it.
    sent: usize,
    running: bool,
    /// The user undid the action. The steps that did not go yet do not go.
    undone: bool,
}

impl Sweep {
    /// The action took the thread `id` out of the list of `source`, and Gmail can still
    /// list it. `thread` is its data, when the app has it.
    pub(super) fn holds_out(&self, id: &str, thread: Option<&Thread>, source: &Source) -> bool {
        self.running && !self.undone && self.takes_out(id, thread, source)
    }

    fn takes_out(&self, id: &str, thread: Option<&Thread>, source: &Source) -> bool {
        self.threads.contains(id)
            && match thread {
                Some(thread) => !in_view(thread, source),
                None => self.kind == Kind::Delete || *source == INBOX,
            }
    }

    /// The requests that reverse the steps that went.
    fn reverse(&self) -> Vec<Step> {
        let ids = self.steps[..self.sent].iter().flat_map(|step| step.ids.iter().cloned());
        let (inbox, rest): (Vec<String>, Vec<String>) = ids.partition(|id| self.inbox.contains(id));
        if self.kind == Kind::Archive {
            return steps(&[INBOX], &[], &inbox);
        }
        let mut out = steps(&[INBOX], &[TRASH], &inbox);
        out.extend(steps(&[], &[TRASH], &rest));
        out
    }
}

/// Send a request of `units` at the pace of bulk actions. A rate limit makes it wait and
/// go again.
async fn paced<T: Send + 'static>(
    gmail: &Arc<Gmail>,
    units: u32,
    cx: &mut AsyncApp,
    call: impl Fn(&Gmail) -> anyhow::Result<T> + Clone + Send + 'static,
) -> anyhow::Result<T> {
    loop {
        let wait = match gmail.bulk_wait(units) {
            Some(wait) => wait,
            None => {
                let (gmail, call) = (gmail.clone(), call.clone());
                let result = cx.background_executor().spawn(async move { call(&gmail) }).await;
                match result.as_ref().err().and_then(|e| e.downcast_ref::<net::Limited>()) {
                    Some(limited) => limited.0.unwrap_or(LIMIT_WAIT),
                    None => return result,
                }
            }
        };
        cx.background_executor().timer(wait).await;
    }
}

/// Each message that Gmail lists for `source`. The panel shows the count meanwhile.
async fn list_all(
    this: &WeakEntity<Fax>,
    gmail: &Arc<Gmail>,
    source: Source,
    cx: &mut AsyncApp,
) -> anyhow::Result<Vec<MessageRef>> {
    let (mut all, mut page) = (Vec::new(), None::<String>);
    loop {
        let (source, token) = (source.clone(), page.take());
        let (messages, next) =
            paced(gmail, MESSAGES_LIST, cx, move |gmail| gmail.message_refs(&source, token.as_deref())).await?;
        let count = messages.len();
        all.extend(messages);
        this.update(cx, |this, cx| {
            if let Some(Whole::Finding { count: listed, .. }) = &mut this.selection.whole {
                *listed += count;
                cx.notify();
            }
        })?;
        match next {
            Some(next) => page = Some(next),
            None => return Ok(all),
        }
    }
}

impl Fax {
    /// The list that has the whole open view in Gmail, when the view can have more
    /// conversations than the loaded rows. A category view shows only the first page of
    /// the inbox, so its whole is the label of the category, in the inbox. There is
    /// nothing to archive or delete in Trash and Spam, and drafts have their own delete.
    pub(super) fn whole_source(&self) -> Option<Source> {
        let more = self.next_page.is_some();
        match &self.view {
            View::Category(category) => self.labels.get(&category.label()).map(|id| Source::Label(id.clone())),
            View::Label(id) if [TRASH, SPAM, gmail::drafts::DRAFT].contains(&id.as_str()) => None,
            View::Search(query)
                if gmail::query_places(query)
                    .iter()
                    .any(|place| ["trash", "spam", "anywhere"].contains(&place.as_str())) =>
            {
                None
            }
            View::Inbox | View::Label(_) | View::All | View::Search(_) => more.then(|| self.view.source()),
            View::Unified | View::Action | View::Rest | View::Smart(_) | View::Scheduled => None,
        }
    }

    /// Select each conversation of the open view in Gmail.
    pub(super) fn find_all(&mut self, cx: &mut Context<Self>) {
        let (Some(source), Some(gmail)) = (self.whole_source(), self.gmail.clone()) else {
            return;
        };
        let only_inbox = matches!(self.view, View::Category(_));
        // A row of a category view can miss its label in Gmail.
        let rows: Vec<String> = if only_inbox { self.order() } else { Vec::new() };
        if let Some(fixture) = &self.fixture {
            let list = |source: &Source| -> Vec<MessageRef> {
                let threads = fixture.iter().filter(|t| in_view(t, source) && search::demo_matches(source, t));
                threads
                    .flat_map(|t| t.messages.iter().map(|m| MessageRef { id: m.id.clone(), thread: t.id.clone() }))
                    .collect()
            };
            let mut view = list(&source);
            let inbox = list(&INBOX.into());
            view.extend(inbox.iter().filter(|m| rows.contains(&m.thread)).cloned());
            return self.take_found(Ok(found(view, inbox, &HashSet::new(), only_inbox)), cx);
        }
        // A change of the selection or of the view drops the task.
        let task = cx.spawn(async move |this, cx| {
            let _busy = gmail.busy();
            let result = async {
                let mut view = list_all(&this, &gmail, source.clone(), cx).await?;
                let inbox = if source == INBOX {
                    view.clone()
                } else {
                    list_all(&this, &gmail, INBOX.into(), cx).await?
                };
                let drafts = list_all(&this, &gmail, gmail::drafts::DRAFT.into(), cx).await?;
                view.extend(inbox.iter().filter(|m| rows.contains(&m.thread)).cloned());
                let drafts = drafts.into_iter().map(|m| m.id).collect();
                anyhow::Ok(found(view, inbox, &drafts, only_inbox))
            }
            .await;
            this.update(cx, |this, cx| this.take_found(result, cx)).ok();
        });
        self.selection.whole = Some(Whole::Finding { count: 0, _task: task });
        cx.notify();
    }

    fn take_found(&mut self, result: anyhow::Result<Found>, cx: &mut Context<Self>) {
        self.selection.whole = match result {
            Ok(found) if !found.threads.is_empty() => Some(Whole::Found(Arc::new(found))),
            Ok(_) => {
                self.set_status("No conversations to select", cx);
                None
            }
            Err(error) => {
                self.set_status(format!("Not selected: {error}"), cx);
                None
            }
        };
        cx.notify();
    }

    /// Do `kind` on each conversation of the whole view. The rows change at once.
    pub(super) fn sweep(&mut self, kind: Kind, cx: &mut Context<Self>) {
        let found = match &self.selection.whole {
            Some(Whole::Found(found)) => found.clone(),
            Some(Whole::Finding { .. }) => return self.set_status("Fax still finds the conversations", cx),
            None => return,
        };
        let (threads, steps) = match kind {
            Kind::Archive => {
                let ids: Vec<String> = found.messages.iter().filter(|id| found.inbox.contains(*id)).cloned().collect();
                (found.in_inbox.clone(), steps(&[], &[INBOX], &ids))
            }
            Kind::Delete => (found.threads.clone(), steps(&[TRASH], &[INBOX], &found.messages)),
            _ => return self.set_status("On the whole view, Fax can only archive or delete", cx),
        };
        if threads.is_empty() {
            return;
        }
        let (name, text) = texts(&kind, true, "", threads.len());
        let sweep = Sweep {
            kind,
            name,
            threads,
            inbox: found.inbox.clone(),
            steps: steps.clone(),
            sent: 0,
            running: true,
            undone: false,
        };
        self.removed.lock().unwrap().extend(sweep.threads.iter().cloned());
        self.edit_all(&sweep.threads, &local_ops(&sweep.kind, false));
        self.take_out_all(&sweep, cx);
        let action = self.next_action;
        self.next_action += 1;
        self.sweeps.retain(|_, sweep| sweep.running);
        self.sweeps.insert(action, sweep);
        self.show_notice_for(text, Some(action), NOTICE_TIME, cx);
        self.run_sweep(action, steps, false, cx);
        cx.notify();
    }

    /// Change the local data of `threads`, as `edit` does for one thread.
    fn edit_all(&mut self, threads: &HashSet<String>, ops: &[Op]) {
        let stored = self.store.values_mut().map(|stored| &mut stored.thread);
        let known = self.threads.iter_mut().chain(stored).chain(self.fixture.iter_mut().flatten());
        for thread in known.filter(|t| threads.contains(&t.id)) {
            ops.iter().for_each(|op| thread.apply(op));
        }
        for id in threads {
            self.stale(id);
        }
        // A fetch that began before has the old labels.
        self.epoch += 1;
    }

    /// Take the threads that left the open view out of the list, into the store.
    fn take_out_all(&mut self, sweep: &Sweep, cx: &mut Context<Self>) {
        self.selection.clear();
        let source = self.loaded.clone();
        let (out, stay): (Vec<Thread>, Vec<Thread>) = std::mem::take(&mut self.threads)
            .into_iter()
            .partition(|t| sweep.takes_out(&t.id, Some(t), &source));
        let gone: HashSet<&str> = out.iter().map(|t| t.id.as_str()).collect();
        let kept: HashSet<&str> = stay.iter().map(|t| t.id.as_str()).collect();
        self.listed.retain(|r| {
            let id = r.id.as_str();
            !gone.contains(id) && (kept.contains(id) || !sweep.takes_out(id, None, &source))
        });
        for thread in out {
            let meta = self.meta.remove(&thread.id);
            self.stow(thread, meta);
        }
        // An empty list would load page after page of the threads that leave.
        if self.listed.is_empty() {
            self.next_page = None;
        }
        self.set_threads(stay, cx);
    }

    /// Send `steps` one after the other. `undo` says that they undo the action. Demo mode
    /// sends nothing.
    fn run_sweep(&mut self, action: u64, steps: Vec<Step>, undo: bool, cx: &mut Context<Self>) {
        let (Some(gmail), false) = (self.gmail.clone(), self.config.is_err()) else {
            if let Some(sweep) = self.sweeps.get_mut(&action) {
                sweep.sent = sweep.steps.len();
            }
            return self.sweep_end(action, undo, Ok(()), cx);
        };
        cx.spawn(async move |this, cx| {
            let _busy = gmail.busy();
            let total: usize = steps.iter().map(|step| step.ids.len()).sum();
            let (mut sent, mut result) = (0, Ok(()));
            for step in steps {
                let goes = this.update(cx, |this, cx| this.sweep_goes(action, undo, &gmail, sent, total, cx));
                if !goes.unwrap_or(false) {
                    break;
                }
                // The same change again changes nothing, so Gmail can get it two times.
                let count = step.ids.len();
                result = paced(&gmail, BATCH_MODIFY, cx, move |gmail| {
                    gmail.change_messages(&step.ids, &step.add, &step.remove)
                })
                .await;
                if result.is_err() {
                    break;
                }
                sent += count;
            }
            this.update(cx, |this, cx| {
                if this.gmail.as_ref().is_some_and(|g| Arc::ptr_eq(g, &gmail)) {
                    this.sweep_end(action, undo, result, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// The next step can go. It shows the progress.
    fn sweep_goes(
        &mut self,
        action: u64,
        undo: bool,
        session: &Arc<Gmail>,
        sent: usize,
        total: usize,
        cx: &mut Context<Self>,
    ) -> bool {
        // After a sign-out, the action belongs to the old account.
        if !self.gmail.as_ref().is_some_and(|g| Arc::ptr_eq(g, session)) {
            return false;
        }
        let Some(sweep) = self.sweeps.get_mut(&action).filter(|sweep| undo || !sweep.undone) else {
            return false;
        };
        if !undo {
            sweep.sent += 1;
        }
        let name = if undo { "Undo" } else { sweep.name };
        self.set_status(format!("{name}: {sent} of {total} messages done"), cx);
        true
    }

    /// The steps went, or one failed.
    fn sweep_end(&mut self, action: u64, undo: bool, result: anyhow::Result<()>, cx: &mut Context<Self>) {
        let Some(sweep) = self.sweeps.get_mut(&action) else {
            return;
        };
        sweep.running = false;
        let (name, undone) = (sweep.name, sweep.undone);
        let (kind, threads) = (sweep.kind.clone(), sweep.threads.clone());
        if undo {
            self.sweeps.remove(&action);
            let text = match result {
                Ok(()) => "Action undone".into(),
                Err(error) => format!("Not all undone: {error}"),
            };
            self.show_notice_for(text, None, NOTICE_TIME, cx);
            return self.list_again(cx);
        }
        if undone {
            return self.reverse_sweep(action, cx);
        }
        match result {
            Ok(()) if kind == Kind::Delete => {
                self.thrown_on_disk(&threads.into_iter().collect::<Vec<_>>());
            }
            Ok(()) => {}
            Err(error) => {
                self.put_back_all(&kind, &threads);
                self.show_notice_for(format!("{name} stopped: {error}"), Some(action), NOTICE_TIME, cx);
            }
        }
        self.list_again(cx);
    }

    /// Give the local data of the threads its state before the action.
    fn put_back_all(&mut self, kind: &Kind, threads: &HashSet<String>) {
        self.removed.lock().unwrap().retain(|id| !threads.contains(id));
        self.edit_all(threads, &local_ops(kind, true));
    }

    /// List the open view again as Gmail has it now. A history sync does not list a
    /// thread that left the list here and did not change in Gmail, so this is a full sync.
    fn list_again(&mut self, cx: &mut Context<Self>) {
        self.set_status("", cx);
        self.history.base = None;
        self.sync(cx);
    }

    /// Undo the action `action`. A running one sends its inverse after its current step.
    pub(super) fn undo_sweep(&mut self, action: u64, cx: &mut Context<Self>) {
        let Some(sweep) = self.sweeps.get_mut(&action).filter(|sweep| !sweep.undone) else {
            return;
        };
        sweep.undone = true;
        let running = sweep.running;
        self.show_notice_for("Undoing…".into(), None, NOTICE_TIME, cx);
        if !running {
            self.reverse_sweep(action, cx);
        }
    }

    fn reverse_sweep(&mut self, action: u64, cx: &mut Context<Self>) {
        let Some(sweep) = self.sweeps.get_mut(&action) else {
            return;
        };
        sweep.running = true;
        let (kind, threads, steps) = (sweep.kind.clone(), sweep.threads.clone(), sweep.reverse());
        self.put_back_all(&kind, &threads);
        self.run_sweep(action, steps, true, cx);
    }
}

/// The change of the local data. A thread keeps its inbox label in the trash, as the
/// delete of one thread does.
fn local_ops(kind: &Kind, undo: bool) -> [Op; 1] {
    [match (kind, undo) {
        (Kind::Delete, false) => Op::Trash,
        (Kind::Delete, true) => Op::Untrash,
        (_, false) => Op::labels(&[], &[INBOX]),
        (_, true) => Op::labels(&[INBOX], &[]),
    }]
}

#[cfg(test)]
mod tests {
    // No `use super::*`: it would bring in GPUI's `test` macro.
    use std::collections::HashSet;
    use std::sync::Arc;

    use gpui_kit::{AnyWindowHandle, AppContext as _, Context, Entity, TestAppContext};

    use super::{Found, Whole, found};
    use crate::gmail::{Gmail, MessageRef, Source};
    use crate::jev::Category;
    use crate::ui::test_support::{fetched, inbox, label, listed_ids, press, refs, run};
    use crate::ui::{Fax, INBOX, Kind, View};

    fn messages(ids: &[(&str, &str)]) -> Vec<MessageRef> {
        ids.iter().map(|(id, thread)| MessageRef { id: id.to_string(), thread: thread.to_string() }).collect()
    }

    fn set(ids: &[&str]) -> HashSet<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn finds_the_messages_of_the_view_and_the_inbox_messages_of_its_threads() {
        // "a2" is a new inbox message without the label. "d" is a draft. "x" is not in the view.
        let view = messages(&[("a1", "a"), ("b1", "b"), ("d", "b"), ("e", "e")]);
        let inbox = messages(&[("a2", "a"), ("a1", "a"), ("x1", "x")]);
        let all = found(view.clone(), inbox.clone(), &set(&["d", "e"]), false);
        assert_eq!(all.threads, set(&["a", "b"]));
        assert_eq!(all.messages, ["a2", "a1", "b1"]);
        assert_eq!(all.inbox, set(&["a1", "a2"]));
        assert_eq!(all.in_inbox, set(&["a"]));
        // A category view has the conversations of the inbox only.
        let category = found(view, inbox, &set(&["d", "e"]), true);
        assert_eq!(category.threads, set(&["a"]));
        assert_eq!(category.messages, ["a2", "a1"]);
    }

    /// The inbox with "a", "b" and "c" loaded, more pages in Gmail, and `count` more
    /// conversations of one message each. The whole view is selected.
    fn whole(cx: &mut TestAppContext, count: usize) -> (AnyWindowHandle, Entity<Fax>) {
        let (window, fax) = inbox(cx, false);
        cx.update(|cx| {
            fax.update(cx, |fax, cx| {
                fax.next_page = Some("p2".into());
                let ids = ["a", "b", "c"].map(String::from).into_iter().chain((0..count).map(|n| format!("m{n}")));
                let all: Vec<MessageRef> = ids.map(|id| MessageRef { id: format!("{id}-1"), thread: id }).collect();
                fax.take_found(Ok(found(all.clone(), all, &HashSet::new(), false)), cx);
            })
        });
        (window, fax)
    }

    /// Start the action and end its session's task: the test gives the results.
    fn act(fax: &mut Fax, kind: Kind, cx: &mut Context<Fax>) -> u64 {
        fax.sweep(kind, cx);
        fax.gmail = Some(Arc::new(Gmail::offline()));
        fax.next_action - 1
    }

    #[gpui_kit::test]
    fn a_second_cmd_a_selects_the_whole_view(cx: &mut TestAppContext) {
        let (window, fax) = inbox(cx, false);
        press(cx, window, "cmd-a");
        press(cx, window, "cmd-a");
        // Each conversation is loaded, so there is nothing more to select.
        assert!(cx.read(|cx| fax.read(cx).selection.whole.is_none()));
        cx.update(|cx| fax.update(cx, |fax, _| fax.next_page = Some("p2".into())));
        press(cx, window, "cmd-a");
        assert!(cx.read(|cx| matches!(fax.read(cx).selection.whole, Some(Whole::Finding { .. }))));
        // No action goes to a part of the view while Gmail lists it.
        press(cx, window, "#");
        assert_eq!(cx.read(|cx| listed_ids(fax.read(cx))), ["a", "b", "c"]);
        press(cx, window, "escape");
        assert!(cx.read(|cx| fax.read(cx).selection.is_empty()));
    }

    #[gpui_kit::test]
    fn only_views_with_a_list_in_gmail_have_a_whole(cx: &mut TestAppContext) {
        let (_, fax) = inbox(cx, false);
        cx.update(|cx| {
            fax.update(cx, |fax, _| {
                let promotion = label("P", &Category::Promotion.label(), true);
                fax.set_labels(vec![label("L1", "Clients", true), promotion]);
                fax.next_page = Some("p2".into());
                let mut source = |view: View| {
                    fax.view = view;
                    fax.whole_source()
                };
                assert_eq!(source(View::Inbox), Some(INBOX.into()));
                assert_eq!(source(View::All), Some(Source::All));
                assert_eq!(source(View::Label("L1".into())), Some("L1".into()));
                assert_eq!(source(View::Category(Category::Promotion)), Some("P".into()));
                assert!(source(View::Search("from:shop".into())).is_some());
                for view in [
                    View::Label("TRASH".into()),
                    View::Label("SPAM".into()),
                    View::Label("DRAFT".into()),
                    View::Search("in:trash shop".into()),
                    View::Search("in:anywhere shop".into()),
                    View::Action,
                    View::Category(Category::Newsletter),
                ] {
                    assert!(source(view).is_none());
                }
            })
        });
    }

    #[gpui_kit::test]
    fn a_delete_goes_in_steps_and_undo_reverses_it(cx: &mut TestAppContext) {
        let (window, fax) = whole(cx, 2_497);
        cx.update_window(window, |_, window, cx| {
            fax.update(cx, |fax, cx| {
                let action = act(fax, Kind::Delete, cx);
                assert!(fax.listed.is_empty() && fax.selection.is_empty());
                assert_eq!(fax.notice.as_ref().unwrap().text, "2500 conversations moved to Trash");
                let sizes: Vec<usize> = fax.sweeps[&action].steps.iter().map(|s| s.ids.len()).collect();
                assert_eq!(sizes, [1000, 1000, 500]);
                // Gmail still lists the threads: one that was loaded and one that was not.
                assert!(fax.hold_out(refs(&["a", "m7"])).is_empty());
                assert_eq!(fax.hold_out(refs(&["new"])).len(), 1);
                // The user undoes it after two steps. Only those are reversed.
                fax.sweeps.get_mut(&action).unwrap().sent = 2;
                fax.undo(window, cx);
                let reverse = fax.sweeps[&action].reverse();
                assert_eq!(reverse.iter().map(|s| s.ids.len()).sum::<usize>(), 2000);
                assert!(reverse.iter().all(|s| s.add == ["INBOX"] && s.remove == ["TRASH"]));
                fax.sweep_end(action, false, Ok(()), cx);
                assert!(fax.sweeps[&action].running, "the undo runs");
                assert_eq!(fax.hold_out(refs(&["a", "m7"])).len(), 2);
                assert!(fax.store.values().all(|s| !s.thread.in_trash()));
                assert!(!fax.removed.lock().unwrap().contains("m7"));
                fax.sweep_end(action, true, Ok(()), cx);
                assert!(fax.sweeps.is_empty());
                assert_eq!(fax.notice.as_ref().unwrap().text, "Action undone");
            })
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn an_archive_takes_the_inbox_threads_only_and_an_error_brings_the_rows_back(cx: &mut TestAppContext) {
        let (_, fax) = inbox(cx, false);
        cx.update(|cx| {
            fax.update(cx, |fax, cx| {
                fax.next_page = Some("p2".into());
                let view = messages(&[("a-1", "a"), ("b-1", "b"), ("old", "old")]);
                let all: Found = found(view, messages(&[("a-1", "a"), ("b-1", "b")]), &HashSet::new(), false);
                fax.take_found(Ok(all), cx);
                let action = act(fax, Kind::Archive, cx);
                assert_eq!(fax.notice.as_ref().unwrap().text, "2 conversations archived");
                assert_eq!(fax.sweeps[&action].steps[0].ids, ["a-1", "b-1"]);
                assert_eq!(fax.sweeps[&action].steps[0].remove, ["INBOX"]);
                assert_eq!(listed_ids(fax), ["c"], "a row outside the selection stays");
                fax.sweep_end(action, false, Err(anyhow::anyhow!("no network")), cx);
                assert_eq!(fax.notice.as_ref().unwrap().text, "Archive stopped: no network");
                // The next list of Gmail shows the threads again.
                assert!(fax.history.base.is_none());
                let session = fax.gmail.clone().unwrap();
                fax.take_page(run(fax), &session, Ok((refs(&["a", "b", "c"]), None)), cx);
                assert_eq!(listed_ids(fax), ["a", "b", "c"]);
                assert!(fax.threads.iter().all(|t| t.has_label("INBOX")));
            })
        });
    }

    #[gpui_kit::test]
    fn a_whole_view_takes_archive_and_delete_only_and_a_toggle_ends_it(cx: &mut TestAppContext) {
        let (window, fax) = whole(cx, 10);
        for key in ["s", "l", "!"] {
            press(cx, window, key);
        }
        cx.update(|cx| {
            fax.update(cx, |fax, cx| {
                assert!(fax.sweeps.is_empty() && fax.bulks.is_empty() && fax.picker.is_none());
                assert_eq!(fax.status, "On the whole view, Fax can only archive or delete");
                // A row that loads later shows as selected.
                fax.append(refs(&["m1"]), cx);
                fax.place(vec![fetched("m1", "1", false)]);
                assert!(fax.selection.checked("m1"));
                fax.toggle_row("m1", cx);
                assert!(fax.selection.whole.is_none());
            })
        });
    }
}
