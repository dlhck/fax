//! The theme of the app: its row on the settings page. macOS sets light or dark.
//! The colors are in `theme.rs`, and the global `Palette` has the theme that shows.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::Fax;
use crate::config;
use crate::control::Control as _;
use crate::theme::{self, Palette, Scheme};

impl Fax {
    /// Change the theme. The open mail and the editors follow at once.
    pub(super) fn set_theme(&mut self, scheme: Scheme, window: &mut Window, cx: &mut Context<Self>) {
        // Demo mode writes no file.
        if self.fixture.is_none()
            && let Err(error) = config::save_scheme(scheme)
        {
            return self.set_status(format!("Setting not saved: {error}"), cx);
        }
        theme::apply(scheme, window.appearance(), cx);
        self.load_mail(cx);
        cx.notify();
    }

    /// The row "Theme" of the settings page. The dot of each choice has the
    /// accent color of the theme on its panel color.
    pub(super) fn render_theme_settings(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let choices = Scheme::ALL.map(|scheme| {
            let colors = Palette::new(scheme, p.is_dark());
            let dot = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(14.))
                .rounded_full()
                .border_1()
                .border_color(p.control_border)
                .bg(colors.panel)
                .child(div().size(px(6.)).rounded_full().bg(colors.brand));
            div()
                .id(scheme.id())
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .h_7()
                .px_3()
                .rounded(theme::RADIUS_6)
                .border_1()
                .cursor_pointer()
                .map(|chip| {
                    if scheme == p.scheme() {
                        chip.border_color(p.brand).bg(p.selected).text_color(p.text)
                    } else {
                        chip.border_color(p.control_border)
                            .text_color(p.text_secondary)
                            .hover(|s| s.bg(p.hover))
                    }
                })
                .control(p)
                .role(Role::RadioButton)
                .aria_toggled(if scheme == p.scheme() { Toggled::True } else { Toggled::False })
                .on_click(cx.listener(move |this, _, window, cx| this.set_theme(scheme, window, cx)))
                .child(dot)
                .child(scheme.label())
                .test_support()
        });
        super::settings::row("palette", "Theme")
            .help("Each theme has light and dark colors. Fax follows the appearance of macOS.")
            .control(div().flex().gap_2().children(choices))
            .render(p)
    }
}

#[cfg(test)]
mod tests {
    // No `use super::*`: GPUI's `test` macro would shadow `#[test]`.
    use gpui_kit::{AppContext as _, TestAppContext};
    use gpui_kit::test::TestWindowExt;

    use crate::theme::{Scheme, palette};
    use crate::ui::test_support::{inbox, press};

    #[gpui_kit::test]
    fn a_click_changes_the_theme_and_a_test_build_saves_no_setting(cx: &mut TestAppContext) {
        let (window, fax) = inbox(cx, true);
        press(cx, window, "cmd-,");
        let click = |cx: &mut TestAppContext| {
            cx.update_window(window, |_, window, cx| {
                window.render_frame(cx);
                window.click("orchid", cx);
            })
            .unwrap();
            cx.update(|cx| palette(cx).scheme())
        };
        assert_eq!(click(cx), Scheme::Graphite);
        cx.update(|cx| {
            fax.update(cx, |fax, _| {
                assert!(fax.status.starts_with("Setting not saved"), "{}", fax.status);
                // Demo mode keeps the change in memory.
                fax.fixture = Some(Vec::new());
            })
        });
        assert_eq!(click(cx), Scheme::Orchid);
    }
}
