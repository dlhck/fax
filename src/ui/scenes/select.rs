//! Selection and bulk actions.

use super::search::AllMail;
use super::*;
use crate::jev::Category;
use crate::ui::View as Page;
use crate::ui::select::Whole;

/// Open the view "Promotion", with this many promotions in the inbox below its first page.
struct Promotions(usize);

impl Act for Promotions {
    fn play(&self, fax: &mut Fax, _: &mut Window, cx: &mut Context<Fax>) {
        let label = fax.labels[&Category::Promotion.label()].clone();
        if let Some(fixture) = &mut fax.fixture {
            fixture.extend(demo::older(self.0).into_iter().map(|mut thread| {
                thread.messages[0].label_ids.push(label.clone());
                thread
            }));
        }
        fax.set_view(Page::Category(Category::Promotion), cx);
    }
}

/// Gmail lists the messages of the view, and this many arrived.
struct Finding(usize);

impl Act for Finding {
    fn play(&self, fax: &mut Fax, _: &mut Window, cx: &mut Context<Fax>) {
        fax.selection.whole = Some(Whole::Finding { count: self.0, _task: Task::ready(()) });
        cx.notify();
    }
}

pub const SCENES: &[Scene] = &[
    Scene {
        name: "select-one",
        about: "One row selected with `x`: the panel for one conversation",
        steps: &[Open("contract"), Press("x")],
    },
    Scene {
        name: "select",
        about: "Three rows selected with `x` and `⇧J`: the checkboxes, the tint and the panel with the actions",
        steps: &[Open("contract"), Press("x"), Press("shift-j"), Press("shift-j")],
    },
    Scene {
        name: "select-labels",
        about: "The label picker (`l`) for two selected threads",
        steps: &[Open("contract"), Press("x"), Press("shift-j"), Press("l")],
    },
    Scene {
        name: "select-archive",
        about: "Two selected threads archived with `e`, and the notice with Undo",
        steps: &[Open("contract"), Press("x"), Press("shift-j"), Press("e")],
    },
    Scene {
        name: "select-delete",
        about: "Four selected threads in two sections moved to Trash with `#`, and the notice with Undo",
        steps: &[Open("contract"), Press("x"), Press("shift-j"), Press("shift-j"), Press("shift-j"), Press("#")],
    },
    Scene {
        name: "select-all-mail",
        about: "All Mail with each row selected with `⌘A`, and actions off with their reason",
        steps: &[Do(&AllMail), Press("cmd-a")],
    },
    Scene {
        name: "select-whole-offer",
        about: "The loaded promotions selected with `⌘A`, and the row that selects the whole view",
        steps: &[Do(&Promotions(140)), Press("cmd-a")],
    },
    Scene {
        name: "select-whole-finding",
        about: "Gmail lists the messages of the whole view: the count so far",
        steps: &[Do(&Promotions(140)), Press("cmd-a"), Do(&Finding(3500))],
    },
    Scene {
        name: "select-whole",
        about: "Each promotion of the inbox selected with a second `⌘A`: Archive and Delete",
        steps: &[Do(&Promotions(140)), Press("cmd-a"), Press("cmd-a")],
    },
    Scene {
        name: "select-whole-delete",
        about: "Each promotion of the inbox moved to Trash with `#`, and the notice with Undo",
        steps: &[Do(&Promotions(140)), Press("cmd-a"), Press("cmd-a"), Press("#")],
    },
];
