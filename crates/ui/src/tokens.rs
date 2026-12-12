//! Design tokens: the one place for colour, space, radius, elevation and motion. Every primitive
//! reads a resolved [`Theme`]; none hard-codes a colour.
//!
//! Colours are authored in OKLCH (`l` 0..1, `c` chroma, `h` degrees) and resolve to Rune's linear
//! sRGB. The neutral ramp is a cool graphite; the accent is a parameter, usually the controller's
//! lightbar colour, from which every accent token is derived with contrast kept in both themes.

use rune::Color;
use rune::color::{oklch, oklch_mapped, srgb_decode};

/// Graphite's hue and chroma: cool, barely tinted.
const NEUTRAL_H: f32 = 262.0;
const NEUTRAL_C: f32 = 0.006;

fn n(l: f32) -> Color {
    oklch(l, NEUTRAL_C, NEUTRAL_H)
}

/// The live accent: an OKLCH hue and chroma. Lightness is the theme's job.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Accent {
    pub hue: f32,
    pub chroma: f32,
}

impl Accent {
    /// DualSense's default lightbar blue.
    pub const BLUE: Accent = Accent {
        hue: 256.0,
        chroma: 0.16,
    };
    pub const RED: Accent = Accent {
        hue: 22.0,
        chroma: 0.19,
    };
    pub const GREEN: Accent = Accent {
        hue: 150.0,
        chroma: 0.17,
    };
    pub const AMBER: Accent = Accent {
        hue: 70.0,
        chroma: 0.15,
    };
    pub const VIOLET: Accent = Accent {
        hue: 300.0,
        chroma: 0.16,
    };

    pub const fn new(hue: f32, chroma: f32) -> Accent {
        Accent { hue, chroma }
    }

    /// The accent of an sRGB colour, e.g. a lightbar `[r, g, b]`. Only hue and chroma survive, so
    /// a dim or blown-out lightbar still yields a legible accent. Near-white lightbars come out
    /// as a quiet graphite accent rather than a random hue.
    pub fn from_rgb([r, g, b]: [u8; 3]) -> Accent {
        let lin = |v: u8| srgb_decode(v as f32 / 255.0);
        let [_, a, bb, _] = Color {
            r: lin(r),
            g: lin(g),
            b: lin(b),
            a: 1.0,
        }
        .to_oklab();
        let chroma = (a * a + bb * bb).sqrt();
        let hue = bb.atan2(a).to_degrees().rem_euclid(360.0);
        Accent {
            hue,
            chroma: chroma.clamp(0.02, 0.19),
        }
    }
}

impl Default for Accent {
    fn default() -> Self {
        Accent::BLUE
    }
}

/// One status tone: `fg` for dots, icons and text; `subtle` behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub fg: Color,
    pub subtle: Color,
}

/// Every resolved colour. Names say the job, not the hue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    // Surfaces, darkest to lightest in dark mode.
    /// Recessed wells instruments draw in: a display behind glass.
    pub well: Color,
    /// Window chrome: sidebar, status bar.
    pub canvas: Color,
    /// The main content area.
    pub surface: Color,
    /// A region lifted off `surface`: panels, the selected sidebar row.
    pub raised: Color,
    /// Popovers and menus (paired with [`Elevation::overlay`]).
    pub overlay: Color,

    // Controls.
    pub control: Color,
    pub control_hover: Color,
    pub control_press: Color,
    /// An off switch track, an empty slider track.
    pub track: Color,
    /// The segmented control's moving thumb.
    pub thumb: Color,
    /// Switch and slider knobs.
    pub knob: Color,

    // Lines.
    pub hairline: Color,
    pub line: Color,
    /// Instrument scale marks.
    pub tick: Color,

    // Ink.
    pub text: Color,
    pub text_2: Color,
    pub text_3: Color,
    pub text_disabled: Color,

    // Accent, derived from [`Accent`].
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_press: Color,
    /// Ink on an `accent` fill: dark or light, whichever reads.
    pub on_accent: Color,
    /// Accent-coloured text and icons on any surface.
    pub accent_text: Color,
    /// A faint accent wash behind selected things.
    pub accent_subtle: Color,
    pub accent_line: Color,
    pub focus: Color,

    // Status, muted and separate from the accent.
    pub ok: Tone,
    pub warn: Tone,
    pub danger: Tone,

    // Paint-only interaction washes for transparent controls.
    pub hover_wash: Color,
    pub press_wash: Color,
    pub shadow: Color,
    pub shadow_soft: Color,
}

impl Colors {
    pub fn resolve(dark: bool, accent: Accent) -> Colors {
        let Accent { hue: h, chroma } = accent;
        let c = chroma.clamp(0.0, 0.2);
        let acc = |l: f32, k: f32| oklch_mapped(l, c * k, h);
        let tone = |hue: f32, ch: f32| {
            if dark {
                Tone {
                    fg: oklch_mapped(0.76, ch, hue),
                    subtle: oklch_mapped(0.27, ch * 0.3, hue),
                }
            } else {
                Tone {
                    fg: oklch_mapped(0.54, ch, hue),
                    subtle: oklch_mapped(0.955, ch * 0.22, hue),
                }
            }
        };
        if dark {
            let fill = acc(0.74, 1.0);
            Colors {
                well: n(0.135),
                canvas: n(0.158),
                surface: n(0.183),
                raised: n(0.212),
                overlay: n(0.245),
                control: n(0.252),
                control_hover: n(0.278),
                control_press: n(0.232),
                track: n(0.305),
                thumb: n(0.36),
                knob: n(0.94),
                hairline: n(0.245),
                line: n(0.30),
                tick: n(0.40),
                text: n(0.955),
                text_2: oklch(0.735, 0.008, NEUTRAL_H),
                text_3: oklch(0.575, 0.008, NEUTRAL_H),
                text_disabled: n(0.43),
                accent: fill,
                accent_hover: acc(0.78, 1.0),
                accent_press: acc(0.69, 1.0),
                on_accent: ink_on(fill, dark),
                accent_text: acc(0.80, 0.85),
                accent_subtle: acc(0.265, 0.32),
                accent_line: acc(0.62, 0.9),
                focus: acc(0.72, 1.0),
                ok: tone(152.0, 0.13),
                warn: tone(72.0, 0.12),
                danger: tone(24.0, 0.14),
                hover_wash: Color::WHITE.alpha(0.055),
                press_wash: Color::BLACK.alpha(0.18),
                shadow: Color::BLACK.alpha(0.5),
                shadow_soft: Color::BLACK.alpha(0.3),
            }
        } else {
            let fill = acc(0.55, 1.0);
            Colors {
                well: n(0.935),
                canvas: n(0.948),
                surface: n(0.972),
                raised: n(0.995),
                overlay: oklch(1.0, 0.0, 0.0),
                control: n(0.928),
                control_hover: n(0.905),
                control_press: n(0.885),
                track: n(0.87),
                thumb: oklch(1.0, 0.0, 0.0),
                knob: oklch(1.0, 0.0, 0.0),
                hairline: n(0.905),
                line: n(0.86),
                tick: n(0.76),
                text: n(0.215),
                text_2: oklch(0.47, 0.01, NEUTRAL_H),
                text_3: oklch(0.6, 0.01, NEUTRAL_H),
                text_disabled: n(0.74),
                accent: fill,
                accent_hover: acc(0.51, 1.0),
                accent_press: acc(0.47, 1.0),
                on_accent: ink_on(fill, dark),
                accent_text: acc(0.5, 1.0),
                accent_subtle: acc(0.95, 0.24),
                accent_line: acc(0.66, 0.8),
                focus: acc(0.6, 1.0),
                ok: tone(152.0, 0.13),
                warn: tone(68.0, 0.13),
                danger: tone(24.0, 0.15),
                hover_wash: Color::BLACK.alpha(0.045),
                press_wash: Color::BLACK.alpha(0.09),
                shadow: oklch(0.2, 0.02, NEUTRAL_H).alpha(0.18),
                shadow_soft: oklch(0.2, 0.02, NEUTRAL_H).alpha(0.08),
            }
        }
    }
}

/// Dark ink on a light fill, white on a dark one, by WCAG contrast.
pub(crate) fn ink_on(fill: Color, dark: bool) -> Color {
    let dark_ink = n(0.17);
    let light_ink = oklch(0.99, 0.0, 0.0);
    let ratio = |a: Color, b: Color| {
        let (la, lb) = (a.luminance() + 0.05, b.luminance() + 0.05);
        la.max(lb) / la.min(lb)
    };
    let (d, l) = (ratio(fill, dark_ink), ratio(fill, light_ink));
    // Light mode prefers white ink unless it clearly fails (yellow, lime).
    if (dark && d >= l) || (!dark && l < 3.0 && d > l) {
        dark_ink
    } else {
        light_ink
    }
}

/// The 4-point spacing scale.
pub mod space {
    pub const S0: f32 = 2.0;
    pub const S1: f32 = 4.0;
    pub const S2: f32 = 8.0;
    pub const S3: f32 = 12.0;
    pub const S4: f32 = 16.0;
    pub const S5: f32 = 20.0;
    pub const S6: f32 = 24.0;
    pub const S8: f32 = 32.0;
    pub const S10: f32 = 40.0;
    pub const S12: f32 = 48.0;
    pub const ALL: [f32; 10] = [S0, S1, S2, S3, S4, S5, S6, S8, S10, S12];
}

/// Corner radii. Small on purpose: an instrument, not a toy.
pub mod radius {
    pub const XS: f32 = 3.0;
    pub const SM: f32 = 5.0;
    pub const MD: f32 = 7.0;
    pub const LG: f32 = 10.0;
    pub const XL: f32 = 14.0;
    pub const FULL: f32 = 999.0;
    pub const ALL: [(&str, f32); 5] = [("xs", XS), ("sm", SM), ("md", MD), ("lg", LG), ("xl", XL)];
}

/// Control heights.
pub mod size {
    pub const SM: f32 = 26.0;
    pub const MD: f32 = 32.0;
    pub const ROW: f32 = 52.0;
    pub const ICON: f32 = 16.0;
    pub const ICON_STROKE: f32 = 1.5;
}

/// Motion: Rune springs. Feedback is quick and subtle; travel settles without bounce. Rune
/// swaps spatial travel for a fade under Reduce Motion and holds loops at rest, so primitives
/// only pick a spring.
pub mod motion {
    use rune::Spring;
    /// Hover and press washes.
    pub const FEEDBACK: Spring = rune::tok::motion::INSTANT;
    /// Knobs, thumbs, indicators.
    pub const CONTROL: Spring = rune::tok::motion::SNAP;
    /// The leading edge of a moving thumb.
    pub const LEAD: Spring = rune::tok::motion::LEAD;
    /// Colour changes such as a new accent.
    pub const COLOR: Spring = rune::tok::motion::REFLOW;
    /// Pressed-state scale for buttons.
    pub const PRESS_SCALE: f32 = 0.97;
    /// Period of the pending pulse, in seconds.
    pub const PULSE: f64 = 1.6;
}

/// Shadow layers `(y, blur, colour)`. Only overlays float; everything else separates by tone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Elevation {
    pub overlay: [(f32, f32, Color); 2],
    /// A one-point contact shadow under knobs and thumbs.
    pub contact: (f32, f32, Color),
}

/// The resolved theme every primitive reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub accent: Accent,
    pub c: Colors,
    pub elevation: Elevation,
    /// One device pixel, in points.
    pub hair: f32,
}

impl Theme {
    pub fn new(dark: bool, accent: Accent) -> Theme {
        let c = Colors::resolve(dark, accent);
        Theme {
            dark,
            accent,
            c,
            elevation: Elevation {
                overlay: [(2.0, 6.0, c.shadow_soft), (12.0, 32.0, c.shadow)],
                contact: (1.0, 2.0, c.shadow_soft),
            },
            hair: 1.0,
        }
    }

    pub fn dark(accent: Accent) -> Theme {
        Theme::new(true, accent)
    }

    pub fn light(accent: Accent) -> Theme {
        Theme::new(false, accent)
    }

    /// Hairlines one device pixel wide at window scale `scale`.
    pub fn scale(mut self, scale: f32) -> Theme {
        self.hair = 1.0 / scale.max(1.0);
        self
    }

    /// The same theme with another accent (e.g. a newly connected pad's lightbar).
    pub fn with_accent(self, accent: Accent) -> Theme {
        Theme {
            hair: self.hair,
            ..Theme::new(self.dark, accent)
        }
    }

    /// The status tone named by `status`.
    pub fn tone(&self, status: Status) -> Tone {
        match status {
            Status::Ok => self.c.ok,
            Status::Warn | Status::Pending => self.c.warn,
            Status::Danger => self.c.danger,
            Status::Accent => Tone {
                fg: self.c.accent,
                subtle: self.c.accent_subtle,
            },
            Status::Idle => Tone {
                fg: self.c.text_3,
                subtle: self.c.control,
            },
        }
    }
}

/// What a status indicator reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Status {
    Ok,
    Warn,
    Danger,
    /// Waiting on something; the dot pulses.
    Pending,
    /// Live and owned by this pad: drawn in the accent.
    Accent,
    #[default]
    Idle,
}

/// Elevation for overlays, applied to `e`.
pub fn elevate_overlay(t: &Theme, e: rune::El) -> rune::El {
    let [(y0, b0, c0), (y1, b1, c1)] = t.elevation.overlay;
    e.shadow(y0, b0, c0).shadow(y1, b1, c1)
}
