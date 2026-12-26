//! What each control of the app has in common, for the pointer, the keyboard and
//! VoiceOver.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::{self, Palette};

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

    /// The smaller size of a `button`, for a row, a notice or a toolbar.
    fn small(self) -> Self;

    /// The tooltip of a `button` with its key. The key is not in the button.
    fn key(self, name: impl Into<SharedString>, key: &'static str) -> Self;

    /// As `control`, for a checkbox with this name.
    fn checkbox(self, name: &'static str, checked: bool, p: Palette) -> Self;

    /// A row of a list with its own keys, such as `J` and `K`: only the fill while the
    /// pointer is down.
    fn pressable(self, p: Palette) -> Self;
}

impl Control for Stateful<Div> {
    fn control_on(self, pressed: Hsla, p: Palette) -> Self {
        control_with(self, pressed, Vec::new(), p.focus_ring(), p)
    }

    fn key(self, name: impl Into<SharedString>, key: &'static str) -> Self {
        crate::ui::with_tip(self, name, key)
    }

    fn small(self) -> Self {
        self.h(theme::CONTROL_SMALL).px(px(10.))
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

fn control_with(
    control: Stateful<Div>,
    pressed: Hsla,
    pressed_shadow: Vec<BoxShadow>,
    ring: Vec<BoxShadow>,
    p: Palette,
) -> Stateful<Div> {
    let button = control
        .role(Role::Button)
        .active(|style| style.bg(pressed).shadow(pressed_shadow));
    if !p.tab_stops {
        return button;
    }
    button
        .tab_index(0)
        .focus_visible(|style| style.shadow(ring.clone()))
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

/// The look of a `button`. The filled looks and `Outline` are raised, and they go flat
/// while the pointer is down.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Look {
    /// The default action of a dialog.
    Primary,
    /// It deletes something.
    Destructive,
    /// An action with an edge.
    Outline,
    /// An action without a fill, such as Cancel.
    Ghost,
}

/// A button. Give it its key with `Control::key`, which shows it in the tooltip.
pub(crate) fn button(
    id: impl Into<ElementId>,
    label: impl IntoElement,
    look: Look,
    p: Palette,
) -> Stateful<Div> {
    let button = button_shape(id, label).cursor_pointer();
    let filled = |fill: Hsla, hover: Hsla, pressed: Hsla, text: Hsla, button: Stateful<Div>| {
        let button = button
            .border_color(fill)
            .bg(fill)
            .text_color(text)
            .shadow(p.raised_shadow(fill))
            .hover(|style| style.bg(hover));
        control_with(button, pressed, p.pressed_shadow(), p.outer_focus_ring(), p)
    };
    match look {
        Look::Primary => filled(
            p.primary,
            p.primary_hover,
            p.primary_active,
            p.primary_text,
            button,
        ),
        Look::Destructive => filled(
            p.destructive,
            p.destructive_hover,
            p.destructive_active,
            p.destructive_foreground,
            button,
        ),
        Look::Outline => field_look(button, p)
            .shadow(p.outline_shadow())
            .text_color(p.text)
            .hover(|style| style.bg(p.selected))
            .control(p),
        Look::Ghost => button
            .text_color(p.text_secondary)
            .hover(|style| style.bg(p.selected))
            .control(p),
    }
}

/// The size and the text of a `button`, without colors and without an action. The edge
/// is there in each look, so a button keeps its width when its look changes.
pub(crate) fn button_shape(id: impl Into<ElementId>, label: impl IntoElement) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .h(theme::CONTROL_HEIGHT)
        .px(px(12.))
        .rounded(theme::RADIUS_8)
        .border_1()
        .border_color(transparent_black())
        .font_weight(theme::WEIGHT_MEDIUM)
        .child(label)
}

/// The label of a `button` with an icon.
pub(crate) fn with_icon(icon: &str, label: &'static str, p: Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(crate::ui::icon(icon, p.text_tertiary))
        .child(label)
}

/// The edge and the fill of a text field and of an outline button.
pub(crate) fn field_look<T: Styled + gpui_kit::prelude::FluentBuilder>(
    element: T,
    p: Palette,
) -> T {
    element
        .rounded(theme::RADIUS_8)
        .border_1()
        .border_color(p.field_border)
        .bg(p.field)
        // The dark fill is translucent, so a shadow would show through it.
        .when(!p.is_dark(), |element| element.shadow(p.control_shadow()))
}

/// A text field with an edge. It has a ring while it has the focus.
pub(crate) fn input(state: &Entity<InputState>, p: Palette) -> Input {
    // `Input::h` is only for a field with more than one line.
    Styled::h(field_look(Input::new(state), p), theme::CONTROL_HEIGHT)
        .px(px(10.))
        .text_size(theme::TEXT_SMALL)
}

/// The track of a choice of one of a few values. Its children are `segment`s.
pub(crate) fn segments(p: Palette) -> Div {
    div()
        .flex()
        .flex_none()
        .h(theme::CONTROL_HEIGHT)
        .p(px(3.))
        .rounded(theme::RADIUS_8)
        .bg(p.selected)
}

/// One value of `segments`. The chosen one is raised.
pub(crate) fn segment(id: impl Into<ElementId>, on: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .h_full()
        .px(px(10.))
        .rounded(theme::RADIUS_6)
        .border_1()
        .font_weight(theme::WEIGHT_MEDIUM)
        .map(|segment| match (on, p.is_dark()) {
            (true, true) => segment
                .bg(p.accent)
                .border_color(p.field_border)
                .text_color(p.text),
            (true, false) => segment
                .bg(p.field)
                .border_color(p.border)
                .shadow(p.control_shadow())
                .text_color(p.text),
            (false, _) => segment
                .border_color(transparent_black())
                .text_color(p.text_secondary)
                .hover(|style| style.text_color(p.text)),
        })
}

/// A chip that is on or off, for a choice that can wrap to more lines.
pub(crate) fn toggle(
    id: impl Into<ElementId>,
    label: impl IntoElement,
    on: bool,
    p: Palette,
) -> Stateful<Div> {
    if !on {
        return button(id, label, Look::Outline, p).small();
    }
    button_shape(id, label)
        .small()
        .border_1()
        .border_color(p.brand.opacity(0.45))
        .bg(p.brand.opacity(0.1))
        .text_color(p.text)
        .cursor_pointer()
        .control(p)
}

/// The box of a checkbox. The element around it has `Control::checkbox`.
pub(crate) fn check_box(on: bool, p: Palette) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(16.))
        .rounded(px(4.))
        .border_1()
        .map(|check| {
            if on {
                check
                    .border_color(p.primary)
                    .bg(p.primary)
                    .child(crate::ui::icon("check", p.primary_text).size(px(12.)))
            } else {
                check.border_color(p.control_border).bg(p.field)
            }
        })
}

/// Whether this mouse event pressed a control. The view below the control then takes the
/// focus, as it does for a click on text.
pub(crate) fn take_press(cx: &mut App) -> bool {
    std::mem::take(&mut cx.default_global::<Pressed>().0)
}
