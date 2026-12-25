//! The context menu of a row in the list.

use super::*;

/// A right click on the row "contract", as the pointer does.
struct RightClick;

impl Act for RightClick {
    fn play(&self, fax: &mut Fax, window: &mut Window, cx: &mut Context<Fax>) {
        fax.open_context_menu("contract", point(px(420.), px(150.)), window, cx);
    }
}

/// A click on More in the thread header.
struct More;

impl Act for More {
    fn play(&self, fax: &mut Fax, window: &mut Window, cx: &mut Context<Fax>) {
        fax.open_more_menu(window, cx);
    }
}

pub const SCENES: &[Scene] = &[
    Scene {
        name: "context-menu",
        about: "The menu of a right click on a row: reply, move, read, star and labels, with the second item highlighted",
        steps: &[Do(&RightClick), Press("down"), Press("down")],
    },
    Scene {
        name: "context-menu-selection",
        about: "The menu of a right click on a selected row: the actions for the three selected threads",
        steps: &[Open("contract"), Press("x"), Press("shift-j"), Press("shift-j"), Do(&RightClick)],
    },
    Scene {
        name: "thread-more",
        about: "The More menu of the thread header over HTML mail: the mail stays in view below the menu",
        steps: &[Open("invoice"), Do(&More), Press("down")],
    },
];
