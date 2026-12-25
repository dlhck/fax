//! What each control of the app has in common, for the pointer, the keyboard and
//! VoiceOver.

use gpui_kit::*;

use crate::theme::Palette;

/// The user pressed a control with the pointer in this event. See `take_press`.
#[derive(Default)]
struct Pressed(bool);

impl Global for Pressed {}

pub(crate) trait Control: Sized {
    /// Make this a button: it has a fill while the pointer is down, `Tab` reaches it,
    /// and it has a ring while the keyboard has it.
    fn control(self, p: Palette) -> Self {
        self.control_on(p.accent, p)
    }

    /// As `control`, for a button whose fill while the pointer is down is `pressed`.
    fn control_on(self, pressed: Hsla, p: Palette) -> Self;

    /// As `control`, for a checkbox with this name.
    fn checkbox(self, name: &'static str, checked: bool, p: Palette) -> Self;

    /// A row of a list with its own keys, such as `J` and `K`: only the fill while the
    /// pointer is down.
    fn pressable(self, p: Palette) -> Self;
}

impl Control for Stateful<Div> {
    fn control_on(self, pressed: Hsla, p: Palette) -> Self {
        let button = self.role(Role::Button).active(|style| style.bg(pressed));
        if !p.tab_stops {
            return button;
        }
        button
            .tab_index(0)
            .focus_visible(|style| style.shadow(p.focus_ring()))
            // GPUI gives the focus to an element that takes it from `Tab` also on a click.
            // Then the keys of the list stop. The view takes the focus with `take_press`.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.default_global::<Pressed>().0 = true;
                cx.defer(|cx| cx.default_global::<Pressed>().0 = false);
            })
            // These keys click the control. A dialog must not also take them as the key of
            // its default action.
            .on_key_down(|event, _, cx| {
                let key = &event.keystroke;
                if matches!(key.key.as_str(), "enter" | "space") && !key.modifiers.modified() {
                    cx.stop_propagation();
                }
            })
    }

    fn checkbox(self, name: &'static str, checked: bool, p: Palette) -> Self {
        self.control(p)
            .role(Role::CheckBox)
            .aria_label(name)
            .aria_toggled(if checked { Toggled::True } else { Toggled::False })
    }

    fn pressable(self, p: Palette) -> Self {
        self.active(|style| style.bg(p.accent))
    }
}

/// Whether this mouse event pressed a control. The view below the control then takes the
/// focus, as it does for a click on text.
pub(crate) fn take_press(cx: &mut App) -> bool {
    std::mem::take(&mut cx.default_global::<Pressed>().0)
}
