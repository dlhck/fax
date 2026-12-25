//! The themes. Demo mode starts with the default theme, so each other scene shows
//! Graphite.

use super::*;
use crate::theme::Scheme;

/// Choose the theme, as a click on the settings page does.
struct Theme(Scheme);

impl Act for Theme {
    fn play(&self, fax: &mut Fax, window: &mut Window, cx: &mut Context<Fax>) {
        fax.set_theme(self.0, window, cx);
    }
}

pub const SCENES: &[Scene] = &[
    Scene {
        name: "theme-orchid",
        about: "An open HTML mail, then the theme Orchid: the sidebar, the list and the mail change",
        steps: &[Open("weekly"), Do(&Theme(Scheme::Orchid))],
    },
    Scene {
        name: "theme-orchid-compose",
        about: "The composer with a signature, then the theme Orchid: the editor changes",
        steps: &[Press("c"), Body(BODY), Do(&Theme(Scheme::Orchid))],
    },
    Scene {
        name: "theme-orchid-settings",
        about: "The settings page with the theme Orchid",
        steps: &[Do(&Theme(Scheme::Orchid)), Press("cmd-,")],
    },
    Scene {
        name: "theme-paper",
        about: "An open HTML mail, then the theme Paper: the sidebar, the list and the mail change",
        steps: &[Open("weekly"), Do(&Theme(Scheme::Paper))],
    },
    Scene {
        name: "theme-paper-compose",
        about: "The composer with a signature, then the theme Paper: the editor changes",
        steps: &[Press("c"), Body(BODY), Do(&Theme(Scheme::Paper))],
    },
];
