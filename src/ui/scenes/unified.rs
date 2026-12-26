//! "All inboxes": the mail of two accounts in one list.

use super::*;
use crate::accounts::{Account, Directory, Entry, Live};
use crate::ui::View;
use crate::ui::unified::Sessions;

/// Keeps the session of the second account.
struct Second(#[expect(dead_code, reason = "it only holds the session")] Entity<Fax>);

impl Global for Second {}

/// The account of demo mode and a second one with three threads, in "All inboxes".
struct Unified;

impl Act for Unified {
    fn play(&self, fax: &mut Fax, window: &mut Window, cx: &mut Context<Fax>) {
        const ADDRESS: &str = "alex@studio.example.com";
        let entry = |number, address: &str, name: &str| Entry {
            live: Live { name: name.into(), signed_in: true, ..Live::default() },
            ..Entry::new(Account::numbered(number), address)
        };
        cx.set_global(Directory::with(vec![entry(1, demo::ME, demo::NAME), entry(2, ADDRESS, "Studio Morgan")]));
        let second = cx.new(|cx| {
            let mut second = Fax::with_fixture(window, cx);
            second.account = Account::numbered(2);
            second.me = ADDRESS.into();
            // Each third thread of the fixture, with an id and a sender of its own.
            let senders = ["Ines Fuchs", "Harbor Print", "Milo Brandt"];
            let picked = fax.threads.iter().skip(1).step_by(3).zip(senders);
            second.threads = picked
                .map(|(thread, sender)| {
                    let mut thread = thread.clone();
                    thread.id = format!("studio-{}", thread.id);
                    for message in &mut thread.messages {
                        message.date -= 20 * 60 * 1000;
                        message.from_name = sender.into();
                    }
                    thread
                })
                .collect();
            for thread in &second.threads {
                if let Some(triage) = fax.triage.get(thread.id.trim_start_matches("studio-")) {
                    second.triage.insert(thread.id.clone(), *triage);
                }
            }
            second.listed = second
                .threads
                .iter()
                .map(|t| crate::gmail::ThreadRef { id: t.id.clone(), history_id: String::new() })
                .collect();
            second.set_view(View::Unified, cx);
            second
        });
        cx.set_global(Sessions(vec![(Account::numbered(2), second.downgrade())]));
        cx.set_global(Second(second));
        fax.set_view(View::Unified, cx);
    }
}

pub const SCENES: &[Scene] = &[
    Scene {
        name: "unified",
        about: "All inboxes: the threads of two accounts in one list, with the account in each row",
        steps: &[Do(&Unified)],
    },
    Scene {
        name: "unified-thread",
        about: "All inboxes with an open thread of the account that shows",
        steps: &[Do(&Unified), Open("contract")],
    },
];
