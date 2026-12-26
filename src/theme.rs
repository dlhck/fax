//! The colors, sizes and shadows of Fax.
//!
//! A `Scheme` is a theme that the user can choose. Each one has a light and a
//! dark palette, and macOS sets which one shows. A palette has one accent (the
//! `brand` colors) that marks the active and unread items. `Tones` has the
//! colors that differ between the themes. `Palette::from_light` and
//! `Palette::from_dark` derive the fills and the edges from them.
//!
//! The values are OKLCH. `oklch` converts each one to sRGB, as a browser does
//! on an sRGB display: the channels that are out of gamut are clipped, and
//! each channel is rounded to 8 bits. `alpha` gives a color with alpha, so
//! GPUI blends it over the surface below it. A mix of two opaque colors is
//! `mix`. The tests check the contrast of each text on each surface.

use std::borrow::Cow;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

/// The system font of macOS, San Francisco. The web views use `-apple-system`.
pub const FONT: &str = ".SystemUIFont";
/// Only for code.
pub const MONO: &str = "Geist Mono";

/// The rem of the app. GPUI helpers such as `px_8()` use it. It is not a
/// text size, so a change of the text sizes keeps the spacing.
pub const REM: Pixels = px(13.);

/// Micro text, such as an initial in an avatar.
pub const TEXT_MICRO: Pixels = px(11.);
/// Small text and keyboard hints.
pub const TEXT_MINI: Pixels = px(12.);
/// The body and UI text.
pub const TEXT_SMALL: Pixels = px(14.);
/// The text of a message, read or written.
pub const TEXT_REGULAR: Pixels = px(14.);
/// The subject of an open thread or a new message.
pub const TEXT_TITLE: Pixels = px(22.);

/// The line height of UI text, relative to its size: 14 px text has a 20 px line.
pub const LINE_RELATIVE: f32 = 20. / 14.;
/// Line height of `TEXT_REGULAR` body text.
pub const LINE_REGULAR: Pixels = px(21.);

/// The height of a button and of a text field.
pub const CONTROL_HEIGHT: Pixels = px(32.);
/// The height of a button in a row, a notice or a toolbar, and of an icon button.
pub const CONTROL_SMALL: Pixels = px(28.);

/// Rows, icon buttons, tooltips.
pub const RADIUS_6: Pixels = px(6.);
/// Buttons, fields.
pub const RADIUS_8: Pixels = px(8.);
/// Panels, dialogs, popups, notices.
pub const RADIUS_12: Pixels = px(12.);
/// The label picker.
pub const RADIUS_16: Pixels = px(16.);

// GPUI finds only the regular and the bold cut of the system font. So medium
// text shows as regular and semibold text as bold. Use semibold for headings.
pub const WEIGHT_NORMAL: FontWeight = FontWeight::NORMAL;
pub const WEIGHT_MEDIUM: FontWeight = FontWeight::MEDIUM;
pub const WEIGHT_SEMIBOLD: FontWeight = FontWeight::SEMIBOLD;

/// The part of the window that its own color covers. The blurred desktop has the rest. The
/// tests check the text of the sidebar on a black and on a white desktop.
const WINDOW_TINT: f32 = 0.82;

/// An OKLCH color: lightness, chroma and hue in degrees.
#[derive(Clone, Copy)]
struct Oklch(f64, f64, f64);

const WHITE: Oklch = Oklch(1., 0., 0.);
const BLACK: Oklch = Oklch(0., 0., 0.);

/// A theme. `ui/appearance.rs` has its row on the settings page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Scheme {
    /// Neutral greys and one blue, from the default theme of T3 Code
    /// (`packages/shared/src/themePalettes.ts` of `pingdotgg/t3code`, MIT).
    #[default]
    Graphite,
    /// Pink and plum, from the theme "T3 Chat" of the same file.
    Orchid,
    /// Warm paper, black ink and the blue of the app icon. The neutral colors
    /// have the hue of paper (85) and little chroma.
    Paper,
}

impl Scheme {
    pub const ALL: [Self; 3] = [Self::Graphite, Self::Orchid, Self::Paper];

    /// The name on the settings page.
    pub fn label(self) -> &'static str {
        match self {
            Self::Graphite => "Graphite",
            Self::Orchid => "Orchid",
            Self::Paper => "Paper",
        }
    }

    /// The value of `theme` in `config.json`.
    pub fn id(self) -> &'static str {
        match self {
            Self::Graphite => "graphite",
            Self::Orchid => "orchid",
            Self::Paper => "paper",
        }
    }

    /// The theme with this id. An unknown id gives the default.
    pub fn from_id(id: &str) -> Self {
        Self::ALL.into_iter().find(|scheme| scheme.id() == id).unwrap_or_default()
    }
}

// The blue of the icon.
const BRAND_500: Oklch = Oklch(0.71, 0.17, 243.);
const BRAND_600: Oklch = Oklch(0.6, 0.18, 247.);
const BRAND_800: Oklch = Oklch(0.46, 0.15, 250.);
// Ink on paper.
const NEUTRAL_50: Oklch = Oklch(0.98, 0.006, 85.);
const NEUTRAL_100: Oklch = Oklch(0.94, 0.008, 85.);
const NEUTRAL_200: Oklch = Oklch(0.86, 0.007, 85.);
const NEUTRAL_400: Oklch = Oklch(0.68, 0.008, 85.);
const NEUTRAL_500: Oklch = Oklch(0.55, 0.007, 85.);
const NEUTRAL_900: Oklch = Oklch(0.18, 0.004, 85.);
const NEUTRAL_950: Oklch = Oklch(0.12, 0.003, 85.);
// The surfaces: paper in light mode, ink in dark mode.
const PAPER_RAISED: Oklch = Oklch(1., 0., 0.);
const PAPER_PANEL: Oklch = Oklch(0.988, 0.005, 85.);
const PAPER_WINDOW: Oklch = Oklch(0.965, 0.008, 85.);
const INK_RAISED: Oklch = Oklch(0.24, 0.005, 85.);
const INK_PANEL: Oklch = Oklch(0.21, 0.004, 85.);
const DESTRUCTIVE_50: Oklch = Oklch(0.98, 0.015, 28.);
const DESTRUCTIVE_500: Oklch = Oklch(0.54, 0.2, 28.);
// The dots of the categories.
const VIZ_1: Oklch = Oklch(0.6, 0.14, 262.);
const VIZ_2: Oklch = Oklch(0.66, 0.14, 155.);
const VIZ_3: Oklch = Oklch(0.57, 0.16, 300.);
const VIZ_4: Oklch = Oklch(0.73, 0.14, 75.);
const VIZ_5: Oklch = Oklch(0.61, 0.17, 18.);

/// The sRGB color of `color`, as 8-bit channels. The matrices are those of
/// CSS Color 4.
fn oklch(color: Oklch) -> Rgba {
    let Oklch(l, c, h) = color;
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let l_ = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m_ = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let s_ = (l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    let linear = [
        4.0767416621 * l_ - 3.3077115913 * m_ + 0.2309699292 * s_,
        -1.2684380046 * l_ + 2.6097574011 * m_ - 0.3413193965 * s_,
        -0.0041960863 * l_ - 0.7034186147 * m_ + 1.7076147010 * s_,
    ];
    let [r, g, b] = linear.map(|x| {
        let x = x.clamp(0., 1.);
        let v = if x <= 0.0031308 {
            12.92 * x
        } else {
            1.055 * x.powf(1. / 2.4) - 0.055
        };
        ((v * 255.).round() / 255.) as f32
    });
    Rgba { r, g, b, a: 1. }
}

fn solid(color: Oklch) -> Hsla {
    oklch(color).into()
}

/// `color` with alpha.
fn alpha(color: Oklch, alpha: f32) -> Hsla {
    Rgba {
        a: alpha,
        ..oklch(color)
    }
    .into()
}

/// `a` with the part `t` of `b`, mixed in OKLab.
fn mix(a: Oklch, b: Oklch, t: f64) -> Hsla {
    let lab = |Oklch(l, c, h): Oklch| (l, c * h.to_radians().cos(), c * h.to_radians().sin());
    let ((l1, a1, b1), (l2, a2, b2)) = (lab(a), lab(b));
    let (l, a, b) = (l1 + (l2 - l1) * t, a1 + (a2 - a1) * t, b1 + (b2 - b1) * t);
    solid(Oklch(l, a.hypot(b), b.atan2(a).to_degrees()))
}

#[derive(Clone, Copy)]
pub struct Palette {
    /// The opaque ground below the panels, and the text of a tooltip.
    pub bg: Hsla,
    /// The window and the sidebar: `bg` over the blurred desktop. Text on it needs the
    /// palette of `on_window`.
    pub window: Hsla,
    /// The open row and a checked row of the list: a tint of `brand`.
    pub row_selected: Hsla,
    /// Content panel.
    pub panel: Hsla,
    /// Dialogs, the composer and the reply box.
    pub elevated: Hsla,
    /// Menus, popups, tooltips and notices. It has the fill of `elevated`.
    /// The edge of `overlay_shadow` lifts it.
    pub menu: Hsla,
    /// A hovered row: half of `selected`.
    pub hover: Hsla,
    /// A selected row, a chip, a key hint, a skeleton.
    pub selected: Hsla,
    /// The hover step of a control that rests on `selected`.
    pub accent: Hsla,
    /// Inline code.
    pub code: Hsla,
    /// The fill of a text field and of an outline button.
    pub field: Hsla,
    /// The edge of a text field and of an outline button.
    pub field_border: Hsla,
    /// The active item of the sidebar.
    pub sidebar_active: Hsla,
    /// Dividers and the edge of fields.
    pub border: Hsla,
    /// The stronger edge of an outline control.
    pub border_strong: Hsla,
    /// An unchecked checkbox.
    pub control_border: Hsla,
    pub text: Hsla,
    pub text_secondary: Hsla,
    /// Muted text. It holds 4.5:1 on each surface and fill.
    pub text_tertiary: Hsla,
    /// Placeholders and decoration only, below 4.5:1.
    pub text_quaternary: Hsla,
    /// The blue as a mark: the unread dot, the active and selected
    /// item, the focus ring.
    pub brand: Hsla,
    /// The blue as text, such as a link.
    pub brand_text: Hsla,
    /// The blue as a fill, for the identity of the app.
    pub brand_fill: Hsla,
    /// Text and icons on `brand_fill`.
    pub brand_foreground: Hsla,
    /// The fill of a primary button and of a checked box.
    pub primary: Hsla,
    /// Text on `primary`.
    pub primary_text: Hsla,
    /// A hovered primary button: `primary` with 14% of the background.
    pub primary_hover: Hsla,
    /// A primary button while the pointer is down: `primary` with 24% of the background.
    pub primary_active: Hsla,
    /// The fill of a destructive button.
    pub destructive: Hsla,
    /// A hovered destructive button. It is darker, so its text keeps the contrast.
    pub destructive_hover: Hsla,
    /// A destructive button while the pointer is down.
    pub destructive_active: Hsla,
    /// Text on `destructive`.
    pub destructive_foreground: Hsla,
    /// Destructive text on a surface, such as an invalid address.
    pub destructive_text: Hsla,
    /// The backdrop of a dialog.
    pub scrim: Hsla,
    /// The backdrop of the label picker, a palette.
    pub scrim_subtle: Hsla,
    /// The thumb of a scrollbar. It is `border`.
    pub scrollbar: Hsla,
    /// The star and "Action required".
    pub yellow: Hsla,
    // The dots of the categories.
    pub blue: Hsla,
    pub green: Hsla,
    pub violet: Hsla,
    pub gold: Hsla,
    pub red: Hsla,
    scheme: Scheme,
    dark: bool,
    /// `Tab` reaches the controls with this palette. It is off behind a dialog, and in
    /// the composer, where `Tab` moves along the fields.
    pub tab_stops: bool,
}

/// The colors of one palette that differ between the themes. The fields have the
/// meaning of those of `Palette`.
struct Tones {
    bg: Oklch,
    panel: Oklch,
    elevated: Oklch,
    text: Oklch,
    text_secondary: Oklch,
    text_tertiary: Oklch,
    text_quaternary: Oklch,
    brand: Oklch,
    brand_text: Oklch,
    brand_fill: Oklch,
    brand_foreground: Oklch,
    primary: Oklch,
    primary_text: Oklch,
    destructive_text: Oklch,
}

const GRAPHITE_LIGHT: Tones = Tones {
    bg: Oklch(0.985, 0., 0.),
    panel: Oklch(0.991, 0., 0.),
    elevated: WHITE,
    text: Oklch(0.274, 0.006, 286.),
    text_secondary: Oklch(0.4, 0.014, 286.),
    text_tertiary: Oklch(0.505, 0.016, 286.),
    text_quaternary: Oklch(0.68, 0.015, 286.),
    brand: Oklch(0.488, 0.217, 264.),
    brand_text: Oklch(0.488, 0.217, 264.),
    brand_fill: Oklch(0.488, 0.217, 264.),
    brand_foreground: WHITE,
    primary: Oklch(0.488, 0.217, 264.),
    primary_text: WHITE,
    destructive_text: Oklch(0.52, 0.19, 28.),
};

const GRAPHITE_DARK: Tones = Tones {
    bg: BLACK,
    panel: Oklch(0.145, 0., 0.),
    elevated: Oklch(0.178, 0., 0.),
    text: Oklch(0.97, 0., 0.),
    text_secondary: Oklch(0.86, 0., 0.),
    text_tertiary: Oklch(0.69, 0., 0.),
    text_quaternary: Oklch(0.5, 0., 0.),
    brand: Oklch(0.571, 0.21, 264.),
    brand_text: Oklch(0.707, 0.165, 254.6),
    brand_fill: Oklch(0.571, 0.21, 264.),
    brand_foreground: WHITE,
    primary: Oklch(0.571, 0.21, 264.),
    primary_text: WHITE,
    destructive_text: Oklch(0.72, 0.17, 25.),
};

const ORCHID_LIGHT: Tones = Tones {
    bg: Oklch(0.94, 0.027, 322.6),
    panel: Oklch(0.982, 0.01, 325.7),
    elevated: WHITE,
    text: Oklch(0.326, 0.116, 325.),
    text_secondary: Oklch(0.4, 0.1, 322.),
    text_tertiary: Oklch(0.48, 0.11, 335.),
    text_quaternary: Oklch(0.66, 0.07, 323.),
    brand: Oklch(0.592, 0.218, 0.6),
    brand_text: Oklch(0.48, 0.185, 354.5),
    brand_fill: Oklch(0.52, 0.195, 0.3),
    brand_foreground: WHITE,
    primary: Oklch(0.52, 0.195, 0.3),
    primary_text: WHITE,
    destructive_text: Oklch(0.48, 0.18, 20.),
};

const ORCHID_DARK: Tones = Tones {
    bg: Oklch(0.186, 0.019, 322.),
    panel: Oklch(0.228, 0.02, 307.5),
    elevated: Oklch(0.28, 0.022, 309.5),
    text: Oklch(0.981, 0.004, 301.4),
    text_secondary: Oklch(0.88, 0.031, 320.),
    text_tertiary: Oklch(0.75, 0.03, 320.),
    text_quaternary: Oklch(0.56, 0.03, 308.),
    brand: Oklch(0.68, 0.19, 0.6),
    brand_text: Oklch(0.8, 0.12, 350.),
    brand_fill: Oklch(0.461, 0.185, 4.1),
    brand_foreground: Oklch(0.95, 0.03, 343.7),
    primary: Oklch(0.461, 0.185, 4.1),
    primary_text: Oklch(0.95, 0.03, 343.7),
    destructive_text: Oklch(0.75, 0.15, 25.),
};

const PAPER_LIGHT: Tones = Tones {
    bg: PAPER_WINDOW,
    panel: PAPER_PANEL,
    elevated: PAPER_RAISED,
    text: NEUTRAL_900,
    text_secondary: Oklch(0.37, 0.007, 85.),
    text_tertiary: Oklch(0.5, 0.008, 85.),
    text_quaternary: NEUTRAL_400,
    brand: BRAND_600,
    brand_text: BRAND_800,
    brand_fill: BRAND_500,
    brand_foreground: NEUTRAL_950,
    primary: NEUTRAL_900,
    primary_text: NEUTRAL_50,
    destructive_text: Oklch(0.52, 0.19, 28.),
};

const PAPER_DARK: Tones = Tones {
    bg: NEUTRAL_900,
    panel: INK_PANEL,
    elevated: INK_RAISED,
    text: Oklch(0.955, 0.007, 85.),
    text_secondary: NEUTRAL_200,
    text_tertiary: Oklch(0.715, 0.008, 85.),
    text_quaternary: NEUTRAL_500,
    brand: BRAND_500,
    brand_text: BRAND_500,
    brand_fill: BRAND_500,
    brand_foreground: NEUTRAL_950,
    primary: NEUTRAL_100,
    primary_text: NEUTRAL_900,
    destructive_text: Oklch(0.72, 0.17, 25.),
};

impl Global for Palette {}

impl Palette {
    pub fn new(scheme: Scheme, dark: bool) -> Self {
        match (scheme, dark) {
            (Scheme::Graphite, false) => Self::from_light(scheme, GRAPHITE_LIGHT),
            (Scheme::Graphite, true) => Self::from_dark(scheme, GRAPHITE_DARK),
            (Scheme::Orchid, false) => Self::from_light(scheme, ORCHID_LIGHT),
            (Scheme::Orchid, true) => Self::from_dark(scheme, ORCHID_DARK),
            (Scheme::Paper, false) => Self::from_light(scheme, PAPER_LIGHT),
            (Scheme::Paper, true) => Self::from_dark(scheme, PAPER_DARK),
        }
    }

    fn from_dark(scheme: Scheme, t: Tones) -> Self {
        Self {
            bg: solid(t.bg),
            window: alpha(t.bg, WINDOW_TINT),
            row_selected: alpha(t.brand, 0.22),
            panel: solid(t.panel),
            elevated: solid(t.elevated),
            menu: solid(t.elevated),
            hover: alpha(t.text, 0.03),
            selected: alpha(t.text, 0.06),
            accent: alpha(t.text, 0.095),
            code: alpha(t.text, 0.07),
            field: alpha(t.text, 0.045),
            field_border: alpha(WHITE, 0.11),
            sidebar_active: alpha(t.text, 0.12),
            border: alpha(WHITE, 0.075),
            border_strong: alpha(WHITE, 0.13),
            control_border: alpha(t.text, 0.4),
            text: solid(t.text),
            text_secondary: solid(t.text_secondary),
            text_tertiary: solid(t.text_tertiary),
            text_quaternary: solid(t.text_quaternary),
            brand: solid(t.brand),
            brand_text: solid(t.brand_text),
            brand_fill: solid(t.brand_fill),
            brand_foreground: solid(t.brand_foreground),
            primary: solid(t.primary),
            primary_text: solid(t.primary_text),
            primary_hover: mix(t.primary, t.bg, 0.14),
            primary_active: mix(t.primary, t.bg, 0.24),
            destructive: solid(DESTRUCTIVE_500),
            destructive_hover: mix(DESTRUCTIVE_500, BLACK, 0.1),
            destructive_active: mix(DESTRUCTIVE_500, BLACK, 0.18),
            destructive_foreground: solid(DESTRUCTIVE_50),
            destructive_text: solid(t.destructive_text),
            scrim: alpha(BLACK, 0.45),
            scrim_subtle: alpha(BLACK, 0.42),
            scrollbar: alpha(WHITE, 0.075),
            yellow: solid(Oklch(0.83, 0.15, 75.)),
            blue: solid(VIZ_1),
            green: solid(VIZ_2),
            violet: solid(VIZ_3),
            gold: solid(VIZ_4),
            red: solid(VIZ_5),
            scheme,
            dark: true,
            tab_stops: true,
        }
    }

    fn from_light(scheme: Scheme, t: Tones) -> Self {
        Self {
            bg: solid(t.bg),
            window: alpha(t.bg, WINDOW_TINT),
            row_selected: alpha(t.brand, 0.12),
            panel: solid(t.panel),
            elevated: solid(t.elevated),
            menu: solid(t.elevated),
            hover: alpha(t.text, 0.0275),
            selected: alpha(t.text, 0.055),
            accent: alpha(t.text, 0.085),
            code: alpha(t.text, 0.07),
            field: solid(t.elevated),
            field_border: alpha(t.text, 0.12),
            sidebar_active: alpha(t.text, 0.08),
            border: alpha(t.text, 0.0975),
            border_strong: alpha(t.text, 0.18),
            control_border: solid(Oklch(0.62, t.text_tertiary.1, t.text_tertiary.2)),
            text: solid(t.text),
            text_secondary: solid(t.text_secondary),
            text_tertiary: solid(t.text_tertiary),
            text_quaternary: solid(t.text_quaternary),
            brand: solid(t.brand),
            brand_text: solid(t.brand_text),
            brand_fill: solid(t.brand_fill),
            brand_foreground: solid(t.brand_foreground),
            primary: solid(t.primary),
            primary_text: solid(t.primary_text),
            primary_hover: mix(t.primary, t.bg, 0.14),
            // Darker, not lighter: the text needs its contrast.
            primary_active: mix(t.primary, BLACK, 0.1),
            destructive: solid(DESTRUCTIVE_500),
            destructive_hover: mix(DESTRUCTIVE_500, BLACK, 0.1),
            destructive_active: mix(DESTRUCTIVE_500, BLACK, 0.18),
            destructive_foreground: solid(DESTRUCTIVE_50),
            destructive_text: solid(t.destructive_text),
            scrim: alpha(BLACK, 0.45),
            scrim_subtle: alpha(BLACK, 0.18),
            scrollbar: alpha(t.text, 0.0975),
            yellow: solid(Oklch(0.74, 0.16, 62.)),
            blue: solid(VIZ_1),
            green: solid(VIZ_2),
            violet: solid(VIZ_3),
            gold: solid(VIZ_4),
            red: solid(VIZ_5),
            scheme,
            dark: false,
            tab_stops: true,
        }
    }

    /// This palette for controls that `Tab` skips.
    pub fn no_tab_stops(self) -> Self {
        Self { tab_stops: false, ..self }
    }

    /// This palette for text and icons on `window`. The desktop can be dark in light mode and
    /// light in dark mode, so the muted text is stronger.
    pub fn on_window(self) -> Self {
        Self { text_tertiary: self.text_secondary, ..self }
    }

    /// The fill and the text of the tile of a sender without a logo. The same `key` always
    /// gives the same hue.
    pub fn tile(&self, key: &str) -> (Hsla, Hsla) {
        const HUES: [f64; 8] = [18., 55., 95., 150., 200., 250., 290., 335.];
        let sum = key.bytes().fold(0u32, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte.into()));
        let hue = HUES[sum as usize % HUES.len()];
        if self.dark {
            (solid(Oklch(0.34, 0.06, hue)), solid(Oklch(0.87, 0.08, hue)))
        } else {
            (solid(Oklch(0.92, 0.045, hue)), solid(Oklch(0.44, 0.11, hue)))
        }
    }

    /// The ring of a control that the keyboard has. It is inside the control, so a
    /// scroll area does not clip it.
    pub fn focus_ring(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: self.brand,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(2.),
            inset: true,
        }]
    }

    /// The ring of a control with an opaque fill. It is around the control, because the
    /// fill can have the color of the ring.
    pub fn outer_focus_ring(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: self.brand.opacity(0.5),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(3.),
            inset: false,
        }]
    }

    pub fn is_dark(&self) -> bool {
        self.dark
    }

    pub fn scheme(&self) -> Scheme {
        self.scheme
    }

    /// For menus, popups, dialogs and notices: a 1 px
    /// edge and a soft drop. The edge is the border of the popup.
    pub fn overlay_shadow(&self) -> Vec<BoxShadow> {
        let shadow = |color: Hsla, y: f32, blur: f32, spread: f32| BoxShadow {
            color,
            offset: point(px(0.), px(y)),
            blur_radius: px(blur),
            spread_radius: px(spread),
            inset: false,
        };
        if self.dark {
            vec![
                shadow(alpha(WHITE, 0.12), 0., 0., 1.),
                shadow(alpha(BLACK, 0.6), 16., 40., -8.),
            ]
        } else {
            // The light shadows are tinted with the light `text`.
            vec![
                shadow(self.text.opacity(0.1), 0., 0., 1.),
                shadow(self.text.opacity(0.18), 12., 32., -8.),
                shadow(self.text.opacity(0.08), 4., 8., -4.),
            ]
        }
    }

    /// For a resting button with this fill: a light line below its top edge and a drop
    /// shadow in the color of the fill. The values are those of the buttons of T3 Code.
    pub fn raised_shadow(&self, fill: Hsla) -> Vec<BoxShadow> {
        vec![
            // GPUI measures an inset from the outer side of the 1 px edge, and paints
            // the edge over it. So 2 px show as a line of 1 px.
            top_line(alpha(WHITE, 0.16), 2.),
            BoxShadow {
                color: fill.opacity(0.24),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
        ]
    }

    /// For a button with a fill while the pointer is down: a dark line below its top edge.
    pub fn pressed_shadow(&self) -> Vec<BoxShadow> {
        vec![top_line(alpha(BLACK, 0.08), 2.)]
    }

    /// For the round button that floats on the sidebar.
    pub fn float_shadow(&self) -> Vec<BoxShadow> {
        let shadow = |alpha_: f32, y: f32, blur: f32, spread: f32| BoxShadow {
            color: alpha(BLACK, alpha_),
            offset: point(px(0.), px(y)),
            blur_radius: px(blur),
            spread_radius: px(spread),
            inset: false,
        };
        if self.dark {
            vec![shadow(0.5, 1., 4., 0.), top_line(alpha(WHITE, 0.12), 1.)]
        } else {
            vec![shadow(0.06, 0., 0., 0.5), shadow(0.14, 1., 4., 0.)]
        }
    }

    /// For a resting outline button. In dark mode its top edge is lighter. The fill is
    /// translucent there, so a drop shadow would show through it.
    pub fn outline_shadow(&self) -> Vec<BoxShadow> {
        if self.dark {
            vec![top_line(alpha(WHITE, 0.06), 1.)]
        } else {
            self.control_shadow()
        }
    }

    /// For a resting field or a raised segment: a 1 px bottom edge.
    pub fn control_shadow(&self) -> Vec<BoxShadow> {
        let shadow = |color: Hsla, blur: f32| BoxShadow {
            color,
            offset: point(px(0.), px(1.)),
            blur_radius: px(blur),
            spread_radius: px(0.),
            inset: false,
        };
        if self.dark {
            vec![shadow(alpha(BLACK, 0.2), 0.)]
        } else {
            vec![
                shadow(self.text.opacity(0.04), 0.),
                shadow(self.text.opacity(0.04), 2.),
            ]
        }
    }
}

/// A line inside the top edge of a control, `height` px from its outer side.
fn top_line(color: Hsla, height: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(height)),
        blur_radius: px(0.),
        spread_radius: px(0.),
        inset: true,
    }
}

/// A CSS value of `color`: `#rrggbb`, or `rgba()` if it has alpha.
pub fn css(color: Hsla) -> String {
    let Rgba { r, g, b, a } = color.to_rgb();
    let byte = |c: f32| (c * 255.).round() as u8;
    if a >= 1. {
        format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b))
    } else {
        format!("rgba({}, {}, {}, {a})", byte(r), byte(g), byte(b))
    }
}

/// The CSS filter that shows HTML of a light design on a dark page: the
/// signature in the editor and HTML mail. `--invert` is `P`, the `invert` of the
/// theme. Each sRGB channel `c` becomes `P + K (c - 2Y)`, with
/// `Y = 0.213 r + 0.715 g + 0.072 b` and `K = 2P - 1`. Thus the luma inverts,
/// white becomes almost the dark `panel` and black almost the dark `text`, and
/// the differences between the channels, which give the hue, stay with the part
/// `K` of their size. `editor.css` and `mail_html.rs` have this value. A test
/// keeps them equal.
#[cfg(test)]
pub const DARK_FILTER: &str = "invert(var(--invert)) hue-rotate(180deg)";

fn luma(r: f32, g: f32, b: f32) -> f32 {
    0.213 * r + 0.715 * g + 0.072 * b
}

impl Scheme {
    /// `P` of `DARK_FILTER`. White becomes the grey `1 - P`. That is the darkest
    /// color that the filter makes, so the near-black panel of Graphite needs a
    /// larger value.
    pub fn invert(self) -> f32 {
        match self {
            Self::Graphite => 0.965,
            Self::Orchid | Self::Paper => 0.92,
        }
    }

    /// `color` after `DARK_FILTER`.
    #[cfg(test)]
    pub fn dark_filter(self, color: Hsla) -> Hsla {
        let (p, k) = (self.invert(), 2. * self.invert() - 1.);
        let Rgba { r, g, b, a } = color.to_rgb();
        let y = luma(r, g, b);
        let channel = |c: f32| (p + k * (c - 2. * y)).clamp(0., 1.);
        Rgba { r: channel(r), g: channel(g), b: channel(b), a }.into()
    }

    /// The color that `DARK_FILTER` makes `color`. It is near white for a dark
    /// color. A color that the filter cannot make gives the nearest color.
    pub fn dark_source(self, color: Hsla) -> Hsla {
        let (p, k) = (self.invert(), 2. * self.invert() - 1.);
        let Rgba { r, g, b, a } = color.to_rgb();
        let [r, g, b] = [r, g, b].map(|c| (c - p) / k);
        let y = luma(r, g, b);
        let channel = |d: f32| (d - 2. * y).clamp(0., 1.);
        Rgba { r: channel(r), g: channel(g), b: channel(b), a }.into()
    }
}

pub fn palette(cx: &App) -> Palette {
    *cx.global::<Palette>()
}

pub fn load_fonts(cx: &App) {
    let mono: &'static [u8] = include_bytes!("../assets/fonts/GeistMono-Regular.ttf");
    cx.text_system()
        .add_fonts(vec![Cow::Borrowed(mono)])
        .expect("the bundled font loads");
}

/// "Reduce transparency" of the accessibility settings of macOS.
fn reduce_transparency() -> bool {
    use objc2::{class, msg_send, runtime::AnyObject};
    // SAFETY: both methods take no arguments, and the shared workspace lives as long as the app.
    unsafe {
        let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        msg_send![workspace, accessibilityDisplayShouldReduceTransparency]
    }
}

/// Set the palette of the theme for the appearance and give the same tokens to
/// the gpui-kit controls (inputs, scrollbars).
pub fn apply(scheme: Scheme, appearance: WindowAppearance, cx: &mut App) {
    let dark = matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    );
    let mut p = Palette::new(scheme, dark);
    if reduce_transparency() {
        p.window = p.bg;
    }
    cx.set_global(p);

    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    Theme::update(cx, |theme| {
        theme.font_family = FONT.into();
        theme.mono_font_family = MONO.into();
        theme.font_size = REM;
        theme.radius = RADIUS_8;
        theme.radius_lg = RADIUS_8;

        let colors = &mut theme.colors;
        colors.background = p.panel;
        colors.foreground = p.text;
        colors.muted = p.selected;
        colors.muted_foreground = p.text_tertiary;
        colors.border = p.border;
        colors.input = p.field_border;
        colors.ring = p.brand;
        colors.caret = p.text;
        colors.selection = p.brand.opacity(0.36);
        colors.primary = p.primary;
        colors.primary_foreground = p.primary_text;
        colors.accent = p.accent;
        colors.accent_foreground = p.text;
        colors.popover = p.menu;
        colors.popover_foreground = p.text;
        colors.link = p.brand_text;
        colors.scrollbar = gpui_kit::transparent_black();
        colors.scrollbar_thumb = p.scrollbar;
        colors.scrollbar_thumb_hover = p.border_strong;
    });
}

#[cfg(test)]
mod tests {
    // No `use super::*`: it would bring in GPUI's `test` macro.
    use gpui_kit::{Hsla, Rgba};

    use super::{
        BLACK, BRAND_500, BRAND_600, NEUTRAL_900, Oklch, Palette, PAPER_WINDOW, Scheme, WHITE, alpha, css, mix,
        solid,
    };

    /// Each palette with a name for the failures.
    fn palettes() -> impl Iterator<Item = (String, Palette)> {
        Scheme::ALL.into_iter().flat_map(|scheme| {
            [false, true].map(|dark| (format!("{scheme:?} dark={dark}"), Palette::new(scheme, dark)))
        })
    }

    #[test]
    fn a_theme_has_an_id_and_an_unknown_id_is_the_default() {
        for scheme in Scheme::ALL {
            assert_eq!(Scheme::from_id(scheme.id()), scheme);
        }
        assert_eq!(Scheme::from_id("sepia"), Scheme::Graphite);
    }

    #[test]
    fn the_dark_filter_inverts_the_luma_and_keeps_the_hue() {
        let rgb = |hex: u32| -> Hsla { gpui_kit::rgb(hex).into() };
        // White becomes almost the dark panel, black almost the dark text.
        assert_eq!(css(Scheme::Paper.dark_filter(rgb(0xffffff))), "#141414");
        assert_eq!(css(Scheme::Paper.dark_filter(rgb(0x000000))), "#ebebeb");
        // A dark green becomes a light green: green stays the largest channel.
        let Rgba { r, g, b, .. } = Scheme::Paper.dark_filter(rgb(0x14532d)).to_rgb();
        assert!(g > r && g > b && g > 0.7, "{r} {g} {b}");
        // The filter makes the source of each color of the editor and of the
        // mail view that color again.
        for scheme in Scheme::ALL {
            let p = Palette::new(scheme, true);
            for color in [p.panel, p.elevated, p.text_secondary] {
                let back = scheme.dark_filter(scheme.dark_source(color)).to_rgb();
                let want = color.to_rgb();
                for (a, b) in [(back.r, want.r), (back.g, want.g), (back.b, want.b)] {
                    assert!((a - b).abs() < 1.5 / 255., "{scheme:?}: {} gives {}", css(color), css(back.into()));
                }
            }
        }
        let p = Palette::new(Scheme::Paper, true);
        // The link color is too saturated for the filter. It gives the
        // nearest color, a light blue.
        assert_eq!(css(Scheme::Paper.dark_filter(Scheme::Paper.dark_source(p.brand_text))), "#2199ee");
    }

    fn hex(color: Oklch) -> String {
        css(solid(color))
    }

    #[test]
    fn converts_oklch_to_srgb() {
        assert_eq!(hex(WHITE), "#ffffff");
        assert_eq!(hex(BLACK), "#000000");
        // The sRGB red of CSS Color 4.
        assert_eq!(hex(Oklch(0.627955, 0.257683, 29.234)), "#ff0000");
        assert_eq!(hex(BRAND_500), "#0aaaff");
        assert_eq!(hex(NEUTRAL_900), "#121110");
        assert_eq!(hex(PAPER_WINDOW), "#f6f3ed");
        // Out of gamut: the red channel is clipped to 0.
        assert_eq!(hex(BRAND_600), "#0084e4");
    }

    #[test]
    fn mixes_in_oklab() {
        assert_eq!(css(mix(WHITE, BLACK, 0.)), "#ffffff");
        assert_eq!(css(mix(WHITE, BLACK, 1.)), "#000000");
        assert_eq!(css(mix(BRAND_500, BRAND_500, 0.5)), hex(BRAND_500));
        assert_eq!(css(alpha(BLACK, 0.45)), "rgba(0, 0, 0, 0.45)");
    }

    /// `top` blended over the opaque `below`, in sRGB as a browser does.
    fn over(top: Hsla, below: Hsla) -> Rgba {
        let (t, b) = (top.to_rgb(), below.to_rgb());
        let blend = |x: f32, y: f32| x * t.a + y * (1. - t.a);
        Rgba {
            r: blend(t.r, b.r),
            g: blend(t.g, b.g),
            b: blend(t.b, b.b),
            a: 1.,
        }
    }

    fn luminance(c: Rgba) -> f32 {
        let lin = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    fn contrast(text: Rgba, fill: Rgba) -> f32 {
        let (a, b) = (luminance(text), luminance(fill));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Each text slot on each fill that the app puts it on, in light and
    /// dark, holds 4.5:1.
    #[test]
    fn text_holds_contrast_on_its_surfaces() {
        for (mode, p) in palettes() {
            let surfaces = [
                ("bg", p.bg),
                ("panel", p.panel),
                ("elevated", p.elevated),
                ("menu", p.menu),
            ];
            let mut fills = Vec::new();
            for (name, surface) in surfaces {
                fills.push((name.to_string(), over(surface, surface)));
                for (fill_name, fill) in [
                    ("hover", p.hover),
                    ("selected", p.selected),
                    ("accent", p.accent),
                    ("code", p.code),
                    ("field", p.field),
                ] {
                    fills.push((format!("{fill_name} on {name}"), over(fill, surface)));
                }
            }
            fills.push(("sidebar_active".into(), over(p.sidebar_active, p.bg)));
            fills.push(("row_selected".into(), over(p.row_selected, p.panel)));
            let texts = [
                ("text", p.text),
                ("text_secondary", p.text_secondary),
                ("text_tertiary", p.text_tertiary),
                ("brand_text", p.brand_text),
                ("destructive_text", p.destructive_text),
            ];
            for (text_name, text) in texts {
                for (fill_name, fill) in &fills {
                    let ratio = contrast(text.to_rgb(), *fill);
                    assert!(
                        ratio >= 4.5,
                        "{mode}: {text_name} on {fill_name} is {ratio:.2}:1"
                    );
                }
            }
            let pairs = [
                ("primary_text on primary", p.primary_text, p.primary),
                (
                    "primary_text on primary_hover",
                    p.primary_text,
                    p.primary_hover,
                ),
                ("primary_text on primary_active", p.primary_text, p.primary_active),
                (
                    "destructive_foreground on destructive",
                    p.destructive_foreground,
                    p.destructive,
                ),
                (
                    "destructive_foreground on destructive_active",
                    p.destructive_foreground,
                    p.destructive_active,
                ),
                (
                    "brand_foreground on brand_fill",
                    p.brand_foreground,
                    p.brand_fill,
                ),
                // The tooltip.
                ("bg on text", p.bg, p.text),
            ];
            for (name, text, fill) in pairs {
                let ratio = contrast(text.to_rgb(), fill.to_rgb());
                assert!(ratio >= 4.5, "{mode}: {name} is {ratio:.2}:1");
            }
        }
    }

    /// The sidebar is translucent, so its text holds 4.5:1 on each desktop.
    #[test]
    fn sidebar_text_holds_contrast_on_each_desktop() {
        for (mode, p) in palettes() {
            let p = p.on_window();
            for desktop in [solid(BLACK), solid(WHITE)] {
                let window: Hsla = over(p.window, desktop).into();
                for fill in [window.to_rgb(), over(p.sidebar_active, window), over(p.hover, window)] {
                    for text in [p.text, p.text_secondary, p.text_tertiary] {
                        let ratio = contrast(text.to_rgb(), fill);
                        assert!(ratio >= 4.5, "{mode}: {} on {} is {ratio:.2}:1", css(text), css(fill.into()));
                    }
                }
            }
        }
    }

    #[test]
    fn the_initial_of_a_tile_holds_contrast() {
        for (mode, p) in palettes() {
            for key in ["a", "b", "c", "d", "e", "f", "g", "h"] {
                let (fill, text) = p.tile(key);
                let ratio = contrast(text.to_rgb(), fill.to_rgb());
                assert!(ratio >= 4.5, "{mode}: {key} is {ratio:.2}:1");
            }
        }
    }

    /// The marks that are not text hold 3:1 in light and in dark mode.
    #[test]
    fn marks_hold_contrast() {
        for (mode, p) in palettes() {
            for surface in [p.panel, p.elevated] {
                for fill in [surface.to_rgb(), over(p.selected, surface)] {
                    let ratio = contrast(p.brand.to_rgb(), fill);
                    assert!(ratio >= 3., "{mode}: brand mark is {ratio:.2}:1");
                }
            }
            let ratio = contrast(over(p.control_border, p.menu), p.menu.to_rgb());
            assert!(ratio >= 3., "{mode}: control_border is {ratio:.2}:1");
        }
    }
}
