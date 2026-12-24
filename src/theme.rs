//! The colors, sizes and shadows of Fax.
//!
//! The colors come from the app icon: warm paper, black ink and one blue. The
//! neutral colors have the hue of paper (85) and little chroma. Only the
//! blue marks the active and unread items.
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

/// Rows, small buttons, tooltips.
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

/// An OKLCH color: lightness, chroma and hue in degrees.
#[derive(Clone, Copy)]
struct Oklch(f64, f64, f64);

const WHITE: Oklch = Oklch(1., 0., 0.);
const BLACK: Oklch = Oklch(0., 0., 0.);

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
const NEUTRAL_800: Oklch = Oklch(0.275, 0.005, 85.);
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
    /// Window and sidebar.
    pub bg: Hsla,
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
    /// The fill of a text field, such as the search field.
    pub field: Hsla,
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
    /// The fill of a destructive button.
    pub destructive: Hsla,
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
    dark: bool,
}

impl Global for Palette {}

impl Palette {
    pub(crate) fn dark() -> Self {
        let foreground = Oklch(0.955, 0.007, 85.);
        Self {
            bg: solid(NEUTRAL_900),
            panel: solid(INK_PANEL),
            elevated: solid(INK_RAISED),
            menu: solid(INK_RAISED),
            hover: alpha(foreground, 0.03),
            selected: alpha(foreground, 0.06),
            accent: alpha(foreground, 0.095),
            code: alpha(foreground, 0.07),
            field: alpha(foreground, 0.06),
            sidebar_active: solid(NEUTRAL_800),
            border: alpha(WHITE, 0.075),
            border_strong: alpha(WHITE, 0.13),
            control_border: alpha(foreground, 0.4),
            text: solid(foreground),
            text_secondary: solid(NEUTRAL_200),
            text_tertiary: solid(Oklch(0.715, 0.008, 85.)),
            text_quaternary: solid(NEUTRAL_500),
            brand: solid(BRAND_500),
            brand_text: solid(BRAND_500),
            brand_fill: solid(BRAND_500),
            brand_foreground: solid(NEUTRAL_950),
            primary: solid(NEUTRAL_100),
            primary_text: solid(NEUTRAL_900),
            primary_hover: mix(NEUTRAL_100, NEUTRAL_900, 0.14),
            destructive: solid(DESTRUCTIVE_500),
            destructive_foreground: solid(DESTRUCTIVE_50),
            destructive_text: solid(Oklch(0.72, 0.17, 25.)),
            scrim: alpha(BLACK, 0.45),
            scrim_subtle: alpha(BLACK, 0.42),
            scrollbar: alpha(WHITE, 0.075),
            yellow: solid(Oklch(0.83, 0.15, 75.)),
            blue: solid(VIZ_1),
            green: solid(VIZ_2),
            violet: solid(VIZ_3),
            gold: solid(VIZ_4),
            red: solid(VIZ_5),
            dark: true,
        }
    }

    pub(crate) fn light() -> Self {
        let foreground = NEUTRAL_900;
        Self {
            bg: solid(PAPER_WINDOW),
            panel: solid(PAPER_PANEL),
            elevated: solid(PAPER_RAISED),
            menu: solid(PAPER_RAISED),
            hover: alpha(foreground, 0.0275),
            selected: alpha(foreground, 0.055),
            accent: alpha(foreground, 0.085),
            code: alpha(foreground, 0.07),
            field: alpha(foreground, 0.03),
            sidebar_active: solid(NEUTRAL_100),
            border: alpha(foreground, 0.0975),
            border_strong: alpha(foreground, 0.18),
            control_border: solid(Oklch(0.62, 0.008, 85.)),
            text: solid(foreground),
            text_secondary: solid(Oklch(0.37, 0.007, 85.)),
            text_tertiary: solid(Oklch(0.5, 0.008, 85.)),
            text_quaternary: solid(NEUTRAL_400),
            brand: solid(BRAND_600),
            brand_text: solid(BRAND_800),
            brand_fill: solid(BRAND_500),
            brand_foreground: solid(NEUTRAL_950),
            primary: solid(NEUTRAL_900),
            primary_text: solid(NEUTRAL_50),
            primary_hover: mix(NEUTRAL_900, PAPER_WINDOW, 0.14),
            destructive: solid(DESTRUCTIVE_500),
            destructive_foreground: solid(DESTRUCTIVE_50),
            destructive_text: solid(Oklch(0.52, 0.19, 28.)),
            scrim: alpha(BLACK, 0.45),
            scrim_subtle: alpha(BLACK, 0.18),
            scrollbar: alpha(foreground, 0.0975),
            yellow: solid(Oklch(0.74, 0.16, 62.)),
            blue: solid(VIZ_1),
            green: solid(VIZ_2),
            violet: solid(VIZ_3),
            gold: solid(VIZ_4),
            red: solid(VIZ_5),
            dark: false,
        }
    }

    pub fn is_dark(&self) -> bool {
        self.dark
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
                shadow(alpha(NEUTRAL_900, 0.1), 0., 0., 1.),
                shadow(alpha(NEUTRAL_900, 0.18), 12., 32., -8.),
                shadow(alpha(NEUTRAL_900, 0.08), 4., 8., -4.),
            ]
        }
    }

    /// For a resting button: a 1 px bottom edge.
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
                shadow(alpha(NEUTRAL_900, 0.04), 0.),
                shadow(alpha(NEUTRAL_900, 0.04), 2.),
            ]
        }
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
/// signature in the editor and HTML mail. Each sRGB channel `c` becomes
/// `P + K (c - 2Y)`, with `Y = 0.213 r + 0.715 g + 0.072 b`, `P = 0.92` and
/// `K = 2P - 1`. Thus the luma inverts, white becomes almost the dark
/// `panel` and black almost the dark `text`, and the differences between
/// the channels, which give the hue, stay with 84% of their size.
/// `editor.css` and `mail_html.rs` have this value. A test keeps them equal.
#[cfg(test)]
pub const DARK_FILTER: &str = "invert(0.92) hue-rotate(180deg)";
const DARK_P: f32 = 0.92;
const DARK_K: f32 = 2. * DARK_P - 1.;

fn luma(r: f32, g: f32, b: f32) -> f32 {
    0.213 * r + 0.715 * g + 0.072 * b
}

/// `color` after `DARK_FILTER`.
#[cfg(test)]
pub fn dark_filter(color: Hsla) -> Hsla {
    let Rgba { r, g, b, a } = color.to_rgb();
    let y = luma(r, g, b);
    let channel = |c: f32| (DARK_P + DARK_K * (c - 2. * y)).clamp(0., 1.);
    Rgba { r: channel(r), g: channel(g), b: channel(b), a }.into()
}

/// The color that `DARK_FILTER` makes `color`. It is near white for a dark
/// color. A color that the filter cannot make gives the nearest color.
pub fn dark_source(color: Hsla) -> Hsla {
    let Rgba { r, g, b, a } = color.to_rgb();
    let [r, g, b] = [r, g, b].map(|c| (c - DARK_P) / DARK_K);
    let y = luma(r, g, b);
    let channel = |d: f32| (d - 2. * y).clamp(0., 1.);
    Rgba { r: channel(r), g: channel(g), b: channel(b), a }.into()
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

/// Set the palette for the appearance and give the same tokens to the
/// gpui-kit controls (inputs, scrollbars).
pub fn apply(appearance: WindowAppearance, cx: &mut App) {
    let dark = matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    );
    let p = if dark {
        Palette::dark()
    } else {
        Palette::light()
    };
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
        theme.radius = RADIUS_6;
        theme.radius_lg = RADIUS_8;

        let colors = &mut theme.colors;
        colors.background = p.panel;
        colors.foreground = p.text;
        colors.muted = p.selected;
        colors.muted_foreground = p.text_tertiary;
        colors.border = p.border;
        colors.input = p.border;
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
        BLACK, BRAND_500, BRAND_600, NEUTRAL_900, Oklch, Palette, PAPER_WINDOW, WHITE, alpha, css,
        dark_filter, dark_source, mix, solid,
    };

    #[test]
    fn the_dark_filter_inverts_the_luma_and_keeps_the_hue() {
        let rgb = |hex: u32| -> Hsla { gpui_kit::rgb(hex).into() };
        // White becomes almost the dark panel, black almost the dark text.
        assert_eq!(css(dark_filter(rgb(0xffffff))), "#141414");
        assert_eq!(css(dark_filter(rgb(0x000000))), "#ebebeb");
        // A dark green becomes a light green: green stays the largest channel.
        let Rgba { r, g, b, .. } = dark_filter(rgb(0x14532d)).to_rgb();
        assert!(g > r && g > b && g > 0.7, "{r} {g} {b}");
        // The filter makes the source of each color of the editor and of the
        // mail view that color again.
        let p = Palette::dark();
        for color in [p.panel, p.elevated, p.text_secondary] {
            let back = dark_filter(dark_source(color)).to_rgb();
            let want = color.to_rgb();
            for (a, b) in [(back.r, want.r), (back.g, want.g), (back.b, want.b)] {
                assert!((a - b).abs() < 1.5 / 255., "{} gives {}", css(color), css(back.into()));
            }
        }
        // The link color is too saturated for the filter. It gives the
        // nearest color, a light blue.
        assert_eq!(css(dark_filter(dark_source(p.brand_text))), "#2199ee");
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
        for (mode, p) in [("light", Palette::light()), ("dark", Palette::dark())] {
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
                (
                    "destructive_foreground on destructive",
                    p.destructive_foreground,
                    p.destructive,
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

    /// The marks that are not text hold 3:1 in light and in dark mode.
    #[test]
    fn marks_hold_contrast() {
        for p in [Palette::light(), Palette::dark()] {
            for surface in [p.panel, p.elevated] {
                for fill in [surface.to_rgb(), over(p.selected, surface)] {
                    let ratio = contrast(p.brand.to_rgb(), fill);
                    assert!(ratio >= 3., "brand mark is {ratio:.2}:1");
                }
            }
            let ratio = contrast(over(p.control_border, p.menu), p.menu.to_rgb());
            assert!(ratio >= 3., "control_border is {ratio:.2}:1");
        }
    }
}
