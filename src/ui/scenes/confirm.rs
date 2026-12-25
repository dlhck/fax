//! The question before an action of the settings page that you cannot undo.

use super::*;
use crate::ui::confirm::Question;

/// Click the button of the settings page that asks this question.
pub(super) struct Ask(pub(super) Question);

impl Act for Ask {
    fn play(&self, fax: &mut Fax, window: &mut Window, cx: &mut Context<Fax>) {
        fax.ask(self.0, window, cx);
    }
}

pub const SCENES: &[Scene] = &[
    Scene {
        name: "confirm-clear",
        about: "Clear local mail on the settings page: the question, with the red button and Cancel",
        steps: &[Press("cmd-,"), Do(&Ask(Question::ClearLocalMail))],
    },
    Scene {
        name: "confirm-focus",
        about: "The question before Sign out, after Tab: the ring is around Cancel",
        steps: &[Press("cmd-,"), Do(&Ask(Question::SignOut)), Press("tab")],
    },
    Scene {
        name: "confirm-remove-key",
        about: "Remove key on the settings page: the question before the Jev key goes",
        steps: &[Press("cmd-,"), Do(&Ask(Question::RemoveJevKey))],
    },
];
